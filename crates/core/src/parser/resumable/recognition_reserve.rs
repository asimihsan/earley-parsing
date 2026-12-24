//! Fallible geometric growth; initial capacity is independent of resource caps.
use super::ResourceFailure;
use super::recognition_types::{HashMap, HashSet, allocation};
use std::hash::Hash;

pub(super) fn vector<T>(items: &mut Vec<T>, limit: usize) -> Result<(), ResourceFailure> {
    if items.len() == items.capacity() {
        let capacity = items.capacity().saturating_mul(2).max(8).min(limit);
        let additional = capacity.saturating_sub(items.len());
        if additional == 0 {
            return Err(allocation(limit, 1));
        }
        items
            .try_reserve_exact(additional)
            .map_err(|_| allocation(limit, additional))?;
    }
    Ok(())
}

pub(super) fn map<K: Eq + Hash, V>(
    items: &mut HashMap<K, V>,
    limit: usize,
) -> Result<(), ResourceFailure> {
    if items.len() == items.capacity() {
        items.try_reserve(1).map_err(|_| allocation(limit, 1))?;
    }
    Ok(())
}

pub(super) fn set<K: Eq + Hash>(
    items: &mut HashSet<K>,
    limit: usize,
) -> Result<(), ResourceFailure> {
    if items.len() == items.capacity() {
        items.try_reserve(1).map_err(|_| allocation(limit, 1))?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn vector_grows_geometrically_without_reserving_the_hard_cap() {
        let mut items = Vec::new();
        vector(&mut items, 1000).unwrap();
        assert_eq!(items.capacity(), 8);
        for i in 0..1000 {
            vector(&mut items, 1000).unwrap();
            items.push(i);
            assert!(items.capacity() <= 1000);
        }
        assert_eq!(items, (0..1000).collect::<Vec<_>>());
        assert_eq!(vector(&mut items, 1000), Err(allocation(1000, 1)));
        assert_eq!(vector::<u8>(&mut Vec::new(), 0), Err(allocation(0, 1)));
    }

    #[test]
    fn hashed_storage_reserves_each_growth_before_insertion() {
        let mut mappings = HashMap::default();
        let mut members = HashSet::default();
        for i in 0..1000 {
            map(&mut mappings, 1000).unwrap();
            set(&mut members, 1000).unwrap();
            assert!(mappings.capacity() > mappings.len());
            assert!(members.capacity() > members.len());
            mappings.insert(i, i + 1);
            members.insert(i);
        }
        for i in 0..1000 {
            assert_eq!(mappings.get(&i), Some(&(i + 1)));
            assert!(members.contains(&i));
        }
    }
}
