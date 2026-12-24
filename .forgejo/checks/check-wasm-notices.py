"""Check the locked WASM runtime package identities against the audited notice index."""

import hashlib
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
FIRST_PARTY = {"earley-parsing-core", "earley-parsing-wasm", "leptos-web"}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
AUDITED_CHECKSUM_DIGEST = "87429cc732a0f09c6e310f0366c541b8480db66772a30e8d1969e77a1a57795a"

packages = set()
for line in Path(sys.argv[1]).read_text().splitlines():
    if line.strip():
        name, version, *_ = line.split()
        packages.add((name, version.removeprefix("v")))

own_packages = {identity for identity in packages if identity[0] in FIRST_PARTY}
if own_packages != {(name, "0.1.0") for name in FIRST_PARTY}:
    raise SystemExit("Unexpected first-party WASM package identities")
runtime = packages - own_packages
notice = (ROOT / "apps/leptos-web/notices/rust.txt").read_text()
index = re.findall(
    r"^([A-Za-z0-9_-]+) (\S+) \([^\n]+\)\n  https://static\.crates\.io/crates/",
    notice,
    re.MULTILINE,
)
if len(index) != 137 or set(index) != runtime:
    raise SystemExit("WASM graph differs from the notice index")

lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
entries = [
    (entry["name"], entry["version"], entry["checksum"])
    for entry in lock["package"]
    if (entry["name"], entry["version"]) in runtime and entry.get("source") == REGISTRY
]
if len(entries) != 137:
    raise SystemExit("WASM runtime archive identities are missing or duplicated")
digest = hashlib.sha256("".join(" ".join(entry) + "\n" for entry in sorted(entries)).encode()).hexdigest()
if digest != AUDITED_CHECKSUM_DIGEST:
    raise SystemExit("WASM registry archive checksums differ from the audited set")
print(f"{len(entries)} locked runtime registry archives and {len(own_packages)} first-party packages match: {digest}")
