//! Cooperative forest cardinality without semantic event construction.

use super::super::{
    ParseCapProfile, Phase, Recognition, ResourceFailure, ResumeOutcome, TerminalOutcome, Usage,
    charge,
};
use super::check_forest_caps;
use super::dag_count::{CountStep, DagCount};
use super::traversal_work::{TraversalPurpose, TraversalWork};
use crate::TokenKind;
use std::num::NonZeroU32;

/// Number of finite derivations, saturated at two.
///
/// As in candidate enumeration, any choice that re-enters the same state
/// on its active path is excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForestCardinality {
    /// There is no finite derivation.
    Empty,
    /// There is exactly one finite derivation.
    Unique,
    /// There is more than one finite derivation.
    Ambiguous,
}

impl ForestCardinality {
    const fn from_count(count: u8) -> Self {
        match count {
            0 => Self::Empty,
            1 => Self::Unique,
            _ => Self::Ambiguous,
        }
    }
}

/// An owned recognition result accompanied by its classified cardinality.
#[derive(Debug)]
pub struct ClassifiedForest<K: TokenKind> {
    recognition: Recognition<K>,
    cardinality: ForestCardinality,
    transitions: usize,
}

impl<K: TokenKind> ClassifiedForest<K> {
    /// Return the number of finite derivations, saturated at two.
    #[must_use]
    pub const fn cardinality(&self) -> ForestCardinality {
        self.cardinality
    }

    /// Return the total charged classification work, including any cycle fallback.
    #[must_use]
    pub const fn transitions(&self) -> usize {
        self.transitions
    }

    /// Transfer the same recognition for extraction or other uses.
    #[must_use]
    pub fn into_recognition(self) -> Recognition<K> {
        self.recognition
    }
}

/// Classifies a packed forest without allocating candidate event buffers.
///
/// Acyclic dependencies are counted once per reachable state. A reachable
/// cycle switches to path-sensitive choice traversal, which stops at the
/// second finite derivation. Both paths draw from the same transition budget.
#[derive(Debug)]
pub struct ForestClassificationSession<K: TokenKind> {
    // Recognition is held here until a cycle hands it to structural traversal.
    recognition: Option<Recognition<K>>,
    dag: DagCount,
    traversal: Option<TraversalWork<K>>,
    outcome: Option<TerminalOutcome<ForestCardinality, ResourceFailure>>,
    caps: ParseCapProfile,
    usage: Usage,
}

impl<K: TokenKind> ForestClassificationSession<K> {
    /// Start classifying an owned forest. Candidate and event caps apply only
    /// to extraction and enumeration.
    ///
    /// # Errors
    ///
    /// Returns a typed resource failure when the supplied forest exceeds its
    /// node or packed-edge cap.
    pub fn new(
        recognition: Recognition<K>,
        caps: ParseCapProfile,
    ) -> Result<Self, ResourceFailure> {
        check_forest_caps(&recognition, &caps)?;
        Ok(Self {
            recognition: Some(recognition),
            dag: DagCount::default(),
            traversal: None,
            outcome: None,
            caps,
            usage: Usage::default(),
        })
    }

    /// Advance by at most `fuel.get()` classification transitions.
    pub fn resume(
        &mut self,
        fuel: NonZeroU32,
    ) -> ResumeOutcome<'_, ForestCardinality, ResourceFailure> {
        let mut consumed = 0;
        while self.outcome.is_none() && consumed < fuel.get() {
            match charge(&self.caps, &mut self.usage, Phase::Traversal).and_then(|()| self.step()) {
                Ok(Some(count)) => {
                    self.outcome = Some(TerminalOutcome::Completed(ForestCardinality::from_count(
                        count,
                    )));
                }
                Ok(None) => consumed += 1,
                Err(error) => self.outcome = Some(TerminalOutcome::Failed(error)),
            }
        }
        match &self.outcome {
            None => ResumeOutcome::Yielded {
                phase: Phase::Traversal,
                slice_consumed: consumed,
                total_consumed: self.usage.transitions,
            },
            Some(TerminalOutcome::Completed(value)) => ResumeOutcome::Completed(value),
            Some(TerminalOutcome::Failed(error)) => ResumeOutcome::Failed(error),
            Some(TerminalOutcome::Cancelled) => ResumeOutcome::Cancelled,
        }
    }

    fn step(&mut self) -> Result<Option<u8>, ResourceFailure> {
        if let Some(work) = self.traversal.as_mut() {
            return if work.step(&self.caps)? {
                Ok(work.classification_count())
            } else {
                Ok(None)
            };
        }
        let Some(recognition) = self.recognition.as_ref() else {
            unreachable!("DAG classification owns the forest");
        };
        match self.dag.step(&recognition.forest, &self.caps)? {
            CountStep::Pending => Ok(None),
            CountStep::Done(count) => Ok(Some(count)),
            CountStep::Cycle => {
                let Some(recognition) = self.recognition.take() else {
                    unreachable!("DAG classification owns the forest");
                };
                self.traversal = Some(TraversalWork::new(
                    recognition,
                    TraversalPurpose::Classify(0),
                ));
                Ok(None)
            }
        }
    }

    /// Cancel a running classification. Repeated cancellation is harmless.
    pub const fn cancel(&mut self) {
        if self.outcome.is_none() {
            self.outcome = Some(TerminalOutcome::Cancelled);
        }
    }

    /// Extract the classified result and its recognition, or recover the live session.
    ///
    /// # Errors
    ///
    /// Returns the unchanged session if it has not terminated.
    #[allow(clippy::result_large_err)]
    pub fn into_terminal(
        self,
    ) -> Result<TerminalOutcome<ClassifiedForest<K>, ResourceFailure>, Self> {
        match self.outcome {
            None => Err(self),
            Some(TerminalOutcome::Completed(cardinality)) => {
                let transitions = self.usage.transitions;
                let recognition = self.into_recognition();
                Ok(TerminalOutcome::Completed(ClassifiedForest {
                    recognition,
                    cardinality,
                    transitions,
                }))
            }
            Some(TerminalOutcome::Failed(error)) => Ok(TerminalOutcome::Failed(error)),
            Some(TerminalOutcome::Cancelled) => Ok(TerminalOutcome::Cancelled),
        }
    }

    fn into_recognition(self) -> Recognition<K> {
        match (self.recognition, self.traversal) {
            (Some(recognition), _) => recognition,
            (None, Some(traversal)) => traversal.into_recognition(),
            (None, None) => unreachable!("one classification mode owns the forest"),
        }
    }
}
