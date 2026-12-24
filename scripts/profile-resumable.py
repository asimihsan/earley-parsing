#!/usr/bin/env python3
# Copyright 2026 Asim Ihsan
# SPDX-License-Identifier: MPL-2.0

"""Capture CPU, allocation, and peak RSS evidence for the bounded parser."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def output(*command):
    return subprocess.check_output(command, text=True).strip()


def capture(path, *command):
    with path.open("w") as stdout, path.with_suffix(".stderr").open("w") as stderr:
        subprocess.run(
            ["timeout", "--kill-after=5s", "180s", *command],
            stdout=stdout,
            stderr=stderr,
            check=True,
        )


def workload_result(path):
    results = [
        json.loads(line)
        for line in path.read_text().splitlines()
        if line.startswith('{"workload":"resumable-long-rhs-v1",')
    ]
    if len(results) != 1:
        raise ValueError(f"expected one completed workload in {path}")
    return results[0]


def record_cpu(folder, binary, workload):
    profile = folder / "perf.data"
    stdout = folder / "cpu.stdout"
    capture(stdout, "perf", "record", "-F", "997", "--call-graph", "dwarf", "-o", profile, "--", *workload)
    counts = re.findall(r"\(([1-9][0-9]*) samples?\)", stdout.with_suffix(".stderr").read_text())
    if len(counts) != 1 or profile.stat().st_size == 0:
        raise ValueError("perf did not report a positive CPU sample count")

    sampled_binaries = output("perf", "buildid-list", "-i", profile, "--with-hits").splitlines()
    build_id = re.search(r"Build ID:\s*([a-f0-9]+)", output("readelf", "-n", binary))
    if build_id is None or not any(
        identity.split(maxsplit=1) == [build_id[1], str(binary)] for identity in sampled_binaries
    ):
        raise ValueError("perf samples do not match the workload binary build ID")
    (folder / "perf-build-ids.txt").write_text("\n".join(sampled_binaries) + "\n")

    stacks = folder / "cpu-stacks.txt"
    capture(stacks, "perf", "script", "-i", profile)
    if not any(str(binary) in line and "[unknown]" not in line for line in stacks.read_text().splitlines()):
        raise ValueError("perf did not resolve any sampled workload frames")
    return int(counts[0])


def record(root, binary, symbols, repetitions):
    folder = root / str(symbols)
    folder.mkdir()
    workload = (binary, str(symbols), str(repetitions))
    samples = record_cpu(folder, binary, workload)

    capture(folder / "heap.stdout", "heaptrack", "-o", folder / "heaptrack", *workload)
    traces = [path for path in folder.glob("heaptrack*") if path.suffix in {".gz", ".zst"}]
    if len(traces) != 1 or traces[0].stat().st_size == 0:
        raise ValueError("expected one nonempty Heaptrack trace")
    summary = folder / "heap-summary.txt"
    capture(summary, "heaptrack_print", "-f", traces[0])
    allocations = re.search(r"calls to allocation functions:\s*([1-9][0-9]*)", summary.read_text())
    if allocations is None:
        raise ValueError("Heaptrack did not report allocations")

    time_file = folder / "time.tsv"
    capture(folder / "rss.stdout", "/usr/bin/time", "-f", r"%M\t%U\t%S\t%e", "-o", time_file, *workload)
    rss_kib, user, system, elapsed = time_file.read_text().split()
    results = [workload_result(folder / name) for name in ("cpu.stdout", "heap.stdout", "rss.stdout")]
    if any(result != results[0] for result in results[1:]) or int(rss_kib) <= 0:
        raise ValueError("profiled workload disagreed with the unprofiled workload or has no RSS")
    expected = {
        "symbols": symbols,
        "repetitions": repetitions,
        "source_sha256": hashlib.sha256(b"a" * symbols).hexdigest(),
    }
    if any(results[0][key] != value for key, value in expected.items()):
        raise ValueError("completed workload does not match its requested fixture")
    return {
        **results[0],
        "cpu_samples": samples,
        "heap_allocation_calls": int(allocations[1]),
        "peak_rss_kib": int(rss_kib),
        "user_seconds": float(user),
        "system_seconds": float(system),
        "elapsed_seconds": float(elapsed),
    }


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def record_criterion(root):
    results = root / "criterion"
    capture(
        root / "criterion.stdout", "env", f"CRITERION_HOME={results}",
        "CARGO_PROFILE_BENCH_DEBUG=1", "CARGO_PROFILE_BENCH_STRIP=none",
        "cargo", "bench", "--locked", "-p", "earley-parsing-core", "--bench", "resumable",
        "--", "--warm-up-time", "0.5", "--measurement-time", "1", "--sample-size", "10", "--noplot",
    )
    medians = {}
    for size in (48, 192):
        estimates = results / "resumable-long-rhs" / str(size) / "new" / "estimates.json"
        median = json.loads(estimates.read_text())["median"]["point_estimate"]
        if not median > 0:
            raise ValueError(f"Criterion did not produce a positive estimate for {size} symbols")
        medians[size] = median
    return medians


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--repetitions", type=int, default=20_000)
    args = parser.parse_args()
    if not 1 <= args.repetitions <= 20000:
        parser.error("repetitions must be between 1 and 20000")
    revision = output("git", "rev-parse", "HEAD")
    dirty = bool(output("git", "status", "--porcelain"))
    run_id = os.environ.get("GITHUB_RUN_ID")
    run_attempt = os.environ.get("GITHUB_RUN_ATTEMPT")
    if "GITHUB_SHA" in os.environ and (
        os.environ["GITHUB_SHA"] != revision or dirty or not run_id or not run_attempt
    ):
        raise ValueError("profiling requires a clean checkout at the workflow SHA and run attempt")
    root = args.directory.resolve()
    root.mkdir(parents=True, exist_ok=False)
    tools = {
        "rustc": output("rustc", "-Vv"),
        "perf": output("perf", "version"),
        "heaptrack": output("heaptrack", "--version"),
        "time": output("/usr/bin/time", "--version"),
    }
    subprocess.run(["perf", "stat", "-e", "task-clock", "--", "true"], check=True)
    build = subprocess.check_output(
        ["cargo", "build", "--locked", "--release", "-p", "earley-parsing-core", "--example", "profile_resumable",
         "--message-format=json-render-diagnostics"],
        env={**os.environ, "CARGO_PROFILE_RELEASE_DEBUG": "1", "CARGO_PROFILE_RELEASE_STRIP": "none"},
        text=True,
    )
    binaries = [
        Path(message["executable"])
        for line in build.splitlines()
        if (message := json.loads(line)).get("reason") == "compiler-artifact"
        and message["target"]["name"] == "profile_resumable"
        and message["executable"]
    ]
    if len(binaries) != 1:
        raise ValueError("Cargo did not report one profiling executable")
    binary = binaries[0]
    rows = [record(root, binary, size, args.repetitions) for size in (48, 192)]
    medians = record_criterion(root)
    for row in rows:
        row["criterion_median_ns"] = medians[row["symbols"]]
    files = sorted(path for path in root.rglob("*") if path.is_file())
    if sum(path.stat().st_size for path in files) > 150 * 1024 * 1024:
        raise ValueError("profile evidence exceeded 150 MiB")
    manifest = {
        "revision": revision,
        "dirty": dirty,
        "run_id": run_id,
        "run_attempt": run_attempt,
        "machine": os.uname().machine,
        "binary_sha256": digest(binary),
        "tools": tools,
        "workloads": rows,
        "members": {
            str(path.relative_to(root)): {"bytes": path.stat().st_size, "sha256": digest(path)} for path in files
        },
    }
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(json.dumps(rows, indent=2))


if __name__ == "__main__":
    main()
