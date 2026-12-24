#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# =============================================================================
# Configuration
# =============================================================================
TARGET_DIR="${ROOT_DIR}/target/upstream/pkl"

# Keep these as a single-edit update for bumping upstream.
PKL_REPO_URL="https://github.com/apple/pkl.git"
PKL_TAG="0.30.2"

TAG_FILE="${TARGET_DIR}/.pkl_upstream_tag"
COMMIT_FILE="${TARGET_DIR}/.pkl_upstream_commit"

log() {
  echo "fetch-pkl-upstream: $*" >&2
}

require_cmd() {
  local cmd="$1"
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "error: missing required command: ${cmd}" >&2
    echo "hint: run 'mise install' to install dev tooling" >&2
    exit 2
  fi
}

is_pinned_checkout_present() {
  if [[ ! -d "${TARGET_DIR}/.git" ]]; then
    return 1
  fi
  if [[ ! -f "${TAG_FILE}" ]]; then
    return 1
  fi

  local existing_tag
  existing_tag="$(cat "${TAG_FILE}")"
  if [[ "${existing_tag}" != "${PKL_TAG}" ]]; then
    return 1
  fi

  if [[ -f "${COMMIT_FILE}" ]]; then
    local expected_commit actual_commit
    expected_commit="$(cat "${COMMIT_FILE}")"
    if [[ -z "${expected_commit}" ]]; then
      return 1
    fi
    actual_commit="$(git -C "${TARGET_DIR}" rev-parse HEAD)"
    if [[ "${actual_commit}" != "${expected_commit}" ]]; then
      return 1
    fi
    return 0
  fi

  # Backstop if COMMIT_FILE doesn't exist (shouldn't happen for fresh installs).
  local described
  described="$(git -C "${TARGET_DIR}" describe --tags --exact-match 2>/dev/null || true)"
  [[ "${described}" == "${PKL_TAG}" ]]
}

main() {
  require_cmd git

  if is_pinned_checkout_present; then
    log "Already present at ${TARGET_DIR} (tag ${PKL_TAG})."
    exit 0
  fi

  log "Installing upstream Pkl ${PKL_TAG} into ${TARGET_DIR}..."

  rm -rf "${TARGET_DIR}"
  mkdir -p "$(dirname "${TARGET_DIR}")"

  tmp_dir="$(mktemp -d)"
  cleanup() {
    rm -rf "${tmp_dir}"
  }
  trap cleanup EXIT

  git clone --depth 1 --branch "${PKL_TAG}" --single-branch "${PKL_REPO_URL}" "${tmp_dir}/pkl" >/dev/null

  mv "${tmp_dir}/pkl" "${TARGET_DIR}"

  echo "${PKL_TAG}" > "${TAG_FILE}"
  git -C "${TARGET_DIR}" rev-parse HEAD > "${COMMIT_FILE}"

  log "Installed upstream Pkl at ${TARGET_DIR} (tag ${PKL_TAG}, commit $(cat "${COMMIT_FILE}"))."
}

main "$@"

