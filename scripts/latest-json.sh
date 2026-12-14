#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

if [ $# -ne 2 ]; then
  echo "usage: $0 VERSION DIR" >&2
  exit 2
fi
version=$1 dir=$2
repository=${GITHUB_REPOSITORY:-coroom-share/coroom}
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'
[[ $version =~ $semver ]] || { echo "not a version: $version" >&2; exit 1; }
[ -d "$dir" ] || { echo "not a folder: $dir" >&2; exit 1; }
base="https://github.com/$repository/releases"

entries=()
for path in "$dir"/*; do
  [ -f "$path" ] || continue
  name=${path##*/}
  [[ $name =~ ^[A-Za-z0-9][A-Za-z0-9._+-]*$ ]] || { echo "unsafe package name: $name" >&2; exit 1; }
  size=$(wc -c < "$path")
  sha=$(sha256sum -- "$path")
  entries+=("$(printf '    {"name": "%s", "url": "%s/download/v%s/%s", "size": %d, "sha256": "%s"}' \
    "$name" "$base" "$version" "$name" "$size" "${sha%% *}")")
done
[ ${#entries[@]} -gt 0 ] || { echo "no packages in $dir" >&2; exit 1; }

printf '{\n  "format": 1,\n  "version": "%s",\n  "url": "%s/tag/v%s",\n  "assets": [\n' \
  "$version" "$base" "$version"
last=$((${#entries[@]} - 1))
for i in "${!entries[@]}"; do
  if [ "$i" -lt "$last" ]; then printf '%s,\n' "${entries[$i]}"; else printf '%s\n' "${entries[$i]}"; fi
done
printf '  ]\n}\n'
