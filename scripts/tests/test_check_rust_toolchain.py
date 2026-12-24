"""Negative controls for the single-Rust-toolchain contract."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

import tomllib

MODULE_PATH = Path(__file__).resolve().parents[1] / "check_rust_toolchain.py"
SPEC = importlib.util.spec_from_file_location("check_rust_toolchain", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
checker = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = checker
SPEC.loader.exec_module(checker)

REPO_ROOT = Path(__file__).resolve().parents[2]

LOCK = tomllib.loads('[[tools.rust]]\nversion = "1.98.0"\nbackend = "core:rust"\n')

TOOLCHAIN = tomllib.loads('[toolchain]\nchannel = "1.98.0"\n')

# The settings key is what makes mise read `rust-toolchain.toml` at all, so a
# fixture without it is refused for that reason alone. Every control below
# starts from a conformant config and introduces exactly one defect; otherwise
# a passing assertion would only be reading the missing setting.
CONFIG_TEXT = '[settings]\nidiomatic_version_file_enable_tools = ["rust"]\n'

CONFIG = tomllib.loads(CONFIG_TEXT)


def config_with(fragment: str) -> dict[str, object]:
    """Return a conformant `mise.toml` document plus one extra fragment.

    Args:
        fragment: TOML appended to the conformant configuration.

    Returns:
        The parsed document.
    """
    return tomllib.loads(CONFIG_TEXT + fragment)


class DeclarationConformance(unittest.TestCase):
    """The toolchain version is declared once, exactly, and in the lockfile."""

    def test_checked_out_declaration_conforms(self) -> None:
        """The repository's own declaration satisfies the contract."""
        config = checker.load_document(REPO_ROOT / "mise.toml")
        lock = checker.load_document(REPO_ROOT / "mise.lock")
        toolchain = checker.load_document(REPO_ROOT / "rust-toolchain.toml")
        self.assertEqual(checker.declaration_refusals(config, toolchain, lock), ())

    def test_second_copy_under_tools_is_refused(self) -> None:
        """A `[tools] rust` entry beside the toolchain file is a second copy."""
        config = config_with('[tools]\nrust = "1.98.0"\n')
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertEqual(refusal.subject, "rust")
        self.assertIn("is declared under [tools]", refusal.reason)

    def test_second_copy_in_the_environment_is_refused(self) -> None:
        """`[env] RUSTUP_TOOLCHAIN` is a copy, and one had already drifted."""
        config = config_with('[env]\nRUSTUP_TOOLCHAIN = "1.97.0"\n')
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("RUSTUP_TOOLCHAIN", refusal.reason)

    def test_environment_value_table_form_is_refused(self) -> None:
        """mise also accepts `{ value = ..., tools = true }`; so does this."""
        config = config_with(
            '[env]\nRUSTUP_TOOLCHAIN = { value = "1.97.0", tools = true }\n'
        )
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("RUSTUP_TOOLCHAIN", refusal.reason)

    def test_environment_array_of_tables_form_is_refused(self) -> None:
        """mise also accepts `[[env]]`; reading only `[env]` refuses nothing."""
        config = config_with('[[env]]\nRUSTUP_TOOLCHAIN = "1.97.0"\n')
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("RUSTUP_TOOLCHAIN", refusal.reason)

    def test_task_tool_override_is_refused(self) -> None:
        """A task may carry its own `tools` table; that is a second copy."""
        config = config_with('[tasks.build]\ntools = { rust = "1.97.0" }\n')
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("[tasks.build] tools.rust", refusal.reason)

    def test_task_environment_override_is_refused(self) -> None:
        """So is a task-scoped `RUSTUP_TOOLCHAIN`."""
        config = config_with('[tasks.build.env]\nRUSTUP_TOOLCHAIN = "1.97.0"\n')
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("[tasks.build] env.RUSTUP_TOOLCHAIN", refusal.reason)

    def test_missing_idiomatic_setting_is_refused(self) -> None:
        """Without the setting mise ignores the file the convention names."""
        (refusal,) = checker.declaration_refusals({}, TOOLCHAIN, LOCK)
        self.assertIn("idiomatic_version_file_enable_tools", refusal.reason)

    def test_idiomatic_setting_without_rust_is_refused(self) -> None:
        """The setting is a list; enabling another tool enables nothing here."""
        config = tomllib.loads(
            '[settings]\nidiomatic_version_file_enable_tools = ["node"]\n'
        )
        (refusal,) = checker.declaration_refusals(config, TOOLCHAIN, LOCK)
        self.assertIn("idiomatic_version_file_enable_tools", refusal.reason)

    def test_missing_toolchain_file_is_refused(self) -> None:
        """Deleting the file is how the version moves back into `mise.toml`."""
        (refusal,) = checker.declaration_refusals(CONFIG, None, LOCK)
        self.assertIn("has no rust-toolchain.toml", refusal.reason)

    def test_two_part_channel_is_refused_even_when_the_lock_agrees(self) -> None:
        """The syntax is checked directly, not via a lockfile that may agree.

        A lockfile normally records a fully resolved version, which is why a
        membership check refuses a partial spec for every other tool. That is a
        property of mise's resolver rather than of this repository, so a
        hand-edited lock holding `1.98` beside a channel of `1.98` would agree
        with itself and pass. This is the control for that.
        """
        toolchain = tomllib.loads('[toolchain]\nchannel = "1.98"\n')
        lock = tomllib.loads(
            '[[tools.rust]]\nversion = "1.98"\nbackend = "core:rust"\n'
        )
        (refusal,) = checker.declaration_refusals(CONFIG, toolchain, lock)
        self.assertIn("name a three-part version", refusal.reason)

    def test_named_channel_is_refused(self) -> None:
        """`stable` is a selector mise re-resolves on every install."""
        toolchain = tomllib.loads('[toolchain]\nchannel = "stable"\n')
        (refusal,) = checker.declaration_refusals(CONFIG, toolchain, LOCK)
        self.assertIn("name a three-part version", refusal.reason)

    def test_channel_absent_from_the_lock_is_refused(self) -> None:
        """A channel no lockfile entry covers is a cold download mid-gate."""
        (refusal,) = checker.declaration_refusals(CONFIG, TOOLCHAIN, {})
        self.assertIn("the lockfile records no entry", refusal.reason)

    def test_channel_the_lock_disagrees_with_is_refused(self) -> None:
        """An exact channel the lockfile does not record is still drift."""
        toolchain = tomllib.loads('[toolchain]\nchannel = "1.97.0"\n')
        (refusal,) = checker.declaration_refusals(CONFIG, toolchain, LOCK)
        self.assertIn("the lockfile records 1.98.0", refusal.reason)

    def test_channelless_toolchain_file_is_refused(self) -> None:
        """A file declaring only components names no version at all."""
        toolchain = tomllib.loads('[toolchain]\ncomponents = ["clippy"]\n')
        (refusal,) = checker.declaration_refusals(CONFIG, toolchain, LOCK)
        self.assertIn("declares no [toolchain] channel", refusal.reason)


class ManifestMsrvConformance(unittest.TestCase):
    """No crate declares an MSRV; rust-toolchain.toml is the only copy."""

    def test_checked_out_manifests_conform(self) -> None:
        """The repository's own manifests conform, and there are some."""
        scan = checker.manifest_scan(REPO_ROOT, "1.98.0")
        self.assertEqual(scan.refused, ())
        self.assertGreater(scan.scanned, 0)

    def test_a_package_rust_version_is_refused(self) -> None:
        """A package MSRV is a second copy of the toolchain version."""
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.toml").write_text(
                '[package]\nname = "a"\nrust-version = "1.98.0"\n'
            )
            scan = checker.manifest_scan(root, "1.98.0")
        (refusal,) = scan.refused
        self.assertIn("declares rust-version", refusal.reason)

    def test_a_matching_rust_version_is_still_refused(self) -> None:
        """Agreeing today is the dangerous state: nothing keeps them in step.

        This is the control that separates "one copy" from "copies that
        happen to agree" -- two owned repositories were surveyed with the
        toolchain declared twice and agreeing, days before one of them
        drifted.
        """
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.toml").write_text(
                '[package]\nname = "a"\nrust-version = "1.98.0"\n'
            )
            matching = checker.manifest_scan(root, "1.98.0")
            (root / "Cargo.toml").write_text(
                '[package]\nname = "a"\nrust-version = "1.97.0"\n'
            )
            lagging = checker.manifest_scan(root, "1.98.0")
        self.assertEqual(len(matching.refused), 1)
        self.assertEqual(len(lagging.refused), 1)

    def test_a_workspace_rust_version_is_refused(self) -> None:
        """The inherited declaration is a copy too, not only the package's."""
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.toml").write_text(
                '[workspace]\nmembers = []\n\n[workspace.package]\nrust-version = "1.98.0"\n'
            )
            scan = checker.manifest_scan(root, "1.98.0")
        (refusal,) = scan.refused
        self.assertIn("[workspace.package] declares rust-version", refusal.reason)

    def test_a_manifest_declaring_nothing_is_accepted(self) -> None:
        """The negative control: silence is the conforming state."""
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.toml").write_text('[package]\nname = "a"\n')
            scan = checker.manifest_scan(root, "1.98.0")
        self.assertEqual(scan.refused, ())
        self.assertEqual(scan.scanned, 1)


class SetupToolchainConformance(unittest.TestCase):
    """The setup task registers, selects and verifies its requested toolchain."""

    def test_setup_registers_and_verifies_the_requested_lane(self) -> None:
        setup = (REPO_ROOT / "mise-tasks/setup/ci").read_text()
        executable_lines = [
            line.strip() for line in setup.splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        required = (
            'toolchain="${EARLEY_CI_RUST_TOOLCHAIN:-${pinned}}"',
            'MISE_RUST_VERSION="${toolchain}" mise install --yes "rust@${toolchain}"',
            'export RUSTUP_TOOLCHAIN="${toolchain}"',
            'verbose="$(rustc -Vv)"',
            'active="$(rustup show active-toolchain)"',
        )
        for command in required:
            with self.subTest(command=command):
                self.assertIn(command, executable_lines)


class FileTaskConformance(unittest.TestCase):
    """No file task overrides the toolchain through a `#MISE tools=` directive."""

    def test_checked_out_file_tasks_conform(self) -> None:
        """The repository's own tasks declare no toolchain, and there are some."""
        scan = checker.file_task_scan(REPO_ROOT)
        self.assertEqual(scan.refused, ())
        self.assertGreater(scan.scanned, 0)

    def test_file_task_tools_directive_is_refused(self) -> None:
        """The directive is a comment, so no TOML or command scanner sees it."""
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "mise-tasks").mkdir()
            (root / "mise-tasks" / "build").write_text(
                '#!/usr/bin/env bash\n#MISE tools={rust="1.97.0"}\ncargo build\n'
            )
            scan = checker.file_task_scan(root)
        (refusal,) = scan.refused
        self.assertIn("#MISE tools directive", refusal.reason)
        self.assertIn("mise-tasks/build:2", refusal.reason)

    def test_an_ordinary_task_is_not_refused(self) -> None:
        """A `#MISE description` directive is not a toolchain override."""
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "mise-tasks").mkdir()
            (root / "mise-tasks" / "build").write_text(
                '#!/usr/bin/env bash\n#MISE description="Build"\ncargo build\n'
            )
            scan = checker.file_task_scan(root)
        self.assertEqual(scan.refused, ())
        self.assertEqual(scan.scanned, 1)

    def test_a_repository_without_file_tasks_scans_nothing(self) -> None:
        """An absent `mise-tasks/` is reported as zero, never as a pass."""
        with tempfile.TemporaryDirectory() as raw:
            scan = checker.file_task_scan(Path(raw))
        self.assertEqual(scan, checker.Scan(0, ()))


if __name__ == "__main__":
    unittest.main()
