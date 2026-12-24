//! Metered saturated counting over the root-reachable packed forest.

use super::super::forest::{ForestAtom, ForestInput, LeoLinkId, StateId};
use super::super::recognition_types::HashMap;
use super::super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};
use crate::TokenKind;

#[derive(Clone, Copy, Debug)]
enum Visit {
    Active,
    Done(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GraphNode {
    Forest(StateId),
    Trail(LeoLinkId),
}

#[derive(Clone, Copy, Debug)]
struct Branch {
    factors: [Option<GraphNode>; 3],
    factor_count: usize,
    next_factor: usize,
    product: u8,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    node: GraphNode,
    edge: Option<usize>,
    branch: Option<Branch>,
    count: u8,
}

#[derive(Debug, Default)]
pub(super) struct DagCount {
    memo: HashMap<GraphNode, Visit>,
    frames: Vec<Frame>,
    next_root: usize,
    count: u8,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum CountStep {
    Pending,
    Cycle,
    Done(u8),
}

impl DagCount {
    pub(super) fn step<K: TokenKind>(
        &mut self,
        forest: &ForestInput<K>,
        caps: &ParseCapProfile,
    ) -> Result<CountStep, ResourceFailure> {
        let Some(frame) = self.frames.last_mut() else {
            return self.count_root(forest, caps);
        };
        if let Some(branch) = frame.branch.as_mut() {
            match branch.factors[..branch.factor_count].get(branch.next_factor) {
                Some(None) => branch.next_factor += 1,
                Some(Some(state)) => match self.memo.get(state) {
                    Some(Visit::Active) => return Ok(CountStep::Cycle),
                    Some(Visit::Done(count)) => {
                        branch.product = (branch.product * count).min(2);
                        branch.next_factor += 1;
                    }
                    None => {
                        let state = *state;
                        self.enter(forest, state, caps)?;
                    }
                },
                None => {
                    frame.count = (frame.count + branch.product).min(2);
                    frame.branch = None;
                }
            }
        } else if let Some(cursor) = frame.edge {
            let entry = forest.backlinks[cursor];
            frame.edge = entry.next;
            let (child, trail) = match entry.backlink.atom {
                Some(ForestAtom::Child(child)) => (Some(GraphNode::Forest(child)), None),
                Some(ForestAtom::Leo(index)) => {
                    let completion = forest.leo.completions[index];
                    (
                        Some(GraphNode::Forest(completion.child)),
                        Some(GraphNode::Trail(completion.first_link)),
                    )
                }
                _ => (None, None),
            };
            frame.branch = Some(Branch {
                factors: [
                    entry.backlink.predecessor.map(GraphNode::Forest),
                    child,
                    trail,
                ],
                factor_count: if trail.is_some() { 3 } else { 2 },
                next_factor: 0,
                product: 1,
            });
        } else {
            let Some(visit) = self.memo.get_mut(&frame.node) else {
                unreachable!("each active frame has a memo entry");
            };
            *visit = Visit::Done(frame.count);
            self.frames.pop();
        }
        Ok(CountStep::Pending)
    }

    fn count_root<K: TokenKind>(
        &mut self,
        forest: &ForestInput<K>,
        caps: &ParseCapProfile,
    ) -> Result<CountStep, ResourceFailure> {
        let Some(&root) = forest.roots.get(self.next_root) else {
            return Ok(CountStep::Done(self.count));
        };
        let root = GraphNode::Forest(root);
        if let Some(Visit::Done(count)) = self.memo.get(&root) {
            self.count = (self.count + count).min(2);
            self.next_root += 1;
        } else {
            self.enter(forest, root, caps)?;
        }
        Ok(CountStep::Pending)
    }

    fn enter<K: TokenKind>(
        &mut self,
        forest: &ForestInput<K>,
        node: GraphNode,
        caps: &ParseCapProfile,
    ) -> Result<(), ResourceFailure> {
        let depth = self.frames.len();
        caps.check(
            Phase::Traversal,
            ResourceKind::TraversalActive,
            depth,
            1,
            caps.traversal_active,
        )?;
        caps.check(
            Phase::Traversal,
            ResourceKind::TraversalFrames,
            depth,
            1,
            caps.traversal_frames,
        )?;
        self.frames
            .try_reserve(1)
            .map_err(|_| allocation(caps.traversal_frames))?;
        self.memo
            .try_reserve(1)
            .map_err(|_| allocation(caps.sppf_nodes))?;
        self.memo.insert(node, Visit::Active);
        let (edge, branch) = match node {
            GraphNode::Forest(state) => (forest.states[state.0 as usize].backlink_head, None),
            GraphNode::Trail(index) => {
                let link = forest.leo.links[index.0 as usize];
                (
                    None,
                    Some(Branch {
                        factors: [
                            Some(GraphNode::Forest(link.waiter)),
                            link.higher.map(GraphNode::Trail),
                            None,
                        ],
                        factor_count: 2,
                        next_factor: 0,
                        product: 1,
                    }),
                )
            }
        };
        self.frames.push(Frame {
            node,
            edge,
            branch,
            count: 0,
        });
        Ok(())
    }
}

const fn allocation(limit: usize) -> ResourceFailure {
    ResourceFailure {
        phase: Phase::Traversal,
        resource: ResourceKind::Allocation,
        limit,
        consumed: 0,
        requested: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::resumable::forest::DenseGrammar;
    use crate::test_util::Tok;
    use std::sync::Arc;

    #[test]
    fn completing_an_active_state_never_grows_a_full_memo() {
        let mut count = DagCount::default();
        count.memo.reserve(3);
        let capacity = count.memo.capacity();
        for index in 0..capacity {
            let state = StateId(u32::try_from(index).expect("small test capacity"));
            count.memo.insert(GraphNode::Forest(state), Visit::Active);
        }
        let state = StateId(0);
        count.frames.push(Frame {
            node: GraphNode::Forest(state),
            edge: None,
            branch: None,
            count: 1,
        });
        let forest = ForestInput::<Tok>::new(
            Arc::new(DenseGrammar {
                start: 0,
                productions: Vec::new(),
                productions_by_lhs: Vec::new(),
                terminal_roles: Arc::new([]),
            }),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(matches!(
            count.step(&forest, &ParseCapProfile::default()),
            Ok(CountStep::Pending)
        ));
        assert!(matches!(
            count.memo.get(&GraphNode::Forest(state)),
            Some(Visit::Done(1))
        ));
        assert_eq!(count.memo.capacity(), capacity);
    }
}
