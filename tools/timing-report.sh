#!/usr/bin/env bash
set -uo pipefail

report="${1:?usage: tools/timing-report.sh REPORT}"
summary="${GITHUB_STEP_SUMMARY:-/dev/stdout}"

if [ ! -s "$report" ]; then
  echo "No timing test went over its threshold."
  echo "### Timing tests: all within their threshold" >> "$summary"
  exit 0
fi

count=$(wc -l < "$report" | tr -d ' ')
echo "$count timing warnings"
{
  echo "### Timing tests: $count over threshold"
  echo
  echo "They do not fail CI: they measure the machine as well as the code. Look into them if they repeat."
  echo
  echo "| Test | Where | Measured |"
  echo "|---|---|---|"
} >> "$summary"

while IFS=$'\t' read -r place test message; do
  file="${place%:*}"
  line="${place##*:}"
  file="${file//\\//}"
  data="${message//%/%25}"
  title="Timing threshold ($test)"
  title="${title//%/%25}"; title="${title//:/%3A}"; title="${title//,/%2C}"
  prop_file="${file//%/%25}"; prop_file="${prop_file//:/%3A}"; prop_file="${prop_file//,/%2C}"
  echo "::warning file=$prop_file,line=$line,title=$title::$data"
  echo "| \`$test\` | \`$file:$line\` | ${message//|/\\|} |" >> "$summary"
done < "$report"
exit 0
