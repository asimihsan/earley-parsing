// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(dead_code, missing_docs)]

use earley_parsing_core::cst::{CstNode, CstOptions, TokenSpanSource};
use earley_parsing_core::{LexToken, ParseResult, Parser};
use earley_parsing_pkl::PklParseTok;
use earley_parsing_pkl::PklTok;
use earley_parsing_pkl::lex::archive::lex_v3_multiline_strings;
use earley_parsing_pkl::splitting::apply_kind_splitting;
use std::path::{Path, PathBuf};

pub fn lex_fixture_as_parse_tokens(stem: &str) -> (Vec<LexToken<PklParseTok>>, String, PathBuf) {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join(format!("{stem}.pkl"));
    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));

    let tokens = lex_input_as_parse_tokens(&input)
        .unwrap_or_else(|err| panic!("lex failed for {}: {err}", input_path.display()));

    (tokens, input, input_path)
}

pub fn lex_input_as_parse_tokens(input: &str) -> Result<Vec<LexToken<PklParseTok>>, String> {
    let mut full_tokens = lex_v3_multiline_strings(input).map_err(|err| format!("{err}"))?;
    apply_kind_splitting(&mut full_tokens);

    let tokens = full_tokens
        .into_iter()
        .map(|t| LexToken::new_without_lexeme(t.parse_kind, t.span))
        .collect();

    Ok(tokens)
}

pub fn extract_deterministic_cst(
    result: &ParseResult<PklParseTok>,
    parser: &Parser<PklParseTok>,
    tokens: &[LexToken<PklParseTok>],
    input: &str,
    input_path: &Path,
    cst_options: CstOptions,
) -> CstNode<PklParseTok> {
    let source = TokenSpanSource::new(tokens, input);
    let cst1 = result
        .cst(parser.grammar(), &source, cst_options)
        .unwrap_or_else(|err| panic!("cst extraction failed for {}: {err}", input_path.display()));
    let cst2 = result
        .cst(parser.grammar(), &source, cst_options)
        .unwrap_or_else(|err| panic!("cst extraction failed for {}: {err}", input_path.display()));
    assert_eq!(cst1, cst2, "CST extraction should be deterministic");
    cst1
}

pub fn extract_deterministic_cst_default(
    result: &ParseResult<PklParseTok>,
    parser: &Parser<PklParseTok>,
    tokens: &[LexToken<PklParseTok>],
    input: &str,
    input_path: &Path,
) -> CstNode<PklParseTok> {
    extract_deterministic_cst(
        result,
        parser,
        tokens,
        input,
        input_path,
        CstOptions::default(),
    )
}

pub fn extract_deterministic_cst_with_internal(
    result: &ParseResult<PklParseTok>,
    parser: &Parser<PklParseTok>,
    tokens: &[LexToken<PklParseTok>],
    input: &str,
    input_path: &Path,
) -> CstNode<PklParseTok> {
    let cst_options = CstOptions {
        include_epsilons: true,
        include_internal: true,
    };
    extract_deterministic_cst(result, parser, tokens, input, input_path, cst_options)
}

pub fn subtree_contains_tok(node: &CstNode<PklParseTok>, tok: PklTok) -> bool {
    subtree_contains_kind(node, PklParseTok::Base(tok))
}

pub fn subtree_contains_kind(node: &CstNode<PklParseTok>, kind: PklParseTok) -> bool {
    subtree_contains_terminal(node, &|k| k == kind)
}

pub fn subtree_contains_terminal(
    node: &CstNode<PklParseTok>,
    pred: &dyn Fn(PklParseTok) -> bool,
) -> bool {
    match node {
        CstNode::Terminal { kind, .. } => pred(*kind),
        CstNode::Epsilon { .. } => false,
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => children
            .iter()
            .any(|child| subtree_contains_terminal(child, pred)),
    }
}

pub fn find_infix_operands_tok(
    node: &CstNode<PklParseTok>,
    tok: PklTok,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    find_infix_operands_kind(node, PklParseTok::Base(tok))
}

pub fn find_infix_operands_kind(
    node: &CstNode<PklParseTok>,
    kind: PklParseTok,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            if let Some(op_idx) = find_binop_operator_child_index(children, kind)
                && op_idx > 0
                && op_idx + 1 < children.len()
            {
                return Some((&children[op_idx - 1], &children[op_idx + 1]));
            }
            for child in children {
                if let Some(found) = find_infix_operands_kind(child, kind) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn find_binop_operator_child_index(
    children: &[CstNode<PklParseTok>],
    kind: PklParseTok,
) -> Option<usize> {
    for (idx, child) in children.iter().enumerate() {
        match child {
            CstNode::Terminal { kind: k, .. } if *k == kind => return Some(idx),
            CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
                if children.len() != 1 {
                    continue;
                }
                if let CstNode::Terminal { kind: k, .. } = &children[0]
                    && *k == kind
                {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }

    None
}

pub fn assert_all_terminals_have_lexemes(node: &CstNode<PklParseTok>) {
    match node {
        CstNode::Terminal { lexeme, .. } => {
            assert!(
                lexeme.is_some(),
                "expected terminal nodes to include lexemes"
            );
        }
        CstNode::Epsilon { .. } => {}
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                assert_all_terminals_have_lexemes(child);
            }
        }
    }
}
