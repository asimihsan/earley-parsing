#![allow(missing_docs)]
// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
#![allow(clippy::missing_docs_in_private_items)]
//! Criterion benchmarks for the Earley parsing library.

use criterion::criterion_main;

mod local_lexing;
mod recognize;
mod sppf_traversal;

criterion_main! {
    recognize::benches,
    local_lexing::benches,
    sppf_traversal::benches,
}
