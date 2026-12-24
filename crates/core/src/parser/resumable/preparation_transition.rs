use super::preparation_input::{Cursor, PrepareState};
use super::{Phase, PreparationFailure, charge};

impl<K> super::prepare::PrepareSession<K> {
    pub(crate) fn transition(&mut self) -> Result<bool, PreparationFailure> {
        if !matches!(self.state, PrepareState::Running(_)) {
            return Ok(true);
        }
        charge(&self.caps, &mut self.usage, Phase::Preparation)?;
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let cursor = std::mem::replace(&mut work.cursor, Cursor::Finish);
        match cursor {
            Cursor::Header(byte) => Ok(self.handle_header(byte)),
            Cursor::Start(byte) => self.handle_start(byte),
            Cursor::PolicyLength(byte) => self.handle_policylength(byte),
            Cursor::Policy(index) => Ok(self.handle_policy(index)),
            Cursor::TerminalCount(byte) => self.handle_terminalcount(byte),
            Cursor::TerminalLength { terminal, byte } => self.handle_terminallength(terminal, byte),
            Cursor::TerminalKey { terminal, byte } => self.handle_terminalkey(terminal, byte),
            Cursor::CheckTerminalLength { terminal, previous } => {
                Ok(self.handle_checkterminallength(terminal, previous))
            }
            Cursor::CheckTerminalBytes {
                terminal,
                previous,
                byte,
            } => self.handle_checkterminalbytes(terminal, previous, byte),
            Cursor::CohortCount(byte) => self.handle_cohortcount(byte),
            Cursor::CohortLength { cohort, byte } => self.handle_cohortlength(cohort, byte),
            Cursor::CohortMember {
                cohort,
                member,
                byte,
            } => self.handle_cohortmember(cohort, member, byte),
            Cursor::TerminalLengthValidated { terminal, byte } => {
                self.handle_terminallengthvalidated(terminal, byte)
            }
            Cursor::ProductionCount(byte) => self.handle_productioncount(byte),
            Cursor::ProductionLhs { production, byte } => {
                self.handle_productionlhs(production, byte)
            }
            Cursor::ProductionRhsLength { production, byte } => {
                self.handle_productionrhslength(production, byte)
            }
            Cursor::SymbolTag { production, symbol } => self.handle_symboltag(production, symbol),
            Cursor::SymbolId {
                production,
                symbol,
                byte,
            } => Ok(self.handle_symbolid(production, symbol, byte)),
            Cursor::AllocateGroups { next, total } => self.handle_allocategroups(next, total),
            Cursor::CountGroups(index) => self.handle_countgroups(index),
            Cursor::ReserveGroups(index) => self.handle_reservegroups(index),
            Cursor::IndexGroups(index) => self.handle_indexgroups(index),
            Cursor::ReleaseGroupCounts => Ok(self.handle_releasegroupcounts()),
            Cursor::Finish => Ok(self.handle_finish()),
        }
    }
}
