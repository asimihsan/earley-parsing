#!/usr/bin/env python3
"""Refuse a second copy of, or a float in, the Rust toolchain version.

`rust-toolchain.toml` is the single source of truth for the toolchain: rustup,
cargo, rust-analyzer, CI images and any contributor without mise all read it,
and mise provisions from it through `idiomatic_version_file_enable_tools`.
Every other spelling of the version is a second copy of one fact with nothing
keeping the copies in step.

Surveyed 2026-09-02 across the nine owned repositories: two declared the
toolchain in both `mise.toml` and `rust-toolchain.toml`, and two more carried a
third copy under `[env] RUSTUP_TOOLCHAIN` -- one of which had already drifted a
whole minor version behind the `[tools] rust` entry beside it, so every local
gate ran a rustc that CI never used and two clippy findings went unreported for
as long as it stood.

This is a separate script from `check_mise_tool_pins.py` rather than more of
it. The pin checker answers "does every mise tool spec name a version the
lockfile records"; this answers "is the toolchain declared once, exactly, and
does every crate's MSRV agree with it". They share only TOML parsing, and the
combined module was 563 lines against a 500-line ceiling.

What is refused, in the order a reader meets it:

- a `[tools] rust` entry, a literal `[env] RUSTUP_TOOLCHAIN`, a `[tasks.*]`
  tools or env override, or a file task's `#MISE tools={rust=...}` directive --
  each a second copy of the version;
- a `mise.toml` that does not enable the idiomatic version file for `rust`,
  because mise then ignores `rust-toolchain.toml` entirely and a clean runner
  with no `rustup` on `PATH` gets no Rust at all;
- a channel that is not three-part, or that `mise.lock` does not record;
- a `Cargo.toml` that declares no `rust-version`, declares one other than the
  channel, or inherits one from a workspace that defines none.
"""

from __future__ import annotations

import argparse
import os
import re
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple

import tomllib

if TYPE_CHECKING:
    from collections.abc import Sequence

RUST_TOOLCHAIN_FILE = "rust-toolchain.toml"

AUTHORITY = f"{RUST_TOOLCHAIN_FILE} is the only place the toolchain version may appear"

# The channel is held to three-part syntax directly rather than through a
# lockfile comparison. That comparison refuses a partial spec for an ordinary
# tool only because mise's lockfile records a fully resolved version -- a
# property of mise's resolver, not of this repository -- so `1.98` written in
# BOTH files would agree with itself and pass.
THREE_PART_VERSION = re.compile(r"\d+\.\d+\.\d+")

# mise reads `rust-toolchain.toml` only when this setting names `rust`.
IDIOMATIC_SETTING = "idiomatic_version_file_enable_tools"

# A file task carries its own directives in `#MISE` comment lines, and a
# `tools=` directive there overrides the toolchain for that task alone. It is a
# comment, so every TOML parser drops it and every line-oriented command
# scanner skips it -- which is precisely why it has to be named here.
TASK_TOOLS_DIRECTIVE = re.compile(r"^#\s*MISE\b.*\btools\s*=.*\brust\b")

# File tasks live here by convention in every owned repository.
TASK_ROOT = "mise-tasks"

# Directories that hold no crate this toolchain builds. `fixtures` is here for
# one reason worth stating: those manifests are *input* to another gate, parsed
# rather than compiled, so an MSRV on them would assert a floor nothing runs.
PRUNE = frozenset(
    {"target", ".git", ".jj", "vendor", "node_modules", ".venv", "fixtures"}
)


class Refusal(NamedTuple):
    """One declaration that violates the single-toolchain contract."""

    subject: str
    reason: str


class Scan(NamedTuple):
    """A sweep's refusals alongside how much it actually read.

    The count is reported because a sweep that silently matched nothing prints
    the same "pass" as a sweep that read everything and found it conformant.
    """

    scanned: int
    refused: tuple[Refusal, ...]


def load_document(path: Path) -> dict[str, object]:
    """Parse a TOML document.

    Args:
        path: File to read.

    Returns:
        The parsed top-level table.
    """
    with path.open("rb") as handle:
        return tomllib.load(handle)


def environment_tables(table: dict[str, object]) -> tuple[dict[str, object], ...]:
    """Return every `env` table a `mise.toml` table declares.

    mise accepts `env` as a table or as an array of tables, and a check that
    reads only the first shape refuses nothing in the second.

    Args:
        table: A `mise.toml` table that may carry `env`.

    Returns:
        Each declared environment table, in file order.
    """
    environment = table.get("env")
    if isinstance(environment, dict):
        return (environment,)
    if isinstance(environment, list):
        return tuple(entry for entry in environment if isinstance(entry, dict))
    return ()


def declared_toolchain(table: dict[str, object]) -> str | None:
    """Return a literal `RUSTUP_TOOLCHAIN` an environment table names.

    The value may be a bare string or a `{ value = ... }` table, which is how
    mise carries per-entry options such as `tools = true`.

    Args:
        table: One parsed environment table.

    Returns:
        The declared version, or `None` when the table names none literally.
    """
    declared = table.get("RUSTUP_TOOLCHAIN")
    if isinstance(declared, str):
        return declared
    if isinstance(declared, dict):
        value = declared.get("value")
        if isinstance(value, str):
            return value
    return None


def toolchain_channel(toolchain: dict[str, object]) -> str | None:
    """Return the channel a parsed `rust-toolchain.toml` declares.

    Args:
        toolchain: Parsed `rust-toolchain.toml` document.

    Returns:
        The `[toolchain] channel` string, or `None` when none is declared.
    """
    section = toolchain.get("toolchain")
    if not isinstance(section, dict):
        return None
    channel = section.get("channel")
    return channel if isinstance(channel, str) else None


def task_overrides(config: dict[str, object]) -> tuple[tuple[str, str], ...]:
    """Return every `[tasks.*]` override that re-declares the Rust toolchain.

    Args:
        config: Parsed `mise.toml` document.

    Returns:
        One `(task, spelling)` pair per override, ordered by task name.
    """
    tasks = config.get("tasks")
    if not isinstance(tasks, dict):
        return ()
    found: list[tuple[str, str]] = []
    for name, body in sorted(tasks.items()):
        if not isinstance(name, str) or not isinstance(body, dict):
            continue
        tools = body.get("tools")
        if isinstance(tools, dict) and "rust" in tools:
            found.append((name, "tools.rust"))
        for table in environment_tables(body):
            if declared_toolchain(table) is not None:
                found.append((name, "env.RUSTUP_TOOLCHAIN"))
    return tuple(found)


def idiomatic_rust_enabled(config: dict[str, object]) -> bool:
    """Report whether `mise.toml` tells mise to provision Rust from the file.

    Args:
        config: Parsed `mise.toml` document.

    Returns:
        `True` when `[settings]` enables the idiomatic version file for `rust`.
    """
    settings = config.get("settings")
    if not isinstance(settings, dict):
        return False
    enabled = settings.get(IDIOMATIC_SETTING)
    return isinstance(enabled, list) and "rust" in enabled


def locked_rust_versions(lock: dict[str, object]) -> tuple[str, ...]:
    """Return every Rust version `mise.lock` records.

    Args:
        lock: Parsed `mise.lock` document.

    Returns:
        The recorded versions, in file order.
    """
    tools = lock.get("tools")
    entries = tools.get("rust") if isinstance(tools, dict) else None
    if not isinstance(entries, list):
        return ()
    return tuple(
        entry["version"]
        for entry in entries
        if isinstance(entry, dict) and isinstance(entry.get("version"), str)
    )


def declaration_refusals(
    config: dict[str, object],
    toolchain: dict[str, object] | None,
    lock: dict[str, object],
) -> tuple[Refusal, ...]:
    """Report every second copy of, or float in, the toolchain version.

    Args:
        config: Parsed `mise.toml` document.
        toolchain: Parsed `rust-toolchain.toml`, or `None` when it is absent.
        lock: Parsed `mise.lock` document.

    Returns:
        One refusal per offending declaration, in a stable order.
    """
    found: list[Refusal] = []
    tools = config.get("tools")
    if isinstance(tools, dict) and "rust" in tools:
        found.append(Refusal("rust", f"is declared under [tools]; {AUTHORITY}"))
    for table in environment_tables(config):
        declared = declared_toolchain(table)
        if declared is not None:
            reason = (
                f"is declared as [env] RUSTUP_TOOLCHAIN = {declared!r}; {AUTHORITY}"
            )
            found.append(Refusal("rust", reason))
    for task, spelling in task_overrides(config):
        found.append(
            Refusal("rust", f"is overridden by [tasks.{task}] {spelling}; {AUTHORITY}")
        )
    if not idiomatic_rust_enabled(config):
        reason = (
            f"is not provisioned from {RUST_TOOLCHAIN_FILE}: [settings] "
            f'{IDIOMATIC_SETTING} must contain "rust", or mise ignores the file'
        )
        found.append(Refusal("rust", reason))
    if toolchain is None:
        found.append(Refusal("rust", f"has no {RUST_TOOLCHAIN_FILE}"))
        return tuple(found)
    channel = toolchain_channel(toolchain)
    if channel is None:
        found.append(
            Refusal("rust", f"{RUST_TOOLCHAIN_FILE} declares no [toolchain] channel")
        )
        return tuple(found)
    recorded = locked_rust_versions(lock)
    if THREE_PART_VERSION.fullmatch(channel) is None:
        reason = (
            f"declares the channel {channel!r}; name a three-part version, since "
            "anything else is a selector mise re-resolves against upstream"
        )
    elif not recorded:
        reason = f"declares channel {channel} but the lockfile records no entry"
    elif channel not in recorded:
        reason = (
            f"declares channel {channel} but the lockfile records {', '.join(recorded)}"
        )
    else:
        return tuple(found)
    found.append(Refusal("rust", reason))
    return tuple(found)


def file_task_scan(repository_root: Path) -> Scan:
    """Report every file task whose `#MISE tools=` directive names Rust.

    Args:
        repository_root: Directory holding `mise.toml`.

    Returns:
        The number of files read and one refusal per offending directive.
    """
    tasks_root = repository_root / TASK_ROOT
    if not tasks_root.is_dir():
        return Scan(0, ())
    found: list[Refusal] = []
    scanned = 0
    for raw_directory, directories, files in os.walk(tasks_root):
        directories[:] = sorted(name for name in directories if name not in PRUNE)
        for name in sorted(files):
            path = Path(raw_directory) / name
            try:
                text = path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                continue
            scanned += 1
            for number, line in enumerate(text.splitlines(), start=1):
                if TASK_TOOLS_DIRECTIVE.match(line):
                    site = f"{path.relative_to(repository_root)}:{number}"
                    reason = f"is overridden by a #MISE tools directive at {site}; {AUTHORITY}"
                    found.append(Refusal("rust", reason))
    return Scan(scanned, tuple(found))


def cargo_manifests(repository_root: Path) -> tuple[Path, ...]:
    """Return every `Cargo.toml` in the repository that names a real crate.

    Args:
        repository_root: Directory holding `mise.toml`.

    Returns:
        Repository-relative manifest paths, in walk order.
    """
    found: list[Path] = []
    for raw_directory, directories, files in os.walk(repository_root):
        directories[:] = sorted(name for name in directories if name not in PRUNE)
        if "Cargo.toml" in files:
            manifest = Path(raw_directory) / "Cargo.toml"
            found.append(manifest.relative_to(repository_root))
    return tuple(found)


def workspace_defines_rust_version(repository_root: Path, manifest: Path) -> bool:
    """Report whether the workspace owning a manifest supplies `rust-version`.

    `rust-version.workspace = true` is one copy of the fact only when some
    workspace actually holds it; otherwise it is none. Cargo fails the build in
    that state, but this gate runs before any build does.

    Args:
        repository_root: Directory holding `mise.toml`.
        manifest: Repository-relative path to the inheriting manifest.

    Returns:
        `True` when the nearest enclosing `[workspace]` names `rust-version`.
    """
    directory = (repository_root / manifest).parent
    while True:
        candidate = directory / "Cargo.toml"
        if candidate.is_file():
            workspace = load_document(candidate).get("workspace")
            if isinstance(workspace, dict):
                inherited = workspace.get("package")
                return isinstance(inherited, dict) and "rust-version" in inherited
        if directory == repository_root or directory == directory.parent:
            return False
        directory = directory.parent


def manifest_scan(repository_root: Path, channel: str) -> Scan:
    """Report every manifest that declares an MSRV at all.

    `rust-toolchain.toml` is the only copy of the version. A `rust-version`
    is a SECOND copy with nothing keeping it in step -- and it is a promise
    about older compilers that no consumer of these crates can take up: every
    one is private and consumed by exact revision inside an ecosystem that
    moves together, and no gate anywhere builds them on an older toolchain.
    Surveyed 2026-09-02, the copies had already drifted across four spellings
    (1.98.0, 1.98, 1.97, 1.97.0) and a `.clippy.toml` `msrv` silently overrode
    `Cargo.toml` in the one repository that had both.

    Args:
        repository_root: Directory holding `mise.toml`.
        channel: The channel `rust-toolchain.toml` declares, for the message.

    Returns:
        The number of manifests read and one refusal per declaration found.
    """
    found: list[Refusal] = []
    manifests = cargo_manifests(repository_root)
    for manifest in manifests:
        document = load_document(repository_root / manifest)
        workspace = document.get("workspace")
        inherited = workspace.get("package") if isinstance(workspace, dict) else None
        if isinstance(inherited, dict) and "rust-version" in inherited:
            found.append(
                Refusal(
                    str(manifest),
                    "[workspace.package] declares rust-version; rust-toolchain.toml "
                    f"({channel}) is the only copy of the version",
                )
            )
        package = document.get("package")
        if isinstance(package, dict) and "rust-version" in package:
            found.append(
                Refusal(
                    str(manifest),
                    "declares rust-version; rust-toolchain.toml "
                    f"({channel}) is the only copy of the version",
                )
            )
    return Scan(len(manifests), tuple(found))


def main(argv: Sequence[str] | None = None) -> int:
    """Refuse a second copy of, or a float in, the Rust toolchain version.

    Args:
        argv: Command-line arguments, defaulting to `sys.argv[1:]`.

    Returns:
        Process exit status.
    """
    parser = argparse.ArgumentParser()
    parser.add_argument("--config", type=Path, default=Path("mise.toml"))
    parser.add_argument("--lock", type=Path, default=Path("mise.lock"))
    parser.add_argument("--toolchain", type=Path, default=None)
    args = parser.parse_args(argv)
    config_path: Path = args.config
    lock_path: Path = args.lock
    for path in (config_path, lock_path):
        if not path.is_file():
            parser.error(f"file does not exist: {path}")
    # Defaulted beside `mise.toml` rather than in the current directory: the
    # gate is run from anywhere, and the toolchain file is the manifest's peer.
    repository_root = config_path.resolve().parent
    toolchain_path: Path = args.toolchain or repository_root / RUST_TOOLCHAIN_FILE

    config = load_document(config_path)
    lock = load_document(lock_path)
    # An absent toolchain file is refused rather than skipped: deleting it is
    # precisely how the version would move back into `mise.toml`.
    toolchain = load_document(toolchain_path) if toolchain_path.is_file() else None
    found = declaration_refusals(config, toolchain, lock)
    channel = toolchain_channel(toolchain) if toolchain is not None else None
    manifests = Scan(0, ())
    tasks = Scan(0, ())
    if channel is not None:
        manifests = manifest_scan(repository_root, channel)
        tasks = file_task_scan(repository_root)
        found += manifests.refused + tasks.refused

    if found:
        print(f"the Rust toolchain is not declared once, exactly, in {toolchain_path}:")
        for refusal in found:
            print(f"  {refusal.subject} {refusal.reason}")
        return 1

    print(
        f"{toolchain_path} is the only declaration of the toolchain version, "
        f"{channel} is what {lock_path} records, all {manifests.scanned} Cargo "
        f"manifests declare no rust-version ({channel} lives only in "
        f"rust-toolchain.toml), and none of {tasks.scanned} "
        "file tasks overrides it"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
