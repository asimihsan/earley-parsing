#!/usr/bin/env python3
"""Guard the production dependency boundary of ``earley-parsing-core``.

Cargo metadata is the authority here.  The check follows only normal edges
from the core package for each requested target, then ensures that the
``tracing`` package remains reachable while the complete transitive closure of
``tracing-subscriber`` is not.  This avoids brittle parsing of pretty-printed
``cargo tree`` output and catches a subscriber reintroduced through another
normal dependency as well as a direct edge.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from collections import deque
from dataclasses import dataclass
from pathlib import Path
from typing import Any

CORE_PACKAGE = "earley-parsing-core"
TRACING_PACKAGE = "tracing"
SUBSCRIBER_PACKAGE = "tracing-subscriber"


@dataclass(frozen=True)
class GraphCheck:
    target: str
    reachable: frozenset[str]
    subscriber_closure: frozenset[str]
    violations: tuple[str, ...]


def _package_names(metadata: dict[str, Any]) -> dict[str, str]:
    return {package["id"]: package["name"] for package in metadata["packages"]}


def _nodes(metadata: dict[str, Any]) -> dict[str, dict[str, Any]]:
    resolve = metadata.get("resolve")
    if resolve is None:
        raise ValueError("cargo metadata did not include a resolved graph")
    return {node["id"]: node for node in resolve["nodes"]}


def _edge_ids(node: dict[str, Any], *, normal_only: bool) -> tuple[str, ...]:
    ids: list[str] = []
    for dependency in node.get("deps", []):
        if normal_only and not any(
            dep_kind.get("kind") in (None, "normal")
            for dep_kind in dependency.get("dep_kinds", [])
        ):
            continue
        ids.append(dependency["pkg"])
    return tuple(ids)


def _reachable(
    roots: tuple[str, ...],
    nodes: dict[str, dict[str, Any]],
    *,
    normal_only: bool,
    blocked: frozenset[str] = frozenset(),
) -> frozenset[str]:
    seen: set[str] = set()
    queue = deque(roots)
    while queue:
        package_id = queue.popleft()
        if package_id in seen or package_id in blocked:
            continue
        seen.add(package_id)
        node = nodes.get(package_id)
        if node is not None:
            queue.extend(_edge_ids(node, normal_only=normal_only))
    return frozenset(seen)


def check_metadata(metadata: dict[str, Any], target: str) -> GraphCheck:
    """Check one Cargo metadata graph and return all boundary violations."""

    names = _package_names(metadata)
    nodes = _nodes(metadata)
    core_ids = tuple(package_id for package_id, name in names.items() if name == CORE_PACKAGE)
    if len(core_ids) != 1:
        raise ValueError(f"expected one {CORE_PACKAGE} package, found {len(core_ids)}")

    reachable = _reachable(core_ids, nodes, normal_only=True)
    subscriber_ids = tuple(
        package_id for package_id, name in names.items() if name == SUBSCRIBER_PACKAGE
    )
    subscriber_closure = _reachable(subscriber_ids, nodes, normal_only=False)
    normal_without_subscriber = _reachable(
        core_ids,
        nodes,
        normal_only=True,
        blocked=frozenset(subscriber_ids),
    )

    reachable_names = {names[package_id] for package_id in reachable if package_id in names}
    subscriber_graph_names = {
        names[package_id] for package_id in subscriber_closure if package_id in names
    }
    violations: list[str] = []
    if TRACING_PACKAGE not in reachable_names:
        violations.append(f"{TRACING_PACKAGE} is missing from the normal graph")
    leaked = sorted(
        names[package_id]
        for package_id in reachable & subscriber_closure - normal_without_subscriber
        if package_id in names
    )
    if leaked:
        violations.append(
            "tracing-subscriber graph leaked into the normal graph: " + ", ".join(leaked)
        )

    return GraphCheck(
        target=target,
        reachable=frozenset(reachable_names),
        subscriber_closure=frozenset(subscriber_graph_names),
        violations=tuple(violations),
    )


def _metadata(cargo: str, target: str, manifest_path: str | None) -> dict[str, Any]:
    command = [cargo, "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
    if manifest_path is not None:
        command.extend(["--manifest-path", manifest_path])
    result = subprocess.run(command, check=True, capture_output=True, text=True)
    return json.loads(result.stdout)


def _host_target(rustc: str) -> str:
    result = subprocess.run([rustc, "-vV"], check=True, capture_output=True, text=True)
    for line in result.stdout.splitlines():
        if line.startswith("host: "):
            return line.removeprefix("host: ")
    raise ValueError("rustc -vV did not report a host target")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo", default="cargo", help="Cargo executable")
    parser.add_argument("--rustc", default="rustc", help="rustc executable")
    parser.add_argument("--manifest-path", type=Path)
    parser.add_argument(
        "--target",
        action="append",
        dest="targets",
        help="target to inspect (may be repeated; defaults to host and WASM)",
    )
    args = parser.parse_args()
    targets = args.targets or [_host_target(args.rustc), "wasm32-unknown-unknown"]
    manifest_path = str(args.manifest_path) if args.manifest_path is not None else None

    for target in dict.fromkeys(targets):
        check = check_metadata(_metadata(args.cargo, target, manifest_path), target)
        if check.violations:
            for violation in check.violations:
                print(f"{target}: {violation}", file=sys.stderr)
            return 1
        print(f"{target}: core production dependency boundary is valid")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
