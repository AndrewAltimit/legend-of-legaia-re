#!/usr/bin/env python3
"""Which site doc pages carry the longest paragraphs?

A report, not a gate: it never fails. `check-doc-density.py` bounds the worst
line and the worst table cell; this ranks pages by how much of their prose sits
in blocks a reader has to hold in one breath, which is where a restyle pass
should start.

For every fragment under `site/_content/<section>/` it measures the visible
text of each `<p>`, `<li>`, `<dd>` and `<td>` (tags stripped, inline SVG
ignored) and prints, per page: the characters held in blocks over the
threshold, how many blocks are over it, how many are over the second
threshold, the longest block and the page's total text.

Usage:
    scripts/ci/doc-paragraph-report.py                    # every docs section
    scripts/ci/doc-paragraph-report.py tooling formats    # named sections
    scripts/ci/doc-paragraph-report.py --page tooling/ghidra.html
                                                          # list one page's long blocks
    scripts/ci/doc-paragraph-report.py --over 500 --far-over 900
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTENT = ROOT / "site" / "_content"
SECTIONS = ("subsystems", "formats", "reference", "tooling", "guides", "writeups")

SVG = re.compile(r"<svg\b.*?</svg>", re.S)
BLOCK = re.compile(r"<(p|li|dd|td)\b[^>]*>(.*?)</\1>", re.S)
TAG = re.compile(r"<[^>]+>")
SPACE = re.compile(r"\s+")


def visible(html: str) -> str:
    return SPACE.sub(" ", TAG.sub("", html)).strip()


def blocks(source: str) -> list[tuple[int, str, str]]:
    """(line number, tag, visible text) for each measured block."""
    out = []
    stripped = SVG.sub(lambda m: "\n" * m.group(0).count("\n"), source)
    for match in BLOCK.finditer(stripped):
        line = stripped.count("\n", 0, match.start()) + 1
        out.append((line, match.group(1), visible(match.group(2))))
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("sections", nargs="*", help=f"sections to scan (default: {' '.join(SECTIONS)})")
    parser.add_argument("--page", help="list one page's long blocks, path relative to site/_content")
    parser.add_argument("--over", type=int, default=600, help="a long block, in characters (default 600)")
    parser.add_argument("--far-over", type=int, default=1000, help="a very long block (default 1000)")
    args = parser.parse_args()

    if args.page:
        path = CONTENT / args.page
        if not path.is_file():
            print(f"no such fragment: {path}", file=sys.stderr)
            return 0
        for line, tag, text in blocks(path.read_text(encoding="utf-8")):
            if len(text) > args.over:
                print(f"{args.page}:{line} <{tag}> {len(text)} chars: {text[:110]}...")
        return 0

    rows = []
    for section in args.sections or SECTIONS:
        for path in sorted((CONTENT / section).glob("*.html")):
            source = path.read_text(encoding="utf-8")
            sizes = [len(text) for _, _, text in blocks(source)]
            long_ = [n for n in sizes if n > args.over]
            far = [n for n in sizes if n > args.far_over]
            total = len(visible(SVG.sub("", source)))
            rows.append((sum(long_), len(long_), len(far), max(sizes, default=0), total, f"{section}/{path.name}"))

    rows.sort(reverse=True)
    print(f"{'in long':>8} {'>' + str(args.over):>6} {'>' + str(args.far_over):>6} {'longest':>8} {'total':>8}  page")
    for in_long, n_long, n_far, longest, total, name in rows:
        print(f"{in_long:>8} {n_long:>6} {n_far:>6} {longest:>8} {total:>8}  {name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
