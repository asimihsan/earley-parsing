#!/usr/bin/env python3
"""Refuse project mise configuration that injects ``LIBRARY_PATH``.

Apple's selected developer directory owns the compiler, linker, and SDK as one
toolchain. A project-wide library search path can silently put another SDK's
text stubs in front of that selection. This checker rejects the shape at every
mise configuration scope instead of enumerating particular SDK paths.
"""

from __future__ import annotations

import argparse
import tomllib
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple

if TYPE_CHECKING:
    from collections.abc import Iterator, Sequence


class Assignment(NamedTuple):
    """One forbidden configuration key and its TOML path."""

    path: str


def load_document(path: Path) -> dict[str, object]:
    """Parse a TOML document from ``path``."""
    with path.open("rb") as handle:
        return tomllib.load(handle)


def _walk(value: object, path: tuple[str, ...] = ()) -> Iterator[tuple[str, object]]:
    """Yield every mapping key in a parsed TOML tree with its readable path."""
    if isinstance(value, dict):
        for key, child in value.items():
            if not isinstance(key, str):
                continue
            child_path = (*path, key)
            yield ".".join(child_path), child
            yield from _walk(child, child_path)
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from _walk(child, (*path[:-1], f"{path[-1]}[{index}]") if path else (f"[{index}]",))


def library_path_assignments(config: dict[str, object]) -> tuple[Assignment, ...]:
    """Return every ``LIBRARY_PATH`` key, regardless of mise scope or value form."""
    return tuple(
        Assignment(path)
        for path, _value in _walk(config)
        if path.rsplit(".", maxsplit=1)[-1] == "LIBRARY_PATH"
    )


def configuration_key_count(config: dict[str, object]) -> int:
    """Count traversed keys so a positive result reports its non-empty scope."""
    return sum(1 for _path, _value in _walk(config))


def main(argv: Sequence[str] | None = None) -> int:
    """Refuse every ``LIBRARY_PATH`` assignment in a mise configuration."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--config", type=Path, default=Path("mise.toml"))
    args = parser.parse_args(argv)
    config_path: Path = args.config
    if not config_path.is_file():
        parser.error(f"file does not exist: {config_path}")

    config = load_document(config_path)
    assignments = library_path_assignments(config)
    if assignments:
        print(f"{config_path}: LIBRARY_PATH is assigned by mise:")  # noqa: T201 - gate output
        for assignment in assignments:
            print(f"  {assignment.path}")  # noqa: T201 - gate output
        print(  # noqa: T201 - gate output
            "Select the Apple compiler, linker, and SDK as one toolchain; "
            "use narrow dependency linker flags instead."
        )
        return 1

    key_count = configuration_key_count(config)
    print(  # noqa: T201 - gate output
        f"{config_path}: no LIBRARY_PATH assignment across {key_count} configuration keys"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
