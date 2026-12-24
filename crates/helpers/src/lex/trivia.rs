// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Trivia/comment scanning helpers.
//!
//! Many languages treat some tokens as “affixes” (comments, semicolons) and
//! trivia (whitespace). When doing so, it’s often useful to keep a compact
//! summary of what was skipped between two significant tokens.

use super::trivia_scanners::{
    LineCommentPrefixFollow, scan_backslash_newline_continuation, scan_line_comment_with_prefix,
};
use memchr::{memchr2, memmem};

/// Trivia metadata between two significant tokens.
///
/// This is intended to be a small reusable building block for newline- and
/// semicolon-sensitive syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GapInfo {
    /// Number of newline characters between significant tokens.
    pub newlines_between: u32,
    /// Whether a semicolon was encountered between significant tokens.
    pub preceded_by_semicolon: bool,
}

impl GapInfo {
    /// Return `true` if the next significant token is on the same line and not
    /// separated by a semicolon.
    #[must_use]
    pub const fn is_same_line(self) -> bool {
        self.newlines_between == 0 && !self.preceded_by_semicolon
    }

    /// Return `true` if there is at least one newline between tokens.
    #[must_use]
    pub const fn has_newline(self) -> bool {
        self.newlines_between > 0
    }

    /// Return `true` when no semicolon was encountered between significant
    /// tokens.
    #[must_use]
    pub const fn has_no_semicolon(self) -> bool {
        !self.preceded_by_semicolon
    }
}

/// Configuration for [`skip_trivia_and_affixes`].
#[derive(Debug, Clone, Copy)]
pub struct TriviaScanConfig {
    /// Whether semicolons should be treated as skip-able affixes.
    pub semicolons_are_affixes: bool,
    /// Comment scanning configuration.
    pub comments: CommentScanConfig,
    /// Whether backslash-newline logical continuations should be skipped as
    /// trivia without incrementing the newline gap count.
    pub backslash_newline_continuations: bool,
}

/// Extra prefix line-comment configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCommentPrefixConfig {
    /// Comment prefix bytes.
    pub prefix: &'static [u8],
    /// Policy for the byte after the prefix.
    pub follow: LineCommentPrefixFollow,
}

/// Configuration for comment scanning inside [`skip_trivia_and_affixes`].
#[derive(Debug, Clone, Copy)]
pub struct CommentScanConfig {
    /// Whether `//...` line comments should be skipped.
    pub line_comments: bool,
    /// When `true`, `///...` doc comments are treated as token boundaries rather
    /// than skipped trivia.
    pub preserve_doc_comments: bool,
    /// Whether `/* ... */` block comments should be skipped.
    pub block_comments: bool,
    /// Extra line-comment prefixes to skip.
    pub extra_line_comments: &'static [LineCommentPrefixConfig],
}

impl Default for CommentScanConfig {
    fn default() -> Self {
        Self {
            line_comments: true,
            preserve_doc_comments: false,
            block_comments: true,
            extra_line_comments: &[],
        }
    }
}

impl Default for TriviaScanConfig {
    fn default() -> Self {
        Self {
            semicolons_are_affixes: true,
            comments: CommentScanConfig::default(),
            backslash_newline_continuations: false,
        }
    }
}

fn starts_with(bytes: &[u8], start: usize, pat: &[u8]) -> bool {
    bytes.len() >= start.saturating_add(pat.len()) && bytes[start..].starts_with(pat)
}

/// Consume a single LF, CR, or CRLF newline at `pos`.
pub const fn consume_newline(bytes: &[u8], pos: &mut usize) {
    if *pos >= bytes.len() {
        return;
    }

    match bytes[*pos] {
        b'\n' => *pos += 1,
        b'\r' => {
            *pos += 1;
            if *pos < bytes.len() && bytes[*pos] == b'\n' {
                *pos += 1;
            }
        }
        _ => {}
    }
}

/// Skip a `//...` line comment starting at `pos`.
///
/// This consumes everything up to (but not including) the next newline.
pub fn skip_line_comment(bytes: &[u8], pos: &mut usize) {
    debug_assert!(starts_with(bytes, *pos, b"//"));
    *pos += 2;
    let Some(rel) = memchr2(b'\n', b'\r', &bytes[*pos..]) else {
        *pos = bytes.len();
        return;
    };
    *pos += rel;
}

/// Skip a prefix line comment starting at `pos`.
///
/// This consumes everything up to (but not including) the next newline.
pub fn skip_prefixed_line_comment(bytes: &[u8], pos: &mut usize, config: LineCommentPrefixConfig) {
    debug_assert!(
        scan_line_comment_with_prefix(bytes, *pos, config.prefix, config.follow).is_some()
    );
    if let Some(end) = scan_line_comment_with_prefix(bytes, *pos, config.prefix, config.follow) {
        *pos = end;
    }
}

/// Skip a `/* ... */` block comment starting at `pos`.
///
/// Newlines inside the block comment increment `gap.newlines_between`.
///
/// # Errors
/// Returns `Err(start)` where `start` is the start offset of the unterminated
/// block comment.
pub fn skip_block_comment(bytes: &[u8], pos: &mut usize, gap: &mut GapInfo) -> Result<(), usize> {
    debug_assert!(starts_with(bytes, *pos, b"/*"));
    let start = *pos;
    *pos += 2;

    let Some(terminator_rel) = memmem::find(&bytes[*pos..], b"*/") else {
        // Unterminated block comment: preserve previous behavior of counting
        // newline sequences up to EOF (even though callers typically error out).
        while *pos < bytes.len() {
            let Some(nl_rel) = memchr2(b'\n', b'\r', &bytes[*pos..]) else {
                *pos = bytes.len();
                break;
            };
            *pos += nl_rel;
            consume_newline(bytes, pos);
            gap.newlines_between = gap.newlines_between.saturating_add(1);
        }
        return Err(start);
    };

    let content_end = *pos + terminator_rel;
    let mut scan = *pos;
    while scan < content_end {
        let Some(nl_rel) = memchr2(b'\n', b'\r', &bytes[scan..content_end]) else {
            break;
        };
        scan += nl_rel;
        consume_newline(bytes, &mut scan);
        gap.newlines_between = gap.newlines_between.saturating_add(1);
    }

    *pos = content_end + 2;
    Ok(())
}

/// Skip trivia (whitespace/newlines) and affixes (semicolon/comments).
///
/// This is a convenience loop used by many token-stream lexers.
///
/// # Errors
/// Returns `Err(E)` if an unterminated block comment is encountered. The error
/// is constructed by `mk_unterminated_block_comment(start)`.
pub fn skip_trivia_and_affixes<E>(
    bytes: &[u8],
    pos: &mut usize,
    gap: &mut GapInfo,
    config: TriviaScanConfig,
    mk_unterminated_block_comment: impl FnOnce(usize) -> E,
) -> Result<(), E> {
    skip_trivia(
        bytes,
        pos,
        gap,
        config,
        TriviaBoundary::Unbounded,
        mk_unterminated_block_comment,
    )
}

/// Skip trivia up to an unescaped physical newline or semicolon.
///
/// A configured continuation hides its newline. A complete block comment is
/// one trivia item and may contain physical newlines. A matched line-comment
/// prefix takes precedence over a standalone semicolon, but prefixes containing
/// CR or LF cannot hide a physical newline in this mode. A separator remains at
/// `pos`, including when the configuration ordinarily skips semicolons.
///
/// # Errors
/// Returns the callback's error for an unterminated configured block comment.
pub fn skip_inline_trivia<E>(
    bytes: &[u8],
    pos: &mut usize,
    config: TriviaScanConfig,
    mk_unterminated_block_comment: impl FnOnce(usize) -> E,
) -> Result<(), E> {
    skip_trivia(
        bytes,
        pos,
        &mut GapInfo::default(),
        config,
        TriviaBoundary::LogicalLine,
        mk_unterminated_block_comment,
    )
}

#[derive(Clone, Copy)]
enum TriviaBoundary {
    Unbounded,
    LogicalLine,
}

fn skip_trivia<E>(
    bytes: &[u8],
    pos: &mut usize,
    gap: &mut GapInfo,
    config: TriviaScanConfig,
    boundary: TriviaBoundary,
    mk_unterminated_block_comment: impl FnOnce(usize) -> E,
) -> Result<(), E> {
    let inline = matches!(boundary, TriviaBoundary::LogicalLine);
    while *pos < bytes.len() {
        if inline && matches!(bytes[*pos], b'\r' | b'\n') {
            return Ok(());
        }

        let extra_comment_end = config
            .comments
            .extra_line_comments
            .iter()
            .find_map(|prefix| {
                if inline
                    && prefix
                        .prefix
                        .iter()
                        .any(|byte| matches!(byte, b'\r' | b'\n'))
                {
                    return None;
                }
                scan_line_comment_with_prefix(bytes, *pos, prefix.prefix, prefix.follow)
            });
        if let Some(end) = extra_comment_end {
            *pos = end;
            continue;
        }

        match bytes[*pos] {
            b' ' | b'\t' => {
                *pos += 1;
            }
            b'\n' | b'\r' => {
                consume_newline(bytes, pos);
                gap.newlines_between = gap.newlines_between.saturating_add(1);
            }
            b';' if config.semicolons_are_affixes && !inline => {
                *pos += 1;
                gap.preceded_by_semicolon = true;
            }
            b'/' if config.comments.line_comments && starts_with(bytes, *pos, b"//") => {
                if config.comments.preserve_doc_comments && starts_with(bytes, *pos, b"///") {
                    return Ok(());
                }
                skip_line_comment(bytes, pos);
            }
            b'/' if config.comments.block_comments && starts_with(bytes, *pos, b"/*") => {
                if let Err(start) = skip_block_comment(bytes, pos, gap) {
                    return Err(mk_unterminated_block_comment(start));
                }
            }
            b'\\' if config.backslash_newline_continuations => {
                let Some(end) = scan_backslash_newline_continuation(bytes, *pos) else {
                    return Ok(());
                };
                *pos = end;
            }
            _ => return Ok(()),
        }
    }

    Ok(())
}

/// Scan a `#!...` shebang line starting at `start`, returning the end offset.
///
/// The returned offset is exclusive and stops before the newline terminator
/// (`\n` or `\r\n`). The caller is responsible for consuming the newline, if
/// desired.
#[must_use]
pub fn scan_shebang_line(bytes: &[u8], start: usize) -> Option<usize> {
    if !starts_with(bytes, start, b"#!") {
        return None;
    }

    let mut pos = start.saturating_add(2);
    let Some(rel) = memchr2(b'\n', b'\r', &bytes[pos..]) else {
        return Some(bytes.len());
    };
    pos += rel;
    Some(pos)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::skip_inline_trivia;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn inline_trivia_stops_before_the_first_significant_item(
            prefix in prop::collection::vec(prop::sample::select(vec![
                " ", "\t", "/* opaque\r\n body */", "\\\n", "\\ \t\r", "\\\r\n",
            ]), 0..8),
            suffix in prop::sample::select(vec!["\nnext", "\rnext", "\r\nnext", ";next", "[", "next", "🐑", ""]),
        ) {
            let mut logical = String::from("value:");
            for piece in prefix {
                logical.push_str(piece);
                logical.push('\t');
            }
            let input = format!("{logical}{suffix}");
            let mut pos = "value:".len();
            let config = super::TriviaScanConfig {
                backslash_newline_continuations: true,
                ..Default::default()
            };
            skip_inline_trivia(input.as_bytes(), &mut pos, config, std::convert::identity).unwrap();
            prop_assert_eq!(pos, logical.len());
            prop_assert_eq!(&input[pos..], suffix);
        }
    }

    #[test]
    fn inline_trivia_preserves_boundaries_and_comment_policy() {
        use super::{CommentScanConfig, TriviaScanConfig};

        for (source, expected) in [
            (" ", 1),
            (" \\\nnext", 1),
            (" // note\r\nnext", 8),
            (" ;next", 1),
        ] {
            let mut pos = 0;
            skip_inline_trivia(
                source.as_bytes(),
                &mut pos,
                TriviaScanConfig::default(),
                std::convert::identity,
            )
            .unwrap();
            assert_eq!(pos, expected, "{source:?}");
        }
        let mut pos = 0;
        let config = TriviaScanConfig {
            comments: CommentScanConfig {
                block_comments: false,
                ..Default::default()
            },
            ..Default::default()
        };
        skip_inline_trivia(
            b" /* value */next",
            &mut pos,
            config,
            std::convert::identity,
        )
        .unwrap();
        assert_eq!(pos, 1);

        let mut pos = 0;
        assert_eq!(
            skip_inline_trivia(
                b" /* missing",
                &mut pos,
                TriviaScanConfig::default(),
                std::convert::identity
            ),
            Err(1)
        );
    }
    #[test]
    fn inline_trivia_handles_custom_prefixes_without_hiding_a_newline() {
        let config = TriviaScanConfig {
            comments: CommentScanConfig {
                extra_line_comments: &[
                    LineCommentPrefixConfig {
                        prefix: b";;",
                        follow: LineCommentPrefixFollow::Any,
                    },
                    LineCommentPrefixConfig {
                        prefix: b"#\n",
                        follow: LineCommentPrefixFollow::Any,
                    },
                ],
                ..Default::default()
            },
            backslash_newline_continuations: true,
            ..Default::default()
        };

        for (source, boundary) in [
            (" ;; note\r\nnext", 8),
            (" ; next", 1),
            (" #\nnext", 1),
            (" \\\n [", 4),
        ] {
            let mut pos = 0;
            skip_inline_trivia(source.as_bytes(), &mut pos, config, std::convert::identity)
                .unwrap();
            assert_eq!(pos, boundary, "{source:?}");
        }
    }

    use super::LineCommentPrefixFollow;
    use super::{
        CommentScanConfig, GapInfo, LineCommentPrefixConfig, TriviaScanConfig, consume_newline,
        scan_shebang_line, skip_block_comment, skip_line_comment, skip_prefixed_line_comment,
        skip_trivia_and_affixes,
    };

    #[test]
    fn consume_newline_handles_lf_and_crlf() {
        let bytes = b"\n\r\nx";
        let mut pos = 0;
        consume_newline(bytes, &mut pos);
        assert_eq!(pos, 1);
        consume_newline(bytes, &mut pos);
        assert_eq!(pos, 3);
    }

    #[test]
    fn skip_block_comment_counts_newlines() {
        let bytes = b"/*a\nb\r\nc*/x";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        skip_block_comment(bytes, &mut pos, &mut gap).unwrap();
        assert_eq!(gap.newlines_between, 2);
        assert_eq!(pos, 10);
        assert_eq!(bytes[pos], b'x');
    }

    #[test]
    fn skip_block_comment_reports_unterminated_start() {
        let bytes = b"/*abc";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        let err = skip_block_comment(bytes, &mut pos, &mut gap).unwrap_err();
        assert_eq!(err, 0);
    }

    #[test]
    fn skip_trivia_and_affixes_tracks_gap_info() {
        let bytes = b" \t;/*a\n*/ //c\nx";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        skip_trivia_and_affixes(
            bytes,
            &mut pos,
            &mut gap,
            TriviaScanConfig::default(),
            |_| 0,
        )
        .unwrap();
        assert!(gap.preceded_by_semicolon);
        assert_eq!(gap.newlines_between, 2);
        assert_eq!(bytes[pos], b'x');
    }

    #[test]
    fn skip_trivia_and_affixes_preserves_doc_comments_when_enabled() {
        let bytes = b"///doc\nx";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        let config = TriviaScanConfig {
            comments: CommentScanConfig {
                preserve_doc_comments: true,
                ..CommentScanConfig::default()
            },
            ..TriviaScanConfig::default()
        };

        skip_trivia_and_affixes(bytes, &mut pos, &mut gap, config, |_| 0).unwrap();
        assert_eq!(pos, 0);
        assert_eq!(gap, GapInfo::default());
    }

    #[test]
    fn skip_trivia_and_affixes_still_skips_line_comments() {
        let bytes = b"//doc\nx";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        let config = TriviaScanConfig {
            comments: CommentScanConfig {
                preserve_doc_comments: true,
                ..CommentScanConfig::default()
            },
            ..TriviaScanConfig::default()
        };

        skip_trivia_and_affixes(bytes, &mut pos, &mut gap, config, |_| 0).unwrap();
        assert_eq!(gap.newlines_between, 1);
        assert_eq!(bytes[pos], b'x');
    }

    #[test]
    fn skip_trivia_and_affixes_supports_extra_prefix_line_comments() {
        let bytes = b"# Source\n#fff5d9";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        let config = TriviaScanConfig {
            comments: CommentScanConfig {
                extra_line_comments: &[LineCommentPrefixConfig {
                    prefix: b"#",
                    follow: LineCommentPrefixFollow::WhitespaceOrLineEnd,
                }],
                ..CommentScanConfig::default()
            },
            ..TriviaScanConfig::default()
        };

        skip_trivia_and_affixes(bytes, &mut pos, &mut gap, config, |_| 0).unwrap();
        assert_eq!(gap.newlines_between, 1);
        assert_eq!(&bytes[pos..], b"#fff5d9");
    }

    #[test]
    fn skip_trivia_and_affixes_treats_continuation_as_logical_whitespace() {
        let bytes = b"\\\nnext";
        let mut pos = 0;
        let mut gap = GapInfo::default();
        let config = TriviaScanConfig {
            backslash_newline_continuations: true,
            ..TriviaScanConfig::default()
        };

        skip_trivia_and_affixes(bytes, &mut pos, &mut gap, config, |_| 0).unwrap();
        assert_eq!(pos, 2);
        assert_eq!(gap.newlines_between, 0);
        assert_eq!(bytes[pos], b'n');
    }

    #[test]
    fn skip_prefixed_line_comment_consumes_to_newline_or_eof() {
        let mut pos = 0;
        skip_prefixed_line_comment(
            b"# note\nnext",
            &mut pos,
            LineCommentPrefixConfig {
                prefix: b"#",
                follow: LineCommentPrefixFollow::WhitespaceOrLineEnd,
            },
        );
        assert_eq!(pos, 6);
    }

    #[test]
    fn skip_line_comment_consumes_to_eof_when_no_newline() {
        let bytes = b"//doc";
        let mut pos = 0;
        skip_line_comment(bytes, &mut pos);
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn scan_shebang_line_consumes_to_end_of_first_line() {
        let bytes = b"#!/usr/bin/env pkl\nx";
        let end = scan_shebang_line(bytes, 0).unwrap();
        assert_eq!(&bytes[..end], b"#!/usr/bin/env pkl");
        assert_eq!(bytes[end], b'\n');
    }

    #[test]
    fn scan_shebang_line_rejects_non_shebang() {
        let bytes = b"#not-shebang\nx";
        assert_eq!(scan_shebang_line(bytes, 0), None);
    }

    #[test]
    fn scan_shebang_line_consumes_to_eof_when_no_newline() {
        let bytes = b"#!/usr/bin/env pkl";
        let end = scan_shebang_line(bytes, 0).unwrap();
        assert_eq!(end, bytes.len());
    }
}
