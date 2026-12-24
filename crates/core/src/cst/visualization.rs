// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Visualization utilities for [`super::CstNode`].
//!
//! This module renders a CST as a Mermaid flowchart, suitable for documentation and `insta`
//! snapshot tests. Output is deterministic: node ids are assigned in a stable traversal order
//! (`root`, `n1`, `n2`, ...), and children are emitted left-to-right.

use super::CstNode;
use crate::TokenKind;
use crate::grammar::Grammar;
use std::fmt::Write;

/// Options for controlling CST visualization output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CstVizOpts {
    /// Whether to show [`CstNode::Hidden`] nodes.
    ///
    /// When `false` (default), hidden nodes are *spliced away* and their children are attached
    /// directly to the nearest visible ancestor.
    pub show_hidden: bool,

    /// Whether to show [`CstNode::Epsilon`] nodes.
    pub show_epsilons: bool,

    /// Whether to include terminal lexemes when present.
    ///
    /// This is most useful when the CST was extracted from `LexToken<T>` input or from text
    /// local-lexing mode (where lexemes are always available).
    pub show_lexemes: bool,
}

impl Default for CstVizOpts {
    fn default() -> Self {
        Self {
            show_hidden: false,
            show_epsilons: true,
            show_lexemes: false,
        }
    }
}

impl<T: TokenKind> CstNode<T> {
    /// Render this CST as a Mermaid flowchart (`graph TD`).
    #[must_use]
    pub fn to_mermaid(&self, grammar: &Grammar<T>) -> String {
        self.to_mermaid_opts(grammar, CstVizOpts::default())
    }

    /// Render this CST as a Mermaid flowchart (`graph TD`) with custom visualization options.
    #[must_use]
    pub fn to_mermaid_opts(&self, grammar: &Grammar<T>, opts: CstVizOpts) -> String {
        let mut output = String::new();
        let _ = writeln!(output, "graph TD");

        let mut counter = 0usize;

        // Ensure the output always has a concrete "root" node, even when the passed node would be
        // elided by options (e.g. `Hidden` with `show_hidden = false`).
        match self {
            Self::Hidden { children, .. } if !opts.show_hidden => {
                let label = escape_mermaid_label(&format!("CST<br/>{}", self.input_span()));
                let _ = writeln!(output, r#"    root["{label}"]"#);
                for child in children {
                    emit_child("root", child, grammar, opts, &mut output, &mut counter);
                }
            }
            Self::Epsilon { .. } if !opts.show_epsilons => {
                let label = escape_mermaid_label(&format!("CST<br/>{}", self.input_span()));
                let _ = writeln!(output, r#"    root["{label}"]"#);
            }
            other => {
                emit_node("root", other, grammar, opts, &mut output, &mut counter);
            }
        }

        output
    }
}

fn emit_child<T: TokenKind>(
    parent_id: &str,
    node: &CstNode<T>,
    grammar: &Grammar<T>,
    opts: CstVizOpts,
    output: &mut String,
    counter: &mut usize,
) {
    match node {
        CstNode::Hidden { children, .. } if !opts.show_hidden => {
            for child in children {
                emit_child(parent_id, child, grammar, opts, output, counter);
            }
        }
        CstNode::Epsilon { .. } if !opts.show_epsilons => {}
        _ => {
            *counter += 1;
            let child_id = format!("n{counter}");
            let _ = writeln!(output, r"    {parent_id} --> {child_id}");
            emit_node(&child_id, node, grammar, opts, output, counter);
        }
    }
}

fn emit_node<T: TokenKind>(
    node_id: &str,
    node: &CstNode<T>,
    grammar: &Grammar<T>,
    opts: CstVizOpts,
    output: &mut String,
    counter: &mut usize,
) {
    let label = escape_mermaid_label(&node_label(node, grammar, opts));
    let _ = writeln!(output, r#"    {node_id}["{label}"]"#);

    let children = match node {
        CstNode::Terminal { .. } | CstNode::Epsilon { .. } => None,
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => Some(children),
    };

    let Some(children) = children else {
        return;
    };

    for child in children {
        emit_child(node_id, child, grammar, opts, output, counter);
    }
}

fn node_label<T: TokenKind>(node: &CstNode<T>, grammar: &Grammar<T>, opts: CstVizOpts) -> String {
    match node {
        CstNode::Terminal {
            kind,
            input_span,
            lexeme,
            ..
        } => {
            if opts.show_lexemes {
                lexeme.as_deref().map_or_else(
                    || format!("{kind:?}{input_span}"),
                    |lexeme| {
                        let lexeme = escape_mermaid_label(lexeme);
                        format!("{kind:?} \"{lexeme}\"{input_span}")
                    },
                )
            } else {
                format!("{kind:?}{input_span}")
            }
        }
        CstNode::Epsilon { input_span, .. } => format!("ε{input_span}"),
        CstNode::NonTerminal {
            symbol,
            production,
            input_span,
            ..
        } => {
            let lhs = grammar.pretty_nt(*symbol);
            let prod = &grammar.productions[*production];
            let rhs = if prod.rhs.is_empty() {
                if opts.show_epsilons {
                    "ε".to_string()
                } else {
                    String::new()
                }
            } else {
                prod.rhs
                    .iter()
                    .map(|s| grammar.pretty_sym(s))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            format!("{lhs} -> {rhs}<br/>{input_span}")
        }
        CstNode::Hidden { input_span, .. } => format!("Hidden<br/>{input_span}"),
    }
}

fn escape_mermaid_label(s: &str) -> String {
    // Mermaid node labels are emitted inside `["..."]`. Keep this minimal and deterministic:
    // - escape quotes (so we don't terminate the label),
    // - normalize newlines (so snapshots are stable and diagrams remain readable).
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '\r' => {}
            '\n' => out.push_str("<br/>"),
            _ => out.push(ch),
        }
    }
    out
}
