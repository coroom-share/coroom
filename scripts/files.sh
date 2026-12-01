#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
exempt='^(vendor/|third_party/|fuzz/corpus/|fuzz/seeds/|apps/server/migrations/|packaging/flatpak/ffmpeg-binding\.rs$)'
case "${1:-}" in
  --changed) list() { git diff --name-only --diff-filter=d "${2:?usage: files.sh [--changed BASE]}"; git ls-files --others --exclude-standard; } ;;
  "") list() { git ls-files; } ;;
  *) echo "usage: files.sh [--changed BASE]" >&2; exit 2 ;;
esac
list "$@" | sort -u | { grep -Ev "$exempt" || true; } | while IFS= read -r f; do
  [ -f "$f" ] && printf '%s\n' "$f"
done
