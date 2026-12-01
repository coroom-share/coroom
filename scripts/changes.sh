#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
base=${1:-}
declare -A areas=(
  [rust]='^(Cargo\.(toml|lock)|rust-toolchain\.toml|deny\.toml|clippy\.toml|rustfmt\.toml|\.config/|crates/|apps/|vendor/|fuzz/|tools/|scripts/test-shards\.sh|\.github/actions/rust/|\.github/workflows/checks\.yml)'
  [android]='^(Cargo\.lock|crates/|apps/android/|packaging/android/|\.github/workflows/android\.yml)'
  [flatpak]='^(packaging/flatpak/|packaging/icons/|tools/prune-cargo-target\.py|tools/flatpak-repo\.sh|\.github/actions/version/|\.github/workflows/flatpak\.yml)'
  [windows]='^(packaging/msix/|packaging/windows/|packaging/icons/|\.github/workflows/windows\.yml)'
  [driver]='^(drivers/windows-vhid/|crates/input/src/inject/windows_vhid\.rs|crates/input/tests/windows_driver\.rs|\.github/workflows/driver\.yml)'
  [image]='^(deploy/Dockerfile|\.dockerignore|\.github/workflows/server-image\.yml)'
)
if [ -z "$base" ] || ! git cat-file -e "$base^{commit}" 2>/dev/null || [ "$base" = 0000000000000000000000000000000000000000 ]; then
  for area in "${!areas[@]}"; do echo "$area=true"; done | sort
  exit 0
fi
changed=$(git diff --name-only "$base" HEAD)
for area in "${!areas[@]}"; do
  if grep -qE "${areas[$area]}" <<<"$changed"; then echo "$area=true"; else echo "$area=false"; fi
done | sort
