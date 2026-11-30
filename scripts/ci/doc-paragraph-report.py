#!/usr/bin/env python3
"""Which site doc pages carry the longest paragraphs?

A report, not a gate: it never fails. `check-doc-density.py` bounds the worst
line and the worst table cell; this ranks pages by how much of their prose sits
in blocks a reader has to hold in one breath, which is where a restyle pass
should start.

For every fragment under `site/_content/<section>/` it measures the visible
text of each `<p>`, `<li>`, `<dd>` and `<td>` (tags stripped, inline SVG
ignored). A block is an element's own text: a list item, a definition or a
cell that holds several `<p>`s counts as that many blocks, not as one. It
prints, per page: the characters held in blocks over the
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
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONTENT = ROOT / "site" / "_content"
SECTIONS = ("subsystems", "formats", "reference", "tooling", "guides", "writeups")

SVG = re.compile(r"<svg\b.*?</svg>", re.S)
TAG = re.compile(r"<[^>]+>")
SPACE = re.compile(r"\s+")
MEASURED = {"p", "li", "dd", "td"}


def visible(html: str) -> str:
    return SPACE.sub(" ", TAG.sub("", html)).strip()


class _Blocks(HTMLParser):
    """Text per measured element, each element holding only its OWN text.

    A list item, a definition or a cell that holds several `<p>`s is several
    blocks, one per paragraph: text inside a nested measured element belongs
    to that element, and the container keeps whatever sits directly in it.
    Counting the container whole ranked a well-split list item as one block
    of a thousand characters.
    """

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.open: list[list] = []  # [tag, line, text parts]
        self.out: list[tuple[int, str, str]] = []

    def handle_starttag(self, tag, attrs):
        if tag in MEASURED:
            if tag == "p" and self.open and self.open[-1][0] == "p":
                self._close()  # an unclosed <p> ends at the next one
            self.open.append([tag, self.getpos()[0], []])

    def handle_endtag(self, tag):
        if tag in MEASURED and any(entry[0] == tag for entry in self.open):
            while self.open[-1][0] != tag:
                self._close()
            self._close()

    def handle_data(self, data):
        if self.open:
            self.open[-1][2].append(data)

    def _close(self) -> None:
        tag, line, parts = self.open.pop()
        text = SPACE.sub(" ", "".join(parts)).strip()
        if text:
            self.out.append((line, tag, text))

    def close(self):
        super().close()
        while self.open:
            self._close()


def blocks(source: str) -> list[tuple[int, str, str]]:
    """(line number, tag, visible text) for each measured block."""
    stripped = SVG.sub(lambda m: "\n" * m.group(0).count("\n"), source)
    parser = _Blocks()
    parser.feed(stripped)
    parser.close()
    return sorted(parser.out)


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
