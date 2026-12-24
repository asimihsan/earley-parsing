# Grammar and lexer helper cookbook

## Purpose

This cookbook gives concrete migration patterns for adopting helper macros and
lexing composition helpers without losing compile-time safety or traceability.

Use this together with the contract in
`docs/grammar-lexer-helper-contract-v1.md`:
- contract doc answers "what is allowed and why",
- this cookbook answers "how to apply it in real files".

## Migration Principles

1. Migrate one narrow slice at a time (one rule cluster or one lexer setup path).
2. Keep token priority/cohort policy explicit in code comments and call order.
3. Keep helper usage expansion-thin and easy to map to raw builder calls.
4. Preserve an escape hatch: mixing helper calls and raw builder calls is valid.

## Example 1: A query clause

This fragment accepts `where` followed by an identifier or an integer.
The parser's caller supplies the typed token enum and places the clause in the
larger grammar.

### Direct builder calls

```rust
let clause = builder.nt("Clause")?;
let value = builder.internal_nt("value");

builder
    .rule(clause)
    .rhs([Symbol::T(QueryToken::Where), Symbol::N(value)]);
builder
    .rule(value)
    .rhs([Symbol::T(QueryToken::Ident)])
    .alt([Symbol::T(QueryToken::Integer)]);
```

### Helper calls

```rust
nt_handles!(builder; clause => Clause);
internal_nts!(builder; value);

rule_set!(builder, clause => [t!(QueryToken::Where), n!(value)]);
rule_set!(builder, value => [t!(QueryToken::Ident)] | [t!(QueryToken::Integer)]);
```

Both versions declare the same typed handles and productions. Other clauses can
continue using direct builder calls.

## Example 2: JSON Grammar (Entry Rule + Named NTs)

Source file: `crates/grammars/json/src/json/grammar_builder.rs`

### Before

```rust
let value = builder.start();
let object = builder.nt("Object")?;
let pair = builder.nt("Pair")?;
let array = builder.nt("Array")?;

let t = |tok| Symbol::T(tok);

builder
    .rule(value)
    .rhs([Symbol::N(object)])
    .alt([Symbol::N(array)])
    .alt([t(JsonTok::String)])
    .alt([t(JsonTok::Number)])
    .alt([t(JsonTok::True)])
    .alt([t(JsonTok::False)])
    .alt([t(JsonTok::Null)]);
```

### After

```rust
let value = builder.start();
nt_handles!(builder;
    object => Object,
    pair => Pair,
    array => Array,
);

rule_set!(builder, value =>
    [n!(object)]
    | [n!(array)]
    | [t!(JsonTok::String)]
    | [t!(JsonTok::Number)]
    | [t!(JsonTok::True)]
    | [t!(JsonTok::False)]
    | [t!(JsonTok::Null)]
);
```

### Why this helps

- Identifier-label `nt_handles!` form avoids quoted-name clutter for PascalCase.
- `n!`/`t!` improves scanability of alternatives while preserving symbol typing.
- Migration is local and does not require changing helper-generated list builders.

## Example 3: Pkl Lexer (Keyword Cohort Setup)

Source file: `crates/grammars/pkl/src/lex/current.rs`

### Before

```rust
fn lex_ident_or_keyword(input: &str, start: usize, end: usize) -> Result<PklTok, LexCurrentError> {
    let ident_text = cursor::checked_slice(input, start, end, |start, end| {
        LexCurrentError::NonCharBoundarySpan { start, end }
    })?;

    let token = match ident_text {
        "module" => PklTok::Module,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        "as" => PklTok::As,
        _ => PklTok::Identifier,
    };

    Ok(token)
}
```

### After

```rust
fn lex_ident_or_keyword(input: &str, start: usize, end: usize) -> Result<PklTok, LexCurrentError> {
    let ident_text = cursor::checked_slice(input, start, end, |start, end| {
        LexCurrentError::NonCharBoundarySpan { start, end }
    })?;

    let token = keyword_lexeme_table()
        .iter()
        .find_map(|(lexeme, kind)| (*lexeme == ident_text).then_some(*kind))
        .unwrap_or(PklTok::Identifier);

    Ok(token)
}

fn keyword_lexeme_table() -> &'static [(&'static str, PklTok)] {
    static KEYWORD_LEXEMES: OnceLock<Vec<(&'static str, PklTok)>> = OnceLock::new();
    KEYWORD_LEXEMES
        .get_or_init(|| {
            keyword_ident_cohort(
                PklTok::Identifier,
                [PklTok::Module, PklTok::Import, PklTok::Amends, PklTok::As],
            )
            .into_iter()
            .skip(1)
            .filter_map(|kind| keyword_lexeme(kind).map(|lexeme| (lexeme, kind)))
            .collect()
        })
        .as_slice()
}

const fn keyword_lexeme(kind: PklTok) -> Option<&'static str> {
    match kind {
        PklTok::Module => Some("module"),
        PklTok::Import => Some("import"),
        PklTok::Amends => Some("amends"),
        PklTok::As => Some("as"),
        _ => None,
    }
}
```

### Why this helps

- Cohort policy now lives in one place and can be shared/reused.
- Lexeme mapping stays explicit (`keyword_lexeme`), so behavior remains obvious.
- Preserves deterministic behavior: known keywords map first, fallback is identifier.

## When Not To Use Helpers

Use raw APIs when helper usage would hide important behavior.

1. Highly irregular rule construction.
- If logic requires branching loops, conditional non-terminal allocation, or
  context-specific diagnostics, direct `GrammarBuilder` calls are clearer.

2. Single, trivial declarations with no repetition.
- For one-off declarations, introducing a helper call can add cognitive overhead.

3. Priority-sensitive lexer policy that is not a simple cohort.
- If ordering/priority is the key point, explicit `add_priority` and direct
  registration calls are often clearer than composing helper wrappers.

4. Debugging compile-fail macro behavior.
- When diagnosing macro errors, reduce to explicit builder code first, then
  re-introduce helpers after behavior is validated.

## Incremental Adoption Recipe

1. Pick one narrow callsite with obvious boilerplate.
2. Convert declarations/symbol wrappers first; keep rule order unchanged.
3. Add one focused regression test that exercises the migrated path.
4. Run the focused tests and `mise run rust-dev:check`.

## Validation Checklist For Future Migrations

- Grammar/lexer behavior remains unchanged for existing fixtures/parity tests.
- Helper form preserves compile-time checks (`NonTerm` typing, token typing).
- New code remains easy to map back to raw builder semantics.
- Contract expectations still hold:
  `docs/grammar-lexer-helper-contract-v1.md`.
