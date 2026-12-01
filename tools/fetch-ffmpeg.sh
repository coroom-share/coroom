#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
LOCK="$ROOT/tools/ffmpeg.lock"
DEST="$ROOT/third_party/ffmpeg"
REPO="BtbN/FFmpeg-Builds"
FORCE=0
PIN=0
PIN_TAG=""

die() {
    echo "error: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Downloads the FFmpeg build pinned in tools/ffmpeg.lock (BtbN, shared LGPL) into third_party/ffmpeg/,
where the build looks for it (.cargo/config.toml).

  tools/fetch-ffmpeg.sh                 download and verify the Linux build of the lock
  tools/fetch-ffmpeg.sh --force         download it again even if it is already there
  tools/fetch-ffmpeg.sh --dest DIR      extract it into DIR instead of third_party/ffmpeg
  tools/fetch-ffmpeg.sh --pin [TAG]     pin release TAG in the lock (by default, the latest
                                        autobuild) with the Linux and Windows names and SHA-256

Needs curl, tar with xz and sha256sum; --pin also needs python3 (and GITHUB_TOKEN, if set, to stay
under the GitHub API rate limit).
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
    --force) FORCE=1 ;;
    --dest)
        shift
        [ $# -gt 0 ] || die "--dest needs a directory"
        DEST=$1
        ;;
    --pin)
        PIN=1
        if [ $# -gt 1 ] && [ "${2#--}" = "$2" ]; then
            PIN_TAG=$2
            shift
        fi
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *) die "unknown option: $1 (try --help)" ;;
    esac
    shift
done

lock_value() {
    sed -n "s/^$1=//p" "$LOCK" | head -n 1 | tr -d '\r'
}

for tool in curl tar sha256sum; do
    command -v "$tool" >/dev/null || die "\`$tool\` is missing"
done

VERSION=$(lock_value FFMPEG_VERSION)
[ -n "$VERSION" ] || die "tools/ffmpeg.lock has no FFMPEG_VERSION"

api() {
    local auth=()
    if [ -n "${GITHUB_TOKEN:-}" ]; then
        auth=(-H "Authorization: Bearer $GITHUB_TOKEN")
    fi
    curl -fsSL "${auth[@]}" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$REPO/$1"
}

if [ "$PIN" = 1 ]; then
    command -v python3 >/dev/null || die "--pin needs python3"
    WORK=$(mktemp -d)
    trap 'rm -rf "$WORK"' EXIT
    if [ -n "$PIN_TAG" ]; then
        [ "$PIN_TAG" != latest ] || die "\`latest\` is never pinned: its content changes every day"
        api "releases/tags/$PIN_TAG" >"$WORK/release.json" || die "release $PIN_TAG does not exist"
    else
        api "releases?per_page=30" >"$WORK/releases.json" || die "could not list the releases of $REPO"
        python3 -I - "$WORK/releases.json" "$WORK/release.json" <<'EOF'
import json, sys
releases = json.load(open(sys.argv[1]))
dated = [r for r in releases if r.get("tag_name", "").startswith("autobuild-")]
if not dated:
    sys.exit("there is no autobuild-* release")
json.dump(dated[0], open(sys.argv[2], "w"))
EOF
    fi
    python3 -I - "$WORK/release.json" "$VERSION" >"$WORK/pin.txt" <<'EOF'
import json, sys
release, version = json.load(open(sys.argv[1])), sys.argv[2]
names = [a["name"] for a in release.get("assets", [])]
def pick(platform, ext):
    tail = f"-{platform}-lgpl-shared-{version}.{ext}"
    found = [n for n in names if n.startswith(f"ffmpeg-n{version}") and n.endswith(tail)]
    if len(found) != 1:
        sys.exit(f"release {release['tag_name']} does not have exactly one *{tail}: {found}")
    return found[0]
print(release["tag_name"])
print(pick("linux64", "tar.xz"))
print(pick("win64", "zip"))
print("checksums.sha256" if "checksums.sha256" in names else "")
EOF
    { read -r TAG; read -r LINUX_FILE; read -r WINDOWS_FILE; read -r SUMS; } <"$WORK/pin.txt"
    BASE="https://github.com/$REPO/releases/download/$TAG"
    sha_of() {
        local name=$1 sum=""
        if [ -n "$SUMS" ]; then
            [ -f "$WORK/sums" ] || curl -fsSL -o "$WORK/sums" "$BASE/$SUMS"
            sum=$(awk -v n="$name" '{ f = $2; sub(/^\*/, "", f) } f == n { print $1 }' "$WORK/sums")
        fi
        if [ -z "$sum" ]; then
            echo "Computing the SHA-256 of $name (the release does not publish it)…" >&2
            curl -fL --progress-bar -o "$WORK/$name" "$BASE/$name"
            sum=$(sha256sum "$WORK/$name" | cut -d' ' -f1)
            rm -f "$WORK/$name"
        fi
        echo "$sum"
    }
    LINUX_SHA=$(sha_of "$LINUX_FILE")
    WINDOWS_SHA=$(sha_of "$WINDOWS_FILE")
    python3 -I - "$LOCK" "$TAG" "$LINUX_FILE" "$LINUX_SHA" "$WINDOWS_FILE" "$WINDOWS_SHA" <<'EOF'
import sys
path, tag, lf, ls, wf, ws = sys.argv[1:]
values = {"BTBN_TAG": tag, "LINUX_FILE": lf, "LINUX_SHA256": ls, "WINDOWS_FILE": wf, "WINDOWS_SHA256": ws}
out = []
for line in open(path, encoding="utf-8"):
    key = line.split("=", 1)[0]
    out.append(f"{key}={values[key]}\n" if "=" in line and key in values else line)
open(path, "w", encoding="utf-8").write("".join(out))
EOF
    echo "tools/ffmpeg.lock pinned to $TAG:"
    echo "  $LINUX_FILE  $LINUX_SHA"
    echo "  $WINDOWS_FILE  $WINDOWS_SHA"
    exit 0
fi

TAG=$(lock_value BTBN_TAG)
FILE=$(lock_value LINUX_FILE)
SHA=$(lock_value LINUX_SHA256)
if [ -z "$TAG" ] || [ -z "$FILE" ] || [ -z "$SHA" ]; then
    die "tools/ffmpeg.lock does not pin the Linux build (tag, file and SHA-256).
Pin it from a machine that reaches github.com with \`tools/fetch-ffmpeg.sh --pin\`, or use another
FFmpeg >= 8.0 build with FFMPEG_INCLUDE_DIR and FFMPEG_LIBS_DIR (see README.md, \"FFmpeg\")."
fi

STAMP="$DEST/.coroom-ffmpeg"
WANT="$TAG $FILE $SHA"
if [ "$FORCE" = 0 ] && [ -f "$STAMP" ] && [ "$(cat "$STAMP")" = "$WANT" ]; then
    echo "FFmpeg $VERSION ($TAG) is already in $DEST."
else
    WORK=$(mktemp -d)
    trap 'rm -rf "$WORK"' EXIT
    URL="https://github.com/$REPO/releases/download/$TAG/$FILE"
    echo "Downloading $FILE ($TAG)…"
    curl -fL --retry 3 --progress-bar -o "$WORK/$FILE" "$URL" || die "could not download $URL"
    echo "$SHA  $WORK/$FILE" | sha256sum -c --quiet - ||
        die "the SHA-256 of $FILE does not match tools/ffmpeg.lock"
    mkdir -p "$WORK/x"
    tar -xJf "$WORK/$FILE" -C "$WORK/x" --strip-components=1
    [ -f "$WORK/x/include/libavcodec/avcodec.h" ] || die "$FILE has no include/libavcodec"
    rm -rf "$DEST"
    mkdir -p "$(dirname "$DEST")"
    mv "$WORK/x" "$DEST"
    echo "$WANT" >"$STAMP"
    echo "FFmpeg $VERSION extracted into $DEST."
fi

FFMPEG="$DEST/bin/ffmpeg"
if [ -x "$FFMPEG" ]; then
    export LD_LIBRARY_PATH="$DEST/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    "$FFMPEG" -hide_banner -version | head -n 1
    echo "Encoders of interest:"
    "$FFMPEG" -hide_banner -encoders | grep -E "vulkan|nvenc|amf|qsv|vaapi|svtav1" || echo "  (none)"
    echo "Decoders of interest:"
    "$FFMPEG" -hide_banner -decoders | grep -E "dav1d|cuvid|qsv" || echo "  (none)"
fi
