// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::schema::{
    ArtifactScope, EvaluationExpectation, EvaluationProvenanceKind, Expectations, LayerExpectation,
    Manifest, ReasonCode, Scenario, Source, SourceKind, Status, conformance_dir,
};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

pub(super) fn validate_manifest(manifest: &Manifest) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if manifest.version != 1 {
        errors.push(format!(
            "manifest version must be 1, got {}",
            manifest.version
        ));
    }
    if manifest.transition_note.trim().is_empty() {
        errors.push("transition_note must explain legacy fixture treatment".to_owned());
    }
    if manifest.scenarios.is_empty() {
        errors.push("manifest must contain at least one scenario".to_owned());
    }

    let mut ids = HashSet::new();
    let root = conformance_dir();
    for scenario in &manifest.scenarios {
        validate_scenario(scenario, &root, &mut ids, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_scenario(
    scenario: &Scenario,
    conformance_dir: &Path,
    ids: &mut HashSet<String>,
    errors: &mut Vec<String>,
) {
    if !ids.insert(scenario.id.clone()) {
        errors.push(format!("duplicate scenario id '{}'", scenario.id));
    }
    if !is_identifier_like(&scenario.id) {
        errors.push(format!("scenario id '{}' must be path-safe", scenario.id));
    }

    validate_relative_path(&scenario.id, "root", &scenario.root, errors);
    validate_relative_path(&scenario.id, "entry", &scenario.entry, errors);
    let scenario_root = conformance_dir.join(&scenario.root);
    if !scenario_root.is_dir() {
        errors.push(format!(
            "{} root does not exist or is not a directory: {}",
            scenario.id,
            scenario_root.display()
        ));
    }

    validate_existing_file(
        &scenario.id,
        &scenario_root,
        &scenario.entry,
        "entry",
        errors,
    );
    for aux in &scenario.auxiliary {
        validate_relative_path(&scenario.id, "auxiliary", aux, errors);
        validate_existing_file(&scenario.id, &scenario_root, aux, "auxiliary", errors);
    }

    validate_import_roots(&scenario.id, &scenario_root, &scenario.import_roots, errors);
    validate_artifact_scope(
        &scenario.id,
        &scenario_root,
        &scenario.entry,
        &scenario.artifact_scope,
        errors,
    );
    validate_tags(&scenario.id, &scenario.tags, errors);
    validate_source(&scenario.id, &scenario.source, errors);
    validate_expectations(
        &scenario.id,
        &scenario.expectations,
        scenario.xfail_reason,
        errors,
    );

    if scenario.module_uri.trim().is_empty() {
        errors.push(format!("{} module_uri must not be empty", scenario.id));
    }
}

fn validate_relative_path(id: &str, field: &str, path: &Path, errors: &mut Vec<String>) {
    if path.as_os_str().is_empty() || path.is_absolute() {
        errors.push(format!("{id} {field} must be a non-empty relative path"));
    }
    if path.components().any(|part| {
        matches!(
            part,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        errors.push(format!(
            "{id} {field} must not escape the conformance directory"
        ));
    }
}

fn validate_existing_file(
    id: &str,
    root: &Path,
    path: &Path,
    field: &str,
    errors: &mut Vec<String>,
) {
    if !root.join(path).is_file() {
        errors.push(format!("{id} {field} file is missing: {}", path.display()));
    }
}

fn validate_import_roots(
    id: &str,
    root: &Path,
    import_roots: &[PathBuf],
    errors: &mut Vec<String>,
) {
    if import_roots.is_empty() {
        errors.push(format!("{id} import_roots must not be empty"));
        return;
    }

    let mut seen = HashSet::new();
    for import_root in import_roots {
        validate_relative_path(id, "import_roots", import_root, errors);
        if !seen.insert(import_root) {
            errors.push(format!(
                "{id} import_roots contains duplicate {}",
                import_root.display()
            ));
        }
        if !root.join(import_root).is_dir() {
            errors.push(format!(
                "{id} import root is missing or not a directory: {}",
                import_root.display()
            ));
        }
    }
}

fn validate_artifact_scope(
    id: &str,
    root: &Path,
    entry: &Path,
    artifact_scope: &ArtifactScope,
    errors: &mut Vec<String>,
) {
    match artifact_scope {
        ArtifactScope::Entry => validate_existing_file(id, root, entry, "artifact entry", errors),
        ArtifactScope::AllLocal => {
            if collect_local_pkl_files(root).is_empty() {
                errors.push(format!("{id} all-local artifact scope found no .pkl files"));
            }
        }
        ArtifactScope::Files { files } => {
            if files.is_empty() {
                errors.push(format!(
                    "{id} explicit artifact_scope files must not be empty"
                ));
            }
            for file in files {
                validate_relative_path(id, "artifact_scope.files", file, errors);
                validate_existing_file(id, root, file, "artifact", errors);
            }
        }
    }
}

fn collect_local_pkl_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("pkl") {
                found.push(path);
            }
        }
    }
    found
}

fn validate_tags(id: &str, tags: &[String], errors: &mut Vec<String>) {
    if tags.is_empty() {
        errors.push(format!("{id} tags must not be empty"));
    }
    let mut seen = HashSet::new();
    for tag in tags {
        if !is_identifier_like(tag) || !seen.insert(tag) {
            errors.push(format!("{id} tag '{tag}' must be unique and path-safe"));
        }
    }
}

fn validate_source(id: &str, source: &Source, errors: &mut Vec<String>) {
    if source.name.trim().is_empty() {
        errors.push(format!("{id} source.name must not be empty"));
    }
    if matches!(source.kind, SourceKind::Pklr) && source.uri.as_deref().unwrap_or("").is_empty() {
        errors.push(format!("{id} pklr source entries must include source.uri"));
    }
}

fn validate_expectations(
    id: &str,
    expectations: &Expectations,
    xfail_reason: Option<ReasonCode>,
    errors: &mut Vec<String>,
) {
    validate_layer(id, "upstream_tokens", &expectations.upstream_tokens, errors);
    validate_layer(id, "upstream_parse", &expectations.upstream_parse, errors);
    validate_layer(id, "local_lex", &expectations.local_lex, errors);
    validate_layer(id, "local_parse", &expectations.local_parse, errors);
    validate_evaluation(id, &expectations.evaluation, errors);

    let has_xfail = [
        &expectations.upstream_tokens,
        &expectations.upstream_parse,
        &expectations.local_lex,
        &expectations.local_parse,
    ]
    .iter()
    .any(|layer| layer.status == Status::Xfail)
        || expectations.evaluation.status == Status::Xfail;

    if has_xfail && xfail_reason.is_none() {
        errors.push(format!(
            "{id} xfail_reason is required when any layer is xfail"
        ));
    }
    if !has_xfail && xfail_reason.is_some() {
        errors.push(format!(
            "{id} xfail_reason must be null without an xfail layer"
        ));
    }
}

fn validate_layer(id: &str, layer: &str, expectation: &LayerExpectation, errors: &mut Vec<String>) {
    validate_status_reason(id, layer, expectation.status, expectation.reason, errors);
    validate_notes(
        id,
        layer,
        expectation.status,
        expectation.notes.as_deref(),
        errors,
    );
}

fn validate_evaluation(id: &str, expectation: &EvaluationExpectation, errors: &mut Vec<String>) {
    validate_status_reason(
        id,
        "evaluation",
        expectation.status,
        expectation.reason,
        errors,
    );
    validate_notes(
        id,
        "evaluation",
        expectation.status,
        expectation.notes.as_deref(),
        errors,
    );
    if expectation.status == Status::Pass {
        if matches!(
            expectation.provenance.kind,
            EvaluationProvenanceKind::None | EvaluationProvenanceKind::PklrCandidate
        ) {
            errors.push(format!(
                "{id} evaluation pass requires promoted provenance, not raw pklr or none"
            ));
        }
        if expectation
            .promotion_criteria
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            errors.push(format!("{id} evaluation pass requires promotion_criteria"));
        }
    }
}

fn validate_status_reason(
    id: &str,
    layer: &str,
    status: Status,
    reason: Option<ReasonCode>,
    errors: &mut Vec<String>,
) {
    match (status, reason) {
        (Status::Pass, Some(_)) => {
            errors.push(format!(
                "{id} {layer} pass status must not include a reason"
            ));
        }
        (Status::Xfail | Status::Skip, None) => {
            errors.push(format!("{id} {layer} non-pass status requires a reason"));
        }
        _ => {}
    }
}

fn validate_notes(
    id: &str,
    layer: &str,
    status: Status,
    notes: Option<&str>,
    errors: &mut Vec<String>,
) {
    if status != Status::Pass && notes.unwrap_or("").trim().is_empty() {
        errors.push(format!(
            "{id} {layer} non-pass status should explain the blocker"
        ));
    }
}

fn is_identifier_like(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}
