// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::expect_used)]

use super::*;
use num_rational::BigRational;
use std::cell::RefCell;
use std::collections::BTreeMap;

struct RecordingResolver {
    values: BTreeMap<String, EvalNumber>,
    looked_up: RefCell<Vec<String>>,
}

impl RecordingResolver {
    fn with_values(values: &[(&str, EvalNumber)]) -> Self {
        Self {
            values: values
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect::<BTreeMap<_, _>>(),
            looked_up: RefCell::new(Vec::new()),
        }
    }
}

impl ExprResolver for RecordingResolver {
    fn resolve_symbol(&self, path: &SymbolPath) -> ResolveValue {
        self.looked_up.borrow_mut().push(path.to_string());
        self.values
            .get(&path.to_string())
            .cloned()
            .map_or(ResolveValue::Missing, ResolveValue::Found)
    }
}

fn num(value: i64) -> ExprIr {
    ExprIr::Number(NumberNode {
        value: EvalNumber::exact_from_i64(value),
        origin: None,
    })
}

fn approx(value: f64) -> ExprIr {
    ExprIr::Number(NumberNode {
        value: EvalNumber::approx_from_f64(value),
        origin: None,
    })
}

fn symbol(name: &str) -> ExprIr {
    ExprIr::Symbol(SymbolNode {
        path: SymbolPath::from_segments([name]),
        origin: None,
    })
}

fn rational(numer: i64, denom: i64) -> ExprIr {
    ExprIr::Number(NumberNode {
        value: EvalNumber::Exact(BigRational::new(numer.into(), denom.into())),
        origin: None,
    })
}

fn pow(base: ExprIr, exponent: ExprIr, origin: Option<SourceOrigin>) -> ExprIr {
    ExprIr::Binary(BinaryExpr {
        left: Box::new(base),
        op: BinaryOp::Power,
        right: Box::new(exponent),
        origin,
    })
}

fn allow_approx_policy() -> EvalPolicy {
    EvalPolicy {
        division_by_zero: DivisionByZeroPolicy::Error,
        approx: ApproxPolicy {
            mode: ApproxMode::AllowApprox,
            precision_bits: 256,
            rounding: ApproxRounding::ToEven,
            max_abs_integer_exponent: None,
        },
        reject_non_finite_inputs: true,
    }
}

#[test]
fn arithmetic_precedence_from_ir_shape_evaluates_correctly() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(num(1)),
        op: BinaryOp::Add,
        right: Box::new(ExprIr::Binary(BinaryExpr {
            left: Box::new(num(2)),
            op: BinaryOp::Multiply,
            right: Box::new(num(3)),
            origin: Some(SourceOrigin::new(4, 9)),
        })),
        origin: Some(SourceOrigin::new(0, 9)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx);
    assert_eq!(value, Ok(EvalNumber::exact_from_i64(7)));
}

#[test]
fn division_stays_exact_for_integer_operands() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(num(1)),
        op: BinaryOp::Divide,
        right: Box::new(num(8)),
        origin: Some(SourceOrigin::new(0, 3)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx).expect("division should stay exact");
    assert_eq!(value, EvalNumber::exact_from_f64(0.125).expect("finite"));
}

#[test]
fn unknown_symbol_is_deterministic_and_left_to_right() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(symbol("left")),
        op: BinaryOp::Add,
        right: Box::new(symbol("right")),
        origin: Some(SourceOrigin::new(0, 10)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("left symbol should fail deterministically before right");
    assert_eq!(err.code, EvalErrorCode::UnknownSymbol);
    assert_eq!(
        err.symbol,
        Some(SymbolPath::from_segments(["left"])),
        "first unknown symbol should be reported",
    );
    assert_eq!(resolver.looked_up.borrow().as_slice(), ["left"]);
}

#[test]
fn divide_by_zero_returns_typed_error_with_origin() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(num(8)),
        op: BinaryOp::Divide,
        right: Box::new(num(0)),
        origin: Some(SourceOrigin::new(12, 17)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("division by zero should return deterministic typed error");
    assert_eq!(err.code, EvalErrorCode::DivisionByZero);
    assert_eq!(err.origin, Some(SourceOrigin::new(12, 17)));
}

#[test]
fn stable_debug_representation_for_ir_and_error() {
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(num(1)),
        op: BinaryOp::Add,
        right: Box::new(symbol("x")),
        origin: Some(SourceOrigin::new(0, 3)),
    });
    assert_eq!(
        format!("{expr:?}"),
        "Binary(BinaryExpr { left: Number(NumberNode { value: Exact(Ratio { numer: 1, denom: 1 }), origin: None }), op: Add, right: Symbol(SymbolNode { path: SymbolPath { segments: [\"x\"] }, origin: None }), origin: Some(SourceOrigin { span_start: 0, span_end: 3 }) })"
    );

    let err = EvalError::new(
        EvalErrorCode::UnknownSymbol,
        Some(SourceOrigin::new(4, 5)),
        Some(SymbolPath::from_segments(["foo"])),
    );
    assert_eq!(
        format!("{err:?}"),
        "EvalError { code: UnknownSymbol, origin: Some(SourceOrigin { span_start: 4, span_end: 5 }), symbol: Some(SymbolPath { segments: [\"foo\"] }) }"
    );
}

#[test]
fn unknown_symbol_error_preserves_symbol_payload_and_origin() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Symbol(SymbolNode {
        path: SymbolPath::from_segments(["section", "item"]),
        origin: Some(SourceOrigin::new(7, 19)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx).expect_err("symbol should not resolve");
    assert_eq!(err.code, EvalErrorCode::UnknownSymbol);
    assert_eq!(
        err.symbol,
        Some(SymbolPath::from_segments(["section", "item"]))
    );
    assert_eq!(err.origin, Some(SourceOrigin::new(7, 19)));
}

#[test]
fn non_finite_input_is_rejected_by_default() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Number(NumberNode {
        value: EvalNumber::approx_from_f64(f64::INFINITY),
        origin: Some(SourceOrigin::new(1, 2)),
    });

    let policy = EvalPolicy {
        division_by_zero: DivisionByZeroPolicy::Error,
        approx: ApproxPolicy {
            mode: ApproxMode::AllowApprox,
            precision_bits: 256,
            rounding: ApproxRounding::ToEven,
            max_abs_integer_exponent: None,
        },
        reject_non_finite_inputs: true,
    };
    let ctx = EvalContext::new(&resolver, policy);
    let err = evaluate_expr(&expr, &ctx).expect_err("infinite literal input should be rejected");
    assert_eq!(err.code, EvalErrorCode::NonFiniteInput);
    assert_eq!(err.origin, Some(SourceOrigin::new(1, 2)));
}

#[test]
fn non_finite_result_is_reported_when_inputs_are_allowed() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(approx(f64::MAX)),
        op: BinaryOp::Multiply,
        right: Box::new(approx(f64::MAX)),
        origin: Some(SourceOrigin::new(1, 10)),
    });

    let policy = EvalPolicy {
        division_by_zero: DivisionByZeroPolicy::Error,
        approx: ApproxPolicy {
            mode: ApproxMode::AllowApprox,
            precision_bits: 256,
            rounding: ApproxRounding::ToEven,
            max_abs_integer_exponent: None,
        },
        reject_non_finite_inputs: false,
    };
    let ctx = EvalContext::new(&resolver, policy);
    let err =
        evaluate_expr(&expr, &ctx).expect_err("overflow should produce non-finite-result error");
    assert_eq!(err.code, EvalErrorCode::NonFiniteResult);
    assert_eq!(err.origin, Some(SourceOrigin::new(1, 10)));
}

#[test]
fn exact_only_mode_rejects_approx_operands() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(approx(1.25)),
        op: BinaryOp::Add,
        right: Box::new(num(2)),
        origin: Some(SourceOrigin::new(0, 6)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("exact-only policy should reject approximation transitions");
    assert_eq!(err.code, EvalErrorCode::ApproximationRequired);
    assert_eq!(err.origin, None);
}

#[test]
fn exact_only_mode_rejects_approx_literal_leaf() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Number(NumberNode {
        value: EvalNumber::approx_from_f64(1.25),
        origin: Some(SourceOrigin::new(2, 6)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("exact-only policy should reject approximate leaf literals");
    assert_eq!(err.code, EvalErrorCode::ApproximationRequired);
    assert_eq!(err.origin, Some(SourceOrigin::new(2, 6)));
}

#[test]
fn exact_only_mode_rejects_approx_resolver_payload() {
    let resolver = RecordingResolver::with_values(&[("x", EvalNumber::approx_from_f64(2.5))]);
    let expr = symbol("x");

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("exact-only policy should reject approximate resolver payloads");
    assert_eq!(err.code, EvalErrorCode::ApproximationRequired);
}

#[test]
fn power_zero_to_zero_is_undefined_with_power_origin() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(0), num(0), Some(SourceOrigin::new(20, 23)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx).expect_err("0^0 should be undefined");
    assert_eq!(err.code, EvalErrorCode::UndefinedPower);
    assert_eq!(err.origin, Some(SourceOrigin::new(20, 23)));
}

#[test]
fn power_zero_to_negative_one_is_undefined_with_power_origin() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(0), num(-1), Some(SourceOrigin::new(30, 34)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx).expect_err("0^-1 should be undefined");
    assert_eq!(err.code, EvalErrorCode::UndefinedPower);
    assert_eq!(err.origin, Some(SourceOrigin::new(30, 34)));
}

#[test]
fn power_ten_to_negative_one_stays_exact() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(10), num(-1), Some(SourceOrigin::new(0, 5)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx).expect("10^-1 should be exact");
    assert_eq!(value.kind(), ValueKind::Exact);
    assert_eq!(
        value,
        EvalNumber::Exact(BigRational::new(1.into(), 10.into()))
    );
}

#[test]
fn power_integer_negative_exponent_is_exact() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), num(-3), Some(SourceOrigin::new(5, 9)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx).expect("2^-3 should be exact");
    assert_eq!(value.kind(), ValueKind::Exact);
    assert_eq!(value, EvalNumber::exact_from_f64(0.125).expect("finite"));
}

#[test]
fn power_two_to_three_stays_exact() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), num(3), Some(SourceOrigin::new(9, 12)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx).expect("2^3 should be exact");
    assert_eq!(value.kind(), ValueKind::Exact);
    assert_eq!(value, EvalNumber::exact_from_i64(8));
}

#[test]
fn power_two_to_zero_stays_exact() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), num(0), Some(SourceOrigin::new(12, 15)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&expr, &ctx).expect("2^0 should be exact");
    assert_eq!(value.kind(), ValueKind::Exact);
    assert_eq!(value, EvalNumber::exact_from_i64(1));
}

#[test]
fn power_non_integer_exponent_requires_approx_in_exact_only_mode() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), rational(1, 3), Some(SourceOrigin::new(40, 46)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("exact-only mode should reject non-integer exponent pow");
    assert_eq!(err.code, EvalErrorCode::ApproximationRequired);
    assert_eq!(err.origin, Some(SourceOrigin::new(40, 46)));
}

#[test]
fn power_non_integer_exponent_uses_approx_backend_when_allowed() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), rational(1, 3), Some(SourceOrigin::new(50, 56)));
    let ctx = EvalContext::new(&resolver, allow_approx_policy());
    let value = evaluate_expr(&expr, &ctx).expect("allow-approx should evaluate non-integer pow");
    assert_eq!(value.kind(), ValueKind::Approx);
    match value {
        EvalNumber::Approx(number) => {
            assert!((number.value - 2f64.cbrt()).abs() < 1e-12);
        }
        EvalNumber::Exact(_) => panic!("expected approximate value"),
    }
}

#[test]
fn power_square_root_requires_approx_in_exact_only_mode() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), rational(1, 2), Some(SourceOrigin::new(56, 62)));
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx).expect_err("sqrt(2) should require approximation");
    assert_eq!(err.code, EvalErrorCode::ApproximationRequired);
    assert_eq!(err.origin, Some(SourceOrigin::new(56, 62)));
}

#[test]
fn power_square_root_uses_approx_backend_when_allowed() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(2), rational(1, 2), Some(SourceOrigin::new(62, 68)));
    let ctx = EvalContext::new(&resolver, allow_approx_policy());
    let value = evaluate_expr(&expr, &ctx).expect("allow-approx should evaluate sqrt(2)");
    assert_eq!(value.kind(), ValueKind::Approx);
    match value {
        EvalNumber::Approx(number) => {
            assert!((number.value - 2f64.sqrt()).abs() < 1e-12);
        }
        EvalNumber::Exact(_) => panic!("expected approximate value"),
    }
}

#[test]
fn power_negative_base_fractional_exponent_is_rejected_as_complex() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = pow(num(-4), rational(1, 2), Some(SourceOrigin::new(60, 67)));
    let ctx = EvalContext::new(&resolver, allow_approx_policy());
    let err = evaluate_expr(&expr, &ctx).expect_err("negative base fractional exponent is complex");
    assert_eq!(err.code, EvalErrorCode::ComplexResultUnsupported);
    assert_eq!(err.origin, Some(SourceOrigin::new(60, 67)));
}

#[test]
fn deterministic_left_failure_wins_over_power_error() {
    let resolver = RecordingResolver::with_values(&[]);
    let expr = ExprIr::Binary(BinaryExpr {
        left: Box::new(symbol("missing")),
        op: BinaryOp::Add,
        right: Box::new(pow(num(0), num(0), Some(SourceOrigin::new(80, 83)))),
        origin: Some(SourceOrigin::new(70, 83)),
    });

    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let err = evaluate_expr(&expr, &ctx)
        .expect_err("left-side unknown symbol should be returned before right-side power error");
    assert_eq!(err.code, EvalErrorCode::UnknownSymbol);
    assert_eq!(err.symbol, Some(SymbolPath::from_segments(["missing"])));
    assert_eq!(resolver.looked_up.borrow().as_slice(), ["missing"]);
}
