#!/usr/bin/env python3
"""Internal link checker for the generated static site.

Scans every generated page under site/ (skipping the _content/ fragments,
which mirror the same hrefs) and validates:

  - relative href/src targets resolve to a file that exists under site/
  - fragment links (`page.html#anchor` and bare `#anchor`) point at an
    element id that exists in the target page
  - a page that keeps old anchors for sections now elsewhere (`data-moved`)
    loads js/moved-ids.js, which leads an old link to the new page
  - a page that was merged into another (`REDIRECTS` in site/_gen.py) is a
    small redirect page (`<html data-redirect>`): every place it leads to
    exists, and no page of the site still links to the old address

  - the index page of a technical section links every page the sidebar lists in
    that section, companions included;
  - the sidebar `NAV` in site/js/layout.js and the page table `PAGES` in
    site/_gen.py agree: every NAV href is a page the generator writes, and
    every generated page has a NAV entry. The sidebar, prev / next and the
    search index are all built from NAV at runtime, so a page missing from it
    is an orphan no generated link points at, and a NAV href the generator
    never writes is a dead sidebar row - neither shows up as an href in the
    generated HTML, which is all the scan above can see.

External links (http/https/mailto/data/javascript) are out of scope - this
is the "no broken internal navigation" gate, not a crawler.

Usage:
    python3 scripts/ci/check-site-links.py            # full scan, verbose
    python3 scripts/ci/check-site-links.py --quiet    # violations only

Exit status is non-zero when any violation is found, so it can run as a
gate (site/_gen.py invokes it after regenerating; the pre-commit hook runs
it when staged changes touch site/).
"""
from __future__ import annotations

import argparse
import ast
import posixpath
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
SITE = REPO_ROOT / "site"

# Directories under site/ that are inputs, not published pages.
SKIP_DIRS = {"_content"}

EXTERNAL_SCHEMES = ("http:", "https:", "mailto:", "data:", "javascript:")


class _LinkParser(HTMLParser):
    """Collect (attr, value, line) link targets + element ids of one page."""

    def __init__(self) -> None:
        super().__init__()
        self.links: list[tuple[str, str, int]] = []
        self.ids: set[str] = set()
        self.moved = False
        self.redirect = False

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        line = self.getpos()[0]
        self.moved = self.moved or any(name == "data-moved" for name, _value in attrs)
        self.redirect = self.redirect or (tag == "html" and any(name == "data-redirect" for name, _value in attrs))
        for name, value in attrs:
            if value is None:
                continue
            if name in ("href", "src"):
                self.links.append((name, value, line))
            elif name == "id":
                self.ids.add(value)
            elif name == "name" and tag == "a":
                self.ids.add(value)


def _parse(path: Path) -> _LinkParser:
    parser = _LinkParser()
    parser.feed(path.read_text(encoding="utf-8", errors="replace"))
    return parser


def _index_violations() -> list[str]:
    """Pages of a section that its index page does not link."""
    out: list[str] = []
    for section in ("subsystems", "formats", "tooling", "reference"):
        index = SITE / "_content" / section / "index.html"
        linked = {
            posixpath.normpath(posixpath.join(section, value.split("#")[0]))
            for kind, value, _line in _parse(index).links
            if kind == "href" and "://" not in value
        }
        js = (SITE / "js" / "layout.js").read_text(encoding="utf-8")
        start = js.index(f"    label: '{section}',")
        for href, key in NAV_ITEM.findall(js[start:js.index("\n    ],", start)]):
            if key != f"{section}/index" and href not in linked:
                out.append(f"site/_content/{section}/index.html: does not link '{href}', which the sidebar lists in this section")
    return out


NAV_ITEM = re.compile(r"\{\s*href:\s*'([^']+)'[^}]*?\bkey:\s*'([^']+)'")


def _nav_items() -> list[tuple[str, str]]:
    """(href, key) of every page row in layout.js's NAV (subheads have no key)."""
    js = (SITE / "js" / "layout.js").read_text(encoding="utf-8")
    start = js.index("const NAV = [")
    end = js.index("\n];", start)
    return NAV_ITEM.findall(js[start:end])


def _gen_pages() -> list[tuple[str, str]]:
    """(out_path, active_key) of every page site/_gen.py writes."""
    tree = ast.parse((SITE / "_gen.py").read_text(encoding="utf-8"))
    for node in tree.body:
        target = node.target if isinstance(node, ast.AnnAssign) else (
            node.targets[0] if isinstance(node, ast.Assign) else None)
        if getattr(target, "id", None) == "PAGES":
            return [(row[0], row[2]) for row in ast.literal_eval(node.value)]
    raise SystemExit("site/_gen.py: no PAGES table found")


def _nav_violations() -> list[str]:
    nav = _nav_items()
    pages = _gen_pages()
    written = {out for out, _key in pages}
    nav_keys = {key for _href, key in nav}
    out: list[str] = []
    for href, key in nav:
        if href not in written:
            out.append(f"site/js/layout.js: NAV row '{key}' links '{href}', which site/_gen.py never writes")
    for page, key in pages:
        if key not in nav_keys:
            out.append(f"site/_gen.py: page '{page}' (key '{key}') has no NAV entry - an orphan the sidebar never lists")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--quiet", action="store_true", help="print violations only")
    args = ap.parse_args()

    pages = [
        p
        for p in sorted(SITE.rglob("*.html"))
        if not any(part in SKIP_DIRS for part in p.relative_to(SITE).parts)
    ]
    parsed: dict[Path, _LinkParser] = {p: _parse(p) for p in pages}

    violations: list[str] = _index_violations()
    checked = 0
    for page, doc in parsed.items():
        rel_page = page.relative_to(REPO_ROOT)
        if doc.moved and not any("js/moved-ids.js" in raw for _attr, raw, _line in doc.links):
            violations.append(f"{rel_page}: keeps moved anchors but does not load js/moved-ids.js")
        for _attr, raw, line in doc.links:
            target = raw.strip()
            if not target or target.startswith(EXTERNAL_SCHEMES) or target.startswith("//"):
                continue
            split = urlsplit(target)
            frag = split.fragment
            path_part = unquote(split.path)
            checked += 1

            if not path_part:
                # Bare fragment: anchor in this same page.
                if frag and frag not in doc.ids:
                    violations.append(f"{rel_page}:{line}: missing anchor '#{frag}' (in-page)")
                continue

            resolved = (page.parent / path_part).resolve()
            if resolved.is_dir():
                resolved = resolved / "index.html"
            if not resolved.is_relative_to(SITE):
                # Resolves to a repo file outside site/ - exists locally, but
                # the deployed site serves only site/, so it 404s in production.
                violations.append(
                    f"{rel_page}:{line}: link escapes the site root '{raw}'"
                )
                continue
            if not resolved.exists():
                violations.append(f"{rel_page}:{line}: broken link '{raw}'")
                continue
            if resolved.suffix == ".html":
                tgt = parsed.get(resolved)
                if tgt is not None and tgt.redirect:
                    violations.append(f"{rel_page}:{line}: links to '{raw}', a page that was merged into another; link to the new place")
            if frag and resolved.suffix == ".html":
                tgt_doc = parsed.get(resolved)
                if tgt_doc is None and resolved.is_relative_to(SITE):
                    tgt_doc = parsed.setdefault(resolved, _parse(resolved))
                if tgt_doc is not None and frag not in tgt_doc.ids:
                    violations.append(
                        f"{rel_page}:{line}: missing anchor '{path_part}#{frag}'"
                    )

    violations.extend(_nav_violations())

    for v in violations:
        print(v)
    if not args.quiet:
        print(
            f"[check-site-links] {len(pages)} pages, {checked} internal links, "
            f"{len(violations)} violation(s)"
        )
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main())
