//! Bounded, non-recursive enumeration of packed-forest derivations.

use super::{ParseCapProfile, Phase, ResourceFailure, ResumeOutcome, TerminalOutcome, Usage};
use crate::TokenKind;
use std::num::NonZeroU32;

mod classification;
mod dag_count;
mod traversal_work;
pub use classification::{ClassifiedForest, ForestCardinality, ForestClassificationSession};
use traversal_work::{TraversalPurpose, TraversalScratch, TraversalState};

/// One semantic event in a derivation candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ForestEvent {
    /// A completed grammar production covering a source span.
    Production {
        /// Dense production identity from the prepared language.
        production: u32,
        /// Inclusive source start offset.
        start: usize,
        /// Exclusive source end offset.
        end: usize,
        /// Boundary of the production's lossless iterative lowering scope.
        boundary: ProductionBoundary,
    },
    /// A terminal lattice edge selected by this derivation.
    Terminal {
        /// Prepared terminal identity.
        terminal: super::TerminalId,
        /// Strict or recovery admission role for this terminal.
        role: super::TerminalRole,
        /// Inclusive source start offset.
        start: usize,
        /// Exclusive source end offset.
        end: usize,
    },
}

/// Production boundary markers retained by the traversal event stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProductionBoundary {
    /// Open a production before its continuation events.
    Open,
    /// Close a production after its continuation events.
    Close,
}

/// One owned semantic derivation in deterministic forest order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derivation {
    pub(super) events: Vec<ForestEvent>,
}

impl Derivation {
    /// Return the semantic events in this candidate's stable order.
    #[must_use]
    pub fn events(&self) -> &[ForestEvent] {
        &self.events
    }

    /// Transfer the candidate's event buffer in its original order.
    #[must_use]
    pub fn into_events(self) -> Vec<ForestEvent> {
        self.events
    }
}

/// One bounded owned artifact produced from the packed forest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundedCst<K: TokenKind> {
    pub(super) recognition: super::Recognition<K>,
    pub(super) derivations: Vec<Derivation>,
    pub(super) overflowed: bool,
    pub(super) transitions: usize,
    pub(super) scratch: Option<TraversalScratch>,
}

impl<K: TokenKind> BoundedCst<K> {
    /// Whether the recognition forest has an accepted root.
    #[must_use]
    pub const fn accepted(&self) -> bool {
        self.recognition.accepted()
    }

    /// Lattice edges retained in canonical source order.
    #[must_use]
    pub fn tokens(&self) -> &[super::TokenEdge<K>] {
        self.recognition.lattice().edges()
    }

    /// Number of state nodes handed to traversal.
    #[must_use]
    pub const fn forest_nodes(&self) -> usize {
        self.recognition.forest_nodes()
    }

    /// Number of structurally distinct packed edges in recognition's forest.
    #[must_use]
    pub const fn packed_edges(&self) -> usize {
        self.recognition.packed_edges()
    }

    /// Number of owned derivation candidates returned.
    #[must_use]
    pub const fn derivations(&self) -> usize {
        self.derivations.len()
    }

    /// Return candidates in deterministic root/backlink order.
    #[must_use]
    pub fn candidates(&self) -> &[Derivation] {
        &self.derivations
    }

    /// Transfer all owned candidates in deterministic root/backlink order.
    ///
    /// The retained recognition forest and traversal scratch are released
    /// when the caller consumes this artifact.
    #[must_use]
    pub fn into_candidates(self) -> Vec<Derivation> {
        self.derivations
    }

    /// Whether one or more candidates were rejected by the output cap.
    #[must_use]
    pub const fn overflowed(&self) -> bool {
        self.overflowed
    }

    /// Flattened events from the first candidate.
    #[must_use]
    pub fn events(&self) -> &[ForestEvent] {
        self.derivations.first().map_or(&[], Derivation::events)
    }

    /// Number of traversal transitions used to produce this artifact.
    #[must_use]
    pub const fn transitions(&self) -> usize {
        self.transitions
    }
}

/// Cooperatively enumerates a bounded packed forest with an explicit stack.
#[derive(Debug)]
pub struct ForestTraversalSession<K: TokenKind> {
    state: TraversalState<K>,
    caps: ParseCapProfile,
    usage: Usage,
}

impl<K: TokenKind> ForestTraversalSession<K> {
    /// Start traversal of an owned recognition result.
    ///
    /// # Errors
    ///
    /// Returns a typed resource failure when the owned forest exceeds the
    /// traversal caps or active-path membership storage cannot be reserved.
    pub fn new(
        recognition: super::Recognition<K>,
        caps: ParseCapProfile,
    ) -> Result<Self, ResourceFailure> {
        Self::with_purpose(recognition, caps, TraversalPurpose::Enumerate)
    }

    /// Search for the first finite derivation in enumeration order, then
    /// replay only that derivation to produce its events.
    ///
    /// The result contains zero or one candidate. The candidate-count cap
    /// and `overflowed()` concern enumeration. This operation uses the
    /// traversal fuel and occurrence caps and applies the event cap only
    /// to the chosen derivation. Use classification to determine ambiguity.
    ///
    /// # Errors
    ///
    /// Returns a typed resource failure when the owned forest exceeds its
    /// traversal caps or active-path membership storage cannot be reserved.
    pub fn first(
        recognition: super::Recognition<K>,
        caps: ParseCapProfile,
    ) -> Result<Self, ResourceFailure> {
        Self::with_purpose(recognition, caps, TraversalPurpose::FindFirst)
    }

    fn with_purpose(
        recognition: super::Recognition<K>,
        caps: ParseCapProfile,
        purpose: TraversalPurpose,
    ) -> Result<Self, ResourceFailure> {
        check_forest_caps(&recognition, &caps)?;
        Ok(Self {
            state: TraversalState::new(recognition, purpose)?,
            caps,
            usage: Usage::default(),
        })
    }

    /// Advance by at most `fuel.get()` bounded transitions.
    pub fn resume(
        &mut self,
        fuel: NonZeroU32,
    ) -> ResumeOutcome<'_, BoundedCst<K>, ResourceFailure> {
        let mut consumed = 0;
        while consumed < fuel.get() {
            let transition = match &mut self.state {
                TraversalState::Running(work) => {
                    super::charge(&self.caps, &mut self.usage, Phase::Traversal)
                        .and_then(|()| work.step(&self.caps))
                }
                TraversalState::Completed(_)
                | TraversalState::Failed { .. }
                | TraversalState::Cancelled(_) => break,
            };
            match transition {
                Ok(true) => {
                    let state = std::mem::replace(&mut self.state, TraversalState::Cancelled(None));
                    if let TraversalState::Running(work) = state {
                        self.state = TraversalState::Completed(work.finish(self.usage.transitions));
                    }
                    consumed += 1;
                    break;
                }
                Ok(false) => consumed += 1,
                Err(error) => {
                    let state = std::mem::replace(&mut self.state, TraversalState::Cancelled(None));
                    let retained = match state {
                        TraversalState::Running(work) => Some(work),
                        _ => None,
                    };
                    self.state = TraversalState::Failed {
                        error,
                        _retained: retained,
                    };
                    break;
                }
            }
        }
        match &self.state {
            TraversalState::Running(_) => ResumeOutcome::Yielded {
                phase: Phase::Traversal,
                slice_consumed: consumed,
                total_consumed: self.usage.transitions,
            },
            TraversalState::Completed(value) => ResumeOutcome::Completed(value),
            TraversalState::Failed { error, .. } => ResumeOutcome::Failed(error),
            TraversalState::Cancelled(_) => ResumeOutcome::Cancelled,
        }
    }

    /// Cancel the session. Repeated cancellation is a no-op.
    pub fn cancel(&mut self) {
        if matches!(self.state, TraversalState::Running(_)) {
            let state = std::mem::replace(&mut self.state, TraversalState::Cancelled(None));
            if let TraversalState::Running(work) = state {
                self.state = TraversalState::Cancelled(Some(work));
            }
        }
    }

    /// Extract a terminal result, or return the unchanged live session.
    #[allow(clippy::result_large_err)]
    ///
    /// # Errors
    ///
    /// Returns `Err(Self)` while traversal remains nonterminal.
    pub fn into_terminal(self) -> Result<TerminalOutcome<BoundedCst<K>, ResourceFailure>, Self> {
        if matches!(self.state, TraversalState::Running(_)) {
            return Err(self);
        }
        match self.state {
            TraversalState::Completed(mut value) => {
                value.scratch.take();
                Ok(TerminalOutcome::Completed(value))
            }
            TraversalState::Failed { error, .. } => Ok(TerminalOutcome::Failed(error)),
            TraversalState::Cancelled(_) => Ok(TerminalOutcome::Cancelled),
            TraversalState::Running(_) => unreachable!("running state checked above"),
        }
    }
}

fn check_forest_caps<K: TokenKind>(
    recognition: &super::Recognition<K>,
    caps: &ParseCapProfile,
) -> Result<(), ResourceFailure> {
    caps.check(
        Phase::Traversal,
        super::ResourceKind::SppfNodes,
        recognition
            .forest_nodes()
            .saturating_add(recognition.leo_links()),
        0,
        caps.sppf_nodes,
    )?;
    caps.check(
        Phase::Traversal,
        super::ResourceKind::PackedEdges,
        recognition
            .packed_edges()
            .saturating_add(recognition.leo_completions()),
        0,
        caps.packed_edges,
    )
}

#[cfg(test)]
mod tests {
    use super::super::forest::{ForestAtom, ForestBacklink, ForestBacklinkEntry, StateId};
    use super::super::{
        BoundedTokenLatticeBuilder, NonterminalId, PrepareSession, PreparedGrammar, RawProduction,
        ResourceKind, SourceIdentity, TextParseSession,
    };
    use super::*;
    use crate::test_util::Tok;
    use std::sync::Arc;

    #[test]
    fn selection_does_not_spend_output_on_a_late_cycle() {
        let grammar = PreparedGrammar::<Tok>::new(
            NonterminalId(0),
            Box::new([]),
            Box::new([RawProduction {
                lhs: NonterminalId(0),
                rhs: Box::new([]),
            }]),
            Box::new([]),
            Box::new([]),
        );
        let mut preparation = PrepareSession::new(grammar, ParseCapProfile::default());
        let fuel = NonZeroU32::new(1_024).expect("nonzero test slice");
        let language = match preparation.resume(fuel) {
            ResumeOutcome::Completed(language) => Arc::new(language.clone()),
            other => panic!("expected prepared empty grammar: {other:?}"),
        };
        let caps = ParseCapProfile::default();
        let lattice = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(0, [0; 32]),
            caps.clone(),
        )
        .expect("empty lattice");
        let mut session = TextParseSession::builder()
            .language(language)
            .lattice(lattice.finish())
            .caps(caps.clone())
            .build()
            .expect("empty recognition session");
        let ResumeOutcome::Completed(recognition) = session.resume(fuel) else {
            panic!("the epsilon root must be recognized");
        };
        let mut recognition = recognition.clone();

        // Put a synthetic chain of sixteen completed states ahead of the
        // finite root backlink. The chain closes a cycle back to the root.
        let root = recognition.forest.roots[0];
        let mut target = root;
        for _ in 0..16 {
            let state_id = StateId(u32::try_from(recognition.forest.states.len()).expect("small"));
            let backlink = recognition.forest.backlinks.len();
            let mut state = recognition.forest.states[root.0 as usize].clone();
            state.backlink_head = Some(backlink);
            state.backlink_tail = Some(backlink);
            state.backlink_len = 1;
            recognition.forest.states.push(state);
            recognition.forest.backlinks.push(ForestBacklinkEntry {
                backlink: ForestBacklink {
                    predecessor: None,
                    atom: Some(ForestAtom::Child(target)),
                },
                next: None,
            });
            target = state_id;
        }
        let state = &mut recognition.forest.states[root.0 as usize];
        let next = state
            .backlink_head
            .replace(recognition.forest.backlinks.len());
        state.backlink_len += 1;
        recognition.forest.backlinks.push(ForestBacklinkEntry {
            backlink: ForestBacklink {
                predecessor: None,
                atom: Some(ForestAtom::Child(target)),
            },
            next,
        });
        recognition.packed_edges = recognition.forest.backlinks.len();

        let tight = ParseCapProfile::builder().derivation_output(2).build();
        let mut enumeration = ForestTraversalSession::new(recognition.clone(), tight.clone())
            .expect("enumeration session");
        assert!(matches!(
            enumeration.resume(fuel),
            ResumeOutcome::Failed(error) if error.resource == ResourceKind::DerivationOutput
        ));
        let mut selection =
            ForestTraversalSession::first(recognition.clone(), tight).expect("selection session");
        let ResumeOutcome::Completed(selected) = selection.resume(fuel) else {
            panic!("selection should find the two-event finite choice");
        };
        assert_eq!(selected.events().len(), 2);

        let mut reference =
            ForestTraversalSession::new(recognition, caps).expect("reference session");
        let ResumeOutcome::Completed(reference) = reference.resume(fuel) else {
            panic!("full enumeration should find the same finite choice");
        };
        assert_eq!(reference.derivations(), 1);
        assert_eq!(selected.events(), reference.events());
    }
}
