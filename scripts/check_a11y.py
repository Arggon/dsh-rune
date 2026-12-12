#!/usr/bin/env python3
"""Accessibility guardrails for Rune UI builder chains.

Parses each builder chain in apps/rune/src/ui/**/*.rs at its surface:
a root call (for example el(), row(), button(t, ...), chip(t)) plus the
dot-calls chained directly on it. Calls nested inside an argument belong
to their own root chain and are checked there. Rules:

- (a) a chain with .on_press( needs .focusable(true) on the same chain,
  unless the root is a helper (button(...) and button_danger(...) in
  ui/dialogs/mod.rs, chip(...) in ui/composer.rs, action_button(...) in
  ui/automation.rs) whose own
  definition chains role, label, focusable, and press-on-return, so call
  sites inherit those semantics and only add on_press. Rule (c) also stays
  silent in a file that uses the framework focus_group roving mechanism.
- (b) a chain with .focusable(true) needs .label( on the same chain.
- (c) a chain with .role("tab") and no ArrowLeft/ArrowRight handling
  nearby is a warning only, until tab keyboard support lands.

Violations are allowed only through scripts/check_a11y_allowlist.json
(exact file, rule, and root-line snippet, with a reason). The checker
fails on an unallowlisted violation, on allowlist growth past its
recorded size, or on a stale exception. Regenerate with --write after an
intentional guardrail pass; shrink exceptions as surfaces are fixed.
"""

import argparse
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = re.compile(r"(?<![A-Za-z0-9_:.])([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)\(")
SKIP_ROOTS = {"format", "vec", "json", "some", "ok", "err", "if", "match", "while", "for", "return"}
HELPER_ROOTS = {"button", "button_danger", "chip", "action_button"}


def consume_parens(text, i):
    """Index just past the bracket group starting at i (string aware)."""
    depth = 0
    in_string = False
    escaped = False
    while i < len(text):
        ch = text[i]
        if in_string:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_string = False
        elif ch == '"':
            in_string = True
        elif ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return i


def surface_calls(text, root_end):
    """(name, args) pairs for the dot-calls chained directly on a root."""
    i = consume_parens(text, root_end - 1)
    calls = []
    while True:
        j = i
        while j < len(text) and text[j] in " \t\r\n":
            j += 1
        match = re.match(r"\.([A-Za-z_][A-Za-z0-9_]*)", text[j:]) if j < len(text) and text[j] == "." else None
        if not match:
            return calls
        k = j + match.end()
        args = ""
        if k < len(text) and text[k] == "(":
            end = consume_parens(text, k)
            args = text[k:end]
            k = end
        calls.append((match.group(1), args))
        i = k


def scan(ui_dir, rune_dir):
    violations = []
    warnings = []
    for path in sorted(ui_dir.rglob("*.rs")):
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        rel = str(path.relative_to(rune_dir))
        for match in ROOT.finditer(text):
            name = match.group(1)
            if name in SKIP_ROOTS:
                continue
            calls = surface_calls(text, match.end())
            if not calls:
                continue
            names = [call for call, _ in calls]
            lineno = text.count("\n", 0, match.start(1)) + 1
            snippet = lines[lineno - 1].strip()
            focusable_true = any(call == "focusable" and args == "(true)" for call, args in calls)
            if "on_press" in names and not focusable_true and name not in HELPER_ROOTS:
                violations.append({"file": rel, "rule": "a", "snippet": snippet, "line": lineno})
            if focusable_true and "label" not in names:
                violations.append({"file": rel, "rule": "b", "snippet": snippet, "line": lineno})
            if any(call == "role" and '"tab"' in args for call, args in calls):
                if "focus_group" not in text and "ArrowLeft" not in text and "ArrowRight" not in text:
                    warnings.append({"file": rel, "line": lineno, "root": name})
    return violations, warnings


def key_of(entry):
    return (entry["file"], entry["rule"], entry["snippet"])


def load_allowlist(path):
    if not path.is_file():
        return {"max_exceptions": 0, "exceptions": []}
    return json.loads(path.read_text(encoding="utf-8"))


def write_allowlist(path, violations, previous):
    reasons = {}
    for entry in previous.get("exceptions", []):
        reasons.setdefault(key_of(entry), []).append(entry.get("reason", ""))
    exceptions = []
    for violation in violations:
        bucket = reasons.get(key_of(violation), [])
        reason = bucket.pop(0) if bucket else "Not yet fixed; per-surface fix deferred (see parity row 117/118 ratchet)."
        exceptions.append({
            "file": violation["file"],
            "rule": violation["rule"],
            "snippet": violation["snippet"],
            "reason": reason,
        })
    data = {"max_exceptions": len(exceptions), "exceptions": exceptions}
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main(argv=None):
    script_dir = Path(__file__).resolve().parent
    rune_dir = script_dir.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ui", type=Path, default=rune_dir / "src" / "ui")
    parser.add_argument("--allowlist", type=Path, default=script_dir / "check_a11y_allowlist.json")
    parser.add_argument("--write", action="store_true", help="regenerate the allowlist from current violations")
    args = parser.parse_args(argv)
    if not args.ui.is_dir():
        print(f"error: missing ui directory: {args.ui}", file=sys.stderr)
        return 1

    violations, warnings = scan(args.ui, rune_dir)
    for warning in warnings:
        print(f"warning (c): {warning['file']}:{warning['line']}: tab role without nearby arrow-key handling")
    if args.write:
        write_allowlist(args.allowlist, violations, load_allowlist(args.allowlist))
        print(f"wrote {args.allowlist}: {len(violations)} exception(s)")
        return 0

    allowlist = load_allowlist(args.allowlist)
    allowed = Counter(key_of(entry) for entry in allowlist.get("exceptions", []))
    if len(allowlist.get("exceptions", [])) > allowlist.get("max_exceptions", 0):
        print(f"error: allowlist grew past {allowlist.get('max_exceptions', 0)} exceptions", file=sys.stderr)
        return 1
    errors = []
    used = Counter()
    for violation in violations:
        key = key_of(violation)
        if used[key] < allowed[key]:
            used[key] += 1
        else:
            errors.append(f"{violation['file']}:{violation['line']}: rule ({violation['rule']}) unallowlisted chain: {violation['snippet']}")
    for key, count in allowed.items():
        if used[key] < count:
            errors.append(f"{key[0]}: stale rule ({key[1]}) exception no longer matches: {key[2]}")
    print(f"{len(violations)} violation(s), {len(warnings)} tab warning(s); allowlist covers {len(allowlist.get('exceptions', []))} exception(s)")
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    print("a11y guardrail check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
