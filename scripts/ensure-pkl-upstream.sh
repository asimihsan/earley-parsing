#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FETCH_SCRIPT="${ROOT_DIR}/scripts/fetch-pkl-upstream.sh"
DEFAULT_UPSTREAM_DIR="${ROOT_DIR}/target/upstream/pkl"

DEBUG_TEST_SRC="${ROOT_DIR}/scripts/pkl-upstream-token-dump/DebugTokenDumpTest.kt"
DEBUG_TEST_DST_REL="pkl-parser/src/test/kotlin/org/pkl/parser/DebugTokenDumpTest.kt"

log() {
  echo "ensure-pkl-upstream: $*" >&2
}

require_cmd() {
  local cmd="$1"
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "error: missing required command: ${cmd}" >&2
    echo "hint: run 'mise install' to install dev tooling" >&2
    exit 2
  fi
}

java_major_version() {
  local java_home="$1"
  local version
  version="$("${java_home}/bin/java" -version 2>&1 | awk -F '"' '/version/ { print $2; exit }')"
  if [[ -z "${version}" ]]; then
    return 1
  fi

  if [[ "${version}" == 1.* ]]; then
    echo "${version#1.}" | cut -d. -f1
  else
    echo "${version}" | cut -d. -f1
  fi
}

is_jdk_21_home() {
  local java_home="$1"
  if [[ -z "${java_home}" || ! -x "${java_home}/bin/java" || ! -x "${java_home}/bin/javac" ]]; then
    return 1
  fi

  local major
  major="$(java_major_version "${java_home}" || true)"
  [[ "${major}" == 21 ]]
}

java_home_from_java_cmd() {
  local java_cmd="$1"
  local java_home
  java_home="$("${java_cmd}" -XshowSettings:properties -version 2>&1 \
    | awk -F '= ' '/^[[:space:]]*java\.home = / { print $2; exit }')"
  if [[ -n "${java_home}" ]]; then
    echo "${java_home}"
  fi
}

mise_jdk_21_home() {
  command -v mise >/dev/null 2>&1 || return 1
  local version
  version="$(mise -C "${ROOT_DIR}" current java 2>/dev/null \
    | awk '{ for (i = 1; i <= NF; ++i) if ($i ~ /^temurin-21\./) { print $i; exit } }')" || return 1
  [[ -n "${version}" ]] || return 1
  mise -C "${ROOT_DIR}" where "java@${version}" 2>/dev/null
}

find_jdk_21_home() {
  local candidate

  # Pkl 0.30.2 buildSrc requires Adoptium 21 even when the parser helpers run on Java 25.
  for candidate in "$(mise_jdk_21_home || true)" "${JAVA_HOME:-}"; do
    if is_jdk_21_home "${candidate}"; then
      echo "${candidate}"
      return 0
    fi
  done

  if command -v java >/dev/null 2>&1; then
    candidate="$(java_home_from_java_cmd java || true)"
    if is_jdk_21_home "${candidate}"; then
      echo "${candidate}"
      return 0
    fi
  fi

  return 1
}

find_parser_jar() {
  local upstream_dir="$1"
  local candidates=()
  shopt -s nullglob
  candidates=("${upstream_dir}"/pkl-parser/build/libs/pkl-parser-*.jar)
  shopt -u nullglob
  if ((${#candidates[@]} == 0)); then
    return 1
  fi

  local jar
  for jar in "${candidates[@]}"; do
    case "${jar}" in
      *-sources.jar | *-javadoc.jar) ;;
      *)
        echo "${jar}"
        return 0
        ;;
    esac
  done

  return 1
}

# The tag-to-digest pin for the published pkl-parser jar. One entry per tag this
# repository has consumed; a tag absent here falls back to the Gradle build and
# says so, rather than silently fetching an unpinned artifact.
published_parser_sha256() {
  case "$1" in
    0.30.2) echo "0792d73b205fd601359d119a0b681e65b70d77d3253397e92be291790db0a951" ;;
    *) return 1 ;;
  esac
}

fetch_published_parser_jar() {
  local tag
  tag="$(cat "${upstream_dir}/.pkl_upstream_tag" 2>/dev/null || true)"
  if [[ -z "${tag}" ]]; then
    log "no .pkl_upstream_tag; cannot use the published jar"
    return 1
  fi

  local expected
  if ! expected="$(published_parser_sha256 "${tag}")"; then
    log "no recorded digest for pkl-parser ${tag}; falling back to building it"
    return 1
  fi

  local cache_dir="${ROOT_DIR}/target/upstream/pkl-parser-published"
  local jar="${cache_dir}/pkl-parser-${tag}.jar"
  if [[ -f "${jar}" ]] && verify_sha256 "${jar}" "${expected}"; then
    echo "${jar}"
    return 0
  fi

  mkdir -p "${cache_dir}"
  local url="https://repo1.maven.org/maven2/org/pkl-lang/pkl-parser/${tag}/pkl-parser-${tag}.jar"
  log "fetching published pkl-parser ${tag}"
  # A PID-unique staging name, not a shared `${jar}.part`. Both pkl test binaries
  # call this script, nextest runs them concurrently, and with one staging path the
  # two downloads overwrite each other: measured as one test passing and the other
  # failing on a truncated jar. The `mv` onto the final name is atomic within a
  # filesystem, so the loser of the race simply redoes work that is already correct.
  local staged="${jar}.part.$$"
  if ! curl -fsSL "${url}" -o "${staged}"; then
    rm -f "${staged}"
    log "could not fetch ${url}; falling back to building it"
    return 1
  fi

  if ! verify_sha256 "${staged}" "${expected}"; then
    # Loud and fatal, not a fallback. A digest mismatch is not "the network was
    # slow"; it means the bytes are not the ones this repository pinned.
    echo "error: pkl-parser ${tag} digest mismatch" >&2
    echo "  expected ${expected}" >&2
    echo "  actual   $(sha256_of "${staged}")" >&2
    rm -f "${staged}"
    exit 2
  fi

  mv "${staged}" "${jar}"
  echo "${jar}"
}

sha256_of() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d" " -f1
  else
    sha256sum "$1" | cut -d" " -f1
  fi
}

verify_sha256() {
  [[ "$(sha256_of "$1")" == "$2" ]]
}

install_debug_test() {
  local upstream_dir="$1"
  local dst="${upstream_dir}/${DEBUG_TEST_DST_REL}"

  if [[ ! -f "${DEBUG_TEST_SRC}" ]]; then
    echo "error: expected in-repo debug test file missing: ${DEBUG_TEST_SRC}" >&2
    exit 2
  fi

  mkdir -p "$(dirname "${dst}")"

  if [[ -f "${dst}" ]] && cmp -s "${DEBUG_TEST_SRC}" "${dst}"; then
    return 0
  fi

  cp "${DEBUG_TEST_SRC}" "${dst}"
  log "Installed DebugTokenDumpTest.kt into upstream checkout."
}

main() {
  require_cmd bash

  local upstream_dir
  if [[ -n "${PKL_UPSTREAM_DIR:-}" ]]; then
    upstream_dir="${PKL_UPSTREAM_DIR}"
  else
    "${FETCH_SCRIPT}" >/dev/null
    upstream_dir="${DEFAULT_UPSTREAM_DIR}"
  fi

  if [[ ! -d "${upstream_dir}" ]]; then
    echo "error: upstream dir does not exist: ${upstream_dir}" >&2
    echo "hint: run './scripts/ensure-pkl-upstream.sh' (or 'mise install' which runs it automatically)" >&2
    exit 2
  fi

  install_debug_test "${upstream_dir}"

  local jar_path
  jar_path="$(find_parser_jar "${upstream_dir}" || true)"

  # Prefer the jar Pkl PUBLISHES over rebuilding it here.
  #
  # Building it locally means running upstream's Gradle build, and that build is
  # not reproducible: its version catalog carries TWENTY dynamic ranges
  # (`assertj = "3.+"`, `shadowPlugin = "9.+"`, `kotlinxCoroutines = "1.+"`, ...).
  # A dynamic range resolves at build time, not at tag time, so a checkout pinned
  # by `.pkl_upstream_tag` still drifts as upstream's dependencies publish. It had
  # already rotted twice over: coroutines pulled `kotlin-stdlib` to 2.4.10 past
  # Gradle 9.1's embedded Kotlin 2.2 compiler, and the shadow plugin resolved to a
  # release calling a Gradle API that 9.1 does not have. Each fix would have been
  # one force in an ever-growing list, because the defect is the floating, not any
  # one artifact.
  #
  # The published jar has none of that: one URL, one digest, no build. The digest
  # is recorded HERE rather than fetched alongside the jar, because a checksum
  # served by the same host as the artifact detects corruption and not
  # substitution.
  if [[ -z "${jar_path}" ]]; then
    jar_path="$(fetch_published_parser_jar || true)"
  fi

  if [[ -z "${jar_path}" ]]; then
    if [[ ! -x "${upstream_dir}/gradlew" ]]; then
      echo "error: could not find pkl-parser jar and ${upstream_dir}/gradlew is not executable" >&2
      echo "hint: run 'mise install' then re-run './scripts/ensure-pkl-upstream.sh'" >&2
      exit 2
    fi

    local jdk_home
    jdk_home="$(find_jdk_21_home || true)"
    if [[ -z "${jdk_home}" ]]; then
      echo "error: Pkl upstream build requires JDK 21, but no valid JDK 21 home was found" >&2
      echo "hint: run 'mise install' to install the repo-pinned Temurin 21, then re-run this script" >&2
      exit 2
    fi

    log "pkl-parser jar missing; building via Gradle with JDK at ${jdk_home}..."
    # `-I` pins Kotlin back to what this checkout declares. The checkout's own
    # version catalog carries dynamic ranges, so the tag alone does not pin the
    # build -- see the init script's header for the measured failure.
    kotlin_pin_init="${ROOT_DIR}/scripts/pkl-upstream-pin-kotlin.init.gradle.kts"
    if [[ ! -f "${kotlin_pin_init}" ]]; then
      echo "error: missing ${kotlin_pin_init}; the Pkl build is unpinned without it" >&2
      exit 2
    fi
    # Read the version out of the checkout's catalog, not out of this script, so
    # the pin follows `.pkl_upstream_tag` instead of shadowing it.
    kotlin_version="$(
      sed -n 's/^kotlin *= *"\([^"]*\)".*/\1/p' \
        "${upstream_dir}/gradle/libs.versions.toml" | head -1
    )"
    if [[ -z "${kotlin_version}" ]]; then
      echo "error: no kotlin version in ${upstream_dir}/gradle/libs.versions.toml" >&2
      exit 2
    fi
    log "pinning Kotlin stdlib to ${kotlin_version} as the checkout declares"
    (
      cd "${upstream_dir}"
      JAVA_HOME="${jdk_home}" ./gradlew :pkl-parser:jar --no-daemon \
        -I "${kotlin_pin_init}" \
        "-Dpkl.upstream.kotlinVersion=${kotlin_version}" \
        -Dorg.gradle.java.home="${jdk_home}" \
        -Dorg.gradle.java.installations.paths="${jdk_home}" \
        -Dorg.gradle.java.installations.auto-detect=false \
        -Dorg.gradle.java.installations.auto-download=false
    )

    jar_path="$(find_parser_jar "${upstream_dir}" || true)"
    if [[ -z "${jar_path}" ]]; then
      echo "error: failed to locate pkl-parser jar after building" >&2
      exit 2
    fi
  fi

  echo "PKL_UPSTREAM_DIR=${upstream_dir}"
  echo "PKL_PARSER_JAR=${jar_path}"
}

main "$@"
