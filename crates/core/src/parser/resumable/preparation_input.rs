use super::ResourceFailure;
use super::forest::DenseProduction;
use super::lattice::TerminalId;
use super::prepared_language::PreparedTextLanguage;
use sha2::Sha256;
use std::marker::PhantomData;

// Prepared grammar identity format, version 4.
pub const HEADER: &[u8; 8] = b"EARLEY\0\x04";

/// Dense nonterminal identity supplied by the grammar producer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NonterminalId(pub u32);

/// A recovery operation attached to a recovery-only terminal.
///
/// The operation is metadata for diagnostics and policy.  Recognition uses
/// the role to decide admission; it never executes an edit callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecoveryEdit {
    /// The terminal represents an inserted token (and may therefore be
    /// represented by an epsilon lattice edge).
    InsertMissing,
    /// The terminal represents a consumed token that repairs a deletion.
    ReplaceInvalid,
    /// The terminal represents a replacement of an unexpected token.
    SkipUnexpected,
}

/// Admission role for a prepared terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TerminalRole {
    /// Ordinary strict terminal.
    #[default]
    Normal,
    /// Recovery-only terminal with an explicit edit classification.
    Recovery(RecoveryEdit),
}

/// Stable, caller-supplied terminal identity and admission role.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PreparedTerminal {
    /// Stable identity bytes.
    pub key: TerminalKey,
    /// Strict or recovery-only admission role.
    pub role: TerminalRole,
}

impl PreparedTerminal {
    /// Construct a terminal with an explicit admission role.
    #[must_use]
    pub const fn new(key: TerminalKey, role: TerminalRole) -> Self {
        Self { key, role }
    }

    /// Construct a normal terminal.
    #[must_use]
    pub const fn normal(key: TerminalKey) -> Self {
        Self::new(key, TerminalRole::Normal)
    }

    /// Construct a recovery-only terminal.
    #[must_use]
    pub const fn recovery(key: TerminalKey, edit: RecoveryEdit) -> Self {
        Self::new(key, TerminalRole::Recovery(edit))
    }
}

/// Stable, caller-supplied terminal identity bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TerminalKey(Box<[u8]>);

impl TerminalKey {
    /// Store one finite stable terminal identity without interpreting it.
    #[must_use]
    pub const fn new(bytes: Box<[u8]>) -> Self {
        Self(bytes)
    }

    /// Return the stable identity bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// One symbol in a raw dense production.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RawSymbol {
    /// A nonterminal reference.
    Nonterminal(NonterminalId),
    /// A terminal reference.
    Terminal(TerminalId),
}

/// One raw dense production.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawProduction {
    /// Left-hand-side nonterminal.
    pub lhs: NonterminalId,
    /// Right-hand-side symbols in source order.
    pub rhs: Box<[RawSymbol]>,
}

/// One stable lexical cohort in canonical terminal order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawCohort {
    /// Dense terminal identities grouped by the lexical producer.
    pub members: Box<[TerminalId]>,
}

/// Location of an invalid dense terminal reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalReferenceContext {
    /// A grammar production right-hand side.
    ProductionSymbol {
        /// Dense production index.
        production: usize,
        /// Symbol index within the production.
        symbol: usize,
    },
    /// A lexical cohort member.
    CohortMember {
        /// Dense cohort index.
        cohort: usize,
        /// Member index within the cohort.
        member: usize,
    },
}

/// Structurally invalid preparation input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreparationInputError {
    /// A terminal identity contained no bytes.
    EmptyTerminalKey {
        /// Dense terminal index.
        terminal: usize,
    },
    /// Two terminals used the same stable identity bytes.
    DuplicateTerminalKey {
        /// Earlier dense terminal index.
        first: usize,
        /// Rejected dense terminal index.
        duplicate: usize,
    },
    /// A production or cohort referenced an absent terminal.
    UnknownTerminal {
        /// Rejected dense terminal identity.
        terminal: TerminalId,
        /// Number of declared terminals.
        terminal_count: usize,
        /// Exact reference location.
        context: TerminalReferenceContext,
    },
    /// Cohort members were not strictly increasing.
    NonCanonicalCohortMembers {
        /// Dense cohort index.
        cohort: usize,
        /// Previous member identity.
        previous: TerminalId,
        /// Rejected next member identity.
        next: TerminalId,
    },
}

/// Terminal failure from preparation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreparationFailure {
    /// A finite resource cap or allocation failed.
    Resource(ResourceFailure),
    /// Raw grammar or lexical-policy input was structurally invalid.
    InvalidInput(PreparationInputError),
}

impl From<ResourceFailure> for PreparationFailure {
    fn from(value: ResourceFailure) -> Self {
        Self::Resource(value)
    }
}

impl From<PreparationInputError> for PreparationFailure {
    fn from(value: PreparationInputError) -> Self {
        Self::InvalidInput(value)
    }
}

/// Uninterpreted finite preparation input.
///
/// Construction only stores owned raw inputs. Validation, canonical encoding,
/// and executable-index construction happen incrementally in `PrepareSession`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedGrammar<K> {
    /// Start nonterminal.
    pub start: NonterminalId,
    /// Stable terminal keys in dense terminal order.
    pub terminals: Box<[PreparedTerminal]>,
    /// Grammar productions in deterministic order.
    pub productions: Box<[RawProduction]>,
    /// Lexical cohorts in deterministic policy order.
    pub cohorts: Box<[RawCohort]>,
    /// Opaque finite lexical-policy identity bytes.
    pub lexical_policy: Box<[u8]>,
    /// Type-level consumer brand; no token values are stored.
    pub(crate) marker: PhantomData<fn() -> K>,
}

impl<K> PreparedGrammar<K> {
    /// Construct raw preparation input without iterating or formatting it.
    #[must_use]
    pub fn new(
        start: NonterminalId,
        terminals: Box<[PreparedTerminal]>,
        productions: Box<[RawProduction]>,
        cohorts: Box<[RawCohort]>,
        lexical_policy: Box<[u8]>,
    ) -> Self {
        Self {
            start,
            terminals,
            productions,
            cohorts,
            lexical_policy,
            marker: PhantomData,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Cursor {
    Header(usize),
    Start(usize),
    PolicyLength(usize),
    Policy(usize),
    TerminalCount(usize),
    TerminalLength {
        terminal: usize,
        byte: usize,
    },
    TerminalLengthValidated {
        terminal: usize,
        byte: usize,
    },
    TerminalKey {
        terminal: usize,
        byte: usize,
    },
    CheckTerminalLength {
        terminal: usize,
        previous: usize,
    },
    CheckTerminalBytes {
        terminal: usize,
        previous: usize,
        byte: usize,
    },
    CohortCount(usize),
    CohortLength {
        cohort: usize,
        byte: usize,
    },
    CohortMember {
        cohort: usize,
        member: usize,
        byte: usize,
    },
    ProductionCount(usize),
    ProductionLhs {
        production: usize,
        byte: usize,
    },
    ProductionRhsLength {
        production: usize,
        byte: usize,
    },
    SymbolTag {
        production: usize,
        symbol: usize,
    },
    SymbolId {
        production: usize,
        symbol: usize,
        byte: usize,
    },
    AllocateGroups {
        next: usize,
        total: usize,
    },
    CountGroups(usize),
    ReserveGroups(usize),
    IndexGroups(usize),
    ReleaseGroupCounts,
    Finish,
}

#[derive(Debug)]
pub struct PreparedWork<K> {
    pub(crate) raw: PreparedGrammar<K>,
    pub(crate) cursor: Cursor,
    pub(crate) digest: Sha256,
    pub(crate) dense_productions: Vec<DenseProduction>,
    pub(crate) groups: Vec<Vec<usize>>,
    pub(crate) group_counts: Vec<usize>,
    pub(crate) terminal_roles: Vec<TerminalRole>,
    pub(crate) max_nonterminal: usize,
    pub(crate) total_rhs: usize,
    pub(crate) total_cohort_members: usize,
    pub(crate) index_entries: usize,
    pub(crate) prepared_bytes: usize,
}

#[derive(Debug)]
pub enum PrepareState<K> {
    Running(PreparedWork<K>),
    Completed(PreparedTextLanguage<K>),
    Failed {
        error: PreparationFailure,
        retained: Option<PreparedWork<K>>,
    },
    #[allow(dead_code)]
    Cancelled(PreparedWork<K>),
}
