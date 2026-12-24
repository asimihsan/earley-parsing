// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! String scanning helpers.
//!
//! This module intentionally provides small, reusable scanning primitives rather
//! than a full “string lexer framework”. The functions are byte-oriented and
//! return byte end offsets so they can be used by:
//! - classic token-stream lexers, and
//! - text-mode local-lexing `TerminalLex` implementations.

use memchr::{memchr, memchr2, memchr3};

/// Configuration for scanning a quoted string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotedStringScanConfig {
    /// Opening/closing quote byte (e.g. `b'"'` or `b'\''`).
    pub quote: u8,
    /// Escape byte (e.g. `b'\\'`).
    pub escape: u8,
    /// Whether newlines (`\n` or `\r`) are permitted inside the string.
    pub allow_newlines: bool,
}

/// Policy for cooking a quoted string literal into its decoded payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookedStringLiteralPolicy {
    /// Whether raw newline bytes are allowed inside the literal body.
    pub allow_raw_newlines: bool,
    /// Supported escape inventory.
    pub escape_policy: EscapePolicy,
}

impl CookedStringLiteralPolicy {
    /// Strict policy for standard double-quoted literals with common escapes.
    ///
    /// This rejects raw newlines and supports:
    /// - `\\\"`
    /// - `\\\\`
    /// - `\\n`
    /// - `\\r`
    /// - `\\t`
    #[must_use]
    pub const fn double_quote_common_escapes() -> Self {
        Self {
            allow_raw_newlines: false,
            escape_policy: EscapePolicy::Common,
        }
    }
}

/// Escape inventory for cooked literal decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapePolicy {
    /// Supports only `\\\"` and `\\\\`.
    Minimal,
    /// Supports `\\\"`, `\\\\`, `\\n`, `\\r`, and `\\t`.
    Common,
}

/// Errors from [`cook_quoted_string_literal`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CookedStringLiteralError {
    /// The literal does not begin with `"`.
    ExpectedOpenQuote {
        /// Byte offset where `"` was expected.
        pos: usize,
    },
    /// The literal does not terminate with a closing quote.
    Unterminated {
        /// Byte offset of the opening quote.
        start: usize,
    },
    /// A trailing escape byte was present at EOF.
    UnterminatedEscape {
        /// Byte offset of the trailing escape marker.
        escape_start: usize,
    },
    /// Raw newline is not allowed by policy.
    DisallowedRawNewline {
        /// Byte offset of the newline byte.
        newline_pos: usize,
    },
    /// Encountered an unsupported escape sequence.
    UnsupportedEscape {
        /// Byte offset of the escape marker.
        escape_start: usize,
        /// Escaped byte/char following `\`.
        escaped: char,
    },
    /// A closing quote was found before EOF and trailing data remains.
    TrailingCharacters {
        /// Byte offset immediately after the closing quote.
        trailing_start: usize,
    },
}

impl std::fmt::Display for CookedStringLiteralError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedOpenQuote { pos } => write!(f, "expected opening quote at byte {pos}"),
            Self::Unterminated { start } => {
                write!(f, "unterminated string literal at byte {start}")
            }
            Self::UnterminatedEscape { escape_start } => {
                write!(f, "unterminated escape sequence at byte {escape_start}")
            }
            Self::DisallowedRawNewline { newline_pos } => {
                write!(
                    f,
                    "raw newline is not allowed in string literal at byte {newline_pos}"
                )
            }
            Self::UnsupportedEscape {
                escape_start,
                escaped,
            } => {
                write!(f, "unsupported escape `\\{escaped}` at byte {escape_start}")
            }
            Self::TrailingCharacters { trailing_start } => write!(
                f,
                "unexpected trailing characters after closing quote at byte {trailing_start}"
            ),
        }
    }
}

impl std::error::Error for CookedStringLiteralError {}

impl QuotedStringScanConfig {
    /// A conservative configuration for double-quoted strings with backslash
    /// escapes and no newlines.
    #[must_use]
    pub const fn double_quote_no_newlines() -> Self {
        Self {
            quote: b'"',
            escape: b'\\',
            allow_newlines: false,
        }
    }
}

/// Errors from [`scan_quoted_string`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotedStringScanError {
    /// The input at `pos` does not begin with the configured quote.
    ExpectedOpenQuote {
        /// Byte position where a quote was expected.
        pos: usize,
    },
    /// The string was not terminated before EOF.
    Unterminated {
        /// Byte position of the opening quote.
        start: usize,
    },
    /// The string ended with an escape byte at EOF.
    UnterminatedEscape {
        /// Byte position of the escape marker.
        escape_start: usize,
    },
    /// A newline byte was encountered when `allow_newlines` is false.
    DisallowedNewline {
        /// Byte position of the disallowed newline byte.
        newline_pos: usize,
    },
}

/// Scan a quoted string starting at `start`.
///
/// The scan is:
/// - quote-aware (requires the configured opening quote),
/// - escape-aware (skips one escaped byte after the escape marker),
/// - and optionally newline-rejecting.
///
/// This function intentionally does **not** validate language-specific escape
/// inventories. It only guarantees “safe boundaries”:
/// - the string terminates on a closing quote, and
/// - the scan does not walk past EOF after an escape byte.
///
/// On success, returns the end offset (exclusive) of the closing quote.
///
/// # Errors
/// Returns an error when:
/// - `start` is not positioned at the opening quote,
/// - a newline is encountered while `allow_newlines` is false,
/// - the string is unterminated before EOF,
/// - or the string ends with an escape marker at EOF.
pub fn scan_quoted_string(
    bytes: &[u8],
    start: usize,
    cfg: QuotedStringScanConfig,
) -> Result<usize, QuotedStringScanError> {
    if bytes.get(start) != Some(&cfg.quote) {
        return Err(QuotedStringScanError::ExpectedOpenQuote { pos: start });
    }

    let mut pos = start + 1;
    while pos < bytes.len() {
        let hay = &bytes[pos..];

        let next = if cfg.allow_newlines {
            memchr2(cfg.quote, cfg.escape, hay)
        } else {
            let other = memchr3(cfg.quote, cfg.escape, b'\n', hay);
            // A CR beyond the next special byte cannot win. Searching only
            // this prefix keeps escape-dense input linear.
            let prefix_end = other.map_or(hay.len(), |offset| offset + 1);
            memchr(b'\r', &hay[..prefix_end]).or(other)
        };
        let Some(rel) = next else { break };
        pos += rel;

        match bytes[pos] {
            b'\n' | b'\r' if !cfg.allow_newlines => {
                return Err(QuotedStringScanError::DisallowedNewline { newline_pos: pos });
            }
            b if b == cfg.quote => return Ok(pos + 1),
            b if b == cfg.escape => {
                let escape_start = pos;
                pos += 1;
                if pos >= bytes.len() {
                    return Err(QuotedStringScanError::UnterminatedEscape { escape_start });
                }
                // Skip the escaped byte, regardless of what it is.
                pos += 1;
            }
            other => unreachable!("memchr2 should only match quote or escape (byte=0x{other:02x})"),
        }
    }

    Err(QuotedStringScanError::Unterminated { start })
}

/// Convenience wrapper over [`scan_quoted_string`] that returns `None` on any
/// failure.
#[must_use]
pub fn scan_quoted_string_lenient(
    bytes: &[u8],
    start: usize,
    cfg: QuotedStringScanConfig,
) -> Option<usize> {
    scan_quoted_string(bytes, start, cfg).ok()
}

/// Decode a quoted string literal into its cooked payload.
///
/// The input must include both surrounding quotes.
///
/// # Errors
/// Returns a typed error when quote shape, escapes, or newline policy are
/// violated.
pub fn cook_quoted_string_literal(
    literal: &str,
    policy: CookedStringLiteralPolicy,
) -> Result<String, CookedStringLiteralError> {
    if !literal.starts_with('"') {
        return Err(CookedStringLiteralError::ExpectedOpenQuote { pos: 0 });
    }

    let mut output = String::new();
    let mut escaped = false;
    let mut escape_start = 0usize;

    for (index, ch) in literal.char_indices().skip(1) {
        if escaped {
            let cooked = decode_escape(ch, policy, escape_start)?;
            output.push(cooked);
            escaped = false;
            continue;
        }

        if ch == '\\' {
            escaped = true;
            escape_start = index;
            continue;
        }

        if ch == '"' {
            if index + ch.len_utf8() != literal.len() {
                return Err(CookedStringLiteralError::TrailingCharacters {
                    trailing_start: index + ch.len_utf8(),
                });
            }
            return Ok(output);
        }

        if !policy.allow_raw_newlines && matches!(ch, '\n' | '\r') {
            return Err(CookedStringLiteralError::DisallowedRawNewline { newline_pos: index });
        }

        output.push(ch);
    }

    if escaped {
        return Err(CookedStringLiteralError::UnterminatedEscape { escape_start });
    }

    Err(CookedStringLiteralError::Unterminated { start: 0 })
}

fn decode_escape(
    escaped: char,
    policy: CookedStringLiteralPolicy,
    escape_start: usize,
) -> Result<char, CookedStringLiteralError> {
    let decoded = match escaped {
        '"' => Some('"'),
        '\\' => Some('\\'),
        'n' if matches!(policy.escape_policy, EscapePolicy::Common) => Some('\n'),
        'r' if matches!(policy.escape_policy, EscapePolicy::Common) => Some('\r'),
        't' if matches!(policy.escape_policy, EscapePolicy::Common) => Some('\t'),
        _ => None,
    };
    decoded.ok_or(CookedStringLiteralError::UnsupportedEscape {
        escape_start,
        escaped,
    })
}

/// Errors from [`scan_unicode_escape_braced`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracedUnicodeEscapeError {
    /// The input at `pos` does not begin with `{`.
    ExpectedOpenBrace {
        /// Byte position where `{` was expected.
        pos: usize,
    },
    /// The escape was empty (`{}`).
    Empty {
        /// Byte position of the closing `}`.
        close_brace: usize,
    },
    /// A non-hex byte was encountered inside the escape.
    InvalidByte {
        /// Byte position of the invalid byte.
        pos: usize,
        /// The invalid byte value.
        byte: u8,
    },
    /// The escape did not terminate before EOF.
    Unterminated {
        /// Byte position of the opening `{`.
        open_brace: usize,
    },
}

/// Scan a braced unicode escape starting at `{` (e.g. `{1F600}`).
///
/// This helper is intended to be used by lexers that already recognized a
/// `\\u` escape prefix. It:
/// - requires at least one hex digit,
/// - stops at the first `}`,
/// - and reports typed errors so callers can map into their own error enums.
///
/// On success, returns the end offset (exclusive) after the closing `}`.
///
/// # Errors
/// Returns an error when:
/// - `open_brace` does not point at `{`,
/// - the escape is empty (`{}`),
/// - a non-hex byte is encountered before the closing `}`,
/// - or the escape is unterminated before EOF.
pub fn scan_unicode_escape_braced(
    bytes: &[u8],
    open_brace: usize,
) -> Result<usize, BracedUnicodeEscapeError> {
    if bytes.get(open_brace) != Some(&b'{') {
        return Err(BracedUnicodeEscapeError::ExpectedOpenBrace { pos: open_brace });
    }

    let mut pos = open_brace + 1;
    let mut digits = 0usize;
    while pos < bytes.len() {
        match bytes[pos] {
            b'}' => {
                if digits == 0 {
                    return Err(BracedUnicodeEscapeError::Empty { close_brace: pos });
                }
                return Ok(pos + 1);
            }
            b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => {
                digits += 1;
                pos += 1;
            }
            other => {
                return Err(BracedUnicodeEscapeError::InvalidByte { pos, byte: other });
            }
        }
    }

    Err(BracedUnicodeEscapeError::Unterminated { open_brace })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{
        BracedUnicodeEscapeError, CookedStringLiteralError, CookedStringLiteralPolicy,
        EscapePolicy, QuotedStringScanConfig, QuotedStringScanError, cook_quoted_string_literal,
        scan_quoted_string, scan_quoted_string_lenient, scan_unicode_escape_braced,
    };

    #[test]
    fn scan_quoted_string_rejects_when_not_at_open_quote() {
        let bytes = b"abc";
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        assert_eq!(
            scan_quoted_string(bytes, 0, cfg),
            Err(QuotedStringScanError::ExpectedOpenQuote { pos: 0 })
        );
        assert_eq!(scan_quoted_string_lenient(bytes, 0, cfg), None);
    }

    #[test]
    fn scan_quoted_string_accepts_terminated_strings() {
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        for bytes in [
            br#""""# as &[u8],
            br#""a""# as &[u8],
            br#""a\"b""# as &[u8],
            br#""\\""# as &[u8],
        ] {
            let end = scan_quoted_string(bytes, 0, cfg).unwrap();
            assert_eq!(end, bytes.len(), "input={}", String::from_utf8_lossy(bytes));
        }
    }

    #[test]
    fn scan_quoted_string_rejects_newlines_when_disallowed() {
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        let bytes = b"\"a\nb\"";
        assert_eq!(
            scan_quoted_string(bytes, 0, cfg),
            Err(QuotedStringScanError::DisallowedNewline { newline_pos: 2 })
        );
    }

    #[test]
    fn scan_quoted_string_rejects_crlf_newlines_when_disallowed() {
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        let bytes = b"\"a\r\nb\"";
        assert_eq!(
            scan_quoted_string(bytes, 0, cfg),
            Err(QuotedStringScanError::DisallowedNewline { newline_pos: 2 })
        );
    }

    #[test]
    fn escape_dense_input_keeps_newline_precedence() {
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        for ending in ["", "\"", "\r", "\n"] {
            let mut source = String::from("\"");
            source.push_str(&r"\\".repeat(40_000));
            let end = source.len();
            source.push_str(ending);
            let expected = match ending {
                "" => Err(QuotedStringScanError::Unterminated { start: 0 }),
                "\"" => Ok(end + 1),
                _ => Err(QuotedStringScanError::DisallowedNewline { newline_pos: end }),
            };
            assert_eq!(scan_quoted_string(source.as_bytes(), 0, cfg), expected);
        }
    }

    #[test]
    fn scan_quoted_string_rejects_escape_at_eof() {
        let cfg = QuotedStringScanConfig::double_quote_no_newlines();
        let bytes = b"\"a\\";
        assert_eq!(
            scan_quoted_string(bytes, 0, cfg),
            Err(QuotedStringScanError::UnterminatedEscape { escape_start: 2 })
        );
    }

    #[test]
    fn scan_unicode_escape_braced_accepts_nonempty_hex_digits() {
        let bytes = b"{1F600}";
        assert_eq!(scan_unicode_escape_braced(bytes, 0), Ok(bytes.len()));
    }

    #[test]
    fn scan_unicode_escape_braced_rejects_empty_escape() {
        let bytes = b"{}";
        assert_eq!(
            scan_unicode_escape_braced(bytes, 0),
            Err(BracedUnicodeEscapeError::Empty { close_brace: 1 })
        );
    }

    #[test]
    fn scan_unicode_escape_braced_rejects_invalid_byte() {
        let bytes = b"{G}";
        assert_eq!(
            scan_unicode_escape_braced(bytes, 0),
            Err(BracedUnicodeEscapeError::InvalidByte { pos: 1, byte: b'G' })
        );
    }

    #[test]
    fn scan_unicode_escape_braced_rejects_unterminated_escape() {
        let bytes = b"{41";
        assert_eq!(
            scan_unicode_escape_braced(bytes, 0),
            Err(BracedUnicodeEscapeError::Unterminated { open_brace: 0 })
        );
    }

    #[test]
    fn cook_quoted_string_literal_decodes_common_escapes() {
        let cooked = cook_quoted_string_literal(
            "\"a\\\\b\\\"c\\n\\r\\t\"",
            CookedStringLiteralPolicy::double_quote_common_escapes(),
        )
        .unwrap();
        assert_eq!(cooked, "a\\b\"c\n\r\t");
    }

    #[test]
    fn cook_quoted_string_literal_rejects_unsupported_escape() {
        let err = cook_quoted_string_literal(
            "\"hello\\q\"",
            CookedStringLiteralPolicy::double_quote_common_escapes(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            CookedStringLiteralError::UnsupportedEscape {
                escape_start: 6,
                escaped: 'q'
            }
        );
    }

    #[test]
    fn cook_quoted_string_literal_rejects_raw_newline_by_policy() {
        let err = cook_quoted_string_literal(
            "\"hello\nworld\"",
            CookedStringLiteralPolicy::double_quote_common_escapes(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            CookedStringLiteralError::DisallowedRawNewline { newline_pos: 6 }
        );
    }

    #[test]
    fn cook_quoted_string_literal_accepts_raw_newline_when_enabled() {
        let policy = CookedStringLiteralPolicy {
            allow_raw_newlines: true,
            escape_policy: EscapePolicy::Minimal,
        };
        let cooked = cook_quoted_string_literal("\"a\nb\"", policy).unwrap();
        assert_eq!(cooked, "a\nb");
    }

    #[test]
    fn cook_quoted_string_literal_rejects_unterminated_escape() {
        let err = cook_quoted_string_literal(
            "\"abc\\",
            CookedStringLiteralPolicy::double_quote_common_escapes(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            CookedStringLiteralError::UnterminatedEscape { escape_start: 4 }
        );
    }

    #[test]
    fn cook_quoted_string_literal_rejects_trailing_characters() {
        let err = cook_quoted_string_literal(
            "\"abc\"x",
            CookedStringLiteralPolicy::double_quote_common_escapes(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            CookedStringLiteralError::TrailingCharacters { trailing_start: 5 }
        );
    }
}
