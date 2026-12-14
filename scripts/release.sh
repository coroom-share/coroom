#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
export LC_ALL=C
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'
version() { awk '/^\[/ { p = ($0 == "[workspace.package]") } p && /^version *=/ { gsub(/.*= *"|"/, ""); print; exit }' Cargo.toml; }
latest() { git tag --merged HEAD 'v*' | sed 's/^v//' | grep -E "$semver" | sort -V | tail -1 || true; }
newer() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$1" ]; }
check() {
  local v last base=${1:-} failed=0
  v=$(version)
  [[ $v =~ $semver ]] || { echo "::error::the workspace version '$v' is not X.Y.Z"; exit 1; }
  last=$(latest)
  if [ -n "$last" ] && newer "$last" "$v"; then
    echo "::error::the workspace version $v is lower than the latest tag v$last"
    failed=1
  fi
  if [ -n "$base" ] && git cat-file -e "$base^{commit}" 2>/dev/null; then
    local prev sha a c
    prev=$(git log -1 --format=%ct "$base")
    while read -r sha a c; do
      for t in "$a" "$c"; do
        if [ "$t" -lt "$prev" ]; then
          echo "::error::commit $sha is dated before its parent"
          failed=1
        fi
        prev=$t
      done
    done < <(git log --reverse --format='%h %at %ct' "$base..HEAD")
  fi
  if ! grep -qF "releases/download/v$v/coroom-install.ps1 | iex" README.md; then
    echo "::error::README.md does not install v$v with coroom-install.ps1"
    failed=1
  fi
  echo "version $v (latest tag: ${last:-none})"
  return $failed
}
platforms=(x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu armv7-unknown-linux-gnueabihf)
graph() {
  if [ -n "${RELEASE_METADATA:-}" ]; then
    cat "$RELEASE_METADATA"
  else
    cargo metadata --format-version 1 --locked "${platforms[@]/#/--filter-platform=}"
  fi | jq -r '
    .workspace_root as $root
    | (.resolve.nodes | map({key: .id, value: [.deps[]
        | select(any(.dep_kinds[]; .kind != "dev")) | .pkg]}) | from_entries) as $deps
    | def reach: . as $seen | ([$seen[] | $deps[.][]?] + $seen | unique) as $next
        | if ($next | length) == ($seen | length) then $seen else $next | reach end;
    ([.packages[] | select(.name == "coroom-server") | .id] | reach) as $ids
    | .packages[] | select(.id as $id | $ids | index($id))
    | if .source == null then "path \(.manifest_path | ltrimstr($root + "/") | rtrimstr("/Cargo.toml"))"
      else "crate \(.name)" end'
}
locked() {
  git show "$1:Cargo.lock" 2>/dev/null | awk -v names="$2" '
    function flush() { if (name in want) print entry }
    BEGIN { n = split(names, list, "\n"); for (i = 1; i <= n; i++) want[list[i]] = 1 }
    /^\[\[package\]\]/ { flush(); name = ""; entry = ""; next }
    /^(name|version|source|checksum) = / { v = $3; gsub(/"/, "", v); if ($1 == "name") name = v; entry = entry " " v }
    END { flush() }' | sort
}
profile() { git show "$1:Cargo.toml" 2>/dev/null | awk '/^\[/ { p = ($0 == "[profile.release]") } p'; }
changed() {
  local from=$1 to=$2 paths crates
  [ -n "$from" ] || { echo true; return; }
  mapfile -t paths < <(sed -n 's/^path //p' <<<"$server_graph")
  crates=$(sed -n 's/^crate //p' <<<"$server_graph")
  if ! git diff --quiet "$from" "$to" -- "${paths[@]}" deploy/Dockerfile rust-toolchain.toml .cargo/config.toml ||
    [ "$(locked "$from" "$crates")" != "$(locked "$to" "$crates")" ] ||
    [ "$(profile "$from")" != "$(profile "$to")" ]; then
    echo true
  else
    echo false
  fi
}
image() {
  local v to=HEAD tag
  v=$(version)
  server_graph=$(graph)
  for tag in $(git tag --merged HEAD 'v*' | sed 's/^v//' | grep -E "$semver" | sort -rV); do
    [ "$(changed "v$tag" "$to")" = true ] && break
    v=$tag to=v$tag
  done
  echo "$v"
}
status() {
  local v last
  v=$(version)
  last=$(latest)
  echo "version=$v"
  if [ -z "$last" ] || newer "$v" "$last"; then
    echo "publish=true"
    server_graph=$(graph)
    echo "server=$(changed "${last:+v$last}" HEAD)"
  else
    echo "publish=false"
    echo "server=false"
    echo "version $v is not newer than v$last: nothing is published" >&2
  fi
}
notes() {
  local v last image server
  v=$(version)
  last=$(latest)
  image=$(image)
  server="\`docker pull ghcr.io/${GITHUB_REPOSITORY_OWNER:-coroom-share}/coroom-server:$image\`"
  [ "$image" = "$v" ] || server="no changes since $image, whose image still applies (also \`latest\`): $server"
  cat <<NOTES
## Coroom $v

### Packages

- **Linux**: \`coroom-$v-x86_64.flatpak\` (\`flatpak install --user coroom-$v-x86_64.flatpak\`); the repository's public key is \`coroom.gpg\`.
- **Windows**: in PowerShell, \`irm https://github.com/coroom-share/coroom/releases/download/v$v/coroom-install.ps1 | iex\` installs it for the user (no administrator; run it again to update); or the portable \`coroom-$v-windows-x64.zip\`, which updates itself, or \`coroom-$v-x64.msix\`, signed by \`CN=Coroom\` (public certificate: \`coroom.cer\`).
- **Android** (9 or later, guest): \`coroom-$v-android.apk\`.
- **Server**: $server.
- **Virtual gamepad driver** (Windows 10 22H2 or 11, x64 or ARM64): \`coroomvhid-$v-x64.zip\` or \`coroomvhid-$v-ARM64.zip\`; install with \`install.ps1\` from an administrator console.
- \`SHA256SUMS\` is signed with Sigstore (\`SHA256SUMS.sigstore.json\`); \`sbom.spdx.json\` lists the dependencies.

### Changes${last:+ since v$last}

NOTES
  git log --no-merges --format='- %s (%h)' "${last:+v$last..}HEAD"
}
case "${1:-}" in
  version) version ;;
  check) check "${2:-}" ;;
  status) status ;;
  notes) notes ;;
  image) image ;;
  *) echo "usage: release.sh version | check [BASE] | status | notes | image" >&2; exit 2 ;;
esac
