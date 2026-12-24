# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Breaking

- Replaced raw nonterminal IDs with the `NonTerm` newtype across the public API.
- Added `GrammarBuilder` and `Parser` as the happy-path API; direct `Earley::builder()` usage is no longer public.
- Renamed the `Token` trait to `TokenKind`, and introduced `LexToken`/`TokenLike` to separate token kinds from lexemes.
- Exposed parse-forest types via the new `forest` module (`ParseForest`, `Traversal`, `ParseCount`, etc.).
- `events` is now opt-in (not a default feature); `wasm` and `leptos-web` enable it explicitly.

### Added

- Initial project structure
- Core library functionality
- CLI interface

### Changed

### Deprecated

### Removed

### Fixed

### Security
