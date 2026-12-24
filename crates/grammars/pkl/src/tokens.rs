// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Pkl token kinds used by the Pkl frontend.
//!
//! The variants are aligned (by name and grouping) with upstream Java
//! `org.pkl.parser.Token` to make cross-referencing and future token-dump
//! harness work straightforward.

#![allow(missing_docs)]

use std::fmt;

/// Token kinds for the Pkl frontend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PklTok {
    // -------------------------------------------------------------------------
    // Keywords
    // -------------------------------------------------------------------------
    Abstract,
    Amends,
    As,
    Class,
    Const,
    Else,
    Extends,
    External,
    False,
    Fixed,
    For,
    Function,
    Hidden,
    If,
    Import,
    ImportStar,
    In,
    Is,
    Let,
    Local,
    Module,
    New,
    Nothing,
    Null,
    Open,
    Out,
    Outer,
    Read,
    ReadStar,
    ReadQuestion,
    Super,
    This,
    Throw,
    Trace,
    True,
    TypeAlias,
    Unknown,
    When,

    // -------------------------------------------------------------------------
    // Reserved for future use (upstream still tokenizes these as keywords).
    // -------------------------------------------------------------------------
    Protected,
    Override,
    Record,
    Delete,
    Case,
    Switch,
    Vararg,

    // -------------------------------------------------------------------------
    // Punctuation
    // -------------------------------------------------------------------------
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBrack,
    RBrack,
    LPred,
    Comma,
    Dot,
    QDot,
    Coalesce,
    NonNull,
    At,
    Assign,
    Gt,
    Lt,

    // -------------------------------------------------------------------------
    // Operators / structural tokens
    // -------------------------------------------------------------------------
    Not,
    Question,
    Colon,
    Arrow,
    Equal,
    NotEqual,
    Lte,
    Gte,
    And,
    Or,
    Plus,
    Minus,
    Pow,
    Star,
    Div,
    IntDiv,
    Mod,
    Union,
    Pipe,
    Spread,
    QSpread,
    Underscore,
    Eof,
    Semicolon,

    // -------------------------------------------------------------------------
    // Lexical tokens
    // -------------------------------------------------------------------------
    Int,
    Float,
    Bin,
    Oct,
    Hex,
    Identifier,
    LineComment,
    BlockComment,
    DocComment,
    Shebang,
    InterpolationStart,
    StringStart,
    StringMultiStart,
    StringNewline,
    StringEscapeNewline,
    StringEscapeTab,
    StringEscapeReturn,
    StringEscapeQuote,
    StringEscapeBackslash,
    StringEscapeUnicode,
    StringEnd,
    StringPart,
}

impl PklTok {
    /// Return the upstream-stable textual label for this token kind.
    ///
    /// This matches upstream `Token.text()`:
    /// - returns `"_"` for underscore,
    /// - otherwise returns `name().toLowerCase()`.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Abstract => "abstract",
            Self::Amends => "amends",
            Self::As => "as",
            Self::Class => "class",
            Self::Const => "const",
            Self::Else => "else",
            Self::Extends => "extends",
            Self::External => "external",
            Self::False => "false",
            Self::Fixed => "fixed",
            Self::For => "for",
            Self::Function => "function",
            Self::Hidden => "hidden",
            Self::If => "if",
            Self::Import => "import",
            Self::ImportStar => "import_star",
            Self::In => "in",
            Self::Is => "is",
            Self::Let => "let",
            Self::Local => "local",
            Self::Module => "module",
            Self::New => "new",
            Self::Nothing => "nothing",
            Self::Null => "null",
            Self::Open => "open",
            Self::Out => "out",
            Self::Outer => "outer",
            Self::Read => "read",
            Self::ReadStar => "read_star",
            Self::ReadQuestion => "read_question",
            Self::Super => "super",
            Self::This => "this",
            Self::Throw => "throw",
            Self::Trace => "trace",
            Self::True => "true",
            Self::TypeAlias => "type_alias",
            Self::Unknown => "unknown",
            Self::When => "when",

            Self::Protected => "protected",
            Self::Override => "override",
            Self::Record => "record",
            Self::Delete => "delete",
            Self::Case => "case",
            Self::Switch => "switch",
            Self::Vararg => "vararg",

            Self::LParen => "lparen",
            Self::RParen => "rparen",
            Self::LBrace => "lbrace",
            Self::RBrace => "rbrace",
            Self::LBrack => "lbrack",
            Self::RBrack => "rbrack",
            Self::LPred => "lpred",
            Self::Comma => "comma",
            Self::Dot => "dot",
            Self::QDot => "qdot",
            Self::Coalesce => "coalesce",
            Self::NonNull => "non_null",
            Self::At => "at",
            Self::Assign => "assign",
            Self::Gt => "gt",
            Self::Lt => "lt",

            Self::Not => "not",
            Self::Question => "question",
            Self::Colon => "colon",
            Self::Arrow => "arrow",
            Self::Equal => "equal",
            Self::NotEqual => "not_equal",
            Self::Lte => "lte",
            Self::Gte => "gte",
            Self::And => "and",
            Self::Or => "or",
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Pow => "pow",
            Self::Star => "star",
            Self::Div => "div",
            Self::IntDiv => "int_div",
            Self::Mod => "mod",
            Self::Union => "union",
            Self::Pipe => "pipe",
            Self::Spread => "spread",
            Self::QSpread => "qspread",
            Self::Underscore => "_",
            Self::Eof => "eof",
            Self::Semicolon => "semicolon",

            Self::Int => "int",
            Self::Float => "float",
            Self::Bin => "bin",
            Self::Oct => "oct",
            Self::Hex => "hex",
            Self::Identifier => "identifier",
            Self::LineComment => "line_comment",
            Self::BlockComment => "block_comment",
            Self::DocComment => "doc_comment",
            Self::Shebang => "shebang",
            Self::InterpolationStart => "interpolation_start",
            Self::StringStart => "string_start",
            Self::StringMultiStart => "string_multi_start",
            Self::StringNewline => "string_newline",
            Self::StringEscapeNewline => "string_escape_newline",
            Self::StringEscapeTab => "string_escape_tab",
            Self::StringEscapeReturn => "string_escape_return",
            Self::StringEscapeQuote => "string_escape_quote",
            Self::StringEscapeBackslash => "string_escape_backslash",
            Self::StringEscapeUnicode => "string_escape_unicode",
            Self::StringEnd => "string_end",
            Self::StringPart => "string_part",
        }
    }

    /// Is this token considered an "affix" by upstream (comment or semicolon)?
    ///
    /// Upstream treats affixes as skippable tokens for purposes like
    /// newline/semicolon aggregation.
    #[must_use]
    pub const fn is_affix(self) -> bool {
        matches!(
            self,
            Self::LineComment | Self::BlockComment | Self::Semicolon
        )
    }
}

impl fmt::Display for PklTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text())
    }
}
