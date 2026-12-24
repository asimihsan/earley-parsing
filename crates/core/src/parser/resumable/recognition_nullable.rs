use super::super::forest::{DenseSymbol, ForestAtom, ForestBacklink};
use super::super::recognition_types::{NullableWorkKind, RuntimeItem};
use super::super::{ParseCapProfile, ResourceFailure};
use super::RecognitionRuntime;

impl<K: crate::TokenKind> RecognitionRuntime<K> {
    pub(super) fn process_nullable_work(
        &mut self,
        caps: &ParseCapProfile,
    ) -> Result<bool, ResourceFailure> {
        let work_index = self.nullable_work_cursor;
        let work = self.nullable_work[work_index];
        let Some(link_index) = work.cursor else {
            self.nullable_work_cursor += 1;
            return Ok(false);
        };
        let (linked_state, next) = match work.kind {
            NullableWorkKind::Completion(_) => {
                let link = self.waiter_links[link_index];
                (link.state, link.next)
            }
            NullableWorkKind::Waiter(_) => {
                let link = self.nullable_completion_links[link_index];
                (link.state, link.next)
            }
        };
        self.nullable_work[work_index].cursor = next;
        let (completed, waiter) = match work.kind {
            NullableWorkKind::Completion(completed) => (completed, linked_state),
            NullableWorkKind::Waiter(waiter) => (linked_state, waiter),
        };
        let (completed_production, completed_end, completed_pass) = {
            let data = &self.states[completed.0 as usize];
            (data.production, data.end, data.pass)
        };
        let (waiting_production, waiting_dot, waiting_origin, waiting_pass) = {
            let data = &self.states[waiter.0 as usize];
            (data.production, data.dot, data.origin, data.pass)
        };
        if completed_pass == waiting_pass
            && self.grammar.productions[waiting_production]
                .rhs
                .get(waiting_dot)
                .is_some_and(|symbol| {
                    matches!(
                        symbol,
                        DenseSymbol::Nonterminal(nonterminal)
                            if *nonterminal
                                == self.grammar.productions[completed_production].lhs
                    )
                })
        {
            self.insert(
                completed_end,
                RuntimeItem {
                    production: waiting_production,
                    dot: waiting_dot + 1,
                    origin: waiting_origin,
                    pass: waiting_pass,
                },
                ForestBacklink {
                    predecessor: Some(waiter),
                    atom: Some(ForestAtom::Child(completed)),
                },
                caps,
            )?;
        }
        Ok(false)
    }
}
