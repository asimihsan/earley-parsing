# Using bounded Earley with a text grammar

Prepare the grammar once and reuse its `PreparedTextLanguage`. Give
`BoundedTokenLatticeBuilder` canonical edges in ascending
`(start, end, terminal)` order. Using UTF-8 byte offsets keeps the lattice
compatible with source diagnostics. Regular lexemes can span several bytes,
and ambiguous terminals can supply several edges from the same offset.
The JSON integration demonstrates padding lattice edges across skipped
trivia while retaining original lexeme spans for diagnostics.

Build a `TextParseSession` with the prepared language, lattice and
`ParseCapProfile`. Call `resume` with a nonzero fuel slice until the session
yields an accepted or rejected recognition, a typed resource failure, or
cancellation. `RecognitionStrategy::StrictThenRecovery` shares the supplied
transition budget across both passes.

Strict recognition enables Leo by default. It compresses deterministic
final-symbol completions through sealed positions when each waiter starts
strictly earlier. Branching waiters, same-position dependencies and recovery
use ordinary completion. The grammar can still contain nullable productions,
ambiguous terminals and left recursion. Benchmark the grammar and input shapes
your application actually uses.

To compare ordinary completion on the same prepared language and lattice,
set `.leo(LeoMode::Disabled)` on the session builder. Compare acceptance,
recovery disposition and the multiset of derivation events. Candidate order
is deterministic within a configuration and can differ between modes.

For recognition, consume the recognition result directly. For uniqueness,
use `ForestClassificationSession` to count finite derivations up to two
without emitting semantic events. A candidate branch that revisits a chart
state on its active path is excluded. `ForestTraversalSession::first` selects
the first finite derivation and applies the output cap to that derivation.
Enumerate all eligible candidates with `ForestTraversalSession::new` when the
application needs alternatives. Callers can transfer owned event buffers from
the resulting derivations.

The chart keeps item lookups only for the current column and reached columns
awaiting processing. A column releases its lookup when its queue and nullable
completion work have drained. Historical completion links and
forest states can still be needed for later completion and tree extraction.
Chart and forest caps count admitted work across the session, including a
strict-to-recovery restart. Benchmark linear token streams and lattices that
fan out into many pending offsets, since the width of that frontier also
affects peak memory.

Report `transitions()`, `forest_nodes() + leo_links()` and
`packed_edges() + leo_completions()` separately. The combined node and
edge counts are the records covered by the forest caps. Recognition work and
selected-event output have their own limits.

Run the generated lattice and derivation properties, both right-recursion
scaling fixtures, and the real JSON lexer and grammar comparison.

```sh
cargo test --locked -p earley-parsing-core --test resumable_leo -- --nocapture
cargo test --locked -p earley-parsing-grammars --test json_resumable
```
