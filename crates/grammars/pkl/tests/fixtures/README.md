# Pkl fixtures (curated)

These files are **small, hand-written Pkl inputs** used to validate the Pkl
frontend incrementally.

## Goals
- Keep fixtures **tiny and reviewable** (each should fit on a screen).
- Prefer fixtures that exercise *one idea at a time* (module header shape,
  operators, newline/semicolon presence).
- Avoid full language coverage early; interpolation, raw strings, and full
  same-line rules are deferred to later tasks.

## Location
- Inputs live in `crates/grammars/pkl/tests/fixtures/*.pkl`.

## Expected outputs (future tasks)
We check in small “golden” artifacts next to each input:
- `*.tokens` — upstream Java token dumps (ground truth; diff-friendly)
- `*.parse` — upstream Java parse tree dumps (ground truth; diff-friendly)
- `*.cst` / snapshot files for parse/CST output (future tasks; likely via `insta`)

To regenerate upstream token dumps:
- Run `mise install` once (installs Java/Gradle and pins the upstream checkout via a postinstall hook).
- For a single fixture:
  - `mise run pkl:upstream:token-dump -- path/to/input.pkl > path/to/output.tokens`
- For all fixtures:
  - `mise run pkl:upstream:refresh-token-dumps`

To regenerate upstream parse dumps:
- For a single fixture (module entrypoint):
  - `mise run pkl:upstream:parse-dump -- --entry module path/to/input.pkl > path/to/output.parse`
- For a single fixture (expr entrypoint):
  - `mise run pkl:upstream:parse-dump -- --entry expr path/to/input.pkl > path/to/output.parse`
