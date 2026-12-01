#!/usr/bin/env bash
command=$(python3 -c 'import json, sys; print(json.load(sys.stdin).get("tool_input", {}).get("command", ""))')
case "$command" in
  *"git push"* | *"git -c"*" push"*) ;;
  *) exit 0 ;;
esac
root=$(git -C "${CLAUDE_PROJECT_DIR:-.}" rev-parse --show-toplevel 2>/dev/null) || exit 0
if ! output=$("$root/tools/check-locks.sh" 2>&1); then
  printf 'Push blocked: a lock file is out of date.\n%s\nRun tools/check-locks.sh --fix, commit the lock and push again.\n' "$output" >&2
  exit 2
fi
