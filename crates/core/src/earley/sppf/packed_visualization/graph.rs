// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::labels::{escape_mermaid_label, packed_node_label, sppf_node_label};
use super::{PackedSppfLabelStyle, PackedSppfVizOpts};
use crate::TokenKind;
use crate::earley::sppf::Sppf;
use crate::earley::sppf::node::{Node, Packed, PackedProd, SppfId};
use crate::grammar::Grammar;
use crate::hasher::HashSet;
use std::collections::VecDeque;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct PackedKey {
    parent: SppfId,
    alt: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FullCounts {
    nodes: usize,
    edges: usize,
}

pub(super) fn to_packed_mermaid<T: TokenKind>(
    sppf: &Sppf<T>,
    root: SppfId,
    grammar: &Grammar<T>,
    opts: PackedSppfVizOpts,
) -> String {
    // Ensure: root node is always rendered, and truncation marker is always possible.
    let max_nodes = opts.limit.max_nodes.max(2);
    let max_edges = opts.limit.max_edges.max(1);

    let reachable = reachable_sppf_nodes(sppf, root);
    let full_counts = full_counts(sppf, &reachable);

    if full_counts.nodes <= max_nodes && full_counts.edges <= max_edges {
        let node_lines = build_node_lines(
            sppf,
            root,
            grammar,
            opts.label_style,
            |id| reachable[id.0],
            None,
        );
        let empty = HashSet::default();
        let (edge_lines, _truncated) = build_edge_lines(
            sppf,
            root,
            &reachable,
            &empty,
            max_edges,
            IncludeMode::AllPacked,
        );
        return assemble_mermaid(node_lines, edge_lines);
    }

    // Truncated case: reserve one node and one edge for the truncation marker.
    let node_budget = max_nodes.saturating_sub(1);
    let edge_budget = max_edges.saturating_sub(1);

    let (included_sppf, included_packed, truncated_nodes) =
        select_included_subgraph(sppf, root, node_budget);

    let (edge_lines, truncated_edges) = build_edge_lines(
        sppf,
        root,
        &included_sppf,
        &included_packed,
        edge_budget,
        IncludeMode::OnlyIncludedPacked,
    );

    let truncated_kind = match (truncated_nodes, truncated_edges) {
        (true, true) => "TRUNCATED (nodes+edges)",
        (true, false) => "TRUNCATED (nodes)",
        (false, true) => "TRUNCATED (edges)",
        (false, false) => "TRUNCATED",
    };
    let shown_nodes = included_sppf.iter().filter(|b| **b).count() + included_packed.len() + 1;
    let shown_edges = edge_lines.len().saturating_add(1); // + marker edge

    let trunc_label = escape_mermaid_label(&format!(
        "<div align='left'>truncated<br/>{truncated_kind}<br/>shown: nodes {shown_nodes}/{max_nodes}, edges {shown_edges}/{max_edges}<br/>full: nodes {}, edges {}</div>",
        full_counts.nodes, full_counts.edges
    ));

    let mut node_lines = build_node_lines(
        sppf,
        root,
        grammar,
        opts.label_style,
        |id| included_sppf[id.0],
        Some(&included_packed),
    );
    node_lines.push(format!(r#"    truncated["{trunc_label}"]"#));

    let mut edge_lines = edge_lines;
    edge_lines.push("    root --> truncated".to_string());

    assemble_mermaid(node_lines, edge_lines)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IncludeMode {
    AllPacked,
    OnlyIncludedPacked,
}

fn push_edge(out: &mut Vec<String>, edge_budget: usize, line: String) -> bool {
    if out.len() >= edge_budget {
        return false;
    }
    out.push(line);
    true
}

fn reachable_sppf_nodes<T: TokenKind>(sppf: &Sppf<T>, root: SppfId) -> Vec<bool> {
    let mut reachable = vec![false; sppf.len()];
    let mut queue = VecDeque::new();

    reachable[root.0] = true;
    queue.push_back(root);

    while let Some(id) = queue.pop_front() {
        for packed in filtered_sorted_family(sppf, id) {
            for child in packed_children(&packed) {
                if !reachable[child.0] {
                    reachable[child.0] = true;
                    queue.push_back(child);
                }
            }
        }
    }

    reachable
}

fn full_counts<T: TokenKind>(sppf: &Sppf<T>, reachable: &[bool]) -> FullCounts {
    let mut nodes = 0usize;
    let mut edges = 0usize;

    for (idx, is_reachable) in reachable.iter().enumerate() {
        if !*is_reachable {
            continue;
        }
        nodes += 1; // the SPPF node itself

        let id = SppfId(idx);
        for packed in filtered_sorted_family(sppf, id) {
            nodes += 1; // the packed node
            edges += 1; // parent -> packed
            edges += match packed_children(&packed).len() {
                0 => 0,
                1 => 1,
                2 => 2,
                _ => unreachable!("packed children are 0..=2 by construction"),
            };
        }
    }

    FullCounts { nodes, edges }
}

fn select_included_subgraph<T: TokenKind>(
    sppf: &Sppf<T>,
    root: SppfId,
    node_budget: usize,
) -> (Vec<bool>, HashSet<PackedKey>, bool) {
    let mut included_sppf = vec![false; sppf.len()];
    let mut included_packed = HashSet::default();
    let mut queue = VecDeque::new();

    // Always include the root SPPF node, even when the budget is tiny.
    included_sppf[root.0] = true;
    queue.push_back(root);
    let mut nodes_used = 1usize;

    let mut truncated = false;

    'bfs: while let Some(parent) = queue.pop_front() {
        if nodes_used >= node_budget {
            truncated = true;
            break 'bfs;
        }

        for (alt, packed) in filtered_sorted_family(sppf, parent).into_iter().enumerate() {
            if nodes_used >= node_budget {
                truncated = true;
                break 'bfs;
            }

            let key = PackedKey { parent, alt };
            if included_packed.insert(key) {
                nodes_used += 1;
                if nodes_used > node_budget {
                    truncated = true;
                    break 'bfs;
                }
            }

            for child in packed_children(&packed) {
                if included_sppf[child.0] {
                    continue;
                }
                if nodes_used >= node_budget {
                    truncated = true;
                    break 'bfs;
                }
                included_sppf[child.0] = true;
                nodes_used += 1;
                queue.push_back(child);
            }
        }
    }

    (included_sppf, included_packed, truncated)
}

fn build_node_lines<T: TokenKind>(
    sppf: &Sppf<T>,
    root: SppfId,
    grammar: &Grammar<T>,
    label_style: PackedSppfLabelStyle,
    include_sppf: impl Fn(SppfId) -> bool,
    include_packed: Option<&HashSet<PackedKey>>,
) -> Vec<String> {
    let mut out = Vec::new();

    // Root node is always rendered as `root` for stable snapshots.
    let root_inner = sppf_node_label(sppf.get(root), grammar, label_style);
    let root_label =
        escape_mermaid_label(&format!("<div align='left'>root<br/>{root_inner}</div>"));
    out.push(format!(r#"    root["{root_label}"]"#));

    for idx in 0..sppf.len() {
        let id = SppfId(idx);
        if id == root || !include_sppf(id) {
            continue;
        }
        let node_id = format!("n{idx}");
        let inner = sppf_node_label(sppf.get(id), grammar, label_style);
        let label = escape_mermaid_label(&format!("<div align='left'>{node_id}<br/>{inner}</div>"));
        out.push(format!(r#"    {node_id}["{label}"]"#));
    }

    match include_packed {
        Some(include_packed) => {
            let mut keys: Vec<_> = include_packed.iter().copied().collect();
            keys.sort_unstable();
            for key in keys {
                if let Some(packed) = packed_for_key(sppf, key) {
                    let packed_id = packed_node_id(key);
                    let inner =
                        packed_node_label(sppf.get(key.parent), &packed, grammar, label_style);
                    let label = escape_mermaid_label(&format!(
                        "<div align='left'>{packed_id}<br/>{inner}</div>"
                    ));
                    out.push(format!(r#"    {packed_id}["{label}"]"#));
                }
            }
        }
        None => {
            // Full graph: emit packed nodes for every reachable SPPF parent.
            for idx in 0..sppf.len() {
                let id = SppfId(idx);
                if !include_sppf(id) {
                    continue;
                }
                for (alt, packed) in filtered_sorted_family(sppf, id).into_iter().enumerate() {
                    let key = PackedKey { parent: id, alt };
                    let packed_id = packed_node_id(key);
                    let inner = packed_node_label(sppf.get(id), &packed, grammar, label_style);
                    let label = escape_mermaid_label(&format!(
                        "<div align='left'>{packed_id}<br/>{inner}</div>"
                    ));
                    out.push(format!(r#"    {packed_id}["{label}"]"#));
                }
            }
        }
    }

    out
}

fn build_edge_lines<T: TokenKind>(
    sppf: &Sppf<T>,
    root: SppfId,
    include_sppf: &[bool],
    include_packed: &HashSet<PackedKey>,
    edge_budget: usize,
    include_mode: IncludeMode,
) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut truncated = false;

    // Deterministic parent iteration: `root` first, then ascending `SppfId`.
    let mut parents = Vec::new();
    if include_sppf.get(root.0).copied().unwrap_or(false) {
        parents.push(root);
    }
    for (idx, is_included) in include_sppf.iter().enumerate() {
        let id = SppfId(idx);
        if id == root || !*is_included {
            continue;
        }
        parents.push(id);
    }

    'outer: for parent in parents {
        let parent_mermaid_id = sppf_node_id(root, parent);

        for (alt, packed) in filtered_sorted_family(sppf, parent).into_iter().enumerate() {
            let key = PackedKey { parent, alt };
            if matches!(include_mode, IncludeMode::OnlyIncludedPacked)
                && !include_packed.contains(&key)
            {
                continue;
            }

            let packed_mermaid_id = packed_node_id(key);
            if !push_edge(
                &mut out,
                edge_budget,
                format!("    {parent_mermaid_id} --> {packed_mermaid_id}"),
            ) {
                truncated = true;
                break 'outer;
            }

            let kids = packed_children(&packed);
            match kids.as_slice() {
                [] => {}
                [child] => {
                    if include_sppf.get(child.0).copied().unwrap_or(false) {
                        let child_mermaid_id = sppf_node_id(root, *child);
                        if !push_edge(
                            &mut out,
                            edge_budget,
                            format!("    {packed_mermaid_id} --> {child_mermaid_id}"),
                        ) {
                            truncated = true;
                            break 'outer;
                        }
                    }
                }
                [left, right] => {
                    if include_sppf.get(left.0).copied().unwrap_or(false) {
                        let left_mermaid_id = sppf_node_id(root, *left);
                        if !push_edge(
                            &mut out,
                            edge_budget,
                            format!("    {packed_mermaid_id} -->|L| {left_mermaid_id}"),
                        ) {
                            truncated = true;
                            break 'outer;
                        }
                    }
                    if include_sppf.get(right.0).copied().unwrap_or(false) {
                        let right_mermaid_id = sppf_node_id(root, *right);
                        if !push_edge(
                            &mut out,
                            edge_budget,
                            format!("    {packed_mermaid_id} -->|R| {right_mermaid_id}"),
                        ) {
                            truncated = true;
                            break 'outer;
                        }
                    }
                }
                _ => unreachable!("packed children are 0..=2 by construction"),
            }
        }
    }

    (out, truncated)
}

fn assemble_mermaid(node_lines: Vec<String>, edge_lines: Vec<String>) -> String {
    let mut output = String::new();
    let _ = writeln!(output, "graph TD");
    for line in node_lines {
        let _ = writeln!(output, "{line}");
    }
    for line in edge_lines {
        let _ = writeln!(output, "{line}");
    }
    output
}

fn sppf_node_id(root: SppfId, id: SppfId) -> String {
    if id == root {
        "root".to_string()
    } else {
        format!("n{}", id.0)
    }
}

fn packed_node_id(key: PackedKey) -> String {
    format!("p{}_{}", key.parent.0, key.alt)
}

fn packed_for_key<T: TokenKind>(sppf: &Sppf<T>, key: PackedKey) -> Option<Packed> {
    let family = filtered_sorted_family(sppf, key.parent);
    family.get(key.alt).copied()
}

fn filtered_sorted_family<T: TokenKind>(sppf: &Sppf<T>, id: SppfId) -> Vec<Packed> {
    let family = match sppf.get(id) {
        Node::Symbol(sym) => &sym.family,
        Node::Intermediate(inter) => &inter.family,
    };
    let mut out: Vec<Packed> = family
        .iter()
        .copied()
        .filter(|p| !matches!(p.prod, PackedProd::TerminalLeaf))
        .collect();
    out.sort_unstable();
    out
}

fn packed_children(packed: &Packed) -> Vec<SppfId> {
    if packed.left == packed.right {
        vec![packed.left]
    } else {
        vec![packed.left, packed.right]
    }
}
