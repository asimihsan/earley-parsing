// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::report::{LayerReport, ManifestLayer, ObservedOutcome};
use super::validation;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub(super) version: u8,
    pub(super) transition_note: String,
    pub(super) scenarios: Vec<Scenario>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub(super) id: String,
    pub(super) root: PathBuf,
    pub(super) entry: PathBuf,
    pub(super) auxiliary: Vec<PathBuf>,
    pub(super) module_uri: String,
    pub(super) import_roots: Vec<PathBuf>,
    #[serde(default)]
    pub(super) network_policy: NetworkPolicy,
    pub(super) entrypoint: Entrypoint,
    pub(super) tags: Vec<String>,
    pub(super) source: Source,
    pub(super) artifact_scope: ArtifactScope,
    pub(super) expectations: Expectations,
    pub(super) xfail_reason: Option<ReasonCode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub(super) kind: SourceKind,
    pub(super) name: String,
    pub(super) uri: Option<String>,
    pub(super) detail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum SourceKind {
    Local,
    Pklr,
    Upstream,
    Other,
}

#[derive(Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkPolicy {
    #[default]
    Deny,
    LocalOnly,
    Allow,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Entrypoint {
    Module,
    Expr,
    Repl,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum ArtifactScope {
    Entry,
    AllLocal,
    Files { files: Vec<PathBuf> },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Expectations {
    pub(super) upstream_tokens: LayerExpectation,
    pub(super) upstream_parse: LayerExpectation,
    pub(super) local_lex: LayerExpectation,
    pub(super) local_parse: LayerExpectation,
    pub(super) evaluation: EvaluationExpectation,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LayerExpectation {
    pub(super) status: Status,
    pub(super) reason: Option<ReasonCode>,
    pub(super) notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EvaluationExpectation {
    pub(super) status: Status,
    pub(super) reason: Option<ReasonCode>,
    pub(super) notes: Option<String>,
    pub(super) provenance: EvaluationProvenance,
    pub(super) candidate_output: Option<serde_json::Value>,
    pub(super) promotion_criteria: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EvaluationProvenance {
    pub(super) kind: EvaluationProvenanceKind,
    pub(super) detail: Option<String>,
    pub(super) source_uri: Option<String>,
    pub(super) artifact: Option<PathBuf>,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum EvaluationProvenanceKind {
    None,
    PklrCandidate,
    DesignBacked,
    UpstreamObserved,
}

#[derive(Debug, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Status {
    Pass,
    Xfail,
    Skip,
}

#[derive(Debug, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum ReasonCode {
    MissingToken,
    MissingGrammar,
    MissingAst,
    MissingEval,
    InvalidPkl,
    UpstreamLimitation,
    SemanticDispute,
}

pub fn load_manifest() -> Manifest {
    let path = conformance_dir().join("manifest.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()))
}

pub fn conformance_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}

impl Manifest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        validation::validate_manifest(self)
    }

    pub fn scenarios(&self) -> &[Scenario] {
        &self.scenarios
    }
}

impl Scenario {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub const fn network_policy(&self) -> &NetworkPolicy {
        &self.network_policy
    }

    pub fn entry_path(&self) -> PathBuf {
        conformance_dir().join(&self.root).join(&self.entry)
    }

    pub const fn is_module_entrypoint(&self) -> bool {
        matches!(self.entrypoint, Entrypoint::Module)
    }

    pub fn classify_layer_outcome(
        &self,
        layer: ManifestLayer,
        observed: ObservedOutcome,
    ) -> LayerReport<'_> {
        super::report::classify_layer_outcome(self, layer, observed)
    }
}
