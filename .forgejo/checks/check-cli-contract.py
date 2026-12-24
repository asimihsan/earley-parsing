#!/usr/bin/env python3
"""Check the standalone Earley CLI against the recorded extraction contract."""

from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import subprocess
import sys


@dataclass(frozen=True)
class Case:
    name: str
    language: str
    mode: str
    input: bytes
    exit_status: int


VALID_JSON = '{"name":"α","values":[1,true,null]}\r\n'.encode()
BAD_JSON = b'{"values":[1,}\n'
VALID_PKL = b'module sample\nvalue = 42\n'
BAD_PKL_LEXEME = b'value = "unfinished\n'
CASES = (
    Case("json-tokens-valid", "json", "tokens", VALID_JSON, 0),
    Case("json-tokens-invalid", "json", "tokens", BAD_JSON, 1),
    Case("json-text-valid", "json", "text", VALID_JSON, 0),
    Case("json-text-invalid", "json", "text", BAD_JSON, 1),
    Case("pkl-tokens-valid", "pkl", "tokens", VALID_PKL, 0),
    Case("pkl-tokens-invalid-lexeme", "pkl", "tokens", BAD_PKL_LEXEME, 1),
    Case("pkl-tokens-invalid-grammar", "pkl", "tokens", b"module sample\nvalue = )\n", 1),
    Case("pkl-text-unsupported", "pkl", "text", VALID_PKL, 1),
)


def invoke(binary: Path, args: list[str], input_bytes: bytes = b"") -> tuple[int, bytes, bytes]:
    run = subprocess.run(
        [binary, "parse", *args], input=input_bytes, capture_output=True,
        check=False, timeout=30,
    )
    return run.returncode, run.stdout, run.stderr


def digest_file(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def verify_help(binary: Path, languages: bytes) -> None:
    status, stdout, stderr = invoke(binary, ["--help"])
    if status != 0 or stderr or b"[possible values: " + languages + b"]" not in stdout:
        raise SystemExit("The CLI help does not advertise the expected language set")


def main(binary: Path) -> None:
    expected_path = Path(__file__).with_name("cli-310-cases.json")
    expected = json.loads(expected_path.read_text())
    verify_help(binary, b"json, pkl")
    actual = []
    for case in CASES:
        status, stdout, stderr = invoke(
            binary, ["--lang", case.language, "--mode", case.mode, "-"], case.input,
        )
        actual.append({
            "case": case.name,
            "exit_status": status,
            "stdout_sha256": hashlib.sha256(stdout).hexdigest(),
            "stderr_sha256": hashlib.sha256(stderr).hexdigest(),
        })
    if any(row["exit_status"] != case.exit_status for row, case in zip(actual, CASES, strict=True)) or actual != expected:
        print(json.dumps(actual, indent=2))
        raise SystemExit("CLI streams or exit statuses differ from the eight extraction cases")

    status, stdout, stderr = invoke(binary, ["--lang", "unsupported", "-"])
    if status != 2 or stdout or b"invalid value 'unsupported'" not in stderr or b"--lang" not in stderr:
        raise SystemExit("The standalone CLI did not reject the unsupported language in argument parsing")
    print(json.dumps({"binary_sha256": digest_file(binary), "cases": actual}, indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
