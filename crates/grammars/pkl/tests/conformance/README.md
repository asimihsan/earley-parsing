# Pkl conformance corpus

This directory contains the manifest-driven Pkl conformance corpus. It is
separate from `tests/fixtures` while the legacy curated fixtures continue to
drive the existing focused lexer, parser, token-dump, and parse-dump tests.

## Manifest v1

- `manifest.json` is JSON schema version `1`.
- Scenario paths are relative to this directory.
- `artifact_scope.kind` is one of `entry`, `all-local`, or `files`.
- `network_policy` defaults to `deny` when omitted.
- Layer statuses are `pass`, `xfail`, or `skip`.
- Non-`pass` layer statuses must include a reason code:
  - `missing-token`
  - `missing-grammar`
  - `missing-ast`
  - `missing-eval`
  - `invalid-pkl`
  - `upstream-limitation`
  - `semantic-dispute`

Evaluation expectations are provenance-aware. Raw `pklr` output can be recorded
only as a candidate expectation; an evaluation layer cannot be marked `pass`
unless the manifest records promoted provenance and explicit promotion criteria.

## Legacy Fixture Transition

The existing `crates/grammars/pkl/tests/fixtures/*.pkl` files remain outside
this manifest for the first conformance-contract slice. They keep their current
role as small curated fixtures for established tests. Later import and upstream
golden work should either add equivalent manifest scenarios or document why a
legacy fixture remains a direct unit-test fixture only.
