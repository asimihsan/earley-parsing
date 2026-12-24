// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Runtime **Earley parser** internals.
//!
//! The sub-modules form a graph of *pure data structures* that the
//! [`driver`](crate::earley::driver) orchestrates:
//!
//! ```text
//! Item  ← stored in ─ Chart ─► column per input index
//!
//! SPPF (parse forest) – built in lock-step, shares sub-spans
//! ```
//!
//! High-level roles:
//! * [`item`]  – 96-bit value type identifying a dotted production.
//! * [`chart`] – per-input-offset sets of items (Earley columns).
//! * [`sppf`]  – DAG that shares parse trees across ambiguities.
//!
//! *None* of these modules know about tokens or I/O; that's all handled by the
//! higher-level driver and the public `Earley` iterator in `parser.rs` (to be
//! added).

/// Earley dotted item value type.
pub mod item;

/// Earley chart columns and helper methods.
pub mod chart;

/// Shared Packed Parse Forest implementation.
pub mod sppf;

/// Earley **driver** – the orchestrator that runs the predict / scan / complete
/// fix-point loop.
pub mod driver;

/// Leo right-recursion optimisation for Earley parsing.
pub mod leo;
