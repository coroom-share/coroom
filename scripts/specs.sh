#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

crates() {
  cargo metadata --no-deps --format-version 1 --offline 2>/dev/null |
    python3 -c 'import json, sys
for p in json.load(sys.stdin)["packages"]:
    print(p["manifest_path"].rsplit("/", 1)[0])' |
    sed "s#^$PWD/##" | sort
}

spec_name() {
  case "$1" in
    apps/desktop) echo desktop ;;
    *) basename "$1" ;;
  esac
}

items() {
  git ls-files "$1/src" | grep -E '\.rs$' | grep -Ev '(^|/)tests(\.rs|/)' | while IFS= read -r f; do
    awk -v file="$f" '
      /^[[:space:]]*#\[cfg\(test\)\][[:space:]]*$/ { test = 1; next }
      test && /^[[:space:]]*mod [a-z_]+ *\{/ { exit }
      { test = 0 }
      match($0, /^[[:space:]]*pub ((const|async|unsafe|extern "C") )*(fn|struct|enum|trait|const|static|type|union|mod|macro) [A-Za-z_][A-Za-z0-9_]*/) {
        n = split(substr($0, RSTART, RLENGTH), w, " ")
        print w[n] "\t" file
      }
    ' "$f"
  done
}

commands() {
  git ls-files "$1/src" | grep -E '\.rs$' | while IFS= read -r f; do
    awk -v file="$f" '
      /derive\(.*Subcommand/ { sub_ = 1; next }
      sub_ && /^[[:space:]]*(pub(\([a-z]+\))? )?enum / { inside = 1; next }
      inside && /^}/ { inside = 0; sub_ = 0; next }
      inside && match($0, /^    [A-Z][A-Za-z0-9]*/) {
        name = substr($0, RSTART + 4, RLENGTH - 4)
        kebab = ""
        for (i = 1; i <= length(name); i++) {
          c = substr(name, i, 1)
          if (c ~ /[A-Z]/ && i > 1) kebab = kebab "-"
          kebab = kebab tolower(c)
        }
        print kebab "\t" file
      }
    ' "$f"
  done
}

if [ $# -gt 0 ]; then
  targets=("$@")
else
  mapfile -t targets < <(crates)
fi
missing=0
for dir in "${targets[@]}"; do
  name=$(spec_name "$dir")
  mapfile -t specs < <(git ls-files "docs/specs/$name.md" "docs/specs/$name")
  if [ ${#specs[@]} -eq 0 ]; then
    echo "$dir: no spec (expected docs/specs/$name.md or docs/specs/$name/)"
    missing=$((missing + 1))
    continue
  fi
  named=$(cat "${specs[@]}" | grep -oE "\`[^\`]+\`" | grep -oE '[A-Za-z_][A-Za-z0-9_-]*' | sort -u)
  gaps=$( { items "$dir"; commands "$dir"; } | sort -u | while IFS=$'\t' read -r item file; do
    grep -qxF -- "$item" <<<"$named" || printf '  %s (%s)\n' "$item" "$file"
  done)
  if [ -n "$gaps" ]; then
    count=$(grep -c . <<<"$gaps")
    echo "$dir: $count public items not named in docs/specs/$name*"
    echo "$gaps"
    missing=$((missing + count))
  fi
done
if [ "$missing" -gt 0 ]; then
  echo "$missing public items without a spec entry: name each one in its crate's docs/specs file" >&2
  exit 1
fi
