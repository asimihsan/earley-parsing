// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! **Leo right-recursion optimisation** for Earley parsing.
//!
//! Joop Leo (1991) observed that deterministic *right-recursive* productions
//! generate long chains of completion steps that can be collapsed into a single
//! *transitive closure* item.  This reduces Earley's worst-case for such
//! grammars from *O(n²)* to *O(n)*.
//!
//! This module houses the data structures and helper functions required to
//! integrate Leo optimisation with our [`Chart`](super::chart) / [`GSS`](super::gss)
//! driver.  The public API is small: call `leo_complete()` instead of the normal
//! completion when the current production qualifies.
//!
//! The Leo algorithm is a dynamic programming algorithm that computes the
//! Earley items for a given grammar in a bottom-up manner. It is based on the
//! observation that right-recursive grammars can be optimized by transforming
//! them into a left-recursive form.
