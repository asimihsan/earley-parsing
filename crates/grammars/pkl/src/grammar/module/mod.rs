// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Minimal Pkl module grammars used for fixture parsing + CST extraction.

mod decl;
mod headers;
mod imports;
mod members;
mod object_body;
mod v0;
mod v1;
mod v2;
mod v3;
mod v4;

use crate::grammar::PklGrammarBuilderError;
use crate::grammar::expr::{ExprFragments, define_expr_fragments_current};
use crate::{PklParseTok, PklTok};
use earley_parsing_core::grammar::{Grammar, Symbol};
use earley_parsing_core::{GrammarBuilder, NonTerm};

pub use v0::pkl_grammar_v0;
pub use v1::pkl_grammar_v1;
pub use v2::pkl_grammar_v2;
pub use v3::pkl_grammar_v3;
pub use v4::pkl_grammar_v4;

/// Shared nonterminals for the current module grammar.
#[derive(Debug, Clone, Copy)]
pub(super) struct ModuleFragments {
    pub module_decl: NonTerm,
    pub qualified_ident: NonTerm,
    pub qualified_ident_tail: NonTerm,
    pub import_opt: NonTerm,
    pub import_decl: NonTerm,
    pub amends_opt: NonTerm,
    pub amends_decl: NonTerm,
    pub stmt_list: NonTerm,
    pub stmt: NonTerm,
    pub assign_stmt: NonTerm,
    pub member_header_opt: NonTerm,
    pub member_header: NonTerm,
    pub object_body: NonTerm,
    pub object_member_list: NonTerm,
    pub object_member: NonTerm,
}

impl ModuleFragments {
    fn new(builder: &mut GrammarBuilder<PklParseTok>) -> Result<Self, PklGrammarBuilderError> {
        Ok(Self {
            module_decl: builder.nt("ModuleDecl")?,
            qualified_ident: builder.nt("QualifiedIdent")?,
            qualified_ident_tail: builder.nt("QualifiedIdentTail")?,
            import_opt: builder.nt("ImportOpt")?,
            import_decl: builder.nt("ImportDecl")?,
            amends_opt: builder.nt("AmendsOpt")?,
            amends_decl: builder.nt("AmendsDecl")?,
            stmt_list: builder.nt("StmtList")?,
            stmt: builder.nt("Stmt")?,
            assign_stmt: builder.nt("AssignStmt")?,
            member_header_opt: builder.nt("MemberHeaderOpt")?,
            member_header: builder.nt("MemberHeader")?,
            object_body: builder.nt("ObjectBody")?,
            object_member_list: builder.nt("ObjectMemberList")?,
            object_member: builder.nt("ObjectMember")?,
        })
    }
}

fn define_module_current(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<(ModuleFragments, ExprFragments), PklGrammarBuilderError> {
    let fragments = ModuleFragments::new(builder)?;
    let expr_fragments = define_expr_fragments_current(builder)?;

    decl::define_decl(builder, &fragments);
    imports::define_imports(builder, &fragments, &expr_fragments);
    headers::define_headers(builder, &fragments);
    object_body::define_object_body(builder, &fragments, &expr_fragments);
    members::define_members(builder, &fragments, &expr_fragments);

    Ok((fragments, expr_fragments))
}

/// Build the current Pkl module grammar using fragment modules.
///
/// # Errors
/// Returns an error if the grammar could not be constructed.
pub fn pkl_grammar_module_current() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("File")?;
    let file = builder.start();

    let (fragments, _) = define_module_current(&mut builder)?;
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder.rule(file).rhs([
        Symbol::N(fragments.module_decl),
        Symbol::N(fragments.stmt_list),
        t(PklTok::Eof),
    ]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    Ok(grammar)
}
