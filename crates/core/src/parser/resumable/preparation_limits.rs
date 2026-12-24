use super::preparation_input::{Cursor, PreparedGrammar};
use super::{ParseCapProfile, Phase, ResourceFailure, ResourceKind};

pub const fn check_len(
    caps: &ParseCapProfile,
    resource: ResourceKind,
    value: usize,
) -> Result<(), ResourceFailure> {
    let limit = limit_for(caps, resource);
    caps.check(Phase::Preparation, resource, 0, value, limit)
}

pub const fn check_id(caps: &ParseCapProfile, value: usize) -> Result<(), ResourceFailure> {
    caps.check(
        Phase::Preparation,
        ResourceKind::PreparedIndexEntries,
        value,
        1,
        caps.prepared_index_entries,
    )
}

pub fn add_prepared_bytes(
    caps: &ParseCapProfile,
    consumed: &mut usize,
    requested: usize,
) -> Result<(), ResourceFailure> {
    caps.check(
        Phase::Preparation,
        ResourceKind::PreparedIdentityBytes,
        *consumed,
        requested,
        caps.prepared_identity_bytes,
    )?;
    *consumed += requested;
    Ok(())
}

pub const fn failure(
    caps: &ParseCapProfile,
    resource: ResourceKind,
    consumed: usize,
    requested: usize,
) -> ResourceFailure {
    ResourceFailure {
        phase: Phase::Preparation,
        resource,
        limit: limit_for(caps, resource),
        consumed,
        requested,
    }
}

pub const fn allocation_failure(
    limit: usize,
    consumed: usize,
    requested: usize,
) -> ResourceFailure {
    ResourceFailure {
        phase: Phase::Preparation,
        resource: ResourceKind::Allocation,
        limit,
        consumed,
        requested,
    }
}

pub fn next_production<K>(raw: &PreparedGrammar<K>, production: usize) -> Cursor {
    if production + 1 < raw.productions.len() {
        Cursor::ProductionLhs {
            production: production + 1,
            byte: 0,
        }
    } else {
        Cursor::AllocateGroups { next: 0, total: 0 }
    }
}

const fn limit_for(caps: &ParseCapProfile, resource: ResourceKind) -> usize {
    match resource {
        ResourceKind::Productions => caps.productions,
        ResourceKind::RhsSymbols => caps.total_rhs_symbols,
        ResourceKind::Terminals => caps.terminals,
        ResourceKind::Transitions => caps.total_transitions,
        ResourceKind::Allocation => 0,
        ResourceKind::PreparedIndexEntries => caps.prepared_index_entries,
        ResourceKind::PreparedIdentityBytes => caps.prepared_identity_bytes,
        ResourceKind::SourceBytes => caps.source_bytes,
        ResourceKind::Cohorts => caps.cohorts,
        ResourceKind::CohortMembers => caps.total_cohort_members,
        ResourceKind::LatticeEdges => caps.lattice_edges,
        ResourceKind::Positions => caps.positions,
        ResourceKind::ChartItems => caps.chart_items,
        ResourceKind::SppfNodes => caps.sppf_nodes,
        ResourceKind::PackedEdges => caps.packed_edges,
        ResourceKind::TraversalTasks => caps.traversal_tasks,
        ResourceKind::TraversalChoices => caps.traversal_choices,
        ResourceKind::TraversalFrames => caps.traversal_frames,
        ResourceKind::TraversalActive => caps.traversal_active,
        ResourceKind::DerivationOutput => caps.derivation_output,
    }
}

#[cfg(test)]
mod tests {
    use super::allocation_failure;
    use crate::parser::resumable::{Phase, ResourceKind};

    #[test]
    fn allocation_failure_preserves_the_owning_limit_and_operands() {
        let error = allocation_failure(17, 3, 5);
        assert_eq!(error.phase, Phase::Preparation);
        assert_eq!(error.resource, ResourceKind::Allocation);
        assert_eq!(error.limit, 17);
        assert_eq!(error.consumed, 3);
        assert_eq!(error.requested, 5);
    }
}
