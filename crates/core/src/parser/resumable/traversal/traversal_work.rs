//! Internal explicit-stack traversal with cursorized choice backtracking.
use super::super::forest::{ForestAtom, LeoLinkId, StateId};
use super::super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use super::{BoundedCst, Derivation, ForestEvent, ProductionBoundary};
use crate::TokenKind;

mod candidate_work;
#[path = "traversal_buffer.rs"]
mod traversal_buffer;
use traversal_buffer::CopyBuffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    Enter(StateId),
    SelectBacklink {
        state: StateId,
        cursor: Option<usize>,
        remaining: usize,
    },
    EmitAtom(ForestAtom),
    CollectLeo {
        completion: usize,
        link: LeoLinkId,
        start: usize,
    },
    ReplayLeo {
        completion: usize,
        start: usize,
    },
    CloseLeo(ProductionSpan),
    MaterializeCandidate,
    Leave {
        state: StateId,
        production: Option<ProductionSpan>,
    },
    UnwindActive,
    Backtrack {
        cursor: Option<usize>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProductionSpan {
    production: u32,
    start: usize,
    end: usize,
}
/// One state occurrence in the currently materialized candidate.
///
/// Frames are path-indexed, rather than state-indexed. A state can occur in
/// several sibling positions, while a repeated state on the active path is a
/// cycle and is rejected by the active-path membership check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChoiceFrame {
    edge_count: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TraversalPurpose {
    Enumerate,
    Classify(u8),
    FindFirst,
    EmitFirst,
}

impl TraversalPurpose {
    const fn emits_events(self) -> bool {
        matches!(self, Self::Enumerate | Self::EmitFirst)
    }
}

#[derive(Debug)]
pub(super) struct TraversalWork<K: TokenKind> {
    recognition: super::super::Recognition<K>,
    root_cursor: usize,
    current_root: Option<StateId>,
    tasks: CopyBuffer<Task>,
    choices: CopyBuffer<usize>,
    frames: CopyBuffer<ChoiceFrame>,
    active: CopyBuffer<StateId>,
    leo_links: CopyBuffer<LeoLinkId>,
    active_membership: Vec<u64>,
    active_membership_words: usize,
    events: CopyBuffer<ForestEvent>,
    pending_events: Vec<ForestEvent>,
    pending_cursor: usize,
    event_count: usize,
    candidates: Vec<Derivation>,
    overflowed: bool,
    purpose: TraversalPurpose,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraversalScratch {
    tasks: CopyBuffer<Task>,
    choices: CopyBuffer<usize>,
    frames: CopyBuffer<ChoiceFrame>,
    active: CopyBuffer<StateId>,
    leo_links: CopyBuffer<LeoLinkId>,
    events: CopyBuffer<ForestEvent>,
    pending_events: Vec<ForestEvent>,
}
#[derive(Debug)]
pub(super) enum TraversalState<K: TokenKind> {
    Running(TraversalWork<K>),
    Completed(BoundedCst<K>),
    Failed {
        error: ResourceFailure,
        _retained: Option<TraversalWork<K>>,
    },
    #[allow(dead_code)]
    Cancelled(Option<TraversalWork<K>>),
}
impl<K: TokenKind> TraversalState<K> {
    pub(super) fn new(
        recognition: super::super::Recognition<K>,
        purpose: TraversalPurpose,
    ) -> Result<Self, ResourceFailure> {
        let mut work = TraversalWork::new(recognition, purpose);
        work.active_membership
            .try_reserve_exact(work.active_membership_words)
            .map_err(|_| allocation(work.active_membership_words, work.active_membership_words))?;
        Ok(Self::Running(work))
    }
}

impl<K: TokenKind> TraversalWork<K> {
    pub(super) const fn new(
        recognition: super::super::Recognition<K>,
        purpose: TraversalPurpose,
    ) -> Self {
        let tasks = CopyBuffer::new();
        let choices = CopyBuffer::new();
        let frames = CopyBuffer::new();
        let active = CopyBuffer::new();
        let active_membership_words = if recognition.forest.roots.is_empty() {
            0
        } else {
            recognition.forest.states.len().div_ceil(u64::BITS as usize)
        };
        Self {
            recognition,
            root_cursor: 0,
            current_root: None,
            tasks,
            choices,
            frames,
            active,
            leo_links: CopyBuffer::new(),
            active_membership: Vec::new(),
            active_membership_words,
            events: CopyBuffer::new(),
            pending_events: Vec::new(),
            pending_cursor: 0,
            event_count: 0,
            candidates: Vec::new(),
            overflowed: false,
            purpose,
        }
    }

    pub(super) const fn classification_count(&self) -> Option<u8> {
        match self.purpose {
            TraversalPurpose::Classify(count) => Some(count),
            _ => None,
        }
    }

    pub(super) fn into_recognition(self) -> super::super::Recognition<K> {
        self.recognition
    }

    pub(super) fn step(&mut self, caps: &ParseCapProfile) -> Result<bool, ResourceFailure> {
        if self.active_membership.len() < self.active_membership_words {
            if self.active_membership.len() == self.active_membership.capacity() {
                self.active_membership
                    .try_reserve(1)
                    .map_err(|_| allocation(self.active_membership_words, 1))?;
            }
            self.active_membership.push(0);
            return Ok(false);
        }
        if self.tasks.is_empty() {
            if self.current_root.is_none() {
                let Some(root) = self.recognition.forest.roots.get(self.root_cursor).copied()
                else {
                    return Ok(true);
                };
                self.root_cursor += 1;
                self.current_root = Some(root);
                self.reset_candidate();
            }
            let Some(root) = self.current_root else {
                return Ok(true);
            };
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::Enter(root));
            return Ok(false);
        }
        let Some(task) = self.tasks.pop() else {
            return Ok(true);
        };
        match task {
            Task::Enter(state) => self.enter(state, caps),
            Task::SelectBacklink {
                state,
                cursor,
                remaining,
            } => self.select_backlink(state, cursor, remaining, caps),
            Task::EmitAtom(atom) => self.emit_atom(atom, caps),
            Task::CollectLeo {
                completion,
                link,
                start,
            } => self.collect_leo(completion, link, start, caps),
            Task::ReplayLeo { completion, start } => self.replay_leo(completion, start, caps),
            Task::CloseLeo(span) => self.push_production(span, ProductionBoundary::Close, caps),
            Task::MaterializeCandidate => self.materialize_candidate(caps),
            Task::Leave { state, production } => {
                self.pop_active(state);
                if let Some(span) = production {
                    self.push_production(span, ProductionBoundary::Close, caps)?;
                }
                if self.tasks.is_empty() {
                    self.finish_candidate(caps)
                } else {
                    Ok(false)
                }
            }
            Task::UnwindActive => self.unwind_active(caps),
            Task::Backtrack { cursor } => self.backtrack_one(cursor, caps),
        }
    }
    pub(super) fn finish(self, transitions: usize) -> BoundedCst<K> {
        let scratch = TraversalScratch {
            tasks: self.tasks,
            choices: self.choices,
            frames: self.frames,
            active: self.active,
            leo_links: self.leo_links,
            events: self.events,
            pending_events: self.pending_events,
        };
        BoundedCst {
            recognition: self.recognition,
            derivations: self.candidates,
            overflowed: self.overflowed,
            transitions,
            scratch: Some(scratch),
        }
    }
    fn enter(&mut self, state: StateId, caps: &ParseCapProfile) -> Result<bool, ResourceFailure> {
        let Some(node) = self.recognition.forest.states.get(state.0 as usize) else {
            return self.reject_candidate(caps);
        };
        let (word, bit) = membership_slot(state);
        if node.backlink_len == 0 || self.active_membership[word] & bit != 0 {
            return self.reject_candidate(caps);
        }
        let depth = self.frames.len();
        let selected = self.choices.get(depth).unwrap_or(0);
        if depth == self.choices.len() {
            self.choices
                .reserve(1, caps.traversal_choices, ResourceKind::TraversalChoices)?;
            self.choices.push(selected);
        }
        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.tasks.push(Task::SelectBacklink {
            state,
            cursor: node.backlink_head,
            remaining: selected,
        });
        Ok(false)
    }

    fn select_backlink(
        &mut self,
        state: StateId,
        cursor: Option<usize>,
        remaining: usize,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        let Some(cursor) = cursor else {
            return self.reject_candidate(caps);
        };
        let entry = self.recognition.forest.backlinks[cursor];
        if remaining > 0 {
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::SelectBacklink {
                state,
                cursor: entry.next,
                remaining: remaining - 1,
            });
            return Ok(false);
        }
        self.enter_selected(state, entry.backlink, caps)
    }

    fn enter_selected(
        &mut self,
        state: StateId,
        backlink: super::super::forest::ForestBacklink,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        let node = &self.recognition.forest.states[state.0 as usize];
        self.frames
            .reserve(1, caps.traversal_frames, ResourceKind::TraversalFrames)?;
        self.active
            .reserve(1, caps.traversal_active, ResourceKind::TraversalActive)?;
        self.frames.push(ChoiceFrame {
            edge_count: node.backlink_len,
        });
        self.active.push(state);
        let (word, bit) = membership_slot(state);
        self.active_membership[word] |= bit;

        let production_span = if self.purpose.emits_events()
            && node.dot
                == self.recognition.forest.grammar.productions[node.production]
                    .rhs
                    .len()
        {
            let production = u32::try_from(node.production).map_err(|_| ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: caps.derivation_output,
                consumed: node.production,
                requested: 1,
            })?;
            let span = ProductionSpan {
                production,
                start: node.origin,
                end: node.end,
            };
            self.push_production(span, ProductionBoundary::Open, caps)?;
            Some(span)
        } else {
            None
        };

        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.tasks.push(Task::Leave {
            state,
            production: production_span,
        });
        if let Some(atom) = backlink
            .atom
            .filter(|atom| self.purpose.emits_events() || !matches!(atom, ForestAtom::Terminal(_)))
        {
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::EmitAtom(atom));
        }
        if let Some(predecessor) = backlink.predecessor {
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::Enter(predecessor));
        }
        Ok(false)
    }

    fn emit_atom(
        &mut self,
        atom: ForestAtom,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        match atom {
            ForestAtom::Terminal(edge_index) => {
                let edge = self.recognition.lattice.edges()[edge_index];
                let role = self.recognition.forest.grammar.terminal_roles[edge.terminal.0 as usize];
                self.push_event(
                    ForestEvent::Terminal {
                        terminal: edge.terminal,
                        role,
                        start: edge.start,
                        end: edge.end,
                    },
                    caps,
                )
            }
            ForestAtom::Child(child) => {
                self.tasks
                    .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
                self.tasks.push(Task::Enter(child));
                Ok(false)
            }
            ForestAtom::Leo(completion) => {
                self.tasks
                    .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
                self.tasks.push(Task::CollectLeo {
                    completion,
                    link: self.recognition.forest.leo.completions[completion].first_link,
                    start: self.leo_links.len(),
                });
                Ok(false)
            }
        }
    }

    fn collect_leo(
        &mut self,
        completion: usize,
        link: LeoLinkId,
        start: usize,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        self.leo_links
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.leo_links.push(link);
        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        let higher = self.recognition.forest.leo.links[link.0 as usize].higher;
        self.tasks.push(
            higher.map_or(Task::ReplayLeo { completion, start }, |link| {
                Task::CollectLeo {
                    completion,
                    link,
                    start,
                }
            }),
        );
        Ok(false)
    }

    fn replay_leo(
        &mut self,
        completion: usize,
        start: usize,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        let child = self.recognition.forest.leo.completions[completion].child;
        if self.leo_links.len() == start {
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::Enter(child));
            return Ok(false);
        }
        let Some(index) = self.leo_links.pop() else {
            unreachable!("a pending Leo replay owns its links");
        };
        let waiter = self.recognition.forest.leo.links[index.0 as usize].waiter;
        if self.purpose.emits_events() {
            let node = &self.recognition.forest.states[waiter.0 as usize];
            let production = u32::try_from(node.production).map_err(|_| ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: caps.derivation_output,
                consumed: node.production,
                requested: 1,
            })?;
            let span = ProductionSpan {
                production,
                start: node.origin,
                end: self.recognition.forest.states[child.0 as usize].end,
            };
            self.push_production(span, ProductionBoundary::Open, caps)?;
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::CloseLeo(span));
        }
        self.tasks
            .reserve(2, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.tasks.push(Task::ReplayLeo { completion, start });
        self.tasks.push(Task::Enter(waiter));
        Ok(false)
    }

    fn push_production(
        &mut self,
        span: ProductionSpan,
        boundary: ProductionBoundary,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        self.push_event(
            ForestEvent::Production {
                production: span.production,
                start: span.start,
                end: span.end,
                boundary,
            },
            caps,
        )
    }

    fn push_event(
        &mut self,
        event: ForestEvent,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        if self.purpose == TraversalPurpose::EmitFirst {
            reserve(
                &mut self.pending_events,
                1,
                event_limit(caps),
                ResourceKind::DerivationOutput,
            )?;
            self.pending_events.push(event);
        } else {
            self.events
                .reserve(1, event_limit(caps), ResourceKind::DerivationOutput)?;
            self.events.push(event);
        }
        Ok(false)
    }

    fn reset_candidate(&mut self) {
        self.tasks.reset();
        self.choices.reset();
        self.frames.reset();
        self.leo_links.reset();
        debug_assert!(self.active.is_empty());
        self.events.reset();
    }

    fn pop_active(&mut self, state: StateId) {
        if self.active.last() == Some(state) {
            self.active.pop();
            let (word, bit) = membership_slot(state);
            self.active_membership[word] &= !bit;
        }
    }
}

const fn membership_slot(state: StateId) -> (usize, u64) {
    let index = state.0 as usize;
    let word_bits = u64::BITS as usize;
    (index / word_bits, 1 << (index % word_bits))
}

fn reserve<T>(
    values: &mut Vec<T>,
    additional: usize,
    limit: usize,
    resource: ResourceKind,
) -> Result<(), ResourceFailure> {
    let Some(total) = values.len().checked_add(additional) else {
        return Err(ResourceFailure {
            phase: Phase::Traversal,
            resource,
            limit,
            consumed: values.len(),
            requested: additional,
        });
    };
    if total > limit {
        return Err(ResourceFailure {
            phase: Phase::Traversal,
            resource,
            limit,
            consumed: values.len(),
            requested: additional,
        });
    }
    values
        .try_reserve(additional)
        .map_err(|_| allocation(limit, additional))
}

const fn event_limit(caps: &ParseCapProfile) -> usize {
    caps.derivation_output
}

const fn candidate_limit(caps: &ParseCapProfile) -> usize {
    caps.derivation_candidates
}

const fn allocation(limit: usize, requested: usize) -> ResourceFailure {
    ResourceFailure {
        phase: Phase::Traversal,
        resource: ResourceKind::Allocation,
        limit,
        consumed: 0,
        requested,
    }
}
