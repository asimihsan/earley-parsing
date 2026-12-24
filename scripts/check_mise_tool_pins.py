#!/usr/bin/env python3
"""Refuse floating mise tool specs and mise.toml/mise.lock version drift.

Under `locked = true` mise re-resolves a floating spec such as `latest` or
`prefix:3.14` against upstream and then demands a lockfile URL for whatever it
resolved. A floating spec therefore breaks every CI install the moment
upstream publishes a release newer than `mise.lock`, with no repository change
in between. This gate makes that state unconstructible: every `[tools]` entry
must name an exact version, and `mise.lock` must already record it.
"""

from __future__ import annotations

import argparse
import re
import tomllib
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple

if TYPE_CHECKING:
    from collections.abc import Sequence

# An exact version is a dotted numeric version, optionally qualified by a
# distribution prefix (`temurin-21.0.11+10.0.LTS`, `corretto-21.0.11.10.1`) --
# a JDK or Ruby distribution is named that way and is no less exact for it.
# Nothing here admits a selector mise would re-resolve: `prefix:` and `ref:`
# carry a colon, ranges carry `^`/`~`/`>`, and a wildcard carries `*` or a
# trailing `.x`. A partial version such as `3.14` matches this pattern but is
# still floating; the lockfile comparison below is what refuses it, because a
# lockfile only ever records a fully resolved version.
EXACT_VERSION = re.compile(r"(?:[A-Za-z][0-9A-Za-z]*-)?\d+(?:\.\d+)*(?:[-+][0-9A-Za-z][0-9A-Za-z.+-]*)?")


class Refusal(NamedTuple):
    """One tool declaration that violates the exact-pin contract."""

    tool: str
    reason: str


def load_document(path: Path) -> dict[str, object]:
    """Parse a TOML document.

    Args:
        path: File to read.

    Returns:
        The parsed top-level table.
    """
    with path.open("rb") as handle:
        return tomllib.load(handle)


def declared_specs(config: dict[str, object]) -> list[tuple[str, str | None]]:
    """Return tool and version pairs, including each pin of a multi-version tool."""
    tools = config.get("tools")
    if not isinstance(tools, dict):
        return []

    specs: list[tuple[str, str | None]] = []
    for name, declaration in tools.items():
        if not isinstance(name, str):
            continue
        variants = declaration if isinstance(declaration, list) and declaration else [declaration]
        for variant in variants:
            version = variant.get("version") if isinstance(variant, dict) else variant
            specs.append((name, version if isinstance(version, str) else None))
    return sorted(specs, key=lambda spec: spec[0])


def locked_versions(lock: dict[str, object]) -> dict[str, tuple[str, ...]]:
    """Return every `mise.lock` tool mapped to the versions it records.

    Args:
        lock: Parsed `mise.lock` document.

    Returns:
        Tool name to the tuple of versions the lockfile resolves for it.
    """
    tools = lock.get("tools")
    if not isinstance(tools, dict):
        return {}
    versions: dict[str, tuple[str, ...]] = {}
    for raw_name, raw_entries in tools.items():
        if not isinstance(raw_name, str) or not isinstance(raw_entries, list):
            continue
        recorded: list[str] = []
        for entry in raw_entries:
            if not isinstance(entry, dict):
                continue
            version = entry.get("version")
            if isinstance(version, str):
                recorded.append(version)
        versions[raw_name] = tuple(recorded)
    return versions


def refusals(config: dict[str, object], lock: dict[str, object]) -> tuple[Refusal, ...]:
    """Report every tool declaration that is floating or absent from the lock.

    Args:
        config: Parsed `mise.toml` document.
        lock: Parsed `mise.lock` document.

    Returns:
        One refusal per invalid declaration, grouped by tool name.
    """
    locked = locked_versions(lock)
    found: list[Refusal] = []
    for tool, spec in declared_specs(config):
        if spec is None:
            found.append(Refusal(tool, "declares no version"))
        elif EXACT_VERSION.fullmatch(spec) is None:
            reason = f"declares the floating spec {spec!r}; pin an exact version"
            found.append(Refusal(tool, reason))
        elif tool not in locked:
            found.append(Refusal(tool, f"is pinned to {spec} but the lockfile records no entry"))
        elif spec not in locked[tool]:
            recorded = ", ".join(locked[tool]) or "nothing"
            found.append(Refusal(tool, f"is pinned to {spec} but the lockfile records {recorded}"))
    return tuple(found)


def main(argv: Sequence[str] | None = None) -> int:
    """Refuse floating or drifting mise tool declarations.

    Args:
        argv: Command-line arguments, defaulting to `sys.argv[1:]`.

    Returns:
        Process exit status.
    """
    parser = argparse.ArgumentParser()
    parser.add_argument("--config", type=Path, default=Path("mise.toml"))
    parser.add_argument("--lock", type=Path, default=Path("mise.lock"))
    args = parser.parse_args(argv)
    config_path: Path = args.config
    lock_path: Path = args.lock
    for path in (config_path, lock_path):
        if not path.is_file():
            parser.error(f"file does not exist: {path}")

    found = refusals(load_document(config_path), load_document(lock_path))
    if not found:
        print(f"every {config_path} tool is pinned to a version {lock_path} records")  # noqa: T201 - gate output
        return 0

    print(f"floating or drifting mise tool declarations in {config_path}:")  # noqa: T201 - gate output
    for refusal in found:
        print(f"  {refusal.tool} {refusal.reason}")  # noqa: T201 - gate output
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
