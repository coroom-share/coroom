#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
desktop=apps/desktop
android=packaging/android/app/src/main
source_lang=en
problems=0
report() { printf '%s\n' "$1"; problems=$((problems + 1)); }

ftl_ids() { grep -hoE '^[a-zA-Z][a-zA-Z0-9_-]*[[:space:]]*=' "$@" 2>/dev/null | sed 's/[[:space:]]*=$//' | sort -u; }
xml_ids() { grep -hoE '<(string|plurals|string-array) name="[^"]+"' "$@" 2>/dev/null | sed 's/.*name="//; s/"$//' | sort -u; }
xml_translatable() { grep -hE '<(string|plurals|string-array) name="[^"]+"' "$@" 2>/dev/null | grep -v 'translatable="false"' | sed -E 's/.*name="([^"]+)".*/\1/' | sort -u; }
compare() {
  local what=$1 expected=$2 actual=$3
  comm -23 <(printf '%s\n' "$expected") <(printf '%s\n' "$actual") | sed '/^$/d' | while IFS= read -r id; do printf '%s: missing %s\n' "$what" "$id"; done
  comm -13 <(printf '%s\n' "$expected") <(printf '%s\n' "$actual") | sed '/^$/d' | while IFS= read -r id; do printf '%s: not in the source catalog %s\n' "$what" "$id"; done
}

while IFS= read -r line; do report "$line"; done < <(
  src="$desktop/locales/$source_lang"
  if [ ! -d "$src" ]; then
    echo "$src: the English source catalogs are missing"
  else
    for dir in "$desktop"/locales/*/; do
      lang=$(basename "$dir")
      [ "$lang" = "$source_lang" ] && continue
      for f in "$src"/*.ftl; do
        name=$(basename "$f")
        [ -f "$dir$name" ] || { echo "$dir$name: missing translation of $f"; continue; }
        compare "$dir$name" "$(ftl_ids "$f")" "$(ftl_ids "$dir$name")"
      done
    done
    code=$(grep -rhoE '\bt!\(\s*"[a-z][a-z0-9-]*"' "$desktop/src" | sed 's/.*"\(.*\)"/\1/' | sort -u)
    known=$(ftl_ids "$src"/*.ftl)
    comm -23 <(printf '%s\n' "$code") <(printf '%s\n' "$known") | sed '/^$/d; s/^/desktop: t!() id not in the catalog: /'
    for id in $known; do
      grep -rqF "\"$id\"" "$desktop/src" || echo "desktop: unused catalog id: $id"
    done
  fi
  grep -rnE '\b(text|button|text_input|tooltip|checkbox|toggler)\(\s*"[^"]*[[:alpha:]]{2}' "$desktop/src/ui" \
    | sed 's/^/desktop: loose string: /' || true

  strings="$android/res/values/strings.xml"
  if [ -f "$strings" ]; then
    base=$(xml_ids "$android"/res/values/*.xml)
    for dir in "$android"/res/values-*/; do
      ls "$dir"strings*.xml >/dev/null 2>&1 || continue
      compare "$dir" "$(xml_translatable "$android"/res/values/*.xml)" "$(xml_ids "$dir"strings*.xml)"
    done
    ls -d "$android"/res/values-es >/dev/null 2>&1 || echo "$android/res/values-es: the Spanish translation is missing"
    used=$(grep -rhoE '(R\.(string|plurals|array)\.|@string/|@plurals/)[a-z_0-9]+' "$android" | sed 's/.*[./]//' | sort -u)
    comm -23 <(printf '%s\n' "$base") <(printf '%s\n' "$used") | sed '/^$/d; s/^/android: unused string: /'
    grep -rnE '(\bText\(\s*"[^"]*[[:alpha:]]{2}|contentDescription\s*=\s*"[^"]*[[:alpha:]]{2})' "$android/kotlin" --include='*.kt' \
      | sed 's/^/android: loose string: /' || true
    grep -rnE 'android:(text|hint|contentDescription)="[^@]' "$android/res" --include='*.xml' \
      | sed 's/^/android: loose string: /' || true
  fi
)
if [ "$problems" -gt 0 ]; then
  echo "$problems translation problems" >&2
  exit 1
fi
