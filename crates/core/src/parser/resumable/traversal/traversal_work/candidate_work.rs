//! Candidate materialization and cursorized forest-choice backtracking.

use super::super::super::{Derivation, ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use super::{Task, TraversalPurpose, TraversalWork};

impl<K: crate::TokenKind> TraversalWork<K> {
    pub(super) fn finish_candidate(
        &mut self,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        match &mut self.purpose {
            TraversalPurpose::Classify(count) => {
                *count += 1;
                return if *count == 2 {
                    Ok(true)
                } else {
                    self.schedule_backtrack(caps)
                };
            }
            TraversalPurpose::FindFirst => {
                // Replay the selected choices on the same root. Failed alternatives
                // have spent traversal fuel, but no selected output capacity.
                self.purpose = TraversalPurpose::EmitFirst;
                self.frames.reset();
                return Ok(false);
            }
            TraversalPurpose::EmitFirst => {
                super::reserve(&mut self.candidates, 1, 1, ResourceKind::DerivationOutput)?;
                let events = std::mem::take(&mut self.pending_events);
                self.candidates.push(Derivation { events });
                return Ok(true);
            }
            TraversalPurpose::Enumerate => {}
        }
        if self.candidates.len() >= super::candidate_limit(caps) {
            self.overflowed = true;
            return Ok(true);
        }
        let next_events = self
            .event_count
            .checked_add(self.events.len())
            .ok_or_else(|| ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: super::event_limit(caps),
                consumed: self.event_count,
                requested: self.events.len(),
            })?;
        if next_events > super::event_limit(caps) {
            return Err(ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: super::event_limit(caps),
                consumed: self.event_count,
                requested: self.events.len(),
            });
        }
        super::reserve(
            &mut self.pending_events,
            self.events.len(),
            super::event_limit(caps),
            ResourceKind::DerivationOutput,
        )?;
        self.pending_cursor = 0;
        // Keep `events` intact while the candidate buffer is copied one item
        // per transition; backtracking only resets it after commit.
        self.tasks.reset();
        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.tasks.push(Task::MaterializeCandidate);
        Ok(false)
    }

    pub(super) fn materialize_candidate(
        &mut self,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        if self.pending_cursor < self.events.len() {
            super::reserve(
                &mut self.pending_events,
                1,
                super::event_limit(caps),
                ResourceKind::DerivationOutput,
            )?;
            let event = self
                .events
                .get(self.pending_cursor)
                .ok_or_else(|| super::allocation(super::event_limit(caps), 1))?;
            self.pending_events.push(event);
            self.pending_cursor += 1;
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::MaterializeCandidate);
            return Ok(false);
        }
        super::reserve(
            &mut self.candidates,
            1,
            super::candidate_limit(caps),
            ResourceKind::DerivationOutput,
        )?;
        self.event_count = self
            .event_count
            .checked_add(self.pending_events.len())
            .ok_or_else(|| ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: super::event_limit(caps),
                consumed: self.event_count,
                requested: self.pending_events.len(),
            })?;
        let events = std::mem::take(&mut self.pending_events);
        self.candidates.push(Derivation { events });
        self.pending_cursor = 0;
        self.schedule_backtrack(caps)
    }

    pub(super) fn reject_candidate(
        &mut self,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        self.tasks.reset();
        self.events.reset();
        self.leo_links.reset();
        self.schedule_backtrack(caps)
    }

    fn schedule_backtrack(&mut self, caps: &ParseCapProfile) -> Result<bool, ResourceFailure> {
        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        let task = if self.active.is_empty() {
            Task::Backtrack {
                cursor: self.frames.len().checked_sub(1),
            }
        } else {
            Task::UnwindActive
        };
        self.tasks.push(task);
        Ok(false)
    }

    pub(super) fn unwind_active(
        &mut self,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        if let Some(state) = self.active.last() {
            self.pop_active(state);
        }
        self.schedule_backtrack(caps)
    }

    pub(super) fn backtrack_one(
        &mut self,
        cursor: Option<usize>,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        let Some(index) = cursor else {
            self.events.reset();
            self.tasks.reset();
            self.frames.reset();
            self.choices.reset();
            self.current_root = None;
            return Ok(false);
        };
        let frame = self
            .frames
            .get(index)
            .ok_or_else(|| super::allocation(caps.traversal_frames, 1))?;
        let choice = self
            .choices
            .get(index)
            .ok_or_else(|| super::allocation(caps.traversal_choices, 1))?;
        if choice < frame.edge_count.saturating_sub(1) {
            self.choices.set(index, choice + 1);
            self.choices.set_len(index + 1);
            self.frames.reset();
            self.events.reset();
            self.tasks.reset();
            let Some(root) = self.current_root else {
                return Ok(true);
            };
            self.tasks
                .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
            self.tasks.push(Task::Enter(root));
            return Ok(false);
        }
        self.frames.pop();
        self.choices.pop();
        self.tasks
            .reserve(1, caps.traversal_tasks, ResourceKind::TraversalTasks)?;
        self.tasks.push(Task::Backtrack {
            cursor: index.checked_sub(1),
        });
        Ok(false)
    }
}
