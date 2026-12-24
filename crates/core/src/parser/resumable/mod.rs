//! Host-driven, finite-cap parsing sessions.
//!
//! The three session types in this module are deliberately owned state
//! machines.  A caller gives a session a non-zero slice of fuel and receives
//! control back after that slice, without a callback or scheduler crossing the
//! parser boundary.

mod forest;
mod lattice;
mod preparation_cohorts;
mod preparation_handlers;
mod preparation_handlers_more;
pub(crate) mod preparation_input;
pub(crate) mod preparation_limits;
mod preparation_transition;
mod prepare;
mod prepared_language;
mod recognition_types;
mod recognize;
mod session;
mod traversal;

pub use lattice::{BoundedTokenLatticeBuilder, LatticeInputError, SourceIdentity};
pub use preparation_input::PreparedGrammar;
pub use preparation_input::{
    NonterminalId, PreparationFailure, PreparationInputError, PreparedTerminal, RawCohort,
    RawProduction, RawSymbol, RecoveryEdit, TerminalKey, TerminalReferenceContext, TerminalRole,
};
pub use prepare::PrepareSession;
pub use prepared_language::{PreparedLanguageId, PreparedTextLanguage};
mod recognition_reserve;
pub use recognize::{
    BoundedTokenLattice, LeoMode, Recognition, RecognitionDisposition, RecognitionRejection,
    RecognitionStrategy, SessionConstructionError, TerminalId, TokenEdge,
};
pub use session::TextParseSession;
pub use traversal::{
    BoundedCst, ClassifiedForest, Derivation, ForestCardinality, ForestClassificationSession,
    ForestEvent, ForestTraversalSession, ProductionBoundary,
};

use std::fmt;

/// Coarse phase of a resumable machine, included in every yield and failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Grammar preparation.
    Preparation,
    /// Earley recognition.
    Recognition,
    /// Forest/CST traversal.
    Traversal,
}

/// Finite resource categories used by typed failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    /// Total transition fuel.
    Transitions,
    /// Source bytes.
    SourceBytes,
    /// Grammar productions.
    Productions,
    /// Grammar RHS symbols.
    RhsSymbols,
    /// Distinct terminals.
    Terminals,
    /// Lexical cohorts.
    Cohorts,
    /// Members across lexical cohorts.
    CohortMembers,
    /// Prepared index entries.
    PreparedIndexEntries,
    /// Bytes retained for prepared terminal/cohort identity.
    PreparedIdentityBytes,
    /// Token lattice edges.
    LatticeEdges,
    /// Input positions.
    Positions,
    /// Chart items.
    ChartItems,
    /// Retained SPPF nodes and Leo trail links.
    SppfNodes,
    /// Retained packed backlinks and Leo completion records.
    PackedEdges,
    /// Traversal task-stack occurrences.
    TraversalTasks,
    /// Traversal backlink-choice occurrences.
    TraversalChoices,
    /// Traversal active-frame occurrences.
    TraversalFrames,
    /// Traversal active-path occurrences.
    TraversalActive,
    /// Returned derivation or CST nodes.
    DerivationOutput,
    /// A fallible allocation failed.
    Allocation,
}

/// Operand-rich terminal resource failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceFailure {
    /// Machine phase at the point of failure.
    pub phase: Phase,
    /// Resource that exceeded its finite cap.
    pub resource: ResourceKind,
    /// Configured maximum.
    pub limit: usize,
    /// Amount already consumed.
    pub consumed: usize,
    /// Amount requested by the rejected transition.
    pub requested: usize,
}

impl fmt::Display for ResourceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} exceeded in {:?}: consumed {}, requested {}, limit {}",
            match self.resource {
                ResourceKind::Transitions => "transitions",
                ResourceKind::SourceBytes => "source bytes",
                ResourceKind::Productions => "productions",
                ResourceKind::RhsSymbols => "RHS symbols",
                ResourceKind::Terminals => "terminals",
                ResourceKind::Cohorts => "cohorts",
                ResourceKind::CohortMembers => "cohort members",
                ResourceKind::PreparedIndexEntries => "prepared index entries",
                ResourceKind::PreparedIdentityBytes => "prepared identity bytes",
                ResourceKind::LatticeEdges => "lattice edges",
                ResourceKind::Positions => "positions",
                ResourceKind::ChartItems => "chart items",
                ResourceKind::SppfNodes => "SPPF nodes",
                ResourceKind::PackedEdges => "packed edges",
                ResourceKind::TraversalTasks => "traversal tasks",
                ResourceKind::TraversalChoices => "traversal choices",
                ResourceKind::TraversalFrames => "traversal frames",
                ResourceKind::TraversalActive => "traversal active path",
                ResourceKind::DerivationOutput => "derivation output",
                ResourceKind::Allocation => "allocation",
            },
            self.phase,
            self.consumed,
            self.requested,
            self.limit
        )
    }
}

impl std::error::Error for ResourceFailure {}

/// A finite cap profile shared by all three machines.
#[derive(Clone, Debug, PartialEq, Eq, bon::Builder)]
pub struct ParseCapProfile {
    /// Maximum source byte length.
    #[builder(default = 4_096)]
    source_bytes: usize,
    /// Maximum production count.
    #[builder(default = 2_048)]
    productions: usize,
    /// Maximum total RHS symbols.
    #[builder(default = 16_384)]
    total_rhs_symbols: usize,
    /// Maximum distinct terminals.
    #[builder(default = 512)]
    terminals: usize,
    /// Maximum lexical cohorts.
    #[builder(default = 512)]
    cohorts: usize,
    /// Maximum members across cohorts.
    #[builder(default = 8_192)]
    total_cohort_members: usize,
    /// Maximum prepared index entries.
    #[builder(default = 8_192)]
    prepared_index_entries: usize,
    /// Maximum bytes retained for prepared terminal/cohort identity.
    #[builder(default = 16_384)]
    prepared_identity_bytes: usize,
    /// Maximum token lattice edges.
    #[builder(default = 8_192)]
    lattice_edges: usize,
    /// Maximum input positions.
    #[builder(default = 4_097)]
    positions: usize,
    /// Maximum transitions across all resumes.
    #[builder(default = 100_000)]
    total_transitions: usize,
    /// Maximum chart items.
    #[builder(default = 20_000)]
    chart_items: usize,
    /// Maximum SPPF nodes.
    #[builder(default = 20_000)]
    sppf_nodes: usize,
    /// Maximum packed edges.
    #[builder(default = 40_000)]
    packed_edges: usize,
    /// Maximum explicit traversal task-stack occurrences.
    #[builder(default = 20_000)]
    traversal_tasks: usize,
    /// Maximum traversal backlink-choice occurrences.
    #[builder(default = 20_000)]
    traversal_choices: usize,
    /// Maximum traversal active-frame occurrences.
    #[builder(default = 20_000)]
    traversal_frames: usize,
    /// Maximum traversal active-path occurrences.
    #[builder(default = 20_000)]
    traversal_active: usize,
    /// Maximum returned derivation/CST nodes.
    #[builder(default = 4_096)]
    derivation_output: usize,
    /// Maximum derivation candidates retained by one traversal.
    #[builder(default = 4)]
    derivation_candidates: usize,
}

impl Default for ParseCapProfile {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl ParseCapProfile {
    /// Maximum source byte length.
    #[must_use]
    pub const fn source_bytes(&self) -> usize {
        self.source_bytes
    }

    /// Maximum transitions across all resumes.
    #[must_use]
    pub const fn total_transitions(&self) -> usize {
        self.total_transitions
    }

    /// Maximum derivation candidates retained by one traversal.
    #[must_use]
    pub const fn derivation_candidates(&self) -> usize {
        self.derivation_candidates
    }

    #[allow(clippy::unused_self)]
    pub(crate) const fn check(
        &self,
        phase: Phase,
        resource: ResourceKind,
        consumed: usize,
        requested: usize,
        limit: usize,
    ) -> Result<(), ResourceFailure> {
        let exceeds = match consumed.checked_add(requested) {
            Some(total) => total > limit,
            None => true,
        };
        if exceeds {
            Err(ResourceFailure {
                phase,
                resource,
                limit,
                consumed,
                requested,
            })
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Usage {
    pub transitions: usize,
}

pub(crate) fn charge(
    caps: &ParseCapProfile,
    usage: &mut Usage,
    phase: Phase,
) -> Result<(), ResourceFailure> {
    caps.check(
        phase,
        ResourceKind::Transitions,
        usage.transitions,
        1,
        caps.total_transitions,
    )?;
    usage.transitions += 1;
    Ok(())
}

/// A nonterminal result borrowed from a still-live session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeOutcome<'a, T, E> {
    /// The machine consumed this slice and remains live.
    Yielded {
        /// Phase at the yield point.
        phase: Phase,
        /// Fuel consumed by this call.
        slice_consumed: u32,
        /// Fuel consumed since construction.
        total_consumed: usize,
    },
    /// The machine completed and owns the referenced result.
    Completed(&'a T),
    /// The machine failed and owns the referenced error.
    Failed(&'a E),
    /// The machine was cancelled.
    Cancelled,
}

/// A consuming terminal result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalOutcome<T, E> {
    /// Successful result.
    Completed(T),
    /// Typed failure.
    Failed(E),
    /// Explicit cancellation.
    Cancelled,
}
