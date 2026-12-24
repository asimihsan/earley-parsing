#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  scripts/pkl-upstream-token-dump.sh [--mode parser|lexer] <file.pkl|->

Description:
  Runs a small Java harness that uses the upstream Pkl lexer/token inventory to
  emit a deterministic, diff-friendly token dump.

Optional env:
  PKL_UPSTREAM_DIR   Use an explicit upstream Pkl checkout. If unset, the script
                    uses a repo-managed pinned checkout under target/.

Arguments:
  --mode parser      (default) Skip affixes like upstream Parser.forceNext and
                    include (newlines_between, preceded_by_semicolon) metadata.
  --mode lexer       Dump raw lexer tokens (includes affixes; preceded_by_semicolon=false).
  <file.pkl|- >      Input file path, or '-' to read UTF-8 input from stdin.
EOF
}

MODE="parser"
INPUT=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    --mode)
      MODE="${2:-}"
      shift 2
      ;;
    --mode=*)
      MODE="${1#--mode=}"
      shift 1
      ;;
    -*)
      echo "error: unknown flag: $1" >&2
      usage >&2
      exit 2
      ;;
    *)
      INPUT="$1"
      shift 1
      ;;
  esac
done

if [[ -z "${INPUT}" ]]; then
  echo "error: missing input file path (or '-')" >&2
  usage >&2
  exit 2
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENSURE_SCRIPT="${ROOT_DIR}/scripts/ensure-pkl-upstream.sh"

UPSTREAM_DIR=""
JAR_PATH=""

while IFS='=' read -r key val; do
  case "${key}" in
    PKL_UPSTREAM_DIR) UPSTREAM_DIR="${val}" ;;
    PKL_PARSER_JAR) JAR_PATH="${val}" ;;
  esac
done < <("${ENSURE_SCRIPT}")

if [[ -z "${UPSTREAM_DIR}" || -z "${JAR_PATH}" ]]; then
  echo "error: failed to resolve upstream Pkl dir/jar via ${ENSURE_SCRIPT}" >&2
  echo "hint: run 'mise install' or 'mise run pkl:upstream:ensure'" >&2
  exit 2
fi

if ! command -v javac >/dev/null 2>&1; then
  echo "error: javac not found" >&2
  echo "hint: run 'mise install' to install the Java toolchain" >&2
  exit 2
fi

if ! command -v java >/dev/null 2>&1; then
  echo "error: java not found" >&2
  echo "hint: run 'mise install' to install the Java toolchain" >&2
  exit 2
fi

JAVA_SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/pkl-upstream-token-dump/TokenDump.java"
if [[ ! -f "${JAVA_SRC}" ]]; then
  echo "error: expected Java source not found at ${JAVA_SRC}" >&2
  exit 2
fi

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

javac -cp "${JAR_PATH}" -d "${TMP_DIR}" "${JAVA_SRC}"

exec java -cp "${TMP_DIR}:${JAR_PATH}" org.pkl.parser.TokenDump --mode "${MODE}" "${INPUT}"
