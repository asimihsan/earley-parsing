use super::super::forest::{ForestBacklink, ForestBacklinkEntry, ForestState, StateId};
use super::super::recognition_reserve as reserve;
use super::super::recognition_types::{
    ColumnItems, CompletionChain, CompletionIndexKey, CompletionLink, HashMap, NullableWork,
    NullableWorkKind, QueueEntry, RecognitionColumn, RuntimeItem, allocation,
};
use super::super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use super::RecognitionRuntime;
use std::cmp::Reverse;

impl ColumnItems {
    fn get(&self, item: RuntimeItem) -> Option<StateId> {
        match self {
            Self::Empty => None,
            Self::Single(key, id) => (*key == item).then_some(*id),
            Self::Table(items) => items.get(&item).copied(),
        }
    }

    fn insert(
        &mut self,
        item: RuntimeItem,
        id: StateId,
        limit: usize,
    ) -> Result<(), ResourceFailure> {
        debug_assert!(
            self.get(item).is_none(),
            "new item was checked for duplicates"
        );
        match self {
            Self::Empty => *self = Self::Single(item, id),
            Self::Single(key, previous_id) => {
                let mut items = HashMap::default();
                items.try_reserve(2).map_err(|_| allocation(limit, 2))?;
                items.insert(*key, *previous_id);
                items.insert(item, id);
                *self = Self::Table(items);
            }
            Self::Table(items) => {
                reserve::map(items, limit)?;
                items.insert(item, id);
            }
        }
        Ok(())
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Single(..) => 1,
            Self::Table(items) => items.len(),
        }
    }
}

impl<K: crate::TokenKind> RecognitionRuntime<K> {
    fn append_completion_link(
        map: &mut HashMap<CompletionIndexKey, CompletionChain>,
        links: &mut Vec<CompletionLink>,
        key: CompletionIndexKey,
        state: StateId,
        limit: usize,
    ) -> Result<(), ResourceFailure> {
        reserve::vector(links, limit)?;
        if !map.contains_key(&key) {
            reserve::map(map, limit)?;
        }
        let entry = links.len();
        links.push(CompletionLink { state, next: None });
        if let Some(chain) = map.get_mut(&key) {
            if let Some(tail) = chain.tail {
                links[tail].next = Some(entry);
            } else {
                chain.head = Some(entry);
            }
            chain.tail = Some(entry);
        } else {
            map.insert(
                key,
                CompletionChain {
                    head: Some(entry),
                    tail: Some(entry),
                },
            );
        }
        Ok(())
    }

    fn register_nullable(
        &mut self,
        position: usize,
        state: StateId,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        let (production_id, dot, origin, pass) = {
            let node = &self.states[state.0 as usize];
            (node.production, node.dot, node.origin, node.pass)
        };
        let production = &self.grammar.productions[production_id];
        let key_base = CompletionIndexKey {
            position,
            nonterminal: production.lhs,
            pass,
        };
        let work = if dot == production.rhs.len() && origin == position {
            Self::append_completion_link(
                &mut self.nullable_completions,
                &mut self.nullable_completion_links,
                key_base,
                state,
                caps.chart_items,
            )?;
            NullableWork {
                kind: NullableWorkKind::Completion(state),
                cursor: self.waiters.get(&key_base).and_then(|chain| chain.head),
            }
        } else if let Some(super::super::forest::DenseSymbol::Nonterminal(nonterminal)) =
            production.rhs.get(dot)
        {
            let key = CompletionIndexKey {
                nonterminal: *nonterminal,
                ..key_base
            };
            Self::append_completion_link(
                &mut self.waiters,
                &mut self.waiter_links,
                key,
                state,
                caps.chart_items,
            )?;
            NullableWork {
                kind: NullableWorkKind::Waiter(state),
                cursor: self
                    .nullable_completions
                    .get(&key)
                    .and_then(|chain| chain.head),
            }
        } else {
            return Ok(());
        };
        caps.check(
            Phase::Recognition,
            ResourceKind::ChartItems,
            self.nullable_work.len(),
            1,
            caps.chart_items,
        )?;
        reserve::vector(&mut self.nullable_work, caps.chart_items)?;
        self.nullable_work.push(work);
        Ok(())
    }

    fn append_queue(&mut self, position: usize, state: StateId) {
        debug_assert!(
            position >= self.position,
            "lattice edges do not go backwards"
        );
        let queued = QueueEntry { state, next: None };
        let entry = if let Some(free) = self.free_queue_entry {
            self.free_queue_entry = self.queue_entries[free].next;
            self.queue_entries[free] = queued;
            free
        } else {
            let entry = self.queue_entries.len();
            self.queue_entries.push(queued);
            entry
        };
        let column = if position == self.position {
            &mut self.column
        } else if let Some(column) = self.pending_columns.get_mut(&position) {
            column
        } else {
            unreachable!("queued states belong to a scheduled column");
        };
        if let Some(tail) = column.tail {
            self.queue_entries[tail].next = Some(entry);
        } else {
            column.head = Some(entry);
        }
        column.tail = Some(entry);
        column.len += 1;
    }

    pub(super) fn pop_queue(&mut self, position: usize) -> Option<StateId> {
        let column = if position == self.position {
            &mut self.column
        } else {
            self.pending_columns.get_mut(&position)?
        };
        let entry = column.head?;
        let queued = self.queue_entries[entry];
        column.head = queued.next;
        column.len -= 1;
        if queued.next.is_none() {
            column.tail = None;
        }
        // A consumed entry's link now belongs to the free list.
        self.queue_entries[entry].next = self.free_queue_entry;
        self.free_queue_entry = Some(entry);
        Some(queued.state)
    }

    pub(super) fn insert(
        &mut self,
        position: usize,
        item: RuntimeItem,
        backlink: ForestBacklink,
        caps: &ParseCapProfile,
    ) -> Result<StateId, ResourceFailure> {
        let column = if position == self.position {
            Some(&self.column)
        } else {
            self.pending_columns.get(&position)
        };
        if let Some(id) = column.and_then(|column| column.items.get(item)) {
            // Every admitted state already owns its first edge in the arena.
            // The hash set only indexes additional edges on the same state.
            let state = &self.states[id.0 as usize];
            let duplicate = state
                .backlink_head
                .is_some_and(|entry| self.backlink_entries[entry].backlink == backlink)
                || (state.backlink_len > 1 && self.additional_backlinks.contains(&(id, backlink)));
            if !duplicate {
                let used = self.retained_edges();
                caps.check(
                    Phase::Recognition,
                    ResourceKind::PackedEdges,
                    used,
                    1,
                    caps.packed_edges,
                )?;
                reserve::set(&mut self.additional_backlinks, caps.packed_edges)?;
                self.reserve_backlink(caps)?;
                self.append_queue(position, id);
                let entry = self.backlink_entries.len();
                self.backlink_entries.push(ForestBacklinkEntry {
                    backlink,
                    next: None,
                });
                if let Some(tail) = self.states[id.0 as usize].backlink_tail {
                    self.backlink_entries[tail].next = Some(entry);
                } else {
                    self.states[id.0 as usize].backlink_head = Some(entry);
                }
                self.states[id.0 as usize].backlink_tail = Some(entry);
                self.states[id.0 as usize].backlink_len += 1;
                self.additional_backlinks.insert((id, backlink));
                self.packed_edges += 1;
            }
            return Ok(id);
        }
        self.insert_new_state(position, item, backlink, caps)
    }

    fn insert_new_state(
        &mut self,
        position: usize,
        item: RuntimeItem,
        backlink: ForestBacklink,
        caps: &ParseCapProfile,
    ) -> Result<StateId, ResourceFailure> {
        caps.check(
            Phase::Recognition,
            ResourceKind::ChartItems,
            self.states.len(),
            1,
            caps.chart_items,
        )?;
        caps.check(
            Phase::Recognition,
            ResourceKind::SppfNodes,
            self.retained_nodes(),
            1,
            caps.sppf_nodes,
        )?;
        caps.check(
            Phase::Recognition,
            ResourceKind::PackedEdges,
            self.retained_edges(),
            1,
            caps.packed_edges,
        )?;
        let id = StateId(self.states.len().try_into().map_err(|_| ResourceFailure {
            phase: Phase::Recognition,
            resource: ResourceKind::SppfNodes,
            limit: caps.sppf_nodes,
            consumed: self.states.len(),
            requested: 1,
        })?);
        reserve::vector(&mut self.states, caps.chart_items)?;
        self.reserve_backlink(caps)?;
        self.index_new_state(position, item, id, caps)?;
        self.append_queue(position, id);
        let backlink_entry = self.backlink_entries.len();
        self.backlink_entries.push(ForestBacklinkEntry {
            backlink,
            next: None,
        });
        self.states.push(ForestState {
            production: item.production,
            dot: item.dot,
            origin: item.origin,
            end: position,
            pass: item.pass,
            backlink_head: Some(backlink_entry),
            backlink_tail: Some(backlink_entry),
            backlink_len: 1,
        });
        self.packed_edges += 1;
        self.register_nullable(position, id, caps)?;
        let production = &self.grammar.productions[item.production];
        if position == self.lattice.source_len()
            && item.origin == 0
            && production.lhs == self.grammar.start
            && item.dot == production.rhs.len()
        {
            reserve::vector(&mut self.roots, caps.chart_items)?;
            self.roots.push(id);
        }
        Ok(id)
    }

    fn index_new_state(
        &mut self,
        position: usize,
        item: RuntimeItem,
        id: StateId,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        let insert =
            |column: &mut RecognitionColumn| column.items.insert(item, id, caps.chart_items);
        if position == self.position {
            insert(&mut self.column)
        } else if let Some(column) = self.pending_columns.get_mut(&position) {
            insert(column)
        } else {
            let mut column = RecognitionColumn::default();
            insert(&mut column)?;
            self.schedule_pending_column(position, column, caps)
        }
    }

    fn schedule_pending_column(
        &mut self,
        position: usize,
        column: RecognitionColumn,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        debug_assert!(position > self.position);
        debug_assert!(!self.pending_columns.contains_key(&position));
        reserve::map(&mut self.pending_columns, caps.positions)?;
        self.pending_positions
            .try_reserve(1)
            .map_err(|_| allocation(caps.positions, 1))?;
        self.pending_columns.insert(position, column);
        self.pending_positions.push(Reverse(position));
        Ok(())
    }

    fn reserve_backlink(&mut self, caps: &ParseCapProfile) -> Result<(), ResourceFailure> {
        if self.free_queue_entry.is_none() {
            reserve::vector(&mut self.queue_entries, caps.packed_edges)?;
        }
        reserve::vector(&mut self.backlink_entries, caps.packed_edges)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::super::super::{
        BoundedTokenLatticeBuilder, NonterminalId, PrepareSession, PreparedGrammar, RawProduction,
        SourceIdentity, TerminalOutcome,
    };
    use super::super::RecognitionPass;
    use super::*;
    use crate::test_util::Tok;
    use proptest::prelude::*;
    use std::collections::VecDeque;
    use std::num::NonZeroU32;

    const COLUMNS: usize = 4;

    fn runtime(caps: &ParseCapProfile) -> RecognitionRuntime<Tok> {
        let start = NonterminalId(0);
        let grammar = PreparedGrammar::new(
            start,
            Box::new([]),
            Box::new([RawProduction {
                lhs: start,
                rhs: Box::new([]),
            }]),
            Box::new([]),
            Box::new([]),
        );
        let mut prepare = PrepareSession::new(grammar, caps.clone());
        prepare.resume(NonZeroU32::MAX);
        let TerminalOutcome::Completed(language) = prepare.into_terminal().expect("terminal")
        else {
            panic!("test grammar must prepare");
        };
        let lattice = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(COLUMNS - 1, [0; 32]),
            caps.clone(),
        )
        .expect("test lattice")
        .finish();
        RecognitionRuntime::new(
            language.dense_grammar(),
            lattice,
            caps,
            RecognitionPass::Strict,
            super::super::LeoMode::Disabled,
        )
        .expect("test runtime")
    }

    fn queue_for_test(
        runtime: &mut RecognitionRuntime<Tok>,
        position: usize,
        state: StateId,
        caps: &ParseCapProfile,
    ) {
        runtime.reserve_backlink(caps).expect("queue reservation");
        if position != runtime.position && !runtime.pending_columns.contains_key(&position) {
            runtime
                .schedule_pending_column(position, RecognitionColumn::default(), caps)
                .expect("pending column reservation");
        }
        runtime.append_queue(position, state);
    }

    #[test]
    fn scheduled_columns_advance_in_numeric_order_with_fifo_ties() {
        use super::super::RecognitionPhase;

        let caps = ParseCapProfile::default();
        let mut runtime = runtime(&caps);
        for (position, id) in [(3, 0), (1, 1), (3, 2), (2, 3)] {
            queue_for_test(&mut runtime, position, StateId(id), &caps);
        }
        for (position, expected) in [(1, &[1][..]), (2, &[3][..]), (3, &[0, 2][..])] {
            runtime.phase = RecognitionPhase::Advance;
            runtime.transition(&caps).expect("advance");
            assert_eq!(runtime.position, position);
            for &id in expected {
                assert_eq!(runtime.pop_queue(position), Some(StateId(id)));
            }
            assert_eq!(runtime.pop_queue(position), None);
        }
        assert!(runtime.pending_positions.is_empty());
        assert!(runtime.pending_columns.is_empty());
    }

    #[test]
    fn an_unindexed_first_backlink_still_counts_against_the_packed_edge_limit() {
        use crate::parser::resumable::forest::ForestAtom;

        let caps = ParseCapProfile::builder().packed_edges(1).build();
        let mut runtime = runtime(&caps);
        let item = RuntimeItem {
            production: 0,
            dot: 0,
            origin: 0,
            pass: RecognitionPass::Strict,
        };
        let seed = ForestBacklink {
            predecessor: None,
            atom: None,
        };
        let id = runtime.insert(0, item, seed, &caps).expect("first edge");
        assert_eq!(runtime.insert(0, item, seed, &caps), Ok(id));
        let extra = ForestBacklink {
            predecessor: Some(id),
            atom: Some(ForestAtom::Child(id)),
        };
        assert_eq!(
            runtime.insert(0, item, extra, &caps),
            Err(ResourceFailure {
                phase: Phase::Recognition,
                resource: ResourceKind::PackedEdges,
                limit: 1,
                consumed: 1,
                requested: 1,
            })
        );
        assert!(runtime.additional_backlinks.is_empty());
        assert_eq!(runtime.backlink_entries.len(), 1);
        assert_eq!(runtime.pop_queue(0), Some(id));
        assert_eq!(runtime.pop_queue(0), None);
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            failure_persistence: None,
            ..ProptestConfig::with_cases(48)
        })]

        #[test]
        fn backlinks_keep_first_insertion_order_without_indexing_the_first_edge(
            attempts in proptest::collection::vec((0..COLUMNS, 0..5usize), 1..64),
        ) {
            use super::super::RecognitionPhase;
            use crate::parser::resumable::forest::ForestAtom;

            let caps = ParseCapProfile::default();
            let mut runtime = runtime(&caps);
            let mut expected: [Vec<ForestBacklink>; COLUMNS] = std::array::from_fn(|_| Vec::new());
            let mut ids = [None; COLUMNS];
            let item = RuntimeItem { production: 0, dot: 0, origin: 0, pass: RecognitionPass::Strict };
            let seeds = (0..COLUMNS).map(|column| (column, 0));
            for (column, symbol) in seeds.chain(attempts) {
                let backlink = ForestBacklink {
                    predecessor: (symbol > 0).then_some(StateId(0)),
                    atom: (symbol > 0).then_some(ForestAtom::Terminal(symbol)),
                };
                let id = runtime.insert(column, item, backlink, &caps).expect("bounded insert");
                if let Some(expected_id) = ids[column] {
                    prop_assert_eq!(expected_id, id);
                }
                ids[column] = Some(id);
                if !expected[column].contains(&backlink) {
                    expected[column].push(backlink);
                }
            }
            let extra = expected.iter().map(|edges| edges.len() - 1).sum::<usize>();
            prop_assert_eq!(runtime.additional_backlinks.len(), extra);
            while runtime.nullable_work_cursor < runtime.nullable_work.len() {
                runtime.transition(&caps).expect("complete nullable bookkeeping");
            }
            for (position, edges) in expected.iter().enumerate() {
                let id = ids[position].expect("seeded column");
                for _ in edges {
                    prop_assert_eq!(runtime.pop_queue(position), Some(id));
                }
                prop_assert_eq!(runtime.pop_queue(position), None);
                runtime.phase = RecognitionPhase::Advance;
                runtime.transition(&caps).expect("sealed column advances");

                let state = &runtime.states[id.0 as usize];
                let mut cursor = state.backlink_head;
                for &edge in edges {
                    let entry = runtime.backlink_entries[cursor.expect("ordered entry")];
                    prop_assert_eq!(entry.backlink, edge);
                    cursor = entry.next;
                }
                prop_assert_eq!(cursor, None);
            }
        }

        #[test]
        fn only_unsealed_columns_keep_item_lookup_entries(
            origins in proptest::collection::vec((0..COLUMNS, 0..COLUMNS), 0..48),
        ) {
            use super::super::RecognitionPhase;

            let caps = ParseCapProfile::default();
            let mut runtime = runtime(&caps);
            let seed = ForestBacklink { predecessor: None, atom: None };
            let mut expected: [Vec<(RuntimeItem, StateId)>; COLUMNS] =
                std::array::from_fn(|_| Vec::new());
            let prefix = [(3, 0), (1, 1), (3, 3), (2, 0), (1, 1), (0, 0)];
            for (position, origin) in prefix.into_iter().chain(origins) {
                let item = RuntimeItem {
                    production: 0,
                    dot: 0,
                    origin: origin.min(position),
                    pass: RecognitionPass::Strict,
                };
                let id = runtime.insert(position, item, seed, &caps).expect("bounded test item");
                let entries = &mut expected[position];
                if let Some(&(.., previous)) = entries.iter().find(|(key, _)| *key == item) {
                    prop_assert_eq!(id, previous);
                } else {
                    entries.push((item, id));
                }
            }
            for (position, entries) in expected.iter().enumerate() {
                let column = if position == runtime.position {
                    &runtime.column
                } else {
                    &runtime.pending_columns[&position]
                };
                prop_assert_eq!(matches!(column.items, ColumnItems::Single(..)), entries.len() == 1);
            }
            let total = expected.iter().map(Vec::len).sum::<usize>();
            let mut live = total;
            while runtime.nullable_work_cursor < runtime.nullable_work.len() {
                runtime.transition(&caps).expect("complete nullable bookkeeping");
            }
            for (position, entries) in expected.iter().enumerate() {
                prop_assert_eq!(runtime.position, position);
                for &(item, id) in entries {
                    prop_assert_eq!(runtime.pop_queue(position), Some(id));
                    // A popped item must still deduplicate during closure.
                    prop_assert_eq!(runtime.insert(position, item, seed, &caps), Ok(id));
                }
                prop_assert_eq!(runtime.pop_queue(position), None);
                live -= entries.len();
                runtime.phase = RecognitionPhase::Advance;
                runtime.transition(&caps).expect("sealed column advances");
                let indexed = runtime.column.items.len()
                    + runtime.pending_columns.values().map(|column| column.items.len()).sum::<usize>();
                prop_assert_eq!(indexed, live);
                prop_assert_eq!(runtime.states.len(), total);
                prop_assert_eq!(runtime.backlink_entries.len(), total);
            }
        }

        #[test]
        fn queue_storage_follows_peak_live_entries(
            operations in proptest::collection::vec((0..COLUMNS, any::<bool>()), 0..128),
        ) {
            let caps = ParseCapProfile::default();
            let mut runtime = runtime(&caps);
            let mut expected: [VecDeque<StateId>; COLUMNS] = std::array::from_fn(|_| VecDeque::new());
            let mut peak = 0;
            // Reuse an entry while a different column still holds a live entry.
            let prefix = [(0, true), (1, true), (0, false), (2, true)];
            for (index, (column, push)) in prefix.into_iter().chain(operations).enumerate() {
                if push {
                    let state = StateId(u32::try_from(index).expect("bounded operation index"));
                    queue_for_test(&mut runtime, column, state, &caps);
                    expected[column].push_back(state);
                } else {
                    prop_assert_eq!(runtime.pop_queue(column), expected[column].pop_front());
                }
                peak = peak.max(expected.iter().map(VecDeque::len).sum());
                prop_assert_eq!(runtime.queue_entries.len(), peak);
            }
            for (column, queue) in expected.iter_mut().enumerate() {
                while let Some(id) = queue.pop_front() {
                    prop_assert_eq!(runtime.pop_queue(column), Some(id));
                }
                prop_assert_eq!(runtime.pop_queue(column), None);
            }
        }
    }
}
