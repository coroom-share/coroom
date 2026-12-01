#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$(dirname "${BASH_SOURCE[0]}")/.."
"$here/files.sh" "$@" | python3 -c '
import re, sys

SLASH = {"rs", "kt", "kts", "c", "h", "inc", "js", "wgsl"}
HASH = {"sh", "bash", "ps1", "yml", "yaml", "toml", "py"}
ALLOWED = re.compile(r"(#!|#\s*(shellcheck|noqa|type:|yamllint|fmt:|pylint|syntax=|escape=)|#requires|(//|/\*)\s*(eslint|@ts-|ktlint|nolint|prettier|stylelint))", re.I)
RAW = re.compile(r"b?r(#*)\"")
HEREDOC = re.compile(r"<<(-?)\s*([\x27\"]?)([A-Za-z_][A-Za-z0-9_]*)\2")
CHAR = re.compile(r"\x27(\\.[^\x27\n]*|[^\x27\\\n])\x27")


def kind(path, text):
    name = path.rsplit("/", 1)[-1]
    if name == "Dockerfile" or name.endswith(".Dockerfile"):
        return "dockerfile"
    ext = name.rsplit(".", 1)[-1].lower() if "." in name[1:] else ""
    if ext in SLASH or ext in HASH or ext in {"css", "ftl"}:
        return ext
    first = text.split("\n", 1)[0]
    return "sh" if first.startswith("#!") and re.search(r"\b(ba|z|da)?sh\b", first) else None


def skip_string(src, i, quote, escapes=True, one_line=False):
    j, n = i + 1, len(src)
    while j < n and src[j] != quote:
        if one_line and src[j] == "\n":
            return j
        j += 2 if escapes and src[j] == "\\" else 1
    return min(j + 1, n)


def slash(src, ext):
    found, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i) and ext != "css":
            j = src.find("\n", i)
            j = n if j < 0 else j
            found.append((i, src[i:j]))
            i = j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            j = n if j < 0 else j + 2
            found.append((i, src[i:j]))
            i = j
        elif ext == "rs" and c in "rb" and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")) and RAW.match(src, i):
            m = RAW.match(src, i)
            end = "\"" + m.group(1)
            j = src.find(end, m.end())
            i = n if j < 0 else j + len(end)
        elif ext in {"kt", "kts"} and src.startswith("\"\"\"", i):
            j = src.find("\"\"\"", i + 3)
            i = n if j < 0 else j + 3
        elif c == "\"" or (c == "`" and ext == "js"):
            i = skip_string(src, i, c)
        elif c == "\x27":
            m = CHAR.match(src, i)
            i = m.end() if m else (i + 1 if ext == "rs" else skip_string(src, i, c))
        else:
            i += 1
    return found


def hashed(src, ext):
    found, i, n, prev, pending = [], 0, len(src), "\n", []
    loose = ext in {"yml", "yaml", "toml"}
    while i < n:
        c = src[i]
        if c == "\n" and pending:
            for dash, word in pending:
                while i < n:
                    j = src.find("\n", i + 1)
                    j = n if j < 0 else j
                    line = src[i + 1:j]
                    i = j
                    if (line.lstrip("\t") if dash else line) == word:
                        break
            pending, prev = [], "\n"
            continue
        if ext in {"sh", "bash"} and src.startswith("<<", i) and not src.startswith("<<<", i):
            m = HEREDOC.match(src, i)
            if m:
                pending.append((m.group(1), m.group(3)))
                i = m.end()
                continue
        if ext == "ps1" and src.startswith("<#", i):
            j = src.find("#>", i + 2)
            j = n if j < 0 else j + 2
            found.append((i, src[i:j]))
            i, prev = j, "#"
            continue
        if c == "#" and prev in " \t\n":
            j = src.find("\n", i)
            j = n if j < 0 else j
            found.append((i, src[i:j]))
            i = j
            continue
        if c in "\"\x27" and (not loose or prev in " \t\n:[{,=("):
            if ext == "py" and src.startswith(c * 3, i):
                j = src.find(c * 3, i + 3)
                i = n if j < 0 else j + 3
            else:
                i = skip_string(src, i, c, escapes=c == "\"" or ext == "py", one_line=loose)
            prev = c
            continue
        prev = c
        i += 1
    return found


def comments(src, ext):
    if ext in {"ftl", "dockerfile"}:
        return [(m.start(), m.group(0)) for m in re.finditer(r"(?m)^[ \t]*#.*$", src)]
    return slash(src, ext) if ext in SLASH | {"css"} else hashed(src, ext)


total, files = 0, set()
for path in sys.stdin.read().split("\n"):
    if not path:
        continue
    try:
        src = open(path, encoding="utf-8").read()
    except (UnicodeDecodeError, OSError):
        continue
    ext = kind(path, src)
    if ext is None:
        continue
    for at, text in comments(src, ext):
        text = text.strip()
        if ALLOWED.match(text) and (not text.startswith("#!") or at == 0):
            continue
        line = src.count("\n", 0, at) + 1
        print(f"{path}:{line}: {text.splitlines()[0][:80]}")
        total += 1
        files.add(path)
if total:
    print(f"{total} comments in {len(files)} files: move what they explain to docs/development/", file=sys.stderr)
    sys.exit(1)
'
