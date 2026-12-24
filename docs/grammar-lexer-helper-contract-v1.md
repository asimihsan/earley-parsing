# Grammar and lexer helper contract

The helpers reduce recurring grammar and local-lexer setup while preserving
typed rule construction and direct builder access. The
[cookbook](grammar-lexer-helper-migration-cookbook-v1.md) shows how to combine
helper calls with the existing builders.

## Typed rule construction

1. Rule sites remain typed.
- Non-terminals in productions must still flow through typed `NonTerm` values.
- No helper may introduce string-based non-terminal references inside rule bodies.

2. Symbol construction remains static.
- Token symbols must type-check as token kinds.
- Non-terminal symbols must type-check as `NonTerm`.

3. Helpers are expansion-thin.
- Grammar helpers expand to existing `GrammarBuilder` calls (`rule`, `rhs`,
  `alt`, `opt`, `rep*`, etc.) without runtime interpretation of a custom DSL.

4. Escape hatch is always available.
- Any file may mix helper usage with direct builder method calls.
- No helper may require all-or-nothing migration.

## Helper index

Grammar macros are exported from the crate root. Lexer composition helpers are in the helpers crate.

| Helper | Module placement | Kind | Usage shape | Example signature |
|---|---|---|---|---|
| `nt_handles!` | `earley_parsing_core` | macro | grouped named/public NT declarations | `nt_handles!(builder; clause => Clause)` |
| `internal_nts!` | `earley_parsing_core` | macro | grouped internal NT declarations | `internal_nts!(builder; value, separator)` |
| `t!` | `earley_parsing_core` | macro | token symbol wrapper | `t!(QueryToken::Where)` |
| `n!` | `earley_parsing_core` | macro | non-terminal symbol wrapper | `n!(clause)` |
| `rule_set!` | `earley_parsing_core` | macro (thin) | concise alt-chain declaration | `rule_set!(builder, lhs => [a, b] \| [c] \| [d, e]);` |
| `trivia_profile_basic(...)` | `earley_parsing_helpers::local_lexing` | function | register canonical ws/newline/comment trivia | `trivia_profile_basic(kit, profile, trivia_terminals)` |
| `keyword_group(...)` | `earley_parsing_helpers::local_lexing` | function | compact keyword-ident cohort registration | `keyword_group(config_builder, ident_tok, keyword_iter)` |
| `operator_group(...)` | `earley_parsing_helpers::local_lexing` | function | compact operator-cohort registration | `operator_group(config_builder, operator_iter)` |

## Per-Helper Contract

### `nt_handles!`

Intended usage:
- Replace repeated `let x = builder.nt("X")?;` blocks with grouped declaration.
- Keep local typed bindings for downstream rule declarations.
- Allow both string labels and identifier labels for PascalCase names:
  - `nt_handles!(builder; expr => "Expr")`
  - `nt_handles!(builder; expr => Expr)`

Non-goals:
- Auto-generating struct types from macro input.
- Implicit rule generation.

### `internal_nts!`

Intended usage:
- Reduce repetitive `builder.internal_nt("...")` boilerplate.
- Keep internal names stable and discoverable.

Non-goals:
- Name mangling beyond deterministic identifier->string mapping.

### `t!` / `n!`

Intended usage:
- Replace repetitive `Symbol::T(...)` and `Symbol::N(...)`.
- Improve visual parsing of production alternatives.

Non-goals:
- Replacing `rules!` or introducing another terminal syntax format.

### `rule_set!` (thin)

Intended usage:
- Compactly declare common rhs/alt chains where raw builder chaining is noisy.
- Expand directly to `.rule(...).rhs(...).alt(...)`.

Non-goals:
- Runtime parsing of mini-language strings.
- Altering ambiguity semantics or rule ordering behavior.

### `trivia_profile_basic(...)`

Intended usage:
- One-call registration of canonical trivia scanners and trivia config for
  `Ws`, newline, line comment, and block comment families.

Non-goals:
- Replacing language-specific scanners.
- Forcing all lexers to share one trivia mode.

### `keyword_group(...)` and `operator_group(...)`

Intended usage:
- Reduce repeated cohort setup lines while preserving explicit call order.
- Keep priority choices explicit via existing `add_priority` / `add_priorities`.

Non-goals:
- Hiding precedence/priority policy.
- Auto-assigning priorities.

## Validation

The core crate's compile-fail fixtures cover missing nonterminal bindings,
incorrect token symbol types and malformed rule alternatives. The helper
integration tests cover cohort order, explicit priorities, logical newlines and
byte adjacency. The JSON and Pkl grammars exercise the same primitives in
complete parsers.

## Escape Hatch Policy

All helpers are optional convenience APIs.

Allowed at any call site:
- direct `builder.nt(...)`, `builder.internal_nt(...)`,
- direct `builder.rule(...).rhs(...).alt(...)`,
- direct `LexConfigBuilder` / `TextLexerKitBuilder` calls.

No helper may block direct API use or require exclusive ownership over grammar
or lexer definition style.
