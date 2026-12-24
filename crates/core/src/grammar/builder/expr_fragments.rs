// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Expression grammar fragment helpers.
//!
//! These helpers are intended to make expression grammars easier to build and
//! more consistent across languages, without introducing a new DSL.
//!
//! Design goals:
//! - Encode associativity (left vs right) in the grammar shape.
//! - Keep helper-generated operator/suffix symbols internal so CST output hides
//!   them by default (they appear as [`crate::cst::CstNode::Hidden`] nodes).
//! - Keep signatures flexible enough for token-stream and text-mode lexing.

use std::panic::Location;

use crate::TokenKind;
use crate::hasher::HashSet;

use super::super::{IntoRhs, NonTerm, Production, Symbol};
use super::GrammarBuilder;

/// Internal helper parts returned by [`GrammarBuilder::binop_left_assoc_parts`]
/// and [`GrammarBuilder::binop_right_assoc_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinOpParts {
    /// Helper-generated internal non-terminal representing the operator set.
    pub op: NonTerm,
}

/// Internal helper parts returned by [`GrammarBuilder::prefix_unary_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixUnaryParts {
    /// Helper-generated internal non-terminal representing the prefix operator set.
    pub op: NonTerm,
}

/// Internal helper parts returned by [`GrammarBuilder::postfix_chain_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostfixChainParts {
    /// Helper-generated internal non-terminal representing a postfix “suffix”.
    pub suffix: NonTerm,
}

/// Parts returned by [`ExprLadderBuilder::emit`].
///
/// This is primarily useful for tests and debugging; most users can ignore it.
#[derive(Debug, Clone)]
pub struct ExprLadderParts {
    /// The root non-terminal (outermost expression layer).
    pub root: NonTerm,
    /// The atom/primary non-terminal (innermost expression layer).
    pub atom: NonTerm,
    /// Internal helper non-terminals allocated by the ladder builder.
    ///
    /// These include:
    /// - unnamed intermediate layers (when you didn't name them),
    /// - internal operator-set non-terminals,
    /// - internal postfix-suffix wrapper non-terminals.
    ///
    /// These are hidden by default in CST output.
    pub internal: Vec<NonTerm>,
}

#[derive(Debug, Clone)]
enum ExprLadderLayer<T: TokenKind> {
    PostfixChain {
        name: Option<String>,
        suffix: Vec<Symbol<T>>,
    },
    PrefixUnary {
        name: Option<String>,
        ops: Vec<T>,
    },
    InfixLeft {
        name: Option<String>,
        ops: Vec<T>,
    },
    InfixRight {
        name: Option<String>,
        ops: Vec<T>,
    },
}

/// Builder for a classic expression “precedence ladder” grammar.
///
/// This is a thin ergonomic wrapper around the lower-level helpers in this
/// module (`binop_left_assoc`, `binop_right_assoc`, `prefix_unary`,
/// `postfix_chain`).
///
/// The ladder is defined in **tight → loose** order (inner → outer). For
/// example:
/// - postfix chains bind tighter than prefix unary,
/// - `*` binds tighter than `+`.
///
/// ## Example
/// ```rust
/// use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
/// use earley_parsing_core::TokenKind;
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok {
///     Num,
///     Plus,
///     Star,
/// }
///
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let mut builder = GrammarBuilder::new("Expr").unwrap();
/// let expr = builder.start();
/// let atom = builder.nt("Atom").unwrap();
/// builder.rule(atom).rhs([Symbol::T(Tok::Num)]);
///
/// builder
///     .expr_ladder(expr, atom)
///     .infix_left_named("Mul", [Tok::Star])
///     .infix_left([Tok::Plus])
///     .emit()
///     .unwrap();
///
/// let _grammar = builder.build().unwrap();
/// ```
#[derive(Debug)]
pub struct ExprLadderBuilder<'a, T: TokenKind> {
    builder: &'a mut GrammarBuilder<T>,
    root: NonTerm,
    atom: NonTerm,
    layers: Vec<ExprLadderLayer<T>>,
}

impl<T: TokenKind> ExprLadderBuilder<'_, T> {
    /// Add an unnamed postfix-chain layer (allocated as an internal non-terminal).
    #[must_use]
    pub fn postfix_chain<Suffix>(mut self, suffix: Suffix) -> Self
    where
        Suffix: IntoRhs<T>,
    {
        self.layers.push(ExprLadderLayer::PostfixChain {
            name: None,
            suffix: suffix.into_rhs(),
        });
        self
    }

    /// Add a named postfix-chain layer (allocated as a visible non-terminal).
    #[must_use]
    pub fn postfix_chain_named<Suffix>(mut self, name: impl Into<String>, suffix: Suffix) -> Self
    where
        Suffix: IntoRhs<T>,
    {
        self.layers.push(ExprLadderLayer::PostfixChain {
            name: Some(name.into()),
            suffix: suffix.into_rhs(),
        });
        self
    }

    /// Add an unnamed prefix-unary layer (allocated as an internal non-terminal).
    #[must_use]
    pub fn prefix_unary(mut self, ops: impl IntoIterator<Item = T>) -> Self {
        self.layers.push(ExprLadderLayer::PrefixUnary {
            name: None,
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Add a named prefix-unary layer (allocated as a visible non-terminal).
    #[must_use]
    pub fn prefix_unary_named(
        mut self,
        name: impl Into<String>,
        ops: impl IntoIterator<Item = T>,
    ) -> Self {
        self.layers.push(ExprLadderLayer::PrefixUnary {
            name: Some(name.into()),
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Add an unnamed left-associative infix layer (allocated as an internal non-terminal).
    #[must_use]
    pub fn infix_left(mut self, ops: impl IntoIterator<Item = T>) -> Self {
        self.layers.push(ExprLadderLayer::InfixLeft {
            name: None,
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Add a named left-associative infix layer (allocated as a visible non-terminal).
    #[must_use]
    pub fn infix_left_named(
        mut self,
        name: impl Into<String>,
        ops: impl IntoIterator<Item = T>,
    ) -> Self {
        self.layers.push(ExprLadderLayer::InfixLeft {
            name: Some(name.into()),
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Add an unnamed right-associative infix layer (allocated as an internal non-terminal).
    #[must_use]
    pub fn infix_right(mut self, ops: impl IntoIterator<Item = T>) -> Self {
        self.layers.push(ExprLadderLayer::InfixRight {
            name: None,
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Add a named right-associative infix layer (allocated as a visible non-terminal).
    #[must_use]
    pub fn infix_right_named(
        mut self,
        name: impl Into<String>,
        ops: impl IntoIterator<Item = T>,
    ) -> Self {
        self.layers.push(ExprLadderLayer::InfixRight {
            name: Some(name.into()),
            ops: ops.into_iter().collect(),
        });
        self
    }

    /// Emit the ladder grammar into the underlying [`GrammarBuilder`].
    ///
    /// # Errors
    /// Returns [`super::GrammarBuilderError`] if a named layer uses a reserved
    /// internal name (names starting with `$`).
    pub fn emit(self) -> Result<ExprLadderParts, super::GrammarBuilderError> {
        use crate::hasher::HashSet;

        let mut internal: HashSet<NonTerm> = HashSet::default();
        let layer_count = self.layers.len();

        // If no layers were specified, fall back to `Root -> Atom`.
        if layer_count == 0 {
            self.builder
                .productions
                .push(Production::new(self.root, [Symbol::N(self.atom)]));
            self.builder.production_sites.push(Location::caller());

            return Ok(ExprLadderParts {
                root: self.root,
                atom: self.atom,
                internal: Vec::new(),
            });
        }

        let root_name = self
            .builder
            .names
            .get(self.root.index())
            .cloned()
            .unwrap_or_else(|| "expr".to_string());

        let mut next = self.atom;
        for (idx, layer) in self.layers.into_iter().enumerate() {
            let is_last = idx + 1 == layer_count;

            let lhs = if is_last {
                self.root
            } else {
                match &layer {
                    ExprLadderLayer::PostfixChain { name, .. }
                    | ExprLadderLayer::PrefixUnary { name, .. }
                    | ExprLadderLayer::InfixLeft { name, .. }
                    | ExprLadderLayer::InfixRight { name, .. } => {
                        if let Some(name) = name {
                            self.builder.nt(name.clone())?
                        } else {
                            let nt = self.builder.internal_nt(&format!("expr_layer_{root_name}"));
                            internal.insert(nt);
                            nt
                        }
                    }
                }
            };

            match layer {
                ExprLadderLayer::PostfixChain { suffix, .. } => {
                    let parts = self.builder.postfix_chain_parts(lhs, next, suffix);
                    internal.insert(parts.suffix);
                }
                ExprLadderLayer::PrefixUnary { ops, .. } => {
                    let parts = self.builder.prefix_unary_parts(lhs, next, ops);
                    internal.insert(parts.op);
                }
                ExprLadderLayer::InfixLeft { ops, .. } => {
                    let parts = self.builder.binop_left_assoc_parts(lhs, next, ops);
                    internal.insert(parts.op);
                }
                ExprLadderLayer::InfixRight { ops, .. } => {
                    let parts = self.builder.binop_right_assoc_parts(lhs, next, ops);
                    internal.insert(parts.op);
                }
            }

            next = lhs;
        }

        Ok(ExprLadderParts {
            root: self.root,
            atom: self.atom,
            internal: internal.into_iter().collect(),
        })
    }
}

impl<T: TokenKind> GrammarBuilder<T> {
    #[track_caller]
    fn op_set(&mut self, hint: &str, ops: impl IntoIterator<Item = T>) -> NonTerm {
        let at = Location::caller();
        let op = self.internal_nt(hint);

        let mut seen: HashSet<T> = HashSet::default();
        for kind in ops {
            if !seen.insert(kind) {
                continue;
            }
            self.productions
                .push(Production::new(op, [Symbol::T(kind)]));
            self.production_sites.push(at);
        }

        op
    }

    /// Define a left-associative binary operator layer:
    /// - `Lhs -> Next`
    /// - `Lhs -> Lhs Op Next`
    ///
    /// This is the classic precedence-ladder shape for a left-associative level
    /// (e.g. `+`, `-`, `*`, `/`).
    ///
    /// The helper allocates an internal `Op` non-terminal for the operator set,
    /// which is hidden by default in CST output.
    #[track_caller]
    pub fn binop_left_assoc_parts<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> BinOpParts
    where
        Next: IntoRhs<T>,
    {
        let lhs_name = self.names.get(lhs.index()).map_or("expr", String::as_str);
        let op = self.op_set(&format!("binop_left_op_{lhs_name}"), ops);

        let at = Location::caller();
        let next = next.into_rhs();

        // Lhs -> Next
        self.productions.push(Production::new(lhs, next.clone()));
        self.production_sites.push(at);

        // Lhs -> Lhs Op Next
        let mut recursive = Vec::with_capacity(2 + next.len());
        recursive.push(Symbol::N(lhs));
        recursive.push(Symbol::N(op));
        recursive.extend(next.iter().cloned());
        self.productions.push(Production::new(lhs, recursive));
        self.production_sites.push(at);

        BinOpParts { op }
    }

    /// Convenience wrapper for [`GrammarBuilder::binop_left_assoc_parts`].
    #[track_caller]
    pub fn binop_left_assoc<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> &mut Self
    where
        Next: IntoRhs<T>,
    {
        let _parts = self.binop_left_assoc_parts(lhs, next, ops);
        self
    }

    /// Define a right-associative binary operator layer:
    /// - `Lhs -> Next`
    /// - `Lhs -> Next Op Lhs`
    ///
    /// This is the classic precedence-ladder shape for a right-associative level
    /// (e.g. exponentiation `^`).
    ///
    /// The helper allocates an internal `Op` non-terminal for the operator set,
    /// which is hidden by default in CST output.
    #[track_caller]
    pub fn binop_right_assoc_parts<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> BinOpParts
    where
        Next: IntoRhs<T>,
    {
        let lhs_name = self.names.get(lhs.index()).map_or("expr", String::as_str);
        let op = self.op_set(&format!("binop_right_op_{lhs_name}"), ops);

        let at = Location::caller();
        let next = next.into_rhs();

        // Lhs -> Next
        self.productions.push(Production::new(lhs, next.clone()));
        self.production_sites.push(at);

        // Lhs -> Next Op Lhs
        let mut recursive = Vec::with_capacity(next.len() + 2);
        recursive.extend(next.iter().cloned());
        recursive.push(Symbol::N(op));
        recursive.push(Symbol::N(lhs));
        self.productions.push(Production::new(lhs, recursive));
        self.production_sites.push(at);

        BinOpParts { op }
    }

    /// Convenience wrapper for [`GrammarBuilder::binop_right_assoc_parts`].
    #[track_caller]
    pub fn binop_right_assoc<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> &mut Self
    where
        Next: IntoRhs<T>,
    {
        let _parts = self.binop_right_assoc_parts(lhs, next, ops);
        self
    }

    /// Define a minimal prefix-unary layer:
    /// - `Lhs -> Next`
    /// - `Lhs -> Op Lhs`
    ///
    /// This allows repeated prefix operators (`!!x`, `- - x`, etc.) via right
    /// recursion.
    ///
    /// The helper allocates an internal `Op` non-terminal for the operator set,
    /// which is hidden by default in CST output.
    #[track_caller]
    pub fn prefix_unary_parts<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> PrefixUnaryParts
    where
        Next: IntoRhs<T>,
    {
        let lhs_name = self.names.get(lhs.index()).map_or("expr", String::as_str);
        let op = self.op_set(&format!("prefix_unary_op_{lhs_name}"), ops);

        let at = Location::caller();
        let next = next.into_rhs();

        // Lhs -> Next
        self.productions.push(Production::new(lhs, next));
        self.production_sites.push(at);

        // Lhs -> Op Lhs
        self.productions
            .push(Production::new(lhs, [Symbol::N(op), Symbol::N(lhs)]));
        self.production_sites.push(at);

        PrefixUnaryParts { op }
    }

    /// Convenience wrapper for [`GrammarBuilder::prefix_unary_parts`].
    #[track_caller]
    pub fn prefix_unary<Next>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        ops: impl IntoIterator<Item = T>,
    ) -> &mut Self
    where
        Next: IntoRhs<T>,
    {
        let _parts = self.prefix_unary_parts(lhs, next, ops);
        self
    }

    /// Define a minimal postfix chaining layer (zero-or-more suffixes):
    /// - `Lhs -> Next`
    /// - `Lhs -> Lhs Suffix`
    ///
    /// This is intended to model postfix chains like `primary(...)...` without
    /// prescribing what a “suffix” is (call, member access, subscript, etc.).
    ///
    /// The helper allocates an internal `Suffix` wrapper non-terminal that is
    /// hidden by default in CST output.
    #[track_caller]
    pub fn postfix_chain_parts<Next, Suffix>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        suffix: Suffix,
    ) -> PostfixChainParts
    where
        Next: IntoRhs<T>,
        Suffix: IntoRhs<T>,
    {
        let lhs_name = self.names.get(lhs.index()).map_or("expr", String::as_str);
        let suffix_nt = self.internal_nt(&format!("postfix_suffix_{lhs_name}"));

        let at = Location::caller();
        self.productions
            .push(Production::new(suffix_nt, suffix.into_rhs()));
        self.production_sites.push(at);

        let next = next.into_rhs();

        // Lhs -> Next
        self.productions.push(Production::new(lhs, next));
        self.production_sites.push(at);

        // Lhs -> Lhs Suffix
        self.productions
            .push(Production::new(lhs, [Symbol::N(lhs), Symbol::N(suffix_nt)]));
        self.production_sites.push(at);

        PostfixChainParts { suffix: suffix_nt }
    }

    /// Convenience wrapper for [`GrammarBuilder::postfix_chain_parts`].
    #[track_caller]
    pub fn postfix_chain<Next, Suffix>(
        &mut self,
        lhs: NonTerm,
        next: Next,
        suffix: Suffix,
    ) -> &mut Self
    where
        Next: IntoRhs<T>,
        Suffix: IntoRhs<T>,
    {
        let _parts = self.postfix_chain_parts(lhs, next, suffix);
        self
    }

    /// Start building an expression ladder rooted at `root`, with `atom` as the
    /// innermost layer.
    ///
    /// See [`ExprLadderBuilder`] for details.
    #[must_use]
    #[allow(clippy::missing_const_for_fn)]
    pub fn expr_ladder(&mut self, root: NonTerm, atom: NonTerm) -> ExprLadderBuilder<'_, T> {
        ExprLadderBuilder {
            builder: self,
            root,
            atom,
            layers: Vec::new(),
        }
    }
}
