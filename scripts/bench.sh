#!/usr/bin/env bash

# Run benchmarks for the earley-parsing project
# Usage: ./scripts/bench.sh [benchmark-args...]
#
# Examples:
#   ./scripts/bench.sh                                    # Run all benchmarks
#   ./scripts/bench.sh -- --sample-size 5                # Override Criterion args
#   ./scripts/bench.sh simple_terminal                    # Run specific benchmark
#   ./scripts/bench.sh left_recursive                     # Run benchmark group
#
# Opt-in slow benchmark cases:
#   EARLEY_BENCH_TRAVERSAL_AMBIG_MAX_OPS=16 \
#     ./scripts/bench.sh traversal_ambiguous_scaling
#   EARLEY_BENCH_TREE_TO_TREE_MAX_OPS=256 \
#     ./scripts/bench.sh tree_to_tree_scaling

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(dirname "$SCRIPT_DIR")"
pushd "$ROOT_DIR" > /dev/null
trap 'popd > /dev/null' EXIT

echo "Running benchmarks for earley-parsing-core..."

# Default to a small sample size for fast local iteration, but allow callers to
# override by passing their own `--sample-size` (after `--`).
has_delim=false
has_sample_size=false
for arg in "$@"; do
    if [[ "$arg" == "--" ]]; then
        has_delim=true
    fi
    if [[ "$arg" == "--sample-size" ]]; then
        has_sample_size=true
    fi
done

extra_args=()
if [[ "$has_sample_size" == "false" ]]; then
    if [[ "$has_delim" == "true" ]]; then
        extra_args=(--sample-size 10)
    else
        extra_args=(-- --sample-size 10)
    fi
fi

exec cargo bench --all-features -p earley-parsing-core --bench benchmarks "$@" "${extra_args[@]}"
