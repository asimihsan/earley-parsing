// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Command-line interface for the `earley-parsing` workspace.

use clap::{Args, Parser as ClapParser, Subcommand, ValueEnum};
use earley_parsing_core::cst::{CstOptions, CstVizOpts, TokenSpanSource};
use earley_parsing_core::forest::ParseForest;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::{LexToken, ParseOptions, ParseResult, Parser, TextParseOptions};
use earley_parsing_grammars::json::{JsonTok, grammar_builder as json_grammar, lex as json_lex};
use earley_parsing_helpers::local_lexing::{TextLanguageKit, TextLexerKitBuilder};
use earley_parsing_pkl::PklParseTok;
use earley_parsing_pkl::grammar::pkl_grammar_v4;
use earley_parsing_pkl::lex::archive::lex_v3_multiline_strings;
use earley_parsing_pkl::splitting::apply_kind_splitting;
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Debug)]
enum CliError {
    Io { what: &'static str, err: io::Error },
    InvalidArg { msg: String },
    UnsupportedMode { lang: Lang, mode: ParseMode },
    JsonGrammar { msg: String },
    PklGrammar { msg: String },
    PklLex { msg: String },
    TextParse { msg: String },
    Cst { msg: String },
    ForestMissing,
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { what, err } => write!(f, "{what}: {err}"),
            Self::InvalidArg { msg } => write!(f, "{msg}"),
            Self::UnsupportedMode { lang, mode } => write!(
                f,
                "unsupported mode {mode:?} for language {lang:?} (try a different --mode)"
            ),
            Self::JsonGrammar { msg } => write!(f, "JSON grammar build error: {msg}"),
            Self::PklGrammar { msg } => write!(f, "Pkl grammar build error: {msg}"),
            Self::PklLex { msg } => write!(f, "Pkl lex error: {msg}"),
            Self::TextParse { msg } => write!(f, "text-mode parse error: {msg}"),
            Self::Cst { msg } => write!(f, "CST extraction error: {msg}"),
            Self::ForestMissing => {
                write!(f, "parse forest unavailable (rerun with forest enabled)")
            }
        }
    }
}

#[derive(ClapParser, Debug)]
#[command(name = "earley-parsing-cli")]
#[command(about = "Parse and debug grammars using earley-parsing", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Parse an input file or stdin.
    Parse(ParseArgs),
}

#[derive(Args, Debug)]
struct ParseArgs {
    /// Language frontend to use.
    #[arg(long, value_enum)]
    lang: Lang,

    /// Parsing mode (token stream vs text-mode local lexing).
    #[arg(long, value_enum, default_value_t = ParseMode::Tokens)]
    mode: ParseMode,

    /// Input path, or '-' for stdin.
    input: String,

    /// Print a reconstructed parse trace (requires building with `--features events`).
    #[arg(long)]
    trace: bool,

    /// Write CST Mermaid output (requires forest).
    #[arg(long, value_name = "PATH")]
    out_cst_mermaid: Option<PathBuf>,

    /// Write packed SPPF Mermaid output (requires forest).
    #[arg(long, value_name = "PATH")]
    out_packed_mermaid: Option<PathBuf>,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum Lang {
    Json,
    Pkl,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum ParseMode {
    Tokens,
    Text,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, CliError> {
    match cli.command {
        Command::Parse(args) => cmd_parse(&args),
    }
}

fn cmd_parse(args: &ParseArgs) -> Result<ExitCode, CliError> {
    let input = read_input(&args.input)?;

    let need_forest = args.out_cst_mermaid.is_some() || args.out_packed_mermaid.is_some();

    #[cfg(feature = "events")]
    let trace_enabled = args.trace;
    #[cfg(not(feature = "events"))]
    let trace_enabled = false;

    if args.trace && !trace_enabled {
        eprintln!("note: --trace requires building with `--features events`");
    }

    match args.lang {
        Lang::Json => parse_json(&input, args, need_forest, trace_enabled),
        Lang::Pkl => parse_pkl(&input, args, need_forest, trace_enabled),
    }
}

fn parse_json(
    input: &str,
    args: &ParseArgs,
    need_forest: bool,
    trace_enabled: bool,
) -> Result<ExitCode, CliError> {
    let grammar = json_grammar().map_err(|e| CliError::JsonGrammar { msg: e.to_string() })?;

    match args.mode {
        ParseMode::Tokens => {
            let parser = Parser::new(grammar);
            let tokens = json_lex(input);
            let options = parse_options(need_forest, trace_enabled);
            let result = parser.parse(&tokens, options);
            let source = TokenSpanSource::new(&tokens, input);
            emit_result_and_artifacts(&result, parser.grammar(), input, &source, args)
        }
        ParseMode::Text => {
            let kit = json_text_kit();
            let mut lang = TextLanguageKit::new(grammar, kit);

            let options = TextParseOptions {
                options: parse_options(need_forest, trace_enabled),
                ..TextParseOptions::default()
            };

            let result = lang
                .parse_text_unbounded(input, options)
                .map_err(|e| CliError::TextParse { msg: e.to_string() })?;
            emit_result_and_artifacts(&result, lang.grammar(), input, input, args)
        }
    }
}

fn parse_pkl(
    input: &str,
    args: &ParseArgs,
    need_forest: bool,
    trace_enabled: bool,
) -> Result<ExitCode, CliError> {
    if matches!(args.mode, ParseMode::Text) {
        return Err(CliError::UnsupportedMode {
            lang: Lang::Pkl,
            mode: ParseMode::Text,
        });
    }

    let mut full_tokens =
        lex_v3_multiline_strings(input).map_err(|e| CliError::PklLex { msg: e.to_string() })?;
    apply_kind_splitting(&mut full_tokens);

    let tokens: Vec<LexToken<PklParseTok>> = full_tokens
        .into_iter()
        .map(|t| LexToken::new_without_lexeme(t.parse_kind, t.span))
        .collect();

    let grammar = pkl_grammar_v4().map_err(|e| CliError::PklGrammar { msg: e.to_string() })?;
    let parser = Parser::new(grammar);
    let options = parse_options(need_forest, trace_enabled);
    let result = parser.parse(&tokens, options);
    let source = TokenSpanSource::new(&tokens, input);
    emit_result_and_artifacts(&result, parser.grammar(), input, &source, args)
}

fn emit_result_and_artifacts<Tok, Source>(
    result: &ParseResult<Tok>,
    grammar: &earley_parsing_core::grammar::Grammar<Tok>,
    _input: &str,
    source: &Source,
    args: &ParseArgs,
) -> Result<ExitCode, CliError>
where
    Tok: earley_parsing_core::TokenKind,
    Source: earley_parsing_core::cst::TerminalSource<Tok> + ?Sized,
{
    println!("accepted: {}", result.accepted);
    if let Some(err) = &result.error {
        println!("error: {err}");
    }

    if args.trace {
        print_trace(result);
    }

    if !result.accepted {
        if args.out_cst_mermaid.is_some() || args.out_packed_mermaid.is_some() {
            eprintln!("note: not writing visualizations because the input was rejected");
        }
        return Ok(ExitCode::FAILURE);
    }

    if let Some(path) = &args.out_cst_mermaid {
        write_cst_mermaid(path, result, grammar, source)?;
    }
    if let Some(path) = &args.out_packed_mermaid {
        write_packed_mermaid(path, result.forest.as_ref(), grammar, result.parsed_span)?;
    }

    Ok(ExitCode::SUCCESS)
}

fn write_cst_mermaid<Tok, Source>(
    path: &Path,
    result: &ParseResult<Tok>,
    grammar: &earley_parsing_core::grammar::Grammar<Tok>,
    source: &Source,
) -> Result<(), CliError>
where
    Tok: earley_parsing_core::TokenKind,
    Source: earley_parsing_core::cst::TerminalSource<Tok> + ?Sized,
{
    let cst = result
        .cst(
            grammar,
            source,
            CstOptions {
                include_epsilons: true,
                include_internal: false,
            },
        )
        .map_err(|e| CliError::Cst { msg: e.to_string() })?;
    let mermaid = cst.to_mermaid_opts(
        grammar,
        CstVizOpts {
            show_hidden: false,
            show_epsilons: true,
            show_lexemes: true,
        },
    );
    write_text_file(path, &mermaid)
}

fn write_packed_mermaid<Tok>(
    path: &Path,
    forest: Option<&ParseForest<Tok>>,
    grammar: &earley_parsing_core::grammar::Grammar<Tok>,
    parsed_span: earley_parsing_core::Span,
) -> Result<(), CliError>
where
    Tok: earley_parsing_core::TokenKind,
{
    let forest = forest.ok_or(CliError::ForestMissing)?;
    let root = forest
        .root_span(Symbol::N(grammar.start), parsed_span)
        .ok_or_else(|| CliError::InvalidArg {
            msg: "no SPPF root found (input rejected?)".to_string(),
        })?;

    let mermaid = forest.to_packed_mermaid(root, grammar);
    write_text_file(path, &mermaid)
}

fn write_text_file(path: &Path, contents: &str) -> Result<(), CliError> {
    std::fs::write(path, contents).map_err(|err| CliError::Io {
        what: "failed to write file",
        err,
    })
}

fn read_input(path: &str) -> Result<String, CliError> {
    if path == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|err| CliError::Io {
                what: "failed to read stdin",
                err,
            })?;
        return Ok(buf);
    }

    std::fs::read_to_string(path).map_err(|err| CliError::Io {
        what: "failed to read input file",
        err,
    })
}

const fn parse_options(need_forest: bool, trace_enabled: bool) -> ParseOptions {
    #[cfg(not(feature = "events"))]
    let _ = trace_enabled;

    ParseOptions {
        return_forest: need_forest,
        compute_parse_count: false,
        return_chart: false,
        collect_stats: false,
        #[cfg(feature = "events")]
        capture_events: trace_enabled,
        #[cfg(feature = "events")]
        return_trace: trace_enabled,
    }
}

#[cfg(feature = "events")]
fn print_trace<Tok: earley_parsing_core::TokenKind>(result: &ParseResult<Tok>) {
    if let Some(trace) = &result.trace {
        println!("{}", trace.to_ascii());
    } else {
        println!("trace: unavailable (no trace captured)");
    }
}

#[cfg(not(feature = "events"))]
fn print_trace<Tok: earley_parsing_core::TokenKind>(_result: &ParseResult<Tok>) {}

fn json_text_kit() -> earley_parsing_helpers::local_lexing::TextLexerKit<JsonTok> {
    use earley_parsing_helpers::lex::json::{scan_literal, scan_number, scan_string};

    fn scan_json_string(bytes: &[u8], start: usize) -> Option<usize> {
        if bytes.get(start) != Some(&b'"') {
            return None;
        }
        scan_string(bytes, start).ok()
    }

    fn scan_json_number(bytes: &[u8], start: usize) -> Option<usize> {
        match bytes.get(start)? {
            b'-' | b'0'..=b'9' => scan_number(bytes, start).ok(),
            _ => None,
        }
    }

    fn scan_json_true(bytes: &[u8], start: usize) -> Option<usize> {
        scan_literal(bytes, start, b"true")
    }

    fn scan_json_false(bytes: &[u8], start: usize) -> Option<usize> {
        scan_literal(bytes, start, b"false")
    }

    fn scan_json_null(bytes: &[u8], start: usize) -> Option<usize> {
        scan_literal(bytes, start, b"null")
    }

    TextLexerKitBuilder::new()
        .whitespace_trivia(JsonTok::Whitespace)
        .lexer(|b| {
            b.single_bytes([
                (JsonTok::LBrace, b'{'),
                (JsonTok::RBrace, b'}'),
                (JsonTok::LBracket, b'['),
                (JsonTok::RBracket, b']'),
                (JsonTok::Comma, b','),
                (JsonTok::Colon, b':'),
            ])
            .scanner_bytes_option(JsonTok::String, scan_json_string)
            .scanner_bytes_option(JsonTok::Number, scan_json_number)
            .scanner_bytes_option(JsonTok::True, scan_json_true)
            .scanner_bytes_option(JsonTok::False, scan_json_false)
            .scanner_bytes_option(JsonTok::Null, scan_json_null)
        })
        .build()
}
