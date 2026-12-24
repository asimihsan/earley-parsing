// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Helper utilities for writing Mermaid diagrams from examples.

use earley_parsing_core::Span;
use earley_parsing_core::TokenKind;
use earley_parsing_core::forest::{PackedSppfVizOpts, ParseCount, ParseForest, SppfId};
use earley_parsing_core::grammar::Grammar;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[allow(clippy::too_many_arguments)]
pub fn write_packed_sppf_mermaid<T: TokenKind>(
    example: &str,
    diagram: &str,
    input: &str,
    parsed_span: Span,
    parse_count: Option<ParseCount>,
    grammar: &Grammar<T>,
    forest: &ParseForest<T>,
    root: SppfId,
    opts: PackedSppfVizOpts,
) -> io::Result<PathBuf> {
    let mermaid = forest.to_packed_mermaid_opts(root, grammar, opts);
    let frontmatter =
        packed_sppf_frontmatter(example, diagram, input, parsed_span, parse_count, grammar);
    let context =
        packed_sppf_rendered_context(example, diagram, input, parsed_span, parse_count, grammar);
    let file_contents = inject_frontmatter_into_mermaid_graph(&mermaid, &frontmatter, &context);

    let out_dir = workspace_target_dir()
        .join("earley-parsing")
        .join("mermaid")
        .join("packed-sppf");
    fs::create_dir_all(&out_dir)?;

    let file_name = format!(
        "{}__{}__packed_sppf.mmd",
        sanitize_filename_part(example),
        sanitize_filename_part(diagram)
    );
    let path = out_dir.join(file_name);
    fs::write(&path, file_contents)?;
    Ok(path)
}

fn inject_frontmatter_into_mermaid_graph(
    mermaid: &str,
    frontmatter: &str,
    context: &str,
) -> String {
    let (graph_line, body) = mermaid.split_once('\n').unwrap_or((mermaid, ""));

    // Mermaid comments (`%% ...`) sometimes render as spurious nodes in some toolchains.
    // Prefer Mermaid YAML frontmatter for non-rendered metadata.
    let mut out = String::with_capacity(mermaid.len() + frontmatter.len() + context.len() + 8);

    if !frontmatter.is_empty() {
        out.push_str(frontmatter.trim_end());
        out.push('\n');
        out.push('\n');
    }

    // `mmdc` expects a valid Mermaid diagram after frontmatter.
    out.push_str(graph_line.trim_end());
    out.push('\n');
    out.push('\n');

    if !context.is_empty() {
        out.push_str(context.trim_end());
        out.push('\n');
        out.push('\n');
    }

    out.push_str(body.trim_start_matches('\n'));
    out
}

fn packed_sppf_frontmatter<T: TokenKind>(
    example: &str,
    diagram: &str,
    input: &str,
    parsed_span: Span,
    parse_count: Option<ParseCount>,
    grammar: &Grammar<T>,
) -> String {
    let mut lines = Vec::<String>::new();

    // Mermaid supports YAML frontmatter. This is a good place to store non-rendered metadata
    // without tripping flowchart parsing bugs around `%%` comments.
    lines.push("---".to_string());
    lines.push("config:".to_string());
    lines.push("  flowchart:".to_string());
    lines.push("    htmlLabels: true".to_string());
    lines.push("#".to_string());
    lines.push("# earley-parsing: packed SPPF (DAG)".to_string());
    lines.push(format!("# example: {example}"));
    lines.push(format!("# diagram: {diagram}"));
    lines.push(format!("# input: {input:?}"));
    lines.push(format!("# parsed_span: {parsed_span}"));
    if let Some(count) = parse_count {
        lines.push(format!("# parse_count: {count:?}"));
    }

    lines.push("#".to_string());
    lines.push("# grammar (EBNF):".to_string());
    for line in grammar.to_ebnf().lines() {
        lines.push(format!("#   {line}"));
    }

    lines.push("#".to_string());
    lines.push("# how to read:".to_string());
    lines.push("#   - `root` / `n<id>` are SPPF arena nodes (symbol or intermediate).".to_string());
    lines.push(
        "#   - `p<parent>_<alt>` are packed-family nodes (one per packed alternative).".to_string(),
    );
    lines.push("#   - edges: parent -> packed, then packed -> children (|L| / |R|).".to_string());
    lines.push(
        "#   - terminals are labeled as `T(TokenKind)[i,j)`; non-terminals as `Name[i,j)`."
            .to_string(),
    );
    lines.push(
        "#   - packed labels include `pivot=k` where `k` is the split point (start of the right child).".to_string(),
    );
    lines.push(
        "#   - spans are in the parser coordinate system (byte offsets in text/local-lexing mode)."
            .to_string(),
    );
    lines.push("#".to_string());
    lines.push("# tip: view this file with a Mermaid-enabled Markdown/diagram viewer.".to_string());
    lines.push("---".to_string());

    lines.join("\n")
}

fn packed_sppf_rendered_context<T: TokenKind>(
    example: &str,
    diagram: &str,
    input: &str,
    parsed_span: Span,
    parse_count: Option<ParseCount>,
    grammar: &Grammar<T>,
) -> String {
    // Keep this short. The goal is to make exported images self-describing without turning the
    // diagram into a wall of text. If you need full detail, the `%%` comment header is canonical.

    let mut input_block = String::new();
    input_block.push_str("example: ");
    input_block.push_str(example);
    input_block.push('\n');
    input_block.push_str("diagram: ");
    input_block.push_str(diagram);
    input_block.push('\n');
    input_block.push_str("input: ");
    let _ = write!(&mut input_block, "{input:?}");
    input_block.push('\n');
    input_block.push_str("parsed_span: ");
    input_block.push_str(&parsed_span.to_string());
    if let Some(count) = parse_count {
        input_block.push('\n');
        input_block.push_str("parse_count: ");
        let _ = write!(&mut input_block, "{count:?}");
    }

    let mut grammar_block = String::new();
    grammar_block.push_str("grammar (EBNF):\n");
    let (truncated_ebnf, is_truncated) = truncate_lines(&grammar.to_ebnf(), 16);
    grammar_block.push_str(&truncated_ebnf);
    if is_truncated {
        grammar_block.push_str("\n… (truncated; see YAML frontmatter)");
    }

    let legend_block = [
        "Packed SPPF (DAG) legend",
        "SPPF nodes: root / n<id>",
        "Packed alts: p<parent>_<alt>",
        "Edges: parent → packed → children (L/R)",
        "pivot=k: split point (start of right child)",
    ]
    .join("\n");

    format!(
        "subgraph Context[\"Context\"]\n    meta_input[\"{input}\"]\n    meta_grammar[\"{grammar}\"]\n    meta_legend[\"{legend}\"]\nend",
        input = escape_mermaid_label(&input_block),
        grammar = escape_mermaid_label(&grammar_block),
        legend = escape_mermaid_label(&legend_block),
    )
}

fn escape_mermaid_label(s: &str) -> String {
    // Mermaid node labels are emitted inside `["..."]`. Keep this minimal and deterministic:
    // - escape quotes (so we don't terminate the label),
    // - escape HTML-like delimiters (so things like `<id>` don't get parsed as tags),
    // - normalize newlines (flowcharts need `<br/>` for line breaks).
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => {}
            '\n' => out.push_str("<br/>"),
            _ => out.push(ch),
        }
    }
    out
}

fn truncate_lines(s: &str, max_lines: usize) -> (String, bool) {
    let mut out = String::new();
    let mut truncated = false;

    for (idx, line) in s.lines().enumerate() {
        if idx == max_lines {
            truncated = true;
            break;
        }
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }

    (out, truncated)
}

fn workspace_target_dir() -> PathBuf {
    // Examples are built from the `core/` crate, but we want to write into the workspace-level
    // `target/` so the output location is consistent no matter where the example is invoked from.
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or_else(|| manifest_dir.to_path_buf(), Path::to_path_buf)
        .join("target")
}

fn sanitize_filename_part(s: &str) -> String {
    // Keep it stable and filesystem-friendly.
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }

    // Avoid edge cases like empty or all-underscore names.
    if out.chars().all(|ch| ch == '_') {
        std::iter::repeat_n('x', 8).collect()
    } else {
        out
    }
}
