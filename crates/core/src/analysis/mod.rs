// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Static grammar *analysis* helpers.
//!
//! Everything inside this module runs **once** when a `Grammar` is built (or in
//! a build script) and produces read-only tables that the parsing engine may
//! consult for optimisations or diagnostics.
//!
//! Currently implemented:
//! • [`nullable`]    – fast fixed-point set of ε-deriving non-terminals.
//! • [`first_follow`] – classical FIRST/FOLLOW sets used mainly for tests and
//!   future conflict analysis.
//!
//! Planned helpers (names tentative):
//! • `nullable`   – fast bit-set of nullable non-terminals (already duplicated
//!   in `grammar`, will be refactored here).
//! • `lr0` / `lr1` – LR cores for LRE(k) acceleration.
//!

pub mod first_follow;
pub mod nullable;
// coming soon: lr0, lr_regular...
