#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

fix=false
manifests=(Cargo.toml fuzz/Cargo.toml)
case "${1:-}" in
    --fix) fix=true ;;
    --flatpak-only) manifests=() ;;
    "") ;;
    *) echo "usage: $0 [--fix | --flatpak-only]" >&2; exit 2 ;;
esac
failed=0
for manifest in "${manifests[@]+"${manifests[@]}"}"; do
    lock="$(dirname "$manifest")/Cargo.lock"
    if cargo metadata --locked --format-version 1 --manifest-path "$manifest" >/dev/null 2>&1; then
        continue
    fi
    if $fix; then
        cargo update --workspace --manifest-path "$manifest"
        echo "updated: $lock"
    else
        echo "✗ $lock is out of date with $manifest (fix it with tools/check-locks.sh --fix)" >&2
        failed=1
    fi
done

python3 - <<'PY' || failed=1
import json, re, sys
lock = open("Cargo.lock", encoding="utf-8").read()
wanted = set()
for block in lock.split("[[package]]")[1:]:
    if 'source = "registry+' not in block:
        continue
    name = re.search(r'^name = "([^"]+)"', block, re.M).group(1)
    version = re.search(r'^version = "([^"]+)"', block, re.M).group(1)
    wanted.add(f"{name}-{version}")
sources = json.load(open("packaging/flatpak/cargo-sources.json", encoding="utf-8"))
have = {s["dest"].rsplit("/", 1)[-1] for s in sources if s.get("type") == "archive"}
missing, extra = sorted(wanted - have), sorted(have - wanted)
if missing or extra:
    print("✗ packaging/flatpak/cargo-sources.json does not match Cargo.lock; regenerate it with "
          "flatpak-cargo-generator.py (see CONTRIBUTING.md)", file=sys.stderr)
    print("  missing:", missing[:20], "extra:", extra[:20], file=sys.stderr)
    sys.exit(1)
print(f"cargo-sources.json current ({len(have)} crates vendored for the Flatpak)")
PY

exit $failed
