// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Numeric literal scanning helpers.
//!
//! This module aims to provide a reusable “80/20” scanner for common language
//! number forms:
//! - decimal integers and floats (`1`, `1.0`, `1e10`)
//! - radix-prefixed integers (`0xFF`, `0b1010`, `0o755`)
//! - optional `_` digit separators (language-dependent)
//!
//! The scanner is intentionally byte-oriented (`&[u8]`) and returns byte end
//! offsets so it can be used both in token-stream lexers and local-lexing
//! `TerminalLex` implementations.

/// Classification for a scanned numeric literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberKind {
    /// Decimal integer literal.
    Int,
    /// Decimal floating-point literal.
    Float,
    /// Hexadecimal integer literal (`0x...` / `0X...`).
    Hex,
    /// Binary integer literal (`0b...` / `0B...`).
    Bin,
    /// Octal integer literal (`0o...` / `0O...`).
    Oct,
}

/// A scanned numeric literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberScan {
    /// End byte offset (exclusive).
    pub end: usize,
    /// Classification for the scanned literal.
    pub kind: NumberKind,
}

/// Configuration for numeric scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberScanConfig {
    /// Allow `_` digit separators inside digit sequences.
    pub allow_underscores: bool,
    /// Allow radix prefixes (`0x`, `0b`, `0o`) when scanning integers.
    pub allow_radix_prefixes: bool,
    /// Allow floating-point forms (`.` fractional part and `e`/`E` exponent).
    pub allow_floats: bool,
}

impl NumberScanConfig {
    /// A conservative “JSON-like” configuration:
    /// - no `_` separators
    /// - no radix prefixes
    /// - floats enabled
    #[must_use]
    pub const fn json_like() -> Self {
        Self {
            allow_underscores: false,
            allow_radix_prefixes: false,
            allow_floats: true,
        }
    }

    /// A “Pkl-like” configuration:
    /// - `_` digit separators enabled
    /// - radix prefixes enabled (`0x`, `0b`, `0o`)
    /// - floats enabled (`.` and exponent)
    #[must_use]
    pub const fn pkl_like() -> Self {
        Self {
            allow_underscores: true,
            allow_radix_prefixes: true,
            allow_floats: true,
        }
    }
}

fn scan_digits(
    bytes: &[u8],
    pos: &mut usize,
    allow_underscores: bool,
    mut is_digit: impl FnMut(u8) -> bool,
) {
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if is_digit(b) || (allow_underscores && b == b'_') {
            *pos += 1;
        } else {
            break;
        }
    }
}

fn scan_exponent(bytes: &[u8], pos: &mut usize, allow_underscores: bool) {
    if *pos < bytes.len() && matches!(bytes[*pos], b'+' | b'-') {
        *pos += 1;
    }
    scan_digits(bytes, pos, allow_underscores, |b| b.is_ascii_digit());
}

/// Scan a number starting at `start` in a permissive way (best-effort).
///
/// This mirrors the scanning style used by several in-tree lexers:
/// - it performs maximal munch over allowed digit/underscore sequences,
/// - it does not validate that exponent sections contain digits,
/// - it assumes the caller only calls it at a position that begins a number.
#[must_use]
pub fn scan_number_lenient(
    bytes: &[u8],
    start: usize,
    cfg: NumberScanConfig,
) -> Option<NumberScan> {
    if start >= bytes.len() {
        return None;
    }

    let mut pos = start;
    if bytes[pos] == b'-' {
        pos += 1;
        if pos >= bytes.len() {
            return None;
        }
    }

    let first = *bytes.get(pos)?;
    if !first.is_ascii_digit() {
        return None;
    }

    pos += 1;

    if cfg.allow_radix_prefixes && first == b'0' && pos < bytes.len() {
        match bytes[pos] {
            b'x' | b'X' => {
                pos += 1;
                scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
                    b.is_ascii_hexdigit()
                });
                return Some(NumberScan {
                    end: pos,
                    kind: NumberKind::Hex,
                });
            }
            b'b' | b'B' => {
                pos += 1;
                scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
                    matches!(b, b'0' | b'1')
                });
                return Some(NumberScan {
                    end: pos,
                    kind: NumberKind::Bin,
                });
            }
            b'o' | b'O' => {
                pos += 1;
                scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
                    matches!(b, b'0'..=b'7')
                });
                return Some(NumberScan {
                    end: pos,
                    kind: NumberKind::Oct,
                });
            }
            _ => {}
        }
    }

    scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
        b.is_ascii_digit()
    });

    if cfg.allow_floats {
        if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
            pos += 1;
            scan_exponent(bytes, &mut pos, cfg.allow_underscores);
            return Some(NumberScan {
                end: pos,
                kind: NumberKind::Float,
            });
        }

        if pos < bytes.len()
            && bytes[pos] == b'.'
            && pos + 1 < bytes.len()
            && bytes[pos + 1].is_ascii_digit()
        {
            pos += 1;
            scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
                b.is_ascii_digit()
            });
            if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
                pos += 1;
                scan_exponent(bytes, &mut pos, cfg.allow_underscores);
            }
            return Some(NumberScan {
                end: pos,
                kind: NumberKind::Float,
            });
        }
    }

    Some(NumberScan {
        end: pos,
        kind: NumberKind::Int,
    })
}

/// Scan a number starting at `start` and validate required digit structure.
///
/// Returns:
/// - `Ok(NumberScan)` when the literal’s required digit structure is present
///   (e.g., radix prefix has digits; exponent has digits),
/// - `Err(pos)` when invalid, where `pos` is a best-effort boundary offset
///   suitable for diagnostics/spans.
///
/// # Errors
/// Returns `Err(pos)` for invalid numeric shapes such as `0x` or `1e`.
pub fn scan_number(bytes: &[u8], start: usize, cfg: NumberScanConfig) -> Result<NumberScan, usize> {
    let scan = scan_number_lenient(bytes, start, cfg).ok_or_else(|| start.saturating_add(1))?;

    // Strict validation is only applied to the parts we *recognized* as a number.
    // For example, if we returned `NumberKind::Int` without consuming an `e`,
    // we don't try to “peek ahead” and validate that `1e` should have been a float.
    match scan.kind {
        NumberKind::Hex | NumberKind::Bin | NumberKind::Oct => {
            // Require at least one digit after the prefix (ignoring underscores).
            let mut i = start;
            if bytes.get(i) == Some(&b'-') {
                i += 1;
            }
            i += 2; // '0' + prefix char
            let digits = bytes
                .get(i..scan.end)
                .unwrap_or_default()
                .iter()
                .filter(|&&b| b != b'_')
                .count();
            if digits == 0 {
                return Err(scan.end);
            }
        }
        NumberKind::Float => {
            // If a float was recognized due to an exponent, require at least one
            // digit after the exponent marker (ignoring underscores and sign).
            let slice = bytes.get(start..scan.end).unwrap_or_default();
            if let Some(exp_idx) = slice.iter().position(|&b| b == b'e' || b == b'E') {
                let mut j = exp_idx + 1;
                if j < slice.len() && (slice[j] == b'+' || slice[j] == b'-') {
                    j += 1;
                }
                let digits = slice[j..].iter().filter(|&&b| b.is_ascii_digit()).count();
                if digits == 0 {
                    return Err(start + exp_idx + 1);
                }
            }
        }
        NumberKind::Int => {}
    }

    Ok(scan)
}

/// Scan a dot-prefixed float like `.5` starting at `start`.
#[must_use]
pub fn scan_dot_number_lenient(
    bytes: &[u8],
    start: usize,
    cfg: NumberScanConfig,
) -> Option<NumberScan> {
    if start >= bytes.len() || bytes[start] != b'.' || !cfg.allow_floats {
        return None;
    }

    let mut pos = start + 1;
    if pos >= bytes.len() || !bytes[pos].is_ascii_digit() {
        return None;
    }

    scan_digits(bytes, &mut pos, cfg.allow_underscores, |b| {
        b.is_ascii_digit()
    });
    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        pos += 1;
        scan_exponent(bytes, &mut pos, cfg.allow_underscores);
    }

    Some(NumberScan {
        end: pos,
        kind: NumberKind::Float,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{
        NumberKind, NumberScanConfig, scan_dot_number_lenient, scan_number, scan_number_lenient,
    };

    #[test]
    fn json_like_accepts_common_valid_numbers() {
        let cfg = NumberScanConfig::json_like();
        for input in [
            "0", "-0", "1", "-1", "10.0", "0.1", "1e0", "1e10", "1E10", "1e+10", "1e-10",
        ] {
            let bytes = input.as_bytes();
            let scan = scan_number(bytes, 0, cfg).unwrap();
            assert_eq!(scan.end, bytes.len(), "input={input}");
        }
    }

    #[test]
    fn pkl_like_accepts_radix_and_underscores() {
        let cfg = NumberScanConfig::pkl_like();
        for (input, kind) in [
            ("1_000", NumberKind::Int),
            ("1_000.0", NumberKind::Float),
            ("1_0e1_0", NumberKind::Float),
            ("0xDEAD_BEEF", NumberKind::Hex),
            ("0b1010_0001", NumberKind::Bin),
            ("0o755_000", NumberKind::Oct),
        ] {
            let bytes = input.as_bytes();
            let scan = scan_number(bytes, 0, cfg).unwrap();
            assert_eq!(scan.end, bytes.len(), "input={input}");
            assert_eq!(scan.kind, kind, "input={input}");
        }
    }

    #[test]
    fn strict_scan_rejects_missing_exponent_digits() {
        let cfg = NumberScanConfig::json_like();
        let bytes = b"1e";
        assert!(scan_number(bytes, 0, cfg).is_err());
    }

    #[test]
    fn strict_scan_rejects_missing_radix_digits() {
        let cfg = NumberScanConfig::pkl_like();
        let bytes = b"0x";
        assert!(scan_number(bytes, 0, cfg).is_err());
    }

    #[test]
    fn lenient_scan_matches_prefix_even_if_digits_missing() {
        let cfg = NumberScanConfig::pkl_like();
        let bytes = b"0x";
        let scan = scan_number_lenient(bytes, 0, cfg).unwrap();
        assert_eq!(scan.kind, NumberKind::Hex);
        assert_eq!(scan.end, 2);
    }

    #[test]
    fn scan_dot_number_lenient_accepts_simple_dot_float() {
        let cfg = NumberScanConfig::pkl_like();
        let bytes = b".5e10";
        let scan = scan_dot_number_lenient(bytes, 0, cfg).unwrap();
        assert_eq!(scan.kind, NumberKind::Float);
        assert_eq!(scan.end, bytes.len());
    }
}
