# Workspace Layout

This workspace uses a category-based layout to make consumption boundaries clear.

## Directory map

```text
crates/
  core/               # parser engine and shared core types
  helpers/            # reusable helper APIs built on core
  grammars/
    json/             # language crate: JSON/JSONC frontends
    pkl/              # language crate: Pkl frontend
  bindings/
    wasm/             # Rust crate exposing wasm bindings
apps/
  cli/                # runnable CLI that consumes crates/*
  leptos-web/         # runnable web app that consumes crates/*
```

## Intended consumers

- `crates/core`: foundational public API used by other crates and downstream users.
- `crates/helpers`: public helper APIs for language/frontend authors.
- `crates/grammars/*`: public language-facing crates that package grammar + lexing flows.
- `crates/bindings/*`: public platform binding crates.
- `apps/*`: runnable products for local use, demos, and integration workflows.

## Dependency direction rules

- `apps/*` may depend on `crates/*`.
- `crates/*` must not depend on `apps/*`.
- `crates/core` should remain low-level and avoid language/app-specific dependencies.
- `crates/grammars/*` may depend on `crates/core` and `crates/helpers`.
- Cross-grammar dependencies are discouraged unless there is a clear shared abstraction.

## Publish intent

- Application crates under `apps/*` set `publish = false`.
- Library/binding crates under `crates/*` remain publishable.
