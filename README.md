# Earley Parsing

Earley Parsing is a Rust workspace for building grammars and parsing tokens
and text. It includes the core parser, lexer and lowering helpers, a
command-line tool, WebAssembly bindings, and a Leptos browser demo.

The workspace uses Rust 1.100.1 and the [Mozilla Public License 2.0](LICENSE).
Use commit-pinned Cargo Git dependencies to consume the crates.

## Quick start

Install [Rustup](https://rustup.rs/) and Git. Cargo uses the toolchain pinned
in `rust-toolchain.toml`.

```sh
git clone https://github.com/asimihsan/earley-parsing.git
cd earley-parsing
cargo build --locked -p earley-parsing-cli
cargo test --locked -p earley-parsing-core -p earley-parsing-helpers
```

[Mise](https://mise.jdx.dev/) provisions the additional tools for the
repository's development tasks. Run `mise install`, then use
`mise run rust-dev:check` for parser and CLI checks or `mise run rust-dev:full`
to include the browser application checks.

## Browser demo

Run the Leptos development server after installing the pinned Mise tools.

```sh
mise run leptos:dev
```

To build the static demo for hosting at the site root, run the following from a clean
Git checkout with the same toolchain. The revision identifies the corresponding
source in the demo footer.

```sh
revision=$(git rev-parse HEAD)
cd apps/leptos-web
EARLEY_SOURCE_REVISION="$revision" mise exec -- trunk build --release --locked
```

## Defining a grammar

Here is the new happy-path API using `GrammarBuilder` and `Parser`:

```rust
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
use earley_parsing_core::grammar::Symbol;
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Id,
    Plus,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

let mut builder = GrammarBuilder::new("Expr").unwrap();
let expr = builder.start();

builder
    .rule(expr)
    .rhs([Symbol::T(Tok::Id)])
    .alt([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(expr)]);

let grammar = builder.build().unwrap();

let parser = Parser::new(grammar);
let tokens = [Tok::Id, Tok::Plus, Tok::Id];
let result = parser.parse(&tokens, ParseOptions::default());

assert!(result.accepted);
```

### Grammar macro (optional)

You can also use the thin `rules!` macro to define productions:

```rust
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser, rules};
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Id,
    Plus,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

let mut builder = GrammarBuilder::new("Expr").unwrap();
let expr = builder.start();
let term = builder.nt("Term").unwrap();

rules! { builder;
    expr => expr (Tok::Plus) term | term ;
    term => (Tok::Id) ;
}

let grammar = builder.build().unwrap();
let parser = Parser::new(grammar);
let result = parser.parse(&[Tok::Id], ParseOptions::default());
assert!(result.accepted);
```

### Builder helpers (optional)

`GrammarBuilder` includes a few small helpers for common EBNF patterns:

- `opt(L, X)` emits `L -> ε | X`
- `rep0(L, X)` emits `L -> ε | L X`
- `rep1(L, X)` emits `L -> X | L X`
- `sep_by0(L, X, Sep)` emits `L -> ε | NonEmpty` and `NonEmpty -> X | NonEmpty Sep X`
- `sep_by1(L, X, Sep)` emits `L -> X | L Sep X`

Example: a comma-separated list of `id`:

```rust
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
use earley_parsing_core::grammar::Symbol;
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Id,
    Comma,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

let mut builder = GrammarBuilder::new("List").unwrap();
let list = builder.start();
let item = builder.nt("Item").unwrap();

builder.rule(item).rhs([Symbol::T(Tok::Id)]);
builder.sep_by0(list, item, &Tok::Comma);

let grammar = builder.build().unwrap();
let parser = Parser::new(grammar);
let result = parser.parse(&[Tok::Id, Tok::Comma, Tok::Id], ParseOptions::default());

assert!(result.accepted);
let leading_comma = parser.parse(&[Tok::Comma, Tok::Id], ParseOptions::default());
assert!(!leading_comma.accepted);
```

### Recognize-only (fast path)

Continue from the first example to test acceptance without building a parse
forest or counting parses.

```rust
let options = ParseOptions::builder()
    .return_forest(false)
    .compute_parse_count(false)
    .build();

let result = parser.parse(&tokens, options);
assert!(result.accepted);
```

### Text-mode local lexing (parse-driven lexing)

The core library also supports parsing **directly from `&str`** via a *local-lexing / parse-driven-lexing*
legacy unbounded callback mode (`Parser::parse_text_unbounded`). This interleaves
lexing and parsing; interactive bounded consumers should use `parser::resumable`:

- The parser only asks the lexer for terminals that are currently relevant (“demand-driven”).
- Lexical ambiguity is explicit and controlled by a **selector** (e.g. classic longest-match vs keep-all).
- **Cohorts** (conflict sets) keep “classic defaults” truthful for overlapping token families:
  - keywords vs identifiers (`if` vs `Ident`),
  - operators (`=`, `==`, `===`),
  - comment openers (`/`, `//`, `/*`).

Why cohorts matter: demand-driven lexing can otherwise change the accepted language. For example, if the
parser only demands `=` at a position, it could accidentally tokenize `==` as `=` `=` and accept inputs
that a classic longest-match lexer would reject.

**Recovery modes**

Text parsing defaults to **Strict**:
- no ε-length tokens,
- no error-tier terminals.

You can opt into **two-pass** recovery (`TextParseMode::RecoveryEnabled`):
- Pass A: Strict parse; if it accepts, return it.
- Pass B: only if Strict rejects, enable ε tokens + error-tier terminals to produce an explicit recovery
  artifact in the forest/CST.

**Runnable examples**

```bash
cargo run -p earley-parsing-core --example local_lexing_soft_keyword
cargo run -p earley-parsing-core --example local_lexing_operator_cohort
cargo run -p earley-parsing-core --example local_lexing_trivia_comment_cohort
cargo run -p earley-parsing-core --example local_lexing_recovery_two_pass
cargo run -p earley-parsing-core --example local_lexing_schrodinger_tokens
```

**Deterministic stats benchmarks**

Local-lexing benchmarks print deterministic counters (lex calls/candidates/admissions, active positions,
SPPF sizes) before Criterion timings:

```bash
./scripts/bench.sh local_lexing
```

### Extracting a CST (Concrete Syntax Tree)

Continue from the first example to build a forest and extract a deterministic
CST (alternative 0 when ambiguous).

```rust
use earley_parsing_core::cst::CstOptions;
let options = ParseOptions::builder()
    .return_forest(true)
    .compute_parse_count(false)
    .build();

let result = parser.parse(&tokens, options);
assert!(result.accepted);

let cst = result.cst(parser.grammar(), &tokens, CstOptions::default()).unwrap();
// Inspect `cst` (terminals include token-index spans; optional lexeme/span if provided).
```

### Handling parse errors

```rust
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
use earley_parsing_core::grammar::Symbol;
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok { A, B }

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

let mut builder = GrammarBuilder::new("S").unwrap();
let s = builder.start();
builder.rule(s).rhs([Symbol::T(Tok::A)]);
let grammar = builder.build().unwrap();

let parser = Parser::new(grammar);
let result = parser.parse(&[Tok::B], ParseOptions::default());

let error = result.error.expect("the parser should reject B");
assert_eq!(error.position, 0);
assert_eq!(error.unexpected, Some(Tok::B));
assert_eq!(error.expected(), &[Tok::A]);
```

### Available Commands

- `mise run rust-dev:check` - Fast checks without applying fixes
- `mise run rust-dev:full` - Full dev checks (includes leptos-web; clippy + doctests + snapshots)
- `mise run ci:fast` - Fast checks (fmt check, clippy-min, audit, shellcheck)
- `mise run ci:test` - Full test suite (nextest + doctests + snapshots)
- `mise run ci:coverage` - Coverage (`lcov.info` + HTML report)
- `mise run ci:bench` - Benchmarks
- `mise run ci:wasm` - WASM compile check (`wasm32-unknown-unknown`)

### Project Structure

```text
earley-parsing/
├── crates/
│   ├── core/               # earley-parsing-core
│   ├── helpers/            # earley-parsing-helpers
│   ├── grammars/
│   │   ├── json/           # earley-parsing-grammars
│   │   └── pkl/            # earley-parsing-pkl
│   └── bindings/
│       └── wasm/           # earley-parsing-wasm
├── apps/
│   ├── cli/                # earley-parsing-cli
│   └── leptos-web/         # leptos-web
├── scripts/                # Development scripts
└── mise.toml               # Task runner + tool configuration
```

See `docs/workspace-layout.md` for crate category boundaries and dependency direction rules.

See the [bounded parser adoption guide](docs/resumable-leo.md) for sparse
lattices, strict Leo, recovery, classification, and selected extraction.

### Profiling bounded parsing

The bounded parser's Criterion benchmark and native profiler share the same
workload. `mise run ci:test` runs the Criterion workload in test mode.
Run the full Criterion benchmark locally.

```sh
cargo bench --locked -p earley-parsing-core --bench resumable
```

For trusted grammars and token lattices, enable `fast-resumable-hash` to
use FxHash in the resumable recognition indexes. The standard hasher is
the resumable default for caller-controlled input. Cargo unifies features
across dependents, so only enable fast hashing in applications that trust
all inputs to their resumable parser. When enabled, `std-hash` takes
precedence over `fast-resumable-hash`.

```sh
cargo bench --locked -p earley-parsing-core --bench resumable --features fast-resumable-hash
```

On a Linux host with sampling enabled, perf, Heaptrack, GNU time, and `readelf`
installed, run the same profile capture locally:

```sh
mise run profile:resumable -- target/profile-evidence
```

Use a fresh output directory for each capture. The artifact contains CPU
samples and symbols, Heaptrack allocation traces, a separate unprofiled peak
RSS and timing measurement, and a checksummed manifest for both workload
sizes. Compare timings from the unprofiled runs with matching inputs and event
digests. The parser's transition counts in the manifest measure logical work.

## Contributing

See the [workspace layout](docs/workspace-layout.md) for crate boundaries before making a change.

### Development Workflow

1. Fork the repository
2. Create a feature branch: `git checkout -b feature/amazing-feature`
3. Make your changes
4. Run quality checks: `mise run ci:fast && mise run ci:test`
5. Commit your changes: `git commit -m 'Add amazing feature'`
6. Push to the branch: `git push origin feature/amazing-feature`
7. Open a Pull Request

## Slow builds?

On Mac:

- Run: `sudo spctl developer-mode enable-terminal`
- System Settings -> Privacy & Security -> Developer Tools
- Enable Terminal.app (and iTerm, VS Code, RustRover, etc. if they are what actually runs the build)
- Restart the terminal/IDE after toggling it.
- Run: `cargo clean && mise run rust-dev:full`

## License

This project is licensed under the Mozilla Public License 2.0 - see the [LICENSE](LICENSE) file for details.
