#!/usr/bin/env python3
"""Enforce the 800-line cap on Rune Rust source files.

Lists every apps/rune/src/**/*.rs file over the cap (path and line
count), prints the maximum line count, and exits non-zero while any
file exceeds the cap. Paths resolve from this script's location, so
the checker runs from any working directory.
"""

import argparse
import sys
from pathlib import Path


def count_lines(path):
    with path.open("rb") as handle:
        return sum(1 for _ in handle)


def display_path(path, base):
    try:
        return str(path.relative_to(base))
    except ValueError:
        return str(path)


def main(argv=None):
    script_dir = Path(__file__).resolve().parent
    rune_dir = script_dir.parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--src", type=Path, default=rune_dir / "src")
    parser.add_argument("--cap", type=int, default=800)
    args = parser.parse_args(argv)

    if not args.src.is_dir():
        print(f"error: missing source directory: {args.src}", file=sys.stderr)
        return 1

    base = rune_dir.parent.parent if rune_dir.name == "rune" else rune_dir.parent
    counted = []
    for path in sorted(args.src.rglob("*.rs")):
        counted.append((count_lines(path), path))
    if not counted:
        print(f"error: no .rs files found under {args.src}", file=sys.stderr)
        return 1

    over = sorted(
        ((count, path) for count, path in counted if count > args.cap),
        key=lambda item: (-item[0], str(item[1])),
    )
    maximum, maximum_path = max(counted, key=lambda item: item[0])

    for count, path in over:
        print(f"{display_path(path, base)}: {count} lines (over by {count - args.cap})")
    print(
        f"max: {display_path(maximum_path, base)}: {maximum} lines "
        f"across {len(counted)} files (cap {args.cap})"
    )
    if over:
        print(f"line cap check failed: {len(over)} file(s) over {args.cap} lines")
        return 1
    print(f"line cap check passed: all {len(counted)} files at or under {args.cap} lines")
    return 0


if __name__ == "__main__":
    sys.exit(main())
