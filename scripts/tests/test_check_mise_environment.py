"""Negative controls for the project mise environment contract."""

from __future__ import annotations

import importlib.util
import sys
import tomllib
import unittest
from pathlib import Path

MODULE_PATH = Path(__file__).resolve().parents[1] / "check_mise_environment.py"
SPEC = importlib.util.spec_from_file_location("check_mise_environment", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
checker = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = checker
SPEC.loader.exec_module(checker)

REPO_ROOT = Path(__file__).resolve().parents[2]


class MiseEnvironmentConformance(unittest.TestCase):
    """mise never combines the selected Apple toolchain with another SDK."""

    def test_checked_out_configuration_has_no_library_path_authority(self) -> None:
        """The real non-empty configuration satisfies the contract."""
        config = checker.load_document(REPO_ROOT / "mise.toml")
        self.assertGreater(checker.configuration_key_count(config), 0)
        self.assertNotIn("CARGO_BUILD_JOBS", config["env"])
        self.assertNotIn("RUSTC_WRAPPER", config["env"])
        self.assertEqual(checker.library_path_assignments(config), ())

    def test_top_level_environment_assignment_is_refused(self) -> None:
        """The exact project-wide shape that mixed two SDKs is rejected."""
        config = tomllib.loads('[env]\nLIBRARY_PATH = "/another/SDK/usr/lib"\n')
        self.assertEqual(
            checker.library_path_assignments(config),
            (checker.Assignment("env.LIBRARY_PATH"),),
        )

    def test_table_form_environment_assignment_is_refused(self) -> None:
        """A mise value table cannot disguise the same authority."""
        config = tomllib.loads(
            '[env]\nLIBRARY_PATH = { value = "/another/SDK/usr/lib", force = true }\n'
        )
        self.assertEqual(
            checker.library_path_assignments(config),
            (checker.Assignment("env.LIBRARY_PATH"),),
        )

    def test_nested_and_array_scopes_are_refused_by_name(self) -> None:
        """Task, install, and array scopes cannot reintroduce the key."""
        config = tomllib.loads(
            """
[tools.rust]
version = "1.98.1"
install_env = { LIBRARY_PATH = "/install/sdk/usr/lib" }

[tasks.build.env]
LIBRARY_PATH = "/task/sdk/usr/lib"

[[env]]
LIBRARY_PATH = "/array/sdk/usr/lib"
"""
        )
        self.assertEqual(
            checker.library_path_assignments(config),
            (
                checker.Assignment("tools.rust.install_env.LIBRARY_PATH"),
                checker.Assignment("tasks.build.env.LIBRARY_PATH"),
                checker.Assignment("env[0].LIBRARY_PATH"),
            ),
        )

    def test_text_mention_without_an_assignment_is_allowed(self) -> None:
        """The gate checks configuration authority, not arbitrary string contents."""
        config = tomllib.loads('[tasks.explain]\nrun = "echo LIBRARY_PATH"\n')
        self.assertEqual(checker.library_path_assignments(config), ())


if __name__ == "__main__":
    unittest.main()
