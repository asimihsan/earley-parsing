// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Shared expression-evaluation primitives.
//!
//! This module provides a minimal language-neutral IR and deterministic
//! evaluator for arithmetic expressions.
//!
//! Scope of this helper:
//! - expression IR nodes (`ExprIr`) for arithmetic subset evaluation,
//! - resolver trait boundary for consumer-owned symbol lookup,
//! - deterministic typed error/result surface.
//!
//! Out of scope:
//! - parsing expression strings,
//! - product/runtime fallback policy (for example `fallback_unresolved`),
//! - language-specific semantics beyond numeric arithmetic.

mod approx_backend;
mod evaluate;
mod literal_numbers;
mod model;

pub use evaluate::evaluate_expr;
pub use literal_numbers::{
    MAX_ABS_DECIMAL_EXPONENT, NumberLiteralError, NumberLiteralErrorCode, NumberLiteralKind,
    NumberLiteralText, eval_number_from_literal_text, validate_number_literal_text,
};
pub use model::{
    ApproxMode, ApproxNumber, ApproxPolicy, ApproxRounding, BinaryExpr, BinaryOp,
    DivisionByZeroPolicy, EvalContext, EvalError, EvalErrorCode, EvalNumber, EvalPolicy,
    EvalResult, ExprIr, ExprResolver, NumberNode, ResolveValue, SourceOrigin, SymbolNode,
    SymbolPath, UnaryExpr, UnaryOp, ValueKind,
};

#[cfg(test)]
mod tests;
