use super::preparation_input::{Cursor, HEADER, PrepareState, TerminalRole};
use super::preparation_limits::{add_prepared_bytes, allocation_failure, check_len};
use super::{PreparationFailure, PreparationInputError, ResourceKind};
use sha2::Digest;

impl<K> super::prepare::PrepareSession<K> {
    pub(super) fn handle_header(&mut self, byte: usize) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        work.digest.update([HEADER[byte]]);
        work.cursor = if byte + 1 < HEADER.len() {
            Cursor::Header(byte + 1)
        } else {
            Cursor::Start(0)
        };
        false
    }

    pub(super) fn handle_start(&mut self, byte: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if byte == 0 {
            super::preparation_limits::check_id(&self.caps, work.raw.start.0 as usize)?;
        }
        let value = u64::from(work.raw.start.0).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::Start(byte + 1)
        } else {
            Cursor::PolicyLength(0)
        };
        work.max_nonterminal = work.max_nonterminal.max(work.raw.start.0 as usize);
        Ok(false)
    }

    pub(super) fn handle_policylength(&mut self, byte: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if byte == 0 {
            add_prepared_bytes(
                &self.caps,
                &mut work.prepared_bytes,
                work.raw.lexical_policy.len(),
            )?;
        }
        check_len(
            &self.caps,
            ResourceKind::PreparedIdentityBytes,
            work.raw.lexical_policy.len(),
        )?;
        let value = (work.raw.lexical_policy.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::PolicyLength(byte + 1)
        } else if work.raw.lexical_policy.is_empty() {
            Cursor::TerminalCount(0)
        } else {
            Cursor::Policy(0)
        };
        Ok(false)
    }

    pub(super) fn handle_policy(&mut self, index: usize) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        work.digest.update([work.raw.lexical_policy[index]]);
        work.cursor = if index + 1 < work.raw.lexical_policy.len() {
            Cursor::Policy(index + 1)
        } else {
            Cursor::TerminalCount(0)
        };
        false
    }

    pub(super) fn handle_terminalcount(&mut self, byte: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        check_len(
            &self.caps,
            ResourceKind::Terminals,
            work.raw.terminals.len(),
        )?;
        if byte == 0 {
            work.terminal_roles
                .try_reserve_exact(work.raw.terminals.len())
                .map_err(|_| {
                    allocation_failure(self.caps.terminals, 0, work.raw.terminals.len())
                })?;
        }
        let value = (work.raw.terminals.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::TerminalCount(byte + 1)
        } else if work.raw.terminals.is_empty() {
            Cursor::CohortCount(0)
        } else {
            Cursor::TerminalLength {
                terminal: 0,
                byte: 0,
            }
        };
        Ok(false)
    }

    pub(super) fn handle_terminallength(
        &mut self,
        terminal: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let key = &work.raw.terminals[terminal].key;
        if byte == 0 {
            work.terminal_roles.push(work.raw.terminals[terminal].role);
            work.digest
                .update([role_tag(work.raw.terminals[terminal].role)]);
        }
        if byte == 0 && terminal > 0 {
            work.cursor = Cursor::CheckTerminalLength {
                terminal,
                previous: 0,
            };
            return Ok(false);
        }
        check_len(
            &self.caps,
            ResourceKind::PreparedIdentityBytes,
            key.as_bytes().len(),
        )?;
        if key.as_bytes().is_empty() {
            return Err(PreparationInputError::EmptyTerminalKey { terminal }.into());
        }
        let value = (key.as_bytes().len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::TerminalLength {
                terminal,
                byte: byte + 1,
            }
        } else {
            Cursor::TerminalKey { terminal, byte: 0 }
        };
        Ok(false)
    }

    pub(super) fn handle_terminalkey(
        &mut self,
        terminal: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if byte == 0 {
            add_prepared_bytes(
                &self.caps,
                &mut work.prepared_bytes,
                work.raw.terminals[terminal].key.as_bytes().len(),
            )?;
        }
        work.digest
            .update([work.raw.terminals[terminal].key.as_bytes()[byte]]);
        work.cursor = if byte + 1 < work.raw.terminals[terminal].key.as_bytes().len() {
            Cursor::TerminalKey {
                terminal,
                byte: byte + 1,
            }
        } else if terminal + 1 < work.raw.terminals.len() {
            Cursor::TerminalLength {
                terminal: terminal + 1,
                byte: 0,
            }
        } else {
            Cursor::CohortCount(0)
        };
        Ok(false)
    }

    pub(super) fn handle_checkterminallength(&mut self, terminal: usize, previous: usize) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        let current = work.raw.terminals[terminal].key.as_bytes();
        let prior = work.raw.terminals[previous].key.as_bytes();
        if current.len() == prior.len() && !current.is_empty() {
            work.cursor = Cursor::CheckTerminalBytes {
                terminal,
                previous,
                byte: 0,
            };
        } else if previous + 1 < terminal {
            work.cursor = Cursor::CheckTerminalLength {
                terminal,
                previous: previous + 1,
            };
        } else {
            work.cursor = Cursor::TerminalLengthValidated { terminal, byte: 0 };
        }
        false
    }

    pub(super) fn handle_checkterminalbytes(
        &mut self,
        terminal: usize,
        previous: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let current = work.raw.terminals[terminal].key.as_bytes();
        let prior = work.raw.terminals[previous].key.as_bytes();
        if current[byte] != prior[byte] {
            work.cursor = if previous + 1 < terminal {
                Cursor::CheckTerminalLength {
                    terminal,
                    previous: previous + 1,
                }
            } else {
                Cursor::TerminalLengthValidated { terminal, byte: 0 }
            };
        } else if byte + 1 < current.len() {
            work.cursor = Cursor::CheckTerminalBytes {
                terminal,
                previous,
                byte: byte + 1,
            };
        } else {
            return Err(PreparationInputError::DuplicateTerminalKey {
                first: previous,
                duplicate: terminal,
            }
            .into());
        }
        Ok(false)
    }
}

const fn role_tag(role: TerminalRole) -> u8 {
    match role {
        TerminalRole::Normal => 0,
        TerminalRole::Recovery(edit) => match edit {
            super::preparation_input::RecoveryEdit::InsertMissing => 1,
            super::preparation_input::RecoveryEdit::ReplaceInvalid => 2,
            super::preparation_input::RecoveryEdit::SkipUnexpected => 3,
        },
    }
}
