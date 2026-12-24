// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! UI tests for compile-time ergonomics and diagnostics.

#![allow(missing_docs)]

#[test]
fn rules_macro_ui() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/ui/*.rs");
}

#[test]
fn builder_helpers_ui() {
    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui-pass/*.rs");
    tests.compile_fail("tests/ui-helper-fail/*.rs");
}
