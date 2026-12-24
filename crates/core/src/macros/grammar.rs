// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Grammar DSL macros.

/// Declare grouped typed non-terminal handles with minimal boilerplate.
///
/// This macro is intentionally thin: it only expands to repeated
/// `builder.nt(...)` calls and local `let` bindings.
///
/// Usage (explicit names):
/// ```ignore
/// nt_handles!(builder;
///     expr => "Expr",
///     term => "Term",
/// );
/// // expands to:
/// // let expr = builder.nt("Expr")?;
/// // let term = builder.nt("Term")?;
/// ```
///
/// Usage (identifier labels, avoids quoted strings for `PascalCase` names):
/// ```ignore
/// nt_handles!(builder;
///     expr => Expr,
///     term => Term,
/// );
/// // expands to:
/// // let expr = builder.nt("Expr")?;
/// // let term = builder.nt("Term")?;
/// ```
///
/// Usage (identifier-derived names):
/// ```ignore
/// nt_handles!(builder; expr, term);
/// // expands to:
/// // let expr = builder.nt("expr")?;
/// // let term = builder.nt("term")?;
/// ```
///
/// Prefer raw `builder.nt(...)` when:
/// - a declaration requires non-standard control flow,
/// - helper usage would obscure intent for one-off declarations.
#[macro_export]
macro_rules! nt_handles {
    ($builder:ident; $($name:ident => $label:ident),+ $(,)?) => {
        $(let $name = $builder.nt(stringify!($label))?;)+
    };

    ($builder:ident; $($name:ident => $label:expr),+ $(,)?) => {
        $(let $name = $builder.nt($label)?;)+
    };

    ($builder:ident; $($name:ident),+ $(,)?) => {
        $(let $name = $builder.nt(stringify!($name))?;)+
    };

    ($builder:ident; ) => {
        compile_error!("nt_handles! requires at least one declaration");
    };

    ($($rest:tt)*) => {
        compile_error!(
            "nt_handles! syntax: nt_handles!(builder; handle => Name, ...) or nt_handles!(builder; handle => \"Name\", ...) or nt_handles!(builder; handle, ...);"
        );
    };
}

/// Declare grouped internal non-terminal handles.
///
/// This macro expands to repeated `builder.internal_nt(stringify!(...))` calls
/// and local `let` bindings.
///
/// ```ignore
/// internal_nts!(builder; expr_tail, maybe_sep);
/// // expands to:
/// // let expr_tail = builder.internal_nt("expr_tail");
/// // let maybe_sep = builder.internal_nt("maybe_sep");
/// ```
///
/// Prefer raw `builder.internal_nt(...)` when a non-standard internal name is
/// needed for diagnostics/readability.
#[macro_export]
macro_rules! internal_nts {
    ($builder:ident; $($name:ident),+ $(,)?) => {
        $(let $name = $builder.internal_nt(stringify!($name));)+
    };

    ($builder:ident; ) => {
        compile_error!("internal_nts! requires at least one declaration");
    };

    ($($rest:tt)*) => {
        compile_error!("internal_nts! syntax: internal_nts!(builder; handle, ...);");
    };
}

/// Wrap a token kind as a grammar terminal symbol.
///
/// This is thin sugar over `Symbol::T(...)` and intentionally does not change
/// semantics.
///
/// ```ignore
/// builder.rule(expr).rhs([t!(Tok::Id)]);
/// ```
///
/// Prefer raw `Symbol::T(...)` when it is clearer in one-off declarations.
#[macro_export]
macro_rules! t {
    ($term:expr) => {
        $crate::Symbol::T($term)
    };
}

/// Wrap a non-terminal handle as a grammar non-terminal symbol.
///
/// This is thin sugar over `Symbol::N(...)` and intentionally does not change
/// semantics.
///
/// ```ignore
/// builder.rule(start).rhs([n!(expr)]);
/// ```
///
/// Prefer raw `Symbol::N(...)` when it is clearer in one-off declarations.
#[macro_export]
macro_rules! n {
    ($nt:expr) => {
        $crate::Symbol::N($nt)
    };
}

/// Define one rule with a compact rhs/alt chain syntax.
///
/// This macro expands directly to `builder.rule(...).rhs(...).alt(...)` and is
/// intentionally thin.
///
/// ```ignore
/// rule_set!(builder, expr => [n!(term), n!(tail)]);
/// rule_set!(builder, tail => [t!(Tok::Plus), n!(term)] | []);
/// ```
///
/// Prefer raw builder chaining when:
/// - control flow around rule construction is non-trivial,
/// - explicit method chaining is more readable for a one-off rule.
#[macro_export]
macro_rules! rule_set {
    ($builder:ident, $lhs:expr => [$($first:expr),* $(,)?] $(| [$($rest:expr),* $(,)?])+ $(,)?) => {{
        let _ = $builder
            .rule($lhs)
            .rhs([$($first),*])
            $(.alt([$($rest),*]))+;
    }};

    ($builder:ident, $lhs:expr => [$($only:expr),* $(,)?] $(,)?) => {{
        let _ = $builder.rule($lhs).rhs([$($only),*]);
    }};

    ($builder:ident, $lhs:expr => ) => {
        compile_error!("rule_set! requires at least one RHS alternative");
    };

    ($($rest:tt)*) => {
        compile_error!(
            "rule_set! syntax: rule_set!(builder, lhs => [sym, ...] | [sym, ...]);"
        );
    };
}

/// Define grammar rules using a thin macro DSL that expands to `GrammarBuilder` calls.
///
/// # Example
/// ```rust
/// use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser, rules};
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { Id, Plus }
///
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let mut builder = GrammarBuilder::new("Expr").unwrap();
/// let expr = builder.start();
/// let term = builder.nt("Term").unwrap();
///
/// rules! { builder;
///     expr => expr (Tok::Plus) term | term ;
///     term => (Tok::Id) ;
/// }
///
/// let grammar = builder.build().unwrap();
/// let parser = Parser::new(grammar);
/// let result = parser.parse(&[Tok::Id], ParseOptions::default());
/// assert!(result.accepted);
/// ```
#[macro_export]
macro_rules! rules {
    ($builder:ident; $($toks:tt)*) => {
        $crate::rules!(@parse $builder; $($toks)*);
    };

    (@parse $builder:ident; ) => {};

    (@parse $builder:ident; $lhs:ident => $($rest:tt)*) => {
        $crate::rules!(@rhs $builder; $lhs; []; []; $($rest)*);
    };

    (@parse $builder:ident; $($rest:tt)+) => {
        compile_error!("rules! syntax: rules! { builder; Lhs => Sym ... | Sym ... ; }");
    };

    // ----- RHS state machine: alts[], current[] -----
    (@rhs $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; ; $($rest:tt)*) => {
        $crate::rules!(@emit $builder; $lhs; $($alts)* [ $($current)* ]);
        $crate::rules!(@parse $builder; $($rest)*);
    };

    (@rhs $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; | $($rest:tt)*) => {
        $crate::rules!(@rhs $builder; $lhs; [$($alts)* [ $($current)* ]]; []; $($rest)*);
    };

    (@rhs $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; t($term:path) $($rest:tt)*) => {
        $crate::rules!(
            @rhs $builder; $lhs;
            [$($alts)*];
            [$($current)* $crate::Symbol::T($term),];
            $($rest)*
        );
    };

    (@rhs $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; ) => {
        compile_error!("rules! missing ';' at end of rule");
    };

    (@rhs $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; $sym:tt $($rest:tt)*) => {
        $crate::rules!(@sym $builder; $lhs; [$($alts)*]; [$($current)*]; $sym; $($rest)*);
    };

    (@sym $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; ($term:path); $($rest:tt)*) => {
        $crate::rules!(
            @rhs $builder; $lhs;
            [$($alts)*];
            [$($current)* $crate::Symbol::T($term),];
            $($rest)*
        );
    };

    (@sym $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; $nt:ident; $($rest:tt)*) => {
        $crate::rules!(
            @rhs $builder; $lhs;
            [$($alts)*];
            [$($current)* $crate::Symbol::N($nt),];
            $($rest)*
        );
    };

    (@sym $builder:ident; $lhs:ident; [$($alts:tt)*]; [$($current:tt)*]; $unexpected:tt; $($rest:tt)*) => {
        compile_error!(concat!(
            "rules! expects nonterminal idents and terminals like (Tok::Plus) or t(Tok::Plus); got: ",
            stringify!($unexpected)
        ));
    };

    (@emit $builder:ident; $lhs:ident; [$($first:tt)*] $( [ $($rest:tt)* ] )* ) => {{
        let _ = $builder
            .rule($lhs)
            .rhs([ $($first)* ])
            $( .alt([ $($rest)* ]) )*;
    }};
}
