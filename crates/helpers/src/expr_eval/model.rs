// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use std::error::Error;
use std::fmt;

use num_rational::BigRational;

/// Source-origin metadata represented as UTF-8 byte offsets.
///
/// The range follows half-open interval semantics: `[span_start, span_end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceOrigin {
    /// Start byte offset (inclusive).
    pub span_start: u32,
    /// End byte offset (exclusive).
    pub span_end: u32,
}

impl SourceOrigin {
    /// Create a new source-origin range.
    #[must_use]
    pub const fn new(span_start: u32, span_end: u32) -> Self {
        Self {
            span_start,
            span_end,
        }
    }
}

/// Symbol path represented as normalized path segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolPath {
    /// Ordered path segments.
    pub segments: Vec<String>,
}

impl SymbolPath {
    /// Build a symbol path from path segments.
    #[must_use]
    pub fn from_segments<Seg, Iter>(segments: Iter) -> Self
    where
        Seg: Into<String>,
        Iter: IntoIterator<Item = Seg>,
    {
        Self {
            segments: segments.into_iter().map(Into::into).collect(),
        }
    }

    /// Return whether the path has no segments.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}

impl fmt::Display for SymbolPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = self.segments.iter();
        if let Some(first) = parts.next() {
            write!(f, "{first}")?;
            for part in parts {
                write!(f, ".{part}")?;
            }
            return Ok(());
        }
        Ok(())
    }
}

/// Number literal IR node.
#[derive(Debug, Clone, PartialEq)]
pub struct NumberNode {
    /// Numeric value.
    pub value: EvalNumber,
    /// Optional source origin metadata.
    pub origin: Option<SourceOrigin>,
}

/// Symbol-reference IR node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolNode {
    /// Symbol path.
    pub path: SymbolPath,
    /// Optional source origin metadata.
    pub origin: Option<SourceOrigin>,
}

/// Unary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Unary plus.
    Positive,
    /// Unary minus.
    Negative,
}

/// Binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Subtract,
    /// `*`
    Multiply,
    /// `/`
    Divide,
    /// `^`
    Power,
}

/// Unary expression IR node.
#[derive(Debug, Clone, PartialEq)]
pub struct UnaryExpr {
    /// Unary operator.
    pub op: UnaryOp,
    /// Operand expression.
    pub expr: Box<ExprIr>,
    /// Optional source origin metadata.
    pub origin: Option<SourceOrigin>,
}

/// Binary expression IR node.
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryExpr {
    /// Left operand.
    pub left: Box<ExprIr>,
    /// Binary operator.
    pub op: BinaryOp,
    /// Right operand.
    pub right: Box<ExprIr>,
    /// Optional source origin metadata.
    pub origin: Option<SourceOrigin>,
}

/// Language-neutral expression IR.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprIr {
    /// Number literal.
    Number(NumberNode),
    /// Symbol reference.
    Symbol(SymbolNode),
    /// Unary expression.
    Unary(UnaryExpr),
    /// Binary expression.
    Binary(BinaryExpr),
}

/// Resolver return value.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolveValue {
    /// Symbol was found with numeric payload.
    Found(EvalNumber),
    /// Symbol was not found in current consumer context.
    Missing,
}

/// Consumer-provided symbol resolver.
pub trait ExprResolver {
    /// Resolve a symbol path to a numeric value or missing result.
    fn resolve_symbol(&self, path: &SymbolPath) -> ResolveValue;
}

/// Approximate-value rounding mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApproxRounding {
    /// Round to nearest, ties to even.
    ToEven,
}

/// Approximation behavior mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApproxMode {
    /// Disallow approximation transitions.
    ExactOnly,
    /// Allow approximation transitions.
    AllowApprox,
}

/// Approximation policy options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApproxPolicy {
    /// Approximation mode.
    pub mode: ApproxMode,
    /// Approximation precision in bits.
    pub precision_bits: u32,
    /// Approximation rounding strategy.
    pub rounding: ApproxRounding,
    /// Optional maximum absolute integer exponent guardrail.
    pub max_abs_integer_exponent: Option<u32>,
}

impl Default for ApproxPolicy {
    fn default() -> Self {
        Self {
            mode: ApproxMode::ExactOnly,
            precision_bits: 256,
            rounding: ApproxRounding::ToEven,
            max_abs_integer_exponent: None,
        }
    }
}

/// Division-by-zero handling policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DivisionByZeroPolicy {
    /// Return a typed evaluation error.
    Error,
}

/// Evaluation policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvalPolicy {
    /// Division-by-zero behavior.
    pub division_by_zero: DivisionByZeroPolicy,
    /// Approximation behavior and settings.
    pub approx: ApproxPolicy,
    /// Reject non-finite inputs from literals or resolvers.
    pub reject_non_finite_inputs: bool,
}

impl Default for EvalPolicy {
    fn default() -> Self {
        Self {
            division_by_zero: DivisionByZeroPolicy::Error,
            approx: ApproxPolicy::default(),
            reject_non_finite_inputs: true,
        }
    }
}

/// Evaluation context.
#[derive(Debug, Clone, Copy)]
pub struct EvalContext<'a, R: ExprResolver> {
    /// Symbol resolver.
    pub resolver: &'a R,
    /// Evaluation policy.
    pub policy: EvalPolicy,
}

impl<'a, R: ExprResolver> EvalContext<'a, R> {
    /// Create a new evaluation context.
    #[must_use]
    pub const fn new(resolver: &'a R, policy: EvalPolicy) -> Self {
        Self { resolver, policy }
    }
}

/// Typed evaluator failure codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalErrorCode {
    /// Symbol was not found by resolver.
    UnknownSymbol,
    /// Division by zero was encountered.
    DivisionByZero,
    /// Input literal/resolved value was non-finite.
    NonFiniteInput,
    /// Computed expression result was non-finite.
    NonFiniteResult,
    /// Approximation is required but policy disallows it.
    ApproximationRequired,
    /// Power operation is undefined for given operands.
    UndefinedPower,
    /// Result would require complex numbers, unsupported in this helper.
    ComplexResultUnsupported,
}

/// Typed evaluator error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError {
    /// Stable error code.
    pub code: EvalErrorCode,
    /// Optional origin for the failing expression node.
    pub origin: Option<SourceOrigin>,
    /// Optional symbol payload for symbol-resolution failures.
    pub symbol: Option<SymbolPath>,
}

impl EvalError {
    pub(crate) const fn new(
        code: EvalErrorCode,
        origin: Option<SourceOrigin>,
        symbol: Option<SymbolPath>,
    ) -> Self {
        Self {
            code,
            origin,
            symbol,
        }
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.code, &self.symbol, &self.origin) {
            (EvalErrorCode::UnknownSymbol, Some(path), Some(origin)) => {
                write!(
                    f,
                    "unknown symbol `{path}` at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::UnknownSymbol, Some(path), None) => {
                write!(f, "unknown symbol `{path}`")
            }
            (EvalErrorCode::DivisionByZero, _, Some(origin)) => {
                write!(
                    f,
                    "division by zero at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::DivisionByZero, _, None) => write!(f, "division by zero"),
            (EvalErrorCode::NonFiniteInput, _, Some(origin)) => {
                write!(
                    f,
                    "non-finite input at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::NonFiniteInput, _, None) => write!(f, "non-finite input"),
            (EvalErrorCode::NonFiniteResult, _, Some(origin)) => {
                write!(
                    f,
                    "non-finite result at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::NonFiniteResult, _, None) => write!(f, "non-finite result"),
            (EvalErrorCode::ApproximationRequired, _, Some(origin)) => {
                write!(
                    f,
                    "approximation required at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::ApproximationRequired, _, None) => {
                write!(f, "approximation required")
            }
            (EvalErrorCode::UndefinedPower, _, Some(origin)) => {
                write!(
                    f,
                    "undefined power at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::UndefinedPower, _, None) => write!(f, "undefined power"),
            (EvalErrorCode::ComplexResultUnsupported, _, Some(origin)) => {
                write!(
                    f,
                    "complex result unsupported at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::ComplexResultUnsupported, _, None) => {
                write!(f, "complex result unsupported")
            }
            (EvalErrorCode::UnknownSymbol, None, Some(origin)) => {
                write!(
                    f,
                    "unknown symbol at [{}, {})",
                    origin.span_start, origin.span_end
                )
            }
            (EvalErrorCode::UnknownSymbol, None, None) => write!(f, "unknown symbol"),
        }
    }
}

impl Error for EvalError {}

/// Approximate numeric value wrapper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApproxNumber {
    /// Approximate numeric payload.
    pub value: f64,
}

impl ApproxNumber {
    /// Create a new approximate number.
    #[must_use]
    pub const fn new(value: f64) -> Self {
        Self { value }
    }
}

/// Numeric tower value.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalNumber {
    /// Exact rational number.
    Exact(BigRational),
    /// Explicit approximate number.
    Approx(ApproxNumber),
}

impl EvalNumber {
    /// Return the numeric value-kind.
    #[must_use]
    pub const fn kind(&self) -> ValueKind {
        match self {
            Self::Exact(_) => ValueKind::Exact,
            Self::Approx(_) => ValueKind::Approx,
        }
    }

    /// Build an exact value from an integer.
    #[must_use]
    pub fn exact_from_i64(value: i64) -> Self {
        Self::Exact(BigRational::from_integer(value.into()))
    }

    /// Build an exact value from an `f64` when finite.
    #[must_use]
    pub fn exact_from_f64(value: f64) -> Option<Self> {
        BigRational::from_float(value).map(Self::Exact)
    }

    /// Build an approximate value from `f64`.
    #[must_use]
    pub const fn approx_from_f64(value: f64) -> Self {
        Self::Approx(ApproxNumber::new(value))
    }
}

/// Discriminates exact and approximate evaluator number payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// Exact rational value.
    Exact,
    /// Explicit approximate value.
    Approx,
}

/// Evaluator result alias.
pub type EvalResult = Result<EvalNumber, EvalError>;
