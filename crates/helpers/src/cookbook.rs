// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Cookbook for language designers
//!
//! This module is a small “how to” page for language authors building on top of:
//! - `earley-parsing-core` (Earley parser + grammar builder), and
//! - `earley-parsing-helpers` (reusable scanners + text-mode ergonomics).
//!
//! Every snippet is a **doctest**: it compiles and runs under
//! `cargo test -p earley-parsing-helpers`.
//!
//! The examples are intentionally tiny, but they demonstrate the key patterns
//! that prevent subtle local-lexing bugs:
//! - trivia (whitespace/comments) canonicalization,
//! - keyword-vs-ident family handling (cohorts + priority),
//! - overlapping operators under maximal munch (cohorts),
//! - composing scanners + grammar fragments + `Parser::parse_text_unbounded`.
//!
//! ## Text-mode parsing: canonicalize trivia
//!
//! In text-mode local lexing, if you allow whitespace to tokenize arbitrarily
//! (many equivalent ways to split), you can accidentally introduce lexical
//! ambiguity that propagates into parse ambiguity. The simplest “pleasant”
//! strategy is to treat whitespace/comments as trivia and **canonicalize** the
//! input position by skipping trivia deterministically.
//!
//! ```rust
//! use earley_parsing_core::grammar::Symbol;
//! use earley_parsing_core::local_lexing::LongestThenPriority;
//! use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
//! use earley_parsing_helpers::lex::ascii;
//! use earley_parsing_helpers::local_lexing::TextLexerKitBuilder;
//! use std::fmt;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! enum Tok {
//!     Ws,
//!     Ident,
//! }
//!
//! impl fmt::Display for Tok {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         write!(f, "{self:?}")
//!     }
//! }
//!
//! // Grammar: S -> Ident
//! let mut builder = GrammarBuilder::new("S").unwrap();
//! let s = builder.start();
//! builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
//! let grammar = builder.build().unwrap();
//! let parser = Parser::new(grammar);
//!
//! // Lexer+config: treat Ws as trivia (canonicalize) and scan ASCII identifiers.
//! let kit = TextLexerKitBuilder::new()
//!     .whitespace_trivia(Tok::Ws)
//!     .lexer(|b| b.scanner_bytes_option(Tok::Ident, ascii::scan_ident_ascii))
//!     .build();
//! let (mut lexer, lex) = kit.into_parts();
//! let mut selector = LongestThenPriority;
//!
//! let options = TextParseOptions::builder()
//!     .return_forest(false)
//!     .compute_parse_count(false)
//!     .build();
//!
//! // Whitespace is ignored (trivia), so this is accepted.
//! let result = parser
//!     .parse_text_unbounded("hello   \n", &mut lexer, &mut selector, &lex, options)
//!     .unwrap();
//! assert!(result.accepted);
//! ```
//!
//! ## Reserved keywords: keyword-vs-ident cohorts + priorities
//!
//! If you scan identifiers and also scan keywords, you usually want:
//! - `if` to be tokenized as `IfKw` (not `Ident("if")`),
//! - and *all* keyword/ident competitors considered together, even when the
//!   grammar only demands one of them.
//!
//! Use a **cohort** for the family and (optionally) a **priority** to break ties
//! when multiple terminals match the same input.
//!
//! ```rust
//! use earley_parsing_core::grammar::Symbol;
//! use earley_parsing_core::local_lexing::LongestThenPriority;
//! use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
//! use earley_parsing_helpers::lex::ascii;
//! use earley_parsing_helpers::local_lexing::TextLexerKitBuilder;
//! use std::fmt;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! enum Tok {
//!     Ws,
//!     Ident,
//!     IfKw,
//! }
//!
//! impl fmt::Display for Tok {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         write!(f, "{self:?}")
//!     }
//! }
//!
//! // Grammar: S -> Ident (so treating `if` as a reserved keyword rejects it).
//! let mut builder = GrammarBuilder::new("S").unwrap();
//! let s = builder.start();
//! builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
//! // Note: `LexConfig` references must mention terminals that exist in the
//! // grammar. In a real language, `IfKw` appears somewhere, but for this tiny
//! // example we add an unreachable rule so the terminal is known.
//! let unreachable = builder.nt("Unreachable").unwrap();
//! builder.rule(unreachable).rhs([Symbol::T(Tok::IfKw)]);
//! let grammar = builder.build().unwrap();
//! let parser = Parser::new(grammar);
//!
//! let kit = TextLexerKitBuilder::new()
//!     .whitespace_trivia(Tok::Ws)
//!     .lexer(|b| {
//!         b.scanner_bytes_option(Tok::Ident, ascii::scan_ident_ascii)
//!             .byte_literal(Tok::IfKw, b"if")
//!     })
//!     .lex_config(|b| {
//!         b.add_keyword_ident_cohort(Tok::Ident, [Tok::IfKw])
//!             // `Ident` and `IfKw` both match "if"; priority makes `IfKw` win.
//!             .add_priority(Tok::IfKw, 10)
//!     })
//!     .build();
//! let (mut lexer, lex) = kit.into_parts();
//! let mut selector = LongestThenPriority;
//!
//! let options = TextParseOptions::builder()
//!     .return_forest(false)
//!     .compute_parse_count(false)
//!     .build();
//!
//! let reserved = parser
//!     .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, options)
//!     .unwrap();
//! assert!(!reserved.accepted);
//! ```
//!
//! ## Overlapping operators: operator cohorts (maximal munch without “family splitting”)
//!
//! Operators often overlap (`=`, `==`, `===`). Under maximal-munch selection
//! (like [`LongestThenPriority`]), you typically want the longest operator to win
//! *even if the grammar only demanded the shorter one* at that position.
//!
//! This is exactly what **operator cohorts** provide: demand of one member
//! expands to “consider the whole family.”
//!
//! ```rust
//! use earley_parsing_core::grammar::Symbol;
//! use earley_parsing_core::local_lexing::LongestThenPriority;
//! use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
//! use earley_parsing_helpers::local_lexing::TextLexerKitBuilder;
//! use std::fmt;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! enum Tok {
//!     Ws,
//!     Eq,
//!     EqEq,
//! }
//!
//! impl fmt::Display for Tok {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         write!(f, "{self:?}")
//!     }
//! }
//!
//! // Grammar: S -> "=" "=" (so tokenizing "==" as EqEq causes rejection).
//! let mut builder = GrammarBuilder::new("S").unwrap();
//! let s = builder.start();
//! builder.rule(s).rhs([Symbol::T(Tok::Eq), Symbol::T(Tok::Eq)]);
//! // Same note as above: ensure EqEq is part of the grammar’s terminal set.
//! let unreachable = builder.nt("Unreachable").unwrap();
//! builder.rule(unreachable).rhs([Symbol::T(Tok::EqEq)]);
//! let grammar = builder.build().unwrap();
//! let parser = Parser::new(grammar);
//!
//! let kit = TextLexerKitBuilder::new()
//!     .whitespace_trivia(Tok::Ws)
//!     .lexer(|b| b.byte_literal(Tok::EqEq, b"==").single_byte(Tok::Eq, b'='))
//!     // Important: the cohort forces EqEq to be considered even if the grammar
//!     // only demands Eq at that position.
//!     .lex_config(|b| b.add_operator_cohort([Tok::Eq, Tok::EqEq]))
//!     .build();
//! let (mut lexer, lex) = kit.into_parts();
//! let mut selector = LongestThenPriority;
//!
//! let options = TextParseOptions::builder()
//!     .return_forest(false)
//!     .compute_parse_count(false)
//!     .build();
//!
//! let result = parser
//!     .parse_text_unbounded("==", &mut lexer, &mut selector, &lex, options)
//!     .unwrap();
//! assert!(!result.accepted);
//! ```
//!
//! ## Reusable external fragments: internal nonterminals without CST noise
//!
//! Some helpers need to allocate intermediate nonterminals (for correct CFG
//! expansions), but language authors usually don't want those internal symbols
//! to show up in CST output.
//!
//! `GrammarBuilder::internal_nt(...)` is an **advanced** API that lets downstream
//! crates allocate internal nonterminals while preserving the CST invariant:
//! internal symbols are hidden by default and only shown when explicitly
//! requested via `include_internal=true`.
//!
//! ```rust
//! use earley_parsing_core::cst::{CstNode, CstOptions};
//! use earley_parsing_core::grammar::{NonTerm, Symbol};
//! use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
//! use std::fmt;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! enum Tok {
//!     Item,
//! }
//!
//! impl fmt::Display for Tok {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         write!(f, "{self:?}")
//!     }
//! }
//!
//! fn contains_nt(node: &CstNode<Tok>, needle: NonTerm) -> bool {
//!     match node {
//!         CstNode::NonTerminal {
//!             symbol, children, ..
//!         } => *symbol == needle || children.iter().any(|c| contains_nt(c, needle)),
//!         CstNode::Hidden { children, .. } => children.iter().any(|c| contains_nt(c, needle)),
//!         CstNode::Terminal { .. } | CstNode::Epsilon { .. } => false,
//!     }
//! }
//!
//! // Grammar:
//! //   S -> $inner
//! //   $inner -> Item
//! let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
//! let s = builder.start();
//! let inner = builder.internal_nt("inner");
//! builder.rule(s).rhs([Symbol::N(inner)]);
//! builder.rule(inner).rhs([Symbol::T(Tok::Item)]);
//! let grammar = std::sync::Arc::new(builder.build().unwrap());
//! let parser = Parser::new(grammar.clone());
//!
//! let tokens = [Tok::Item];
//! let result = parser.parse(
//!     &tokens,
//!     ParseOptions::builder()
//!         .return_forest(true)
//!         .compute_parse_count(false)
//!         .build(),
//! );
//! assert!(result.accepted);
//!
//! let cst_hidden = result.cst(&grammar, &tokens, CstOptions::default()).unwrap();
//! assert!(!contains_nt(&cst_hidden, inner));
//!
//! let cst_visible = result
//!     .cst(
//!         &grammar,
//!         &tokens,
//!         CstOptions {
//!             include_epsilons: true,
//!             include_internal: true,
//!         },
//!     )
//!     .unwrap();
//! assert!(contains_nt(&cst_visible, inner));
//! ```
//!
//! ## End-to-end example: tiny expression + list literal language
//!
//! This is a miniature “real” language:
//! - a precedence ladder for `*` and `+`,
//! - parenthesized expressions,
//! - list literals with optional trailing comma,
//! - Unicode identifiers, and JSON-like numbers.
//!
//! ```rust
//! use earley_parsing_core::grammar::Symbol;
//! use earley_parsing_core::local_lexing::LongestThenPriority;
//! use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
//! use earley_parsing_helpers::lex::{numbers, unicode_ident};
//! use earley_parsing_helpers::local_lexing::TableTerminalLexBuilder;
//! use earley_parsing_helpers::local_lexing::LexConfigBuilder;
//! use std::fmt;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! enum Tok {
//!     // Trivia (does not appear in the grammar).
//!     Ws,
//!
//!     // Punctuation/operators.
//!     LParen,
//!     RParen,
//!     LBracket,
//!     RBracket,
//!     Comma,
//!     Plus,
//!     Star,
//!
//!     // Atoms.
//!     Ident,
//!     Number,
//! }
//!
//! impl fmt::Display for Tok {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         write!(f, "{self:?}")
//!     }
//! }
//!
//! fn scan_number(bytes: &[u8], start: usize) -> Option<usize> {
//!     let cfg = numbers::NumberScanConfig::json_like();
//!     numbers::scan_number_lenient(bytes, start, cfg).map(|scan| scan.end)
//! }
//!
//! // ---------------------------------------------------------------------
//! // 1) Grammar
//! // ---------------------------------------------------------------------
//! let mut builder = GrammarBuilder::new("Expr").unwrap();
//! let expr = builder.start();
//! let atom = builder.nt("Atom").unwrap();
//! let list = builder.nt("List").unwrap();
//!
//! // Expr precedence ladder (tight → loose):
//! // - `*` binds tighter than `+`
//! builder
//!     .expr_ladder(expr, atom)
//!     .infix_left_named("Mul", [Tok::Star])
//!     .infix_left([Tok::Plus])
//!     .emit()
//!     .unwrap();
//!
//! let t = |tok| Symbol::T(tok);
//!
//! // Atom:
//! // - number
//! // - ident
//! // - parenthesized expression
//! // - list literal
//! builder
//!     .rule(atom)
//!     .rhs([t(Tok::Number)])
//!     .alt([t(Tok::Ident)])
//!     .alt([t(Tok::LParen), Symbol::N(expr), t(Tok::RParen)])
//!     .alt([Symbol::N(list)]);
//!
//! // List literal: `[ expr (, expr)* ,? ]`
//! builder
//!     .delimited_sep_by0_trailing(list)
//!     .open(&Tok::LBracket)
//!     .item(expr)
//!     .sep(&Tok::Comma)
//!     .close(&Tok::RBracket)
//!     .emit();
//!
//! let grammar = builder.build().unwrap();
//! let parser = Parser::new(grammar);
//!
//! // ---------------------------------------------------------------------
//! // 2) Lexer (table-driven) + config
//! // ---------------------------------------------------------------------
//! let lexer = TableTerminalLexBuilder::new()
//!     .whitespace(Tok::Ws)
//!     .single_bytes([
//!         (Tok::LParen, b'('),
//!         (Tok::RParen, b')'),
//!         (Tok::LBracket, b'['),
//!         (Tok::RBracket, b']'),
//!         (Tok::Comma, b','),
//!         (Tok::Plus, b'+'),
//!         (Tok::Star, b'*'),
//!     ])
//!     .scanner_str_option(Tok::Ident, unicode_ident::scan_ident_unicode)
//!     .scanner_bytes_option(Tok::Number, scan_number)
//!     .build();
//!
//! let lex = LexConfigBuilder::new().canonicalize_trivia([Tok::Ws]).build();
//! let mut selector = LongestThenPriority;
//! let options = TextParseOptions::builder()
//!     .return_forest(false)
//!     .compute_parse_count(false)
//!     .build();
//!
//! // ---------------------------------------------------------------------
//! // 3) Representative acceptance checks
//! // ---------------------------------------------------------------------
//! for input in ["a + 2 * 3", "[变量, 1 + 2,]"] {
//!     let mut lexer = lexer.clone();
//!     let accepted = parser
//!         .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
//!         .unwrap()
//!         .accepted;
//!     assert!(accepted, "expected accept: {input}");
//! }
//! ```
//!
//! ## Shared expression-evaluator helper: consumer-owned resolution context
//!
//! `expr_eval` is intentionally separate from parsing:
//! - it evaluates a typed expression IR,
//! - it does not parse strings,
//! - and it does not own product fallback/runtime policy.
//!
//! ```rust
//! use earley_parsing_helpers::expr_eval::{
//!     BinaryExpr, BinaryOp, EvalContext, EvalNumber, EvalPolicy, ExprIr, ExprResolver,
//!     NumberNode, ResolveValue, SymbolNode, SymbolPath, evaluate_expr,
//! };
//! use std::collections::BTreeMap;
//!
//! struct Resolver {
//!     values: BTreeMap<String, EvalNumber>,
//! }
//!
//! impl ExprResolver for Resolver {
//!     fn resolve_symbol(&self, path: &SymbolPath) -> ResolveValue {
//!         match self.values.get(&path.to_string()).cloned() {
//!             Some(value) => ResolveValue::Found(value),
//!             None => ResolveValue::Missing,
//!         }
//!     }
//! }
//!
//! let expr = ExprIr::Binary(BinaryExpr {
//!     left: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(1),
//!         origin: None,
//!     })),
//!     op: BinaryOp::Add,
//!     right: Box::new(ExprIr::Symbol(SymbolNode {
//!         path: SymbolPath::from_segments(["x"]),
//!         origin: None,
//!     })),
//!     origin: None,
//! });
//!
//! let resolver = Resolver {
//!     values: [("x".to_string(), EvalNumber::exact_from_i64(6))]
//!         .into_iter()
//!         .collect(),
//! };
//! let ctx = EvalContext::new(&resolver, EvalPolicy::default());
//! let value = evaluate_expr(&expr, &ctx);
//! assert_eq!(value, Ok(EvalNumber::exact_from_i64(7)));
//! ```
//!
//! ### Exact-rational arithmetic stays exact
//!
//! Integer-only arithmetic and rational-closed operations remain exact:
//!
//! ```rust
//! use earley_parsing_helpers::expr_eval::{
//!     BinaryExpr, BinaryOp, EvalContext, EvalNumber, EvalPolicy, ExprIr, ExprResolver,
//!     NumberNode, ResolveValue, SymbolPath, evaluate_expr,
//! };
//! use num_bigint::BigInt;
//!
//! struct EmptyResolver;
//! impl ExprResolver for EmptyResolver {
//!     fn resolve_symbol(&self, _path: &SymbolPath) -> ResolveValue {
//!         ResolveValue::Missing
//!     }
//! }
//!
//! let expr = ExprIr::Binary(BinaryExpr {
//!     left: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(1),
//!         origin: None,
//!     })),
//!     op: BinaryOp::Divide,
//!     right: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(2),
//!         origin: None,
//!     })),
//!     origin: None,
//! });
//! let resolver = EmptyResolver;
//! let value = evaluate_expr(&expr, &EvalContext::new(&resolver, EvalPolicy::default())).unwrap();
//! let EvalNumber::Exact(rational) = value else {
//!     panic!("expected exact rational output");
//! };
//! assert_eq!(rational.numer(), &BigInt::from(1));
//! assert_eq!(rational.denom(), &BigInt::from(2));
//! ```
//!
//! ### Approximation policy is explicit
//!
//! Non-integer powers require approximation; this is typed and policy-gated:
//!
//! ```rust
//! use earley_parsing_helpers::expr_eval::{
//!     ApproxMode, ApproxPolicy, BinaryExpr, BinaryOp, EvalContext, EvalErrorCode, EvalNumber,
//!     EvalPolicy, ExprIr, ExprResolver, NumberNode, ResolveValue, SymbolPath, ValueKind,
//!     evaluate_expr,
//! };
//!
//! struct EmptyResolver;
//! impl ExprResolver for EmptyResolver {
//!     fn resolve_symbol(&self, _path: &SymbolPath) -> ResolveValue {
//!         ResolveValue::Missing
//!     }
//! }
//!
//! let expr = ExprIr::Binary(BinaryExpr {
//!     left: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(2),
//!         origin: None,
//!     })),
//!     op: BinaryOp::Power,
//!     right: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_f64(0.5).unwrap(),
//!         origin: None,
//!     })),
//!     origin: None,
//! });
//! let resolver = EmptyResolver;
//!
//! let exact_only = evaluate_expr(&expr, &EvalContext::new(&resolver, EvalPolicy::default()))
//!     .expect_err("sqrt(2) is approximation-required in ExactOnly mode");
//! assert_eq!(exact_only.code, EvalErrorCode::ApproximationRequired);
//!
//! let allow_approx_policy = EvalPolicy {
//!     approx: ApproxPolicy {
//!         mode: ApproxMode::AllowApprox,
//!         ..EvalPolicy::default().approx
//!     },
//!     ..EvalPolicy::default()
//! };
//! let approx = evaluate_expr(&expr, &EvalContext::new(&resolver, allow_approx_policy)).unwrap();
//! assert_eq!(approx.kind(), ValueKind::Approx);
//! ```
//!
//! ### Deterministic typed error handling
//!
//! The evaluator returns stable error codes and preserves source origin:
//!
//! ```rust
//! use earley_parsing_helpers::expr_eval::{
//!     BinaryExpr, BinaryOp, EvalContext, EvalErrorCode, EvalNumber, EvalPolicy, ExprIr,
//!     ExprResolver, NumberNode, ResolveValue, SourceOrigin, SymbolPath, evaluate_expr,
//! };
//!
//! struct EmptyResolver;
//! impl ExprResolver for EmptyResolver {
//!     fn resolve_symbol(&self, _path: &SymbolPath) -> ResolveValue {
//!         ResolveValue::Missing
//!     }
//! }
//!
//! let expr = ExprIr::Binary(BinaryExpr {
//!     left: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(0),
//!         origin: Some(SourceOrigin::new(1, 2)),
//!     })),
//!     op: BinaryOp::Power,
//!     right: Box::new(ExprIr::Number(NumberNode {
//!         value: EvalNumber::exact_from_i64(-1),
//!         origin: Some(SourceOrigin::new(3, 5)),
//!     })),
//!     origin: Some(SourceOrigin::new(1, 5)),
//! });
//! let resolver = EmptyResolver;
//! let err = evaluate_expr(&expr, &EvalContext::new(&resolver, EvalPolicy::default()))
//!     .expect_err("0^-1 is undefined");
//! assert_eq!(err.code, EvalErrorCode::UndefinedPower);
//! assert_eq!(err.origin, Some(SourceOrigin::new(1, 5)));
//! ```
//!
//! ## Migrating from v1 `f64` helper usage
//!
//! v1 shape:
//! - resolver payloads and result values were plain `f64`.
//!
//! Numeric-tower shape:
//! - resolver payloads and result values are `EvalNumber`,
//! - consumers can branch on `ValueKind` (`Exact`/`Approx`) where needed,
//! - approximation transitions are explicit (`ExactOnly` vs `AllowApprox`).
