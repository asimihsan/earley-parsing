// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]
#![allow(clippy::missing_const_for_fn)]
#![allow(clippy::expect_used)]

use criterion::{Criterion, criterion_group, criterion_main};
use earley_parsing_helpers::expr_eval::{
    ApproxMode, ApproxPolicy, ApproxRounding, BinaryExpr, BinaryOp, EvalContext, EvalNumber,
    EvalPolicy, ExprIr, ExprResolver, NumberNode, ResolveValue, SymbolPath, evaluate_expr,
};
use std::hint::black_box;

struct NoResolver;

impl ExprResolver for NoResolver {
    fn resolve_symbol(&self, _path: &SymbolPath) -> ResolveValue {
        ResolveValue::Missing
    }
}

fn exact_num(value: i64) -> ExprIr {
    ExprIr::Number(NumberNode {
        value: EvalNumber::exact_from_i64(value),
        origin: None,
    })
}

fn approx_num(value: f64) -> ExprIr {
    ExprIr::Number(NumberNode {
        value: EvalNumber::approx_from_f64(value),
        origin: None,
    })
}

fn pow(base: ExprIr, exponent: ExprIr) -> ExprIr {
    ExprIr::Binary(BinaryExpr {
        left: Box::new(base),
        op: BinaryOp::Power,
        right: Box::new(exponent),
        origin: None,
    })
}

fn exact_power_large_integer_exponent(c: &mut Criterion) {
    let resolver = NoResolver;
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let expr = pow(exact_num(2), exact_num(2048));
    c.bench_function("expr_eval_pow_exact_2_pow_2048", |b| {
        b.iter(|| {
            let value = evaluate_expr(black_box(&expr), black_box(&ctx))
                .expect("exact integer exponent should evaluate");
            black_box(value);
        });
    });
}

fn approx_power_large_exponent(c: &mut Criterion) {
    let resolver = NoResolver;
    let ctx = EvalContext::new(
        &resolver,
        EvalPolicy {
            division_by_zero: earley_parsing_helpers::expr_eval::DivisionByZeroPolicy::Error,
            approx: ApproxPolicy {
                mode: ApproxMode::AllowApprox,
                precision_bits: 256,
                rounding: ApproxRounding::ToEven,
                max_abs_integer_exponent: None,
            },
            reject_non_finite_inputs: true,
        },
    );
    let expr = pow(approx_num(1.000_000_1), approx_num(1_000_000.0));
    c.bench_function("expr_eval_pow_approx_1p0000001_pow_1e6", |b| {
        b.iter(|| {
            let value = evaluate_expr(black_box(&expr), black_box(&ctx))
                .expect("approx pow should evaluate");
            black_box(value);
        });
    });
}

criterion_group!(
    benches,
    exact_power_large_integer_exponent,
    approx_power_large_exponent
);
criterion_main!(benches);
