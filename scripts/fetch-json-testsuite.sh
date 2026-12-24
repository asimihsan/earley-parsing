#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${ROOT_DIR}/target/fixtures/json-testsuite"
COMMIT="1ef36fa01286573e846ac449e8683f8833c5b26a"
REPO_URL="https://github.com/nst/JSONTestSuite"

if [[ -f "${TARGET_DIR}/.commit" ]]; then
    existing_commit="$(cat "${TARGET_DIR}/.commit")"
    if [[ "${existing_commit}" == "${COMMIT}" ]]; then
        echo "JSONTestSuite already present at ${TARGET_DIR} (commit ${COMMIT})."
        exit 0
    fi
fi

rm -rf "${TARGET_DIR}"
mkdir -p "${TARGET_DIR}"

tmp_dir="$(mktemp -d)"
cleanup() {
    rm -rf "${tmp_dir}"
}
trap cleanup EXIT

archive_url="${REPO_URL}/archive/${COMMIT}.tar.gz"
archive_path="${tmp_dir}/json-testsuite.tar.gz"

echo "Fetching JSONTestSuite ${COMMIT}..."
curl -L "${archive_url}" -o "${archive_path}"

tar -xzf "${archive_path}" -C "${tmp_dir}"

source_dir="${tmp_dir}/JSONTestSuite-${COMMIT}"
if [[ ! -d "${source_dir}" ]]; then
    echo "Unexpected archive layout for JSONTestSuite ${COMMIT}." >&2
    exit 1
fi

cp -R "${source_dir}/." "${TARGET_DIR}/"

echo "${COMMIT}" > "${TARGET_DIR}/.commit"

echo "JSONTestSuite installed at ${TARGET_DIR}."
