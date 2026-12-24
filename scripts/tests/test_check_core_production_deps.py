#!/usr/bin/env python3
"""Mutation and control tests for the core dependency boundary guard."""

from __future__ import annotations

import copy
import importlib.util
import sys
import unittest
from pathlib import Path


def _load_guard():
    path = Path(__file__).parents[1] / "check_core_production_deps.py"
    spec = importlib.util.spec_from_file_location("check_core_production_deps", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"unable to load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


GUARD = _load_guard()


def _fixture(subscriber_kind: str = "dev") -> dict:
    core = "path+file:///workspace/crates/core#earley-parsing-core@0.1.0"
    tracing = "registry+https://github.com/rust-lang/crates.io-index#tracing@0.1.44"
    subscriber = (
        "registry+https://github.com/rust-lang/crates.io-index#tracing-subscriber@0.3.23"
    )
    regex = "registry+https://github.com/rust-lang/crates.io-index#regex@1.12.4"

    def dependency(name: str, package_id: str, kind: str | None) -> dict:
        return {
            "name": name,
            "pkg": package_id,
            "dep_kinds": [{"kind": kind, "target": None}],
        }

    return {
        "packages": [
            {"id": core, "name": "earley-parsing-core"},
            {"id": tracing, "name": "tracing"},
            {"id": subscriber, "name": "tracing-subscriber"},
            {"id": regex, "name": "regex"},
        ],
        "resolve": {
            "nodes": [
                {
                    "id": core,
                    "deps": [
                        dependency("tracing", tracing, None),
                        dependency("tracing-subscriber", subscriber, subscriber_kind),
                    ],
                },
                {"id": tracing, "deps": []},
                {"id": subscriber, "deps": [dependency("regex", regex, None)]},
                {"id": regex, "deps": []},
            ]
        },
    }


class ProductionDependencyGuardTests(unittest.TestCase):
    def test_dev_subscriber_is_allowed_but_not_reachable_normally(self) -> None:
        result = GUARD.check_metadata(_fixture(), "host")
        self.assertEqual(result.violations, ())
        self.assertIn("tracing", result.reachable)
        self.assertNotIn("tracing-subscriber", result.reachable)

    def test_normal_subscriber_mutation_is_rejected_with_transitive_graph(self) -> None:
        mutated = _fixture()
        mutated["resolve"]["nodes"][0]["deps"][1]["dep_kinds"][0]["kind"] = None
        result = GUARD.check_metadata(mutated, "host")
        self.assertIn("tracing-subscriber", result.reachable)
        self.assertTrue(any("tracing-subscriber graph leaked" in v for v in result.violations))
        self.assertIn("regex", result.reachable)

    def test_missing_tracing_is_rejected(self) -> None:
        missing = copy.deepcopy(_fixture())
        missing["resolve"]["nodes"][0]["deps"] = missing["resolve"]["nodes"][0]["deps"][1:]
        result = GUARD.check_metadata(missing, "wasm32-unknown-unknown")
        self.assertIn("tracing is missing", result.violations[0])


if __name__ == "__main__":
    unittest.main()
