// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::grammar::PklGrammarBuilderError;
use crate::grammar::expr::define_expr_v3;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::{Grammar, Symbol};

/// Build a minimal Pkl module grammar that reuses expression grammar v3.
///
/// This grammar exists to parse a small but cohesive “module file” shape:
/// - module header,
/// - a list of `ident = expr` assignments,
/// - where `expr` is the same as [`crate::pkl_grammar_expr_v3`].
///
/// Same-line constraints are enforced via parsing over [`PklParseTok`], using
/// token-kind splitting.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_v1() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("File")?;
    let file = builder.start();

    let module_decl = builder.nt("ModuleDecl")?;
    let qualified_ident = builder.nt("QualifiedIdent")?;
    let qualified_ident_tail = builder.nt("QualifiedIdentTail")?;

    let stmt_list = builder.nt("StmtList")?;
    let stmt = builder.nt("Stmt")?;
    let assign_stmt = builder.nt("AssignStmt")?;

    let expr = define_expr_v3(&mut builder)?;
    let atom = builder.nt("ExprAtom")?;

    let string_lit = builder.nt("StringLit")?;
    let string_body = builder.nt("StringBody")?;
    let string_piece = builder.nt("StringPiece")?;
    let string_interp = builder.nt("StringInterpolation")?;

    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(file)
        .rhs([Symbol::N(module_decl), Symbol::N(stmt_list), t(PklTok::Eof)]);

    builder
        .rule(module_decl)
        .rhs([t(PklTok::Module), Symbol::N(qualified_ident)]);

    builder
        .rule(qualified_ident)
        .rhs([t(PklTok::Identifier), Symbol::N(qualified_ident_tail)]);
    builder
        .rule(qualified_ident_tail)
        .rhs([
            t(PklTok::Dot),
            t(PklTok::Identifier),
            Symbol::N(qualified_ident_tail),
        ])
        .alt([]);

    builder
        .rule(stmt_list)
        .rhs([Symbol::N(stmt), Symbol::N(stmt_list)])
        .alt([]);
    builder.rule(stmt).rhs([Symbol::N(assign_stmt)]);
    builder
        .rule(assign_stmt)
        .rhs([t(PklTok::Identifier), t(PklTok::Assign), Symbol::N(expr)]);

    builder.rule(atom).alt([Symbol::N(string_lit)]);

    builder.rule(string_lit).rhs([
        t(PklTok::StringStart),
        Symbol::N(string_body),
        t(PklTok::StringEnd),
    ]);
    builder
        .rule(string_body)
        .rhs([Symbol::N(string_piece), Symbol::N(string_body)])
        .alt([]);
    builder
        .rule(string_piece)
        .rhs([t(PklTok::StringPart)])
        .alt([t(PklTok::StringEscapeNewline)])
        .alt([t(PklTok::StringEscapeTab)])
        .alt([t(PklTok::StringEscapeReturn)])
        .alt([t(PklTok::StringEscapeQuote)])
        .alt([t(PklTok::StringEscapeBackslash)])
        .alt([t(PklTok::StringEscapeUnicode)])
        .alt([Symbol::N(string_interp)]);

    builder.rule(string_interp).rhs([
        t(PklTok::InterpolationStart),
        Symbol::N(expr),
        t(PklTok::RParen),
    ]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    Ok(grammar)
}
