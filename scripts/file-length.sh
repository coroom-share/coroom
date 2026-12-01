#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$(dirname "${BASH_SOURCE[0]}")/.."
max=200
skip='(^|/)(LICENSE[^/]*|[^/]*\.lock|cargo-sources\.json)$'
over=0
while IFS= read -r f; do
  [[ $f =~ $skip ]] && continue
  grep -Iq . "$f" || continue
  n=$(awk 'END { print NR }' "$f")
  if [ "$n" -gt "$max" ]; then
    printf '%6d %s\n' "$n" "$f"
    over=$((over + 1))
  fi
done < <("$here/files.sh" "$@")
if [ "$over" -gt 0 ]; then
  echo "$over files over $max lines: split them by responsibility" >&2
  exit 1
fi
