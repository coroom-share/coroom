#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
work=$(mktemp -d)
meta=$(mktemp)
trap 'rm -rf "$work" "$meta"' EXIT
cd "$work"
failed=0

expect() {
  if [ "$3" = "$2" ]; then
    echo "ok - $1"
  else
    echo "FAIL - $1: expected '$2', got '$3'"
    failed=1
  fi
}
contains() {
  if grep -qF -- "$2" <<<"$3"; then echo "ok - $1"; else echo "FAIL - $1: no '$2'"; failed=1; fi
}
release() { RELEASE_METADATA=$meta scripts/release.sh "$@"; }
server() { release status 2>/dev/null | sed -n 's/^server=//p'; }
commit() { git add -A && git commit -qm "$1"; }
bump() { sed -i "s/^version = \"[0-9.]*\"$/version = \"$1\"/" Cargo.toml && commit "Release $1"; }
lock() { sed -i "/^name = \"$1\"/,/^checksum/ s/^checksum = .*/checksum = \"$2\"/" Cargo.lock; }
released() { git tag "v$1" && bump "$2"; }
edit() { echo "$2" >>"$1" && commit "Change $1"; }

git init -q -b master
git config user.name test
git config user.email test@example.com
mkdir -p scripts deploy apps/server/src apps/desktop/src crates/proto/src crates/testkit/src
cp "$root/scripts/release.sh" scripts/
printf '[workspace]\nresolver = "3"\n\n[workspace.package]\nversion = "1.0.0"\n\n[profile.release]\nlto = true\n' >Cargo.toml
for crate in serde windows; do
  printf '[[package]]\nname = "%s"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "aa"\n\n' "$crate" >>Cargo.lock
done
for file in apps/server/src/main.rs apps/desktop/src/main.rs crates/proto/src/lib.rs crates/testkit/src/lib.rs deploy/Dockerfile rust-toolchain.toml; do
  echo start >"$file"
done
commit "Start"
package() { printf '{"id": "%s", "name": "%s", "source": %s, "manifest_path": "%s/%s/Cargo.toml"}' "$1" "$1" "$2" "$work" "$3"; }
dep() { printf '{"pkg": "%s", "dep_kinds": [{"kind": %s}]}' "$1" "$2"; }
cat >"$meta" <<JSON
{"workspace_root": "$work",
 "packages": [$(package coroom-server null apps/server), $(package coroom-desktop null apps/desktop),
   $(package coroom-proto null crates/proto), $(package coroom-testkit null crates/testkit),
   $(package serde '"registry+https://github.com/rust-lang/crates.io-index"' x),
   $(package windows '"registry+https://github.com/rust-lang/crates.io-index"' x)],
 "resolve": {"nodes": [
   {"id": "coroom-server", "deps": [$(dep coroom-proto null), $(dep coroom-testkit '"dev"')]},
   {"id": "coroom-proto", "deps": [$(dep serde '"build"')]},
   {"id": "coroom-desktop", "deps": [$(dep coroom-proto null), $(dep windows null)]},
   {"id": "coroom-testkit", "deps": [$(dep windows null)]},
   {"id": "serde", "deps": []}, {"id": "windows", "deps": []}]}}
JSON

expect "without a previous release the server changed" true "$(server)"
released 1.0.0 1.1.0
expect "a version bump alone does not change the server" false "$(server)"
edit apps/desktop/src/main.rs desktop
expect "a crate outside the server graph does not count" false "$(server)"
edit crates/testkit/src/lib.rs testkit
expect "a dev-dependency of the server does not count" false "$(server)"
lock windows bb && commit "Update windows"
expect "a package outside the server graph does not count" false "$(server)"
notes=$(release notes)
contains "skipped image: the notes point to the last server image" "no changes since 1.0.0" "$notes"
contains "skipped image: the pull command names it" "coroom-server:1.0.0\`" "$notes"
expect "the image that applies is the last one that changed" 1.0.0 "$(release image)"
edit crates/proto/src/lib.rs proto
expect "a workspace crate in the server graph changes it" true "$(server)"
notes=$(release notes)
contains "built image: the notes pull this version" "coroom-server:1.1.0\`." "$notes"
expect "the image is this version" 1.1.0 "$(release image)"
released 1.1.0 1.2.0
lock serde bb && commit "Update serde"
expect "a package in the server graph changes it" true "$(server)"
released 1.2.0 1.3.0
edit deploy/Dockerfile docker
expect "the Dockerfile changes it" true "$(server)"
released 1.3.0 1.4.0
sed -i 's/^lto = true/lto = "fat"/' Cargo.toml && commit "Change the release profile"
expect "the release profile changes it" true "$(server)"
released 1.4.0 1.5.0
released 1.5.0 1.6.0
expect "unchanged releases point back to the last change" 1.4.0 "$(release image)"
exit "$failed"
