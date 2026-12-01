#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
declare -A shards=(
  [1]="coroom"
  [2]="coroom-transport coroom-audio coroom-input"
  [3]="coroom-server coroom-session coroom-crypto coroom-proto coroom-codec coroom-capture coroom-render coroom-ui coroom-testkit coroom-android coroom-vhci-attach"
)
export LC_ALL=C
packages() { awk '/^\[/ { p = ($0 == "[package]") } p && /^name *=/ { gsub(/.*= *"|"/, ""); print }' crates/*/Cargo.toml apps/*/Cargo.toml | sort; }
linux() { [ "$(uname -s)" = Linux ]; }
nextest() {
  local args=()
  for p in $1; do args+=(-p "$p"); done
  cargo nextest run --locked --profile ci "${args[@]}"
}
extra_3() {
  cargo test --workspace --doc --locked
  linux || return 0
  cargo test -p coroom-crypto --features pq-sign --locked
  cargo test --release -p coroom-crypto --locked -- --ignored --nocapture
  cargo check --manifest-path fuzz/Cargo.toml --target-dir target --bins --locked
  cargo test -p coroom-server --features fuzzing --test fuzzing_harness --locked
}
netem() {
  sudo modprobe sch_netem || true
  if ! sudo tools/netem.sh apply; then
    echo "::warning::the runner kernel has no sch_netem; netem tests skipped"
    return 0
  fi
  local status=0
  cargo test -p coroom-transport --locked -- netem --nocapture || status=$?
  cargo test -p coroom --test remote --locked -- netem --nocapture || status=$?
  cargo test -p coroom --test matrix --locked -- --ignored netem_matrix --nocapture || status=$?
  sudo tools/netem.sh clear
  return $status
}
case "${1:-}" in
  list) for n in $(printf '%s\n' "${!shards[@]}" | sort -n); do echo "$n: ${shards[$n]}"; done ;;
  json) printf '%s\n' "${!shards[@]}" | sort -n | jq -cRs 'split("\n") | map(select(. != ""))' ;;
  check)
    missing=$(comm -23 <(packages) <(printf '%s\n' "${shards[@]}" | tr ' ' '\n' | sort -u))
    unknown=$(comm -13 <(packages) <(printf '%s\n' "${shards[@]}" | tr ' ' '\n' | sort -u))
    [ -z "$missing" ] || echo "packages in no shard: $missing" >&2
    [ -z "$unknown" ] || echo "shards name unknown packages: $unknown" >&2
    [ -z "$missing$unknown" ] ;;
  run)
    n=${2:?usage: test-shards.sh run N}
    [ -n "${shards[$n]:-}" ] || { echo "no shard $n" >&2; exit 2; }
    nextest "${shards[$n]}"
    if declare -F "extra_$n" >/dev/null; then "extra_$n"; fi ;;
  netem) netem ;;
  *) echo "usage: test-shards.sh list | json | check | run N | netem" >&2; exit 2 ;;
esac
