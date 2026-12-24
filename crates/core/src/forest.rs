// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Public parse-forest types and helpers.

use crate::earley::sppf;

/// Public alias for the shared packed parse forest.
pub type ParseForest<T> = sppf::Sppf<T>;

pub use sppf::packed_visualization::{PackedSppfLabelStyle, PackedSppfVizOpts, VizLimit};
pub use sppf::{ParseCount, ParseTree, SppfId, Traversal, TreeNode};
