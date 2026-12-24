//! Cursorized canonical encoding and validation of lexical cohorts.

use super::preparation_input::{
    Cursor, PreparationInputError, PrepareState, TerminalReferenceContext,
};
use super::preparation_limits::check_len;
use super::{Phase, PreparationFailure, ResourceKind};
use sha2::Digest;

impl<K> super::prepare::PrepareSession<K> {
    pub(super) fn handle_cohortcount(&mut self, byte: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        check_len(&self.caps, ResourceKind::Cohorts, work.raw.cohorts.len())?;
        let value = (work.raw.cohorts.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::CohortCount(byte + 1)
        } else if work.raw.cohorts.is_empty() {
            Cursor::ProductionCount(0)
        } else {
            Cursor::CohortLength { cohort: 0, byte: 0 }
        };
        Ok(false)
    }

    pub(super) fn handle_cohortlength(
        &mut self,
        cohort: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let members = &work.raw.cohorts[cohort].members;
        if byte == 0 {
            self.caps.check(
                Phase::Preparation,
                ResourceKind::CohortMembers,
                work.total_cohort_members,
                members.len(),
                self.caps.total_cohort_members,
            )?;
            work.total_cohort_members += members.len();
        }
        let value = (members.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::CohortLength {
                cohort,
                byte: byte + 1,
            }
        } else if members.is_empty() {
            next_cohort(work.raw.cohorts.len(), cohort)
        } else {
            Cursor::CohortMember {
                cohort,
                member: 0,
                byte: 0,
            }
        };
        Ok(false)
    }

    pub(super) fn handle_cohortmember(
        &mut self,
        cohort: usize,
        member: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let members = &work.raw.cohorts[cohort].members;
        let terminal = members[member];
        if byte == 0 {
            if terminal.0 as usize >= work.raw.terminals.len() {
                return Err(PreparationInputError::UnknownTerminal {
                    terminal,
                    terminal_count: work.raw.terminals.len(),
                    context: TerminalReferenceContext::CohortMember { cohort, member },
                }
                .into());
            }
            if member > 0 && members[member - 1] >= terminal {
                return Err(PreparationInputError::NonCanonicalCohortMembers {
                    cohort,
                    previous: members[member - 1],
                    next: terminal,
                }
                .into());
            }
        }
        let value = u64::from(terminal.0).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::CohortMember {
                cohort,
                member,
                byte: byte + 1,
            }
        } else if member + 1 < members.len() {
            Cursor::CohortMember {
                cohort,
                member: member + 1,
                byte: 0,
            }
        } else {
            next_cohort(work.raw.cohorts.len(), cohort)
        };
        Ok(false)
    }
}

const fn next_cohort(count: usize, cohort: usize) -> Cursor {
    if cohort + 1 < count {
        Cursor::CohortLength {
            cohort: cohort + 1,
            byte: 0,
        }
    } else {
        Cursor::ProductionCount(0)
    }
}
