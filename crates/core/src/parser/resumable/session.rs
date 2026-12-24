use super::recognition_types::RecognitionPass;
use super::recognize::{
    LeoMode, Recognition, RecognitionRuntime, RecognitionStrategy, SessionConstructionError,
};
use super::{
    BoundedTokenLattice, ParseCapProfile, Phase, ResourceFailure, ResumeOutcome, TerminalOutcome,
    Usage, charge,
};
use crate::TokenKind;
use bon::bon;
use std::num::NonZeroU32;
use std::sync::Arc;

/// Cooperatively resumable recognizer over dense prepared data.
#[derive(Debug)]
pub struct TextParseSession<K: TokenKind> {
    state: TextParseState<K>,
    caps: ParseCapProfile,
    usage: Usage,
    fallback_recovery: bool,
    strict_rejection: Option<super::recognize::RecognitionRejection>,
}

#[derive(Debug)]
enum TextParseState<K: TokenKind> {
    Running(RecognitionRuntime<K>),
    Completed(Recognition<K>),
    Failed {
        error: ResourceFailure,
        _retained: Option<RecognitionRuntime<K>>,
    },
    Cancelled(Option<RecognitionRuntime<K>>),
}

#[bon]
impl<K: TokenKind> TextParseSession<K> {
    /// Configure a session using a prepared language, lattice, and cap profile.
    ///
    /// Strict recognition uses Leo completion by default. Set `leo` to disable
    /// it for diagnosis. Use `strategy` to enable ordinary Earley recovery.
    ///
    /// # Errors
    ///
    /// Building returns a typed language-mismatch or resource error before the
    /// first transition when the lattice cannot be admitted.
    #[builder]
    pub fn builder(
        language: impl Into<Arc<super::PreparedTextLanguage<K>>>,
        lattice: BoundedTokenLattice<K>,
        caps: ParseCapProfile,
        #[builder(default)] strategy: RecognitionStrategy,
        #[builder(default)] leo: LeoMode,
    ) -> Result<Self, SessionConstructionError> {
        let language = language.into();
        if language.language_id() != lattice.language_id() {
            return Err(SessionConstructionError::LanguageMismatch {
                expected: language.language_id(),
                actual: lattice.language_id(),
            });
        }
        caps.check(
            Phase::Recognition,
            super::ResourceKind::SourceBytes,
            0,
            lattice.source_len(),
            caps.source_bytes,
        )
        .map_err(SessionConstructionError::Resource)?;
        caps.check(
            Phase::Recognition,
            super::ResourceKind::LatticeEdges,
            0,
            lattice.edges().len(),
            caps.lattice_edges,
        )
        .map_err(SessionConstructionError::Resource)?;
        let fallback_recovery = strategy == RecognitionStrategy::StrictThenRecovery;
        let runtime_pass = match strategy {
            RecognitionStrategy::Strict | RecognitionStrategy::StrictThenRecovery => {
                RecognitionPass::Strict
            }
            RecognitionStrategy::Recovery => RecognitionPass::Recovery,
        };
        let runtime =
            RecognitionRuntime::new(language.dense_grammar(), lattice, &caps, runtime_pass, leo)
                .map_err(SessionConstructionError::Resource)?;
        Ok(Self {
            state: TextParseState::Running(runtime),
            caps,
            usage: Usage::default(),
            fallback_recovery,
            strict_rejection: None,
        })
    }

    /// Advance by at most `fuel.get()` bounded transitions.
    #[allow(clippy::excessive_nesting)]
    pub fn resume(
        &mut self,
        fuel: NonZeroU32,
    ) -> ResumeOutcome<'_, Recognition<K>, ResourceFailure> {
        let mut consumed = 0;
        while consumed < fuel.get() {
            let transition = match &mut self.state {
                TextParseState::Running(runtime) => {
                    charge(&self.caps, &mut self.usage, Phase::Recognition)
                        .and_then(|()| runtime.transition(&self.caps))
                }
                TextParseState::Completed(_)
                | TextParseState::Failed { .. }
                | TextParseState::Cancelled(_) => break,
            };
            match transition {
                Ok(true) => {
                    let state = std::mem::replace(&mut self.state, TextParseState::Cancelled(None));
                    if let TextParseState::Running(mut runtime) = state {
                        if self.fallback_recovery && !runtime.accepted() {
                            self.strict_rejection = runtime.rejection();
                            runtime.start_recovery();
                            self.state = TextParseState::Running(runtime);
                            self.fallback_recovery = false;
                            consumed += 1;
                            continue;
                        }
                        let mut result = runtime.finish();
                        result.transitions = self.usage.transitions;
                        if let Some(strict_rejection) = self.strict_rejection.take() {
                            result.disposition = match result.disposition {
                                super::recognize::RecognitionDisposition::AcceptedRecovery => {
                                    super::recognize::RecognitionDisposition::AcceptedAfterRecovery {
                                        strict_rejection,
                                    }
                                }
                                super::recognize::RecognitionDisposition::RejectedRecovery {
                                    rejection: recovery_rejection,
                                } => {
                                    super::recognize::RecognitionDisposition::RejectedAfterRecovery {
                                        strict_rejection,
                                        recovery_rejection,
                                    }
                                }
                                other => other,
                            };
                        }
                        self.state = TextParseState::Completed(result);
                    }
                    consumed += 1;
                    break;
                }
                Ok(false) => consumed += 1,
                Err(error) => {
                    let state = std::mem::replace(&mut self.state, TextParseState::Cancelled(None));
                    let retained = match state {
                        TextParseState::Running(runtime) => Some(runtime),
                        _ => None,
                    };
                    self.state = TextParseState::Failed {
                        error,
                        _retained: retained,
                    };
                    break;
                }
            }
        }
        match &self.state {
            TextParseState::Running(_) => ResumeOutcome::Yielded {
                phase: Phase::Recognition,
                slice_consumed: consumed,
                total_consumed: self.usage.transitions,
            },
            TextParseState::Completed(value) => ResumeOutcome::Completed(value),
            TextParseState::Failed { error, .. } => ResumeOutcome::Failed(error),
            TextParseState::Cancelled(_) => ResumeOutcome::Cancelled,
        }
    }

    /// Cancel the session. Repeated cancellation is a no-op.
    pub fn cancel(&mut self) {
        if matches!(self.state, TextParseState::Running(_)) {
            let state = std::mem::replace(&mut self.state, TextParseState::Cancelled(None));
            if let TextParseState::Running(runtime) = state {
                self.state = TextParseState::Cancelled(Some(runtime));
            }
        }
    }

    /// Extract a terminal result, or return the unchanged live session.
    #[allow(clippy::result_large_err)]
    ///
    /// # Errors
    ///
    /// Returns `Err(Self)` while recognition remains nonterminal.
    pub fn into_terminal(self) -> Result<TerminalOutcome<Recognition<K>, ResourceFailure>, Self> {
        if matches!(self.state, TextParseState::Running(_)) {
            return Err(self);
        }
        match self.state {
            TextParseState::Completed(mut value) => {
                value.release_scratch();
                Ok(TerminalOutcome::Completed(value))
            }
            TextParseState::Failed { error, .. } => Ok(TerminalOutcome::Failed(error)),
            TextParseState::Cancelled(retained) => {
                drop(retained);
                Ok(TerminalOutcome::Cancelled)
            }
            TextParseState::Running(_) => unreachable!("running state checked above"),
        }
    }
}
