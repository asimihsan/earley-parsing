// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::schema::{Scenario, Status};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ManifestLayer {
    UpstreamTokens,
    UpstreamParse,
    LocalLex,
    LocalParse,
    Evaluation,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ObservedOutcome {
    Pass,
    Fail,
    Skipped,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum OutcomeClassification {
    ExpectedPass,
    ExpectedFail,
    UnexpectedPass,
    UnexpectedFail,
    Skipped,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LayerReport<'a> {
    scenario_id: &'a str,
    layer: ManifestLayer,
    observed: ObservedOutcome,
    classification: OutcomeClassification,
}

impl OutcomeClassification {
    pub const fn is_expected(self) -> bool {
        matches!(
            self,
            Self::ExpectedPass | Self::ExpectedFail | Self::Skipped
        )
    }
}

impl LayerReport<'_> {
    pub const fn classification(&self) -> OutcomeClassification {
        self.classification
    }
}

pub(super) fn classify_layer_outcome(
    scenario: &Scenario,
    layer: ManifestLayer,
    observed: ObservedOutcome,
) -> LayerReport<'_> {
    let declared = layer_status(scenario, layer);
    let classification = if declared == Status::Skip && observed == ObservedOutcome::Skipped {
        OutcomeClassification::Skipped
    } else if observed == ObservedOutcome::Pass {
        if declared == Status::Pass {
            OutcomeClassification::ExpectedPass
        } else {
            OutcomeClassification::UnexpectedPass
        }
    } else if declared == Status::Xfail && observed == ObservedOutcome::Fail {
        OutcomeClassification::ExpectedFail
    } else {
        OutcomeClassification::UnexpectedFail
    };

    LayerReport {
        scenario_id: scenario.id(),
        layer,
        observed,
        classification,
    }
}

const fn layer_status(scenario: &Scenario, layer: ManifestLayer) -> Status {
    match layer {
        ManifestLayer::UpstreamTokens => scenario.expectations.upstream_tokens.status,
        ManifestLayer::UpstreamParse => scenario.expectations.upstream_parse.status,
        ManifestLayer::LocalLex => scenario.expectations.local_lex.status,
        ManifestLayer::LocalParse => scenario.expectations.local_parse.status,
        ManifestLayer::Evaluation => scenario.expectations.evaluation.status,
    }
}
