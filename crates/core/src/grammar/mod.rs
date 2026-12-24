// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Grammar types and utilities.

#![allow(dead_code)]

mod builder;
mod compiled;
mod rhs;
pub mod transform;
mod types;

pub use builder::{
    BinOpParts, DelimitedSepBy0Parts, DelimitedSepBy1Parts, ExprLadderBuilder, ExprLadderParts,
    GrammarBuildError, GrammarBuilder, GrammarBuilderError, ObjectMembersParts, PostfixChainParts,
    PrefixUnaryParts, RuleBuilder, SepBy0Parts, TerminatorMode, TerminatorSetParts,
};
pub use compiled::Grammar;
pub use rhs::IntoRhs;
pub use types::{NonTerm, NonTermMeta, Production, Symbol};
