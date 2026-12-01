#!/usr/bin/env python3
import json
import re
import shutil
import sys
from pathlib import Path

HASH = re.compile(r"-([0-9a-f]{16})(?=[./]|$)")
USAGE = "usage: prune-cargo-target.py PROFILE_DIR MESSAGES.json"


def used_units(messages: Path) -> tuple[set[str], set[str]]:
    hashes, binaries = set(), set()
    for line in messages.read_text(encoding="utf-8").splitlines():
        if not line.startswith("{"):
            continue
        msg = json.loads(line)
        paths = []
        if msg.get("reason") == "compiler-artifact":
            paths = msg.get("filenames", [])
            if msg.get("executable"):
                binaries.add(msg["target"]["name"].replace("-", "_"))
        elif msg.get("reason") == "build-script-executed":
            paths = [msg.get("out_dir", "")]
        for path in paths:
            for part in Path(path).parts:
                hashes.update(HASH.findall(part))
    return hashes, binaries


def newest_binaries(deps: Path, binaries: set[str]) -> set[str]:
    newest = {}
    for entry in deps.glob("*"):
        found = HASH.findall(entry.name)
        name = entry.name.rsplit("-", 1)[0]
        if not found or "." in entry.name or name not in binaries:
            continue
        mtime = entry.lstat().st_mtime
        if name not in newest or mtime > newest[name][0]:
            newest[name] = (mtime, found[-1])
    return {h for _, h in newest.values()}


def main() -> int:
    if len(sys.argv) != 3:
        print(USAGE, file=sys.stderr)
        return 2
    profile, messages = Path(sys.argv[1]), Path(sys.argv[2])
    keep, binaries = used_units(messages)
    if not keep and not binaries:
        print("prune-cargo-target: no artifacts in the messages; nothing removed", file=sys.stderr)
        return 1
    keep |= newest_binaries(profile / "deps", binaries)
    removed = freed = 0
    for sub in ("deps", "build"):
        for entry in (profile / sub).glob("*"):
            found = HASH.findall(entry.name)
            if not found or found[-1] in keep:
                continue
            if entry.is_dir() and not entry.is_symlink():
                freed += sum(f.stat().st_size for f in entry.rglob("*") if f.is_file())
                shutil.rmtree(entry)
            else:
                freed += entry.lstat().st_size
                entry.unlink()
            removed += 1
            print(f"prune-cargo-target: {sub}/{entry.name}")
    print(f"prune-cargo-target: {removed} stale entries removed ({freed / 2**20:.0f} MiB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
