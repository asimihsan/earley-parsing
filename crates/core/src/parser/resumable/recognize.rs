//! Bounded Earley recognition over a prepared numeric grammar.
#![allow(clippy::redundant_pub_crate)]
use super::forest::{
    DenseGrammar, DenseSymbol, ForestAtom, ForestBacklink, ForestBacklinkEntry, ForestInput,
    ForestState, LeoForest, StateId,
};
use super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use crate::TokenKind;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

pub use super::lattice::{BoundedTokenLattice, TerminalId, TokenEdge};
use super::recognition_types::{
    CompletionChain, CompletionIndexKey, CompletionLink, HashMap, HashSet, NullableWork,
    QueueEntry, RecognitionColumn, RecognitionPass, RecognitionScratch, RuntimeItem,
};
#[path = "recognition_leo.rs"]
mod recognition_leo;
pub(super) use recognition_leo::LeoMemo;
use recognition_leo::LeoPath;
#[path = "recognition_nullable.rs"]
mod recognition_nullable;
#[path = "recognition_runtime_storage.rs"]
mod recognition_runtime_storage;
pub use super::recognition_types::{
    LeoMode, Recognition, RecognitionDisposition, RecognitionRejection, RecognitionStrategy,
    SessionConstructionError,
};
#[derive(Debug)]
enum RecognitionPhase {
    Seed {
        cursor: usize,
    },
    Process,
    Predict {
        state: StateId,
        cursor: usize,
    },
    Scan {
        state: StateId,
        cursor: usize,
    },
    Complete {
        state: StateId,
        cursor: Option<usize>,
    },
    LeoFind {
        state: StateId,
        key: CompletionIndexKey,
    },
    LeoStore {
        state: StateId,
        path: Option<LeoPath>,
    },
    LeoApply {
        state: StateId,
        path: LeoPath,
    },
    Advance,
    Finish,
}
#[derive(Debug)]
pub(crate) struct RecognitionRuntime<K: TokenKind> {
    grammar: Arc<DenseGrammar>,
    lattice: BoundedTokenLattice<K>,
    column: RecognitionColumn,
    pending_columns: HashMap<usize, RecognitionColumn>,
    pending_positions: BinaryHeap<Reverse<usize>>,
    queue_entries: Vec<QueueEntry>,
    free_queue_entry: Option<usize>,
    states: Vec<ForestState>,
    backlink_entries: Vec<ForestBacklinkEntry>,
    // Lookup-only indexes. Arena links determine processing and candidate order.
    additional_backlinks: HashSet<(StateId, ForestBacklink)>,
    roots: Vec<StateId>,
    packed_edges: usize,
    position: usize,
    phase: RecognitionPhase,
    pass: RecognitionPass,
    nullable_completions: HashMap<CompletionIndexKey, CompletionChain>,
    waiters: HashMap<CompletionIndexKey, CompletionChain>,
    nullable_completion_links: Vec<CompletionLink>,
    waiter_links: Vec<CompletionLink>,
    nullable_work: Vec<NullableWork>,
    nullable_work_cursor: usize,
    leo_enabled: bool,
    leo_forest: LeoForest,
    leo_memo: LeoMemo,
}
impl<K: TokenKind> RecognitionRuntime<K> {
    pub(crate) fn new(
        grammar: Arc<DenseGrammar>,
        lattice: BoundedTokenLattice<K>,
        caps: &ParseCapProfile,
        pass: RecognitionPass,
        leo: LeoMode,
    ) -> Result<Self, ResourceFailure> {
        caps.check(
            Phase::Recognition,
            ResourceKind::Positions,
            lattice.source_len(),
            1,
            caps.positions,
        )?;
        // Caps constrain admitted logical entries, not eager allocation sizes.
        // Each insertion reserves fallibly before growing its collection.
        let queue_entries = Vec::new();
        let states = Vec::new();
        let additional_backlinks = HashSet::default();
        let backlink_entries = Vec::new();
        let roots = Vec::new();
        let nullable_completions = HashMap::default();
        let waiters = HashMap::default();
        let nullable_completion_links = Vec::new();
        let waiter_links = Vec::new();
        let nullable_work = Vec::new();
        Ok(Self {
            grammar,
            lattice,
            column: RecognitionColumn::default(),
            pending_columns: HashMap::default(),
            pending_positions: BinaryHeap::new(),
            queue_entries,
            free_queue_entry: None,
            states,
            backlink_entries,
            additional_backlinks,
            roots,
            packed_edges: 0,
            position: 0,
            phase: RecognitionPhase::Seed { cursor: 0 },
            pass,
            nullable_completions,
            waiters,
            nullable_completion_links,
            waiter_links,
            nullable_work,
            nullable_work_cursor: 0,
            leo_enabled: leo == LeoMode::Enabled,
            leo_forest: LeoForest::default(),
            leo_memo: LeoMemo::default(),
        })
    }
    #[allow(clippy::too_many_lines)]
    pub(super) fn transition(&mut self, caps: &ParseCapProfile) -> Result<bool, ResourceFailure> {
        if self.nullable_work_cursor < self.nullable_work.len() {
            return self.process_nullable_work(caps);
        }
        let phase = std::mem::replace(&mut self.phase, RecognitionPhase::Process);
        match phase {
            RecognitionPhase::Seed { cursor } => {
                let ids = self
                    .grammar
                    .productions_by_lhs
                    .get(self.grammar.start as usize)
                    .map_or(&[][..], Vec::as_slice);
                if cursor == ids.len() {
                    self.phase = RecognitionPhase::Process;
                } else {
                    self.insert(
                        0,
                        RuntimeItem {
                            production: ids[cursor],
                            dot: 0,
                            origin: 0,
                            pass: self.pass,
                        },
                        ForestBacklink {
                            predecessor: None,
                            atom: None,
                        },
                        caps,
                    )?;
                    self.phase = RecognitionPhase::Seed { cursor: cursor + 1 };
                }
            }
            RecognitionPhase::Process => {
                if let Some(state) = self.pop_queue(self.position) {
                    let state_data = &self.states[state.0 as usize];
                    let item = RuntimeItem {
                        production: state_data.production,
                        dot: state_data.dot,
                        origin: state_data.origin,
                        pass: state_data.pass,
                    };
                    self.phase = match self.grammar.productions[item.production].rhs.get(item.dot) {
                        Some(DenseSymbol::Nonterminal(_)) => {
                            RecognitionPhase::Predict { state, cursor: 0 }
                        }
                        Some(DenseSymbol::Terminal(_)) => RecognitionPhase::Scan {
                            state,
                            cursor: self.first_edge_at(self.position),
                        },
                        None => self.begin_completion(state),
                    };
                } else {
                    self.phase = RecognitionPhase::Advance;
                }
            }
            RecognitionPhase::Predict { state, cursor } => {
                let state_data = &self.states[state.0 as usize];
                let item = RuntimeItem {
                    production: state_data.production,
                    dot: state_data.dot,
                    origin: state_data.origin,
                    pass: state_data.pass,
                };
                let DenseSymbol::Nonterminal(nonterminal) =
                    self.grammar.productions[item.production].rhs[item.dot]
                else {
                    self.phase = RecognitionPhase::Process;
                    return Ok(false);
                };
                let ids = self
                    .grammar
                    .productions_by_lhs
                    .get(nonterminal as usize)
                    .map_or(&[][..], Vec::as_slice);
                if cursor == ids.len() {
                    self.phase = RecognitionPhase::Process;
                } else {
                    self.insert(
                        self.position,
                        RuntimeItem {
                            production: ids[cursor],
                            dot: 0,
                            origin: self.position,
                            pass: self.pass,
                        },
                        ForestBacklink {
                            predecessor: None,
                            atom: None,
                        },
                        caps,
                    )?;
                    self.phase = RecognitionPhase::Predict {
                        state,
                        cursor: cursor + 1,
                    };
                }
            }
            RecognitionPhase::Scan { state, cursor } => {
                let state_data = &self.states[state.0 as usize];
                let item = RuntimeItem {
                    production: state_data.production,
                    dot: state_data.dot,
                    origin: state_data.origin,
                    pass: state_data.pass,
                };
                let DenseSymbol::Terminal(terminal) =
                    self.grammar.productions[item.production].rhs[item.dot]
                else {
                    self.phase = RecognitionPhase::Process;
                    return Ok(false);
                };
                // Edges are in canonical (start, end, terminal) order, so the
                // edges leaving this position are one contiguous run that
                // starts at the cursor `Process` seeded.
                let edge = self
                    .lattice
                    .edges()
                    .get(cursor)
                    .filter(|edge| edge.start == self.position)
                    .copied();
                if let Some(edge) = edge {
                    let admits = self.pass == RecognitionPass::Recovery
                        || self
                            .grammar
                            .terminal_roles
                            .get(edge.terminal.0 as usize)
                            .is_some_and(|role| {
                                matches!(role, super::preparation_input::TerminalRole::Normal)
                            });
                    if admits && edge.start == self.position && edge.terminal == terminal {
                        self.insert(
                            edge.end,
                            RuntimeItem {
                                production: item.production,
                                dot: item.dot + 1,
                                origin: item.origin,
                                pass: self.pass,
                            },
                            ForestBacklink {
                                predecessor: Some(state),
                                atom: Some(ForestAtom::Terminal(cursor)),
                            },
                            caps,
                        )?;
                    }
                    self.phase = RecognitionPhase::Scan {
                        state,
                        cursor: cursor + 1,
                    };
                } else {
                    self.phase = RecognitionPhase::Process;
                }
            }
            RecognitionPhase::Complete { state, cursor } => {
                let Some(waiting_cursor) = cursor else {
                    self.phase = RecognitionPhase::Process;
                    return Ok(false);
                };
                let waiting_id = self.waiter_links[waiting_cursor].state;
                let waiting = &self.states[waiting_id.0 as usize];
                self.insert(
                    self.position,
                    RuntimeItem {
                        production: waiting.production,
                        dot: waiting.dot + 1,
                        origin: waiting.origin,
                        pass: waiting.pass,
                    },
                    ForestBacklink {
                        predecessor: Some(waiting_id),
                        atom: Some(ForestAtom::Child(state)),
                    },
                    caps,
                )?;
                // Same-column completion can append another waiter during
                // insertion. Read the next link after that insertion.
                self.phase = RecognitionPhase::Complete {
                    state,
                    cursor: self.waiter_links[waiting_cursor].next,
                };
            }
            RecognitionPhase::LeoFind { state, key } => self.find_leo(state, key, caps)?,
            RecognitionPhase::LeoStore { state, path } => self.store_leo(state, path, caps)?,
            RecognitionPhase::LeoApply { state, path } => self.apply_leo(state, path, caps)?,
            RecognitionPhase::Advance => {
                if let Some(Reverse(position)) = self.pending_positions.pop() {
                    debug_assert!(position > self.position, "advance moves forward");
                    let Some(column) = self.pending_columns.remove(&position) else {
                        unreachable!("a scheduled offset owns a pending column");
                    };
                    self.column = column;
                    self.position = position;
                    self.phase = RecognitionPhase::Process;
                } else {
                    // Release the last sealed lookup before finishing or
                    // reseeding recovery at offset zero.
                    self.column = RecognitionColumn::default();
                    self.phase = RecognitionPhase::Finish;
                }
            }
            RecognitionPhase::Finish => return Ok(true),
        }
        Ok(false)
    }
    pub(crate) fn finish(self) -> Recognition<K> {
        let roots = self.roots;
        let accepted = !roots.is_empty();
        let chart_items = self.states.len();
        let packed_edges = self.packed_edges;
        let states = self.states;
        let backlinks = self.backlink_entries;
        let lattice = self.lattice;
        let source_len = lattice.source_len();
        let mut forest = ForestInput::new(self.grammar, states, backlinks, roots, accepted);
        forest.leo = self.leo_forest;
        Recognition {
            lattice,
            forest,
            chart_items,
            packed_edges,
            transitions: 0,
            disposition: match (self.pass, accepted) {
                (RecognitionPass::Strict, true) => RecognitionDisposition::AcceptedStrict,
                (RecognitionPass::Strict, false) => RecognitionDisposition::RejectedStrict {
                    rejection: RecognitionRejection {
                        position: source_len,
                    },
                },
                (RecognitionPass::Recovery, true) => RecognitionDisposition::AcceptedRecovery,
                (RecognitionPass::Recovery, false) => RecognitionDisposition::RejectedRecovery {
                    rejection: RecognitionRejection {
                        position: source_len,
                    },
                },
            },
            scratch: Some(RecognitionScratch {
                pending_columns: self.pending_columns,
                pending_positions: self.pending_positions.into_vec(),
                queue_entries: self.queue_entries,
                additional_backlinks: self.additional_backlinks,
                nullable_completions: self.nullable_completions,
                waiters: self.waiters,
                nullable_completion_links: self.nullable_completion_links,
                waiter_links: self.waiter_links,
                nullable_work: self.nullable_work,
                leo_memo: self.leo_memo,
            }),
        }
    }
    const fn retained_nodes(&self) -> usize {
        self.states
            .len()
            .saturating_add(self.leo_forest.links.len())
    }

    const fn retained_edges(&self) -> usize {
        self.packed_edges
            .saturating_add(self.leo_forest.completions.len())
    }

    /// Index of the first lattice edge that starts at or after `position`.
    fn first_edge_at(&self, position: usize) -> usize {
        self.lattice
            .edges()
            .partition_point(|edge| edge.start < position)
    }
    pub(crate) const fn accepted(&self) -> bool {
        !self.roots.is_empty()
    }

    pub(crate) const fn start_recovery(&mut self) {
        self.pass = RecognitionPass::Recovery;
        self.position = 0;
        self.phase = RecognitionPhase::Seed { cursor: 0 };
    }

    pub(crate) const fn rejection(&self) -> Option<RecognitionRejection> {
        if self.accepted() {
            None
        } else {
            Some(RecognitionRejection {
                position: self.lattice.source_len(),
            })
        }
    }
}
