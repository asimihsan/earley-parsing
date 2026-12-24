// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Numeric-literal text validation and conversion for expression evaluation.

use super::EvalNumber;
use num_bigint::BigInt;
use num_rational::BigRational;
use std::error::Error;
use std::fmt;

/// Maximum absolute decimal exponent accepted by literal conversion.
pub const MAX_ABS_DECIMAL_EXPONENT: u32 = 4096;

/// Numeric literal kind for text conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberLiteralKind {
    /// Integer literal text.
    Integer,
    /// Decimal literal text (`.` and/or exponent form).
    Decimal,
}

/// Numeric literal text payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberLiteralText<'a> {
    /// Literal kind.
    pub kind: NumberLiteralKind,
    /// Source literal text.
    pub lexeme: &'a str,
}

/// Typed error code for literal conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberLiteralErrorCode {
    /// Literal text is syntactically malformed.
    LiteralMalformed,
    /// `_` separator usage is unsupported by this conversion policy.
    LiteralSeparatorUnsupported,
    /// Decimal exponent exceeds allowed absolute bound.
    LiteralExponentOutOfRange,
}

/// Typed error for literal conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberLiteralError {
    /// Stable error code.
    pub code: NumberLiteralErrorCode,
    /// Failing literal text.
    pub literal: String,
}

impl NumberLiteralError {
    fn new(code: NumberLiteralErrorCode, literal: &str) -> Self {
        Self {
            code,
            literal: literal.to_string(),
        }
    }
}

impl fmt::Display for NumberLiteralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            NumberLiteralErrorCode::LiteralMalformed => {
                write!(f, "malformed numeric literal `{}`", self.literal)
            }
            NumberLiteralErrorCode::LiteralSeparatorUnsupported => {
                write!(
                    f,
                    "numeric literal separators are unsupported in `{}`",
                    self.literal
                )
            }
            NumberLiteralErrorCode::LiteralExponentOutOfRange => {
                write!(
                    f,
                    "decimal literal exponent is out of range in `{}`",
                    self.literal
                )
            }
        }
    }
}

impl Error for NumberLiteralError {}

/// Validate numeric literal text against conversion policy.
///
/// # Errors
/// Returns a typed error when literal text is malformed, contains separators,
/// or has an out-of-range decimal exponent.
pub fn validate_number_literal_text(
    literal: NumberLiteralText<'_>,
) -> Result<(), NumberLiteralError> {
    parse_number_literal_text(literal).map(|_| ())
}

/// Convert numeric literal text into evaluator numeric tower value.
///
/// # Errors
/// Returns a typed error when literal text is malformed, contains separators,
/// or has an out-of-range decimal exponent.
pub fn eval_number_from_literal_text(
    literal: NumberLiteralText<'_>,
) -> Result<EvalNumber, NumberLiteralError> {
    parse_number_literal_text(literal)
}

fn parse_number_literal_text(
    literal: NumberLiteralText<'_>,
) -> Result<EvalNumber, NumberLiteralError> {
    let lexeme = literal.lexeme;
    if lexeme.is_empty() {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralMalformed,
            lexeme,
        ));
    }
    if lexeme.contains('_') {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralSeparatorUnsupported,
            lexeme,
        ));
    }

    match literal.kind {
        NumberLiteralKind::Integer => parse_integer_literal(lexeme),
        NumberLiteralKind::Decimal => parse_decimal_literal(lexeme),
    }
}

fn parse_integer_literal(lexeme: &str) -> Result<EvalNumber, NumberLiteralError> {
    let (negative, digits) = split_sign(lexeme)?;
    if digits.is_empty() || !digits.as_bytes().iter().all(u8::is_ascii_digit) {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralMalformed,
            lexeme,
        ));
    }

    let mut numer = BigInt::parse_bytes(digits.as_bytes(), 10)
        .ok_or_else(|| NumberLiteralError::new(NumberLiteralErrorCode::LiteralMalformed, lexeme))?;
    if negative {
        numer = -numer;
    }

    Ok(EvalNumber::Exact(BigRational::from_integer(numer)))
}

fn parse_decimal_literal(lexeme: &str) -> Result<EvalNumber, NumberLiteralError> {
    let (negative, rest) = split_sign(lexeme)?;
    let bytes = rest.as_bytes();
    let mut pos = 0usize;

    let int_start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    if pos == int_start {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralMalformed,
            lexeme,
        ));
    }

    let int_part = &rest[..pos];
    let mut frac_digits = "";
    let mut has_fraction = false;
    if pos < bytes.len() && bytes[pos] == b'.' {
        has_fraction = true;
        pos += 1;
        let frac_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == frac_start {
            return Err(NumberLiteralError::new(
                NumberLiteralErrorCode::LiteralMalformed,
                lexeme,
            ));
        }
        frac_digits = &rest[frac_start..pos];
    }

    let mut exp_value: i64 = 0;
    let mut has_exponent = false;
    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        has_exponent = true;
        pos += 1;
        let mut exp_negative = false;
        if pos < bytes.len() && matches!(bytes[pos], b'+' | b'-') {
            exp_negative = bytes[pos] == b'-';
            pos += 1;
        }
        let exp_start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == exp_start {
            return Err(NumberLiteralError::new(
                NumberLiteralErrorCode::LiteralMalformed,
                lexeme,
            ));
        }

        let exp_digits = &rest[exp_start..pos];
        let parsed_abs_exp = parse_unsigned_i64(exp_digits).ok_or_else(|| {
            NumberLiteralError::new(NumberLiteralErrorCode::LiteralExponentOutOfRange, lexeme)
        })?;
        let max_abs = i64::from(MAX_ABS_DECIMAL_EXPONENT);
        if parsed_abs_exp > max_abs {
            return Err(NumberLiteralError::new(
                NumberLiteralErrorCode::LiteralExponentOutOfRange,
                lexeme,
            ));
        }

        exp_value = if exp_negative {
            -parsed_abs_exp
        } else {
            parsed_abs_exp
        };
    }

    if pos != bytes.len() || (!has_fraction && !has_exponent) {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralMalformed,
            lexeme,
        ));
    }

    let combined = format!("{int_part}{frac_digits}");
    let mut numer = BigInt::parse_bytes(combined.as_bytes(), 10)
        .ok_or_else(|| NumberLiteralError::new(NumberLiteralErrorCode::LiteralMalformed, lexeme))?;
    if negative {
        numer = -numer;
    }

    let frac_len = i64::try_from(frac_digits.len())
        .map_err(|_| NumberLiteralError::new(NumberLiteralErrorCode::LiteralMalformed, lexeme))?;
    let scale = exp_value - frac_len;

    let value = if scale >= 0 {
        let pow = ten_pow(u32::try_from(scale).map_err(|_| {
            NumberLiteralError::new(NumberLiteralErrorCode::LiteralMalformed, lexeme)
        })?);
        EvalNumber::Exact(BigRational::from_integer(numer * pow))
    } else {
        let denom = ten_pow(u32::try_from(-scale).map_err(|_| {
            NumberLiteralError::new(NumberLiteralErrorCode::LiteralMalformed, lexeme)
        })?);
        EvalNumber::Exact(BigRational::new(numer, denom))
    };

    Ok(value)
}

fn split_sign(lexeme: &str) -> Result<(bool, &str), NumberLiteralError> {
    if let Some(rest) = lexeme.strip_prefix('-') {
        if rest.is_empty() {
            return Err(NumberLiteralError::new(
                NumberLiteralErrorCode::LiteralMalformed,
                lexeme,
            ));
        }
        return Ok((true, rest));
    }
    let rest = lexeme.strip_prefix('+').unwrap_or(lexeme);
    if rest.is_empty() {
        return Err(NumberLiteralError::new(
            NumberLiteralErrorCode::LiteralMalformed,
            lexeme,
        ));
    }
    Ok((false, rest))
}

fn parse_unsigned_i64(digits: &str) -> Option<i64> {
    let mut value = 0_i64;
    for b in digits.as_bytes() {
        let digit = i64::from(*b - b'0');
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    Some(value)
}

fn ten_pow(power: u32) -> BigInt {
    BigInt::from(10_u8).pow(power)
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_ABS_DECIMAL_EXPONENT, NumberLiteralErrorCode, NumberLiteralKind, NumberLiteralText,
        eval_number_from_literal_text, validate_number_literal_text,
    };
    use crate::expr_eval::EvalNumber;
    use num_rational::BigRational;

    fn convert(
        kind: NumberLiteralKind,
        lexeme: &str,
    ) -> Result<EvalNumber, NumberLiteralErrorCode> {
        eval_number_from_literal_text(NumberLiteralText { kind, lexeme }).map_err(|err| err.code)
    }

    #[test]
    fn acceptance_table_vectors_are_stable() {
        assert_eq!(
            convert(NumberLiteralKind::Integer, "42"),
            Ok(EvalNumber::Exact(BigRational::new(42.into(), 1.into())))
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1.2300"),
            Ok(EvalNumber::Exact(BigRational::new(123.into(), 100.into())))
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e3"),
            Ok(EvalNumber::Exact(BigRational::new(1000.into(), 1.into())))
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e-3"),
            Ok(EvalNumber::Exact(BigRational::new(1.into(), 1000.into())))
        );
        assert!(matches!(
            convert(NumberLiteralKind::Decimal, "1e4096"),
            Ok(EvalNumber::Exact(_))
        ));
        assert!(matches!(
            convert(NumberLiteralKind::Decimal, "1e-4096"),
            Ok(EvalNumber::Exact(_))
        ));
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e4097"),
            Err(NumberLiteralErrorCode::LiteralExponentOutOfRange)
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e-4097"),
            Err(NumberLiteralErrorCode::LiteralExponentOutOfRange)
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e"),
            Err(NumberLiteralErrorCode::LiteralMalformed)
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e+"),
            Err(NumberLiteralErrorCode::LiteralMalformed)
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e-"),
            Err(NumberLiteralErrorCode::LiteralMalformed)
        );
        assert_eq!(
            convert(NumberLiteralKind::Integer, "1_0"),
            Err(NumberLiteralErrorCode::LiteralSeparatorUnsupported)
        );
        assert_eq!(
            convert(NumberLiteralKind::Integer, "1__0"),
            Err(NumberLiteralErrorCode::LiteralSeparatorUnsupported)
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "1e1000000"),
            Err(NumberLiteralErrorCode::LiteralExponentOutOfRange)
        );
    }

    #[test]
    fn validate_and_convert_share_same_outcomes() {
        let valid = NumberLiteralText {
            kind: NumberLiteralKind::Decimal,
            lexeme: "9E-2",
        };
        assert!(validate_number_literal_text(valid).is_ok());
        assert!(eval_number_from_literal_text(valid).is_ok());

        let invalid = NumberLiteralText {
            kind: NumberLiteralKind::Decimal,
            lexeme: "1e+",
        };
        assert_eq!(
            validate_number_literal_text(invalid)
                .expect_err("must fail")
                .code,
            NumberLiteralErrorCode::LiteralMalformed
        );
        assert_eq!(
            eval_number_from_literal_text(invalid)
                .expect_err("must fail")
                .code,
            NumberLiteralErrorCode::LiteralMalformed
        );
    }

    #[test]
    fn integer_kind_rejects_decimal_shapes() {
        assert_eq!(
            convert(NumberLiteralKind::Integer, "7.5"),
            Err(NumberLiteralErrorCode::LiteralMalformed)
        );
        assert_eq!(
            convert(NumberLiteralKind::Integer, "7e2"),
            Err(NumberLiteralErrorCode::LiteralMalformed)
        );
    }

    #[test]
    fn decimal_exponent_bound_constant_is_locked() {
        assert_eq!(MAX_ABS_DECIMAL_EXPONENT, 4096);
    }

    #[test]
    fn optional_sign_is_supported() {
        assert_eq!(
            convert(NumberLiteralKind::Integer, "-2"),
            Ok(EvalNumber::Exact(BigRational::new((-2).into(), 1.into())))
        );
        assert_eq!(
            convert(NumberLiteralKind::Decimal, "+1e2"),
            Ok(EvalNumber::Exact(BigRational::new(100.into(), 1.into())))
        );
    }
}
