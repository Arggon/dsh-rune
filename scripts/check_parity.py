#!/usr/bin/env python3
"""Validate the Rune parity ledger and the counts stated in the READMEs.

Parses docs/parity.md, checks every data row has exactly six columns
(#, Feature, Web, Desktop, Rune, Wave), that Web and Desktop hold
Yes/Partial/No/n/a, that Rune holds Yes/Partial/No, and that Wave is
non-empty. Prints the computed Yes/Partial/No counts and exits
non-zero on any malformed row or when the counts stated in a README
differ from the computed counts. By default both README.md and
README.zh.md are validated; --readme PATH validates a single file.
"""

import argparse
import re
import sys
from collections import Counter
from pathlib import Path

EXPECTED_COLUMNS = 6
RUNE_STATUSES = {"Yes", "Partial", "No"}
SOURCE_STATUSES = {"Yes", "Partial", "No", "n/a"}
ROW_NUMBER = re.compile(r"^\d+[a-z]?$")
COUNTS = re.compile(r"(\d+)\s+Yes\s*/\s*(\d+)\s+Partial\s*/\s*(\d+)\s+No")


def parity_rows(path):
    rows = []
    errors = []
    seen = set()
    for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if not cells or not ROW_NUMBER.match(cells[0]):
            continue
        if cells[0] in seen:
            errors.append(f"{path}:{lineno}: duplicate row number {cells[0]}")
        seen.add(cells[0])
        if len(cells) != EXPECTED_COLUMNS:
            errors.append(
                f"{path}:{lineno}: row {cells[0]} has {len(cells)} columns, "
                f"expected {EXPECTED_COLUMNS}"
            )
            continue
        number, feature, web, desktop, rune, wave = cells
        if not feature:
            errors.append(f"{path}:{lineno}: row {number} has an empty feature")
        if web not in SOURCE_STATUSES:
            errors.append(f"{path}:{lineno}: row {number} has invalid Web status {web!r}")
        if desktop not in SOURCE_STATUSES:
            errors.append(f"{path}:{lineno}: row {number} has invalid Desktop status {desktop!r}")
        if rune not in RUNE_STATUSES:
            errors.append(f"{path}:{lineno}: row {number} has invalid Rune status {rune!r}")
        if not wave:
            errors.append(f"{path}:{lineno}: row {number} has an empty wave")
        rows.append((number, rune))
    return rows, errors


def readme_counts(path):
    text = path.read_text(encoding="utf-8")
    found = COUNTS.findall(text)
    if len(found) != 1:
        return None, f"expected exactly one counts line in {path}, found {len(found)}"
    return tuple(int(value) for value in found[0]), None


def main(argv=None):
    script_dir = Path(__file__).resolve().parent
    rune_dir = script_dir.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--parity", type=Path, default=rune_dir / "docs" / "parity.md")
    parser.add_argument(
        "--readme",
        type=Path,
        default=None,
        help="validate only this README (default: README.md and README.zh.md)",
    )
    args = parser.parse_args(argv)
    readme_paths = (
        [args.readme]
        if args.readme is not None
        else [rune_dir / "README.md", rune_dir / "README.zh.md"]
    )

    errors = []
    for path in (args.parity, *readme_paths):
        if not path.is_file():
            print(f"error: missing file: {path}", file=sys.stderr)
            return 1

    rows, row_errors = parity_rows(args.parity)
    errors.extend(row_errors)
    if not rows:
        errors.append(f"{args.parity}: no data rows found")

    counts = Counter(status for _, status in rows)
    computed = (counts.get("Yes", 0), counts.get("Partial", 0), counts.get("No", 0))
    stated_by_readme = {}
    for readme_path in readme_paths:
        stated, counts_error = readme_counts(readme_path)
        if counts_error:
            errors.append(counts_error)
            continue
        stated_by_readme[readme_path] = stated
        if stated != computed:
            errors.append(
                f"{readme_path}: README counts {stated[0]} Yes / {stated[1]} Partial / {stated[2]} No "
                f"differ from parity counts {computed[0]} Yes / {computed[1]} Partial / {computed[2]} No"
            )

    print(f"{computed[0]} Yes / {computed[1]} Partial / {computed[2]} No across {len(rows)} rows")
    for readme_path, stated in stated_by_readme.items():
        print(f"{readme_path.name} counts: {stated[0]} Yes / {stated[1]} Partial / {stated[2]} No")
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    print("parity check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
