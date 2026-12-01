#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
DEST="$ROOT/third_party/meson-packagecache"
FORCE=0

die() {
    echo "error: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Downloads into third_party/meson-packagecache/ the meson packages the webrtc-audio-processing build
needs: abseil-cpp 20240722.0 and its WrapDB patch, the files and SHA-256 that the crate's
subprojects/abseil-cpp.wrap pins.

  tools/fetch-meson-wraps.sh            download and verify whatever is missing
  tools/fetch-meson-wraps.sh --force    download everything again

Needs curl and sha256sum.
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
    --force) FORCE=1 ;;
    -h | --help)
        usage
        exit 0
        ;;
    *) die "unknown option: $1 (try --help)" ;;
    esac
    shift
done

for tool in curl sha256sum; do
    command -v "$tool" >/dev/null || die "\`$tool\` is missing"
done

FILES=(
    "abseil-cpp-20240722.0.tar.gz|f50e5ac311a81382da7fa75b97310e4b9006474f9560ac46f54a9967f07d4ae3|https://github.com/abseil/abseil-cpp/releases/download/20240722.0/abseil-cpp-20240722.0.tar.gz"
    "abseil-cpp_20240722.0-3_patch.zip|12dd8df1488a314c53e3751abd2750cf233b830651d168b6a9f15e7d0cf71f7b|https://github.com/mesonbuild/wrapdb/releases/download/abseil-cpp_20240722.0-3/abseil-cpp_20240722.0-3_patch.zip"
)

mkdir -p "$DEST"
for entry in "${FILES[@]}"; do
    IFS='|' read -r name sum url <<<"$entry"
    file="$DEST/$name"
    if [ "$FORCE" -eq 0 ] && [ -f "$file" ] && echo "$sum  $file" | sha256sum -c --quiet - 2>/dev/null; then
        echo "$name: already there"
        continue
    fi
    echo "Downloading $name…"
    curl -fsSL --retry 3 -o "$file.part" "$url" || die "could not download $url"
    echo "$sum  $file.part" | sha256sum -c --quiet - || die "$name does not have the expected SHA-256"
    mv "$file.part" "$file"
done
echo "Meson packages in $DEST"
