# Earley Parsing

Earley Parsing is a Rust toolkit for parsing context-free grammars with
support for left recursion and ambiguity. Use it to recognize input, extract
a syntax tree, or inspect several interpretations of the same tokens.

## Why use an Earley parser?

Consider `id + id * id`. A grammar without precedence rules allows both
`(id + id) * id` and `id + (id * id)`. The parser can represent both readings
in one shared forest, where common parts of the parses share structure. If
your language allows only one reading, encode its precedence in the grammar.

## Quick start

Clone this repository and install [Rustup](https://rustup.rs/). Run the
following from the checkout. Cargo selects the pinned toolchain.

```sh
printf '%s\n' '{"name":"Ada"}' |
  cargo run --locked -p earley-parsing-cli -- parse --lang json -
```

Look for `accepted: true`. Try `[1,]` to see a rejection and exit status 1.
The CLI includes JSON and Pkl reference grammars.

## Write a grammar in Rust

This grammar deliberately leaves precedence open. It accepts the token
sequence and reports that there is more than one parse.

```rust
//! Two readings of one expression.
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::Symbol::{N, T};
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut grammar = GrammarBuilder::new("Expr")?;
    let expr = grammar.start();
    grammar.rule(expr)
        .rhs([T("id")])
        .alt([N(expr), T("+"), N(expr)])
        .alt([N(expr), T("*"), N(expr)]);

    let parser = Parser::new(grammar.build()?);
    let tokens = ["id", "+", "id", "*", "id"];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);
    assert_eq!(result.parse_count, Some(ParseCount::Many));
    Ok(())
}
```

Try it in the checkout by saving the snippet as
`crates/core/examples/ambiguity.rs` and running:

```sh
cargo run --locked -p earley-parsing-core --example ambiguity
```

To use the parser in another crate, pin `earley-parsing-core` to a Git
revision in your Cargo manifest. The [usage guide](docs/using-the-parser.md)
shows how to extract a tree, inspect diagnostics, and use lexical recovery.

## Explore the same input visually

The [browser demo](docs/using-the-parser.md#browser-demo) lets you select
**Arithmetic** or **Ambiguous Arithmetic**, enter `id + id * id` with spaces,
and select **Parse**. Choose **Next** when the ambiguous grammar offers
another tree. For bounded or resumable parsing in an application, see the
[adoption guide](docs/resumable-leo.md).

## Development

See the [workspace layout](docs/workspace-layout.md) and the [usage
guide](docs/using-the-parser.md) for the Rust, WebAssembly, and browser tools.

## License

[Mozilla Public License 2.0](LICENSE).
