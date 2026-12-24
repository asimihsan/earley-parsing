// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Number scanning helpers.

use earley_parsing_helpers::lex::numbers;

pub use earley_parsing_helpers::lex::numbers::NumberKind;

/// Scan a Pkl number literal starting at `pos` and return its kind.
pub fn scan_number(bytes: &[u8], pos: &mut usize) -> NumberKind {
    let start = *pos;
    debug_assert!(start < bytes.len());
    debug_assert!(bytes[start].is_ascii_digit());

    let cfg = numbers::NumberScanConfig::pkl_like();
    let Some(scan) = numbers::scan_number_lenient(bytes, start, cfg) else {
        return NumberKind::Int;
    };

    *pos = scan.end;
    scan.kind
}

/// Scan a dot-started number literal (e.g., `.5`).
pub fn scan_dot_number(bytes: &[u8], pos: &mut usize) -> NumberKind {
    let start = *pos;
    debug_assert!(start < bytes.len());
    debug_assert_eq!(bytes[start], b'.');

    let cfg = numbers::NumberScanConfig::pkl_like();
    let Some(scan) = numbers::scan_dot_number_lenient(bytes, start, cfg) else {
        return NumberKind::Float;
    };

    *pos = scan.end;
    scan.kind
}
