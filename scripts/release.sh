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
status() {
  local v last
  v=$(version)
  last=$(latest)
  echo "version=$v"
  if [ -z "$last" ] || newer "$v" "$last"; then
    echo "publish=true"
  else
    echo "publish=false"
    echo "version $v is not newer than v$last: nothing is published" >&2
  fi
}
notes() {
  local v last
  v=$(version)
  last=$(latest)
  cat <<NOTES
## Coroom $v

### Packages

- **Linux**: \`coroom-$v-x86_64.flatpak\` (\`flatpak install --user coroom-$v-x86_64.flatpak\`); the repository's public key is \`coroom.gpg\`.
- **Windows**: in PowerShell, \`irm https://github.com/coroom-share/coroom/releases/download/v$v/coroom-install.ps1 | iex\` installs it for the user (no administrator; run it again to update); or the portable \`coroom-$v-windows-x64.zip\`, which updates itself, or \`coroom-$v-x64.msix\`, signed by \`CN=Coroom\` (public certificate: \`coroom.cer\`).
- **Android** (9 or later, guest): \`coroom-$v-android.apk\`.
- **Server**: \`docker pull ghcr.io/${GITHUB_REPOSITORY_OWNER:-coroom-share}/coroom-server:$v\`.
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
  *) echo "usage: release.sh version | check [BASE] | status | notes" >&2; exit 2 ;;
esac
