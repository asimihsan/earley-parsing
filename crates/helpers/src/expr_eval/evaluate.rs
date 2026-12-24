// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::approx_backend::{ApproxPowBackend, AstroFloatApproxBackend};
use super::{
    ApproxMode, BinaryOp, DivisionByZeroPolicy, EvalContext, EvalError, EvalErrorCode, EvalNumber,
    EvalPolicy, EvalResult, ExprIr, ExprResolver, ResolveValue, SourceOrigin,
};
use num_bigint::{BigInt, BigUint, Sign};
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

/// Evaluate an expression IR tree using consumer-provided resolver context.
///
/// Determinism guarantees:
/// - depth-first, left-to-right traversal,
/// - first-failure return behavior,
/// - stable typed error codes.
///
/// # Errors
/// Returns [`EvalError`] when symbol resolution fails, inputs are non-finite,
/// division-by-zero is encountered, power operation is undefined/unsupported, or
/// the evaluation result is non-finite.
pub fn evaluate_expr<R: ExprResolver>(expr: &ExprIr, ctx: &EvalContext<'_, R>) -> EvalResult {
    evaluate_expr_inner(expr, ctx)
}

fn evaluate_expr_inner<R: ExprResolver>(expr: &ExprIr, ctx: &EvalContext<'_, R>) -> EvalResult {
    match expr {
        ExprIr::Number(node) => ensure_valid_input(node.value.clone(), node.origin, ctx.policy),
        ExprIr::Symbol(node) => match ctx.resolver.resolve_symbol(&node.path) {
            ResolveValue::Found(value) => ensure_valid_input(value, node.origin, ctx.policy),
            ResolveValue::Missing => Err(EvalError::new(
                EvalErrorCode::UnknownSymbol,
                node.origin,
                Some(node.path.clone()),
            )),
        },
        ExprIr::Unary(node) => {
            let value = evaluate_expr_inner(&node.expr, ctx)?;
            apply_unary_op(value, node.op, node.origin, ctx.policy)
        }
        ExprIr::Binary(node) => {
            let left = evaluate_expr_inner(&node.left, ctx)?;
            let right = evaluate_expr_inner(&node.right, ctx)?;

            if node.op == BinaryOp::Divide && is_zero(&right) {
                return match ctx.policy.division_by_zero {
                    DivisionByZeroPolicy::Error => Err(EvalError::new(
                        EvalErrorCode::DivisionByZero,
                        node.origin,
                        None,
                    )),
                };
            }

            apply_binary_op(&left, &right, node.op, node.origin, ctx.policy)
        }
    }
}

fn ensure_valid_input(
    value: EvalNumber,
    origin: Option<SourceOrigin>,
    policy: EvalPolicy,
) -> EvalResult {
    if matches!(value, EvalNumber::Approx(_)) && policy.approx.mode == ApproxMode::ExactOnly {
        return Err(EvalError::new(
            EvalErrorCode::ApproximationRequired,
            origin,
            None,
        ));
    }

    if policy.reject_non_finite_inputs && !is_finite_number(&value) {
        return Err(EvalError::new(EvalErrorCode::NonFiniteInput, origin, None));
    }
    Ok(value)
}

fn ensure_valid_result(value: EvalNumber, origin: Option<SourceOrigin>) -> EvalResult {
    if !is_finite_number(&value) {
        return Err(EvalError::new(EvalErrorCode::NonFiniteResult, origin, None));
    }
    Ok(value)
}

fn apply_unary_op(
    value: EvalNumber,
    op: super::UnaryOp,
    origin: Option<SourceOrigin>,
    policy: EvalPolicy,
) -> EvalResult {
    match value {
        EvalNumber::Exact(exact) => {
            let result = match op {
                super::UnaryOp::Positive => exact,
                super::UnaryOp::Negative => -exact,
            };
            Ok(EvalNumber::Exact(result))
        }
        EvalNumber::Approx(approx) => {
            ensure_approx_allowed(origin, policy)?;
            let result = match op {
                super::UnaryOp::Positive => approx.value,
                super::UnaryOp::Negative => -approx.value,
            };
            ensure_valid_result(EvalNumber::approx_from_f64(result), origin)
        }
    }
}

fn apply_binary_op(
    left: &EvalNumber,
    right: &EvalNumber,
    op: BinaryOp,
    origin: Option<SourceOrigin>,
    policy: EvalPolicy,
) -> EvalResult {
    if op == BinaryOp::Power {
        return apply_power_op(left, right, origin, policy);
    }

    if let (EvalNumber::Exact(left), EvalNumber::Exact(right)) = (left, right) {
        let result = match op {
            BinaryOp::Add => left + right,
            BinaryOp::Subtract => left - right,
            BinaryOp::Multiply => left * right,
            BinaryOp::Divide => left / right,
            BinaryOp::Power => unreachable!("handled above"),
        };
        Ok(EvalNumber::Exact(result))
    } else {
        ensure_approx_allowed(origin, policy)?;
        let left = to_approx_f64(left, origin)?;
        let right = to_approx_f64(right, origin)?;
        let result = match op {
            BinaryOp::Add => left + right,
            BinaryOp::Subtract => left - right,
            BinaryOp::Multiply => left * right,
            BinaryOp::Divide => left / right,
            BinaryOp::Power => unreachable!("handled above"),
        };
        ensure_valid_result(EvalNumber::approx_from_f64(result), origin)
    }
}

fn apply_power_op(
    base: &EvalNumber,
    exponent: &EvalNumber,
    origin: Option<SourceOrigin>,
    policy: EvalPolicy,
) -> EvalResult {
    if let (EvalNumber::Exact(base), EvalNumber::Exact(exponent)) = (base, exponent)
        && exponent.is_integer()
    {
        let result = apply_exact_integer_power(base, exponent, origin)?;
        return Ok(EvalNumber::Exact(result));
    }

    if let Some(code) = power_domain_error(base, exponent) {
        return Err(EvalError::new(code, origin, None));
    }

    ensure_approx_allowed(origin, policy)?;
    let base = to_approx_f64(base, origin)?;
    let exponent = to_approx_f64(exponent, origin)?;
    let mut backend =
        AstroFloatApproxBackend::new().map_err(|code| EvalError::new(code, origin, None))?;
    let value = backend
        .pow(base, exponent, policy.approx)
        .map_err(|code| EvalError::new(code, origin, None))?;
    ensure_valid_result(EvalNumber::approx_from_f64(value), origin)
}

fn apply_exact_integer_power(
    base: &BigRational,
    exponent: &BigRational,
    origin: Option<SourceOrigin>,
) -> Result<BigRational, EvalError> {
    let exponent = exponent.to_integer();
    let exponent_sign = exponent.sign();
    let abs_exponent = abs_bigint_to_biguint(&exponent);

    if abs_exponent.is_zero() {
        if base.numer().is_zero() {
            return Err(EvalError::new(EvalErrorCode::UndefinedPower, origin, None));
        }
        return Ok(BigRational::one());
    }

    if exponent_sign == Sign::Minus && base.numer().is_zero() {
        return Err(EvalError::new(EvalErrorCode::UndefinedPower, origin, None));
    }

    let mut value = pow_exact_rational(base, &abs_exponent);
    if exponent_sign == Sign::Minus {
        value = BigRational::one() / value;
    }
    Ok(value)
}

fn pow_exact_rational(base: &BigRational, exponent: &BigUint) -> BigRational {
    let mut acc = BigRational::one();
    let mut factor = base.clone();
    let mut rem = exponent.clone();
    let one = BigUint::one();
    while !rem.is_zero() {
        if (&rem & &one) == one {
            acc *= factor.clone();
        }
        rem >>= 1;
        if !rem.is_zero() {
            factor = &factor * &factor;
        }
    }
    acc
}

fn power_domain_error(base: &EvalNumber, exponent: &EvalNumber) -> Option<EvalErrorCode> {
    if is_zero(base) && is_zero(exponent) {
        return Some(EvalErrorCode::UndefinedPower);
    }

    if is_zero(base) && is_negative(exponent) {
        return Some(EvalErrorCode::UndefinedPower);
    }

    if is_negative(base) && !is_integer(exponent) {
        return Some(EvalErrorCode::ComplexResultUnsupported);
    }

    None
}

fn ensure_approx_allowed(
    origin: Option<SourceOrigin>,
    policy: EvalPolicy,
) -> Result<(), EvalError> {
    if policy.approx.mode == ApproxMode::ExactOnly {
        return Err(EvalError::new(
            EvalErrorCode::ApproximationRequired,
            origin,
            None,
        ));
    }
    Ok(())
}

fn to_approx_f64(value: &EvalNumber, origin: Option<SourceOrigin>) -> Result<f64, EvalError> {
    match value {
        EvalNumber::Exact(exact) => exact
            .to_f64()
            .ok_or_else(|| EvalError::new(EvalErrorCode::NonFiniteResult, origin, None)),
        EvalNumber::Approx(approx) => Ok(approx.value),
    }
}

fn abs_bigint_to_biguint(value: &BigInt) -> BigUint {
    if value.sign() == Sign::Minus {
        let Some(value) = (-value).to_biguint() else {
            unreachable!("negated bigint should be positive");
        };
        value
    } else {
        let Some(value) = value.to_biguint() else {
            unreachable!("non-negative bigint should convert to biguint");
        };
        value
    }
}

fn is_zero(value: &EvalNumber) -> bool {
    match value {
        EvalNumber::Exact(exact) => exact.numer().is_zero(),
        EvalNumber::Approx(approx) => approx.value == 0.0,
    }
}

fn is_negative(value: &EvalNumber) -> bool {
    match value {
        EvalNumber::Exact(exact) => exact.numer().sign() == Sign::Minus,
        EvalNumber::Approx(approx) => approx.value.is_sign_negative() && approx.value != 0.0,
    }
}

fn is_integer(value: &EvalNumber) -> bool {
    match value {
        EvalNumber::Exact(exact) => exact.is_integer(),
        EvalNumber::Approx(approx) => approx.value.is_finite() && approx.value.fract() == 0.0,
    }
}

const fn is_finite_number(value: &EvalNumber) -> bool {
    match value {
        EvalNumber::Exact(_) => true,
        EvalNumber::Approx(approx) => approx.value.is_finite(),
    }
}
