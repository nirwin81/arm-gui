#!/usr/bin/env python3
"""Generate a flatpak-builder sources file for the crates in a Cargo.lock.

Flathub builds offline, so every crate must be listed as a source. This
writes the same layout as flatpak-builder-tools' flatpak-cargo-generator for
crates.io dependencies: each crate is unpacked into cargo/vendor/<name>-<ver>
with a .cargo-checksum.json, and cargo/config redirects crates.io to that
directory (the module sets CARGO_HOME=/run/build/<module>/cargo).

Only crates.io dependencies are supported; git dependencies are rejected.

Usage: python3 scripts/flatpak-cargo-sources.py Cargo.lock -o packaging/flatpak/cargo-sources.json
Re-run it whenever Cargo.lock changes.
"""

import argparse
import json
import sys
import tomllib

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CONFIG = """[source.vendored-sources]
directory = "cargo/vendor"

[source.crates-io]
replace-with = "vendored-sources"
"""


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("lockfile")
    ap.add_argument("-o", "--output", required=True)
    args = ap.parse_args()

    with open(args.lockfile, "rb") as f:
        lock = tomllib.load(f)

    sources = []
    for pkg in lock.get("package", []):
        src = pkg.get("source")
        if src is None:
            continue  # the workspace's own packages
        if src != CRATES_IO:
            print(f"unsupported source for {pkg['name']}: {src}", file=sys.stderr)
            return 1
        name, ver, sha = pkg["name"], pkg["version"], pkg["checksum"]
        dest = f"cargo/vendor/{name}-{ver}"
        sources.append({
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"https://static.crates.io/crates/{name}/{name}-{ver}.crate",
            "sha256": sha,
            "dest": dest,
        })
        sources.append({
            "type": "inline",
            "contents": json.dumps({"package": sha, "files": {}}),
            "dest": dest,
            "dest-filename": ".cargo-checksum.json",
        })
    sources.append({"type": "inline", "contents": CONFIG, "dest": "cargo", "dest-filename": "config"})

    with open(args.output, "w") as f:
        json.dump(sources, f, indent=4)
        f.write("\n")
    print(f"{args.output}: {(len(sources) - 1) // 2} crates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
