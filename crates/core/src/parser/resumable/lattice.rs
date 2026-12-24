use super::preparation_input::TerminalRole;
use super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use std::marker::PhantomData;
use std::sync::Arc;

/// Stable identity for a terminal in one prepared language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TerminalId(pub u32);

/// One lexical edge in a bounded token lattice.
///
/// `K` is a type-level brand only. The edge contains no generic token value,
/// so resume-time recognition cannot invoke `Eq`, `Hash`, `Debug`, or
/// `Display` on a user token kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TokenEdge<K> {
    /// Stable terminal identity from the prepared language.
    pub terminal: TerminalId,
    /// Start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
    marker: PhantomData<fn() -> K>,
}

impl<K> TokenEdge<K> {
    /// Construct an edge from its dense terminal and byte span.
    #[must_use]
    pub const fn new(terminal: TerminalId, start: usize, end: usize) -> Self {
        Self {
            terminal,
            start,
            end,
            marker: PhantomData,
        }
    }
}

/// Exact source identity supplied by the bounded lexical producer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SourceIdentity {
    digest: [u8; 32],
    len: usize,
}

impl SourceIdentity {
    /// Construct an identity from an already verified fixed-width digest.
    #[must_use]
    pub const fn from_digest(len: usize, digest: [u8; 32]) -> Self {
        Self { digest, len }
    }

    /// Return the fixed-width source digest.
    #[must_use]
    pub const fn digest(self) -> [u8; 32] {
        self.digest
    }

    /// Return source length in bytes.
    #[must_use]
    pub const fn len(self) -> usize {
        self.len
    }

    /// Return whether the source identity has zero bytes.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }
}

/// Errors raised while incrementally ingesting a lexical edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LatticeInputError {
    /// A span is empty, reversed, or outside the exact source identity.
    InvalidSpan {
        /// Supplied start offset.
        start: usize,
        /// Supplied end offset.
        end: usize,
        /// Exact source length.
        source_len: usize,
    },
    /// An epsilon edge is only valid for a recovery-role terminal.
    EpsilonRequiresRecovery {
        /// Terminal identity supplied for the epsilon edge.
        terminal: TerminalId,
    },
    /// The terminal is not present in the prepared language.
    UnknownTerminal {
        /// Supplied dense terminal identity.
        terminal: TerminalId,
        /// Number of prepared terminals.
        terminals: usize,
    },
    /// Edges must be supplied in strict canonical order.
    NonCanonicalOrder {
        /// Previous edge key.
        previous: (usize, usize, TerminalId),
        /// Rejected edge key.
        next: (usize, usize, TerminalId),
    },
    /// A collection or source cap was exceeded.
    Resource(ResourceFailure),
}

/// Immutable, validated lexical output consumed by recognition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundedTokenLattice<K> {
    pub(crate) language_id: super::PreparedLanguageId,
    pub(crate) source_digest: [u8; 32],
    pub(crate) source_len: usize,
    pub(crate) edges: Vec<TokenEdge<K>>,
    marker: PhantomData<fn() -> K>,
}

/// Incremental, cap-checked lattice ingestion front door.
#[derive(Debug)]
pub struct BoundedTokenLatticeBuilder<K> {
    language_id: super::PreparedLanguageId,
    source: SourceIdentity,
    terminal_count: usize,
    terminal_roles: Arc<[TerminalRole]>,
    caps: ParseCapProfile,
    edges: Vec<TokenEdge<K>>,
    previous: Option<(usize, usize, TerminalId)>,
    marker: PhantomData<fn() -> K>,
}

impl<K> BoundedTokenLatticeBuilder<K> {
    /// Start an empty builder for an exact prepared language and source.
    ///
    /// Edge admission and allocation happen in [`Self::push`].
    ///
    /// # Errors
    ///
    /// Returns a resource failure if the source length or position count
    /// exceeds its configured cap.
    pub fn new(
        language: &super::PreparedTextLanguage<K>,
        source: SourceIdentity,
        caps: ParseCapProfile,
    ) -> Result<Self, ResourceFailure> {
        caps.check(
            Phase::Recognition,
            ResourceKind::SourceBytes,
            0,
            source.len(),
            caps.source_bytes,
        )?;
        caps.check(
            Phase::Recognition,
            ResourceKind::Positions,
            source.len(),
            1,
            caps.positions,
        )?;
        let terminal_count = language.terminal_count();
        let terminal_roles = language.terminal_roles();
        Ok(Self {
            language_id: language.language_id(),
            source,
            terminal_count,
            terminal_roles,
            caps,
            edges: Vec::new(),
            previous: None,
            marker: PhantomData,
        })
    }

    /// Add one dense edge after validating span, identity, order, and cap.
    ///
    /// # Errors
    ///
    /// Returns a typed input error for an invalid span, terminal, ordering, or
    /// lattice-edge cap.
    pub fn push(&mut self, edge: TokenEdge<K>) -> Result<(), LatticeInputError> {
        if edge.end > self.source.len() || edge.start > edge.end {
            return Err(LatticeInputError::InvalidSpan {
                start: edge.start,
                end: edge.end,
                source_len: self.source.len(),
            });
        }
        if edge.terminal.0 as usize >= self.terminal_count {
            return Err(LatticeInputError::UnknownTerminal {
                terminal: edge.terminal,
                terminals: self.terminal_count,
            });
        }
        let role = self.terminal_roles[edge.terminal.0 as usize];
        if edge.start == edge.end && matches!(role, TerminalRole::Normal) {
            return Err(LatticeInputError::InvalidSpan {
                start: edge.start,
                end: edge.end,
                source_len: self.source.len(),
            });
        }
        if edge.start != edge.end
            && matches!(
                role,
                TerminalRole::Recovery(super::preparation_input::RecoveryEdit::InsertMissing)
            )
        {
            return Err(LatticeInputError::InvalidSpan {
                start: edge.start,
                end: edge.end,
                source_len: self.source.len(),
            });
        }
        if edge.start == edge.end
            && !matches!(
                role,
                TerminalRole::Recovery(super::preparation_input::RecoveryEdit::InsertMissing)
            )
        {
            return Err(LatticeInputError::EpsilonRequiresRecovery {
                terminal: edge.terminal,
            });
        }
        let next = (edge.start, edge.end, edge.terminal);
        if let Some(previous) = self.previous
            && next <= previous
        {
            return Err(LatticeInputError::NonCanonicalOrder { previous, next });
        }
        self.caps
            .check(
                Phase::Recognition,
                ResourceKind::LatticeEdges,
                self.edges.len(),
                1,
                self.caps.lattice_edges,
            )
            .map_err(LatticeInputError::Resource)?;
        self.edges.try_reserve(1).map_err(|_| {
            LatticeInputError::Resource(ResourceFailure {
                phase: Phase::Recognition,
                resource: ResourceKind::Allocation,
                limit: self.caps.lattice_edges,
                consumed: self.edges.len(),
                requested: 1,
            })
        })?;
        self.edges.push(edge);
        self.previous = Some(next);
        Ok(())
    }

    /// Finish ingestion and transfer ownership of the bounded collection.
    #[must_use]
    pub fn finish(self) -> BoundedTokenLattice<K> {
        BoundedTokenLattice {
            language_id: self.language_id,
            source_digest: self.source.digest(),
            source_len: self.source.len(),
            edges: self.edges,
            marker: PhantomData,
        }
    }
}

impl<K> BoundedTokenLattice<K> {
    /// Start incremental ingestion for an exact source identity.
    ///
    /// Edge admission and allocation happen in [`BoundedTokenLatticeBuilder::push`].
    ///
    /// # Errors
    ///
    /// Returns a resource failure if the source length or position count
    /// exceeds its configured cap.
    pub fn builder(
        language: &super::PreparedTextLanguage<K>,
        source: SourceIdentity,
        caps: ParseCapProfile,
    ) -> Result<BoundedTokenLatticeBuilder<K>, ResourceFailure> {
        BoundedTokenLatticeBuilder::new(language, source, caps)
    }

    /// Prepared language identity carried by this lattice.
    #[must_use]
    pub const fn language_id(&self) -> super::PreparedLanguageId {
        self.language_id
    }

    /// Exact source digest carried by this lattice.
    #[must_use]
    pub const fn source_digest(&self) -> [u8; 32] {
        self.source_digest
    }

    /// Source byte length.
    #[must_use]
    pub const fn source_len(&self) -> usize {
        self.source_len
    }

    /// Stable canonical lexical edges.
    #[must_use]
    pub fn edges(&self) -> &[TokenEdge<K>] {
        &self.edges
    }
}
