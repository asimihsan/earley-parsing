// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "conformance/support.rs"]
mod support;

use earley_parsing_core::ParseOptions;
use earley_parsing_pkl::harness::{dump_tokens, parse_module};
use support::{ManifestLayer, NetworkPolicy, ObservedOutcome, OutcomeClassification, Scenario};

#[test]
fn manifest_loads_and_validates() {
    let manifest = support::load_manifest();
    if let Err(errors) = manifest.validate() {
        panic!("manifest validation failed:\n{}", errors.join("\n"));
    }
}

#[test]
fn manifest_rejects_unknown_fields() {
    let path = support::conformance_dir().join("manifest.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let edited = raw.replacen(
        "\"network_policy\": \"deny\"",
        "\"network_policie\": \"deny\"",
        1,
    );
    assert_ne!(raw, edited, "test fixture should contain network_policy");

    let Err(err) = serde_json::from_str::<support::Manifest>(&edited) else {
        panic!("manifest with unknown network_policie field should not parse");
    };
    assert!(
        err.to_string().contains("unknown field"),
        "expected unknown-field error, got: {err}"
    );
}

#[test]
fn manifest_defaults_network_policy_to_deny() {
    let manifest = support::load_manifest();
    let scenario = manifest
        .scenarios()
        .iter()
        .find(|scenario| scenario.id() == "contract.local-import")
        .unwrap_or_else(|| panic!("expected default-policy scenario"));

    assert_eq!(scenario.network_policy(), &NetworkPolicy::Deny);
}

#[test]
fn manifest_status_reporting_distinguishes_outcomes() {
    let manifest = support::load_manifest();
    let pass_scenario = scenario(&manifest, "contract.module-assignment");
    let xfail_scenario = scenario(&manifest, "contract.local-import");

    assert_eq!(
        pass_scenario
            .classify_layer_outcome(ManifestLayer::LocalLex, ObservedOutcome::Pass)
            .classification(),
        OutcomeClassification::ExpectedPass
    );
    assert_eq!(
        pass_scenario
            .classify_layer_outcome(ManifestLayer::LocalLex, ObservedOutcome::Fail)
            .classification(),
        OutcomeClassification::UnexpectedFail
    );
    assert_eq!(
        xfail_scenario
            .classify_layer_outcome(ManifestLayer::LocalLex, ObservedOutcome::Fail)
            .classification(),
        OutcomeClassification::ExpectedFail
    );
    assert_eq!(
        xfail_scenario
            .classify_layer_outcome(ManifestLayer::LocalLex, ObservedOutcome::Pass)
            .classification(),
        OutcomeClassification::UnexpectedPass
    );
    assert_eq!(
        pass_scenario
            .classify_layer_outcome(ManifestLayer::Evaluation, ObservedOutcome::Skipped)
            .classification(),
        OutcomeClassification::Skipped
    );
    assert_eq!(
        pass_scenario
            .classify_layer_outcome(ManifestLayer::LocalLex, ObservedOutcome::Skipped)
            .classification(),
        OutcomeClassification::UnexpectedFail
    );
}

#[test]
fn manifest_local_layer_expectations_match_current_behavior() {
    let manifest = support::load_manifest();
    for scenario in manifest.scenarios() {
        let input_path = scenario.entry_path();
        let input = std::fs::read_to_string(&input_path)
            .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));

        let lex_observed = if dump_tokens(&input).is_ok() {
            ObservedOutcome::Pass
        } else {
            ObservedOutcome::Fail
        };
        assert_expected(scenario, ManifestLayer::LocalLex, lex_observed);

        let parse_observed = if scenario.is_module_entrypoint() {
            match parse_module(&input, parser_options()) {
                Ok(result) if result.accepted => ObservedOutcome::Pass,
                Ok(_) | Err(_) => ObservedOutcome::Fail,
            }
        } else {
            ObservedOutcome::Skipped
        };
        assert_expected(scenario, ManifestLayer::LocalParse, parse_observed);
    }
}

fn scenario<'a>(manifest: &'a support::Manifest, id: &str) -> &'a Scenario {
    manifest
        .scenarios()
        .iter()
        .find(|scenario| scenario.id() == id)
        .unwrap_or_else(|| panic!("expected manifest scenario {id}"))
}

fn parser_options() -> ParseOptions {
    ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build()
}

fn assert_expected(scenario: &Scenario, layer: ManifestLayer, observed: ObservedOutcome) {
    let report = scenario.classify_layer_outcome(layer, observed);
    assert!(
        report.classification().is_expected(),
        "unexpected manifest outcome for {scenario_id} {layer:?}: {report:?}",
        scenario_id = scenario.id(),
    );
}
