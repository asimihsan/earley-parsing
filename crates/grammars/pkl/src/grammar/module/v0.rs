// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::PklTok;
use crate::grammar::PklGrammarBuilderError;
use earley_parsing_core::grammar::{Grammar, Symbol};
use earley_parsing_core::{GrammarBuilder, NonTerm};

/// Build a minimal Pkl grammar sufficient for early fixtures.
///
/// This grammar is intentionally tiny and CST-focused:
/// - module header (`module` + qualified identifier),
/// - optional `import` + `amends` clauses,
/// - a statement list of simple assignments,
/// - and a minimal string literal structure compatible with our deterministic lexer.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_v0() -> Result<Grammar<PklTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("File")?;
    let file = builder.start();

    let module_decl = builder.nt("ModuleDecl")?;
    let qualified_ident = builder.nt("QualifiedIdent")?;
    let qualified_ident_tail = builder.nt("QualifiedIdentTail")?;

    let import_opt = builder.nt("ImportOpt")?;
    let import_decl = builder.nt("ImportDecl")?;
    let amends_opt = builder.nt("AmendsOpt")?;
    let amends_decl = builder.nt("AmendsDecl")?;

    let stmt_list = builder.nt("StmtList")?;
    let stmt = builder.nt("Stmt")?;
    let assign_stmt = builder.nt("AssignStmt")?;
    let expr = builder.nt("Expr")?;

    let string_lit = builder.nt("StringLit")?;
    let string_body = builder.nt("StringBody")?;
    let string_piece = builder.nt("StringPiece")?;

    let t = |tok| Symbol::T(tok);

    builder
        .rule(file)
        .rhs([Symbol::N(module_decl), Symbol::N(stmt_list), t(PklTok::Eof)]);

    builder.rule(module_decl).rhs([
        t(PklTok::Module),
        Symbol::N(qualified_ident),
        Symbol::N(import_opt),
        Symbol::N(amends_opt),
    ]);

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
        .rule(import_opt)
        .rhs([Symbol::N(import_decl)])
        .alt([]);
    builder
        .rule(import_decl)
        .rhs([t(PklTok::Import), Symbol::N(string_lit)]);

    builder
        .rule(amends_opt)
        .rhs([Symbol::N(amends_decl)])
        .alt([]);
    builder
        .rule(amends_decl)
        .rhs([t(PklTok::Amends), Symbol::N(string_lit)]);

    builder
        .rule(stmt_list)
        .rhs([Symbol::N(stmt), Symbol::N(stmt_list)])
        .alt([]);
    builder.rule(stmt).rhs([Symbol::N(assign_stmt)]);
    builder
        .rule(assign_stmt)
        .rhs([t(PklTok::Identifier), t(PklTok::Assign), Symbol::N(expr)]);

    builder
        .rule(expr)
        .rhs([t(PklTok::Identifier)])
        .alt([t(PklTok::Int)])
        .alt([Symbol::N(string_lit)]);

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
        .alt([t(PklTok::StringEscapeUnicode)]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    validate_v0_grammar(
        &grammar,
        file,
        module_decl,
        qualified_ident,
        stmt_list,
        string_lit,
    );
    Ok(grammar)
}

#[allow(clippy::missing_panics_doc)]
fn validate_v0_grammar(
    grammar: &Grammar<PklTok>,
    file: NonTerm,
    module_decl: NonTerm,
    qualified_ident: NonTerm,
    stmt_list: NonTerm,
    string_lit: NonTerm,
) {
    debug_assert_eq!(grammar.pretty_nt(file), "File");
    debug_assert_eq!(grammar.pretty_nt(module_decl), "ModuleDecl");
    debug_assert_eq!(grammar.pretty_nt(qualified_ident), "QualifiedIdent");
    debug_assert_eq!(grammar.pretty_nt(stmt_list), "StmtList");
    debug_assert_eq!(grammar.pretty_nt(string_lit), "StringLit");
}
