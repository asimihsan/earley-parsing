// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn upstream_parse_dumps_match_checked_in_golden_files() {
    if cfg!(windows) {
        eprintln!("Skipping: upstream parse dump harness is bash/Java-based.");
        return;
    }

    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let script = workspace_root().join("scripts/pkl-upstream-parse-dump.sh");

    for entry in std::fs::read_dir(&fixtures_dir).expect("read fixtures dir") {
        let entry = entry.expect("read fixture entry");
        let path = entry.path();
        if path.extension() != Some(OsStr::new("pkl")) {
            continue;
        }

        let expected_path = path.with_extension("parse");
        if !expected_path.exists() {
            // Only fixtures with an explicit parse golden are checked here. Other fixtures may
            // intentionally be subset-only or token-only.
            continue;
        }

        let expected = std::fs::read_to_string(&expected_path)
            .unwrap_or_else(|_| panic!("missing golden dump: {}", expected_path.display()));

        let entrypoint = parse_entry_for_fixture(
            path.file_name()
                .and_then(|n| n.to_str())
                .expect("fixture filename should be valid utf-8"),
        );

        let mut cmd = Command::new(&script);
        cmd.args(["--entry", entrypoint]);
        cmd.arg(&path);

        if let Ok(upstream_dir) = std::env::var("PKL_UPSTREAM_DIR")
            && !upstream_dir.trim().is_empty()
        {
            cmd.env("PKL_UPSTREAM_DIR", upstream_dir);
        }

        let output = cmd
            .output()
            .unwrap_or_else(|err| panic!("failed to run {}: {err}", script.display()));

        assert!(
            output.status.success(),
            "harness failed for {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        );

        let actual = String::from_utf8(output.stdout).expect("harness stdout should be utf-8");
        assert_eq!(
            normalize_newlines(&actual),
            normalize_newlines(&expected),
            "mismatch for fixture {}",
            path.display()
        );
    }
}

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.ancestors().nth(3).map_or_else(
        || {
            panic!(
                "pkl crate should be nested under crates/grammars/<name>; manifest_dir={}",
                manifest_dir.display()
            )
        },
        std::path::Path::to_path_buf,
    )
}

fn parse_entry_for_fixture(filename: &str) -> &'static str {
    if filename.starts_with("expr_") {
        return "expr";
    }
    if filename.starts_with("repl_") {
        return "repl";
    }
    "module"
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n")
}
