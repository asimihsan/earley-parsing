use super::forest::{ForestBacklink, ForestInput, StateId};
use super::lattice::BoundedTokenLattice;
use super::{Phase, PreparedLanguageId, ResourceFailure, ResourceKind};
use crate::TokenKind;
#[cfg(all(feature = "fast-resumable-hash", not(feature = "std-hash")))]
pub(super) use crate::hasher::{HashMap, HashSet};
use std::cmp::Reverse;
#[cfg(any(not(feature = "fast-resumable-hash"), feature = "std-hash"))]
pub(super) use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RuntimeItem {
    pub(crate) production: usize,
    pub(crate) dot: usize,
    pub(crate) origin: usize,
    pub(crate) pass: RecognitionPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecognitionPass {
    Strict,
    Recovery,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecognitionColumn {
    // Only the current and pending columns can admit more items.
    pub(super) items: ColumnItems,
    pub(crate) head: Option<usize>,
    pub(crate) tail: Option<usize>,
    pub(crate) len: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum ColumnItems {
    #[default]
    Empty,
    Single(RuntimeItem, StateId),
    Table(HashMap<RuntimeItem, StateId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueEntry {
    pub(crate) state: StateId,
    pub(crate) next: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CompletionIndexKey {
    pub(crate) position: usize,
    pub(crate) nonterminal: u32,
    pub(crate) pass: RecognitionPass,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompletionChain {
    pub(crate) head: Option<usize>,
    pub(crate) tail: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompletionLink {
    pub(crate) state: StateId,
    pub(crate) next: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullableWorkKind {
    Completion(StateId),
    Waiter(StateId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NullableWork {
    pub(crate) kind: NullableWorkKind,
    pub(crate) cursor: Option<usize>,
}

pub const fn allocation(limit: usize, requested: usize) -> ResourceFailure {
    ResourceFailure {
        phase: Phase::Recognition,
        resource: ResourceKind::Allocation,
        limit,
        consumed: 0,
        requested,
    }
}

/// Terminal-admission policy for one recognition pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RecognitionStrategy {
    /// Admit normal terminals only.
    #[default]
    Strict,
    /// Admit normal and recovery-role terminals.
    Recovery,
    /// Run strict first and, only on strict rejection, run recovery.
    StrictThenRecovery,
}

/// Select whether strict recognition memoizes deterministic right-recursive completion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LeoMode {
    /// Compress eligible sealed strict paths while preserving derivations.
    #[default]
    Enabled,
    /// Use ordinary Earley completion for diagnostic comparisons.
    Disabled,
}

/// Diagnostic retained when a pass reaches the end without a start root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionRejection {
    /// Last source position reached by the recognizer.
    pub position: usize,
}

/// Explicit accepted/rejected recognition result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecognitionDisposition {
    /// Strict recognition accepted without consulting recovery terminals.
    AcceptedStrict,
    /// An explicitly requested recovery-only pass accepted.
    AcceptedRecovery,
    /// Strict recognition rejected and the shared recovery pass accepted.
    AcceptedAfterRecovery {
        /// Diagnostic retained from the strict pass.
        strict_rejection: RecognitionRejection,
    },
    /// A strict-only pass rejected.
    RejectedStrict {
        /// Diagnostic from the strict pass.
        rejection: RecognitionRejection,
    },
    /// An explicitly requested recovery-only pass rejected.
    RejectedRecovery {
        /// Diagnostic from the recovery pass.
        rejection: RecognitionRejection,
    },
    /// Both passes of a strict-then-recovery session rejected.
    RejectedAfterRecovery {
        /// Diagnostic retained from the strict pass.
        strict_rejection: RecognitionRejection,
        /// Diagnostic from the recovery pass.
        recovery_rejection: RecognitionRejection,
    },
}

/// Owned recognition result passed to the traversal machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recognition<K: TokenKind> {
    pub(crate) lattice: BoundedTokenLattice<K>,
    pub(crate) forest: ForestInput<K>,
    pub(crate) chart_items: usize,
    pub(crate) packed_edges: usize,
    pub(crate) transitions: usize,
    pub(crate) disposition: RecognitionDisposition,
    pub(crate) scratch: Option<RecognitionScratch>,
}

/// Retained recognition scratch so completion does not drop cap-sized
/// collections while a host `resume` transition is still on the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognitionScratch {
    pub(crate) pending_columns: HashMap<usize, RecognitionColumn>,
    pub(crate) pending_positions: Vec<Reverse<usize>>,
    pub(crate) queue_entries: Vec<QueueEntry>,
    pub(crate) additional_backlinks: HashSet<(StateId, ForestBacklink)>,
    pub(crate) nullable_completions: HashMap<CompletionIndexKey, CompletionChain>,
    pub(crate) waiters: HashMap<CompletionIndexKey, CompletionChain>,
    pub(crate) nullable_completion_links: Vec<CompletionLink>,
    pub(crate) waiter_links: Vec<CompletionLink>,
    pub(crate) nullable_work: Vec<NullableWork>,
    pub(super) leo_memo: super::recognize::LeoMemo,
}

/// Typed constructor failures for a recognition session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionConstructionError {
    /// The lattice was prepared for another language identity.
    LanguageMismatch {
        /// Language identity requested by the parser.
        expected: PreparedLanguageId,
        /// Language identity carried by the lattice.
        actual: PreparedLanguageId,
    },
    /// A cap prevented allocating the runtime.
    Resource(ResourceFailure),
}

impl<K: TokenKind> Recognition<K> {
    /// Whether the grammar accepted all lattice edges.
    #[must_use]
    pub const fn accepted(&self) -> bool {
        matches!(
            self.disposition,
            RecognitionDisposition::AcceptedStrict
                | RecognitionDisposition::AcceptedRecovery
                | RecognitionDisposition::AcceptedAfterRecovery { .. }
        )
    }

    /// Parsed lattice.
    #[must_use]
    pub const fn lattice(&self) -> &BoundedTokenLattice<K> {
        &self.lattice
    }

    /// Number of chart state nodes in the retained forest.
    /// Add `leo_links()` to account for all retained node records.
    #[must_use]
    pub const fn forest_nodes(&self) -> usize {
        self.forest.states.len()
    }

    /// Number of packed backlinks in the retained forest.
    /// Add `leo_completions()` to account for all retained edge records.
    #[must_use]
    pub const fn packed_edges(&self) -> usize {
        self.packed_edges
    }

    /// Number of distinct packed completion atoms that use a shared Leo trail.
    #[must_use]
    pub const fn leo_completions(&self) -> usize {
        self.forest.leo.completions.len()
    }

    /// Number of immutable suppressed completion links shared by Leo trails.
    #[must_use]
    pub const fn leo_links(&self) -> usize {
        self.forest.leo.links.len()
    }

    /// Number of recognition transitions consumed by this terminal result.
    #[must_use]
    pub const fn transitions(&self) -> usize {
        self.transitions
    }

    /// Return the pass used to produce this result.
    #[must_use]
    pub const fn strategy(&self) -> RecognitionStrategy {
        match &self.disposition {
            RecognitionDisposition::AcceptedStrict
            | RecognitionDisposition::RejectedStrict { .. } => RecognitionStrategy::Strict,
            RecognitionDisposition::AcceptedRecovery
            | RecognitionDisposition::RejectedRecovery { .. } => RecognitionStrategy::Recovery,
            RecognitionDisposition::AcceptedAfterRecovery { .. }
            | RecognitionDisposition::RejectedAfterRecovery { .. } => {
                RecognitionStrategy::StrictThenRecovery
            }
        }
    }

    /// Convert the owned result to an explicit disposition.
    #[must_use]
    pub fn into_disposition(self) -> RecognitionDisposition {
        self.disposition
    }

    pub(crate) fn release_scratch(&mut self) {
        drop(self.scratch.take());
    }
}
