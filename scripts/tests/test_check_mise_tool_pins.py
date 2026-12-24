"""Negative controls for the exact mise tool-pin contract."""

from __future__ import annotations

import importlib.util
import sys
import tomllib
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).resolve().parents[1] / "check_mise_tool_pins.py"
SPEC = importlib.util.spec_from_file_location("check_mise_tool_pins", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
checker = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = checker
SPEC.loader.exec_module(checker)

REPO_ROOT = Path(__file__).resolve().parents[2]

LOCK = tomllib.loads(
    """
[[tools.python]]
version = "3.14.6"
backend = "core:python"

[[tools.java]]
version = "temurin-21.0.11+10.0.LTS"
backend = "core:java"
"""
)


class ToolPinConformance(unittest.TestCase):
    """Every declared tool names an exact version the lockfile records."""

    def test_checked_out_configuration_is_pinned(self) -> None:
        """The repository's own declarations satisfy the contract."""
        config = checker.load_document(REPO_ROOT / "mise.toml")
        lock = checker.load_document(REPO_ROOT / "mise.lock")
        self.assertEqual(checker.refusals(config, lock), ())

    def test_floating_spec_is_refused(self) -> None:
        """A spec mise would re-resolve against upstream is a hard failure."""
        for spec in ("latest", "prefix:3.14", "sub-1:latest", "^3.14", "3.14.x", ">=3.14"):
            with self.subTest(spec=spec):
                config = tomllib.loads(f'[tools]\npython = "{spec}"\n')
                (refusal,) = checker.refusals(config, LOCK)
                self.assertEqual(refusal.tool, "python")
                self.assertIn("floating spec", refusal.reason)

    def test_partial_version_is_refused(self) -> None:
        """`3.14` looks exact but mise resolves it as a prefix; the lock refuses it."""
        config = tomllib.loads('[tools]\npython = "3.14"\n')
        (refusal,) = checker.refusals(config, LOCK)
        self.assertIn("lockfile records 3.14.6", refusal.reason)

    def test_exact_version_missing_from_the_lock_is_refused(self) -> None:
        """An exact pin the lockfile cannot supply a URL for is a hard failure."""
        config = tomllib.loads('[tools]\npython = "3.14.7"\n')
        (refusal,) = checker.refusals(config, LOCK)
        self.assertIn("lockfile records 3.14.6", refusal.reason)

    def test_distribution_qualified_version_is_exact(self) -> None:
        """A JDK-style `temurin-21.0.11+10.0.LTS` is a pin, not a selector."""
        config = tomllib.loads('[tools]\njava = "temurin-21.0.11+10.0.LTS"\n')
        self.assertEqual(checker.refusals(config, LOCK), ())

    def test_distribution_prefix_without_a_full_version_is_refused(self) -> None:
        """`corretto-21` is a selector; only the resolved build is a pin."""
        config = tomllib.loads('[tools]\njava = "corretto-21"\n')
        (refusal,) = checker.refusals(config, LOCK)
        self.assertIn("lockfile records temurin-21.0.11+10.0.LTS", refusal.reason)

    def test_untracked_tool_is_refused(self) -> None:
        """A pinned tool absent from the lockfile is a hard failure."""
        config = tomllib.loads('[tools]\nwasmtime = "46.0.1"\n')
        (refusal,) = checker.refusals(config, LOCK)
        self.assertIn("lockfile records no entry", refusal.reason)

    def test_table_spec_version_is_read(self) -> None:
        """A table declaration is checked through its `version` key."""
        config = tomllib.loads('[tools]\npython = { version = "3.14.6" }\n')
        self.assertEqual(checker.refusals(config, LOCK), ())

    def test_parallel_pins_are_accepted(self) -> None:
        lock = tomllib.loads(
            '[[tools.java]]\nversion = "temurin-21.0.11+10.0.LTS"\n'
            '[[tools.java]]\nversion = "temurin-25.0.5.1+2.0.LTS"\n'
        )
        config = tomllib.loads(
            '[tools]\njava = ["temurin-25.0.5.1+2.0.LTS", {version = "temurin-21.0.11+10.0.LTS"}]\n'
        )
        self.assertEqual(checker.refusals(config, lock), ())

    def test_each_parallel_pin_must_be_exact_and_locked(self) -> None:
        config = tomllib.loads(
            '[tools]\npython = ["3.14.6", "latest", {version = "3.14.7"}]\n'
        )
        floating, missing = checker.refusals(config, LOCK)
        self.assertIn("floating spec 'latest'", floating.reason)
        self.assertIn("pinned to 3.14.7", missing.reason)

    def test_empty_and_malformed_parallel_pins_are_refused(self) -> None:
        for declaration in ('[]', '["3.14.6", 7]', '["3.14.6", { install_env = { A = "b" } }]'):
            with self.subTest(declaration=declaration):
                config = tomllib.loads(f'[tools]\npython = {declaration}\n')
                (refusal,) = checker.refusals(config, LOCK)
                self.assertEqual(refusal.reason, "declares no version")

    def test_table_spec_without_version_is_refused(self) -> None:
        """A table declaration carrying no version cannot be pinned."""
        config = tomllib.loads('[tools]\npython = { install_env = { A = "b" } }\n')
        (refusal,) = checker.refusals(config, LOCK)
        self.assertEqual(refusal.reason, "declares no version")


if __name__ == "__main__":
    unittest.main()
