// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Helper macros for change tracking and event capture.
//!
//! These macros resolve to *no-ops* when the `events` cargo feature is **not**
//! enabled so that the optimizer can remove all bookkeeping code paths in
//! production builds.

/// Append a `Change` to the current `changes` vector **only** when the
/// `events` feature is active.
#[cfg(feature = "events")]
#[macro_export]
macro_rules! push_change {
    ($vec:expr, $change:expr) => {
        $vec.push($change);
    };
}

/// No-op variant compiled when the `events` feature is **disabled**.
#[cfg(not(feature = "events"))]
#[macro_export]
macro_rules! push_change {
    ($vec:expr, $change:expr) => {
        // feature off – discard change at compile-time
    };
}

/// Create a new triggers vector **only** when the `events` feature is active.
#[cfg(feature = "events")]
#[macro_export]
macro_rules! new_triggers {
    () => {
        Vec::new()
    };
    ( $( $trig:expr ),+ $(,)? ) => {
        vec![ $( $trig ),+ ]
    };
}

/// No-op variant compiled when the `events` feature is **disabled**.
#[cfg(not(feature = "events"))]
#[macro_export]
macro_rules! new_triggers {
    ( $( $trig:expr ),* $(,)? ) => {
        ()
    };
}

/// Push a `Trigger` to the triggers vector **only** when the `events` feature is active.
#[cfg(feature = "events")]
#[macro_export]
macro_rules! push_trigger {
    ($vec:expr, $trigger:expr) => {
        $vec.push($trigger);
    };
}

/// No-op variant compiled when the `events` feature is **disabled**.
#[cfg(not(feature = "events"))]
#[macro_export]
macro_rules! push_trigger {
    ($vec:expr, $trigger:expr) => {
        // feature off – discard trigger at compile-time
    };
}
