use super::super::super::{Phase, ResourceFailure, ResourceKind};
use super::allocation;

/// A retained-capacity stack for copy types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CopyBuffer<T: Copy> {
    storage: Vec<Option<T>>,
    len: usize,
}

impl<T: Copy> CopyBuffer<T> {
    pub(super) const fn new() -> Self {
        Self {
            storage: Vec::new(),
            len: 0,
        }
    }

    pub(super) fn reserve(
        &mut self,
        additional: usize,
        limit: usize,
        resource: ResourceKind,
    ) -> Result<(), ResourceFailure> {
        let Some(total) = self.len.checked_add(additional) else {
            return Err(ResourceFailure {
                phase: Phase::Traversal,
                resource,
                limit,
                consumed: self.len,
                requested: additional,
            });
        };
        if total > limit {
            return Err(ResourceFailure {
                phase: Phase::Traversal,
                resource,
                limit,
                consumed: self.len,
                requested: additional,
            });
        }
        let missing_slots = total.saturating_sub(self.storage.len());
        self.storage
            .try_reserve(missing_slots)
            .map_err(|_| allocation(limit, missing_slots))
    }

    pub(super) fn push(&mut self, value: T) {
        if self.len == self.storage.len() {
            self.storage.push(Some(value));
        } else {
            self.storage[self.len] = Some(value);
        }
        self.len += 1;
    }

    pub(super) fn pop(&mut self) -> Option<T> {
        let value = self.get(self.len.saturating_sub(1));
        self.len = self.len.saturating_sub(1);
        value
    }

    pub(super) fn get(&self, index: usize) -> Option<T> {
        (index < self.len)
            .then(|| self.storage.get(index).and_then(Option::as_ref).copied())
            .flatten()
    }

    pub(super) fn set(&mut self, index: usize, value: T) {
        self.storage[index] = Some(value);
    }

    pub(super) fn last(&self) -> Option<T> {
        self.get(self.len.saturating_sub(1))
    }

    pub(super) const fn len(&self) -> usize {
        self.len
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(super) fn set_len(&mut self, len: usize) {
        debug_assert!(len <= self.storage.len());
        self.len = len;
    }

    pub(super) fn reset(&mut self) {
        self.set_len(0);
    }
}

impl<T: Copy> Default for CopyBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}
