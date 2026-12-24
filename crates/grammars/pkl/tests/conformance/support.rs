// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(dead_code)]

#[path = "support/report.rs"]
mod report;
#[path = "support/schema.rs"]
mod schema;
#[path = "support/validation.rs"]
mod validation;

pub use report::{ManifestLayer, ObservedOutcome, OutcomeClassification};
pub use schema::{Manifest, NetworkPolicy, Scenario, conformance_dir, load_manifest};
