// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! JSON scanning helpers.
//!
//! These functions operate on a `&[u8]` plus a `start` byte offset and return the
//! end byte offset on success.
//!
//! This API shape is intentionally compatible with:
//! - classic token-stream lexers (scan a whole input),
//! - text-mode local-lexing [`earley_parsing_core::local_lexing::TerminalLex`] impls
//!   (scan at a demanded position).

/// Scan an exact byte literal at `start`.
///
/// Returns `Some(end)` when `bytes[start..end]` equals `literal`.
#[must_use]
pub fn scan_literal(bytes: &[u8], start: usize, literal: &[u8]) -> Option<usize> {
    let end = start.checked_add(literal.len())?;
    if end <= bytes.len() && &bytes[start..end] == literal {
        Some(end)
    } else {
        None
    }
}

/// Scan a JSON number starting at `start`.
///
/// Returns:
/// - `Ok(end)` when a valid JSON number is recognized,
/// - `Err(pos)` when the number is invalid, where `pos` is a best-effort
///   "error boundary" offset that can be used for diagnostics/spans.
///
/// # Errors
/// Returns `Err(pos)` when the input at `start` is not a valid JSON number.
pub const fn scan_number(bytes: &[u8], start: usize) -> Result<usize, usize> {
    if start >= bytes.len() {
        return Err(bytes.len());
    }

    let mut i = start;
    if bytes[i] == b'-' {
        i += 1;
        if i >= bytes.len() {
            return Err(i);
        }
    }

    if bytes[i] == b'0' {
        i += 1;
        if i < bytes.len() && bytes[i].is_ascii_digit() {
            // Leading zeros are forbidden in JSON numbers (e.g. `01`).
            return Err(i + 1);
        }
    } else if bytes[i].is_ascii_digit() {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    } else {
        return Err(i + 1);
    }

    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        if i >= bytes.len() || !bytes[i].is_ascii_digit() {
            return Err(i);
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }

    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        if i >= bytes.len() || !bytes[i].is_ascii_digit() {
            return Err(i);
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }

    Ok(i)
}

/// Scan a JSON string starting at `start` (which must point at the opening `"`).
///
/// On failure, returns `Err(pos)` as a best-effort boundary offset suitable for
/// making an "invalid token" span.
///
/// # Errors
/// Returns `Err(pos)` when the input at `start` is not a valid JSON string.
pub fn scan_string(bytes: &[u8], start: usize) -> Result<usize, usize> {
    if start >= bytes.len() {
        return Err(bytes.len());
    }

    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Ok(i + 1),
            b'\\' => {
                if i + 1 >= bytes.len() {
                    return Err(bytes.len());
                }
                match bytes[i + 1] {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {
                        i += 2;
                    }
                    b'u' => {
                        let hex_start = i + 2;
                        let hex_end = i + 6;
                        if hex_end > bytes.len() {
                            return Err(bytes.len());
                        }
                        let code = parse_hex4(bytes, hex_start).ok_or(hex_end)?;
                        if is_high_surrogate(code) {
                            let next = hex_end;
                            if next + 6 > bytes.len() {
                                return Err(bytes.len());
                            }
                            if bytes[next] != b'\\' || bytes[next + 1] != b'u' {
                                return Err(next + 2);
                            }
                            let low = parse_hex4(bytes, next + 2).ok_or(next + 6)?;
                            if !is_low_surrogate(low) {
                                return Err(next + 6);
                            }
                            i = next + 6;
                        } else if is_low_surrogate(code) {
                            return Err(hex_end);
                        } else {
                            i = hex_end;
                        }
                    }
                    _ => return Err(i + 2),
                }
            }
            0x00..=0x1F => return Err(i + 1),
            _ => {
                i += 1;
            }
        }
    }

    Err(bytes.len())
}

fn parse_hex4(bytes: &[u8], start: usize) -> Option<u16> {
    let mut value: u16 = 0;
    for &b in bytes.get(start..start + 4)? {
        let digit = match b {
            b'0'..=b'9' => u16::from(b - b'0'),
            b'a'..=b'f' => u16::from(b - b'a' + 10),
            b'A'..=b'F' => u16::from(b - b'A' + 10),
            _ => return None,
        };
        value = (value << 4) | digit;
    }
    Some(value)
}

const fn is_high_surrogate(code: u16) -> bool {
    code >= 0xD800 && code <= 0xDBFF
}

const fn is_low_surrogate(code: u16) -> bool {
    code >= 0xDC00 && code <= 0xDFFF
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{scan_literal, scan_number, scan_string};

    #[test]
    fn scan_literal_matches_exact_bytes() {
        let bytes = b"true false";
        assert_eq!(scan_literal(bytes, 0, b"true"), Some(4));
        assert_eq!(scan_literal(bytes, 0, b"false"), None);
        assert_eq!(scan_literal(bytes, 5, b"false"), Some(10));
    }

    #[test]
    fn scan_number_accepts_valid_json_numbers() {
        for input in [
            "0", "-0", "1", "-1", "10", "10.0", "-10.0", "0.1", "1e0", "1e10", "1E10", "1e+10",
            "1e-10",
        ] {
            let bytes = input.as_bytes();
            let end = scan_number(bytes, 0).unwrap();
            assert_eq!(end, bytes.len(), "input={input}");
        }
    }

    #[test]
    fn scan_number_rejects_invalid_json_numbers() {
        for input in ["01", "-01", "-", "1.", "1e", "1e+", "1e-"] {
            let bytes = input.as_bytes();
            assert!(scan_number(bytes, 0).is_err(), "input={input}");
        }
    }

    #[test]
    fn scan_string_accepts_valid_json_strings() {
        for input in [
            r#""""#,
            r#""a""#,
            r#""\n""#,
            r#""\"""#,
            r#""\\u0041""#,
            r#""\u0041""#,
            r#""\uD834\uDD1E""#,
        ] {
            let bytes = input.as_bytes();
            let end = scan_string(bytes, 0).unwrap();
            assert_eq!(end, bytes.len(), "input={input}");
        }
    }

    #[test]
    fn scan_string_rejects_invalid_json_strings() {
        for input in [
            // Unterminated.
            r#""abc"#,
            // Invalid escape.
            r#""\q""#,
            // Control character inside string.
            "\"\u{0001}\"",
            // Truncated unicode escape.
            r#""\u12""#,
            // Lone low surrogate.
            r#""\uDD1E""#,
            // High surrogate not followed by low surrogate.
            r#""\uD834\u0041""#,
        ] {
            let bytes = input.as_bytes();
            assert!(scan_string(bytes, 0).is_err(), "input={input}");
        }
    }
}
