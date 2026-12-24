# Expression evaluation and numeric policy

The expression evaluator consumes a typed arithmetic IR. Grammar adapters
control precedence, associativity and source locations. The evaluator controls
numeric domain transitions and returns typed diagnostics.

## Ownership Boundaries

| Concern | Helper-owned | Consumer or adapter-owned |
|---|---|---|
| IR evaluation semantics | Numeric domain transitions, operator semantics, typed errors | Mapping from parser AST/CST into helper IR |
| Symbol resolution contract | Resolver interface shape and deterministic handling | Namespace semantics and lookup source |
| Approximation policy surface | Policy fields and defaults | Consumer policy selection at call sites |
| Textual precedence and associativity | Not owned directly (IR shape is input) | Parser/adapter mapping from text (`-2^2`, `2^3^2`) |
| Text formatting assertions | Not owned unless helper formatting API is added later | Adapter or consumer tests |

## Numeric literal conversion

The helper crate now owns one canonical numeric-literal text boundary:

- `NumberLiteralText { kind, lexeme }` input model,
- `eval_number_from_literal_text(...) -> Result<EvalNumber, NumberLiteralError>`,
- `validate_number_literal_text(...)` for parse/build-time shape validation,
- shared typed error taxonomy:
  - `LiteralMalformed`
  - `LiteralSeparatorUnsupported`
  - `LiteralExponentOutOfRange`.

Literal conversion policy
- underscore separators are rejected (`LiteralSeparatorUnsupported`),
- decimal exponent guardrail is default-on:
  `MAX_ABS_DECIMAL_EXPONENT = 4096`.

Parser adapter responsibilities
- parser AST keeps numeric literals lossless (`kind + lexeme + span`),
- AST/build validation delegates to helper literal validation,
- language adapters perform structural mapping plus helper conversion;
  conversion policy no longer drifts per language frontend.

## Selected Numeric Model

### Core value domain

```rust
pub enum EvalNumber {
    Exact(BigRational),
    Approx(ApproxNumber),
}
```

- `Exact` represents rational values. Addition, subtraction, multiplication
  and division keep exact operands exact when defined.
- `Approx` represents a floating-point value. Allow approximation in the
  policy before evaluating expressions that need approximate arithmetic.

### Resolver and result contract

- Resolver payload returns `EvalNumber` (or missing) instead of raw `f64`.
- Evaluator returns `Result<EvalNumber, EvalError>`.

### Resolve a symbol

The caller implements `ExprResolver` and supplies it with the evaluation
policy. This resolver gives one query variable an exact value.

```rust
use earley_parsing_helpers::expr_eval::{
    EvalContext, EvalNumber, EvalPolicy, ExprIr, ExprResolver, ResolveValue,
    SymbolNode, SymbolPath, evaluate_expr,
};

struct Parameters;

impl ExprResolver for Parameters {
    fn resolve_symbol(&self, path: &SymbolPath) -> ResolveValue {
        match path.segments.as_slice() {
            [name] if name == "limit" => ResolveValue::Found(EvalNumber::exact_from_i64(4)),
            _ => ResolveValue::Missing,
        }
    }
}

let query_limit = ExprIr::Symbol(SymbolNode {
    path: SymbolPath::from_segments(["limit"]),
    origin: None,
});
let context = EvalContext::new(&Parameters, EvalPolicy::default());
assert_eq!(evaluate_expr(&query_limit, &context), Ok(EvalNumber::exact_from_i64(4)));
```

### Approximation policy model

```rust
pub enum ApproxMode {
    ExactOnly,
    AllowApprox,
}

pub struct ApproxPolicy {
    pub mode: ApproxMode,
    pub precision_bits: u32,
    pub rounding: ApproxRounding,
    pub max_abs_integer_exponent: Option<u32>,
}
```

Default lock:
- `mode`: `ExactOnly`
- `precision_bits`: `256` internal working bits for approximate powers
- `rounding`: nearest-even (`ToEven` in selected backend mapping)
- `max_abs_integer_exponent`: `None`

The integer exponent cap field is reserved. Callers that need a hard bound
should enforce it before evaluation.

## Operator Semantics Contract

Exact operands stay rational through addition, subtraction, multiplication and
division when the operation is defined. If either operand is approximate,
the exact-only policy returns a typed diagnostic.

With two exact power operands, integer exponents stay exact when defined.
Non-integer exponents require the approximation policy even when the
mathematical answer is rational. For example, a square root of four still uses
the approximate path. For exact operands, a zero base with a negative exponent
produces `UndefinedPower`, and a negative base with a non-integer exponent
produces `ComplexResultUnsupported` before approximation policy is considered.

### Normative behavior table

| Input | IR shape or adapter source | Expected result | Exact vs approximate | Expected EvalErrorCode | Error origin |
|---|---|---|---|---|---|
| `2^3` | Canonical IR: `Power(Number(2), Number(3))` | `8` | exact | none | none |
| `2^0` | Canonical IR: integer zero exponent | `1` | exact | none | none |
| `2^-3` | Canonical IR: integer negative exponent | `1/8` | exact | none | none |
| `10^-1` | Canonical IR: integer negative exponent | `1/10` | exact | none | none |
| `0^0` | Canonical IR: both integer | error | n/a | `UndefinedPower` | power node origin |
| `0^-1` | Canonical IR: zero base, negative integer exponent | error | n/a | `UndefinedPower` | power node origin |
| `2^(1/3)` with `ExactOnly` | Canonical IR | error | n/a | `ApproximationRequired` | power node origin |
| `2^(1/3)` with `AllowApprox` | Canonical IR | approximate cbrt(2) | approximate | none | none |
| `2^(1/2)` with `ExactOnly` | Canonical IR | error | n/a | `ApproximationRequired` | power node origin |
| `2^(1/2)` with `AllowApprox` | Canonical IR | approximate sqrt(2) | approximate | none | none |
| `(-4)^(1/2)` with `AllowApprox` | Canonical IR | error | n/a | `ComplexResultUnsupported` | power node origin |

The helper evaluates the supplied IR. The Pkl adapter's parser-backed tests
map `-1.0 ** 0.0` to a negative base raised to zero, giving one. They map
`2.0 ** 3.0 ** 4.0` to a right-associated exponent, giving `2^(3^4)`.

When several operands could fail, the evaluator visits them depth first, left
to right. Origins in the table describe available error metadata when an
origin is attached to the IR node.

## Typed errors

### Power and approximation

- `UndefinedPower`
- `ApproximationRequired`
- `ComplexResultUnsupported`

### Other evaluation errors

- `UnknownSymbol`
- `DivisionByZero`
- `NonFiniteInput`
- `NonFiniteResult`

## Approximation backend

Ordinary approximate arithmetic uses `f64`. Approximate powers use
`astro-float` internally at the selected precision and rounding, with
`f64` inputs and output.
