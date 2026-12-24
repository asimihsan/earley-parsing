//! CLI smoke tests.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn json_tokens_mode_accepts_basic_object_from_stdin() {
    if cfg!(miri) {
        // Miri does not support spawning subprocesses (e.g. posix_spawn on macOS).
        return;
    }

    let exe = env!("CARGO_BIN_EXE_earley-parsing-cli");

    let mut cmd = Command::new(exe);
    cmd.args(["parse", "--lang", "json", "--mode", "tokens", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => panic!("failed to spawn {exe}: {err}"),
    };

    {
        let Some(mut stdin) = child.stdin.take() else {
            panic!("failed to open stdin for child process");
        };
        if let Err(err) = stdin.write_all(br#"{"a": 1}"#) {
            panic!("failed to write stdin: {err}");
        }
    }

    let output = match child.wait_with_output() {
        Ok(output) => output,
        Err(err) => panic!("failed to wait for child output: {err}"),
    };

    assert!(
        output.status.success(),
        "expected exit success, got {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("accepted: true"),
        "expected stdout to contain 'accepted: true', got:\n{stdout}"
    );
}
