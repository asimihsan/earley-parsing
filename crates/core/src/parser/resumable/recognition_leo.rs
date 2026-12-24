//! Memoized deterministic completions through sealed strict columns.

use super::super::forest::{
    ForestAtom, ForestBacklink, LeoCompletion, LeoLink, LeoLinkId, StateId,
};
use super::super::recognition_reserve as reserve;
use super::super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use super::{
    CompletionChain, CompletionIndexKey, HashMap, RecognitionPass, RecognitionPhase,
    RecognitionRuntime, RuntimeItem,
};
use crate::TokenKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LeoPath {
    top_waiter: StateId,
    inner: Option<LeoLinkId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingWaiter {
    key: CompletionIndexKey,
    waiter: StateId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::parser::resumable) struct LeoMemo {
    paths: HashMap<CompletionIndexKey, LeoPath>,
    pending: Vec<PendingWaiter>,
    atom_by_child: HashMap<StateId, usize>,
}

impl<K: TokenKind> RecognitionRuntime<K> {
    pub(super) fn begin_completion(&self, state: StateId) -> RecognitionPhase {
        let completed = &self.states[state.0 as usize];
        let key = CompletionIndexKey {
            position: completed.origin,
            nonterminal: self.grammar.productions[completed.production].lhs,
            pass: completed.pass,
        };
        let chain = self.waiters.get(&key);
        if self.leo_enabled
            && key.pass == RecognitionPass::Strict
            && key.position < self.position
            && let Some(waiter) = self.leo_waiter(chain, key.position)
        {
            match self.leo_memo.paths.get(&key).copied() {
                Some(path) if path.inner.is_some() => {
                    return RecognitionPhase::LeoApply { state, path };
                }
                Some(_) => {}
                None => {
                    let parent = self.parent_key(waiter);
                    // A single deterministic completion has no intermediate
                    // state to suppress. Keep it on the ordinary fast path.
                    if self
                        .leo_waiter(self.waiters.get(&parent), parent.position)
                        .is_some()
                    {
                        return RecognitionPhase::LeoFind { state, key };
                    }
                }
            }
        }
        RecognitionPhase::Complete {
            state,
            cursor: chain.and_then(|chain| chain.head),
        }
    }

    /// A strictly earlier origin makes the parent span larger than the child
    /// span. Unit and nullable same-position dependencies stay ordinary.
    fn leo_waiter(&self, chain: Option<&CompletionChain>, position: usize) -> Option<StateId> {
        let chain = chain?;
        let head = chain.head?;
        if Some(head) != chain.tail {
            return None;
        }
        let waiter_id = self.waiter_links[head].state;
        let waiter = &self.states[waiter_id.0 as usize];
        let production = &self.grammar.productions[waiter.production];
        (waiter.dot + 1 == production.rhs.len() && waiter.origin < position).then_some(waiter_id)
    }

    fn parent_key(&self, waiter: StateId) -> CompletionIndexKey {
        let waiter = &self.states[waiter.0 as usize];
        CompletionIndexKey {
            position: waiter.origin,
            nonterminal: self.grammar.productions[waiter.production].lhs,
            pass: waiter.pass,
        }
    }

    pub(super) fn find_leo(
        &mut self,
        state: StateId,
        key: CompletionIndexKey,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        self.phase = if let Some(path) = self.leo_memo.paths.get(&key).copied() {
            RecognitionPhase::LeoStore {
                state,
                path: Some(path),
            }
        } else if let Some(waiter_id) = self.leo_waiter(self.waiters.get(&key), key.position) {
            reserve::vector(&mut self.leo_memo.pending, caps.chart_items)?;
            self.leo_memo.pending.push(PendingWaiter {
                key,
                waiter: waiter_id,
            });
            RecognitionPhase::LeoFind {
                state,
                key: self.parent_key(waiter_id),
            }
        } else {
            RecognitionPhase::LeoStore { state, path: None }
        };
        Ok(())
    }

    pub(super) fn store_leo(
        &mut self,
        state: StateId,
        path: Option<LeoPath>,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        let Some(pending) = self.leo_memo.pending.pop() else {
            let Some(path) = path else {
                unreachable!("Leo resolution starts with an eligible waiter");
            };
            self.phase = RecognitionPhase::LeoApply { state, path };
            return Ok(());
        };

        let path =
            if let Some(higher) = path {
                let retained = self.retained_nodes();
                caps.check(
                    Phase::Recognition,
                    ResourceKind::SppfNodes,
                    retained,
                    1,
                    caps.sppf_nodes,
                )?;
                let inner = LeoLinkId(self.leo_forest.links.len().try_into().map_err(|_| {
                    ResourceFailure {
                        phase: Phase::Recognition,
                        resource: ResourceKind::SppfNodes,
                        limit: caps.sppf_nodes,
                        consumed: retained,
                        requested: 1,
                    }
                })?);
                reserve::vector(&mut self.leo_forest.links, caps.sppf_nodes)?;
                self.leo_forest.links.push(LeoLink {
                    waiter: pending.waiter,
                    higher: higher.inner,
                });
                LeoPath {
                    top_waiter: higher.top_waiter,
                    inner: Some(inner),
                }
            } else {
                LeoPath {
                    top_waiter: pending.waiter,
                    inner: None,
                }
            };
        caps.check(
            Phase::Recognition,
            ResourceKind::ChartItems,
            self.leo_memo.paths.len(),
            1,
            caps.chart_items,
        )?;
        reserve::map(&mut self.leo_memo.paths, caps.chart_items)?;
        self.leo_memo.paths.insert(pending.key, path);
        self.phase = RecognitionPhase::LeoStore {
            state,
            path: Some(path),
        };
        Ok(())
    }

    pub(super) fn apply_leo(
        &mut self,
        state: StateId,
        path: LeoPath,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        let atom = if let Some(first_link) = path.inner {
            ForestAtom::Leo(self.intern_leo_atom(state, first_link, caps)?)
        } else {
            ForestAtom::Child(state)
        };
        let waiter = &self.states[path.top_waiter.0 as usize];
        self.insert(
            self.position,
            RuntimeItem {
                production: waiter.production,
                dot: waiter.dot + 1,
                origin: waiter.origin,
                pass: waiter.pass,
            },
            ForestBacklink {
                predecessor: Some(path.top_waiter),
                atom: Some(atom),
            },
            caps,
        )?;
        Ok(())
    }

    fn intern_leo_atom(
        &mut self,
        child: StateId,
        first_link: LeoLinkId,
        caps: &ParseCapProfile,
    ) -> Result<usize, ResourceFailure> {
        // A packed item may be replayed after gaining a backlink. The sealed
        // completion path cannot change, so it must reuse the same atom.
        if let Some(index) = self.leo_memo.atom_by_child.get(&child) {
            return Ok(*index);
        }
        let index = self.leo_forest.completions.len();
        caps.check(
            Phase::Recognition,
            ResourceKind::PackedEdges,
            self.retained_edges(),
            1,
            caps.packed_edges,
        )?;
        reserve::vector(&mut self.leo_forest.completions, caps.packed_edges)?;
        reserve::map(&mut self.leo_memo.atom_by_child, caps.packed_edges)?;
        self.leo_forest
            .completions
            .push(LeoCompletion { child, first_link });
        self.leo_memo.atom_by_child.insert(child, index);
        Ok(index)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{
        BoundedTokenLatticeBuilder, LeoMode, NonterminalId, PrepareSession, PreparedGrammar,
        RawProduction, ResumeOutcome, SourceIdentity,
    };
    use super::*;
    use std::num::NonZeroU32;

    #[test]
    fn storing_a_trail_cannot_overshoot_the_node_cap_before_the_next_insertion() {
        let broad = ParseCapProfile::default();
        let grammar = PreparedGrammar::<u8>::new(
            NonterminalId(0),
            Box::new([]),
            Box::new([RawProduction {
                lhs: NonterminalId(0),
                rhs: Box::new([]),
            }]),
            Box::new([]),
            Box::new([]),
        );
        let mut prepare = PrepareSession::new(grammar, broad.clone());
        let ResumeOutcome::Completed(language) = prepare.resume(NonZeroU32::new(128).unwrap())
        else {
            panic!("epsilon grammar must prepare");
        };
        let lattice = BoundedTokenLatticeBuilder::new(
            language,
            SourceIdentity::from_digest(0, [0; 32]),
            broad.clone(),
        )
        .expect("empty lattice");
        let mut runtime = RecognitionRuntime::new(
            language.dense_grammar(),
            lattice.finish(),
            &broad,
            RecognitionPass::Strict,
            LeoMode::Enabled,
        )
        .expect("empty runtime");
        let node = runtime
            .insert(
                0,
                RuntimeItem {
                    production: 0,
                    dot: 0,
                    origin: 0,
                    pass: RecognitionPass::Strict,
                },
                ForestBacklink {
                    predecessor: None,
                    atom: None,
                },
                &broad,
            )
            .expect("the first retained record fits");
        runtime.leo_memo.pending.push(PendingWaiter {
            key: CompletionIndexKey {
                position: 0,
                nonterminal: 0,
                pass: RecognitionPass::Strict,
            },
            waiter: node,
        });

        let caps = ParseCapProfile::builder().sppf_nodes(1).build();
        let error = runtime
            .store_leo(
                node,
                Some(LeoPath {
                    top_waiter: node,
                    inner: None,
                }),
                &caps,
            )
            .expect_err("storing a second retained record must fail before allocating");
        assert_eq!(
            (error.resource, error.limit, error.consumed, error.requested),
            (ResourceKind::SppfNodes, 1, 1, 1)
        );
        assert_eq!(runtime.leo_forest.links, []);
    }
}
