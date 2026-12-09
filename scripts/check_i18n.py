#!/usr/bin/env python3
"""Ratchet for unlocalized user-visible literals in the Rune UI.

Scans apps/rune/src/ui/**/*.rs for string literals passed directly to
text(...), button(theme, ...), .label(...), and .placeholder(...), plus
format!(...) literals in those positions. A literal with no letter is a
symbol (for example "-" or "+") and is not flagged. Hits are allowed only
through scripts/check_i18n_allowlist.json: a global literal list (brand
names), plus one entry per not-yet-extracted file recording its exact
literals. The checker fails on a hit in a non-allowlisted file, a new
literal in an allowlisted file, allowlist growth past its recorded size,
or a stale entry (the ratchet only shrinks). Regenerate the allowlist
with --write after an intentional extraction pass.
"""

import argparse
import json
import re
import sys
from pathlib import Path

PATTERNS = ("text(", "button(", ".label(", ".placeholder(")
LETTER = re.compile(r"[A-Za-z\u4e00-\u9fff]")


def read_literal(text, i):
    """Decode the Rust string literal at i; return (value, end) or None."""
    if i >= len(text) or text[i] != '"':
        return None
    out = []
    j = i + 1
    while j < len(text):
        ch = text[j]
        if ch == "\\" and j + 1 < len(text):
            nxt = text[j + 1]
            out.append({"n": "\n", "t": "\t", "r": "\r"}.get(nxt, nxt))
            j += 2
        elif ch == '"':
            return "".join(out), j + 1
        else:
            out.append(ch)
            j += 1
    return None


def skip_ws(text, i):
    while i < len(text) and text[i] in " \t\r\n":
        i += 1
    return i


def skip_first_arg(text, i):
    """Skip a button(theme, ...) first argument to its top-level comma."""
    depth = 0
    while i < len(text):
        ch = text[i]
        if ch == '"':
            got = read_literal(text, i)
            i = got[1] if got else i + 1
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            if depth == 0:
                return i
            depth -= 1
        elif ch == "," and depth == 0:
            return i + 1
        i += 1
    return i


def literal_at(text, i):
    """The literal a call argument starts with, unwrapping format!(...)."""
    i = skip_ws(text, i)
    if text.startswith("format!(", i):
        return literal_at(text, i + len("format!("))
    got = read_literal(text, i)
    return got[0] if got else None


def hits_in(text):
    found = []
    for pattern in PATTERNS:
        start = 0
        while True:
            at = text.find(pattern, start)
            if at < 0:
                break
            start = at + len(pattern)
            # Do not match longer identifiers ending in the pattern name,
            # for example context( or text_input( for text(.
            if pattern == "text(" and at > 0 and (text[at - 1].isalnum() or text[at - 1] == "_"):
                continue
            arg = at + len(pattern)
            if pattern == "button(":
                arg = skip_first_arg(text, arg)
            value = literal_at(text, arg)
            if value is not None and LETTER.search(value):
                found.append(value)
    return found


def collect(ui_dir):
    per_file = {}
    for path in sorted(ui_dir.rglob("*.rs")):
        values = hits_in(path.read_text(encoding="utf-8"))
        if values:
            per_file[path] = sorted(set(values))
    return per_file


def load_allowlist(path):
    if not path.is_file():
        return {"max_files": 0, "global_literals": [], "files": {}}
    return json.loads(path.read_text(encoding="utf-8"))


def write_allowlist(path, per_file, rune_dir, previous):
    files = {}
    for file_path, literals in sorted(per_file.items()):
        rel = str(file_path.relative_to(rune_dir))
        old = previous.get("files", {}).get(rel, {})
        files[rel] = {
            "reason": old.get("reason", "Not yet extracted; ratchet shrinks as surfaces move to the catalog (parity row 38)."),
            "literals": literals,
        }
    data = {
        "max_files": len(files),
        "global_literals": previous.get("global_literals", [
            {"literal": "DSH Rune", "reason": "brand name; never translated"},
        ]),
        "files": files,
    }
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main(argv=None):
    script_dir = Path(__file__).resolve().parent
    rune_dir = script_dir.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ui", type=Path, default=rune_dir / "src" / "ui")
    parser.add_argument("--allowlist", type=Path, default=script_dir / "check_i18n_allowlist.json")
    parser.add_argument("--write", action="store_true", help="regenerate the allowlist from current hits")
    args = parser.parse_args(argv)
    if not args.ui.is_dir():
        print(f"error: missing ui directory: {args.ui}", file=sys.stderr)
        return 1

    per_file = collect(args.ui)
    if args.write:
        write_allowlist(args.allowlist, per_file, rune_dir, load_allowlist(args.allowlist))
        print(f"wrote {args.allowlist}: {len(per_file)} file(s) allowlisted")
        return 0

    allowlist = load_allowlist(args.allowlist)
    global_literals = {row["literal"] for row in allowlist.get("global_literals", [])}
    allowed_files = allowlist.get("files", {})
    errors = []
    if len(allowed_files) > allowlist.get("max_files", 0):
        errors.append(
            f"allowlist grew: {len(allowed_files)} files over the recorded "
            f"{allowlist.get('max_files', 0)} (ratchet only shrinks)"
        )
    seen_files = set()
    for file_path, literals in sorted(per_file.items()):
        rel = str(file_path.relative_to(rune_dir))
        seen_files.add(rel)
        entry = allowed_files.get(rel)
        unallowed = [value for value in literals if value not in global_literals]
        if entry is None:
            if unallowed:
                errors.append(f"{rel}: unallowlisted literals {unallowed}")
            continue
        stale_new = [value for value in unallowed if value not in entry.get("literals", [])]
        if stale_new:
            errors.append(f"{rel}: new literals not in the allowlist {stale_new}")
        stale_gone = [value for value in entry.get("literals", []) if value not in literals]
        if stale_gone:
            errors.append(f"{rel}: allowlisted literals no longer present {stale_gone} (shrink the ratchet)")
    for rel in sorted(set(allowed_files) - seen_files):
        errors.append(f"{rel}: allowlisted file has no hits left (shrink the ratchet)")

    total = sum(len(values) for values in per_file.values())
    print(f"{len(per_file)} ui file(s) with unlocalized literals ({total} distinct literals); "
          f"allowlist covers {len(allowed_files)} file(s)")
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    print("i18n literal check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
