use super::preparation_input::{Cursor, PrepareState, PreparedGrammar, PreparedWork};
use super::prepared_language::PreparedTextLanguage;
use super::{
    ParseCapProfile, Phase, PreparationFailure, ResourceFailure, ResourceKind, ResumeOutcome,
    TerminalOutcome, Usage,
};
use sha2::{Digest, Sha256};
use std::num::NonZeroU32;

/// Host-driven bounded preparation state machine.
#[derive(Debug)]
pub struct PrepareSession<K> {
    pub(crate) state: PrepareState<K>,
    pub(crate) caps: ParseCapProfile,
    pub(crate) usage: Usage,
}

impl<K> PrepareSession<K> {
    /// Store raw input without traversing or formatting it.
    #[must_use]
    pub fn new(raw: PreparedGrammar<K>, caps: ParseCapProfile) -> Self {
        let max_nonterminal = raw.start.0 as usize;
        Self {
            state: PrepareState::Running(PreparedWork {
                raw,
                cursor: Cursor::Header(0),
                digest: Sha256::new(),
                dense_productions: Vec::new(),
                groups: Vec::new(),
                group_counts: Vec::new(),
                terminal_roles: Vec::new(),
                max_nonterminal,
                total_rhs: 0,
                total_cohort_members: 0,
                index_entries: 0,
                prepared_bytes: 0,
            }),
            caps,
            usage: Usage::default(),
        }
    }

    /// Advance at most `fuel.get()` charged transitions.
    pub fn resume(
        &mut self,
        fuel: NonZeroU32,
    ) -> ResumeOutcome<'_, PreparedTextLanguage<K>, PreparationFailure> {
        let mut consumed = 0;
        while consumed < fuel.get() {
            match self.transition() {
                Ok(true) => {
                    consumed += 1;
                    break;
                }
                Ok(false) => consumed += 1,
                Err(error) => {
                    let placeholder = PrepareState::Failed {
                        error: error.clone(),
                        retained: None,
                    };
                    let state = std::mem::replace(&mut self.state, placeholder);
                    let PrepareState::Running(work) = state else {
                        break;
                    };
                    self.state = PrepareState::Failed {
                        error,
                        retained: Some(work),
                    };
                    break;
                }
            }
        }
        match &self.state {
            PrepareState::Running(_) => ResumeOutcome::Yielded {
                phase: Phase::Preparation,
                slice_consumed: consumed,
                total_consumed: self.usage.transitions,
            },
            PrepareState::Completed(language) => ResumeOutcome::Completed(language),
            PrepareState::Failed { error, .. } => ResumeOutcome::Failed(error),
            PrepareState::Cancelled(_) => ResumeOutcome::Cancelled,
        }
    }

    /// Move running work into a retained cancellation state in constant time.
    pub fn cancel(&mut self) {
        if matches!(self.state, PrepareState::Running(_)) {
            let state = std::mem::replace(
                &mut self.state,
                PrepareState::Failed {
                    error: PreparationFailure::Resource(ResourceFailure {
                        phase: Phase::Preparation,
                        resource: ResourceKind::Transitions,
                        limit: 0,
                        consumed: 0,
                        requested: 0,
                    }),
                    retained: None,
                },
            );
            if let PrepareState::Running(work) = state {
                self.state = PrepareState::Cancelled(work);
            }
        }
    }

    /// Consume a terminal result, retaining the unchanged live session on error.
    ///
    /// # Errors
    ///
    /// Returns the unchanged session while preparation remains in progress.
    #[allow(clippy::result_large_err)]
    pub fn into_terminal(
        self,
    ) -> Result<TerminalOutcome<PreparedTextLanguage<K>, PreparationFailure>, Self> {
        if matches!(self.state, PrepareState::Running(_)) {
            return Err(self);
        }
        match self.state {
            PrepareState::Completed(value) => Ok(TerminalOutcome::Completed(value)),
            PrepareState::Failed { error, retained } => {
                drop(retained);
                Ok(TerminalOutcome::Failed(error))
            }
            PrepareState::Cancelled(_) => Ok(TerminalOutcome::Cancelled),
            PrepareState::Running(_) => unreachable!("running state checked above"),
        }
    }
}
