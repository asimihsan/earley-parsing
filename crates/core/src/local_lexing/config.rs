// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use thiserror::Error;

use crate::TokenKind;
use crate::grammar::{Grammar, Symbol};
use crate::hasher::{HashMap, HashSet};

use super::TerminalTier;
use super::selector::SelectorMeta;

/// Track B trivia behavior for text-mode local lexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriviaMode {
    /// Trivia skipping is disabled.
    Disabled,
    /// Enable deterministic trivia skipping via position canonicalization (`canon(k)`).
    ///
    /// This is the local-lexing plan's **Track B** approach. For a more
    /// semantics-honest alternative where trivia remains visible in the grammar,
    /// use **Track A** via [`crate::grammar::transform::inject_layout`].
    Canonicalize,
}

/// User-facing trivia configuration (in terms of token kinds `K`).
#[derive(Debug, Clone)]
pub struct TriviaConfig<K>
where
    K: TokenKind,
{
    /// Enable/disable Track B canonicalization.
    pub mode: TriviaMode,
    /// Terminals that should be treated as trivia when canonicalization is enabled.
    ///
    /// These terminals do **not** need to appear in the grammar.
    pub terminals: Vec<K>,
}

impl<K> Default for TriviaConfig<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            mode: TriviaMode::Disabled,
            terminals: Vec::new(),
        }
    }
}

/// User-facing lexing configuration (expressed in terminal kinds `K`).
#[derive(Debug, Clone)]
pub struct LexConfig<K>
where
    K: TokenKind,
{
    /// Terminals always considered at every position.
    pub global: Vec<K>,
    /// Cohorts (mutually competing terminal families).
    pub cohorts: Vec<Vec<K>>,
    /// Per-terminal priority (larger wins). Unspecified terminals default to `0`.
    pub priorities: Vec<(K, u32)>,
    /// Error-tier terminals (recovery-only).
    ///
    /// These terminals are:
    /// - ignored in Strict mode (Pass A),
    /// - enabled only in the recovery pass (Pass B) when `TextParseMode::RecoveryEnabled` is used.
    pub error_terminals: Vec<K>,
    /// Trivia handling configuration (Track B canonicalization).
    pub trivia: TriviaConfig<K>,
}

impl<K> Default for LexConfig<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            global: Vec::new(),
            cohorts: Vec::new(),
            priorities: Vec::new(),
            error_terminals: Vec::new(),
            trivia: TriviaConfig::default(),
        }
    }
}

impl<K> LexConfig<K>
where
    K: TokenKind,
{
    /// Parser precedence for skipped trivia of this grammar: higher priority,
    /// then earlier compiled terminal order. A source-layout consumer scans
    /// these kinds and chooses the longest match before this tie order.
    ///
    /// # Errors
    /// Returns the same configuration error the text parser would report.
    pub fn canonical_trivia_precedence(
        &self,
        grammar: &Grammar<K>,
    ) -> Result<Vec<K>, LexConfigError<K>> {
        if self.trivia.mode != TriviaMode::Canonicalize {
            return Ok(Vec::new());
        }
        let compiled = CompiledLex::compile(grammar, self)?;
        let mut trivia = compiled.policy.trivia.clone();
        trivia.sort_by_key(|id| {
            (
                std::cmp::Reverse(compiled.selector_meta.priority_by_order[id.0 as usize]),
                id.0,
            )
        });
        Ok(trivia
            .into_iter()
            .map(|id| compiled.kinds_by_id[id.0 as usize])
            .collect())
    }
}

/// Configuration compilation errors (invalid cohorts, unknown terminals, etc.).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LexConfigError<K>
where
    K: TokenKind,
{
    /// The configuration references a terminal kind that is not present in the grammar
    /// and is not declared as trivia.
    #[error("lex config references terminal not present in grammar or trivia: {kind}")]
    UnknownTerminal {
        /// The unknown terminal kind.
        kind: K,
    },

    /// A single cohort lists the same terminal kind more than once.
    #[error("cohort contains duplicate terminal: {kind}")]
    DuplicateTerminalInCohort {
        /// The duplicate terminal kind.
        kind: K,
    },

    /// A terminal kind appears in more than one cohort.
    #[error("terminal appears in multiple cohorts: {kind}")]
    TerminalInMultipleCohorts {
        /// The terminal kind that appears in multiple cohorts.
        kind: K,
    },

    /// The priorities list includes the same terminal kind more than once.
    #[error("priorities list contains duplicate entry for terminal: {kind}")]
    DuplicatePriority {
        /// The terminal kind that appears more than once in `LexConfig::priorities`.
        kind: K,
    },

    /// The error terminals list includes the same terminal kind more than once.
    #[error("error terminals list contains duplicate terminal: {kind}")]
    DuplicateErrorTerminal {
        /// The terminal kind that appears more than once in `LexConfig::error_terminals`.
        kind: K,
    },

    /// A cohort was declared but contains no terminals.
    #[error("cohort must not be empty")]
    EmptyCohort,

    /// The trivia terminals list includes the same terminal kind more than once.
    #[error("trivia terminals list contains duplicate terminal: {kind}")]
    DuplicateTriviaTerminal {
        /// The terminal kind that appears more than once in `TriviaConfig::terminals`.
        kind: K,
    },

    /// The grammar contains more distinct terminals than can be represented by `TerminalId(u32)`.
    #[error(
        "grammar contains too many distinct terminals ({count}); maximum is {}",
        u32::MAX
    )]
    TooManyTerminals {
        /// Number of distinct terminals discovered in the grammar.
        count: usize,
    },
}

// -----------------------------------------------------------------------------
// Internal driver-facing types (TerminalId-keyed hot paths).
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TerminalId(pub(crate) u32);

type TerminalMap<K> = HashMap<K, TerminalId>;
type GrammarTerminals<K> = (Vec<K>, TerminalMap<K>);
type CompiledCohorts = (Vec<Vec<TerminalId>>, Vec<Option<usize>>);

#[derive(Debug, Clone)]
pub struct LexPolicy {
    pub(crate) global: Vec<TerminalId>,
    pub(crate) cohorts: Vec<Vec<TerminalId>>,
    pub(crate) cohort_of: Vec<Option<usize>>,
    pub(crate) tier_by_terminal: Vec<TerminalTier>,
    pub(crate) trivia_mode: TriviaMode,
    pub(crate) trivia: Vec<TerminalId>,
    pub(crate) trivia_to_consider: Vec<TerminalId>,
    pub(crate) is_trivia: Vec<bool>,
}

#[derive(Debug, Clone)]
pub struct CompiledLex<K>
where
    K: TokenKind,
{
    pub(crate) kinds_by_id: Vec<K>,
    pub(crate) id_of_kind: HashMap<K, TerminalId>,
    pub(crate) policy: LexPolicy,
    pub(crate) selector_meta: SelectorMeta<K>,
}

impl<K> CompiledLex<K>
where
    K: TokenKind,
{
    fn next_terminal_id(kinds_by_id: &[K]) -> Result<TerminalId, LexConfigError<K>> {
        let id_u32 =
            u32::try_from(kinds_by_id.len()).map_err(|_| LexConfigError::TooManyTerminals {
                count: kinds_by_id.len(),
            })?;
        Ok(TerminalId(id_u32))
    }

    fn insert_terminal_if_missing(
        kinds_by_id: &mut Vec<K>,
        id_of_kind: &mut HashMap<K, TerminalId>,
        kind: &K,
    ) -> Result<TerminalId, LexConfigError<K>> {
        if let Some(&id) = id_of_kind.get(kind) {
            return Ok(id);
        }

        let id = Self::next_terminal_id(kinds_by_id)?;
        kinds_by_id.push(*kind);
        id_of_kind.insert(*kind, id);
        Ok(id)
    }

    fn collect_grammar_terminals(
        grammar: &Grammar<K>,
    ) -> Result<GrammarTerminals<K>, LexConfigError<K>> {
        let mut kinds_by_id: Vec<K> = Vec::new();
        let mut id_of_kind: TerminalMap<K> = HashMap::default();
        for prod in &grammar.productions {
            for sym in &prod.rhs {
                if let Symbol::T(kind) = sym {
                    let _ =
                        Self::insert_terminal_if_missing(&mut kinds_by_id, &mut id_of_kind, kind)?;
                }
            }
        }
        Ok((kinds_by_id, id_of_kind))
    }

    fn collect_trivia_kinds(config: &LexConfig<K>) -> Result<Vec<K>, LexConfigError<K>> {
        let mut seen: HashSet<K> = HashSet::default();
        let mut trivia_kinds: Vec<K> = Vec::new();
        for kind in &config.trivia.terminals {
            if !seen.insert(*kind) {
                return Err(LexConfigError::DuplicateTriviaTerminal { kind: *kind });
            }
            trivia_kinds.push(*kind);
        }
        Ok(trivia_kinds)
    }

    fn insert_trivia_terminals(
        kinds_by_id: &mut Vec<K>,
        id_of_kind: &mut HashMap<K, TerminalId>,
        trivia_kinds: &[K],
    ) -> Result<(), LexConfigError<K>> {
        for kind in trivia_kinds {
            let _ = Self::insert_terminal_if_missing(kinds_by_id, id_of_kind, kind)?;
        }
        Ok(())
    }

    fn compile_global(
        id_of_kind: &HashMap<K, TerminalId>,
        global: &[K],
    ) -> Result<Vec<TerminalId>, LexConfigError<K>> {
        let mut ids: Vec<TerminalId> = Vec::new();
        for kind in global {
            let Some(&id) = id_of_kind.get(kind) else {
                return Err(LexConfigError::UnknownTerminal { kind: *kind });
            };
            ids.push(id);
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    fn compile_cohorts(
        id_of_kind: &HashMap<K, TerminalId>,
        cohorts: &[Vec<K>],
        num_terminals: usize,
    ) -> Result<CompiledCohorts, LexConfigError<K>> {
        let mut cohort_of: Vec<Option<usize>> = vec![None; num_terminals];
        let mut out: Vec<Vec<TerminalId>> = Vec::new();
        let mut seen_in_any_cohort: HashSet<TerminalId> = HashSet::default();

        for cohort in cohorts {
            if cohort.is_empty() {
                return Err(LexConfigError::EmptyCohort);
            }

            let mut ids: Vec<TerminalId> = Vec::with_capacity(cohort.len());
            let mut seen_in_this: HashSet<TerminalId> = HashSet::default();

            for kind in cohort {
                let Some(&id) = id_of_kind.get(kind) else {
                    return Err(LexConfigError::UnknownTerminal { kind: *kind });
                };
                if !seen_in_this.insert(id) {
                    return Err(LexConfigError::DuplicateTerminalInCohort { kind: *kind });
                }
                if seen_in_any_cohort.contains(&id) {
                    return Err(LexConfigError::TerminalInMultipleCohorts { kind: *kind });
                }
                ids.push(id);
            }

            ids.sort_unstable();
            let cohort_index = out.len();
            for &id in &ids {
                seen_in_any_cohort.insert(id);
                cohort_of[id.0 as usize] = Some(cohort_index);
            }
            out.push(ids);
        }

        Ok((out, cohort_of))
    }

    fn compile_trivia_ids(
        id_of_kind: &HashMap<K, TerminalId>,
        trivia_kinds: &[K],
    ) -> Result<Vec<TerminalId>, LexConfigError<K>> {
        let mut trivia: Vec<TerminalId> = Vec::new();
        for kind in trivia_kinds {
            let Some(&id) = id_of_kind.get(kind) else {
                return Err(LexConfigError::UnknownTerminal { kind: *kind });
            };
            trivia.push(id);
        }
        trivia.sort_unstable();
        trivia.dedup();
        Ok(trivia)
    }

    fn compile_trivia_policy(
        trivia: &[TerminalId],
        cohorts: &[Vec<TerminalId>],
        cohort_of: &[Option<usize>],
        num_terminals: usize,
    ) -> (Vec<TerminalId>, Vec<bool>) {
        let mut trivia_to_consider_set: HashSet<TerminalId> = HashSet::default();
        for tid in trivia {
            trivia_to_consider_set.insert(*tid);
            if let Some(Some(cohort_idx)) = cohort_of.get(tid.0 as usize) {
                for &member in &cohorts[*cohort_idx] {
                    trivia_to_consider_set.insert(member);
                }
            }
        }
        let mut trivia_to_consider: Vec<TerminalId> = trivia_to_consider_set.into_iter().collect();
        trivia_to_consider.sort_unstable();

        let mut is_trivia: Vec<bool> = vec![false; num_terminals];
        for tid in trivia {
            is_trivia[tid.0 as usize] = true;
        }

        (trivia_to_consider, is_trivia)
    }

    fn compile_priorities(
        id_of_kind: &HashMap<K, TerminalId>,
        priorities: &[(K, u32)],
        num_terminals: usize,
    ) -> Result<Vec<u32>, LexConfigError<K>> {
        let mut priority_by_order = vec![0u32; num_terminals];
        let mut seen_prio: HashSet<TerminalId> = HashSet::default();
        for (kind, priority) in priorities {
            let Some(&id) = id_of_kind.get(kind) else {
                return Err(LexConfigError::UnknownTerminal { kind: *kind });
            };
            if !seen_prio.insert(id) {
                return Err(LexConfigError::DuplicatePriority { kind: *kind });
            }
            priority_by_order[id.0 as usize] = *priority;
        }
        Ok(priority_by_order)
    }

    fn compile_selector_meta(
        kinds_by_id: &[K],
        priority_by_order: Vec<u32>,
        tier_by_order: Vec<TerminalTier>,
    ) -> Result<SelectorMeta<K>, LexConfigError<K>> {
        let mut order_of: HashMap<K, u32> = HashMap::default();
        for (idx, kind) in kinds_by_id.iter().enumerate() {
            let ord = u32::try_from(idx).map_err(|_| LexConfigError::TooManyTerminals {
                count: kinds_by_id.len(),
            })?;
            order_of.insert(*kind, ord);
        }

        Ok(SelectorMeta {
            order_of,
            priority_by_order,
            tier_by_order,
        })
    }

    fn compile_tiers(
        id_of_kind: &HashMap<K, TerminalId>,
        error_terminals: &[K],
        num_terminals: usize,
    ) -> Result<Vec<TerminalTier>, LexConfigError<K>> {
        let mut tier_by_terminal: Vec<TerminalTier> = vec![TerminalTier::Normal; num_terminals];
        let mut seen: HashSet<TerminalId> = HashSet::default();

        for kind in error_terminals {
            let Some(&id) = id_of_kind.get(kind) else {
                return Err(LexConfigError::UnknownTerminal { kind: *kind });
            };
            if !seen.insert(id) {
                return Err(LexConfigError::DuplicateErrorTerminal { kind: *kind });
            }
            tier_by_terminal[id.0 as usize] = TerminalTier::Error;
        }

        Ok(tier_by_terminal)
    }

    pub(crate) fn compile(
        grammar: &Grammar<K>,
        config: &LexConfig<K>,
    ) -> Result<Self, LexConfigError<K>> {
        let (mut kinds_by_id, mut id_of_kind) = Self::collect_grammar_terminals(grammar)?;
        let trivia_kinds = Self::collect_trivia_kinds(config)?;
        Self::insert_trivia_terminals(&mut kinds_by_id, &mut id_of_kind, &trivia_kinds)?;

        let global = Self::compile_global(&id_of_kind, &config.global)?;
        let (cohorts, cohort_of) =
            Self::compile_cohorts(&id_of_kind, &config.cohorts, kinds_by_id.len())?;
        let trivia = Self::compile_trivia_ids(&id_of_kind, &trivia_kinds)?;
        let (trivia_to_consider, is_trivia) =
            Self::compile_trivia_policy(&trivia, &cohorts, &cohort_of, kinds_by_id.len());
        let tier_by_terminal =
            Self::compile_tiers(&id_of_kind, &config.error_terminals, kinds_by_id.len())?;

        let policy = LexPolicy {
            global,
            cohorts,
            cohort_of,
            tier_by_terminal: tier_by_terminal.clone(),
            trivia_mode: config.trivia.mode,
            trivia,
            trivia_to_consider,
            is_trivia,
        };

        let priority_by_order =
            Self::compile_priorities(&id_of_kind, &config.priorities, kinds_by_id.len())?;
        let selector_meta =
            Self::compile_selector_meta(&kinds_by_id, priority_by_order, tier_by_terminal)?;

        Ok(Self {
            kinds_by_id,
            id_of_kind,
            policy,
            selector_meta,
        })
    }
}
