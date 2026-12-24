use super::forest::{DenseGrammar, DenseProduction, DenseSymbol};
use super::lattice::TerminalId;
use super::preparation_input::{
    Cursor, PreparationInputError, PrepareState, RawSymbol, TerminalReferenceContext,
};
use super::preparation_limits::{
    allocation_failure, check_id, check_len, failure, next_production,
};
use super::prepared_language::PreparedTextLanguage;
use super::{Phase, PreparationFailure, PreparedLanguageId, ResourceKind};
use sha2::Digest;
use std::marker::PhantomData;
use std::sync::Arc;

impl<K> super::prepare::PrepareSession<K> {
    pub(super) fn handle_terminallengthvalidated(
        &mut self,
        terminal: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let key = &work.raw.terminals[terminal].key;
        check_len(
            &self.caps,
            ResourceKind::PreparedIdentityBytes,
            key.as_bytes().len(),
        )?;
        let value = (key.as_bytes().len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::TerminalLengthValidated {
                terminal,
                byte: byte + 1,
            }
        } else {
            Cursor::TerminalKey { terminal, byte: 0 }
        };
        Ok(false)
    }

    pub(super) fn handle_productioncount(
        &mut self,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        check_len(
            &self.caps,
            ResourceKind::Productions,
            work.raw.productions.len(),
        )?;
        if byte == 0 {
            work.dense_productions
                .try_reserve_exact(work.raw.productions.len())
                .map_err(|_| {
                    allocation_failure(self.caps.productions, 0, work.raw.productions.len())
                })?;
        }
        let value = (work.raw.productions.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        work.cursor = if byte + 1 < value.len() {
            Cursor::ProductionCount(byte + 1)
        } else if work.raw.productions.is_empty() {
            Cursor::AllocateGroups { next: 0, total: 0 }
        } else {
            Cursor::ProductionLhs {
                production: 0,
                byte: 0,
            }
        };
        Ok(false)
    }

    pub(super) fn handle_productionlhs(
        &mut self,
        production: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let item = &work.raw.productions[production];
        check_id(&self.caps, item.lhs.0 as usize)?;
        let value = u64::from(item.lhs.0).to_le_bytes();
        work.digest.update([value[byte]]);
        if byte == 0 {
            work.dense_productions.push(DenseProduction {
                lhs: item.lhs.0,
                rhs: Vec::new(),
            });
            work.max_nonterminal = work.max_nonterminal.max(item.lhs.0 as usize);
        }
        work.cursor = if byte + 1 < value.len() {
            Cursor::ProductionLhs {
                production,
                byte: byte + 1,
            }
        } else {
            Cursor::ProductionRhsLength {
                production,
                byte: 0,
            }
        };
        Ok(false)
    }

    pub(super) fn handle_productionrhslength(
        &mut self,
        production: usize,
        byte: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let item = &work.raw.productions[production];
        if byte == 0 {
            self.caps.check(
                Phase::Preparation,
                ResourceKind::RhsSymbols,
                work.total_rhs,
                item.rhs.len(),
                self.caps.total_rhs_symbols,
            )?;
            work.total_rhs += item.rhs.len();
        }
        check_len(&self.caps, ResourceKind::RhsSymbols, item.rhs.len())?;
        let value = (item.rhs.len() as u64).to_le_bytes();
        work.digest.update([value[byte]]);
        if byte == 0 {
            work.dense_productions[production]
                .rhs
                .try_reserve(item.rhs.len())
                .map_err(|_| allocation_failure(self.caps.total_rhs_symbols, 0, item.rhs.len()))?;
        }
        work.cursor = if byte + 1 < value.len() {
            Cursor::ProductionRhsLength {
                production,
                byte: byte + 1,
            }
        } else if item.rhs.is_empty() {
            next_production(&work.raw, production)
        } else {
            Cursor::SymbolTag {
                production,
                symbol: 0,
            }
        };
        Ok(false)
    }

    pub(super) fn handle_symboltag(
        &mut self,
        production: usize,
        symbol: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let item = &work.raw.productions[production];
        let raw = item.rhs[symbol];
        let (tag, id) = match raw {
            RawSymbol::Nonterminal(id) => {
                check_id(&self.caps, id.0 as usize)?;
                work.max_nonterminal = work.max_nonterminal.max(id.0 as usize);
                (0, id.0)
            }
            RawSymbol::Terminal(id) => {
                if id.0 as usize >= work.raw.terminals.len() {
                    return Err(PreparationInputError::UnknownTerminal {
                        terminal: id,
                        terminal_count: work.raw.terminals.len(),
                        context: TerminalReferenceContext::ProductionSymbol { production, symbol },
                    }
                    .into());
                }
                (1, id.0)
            }
        };
        work.digest.update([tag]);
        work.dense_productions[production].rhs.push(if tag == 0 {
            DenseSymbol::Nonterminal(id)
        } else {
            DenseSymbol::Terminal(TerminalId(id))
        });
        work.cursor = Cursor::SymbolId {
            production,
            symbol,
            byte: 0,
        };
        Ok(false)
    }

    pub(super) fn handle_symbolid(
        &mut self,
        production: usize,
        symbol: usize,
        byte: usize,
    ) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        let raw = work.raw.productions[production].rhs[symbol];
        let id = match raw {
            RawSymbol::Nonterminal(id) => u64::from(id.0),
            RawSymbol::Terminal(id) => u64::from(id.0),
        }
        .to_le_bytes();
        work.digest.update([id[byte]]);
        work.cursor = if byte + 1 < id.len() {
            Cursor::SymbolId {
                production,
                symbol,
                byte: byte + 1,
            }
        } else if symbol + 1 < work.raw.productions[production].rhs.len() {
            Cursor::SymbolTag {
                production,
                symbol: symbol + 1,
            }
        } else {
            next_production(&work.raw, production)
        };
        false
    }

    pub(super) fn handle_allocategroups(
        &mut self,
        next: usize,
        total: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        let target = if total == 0 {
            let target = work.max_nonterminal.checked_add(1).ok_or_else(|| {
                failure(
                    &self.caps,
                    ResourceKind::PreparedIndexEntries,
                    work.max_nonterminal,
                    1,
                )
            })?;
            check_len(&self.caps, ResourceKind::PreparedIndexEntries, target)?;
            work.groups
                .try_reserve_exact(target)
                .map_err(|_| allocation_failure(self.caps.prepared_index_entries, 0, target))?;
            work.group_counts
                .try_reserve_exact(target)
                .map_err(|_| allocation_failure(self.caps.prepared_index_entries, 0, target))?;
            target
        } else {
            total
        };
        if next < target {
            self.caps.check(
                Phase::Preparation,
                ResourceKind::PreparedIndexEntries,
                work.index_entries,
                1,
                self.caps.prepared_index_entries,
            )?;
            work.groups.push(Vec::new());
            work.group_counts.push(0);
            work.index_entries += 1;
            work.cursor = Cursor::AllocateGroups {
                next: next + 1,
                total: target,
            };
        } else {
            work.cursor = Cursor::CountGroups(0);
        }
        Ok(false)
    }

    pub(super) fn handle_countgroups(&mut self, index: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if index < work.dense_productions.len() {
            let lhs = work.dense_productions[index].lhs as usize;
            work.group_counts[lhs] = work.group_counts[lhs].checked_add(1).ok_or_else(|| {
                failure(
                    &self.caps,
                    ResourceKind::PreparedIndexEntries,
                    work.group_counts[lhs],
                    1,
                )
            })?;
            work.cursor = Cursor::CountGroups(index + 1);
        } else {
            work.cursor = Cursor::ReserveGroups(0);
        }
        Ok(false)
    }

    pub(super) fn handle_reservegroups(
        &mut self,
        index: usize,
    ) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if index < work.groups.len() {
            let count = work.group_counts[index];
            work.groups[index]
                .try_reserve_exact(count)
                .map_err(|_| allocation_failure(self.caps.prepared_index_entries, 0, count))?;
            work.cursor = Cursor::ReserveGroups(index + 1);
        } else {
            work.cursor = Cursor::IndexGroups(0);
        }
        Ok(false)
    }

    pub(super) fn handle_indexgroups(&mut self, index: usize) -> Result<bool, PreparationFailure> {
        let PrepareState::Running(work) = &mut self.state else {
            return Ok(true);
        };
        if index < work.dense_productions.len() {
            let lhs = work.dense_productions[index].lhs as usize;
            self.caps.check(
                Phase::Preparation,
                ResourceKind::PreparedIndexEntries,
                work.index_entries,
                1,
                self.caps.prepared_index_entries,
            )?;
            work.groups[lhs].push(index);
            work.index_entries += 1;
            work.cursor = Cursor::IndexGroups(index + 1);
        } else {
            work.cursor = Cursor::ReleaseGroupCounts;
        }
        Ok(false)
    }

    pub(super) fn handle_releasegroupcounts(&mut self) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        if work.group_counts.pop().is_some() {
            work.cursor = Cursor::ReleaseGroupCounts;
        } else {
            work.cursor = Cursor::Finish;
        }
        false
    }

    pub(super) fn handle_finish(&mut self) -> bool {
        let PrepareState::Running(work) = &mut self.state else {
            return true;
        };
        let mut id = [0; 32];
        id.copy_from_slice(&work.digest.clone().finalize());
        let state = std::mem::replace(
            &mut self.state,
            PrepareState::Failed {
                error: PreparationFailure::Resource(failure(
                    &self.caps,
                    ResourceKind::Transitions,
                    self.usage.transitions,
                    0,
                )),
                retained: None,
            },
        );
        let PrepareState::Running(work) = state else {
            unreachable!("running state checked above")
        };
        let start = work.raw.start.0;
        let terminal_count = work.raw.terminals.len();
        let terminal_roles: Arc<[super::preparation_input::TerminalRole]> =
            work.terminal_roles.into();
        let raw = Arc::new(work.raw);
        self.state = PrepareState::Completed(PreparedTextLanguage {
            dense: Arc::new(DenseGrammar {
                start,
                productions: work.dense_productions,
                productions_by_lhs: work.groups,
                terminal_roles,
            }),
            terminal_count,
            id: PreparedLanguageId(id),
            raw,
            marker: PhantomData,
        });
        true
    }
}
