// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

/// Tier classification for terminals in text-mode local lexing.
///
/// This is primarily used for deterministic error recovery:
/// - `Normal` terminals are preferred and are always enabled in Strict mode.
/// - `Error` terminals are disabled in Strict mode and are only enabled in the
///   recovery pass (when `TextParseMode::RecoveryEnabled` is used).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalTier {
    /// Normal-tier terminals (preferred).
    #[default]
    Normal,
    /// Error-tier terminals (recovery-only fallback).
    Error,
}
