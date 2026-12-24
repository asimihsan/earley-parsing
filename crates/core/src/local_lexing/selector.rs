// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;
use crate::hasher::HashMap;

use super::TerminalTier;
use super::types::Lexed;

/// Metadata exposed to selectors for deterministic tie-breaking.
#[derive(Debug, Clone)]
pub struct SelectorMeta<K>
where
    K: TokenKind,
{
    pub(crate) order_of: HashMap<K, u32>,
    pub(crate) priority_by_order: Vec<u32>,
    pub(crate) tier_by_order: Vec<TerminalTier>,
}

impl<K> SelectorMeta<K>
where
    K: TokenKind,
{
    /// Return the stable terminal order (grammar order) for `kind`.
    #[must_use]
    pub fn terminal_order(&self, kind: &K) -> Option<u32> {
        self.order_of.get(kind).copied()
    }

    /// Return the configured priority for `kind` (defaults to `0`).
    #[must_use]
    pub fn priority(&self, kind: &K) -> u32 {
        self.terminal_order(kind)
            .and_then(|ord| self.priority_by_order.get(ord as usize).copied())
            .unwrap_or(0)
    }

    /// Return the configured tier for `kind` (defaults to [`TerminalTier::Normal`]).
    #[must_use]
    pub fn tier(&self, kind: &K) -> TerminalTier {
        self.terminal_order(kind)
            .and_then(|ord| self.tier_by_order.get(ord as usize).copied())
            .unwrap_or(TerminalTier::Normal)
    }

    /// Convenience helper: is this terminal configured as an error-tier recovery terminal?
    #[must_use]
    pub fn is_error(&self, kind: &K) -> bool {
        self.tier(kind) == TerminalTier::Error
    }
}

/// Selection policy for choosing which tokens to admit at a start position.
pub trait Selector<K>
where
    K: TokenKind,
{
    /// Decide which tokens to admit at `start`, given the set of candidates.
    ///
    /// Selectors must only emit tokens that appear in `candidates` (same kind and end).
    /// The driver will deduplicate by `(kind, end)` before admission.
    fn select_at(
        &mut self,
        start: usize,
        meta: &SelectorMeta<K>,
        candidates: &[Lexed<K>],
        out: &mut Vec<Lexed<K>>,
    );
}

/// Classic deterministic selector: longest match, then higher priority, then grammar order.
#[derive(Debug, Default, Clone, Copy)]
pub struct LongestThenPriority;

impl<K> Selector<K> for LongestThenPriority
where
    K: TokenKind,
{
    fn select_at(
        &mut self,
        start: usize,
        meta: &SelectorMeta<K>,
        candidates: &[Lexed<K>],
        out: &mut Vec<Lexed<K>>,
    ) {
        let mut best: Option<&Lexed<K>> = None;
        let mut best_key: Option<(usize, u32, u32)> = None;

        for cand in candidates {
            let len = cand.end.saturating_sub(start);
            let priority = meta.priority(&cand.kind);
            let order = meta.terminal_order(&cand.kind).unwrap_or(u32::MAX);
            let key = (len, priority, u32::MAX - order);

            match best_key {
                None => {
                    best = Some(cand);
                    best_key = Some(key);
                }
                Some(prev) if key > prev => {
                    best = Some(cand);
                    best_key = Some(key);
                }
                _ => {}
            }
        }

        if let Some(best) = best {
            out.push(best.clone());
        }
    }
}

/// Admit all candidates with the maximal length (ties kept).
///
/// This is useful for keeping *kind ambiguity* while still applying a
/// "maximal munch" guardrail to avoid admitting a large number of shorter
/// overlapping tokens.
#[derive(Debug, Default, Clone, Copy)]
pub struct AllMaximalByLength;

impl<K> Selector<K> for AllMaximalByLength
where
    K: TokenKind,
{
    fn select_at(
        &mut self,
        start: usize,
        _meta: &SelectorMeta<K>,
        candidates: &[Lexed<K>],
        out: &mut Vec<Lexed<K>>,
    ) {
        let mut best_len: usize = 0;
        for cand in candidates {
            best_len = best_len.max(cand.end.saturating_sub(start));
        }

        for cand in candidates {
            if cand.end.saturating_sub(start) == best_len {
                out.push(cand.clone());
            }
        }
    }
}

/// Admit all candidates (debug / experimental; can explode).
#[derive(Debug, Default, Clone, Copy)]
pub struct KeepAll;

impl<K> Selector<K> for KeepAll
where
    K: TokenKind,
{
    fn select_at(
        &mut self,
        _start: usize,
        _meta: &SelectorMeta<K>,
        candidates: &[Lexed<K>],
        out: &mut Vec<Lexed<K>>,
    ) {
        out.extend(candidates.iter().cloned());
    }
}
