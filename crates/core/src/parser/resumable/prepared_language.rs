use super::forest::DenseGrammar;
use super::preparation_input::PreparedGrammar;
use super::preparation_input::TerminalRole;
use std::marker::PhantomData;
use std::sync::Arc;

/// Stable identity of one prepared grammar and lexical policy within an identity format version.
///
/// Persisted prepared languages and token lattices must be rebuilt from their
/// source inputs when the identity format version changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PreparedLanguageId(pub [u8; 32]);

/// Immutable executable language produced by preparation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedTextLanguage<K> {
    pub(crate) dense: Arc<DenseGrammar>,
    pub(crate) terminal_count: usize,
    pub(crate) raw: Arc<PreparedGrammar<K>>,
    pub(crate) id: PreparedLanguageId,
    pub(crate) marker: PhantomData<fn() -> K>,
}

impl<K> PreparedTextLanguage<K> {
    /// Return the canonical language identity.
    #[must_use]
    pub const fn language_id(&self) -> PreparedLanguageId {
        self.id
    }

    /// Return the number of dense terminals accepted by the language.
    #[must_use]
    pub const fn terminal_count(&self) -> usize {
        self.terminal_count
    }

    pub(crate) fn dense_grammar(&self) -> Arc<DenseGrammar> {
        Arc::clone(&self.dense)
    }

    /// Return the role assigned to one dense terminal.
    #[must_use]
    pub fn terminal_role(&self, terminal: super::lattice::TerminalId) -> Option<TerminalRole> {
        self.dense.terminal_roles.get(terminal.0 as usize).copied()
    }

    /// Return the immutable lexical cohorts included in this language identity.
    #[must_use]
    pub fn cohorts(&self) -> &[super::preparation_input::RawCohort] {
        &self.raw.cohorts
    }

    pub(crate) fn terminal_roles(&self) -> Arc<[TerminalRole]> {
        Arc::clone(&self.dense.terminal_roles)
    }
}
