#!/usr/bin/env python3
"""Which `###` headings of a docs page have no counterpart on its site mirror?

A report, not a gate: it never fails. `check-site-doc-mirrors.py` makes every
`##` heading of a mirrored doc be claimed by a `data-doc` attribute, and stops
there, so a mirror can claim an area and still drop a whole sub-topic of it.
This lists the candidates.

It is a report because the relation it can see is weaker than the gate's. A
mirror is free to reword a heading, fold a sub-topic into a paragraph or a
table row, or split it, and none of that is drift. A `###` heading counts as
PRESENT when any of these holds for the mirror fragment:

  - an element `id`, or a `data-doc` / `data-doc-sub` value, equals the
    heading's GitHub slug (`data-doc-sub="slug[,slug]"` on any element is how
    a mirror says "this covers that sub-heading" when the words differ);
  - a heading, `<summary>`, `<dt>`, `<strong>`, `<b>` or `<th>` has the same
    words (case, punctuation and markup ignored);
  - every distinctive word of the heading (three letters or more, a short
    stop-list removed) appears in one heading / summary / dt of the mirror.

A mirror that is the tour half of a tour / `-internals` split is read together
with its internals page.

Anything else is listed as ABSENT: read it as "check that the mirror still
says this", not as a defect.

Usage:
    scripts/ci/doc-mirror-subheadings.py                 # counts per section + per page
    scripts/ci/doc-mirror-subheadings.py --list          # also name each absent heading
    scripts/ci/doc-mirror-subheadings.py --page tooling/verification-ladder
"""
from __future__ import annotations

import argparse
import importlib.util
import re
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]

_spec = importlib.util.spec_from_file_location("mirrors", REPO / "scripts/ci/check-site-doc-mirrors.py")
mirrors = importlib.util.module_from_spec(_spec)
sys.modules["mirrors"] = mirrors
_spec.loader.exec_module(mirrors)

STOP = {"the", "and", "for", "from", "with", "that", "this", "its", "are", "not", "how",
        "what", "why", "into", "over", "one", "two", "per", "each", "does", "has", "have"}
TAG_RE = re.compile(r"<[^>]+>")
LABEL_RE = re.compile(r"<(h[1-6]|summary|dt|strong|b|th)\b[^>]*>(.*?)</\1>", re.I | re.S)
HEAD_RE = re.compile(r"<(h[1-6]|summary|dt)\b[^>]*>(.*?)</\1>", re.I | re.S)
ID_RE = re.compile(r"""\bid\s*=\s*["']([^"']+)["']""")
CLAIM_RE = re.compile(r"""\bdata-doc(?:-sub)?\s*=\s*["']([^"']*)["']""")


def norm(text: str) -> str:
    text = TAG_RE.sub("", text)
    text = re.sub(r"&[a-z]+;|&#\d+;", " ", text)
    return re.sub(r"[^a-z0-9]+", " ", text.lower()).strip()


def words(text: str) -> set[str]:
    return {w for w in norm(text).split() if len(w) >= 3 and w not in STOP}


def sub_headings(md: str) -> list[tuple[str, str, str]]:
    """(parent `##` title, slug, title) for each `###` heading, fences skipped."""
    out, in_fence, parent = [], False, ""
    for line in md.splitlines():
        if mirrors.FENCE_RE.match(line.strip()):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if line.startswith("## ") and not line.startswith("### "):
            parent = line[3:].strip()
        elif line.startswith("### ") and not line.startswith("#### "):
            title = line[4:].strip()
            out.append((parent, mirrors.slug(title), title))
    return out


def absent(doc_rel: str, site_rel: str) -> tuple[int, list[tuple[str, str]]]:
    md = (REPO / doc_rel).read_text(encoding="utf-8")
    html = mirrors.mirror_html(site_rel)
    # A tour / internals split: the tour claims the `##` areas, the internals
    # page carries most of the sub-topics.
    internals = REPO / site_rel.replace(".html", "-internals.html")
    if internals.exists():
        html += internals.read_text(encoding="utf-8")
    subs = sub_headings(md)
    ids = set(ID_RE.findall(html))
    for claim in CLAIM_RE.findall(html):
        ids.update(c.strip() for c in claim.split(","))
    labels = {norm(m.group(2)) for m in LABEL_RE.finditer(html)}
    head_words = [words(m.group(2)) for m in HEAD_RE.finditer(html)]
    missing = []
    for parent, slug, title in subs:
        if slug in ids or norm(title) in labels:
            continue
        want = words(title)
        if want and any(want <= have for have in head_words):
            continue
        missing.append((parent, title))
    return len(subs), missing


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--list", action="store_true", help="name each absent heading")
    ap.add_argument("--page", help="one mirror, as section/page (implies --list)")
    args = ap.parse_args()

    per_section: dict[str, list[int]] = defaultdict(lambda: [0, 0, 0])
    rows = []
    for doc_rel, site_rel in mirrors.MIRRORS:
        key = site_rel.removeprefix("site/_content/").removesuffix(".html")
        if args.page and key != args.page.removesuffix(".html"):
            continue
        if not (REPO / doc_rel).exists() or not (REPO / site_rel).exists():
            continue
        total, missing = absent(doc_rel, site_rel)
        section = key.split("/", 1)[0] if "/" in key else "(top)"
        s = per_section[section]
        s[0] += 1
        s[1] += total
        s[2] += len(missing)
        rows.append((len(missing), total, key, doc_rel, missing))

    print(f"{'section':<12} {'mirrors':>7} {'### in docs':>12} {'absent':>7}")
    for section in sorted(per_section):
        n, total, miss = per_section[section]
        print(f"{section:<12} {n:>7} {total:>12} {miss:>7}")
    print()
    for miss, total, key, doc_rel, missing in sorted(rows, key=lambda r: (-r[0], r[2])):
        if not miss:
            continue
        print(f"{miss:>4} of {total:<4} {key}   <- {doc_rel}")
        if args.list or args.page:
            for parent, title in missing:
                print(f"         {parent}  >  {title}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
