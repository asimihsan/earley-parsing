// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Forward-looking PKL adapter boundary sketch tests for shared expr-eval helper.
//!
//! This test intentionally constrains adaptation to arithmetic-safe subset and
//! verifies unsupported operators are rejected in the adapter boundary layer.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "support/mod.rs"]
mod support;

use earley_parsing_core::cst::CstNode;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_helpers::expr_eval::{
    ApproxMode, BinaryExpr, BinaryOp, EvalContext, EvalError, EvalErrorCode, EvalNumber,
    EvalPolicy, ExprIr, ExprResolver, NumberNode, ResolveValue, SymbolNode, SymbolPath, UnaryExpr,
    UnaryOp, ValueKind, evaluate_expr,
};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v4;
use earley_parsing_pkl::{PklParseTok, PklTok};
use std::collections::BTreeMap;
use support::{
    extract_deterministic_cst_default, lex_fixture_as_parse_tokens, subtree_contains_terminal,
};

#[derive(Debug, Clone, PartialEq)]
enum PklExprAdapterStub {
    Int(i32),
    Decimal(f64),
    Ident(Vec<String>),
    UnaryMinus(Box<Self>),
    Add(Box<Self>, Box<Self>),
    Multiply(Box<Self>, Box<Self>),
    Power(Box<Self>, Box<Self>),
    IsType(Box<Self>, String),
    Coalesce(Box<Self>, Box<Self>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PklAdapterBoundaryError {
    UnsupportedOperator(&'static str),
}

fn adapt_stub(expr: &PklExprAdapterStub) -> Result<ExprIr, PklAdapterBoundaryError> {
    match expr {
        PklExprAdapterStub::Int(value) => Ok(ExprIr::Number(NumberNode {
            value: EvalNumber::exact_from_i64(i64::from(*value)),
            origin: None,
        })),
        PklExprAdapterStub::Decimal(value) => Ok(ExprIr::Number(NumberNode {
            value: EvalNumber::exact_from_f64(*value).expect("finite decimal literal"),
            origin: None,
        })),
        PklExprAdapterStub::Ident(segments) => Ok(ExprIr::Symbol(SymbolNode {
            path: SymbolPath {
                segments: segments.clone(),
            },
            origin: None,
        })),
        PklExprAdapterStub::UnaryMinus(inner) => Ok(ExprIr::Unary(UnaryExpr {
            op: UnaryOp::Negative,
            expr: Box::new(adapt_stub(inner)?),
            origin: None,
        })),
        PklExprAdapterStub::Add(left, right) => Ok(ExprIr::Binary(BinaryExpr {
            left: Box::new(adapt_stub(left)?),
            op: BinaryOp::Add,
            right: Box::new(adapt_stub(right)?),
            origin: None,
        })),
        PklExprAdapterStub::Multiply(left, right) => Ok(ExprIr::Binary(BinaryExpr {
            left: Box::new(adapt_stub(left)?),
            op: BinaryOp::Multiply,
            right: Box::new(adapt_stub(right)?),
            origin: None,
        })),
        PklExprAdapterStub::Power(left, right) => Ok(ExprIr::Binary(BinaryExpr {
            left: Box::new(adapt_stub(left)?),
            op: BinaryOp::Power,
            right: Box::new(adapt_stub(right)?),
            origin: None,
        })),
        PklExprAdapterStub::IsType(..) => Err(PklAdapterBoundaryError::UnsupportedOperator("is")),
        PklExprAdapterStub::Coalesce(..) => Err(PklAdapterBoundaryError::UnsupportedOperator("??")),
    }
}

/// Parser-backed precedence adapter mapping using real PKL expr-v4 CST fixtures.
fn parse_fixture_to_stub_by_parser_mapping(stem: &str) -> PklExprAdapterStub {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens(stem);
    let grammar =
        pkl_grammar_expr_v4().unwrap_or_else(|err| panic!("failed to build expr grammar: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let result = parser.parse(&tokens, options);
    assert!(
        result.accepted,
        "fixture should parse: {}",
        input_path.display()
    );

    let cst = extract_deterministic_cst_default(&result, &parser, &tokens, &input, &input_path);
    let (lhs, rhs) =
        find_pow_operands(&cst).unwrap_or_else(|| panic!("expected power node in fixture CST"));

    match stem {
        "expr_unary_minus_pow_ok" => {
            // Fixture: `-1.0 ** 0.0`
            // If unary-minus is inside pow lhs, mapping is `(-1.0) ** 0.0`; otherwise `-(1.0 ** 0.0)`.
            if subtree_contains_minus(lhs) {
                PklExprAdapterStub::Power(
                    Box::new(PklExprAdapterStub::UnaryMinus(Box::new(
                        PklExprAdapterStub::Decimal(1.0),
                    ))),
                    Box::new(PklExprAdapterStub::Decimal(0.0)),
                )
            } else {
                PklExprAdapterStub::UnaryMinus(Box::new(PklExprAdapterStub::Power(
                    Box::new(PklExprAdapterStub::Decimal(1.0)),
                    Box::new(PklExprAdapterStub::Decimal(0.0)),
                )))
            }
        }
        "expr_pow_right_assoc_ok" => {
            // Fixture: `2.0 ** 3.0 ** 4.0`
            if subtree_contains_pow(rhs) {
                PklExprAdapterStub::Power(
                    Box::new(PklExprAdapterStub::Decimal(2.0)),
                    Box::new(PklExprAdapterStub::Power(
                        Box::new(PklExprAdapterStub::Decimal(3.0)),
                        Box::new(PklExprAdapterStub::Decimal(4.0)),
                    )),
                )
            } else {
                PklExprAdapterStub::Power(
                    Box::new(PklExprAdapterStub::Power(
                        Box::new(PklExprAdapterStub::Decimal(2.0)),
                        Box::new(PklExprAdapterStub::Decimal(3.0)),
                    )),
                    Box::new(PklExprAdapterStub::Decimal(4.0)),
                )
            }
        }
        _ => panic!("unsupported parser mapping fixture stem: {stem}"),
    }
}

struct MapResolver {
    values: BTreeMap<String, EvalNumber>,
}

impl ExprResolver for MapResolver {
    fn resolve_symbol(&self, path: &SymbolPath) -> ResolveValue {
        self.values
            .get(&path.to_string())
            .cloned()
            .map_or(ResolveValue::Missing, ResolveValue::Found)
    }
}

fn evaluate_with_policy(
    expr: &PklExprAdapterStub,
    policy: EvalPolicy,
) -> Result<EvalNumber, EvalError> {
    let ir = adapt_stub(expr).expect("stub should adapt");
    let resolver = MapResolver {
        values: BTreeMap::new(),
    };
    let ctx = EvalContext::new(&resolver, policy);
    evaluate_expr(&ir, &ctx)
}

fn eval_policy_allow_approx() -> EvalPolicy {
    EvalPolicy {
        approx: earley_parsing_helpers::expr_eval::ApproxPolicy {
            mode: ApproxMode::AllowApprox,
            ..EvalPolicy::default().approx
        },
        ..EvalPolicy::default()
    }
}

fn assert_exact_fraction(value: &EvalNumber, expected: &str) {
    let EvalNumber::Exact(value) = value else {
        panic!("expected exact rational output, got {value:?}");
    };
    assert_eq!(value.to_string(), expected);
}

#[test]
fn pkl_stub_arithmetic_subset_can_use_shared_evaluator() {
    let expr = PklExprAdapterStub::Add(
        Box::new(PklExprAdapterStub::Int(1)),
        Box::new(PklExprAdapterStub::Multiply(
            Box::new(PklExprAdapterStub::Ident(vec!["x".to_string()])),
            Box::new(PklExprAdapterStub::UnaryMinus(Box::new(
                PklExprAdapterStub::Decimal(-2.0),
            ))),
        )),
    );
    let ir = adapt_stub(&expr).expect("arithmetic subset should adapt");

    let resolver = MapResolver {
        values: BTreeMap::from([("x".to_string(), EvalNumber::exact_from_i64(3))]),
    };
    let ctx = EvalContext::new(&resolver, EvalPolicy::default());
    let value = evaluate_expr(&ir, &ctx).expect("adapted arithmetic expression should evaluate");
    assert_eq!(value, EvalNumber::exact_from_i64(7));
}

#[test]
fn pkl_stub_rejects_non_v1_operators_at_adapter_boundary() {
    let expr = PklExprAdapterStub::Coalesce(
        Box::new(PklExprAdapterStub::Ident(vec!["a".to_string()])),
        Box::new(PklExprAdapterStub::Ident(vec!["b".to_string()])),
    );
    let err = adapt_stub(&expr).expect_err("unsupported operator should be rejected");
    assert_eq!(err, PklAdapterBoundaryError::UnsupportedOperator("??"));

    let is_expr = PklExprAdapterStub::IsType(
        Box::new(PklExprAdapterStub::Ident(vec!["x".to_string()])),
        "Int".to_string(),
    );
    let is_err = adapt_stub(&is_expr).expect_err("unsupported `is` operator should be rejected");
    assert_eq!(is_err, PklAdapterBoundaryError::UnsupportedOperator("is"));
}

#[test]
fn pkl_stub_textual_precedence_maps_to_power_semantics() {
    let unary_pow_ast = parse_fixture_to_stub_by_parser_mapping("expr_unary_minus_pow_ok");
    let unary_pow_ir = adapt_stub(&unary_pow_ast).expect("precedence corpus entry should adapt");
    let ExprIr::Binary(BinaryExpr {
        left, op, right, ..
    }) = &unary_pow_ir
    else {
        panic!("expected parser-backed unary/pow mapping to produce a power expression");
    };
    assert_eq!(*op, BinaryOp::Power);
    assert!(matches!(left.as_ref(), ExprIr::Unary(_)));
    assert!(matches!(right.as_ref(), ExprIr::Number(_)));

    let unary_pow_value = evaluate_with_policy(&unary_pow_ast, EvalPolicy::default())
        .expect("parser-backed unary-power case should evaluate");
    assert_eq!(unary_pow_value, EvalNumber::exact_from_i64(1));

    let right_assoc_ast = parse_fixture_to_stub_by_parser_mapping("expr_pow_right_assoc_ok");
    let right_assoc_ir =
        adapt_stub(&right_assoc_ast).expect("precedence corpus entry should adapt");
    assert_eq!(
        right_assoc_ir,
        ExprIr::Binary(BinaryExpr {
            left: Box::new(ExprIr::Number(NumberNode {
                value: EvalNumber::exact_from_i64(2),
                origin: None,
            })),
            op: BinaryOp::Power,
            right: Box::new(ExprIr::Binary(BinaryExpr {
                left: Box::new(ExprIr::Number(NumberNode {
                    value: EvalNumber::exact_from_i64(3),
                    origin: None,
                })),
                op: BinaryOp::Power,
                right: Box::new(ExprIr::Number(NumberNode {
                    value: EvalNumber::exact_from_i64(4),
                    origin: None,
                })),
                origin: None,
            })),
            origin: None,
        })
    );
    let right_assoc_value = evaluate_with_policy(&right_assoc_ast, EvalPolicy::default())
        .expect("parser-backed right-assoc power case should evaluate");
    assert_exact_fraction(&right_assoc_value, "2417851639229258349412352");
}

#[test]
fn pkl_stub_power_regression_corpus_matches_numeric_tower_contract() {
    let exact_cases = [
        (
            PklExprAdapterStub::Power(
                Box::new(PklExprAdapterStub::Int(2)),
                Box::new(PklExprAdapterStub::Int(3)),
            ),
            "8",
        ),
        (
            PklExprAdapterStub::Power(
                Box::new(PklExprAdapterStub::Int(2)),
                Box::new(PklExprAdapterStub::Int(0)),
            ),
            "1",
        ),
        (
            PklExprAdapterStub::Power(
                Box::new(PklExprAdapterStub::Int(2)),
                Box::new(PklExprAdapterStub::Int(-3)),
            ),
            "1/8",
        ),
        (
            PklExprAdapterStub::Power(
                Box::new(PklExprAdapterStub::Int(10)),
                Box::new(PklExprAdapterStub::Int(-1)),
            ),
            "1/10",
        ),
    ];
    for (expr, expected) in exact_cases {
        let value = evaluate_with_policy(&expr, EvalPolicy::default())
            .expect("exact power corpus case should evaluate");
        assert_exact_fraction(&value, expected);
    }

    let undefined_zero_zero = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(0)),
            Box::new(PklExprAdapterStub::Int(0)),
        ),
        EvalPolicy::default(),
    )
    .expect_err("0^0 should be undefined");
    assert_eq!(undefined_zero_zero.code, EvalErrorCode::UndefinedPower);

    let undefined_zero_neg = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(0)),
            Box::new(PklExprAdapterStub::Int(-1)),
        ),
        EvalPolicy::default(),
    )
    .expect_err("0^-1 should be undefined");
    assert_eq!(undefined_zero_neg.code, EvalErrorCode::UndefinedPower);

    let approx_required = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(2)),
            Box::new(PklExprAdapterStub::Decimal(1.0 / 3.0)),
        ),
        EvalPolicy::default(),
    )
    .expect_err("2^(1/3) should require approximation in ExactOnly mode");
    assert_eq!(approx_required.code, EvalErrorCode::ApproximationRequired);

    let approx_allowed = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(2)),
            Box::new(PklExprAdapterStub::Decimal(1.0 / 3.0)),
        ),
        eval_policy_allow_approx(),
    )
    .expect("2^(1/3) should evaluate in AllowApprox mode");
    assert_eq!(approx_allowed.kind(), ValueKind::Approx);

    let complex_unsupported = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(-4)),
            Box::new(PklExprAdapterStub::Decimal(0.5)),
        ),
        eval_policy_allow_approx(),
    )
    .expect_err("(-4)^(1/2) should be rejected as complex-result unsupported");
    assert_eq!(
        complex_unsupported.code,
        EvalErrorCode::ComplexResultUnsupported
    );
}

#[test]
fn pkl_stub_representation_covers_negative_rational_and_approx_outputs() {
    let negative_rational = evaluate_with_policy(
        &PklExprAdapterStub::UnaryMinus(Box::new(PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(2)),
            Box::new(PklExprAdapterStub::Int(-2)),
        ))),
        EvalPolicy::default(),
    )
    .expect("negative rational power expression should evaluate exactly");
    let EvalNumber::Exact(value) = negative_rational else {
        panic!("expected exact negative rational output");
    };
    assert_eq!(value.to_string(), "-1/4");

    let approx_value = evaluate_with_policy(
        &PklExprAdapterStub::Power(
            Box::new(PklExprAdapterStub::Int(2)),
            Box::new(PklExprAdapterStub::Decimal(0.5)),
        ),
        eval_policy_allow_approx(),
    )
    .expect("sqrt(2) should evaluate with approximation enabled");
    let EvalNumber::Approx(approx) = approx_value else {
        panic!("expected approximate output kind");
    };
    assert!(approx.value > 1.4 && approx.value < 1.5);
}

fn subtree_contains_minus(node: &CstNode<PklParseTok>) -> bool {
    subtree_contains_terminal(node, &|kind| {
        matches!(
            kind,
            PklParseTok::MinusBinaryEligible | PklParseTok::MinusUnaryOnly
        )
    })
}

fn subtree_contains_pow(node: &CstNode<PklParseTok>) -> bool {
    subtree_contains_terminal(node, &|kind| kind == PklParseTok::Base(PklTok::Pow))
}

fn find_pow_operands(
    node: &CstNode<PklParseTok>,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    let pow_node =
        find_first_node_with_direct_terminal(node, &|kind| kind == PklParseTok::Base(PklTok::Pow))?;

    let (CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. }) = pow_node
    else {
        return None;
    };

    let pow_idx = children.iter().position(|child| match child {
        CstNode::Terminal { kind, .. } => *kind == PklParseTok::Base(PklTok::Pow),
        _ => false,
    })?;

    if pow_idx == 0 || pow_idx + 1 >= children.len() {
        return None;
    }

    Some((&children[pow_idx - 1], &children[pow_idx + 1]))
}

fn find_first_node_with_direct_terminal<'a>(
    node: &'a CstNode<PklParseTok>,
    pred: &dyn Fn(PklParseTok) -> bool,
) -> Option<&'a CstNode<PklParseTok>> {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            if children.iter().any(|child| match child {
                CstNode::Terminal { kind, .. } => pred(*kind),
                _ => false,
            }) {
                return Some(node);
            }

            for child in children {
                if let Some(found) = find_first_node_with_direct_terminal(child, pred) {
                    return Some(found);
                }
            }

            None
        }
        _ => None,
    }
}
