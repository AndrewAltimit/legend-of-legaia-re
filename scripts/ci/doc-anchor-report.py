#!/usr/bin/env python3
"""Which cross-page links lost their `#fragment` between a doc and its site page?

A report, not a gate: it never fails. A `docs/` page links another doc at a
heading (`renderer.md#lighting`); the site page that restates it should link
the same place. Two things break that without breaking a build:

  - the site page links the bare page and the target has no element for the
    heading, so there was nothing to link (NO-ID);
  - the element exists and the site page links the bare page anyway (BARE).

`check-site-links.py` already fails a site link whose fragment names no `id`,
so that half is not repeated here.

How a doc link is followed to the site. A doc `docs/<x>.md` is restated by
`site/_content/<x>.html` (or by the pair `check-site-doc-mirrors.py` names),
together with the reference pages split off it (`SPLITS` below: a tour and its
pages are read as one page, on both ends of a link). The heading slug of the
doc link resolves to a site element when, on the target's pages:

  - an element `id` equals the slug;
  - a `data-doc` / `data-doc-sub` value names the slug: the element's own `id`
    is the target;
  - a heading (or `summary`, `dt`) has the doc heading's words and carries an
    `id`, or opens a `section` / `details` that does;
  - the target is a register doc: `site/_registers.py` knows the rendered id.

A doc's explicit `<a id>` anchors are followed first: a moved-heading stub
(`<a id="x"></a>[Title](other.md#y)`) to the heading it names, an anchor set
in front of a heading to that heading.

A doc link is then OK when the site side links that page at that id. When it
does not, the question is whether the site side holds a spare bare link to the
page - more bare links to it than the doc has. With one, the link is BARE
(the slug resolves) or NO-ID (it does not). Without one it is UNMIRRORED
(shown with --all): the site sentence was written without the link, which is
a rewording and not a lost fragment.

Why it stays a report. The pairing is by count, not by sentence, so a generic
bare link (a breadcrumb, a See also row, a Used by entry) is as likely to be
the spare one as the sentence that restates the doc link. Read each finding
against its site sentence; a link that is about something else stays bare.

Usage:
    scripts/ci/doc-anchor-report.py              # counts per page + totals
    scripts/ci/doc-anchor-report.py --list       # also each finding
    scripts/ci/doc-anchor-report.py --page tooling/retail-compare --list
    scripts/ci/doc-anchor-report.py --all --list # UNMIRRORED too
"""
from __future__ import annotations

import argparse
import importlib.util
import posixpath
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CONTENT = REPO / "site" / "_content"


def _load(name: str, rel: str):
    spec = importlib.util.spec_from_file_location(name, REPO / rel)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


mirrors = _load("mirrors", "scripts/ci/check-site-doc-mirrors.py")

# A tour (site page key) and the reference pages split off it. The doc is not
# split, so the whole group restates it and the whole group is its target. A
# `<key>-internals` page joins its tour without a row here.
SPLITS = {
    "formats/world-map-overlay": ["formats/world-map-overlay-draw"],
    "formats/dialog-font": ["formats/dialog-font-lines", "formats/dialog-font-accents"],
    "formats/sfx-table": ["formats/sfx-table-playback"],
    "formats/summon-readef": ["formats/summon-readef-playback"],
    "formats/move-power": ["formats/move-power-effects"],
    "formats/effect": ["formats/effect-textures"],
    "formats/art-data": ["formats/art-data-cues"],
    "formats/monster-animation": ["formats/monster-animation-playback"],
    "formats/character-mesh": ["formats/character-mesh-battle"],
    "subsystems/battle": ["subsystems/battle-frame-step", "subsystems/history-battle"],
    "subsystems/world-map": ["subsystems/history-world-map"],
    "tooling/retail-compare": [
        "tooling/retail-compare-seeding", "tooling/retail-compare-battle-seed",
        "tooling/retail-compare-battle-drive", "tooling/retail-compare-image",
        "tooling/retail-compare-divergence"],
    "formats/expansion-pack-maps": [
        "formats/expansion-pack-map-terrain", "formats/expansion-pack-map-dressing"],
    "subsystems/field-locomotion": ["subsystems/field-locomotion-internals"],
    "tooling/rom-patcher": ["tooling/rom-patcher-options"],
    "guides/playing-and-viewing": ["guides/playing-and-viewing-options", "guides/launcher",
                                    "guides/troubleshooting", "guides/playing-from-a-terminal"],
    "formats/battle-data-pack": ["formats/battle-data-pack-faces", "formats/battle-data-pack-items", "formats/battle-data-pack-textures", "formats/battle-data-pack-animations"],
    "subsystems/cast-module": ["subsystems/cast-module-enemy-casts-other", "subsystems/cast-module-voice", "subsystems/cast-module-port-rules", "subsystems/cast-module-port-creature", "subsystems/cast-module-port-screen", "subsystems/cast-module-port-timing", "subsystems/cast-module-effects", 
        "subsystems/cast-module-summons", "subsystems/cast-module-enemy-casts",
        "subsystems/cast-module-camera", "subsystems/cast-module-damage",
        "subsystems/cast-module-routines", "subsystems/cast-module-port",
        "subsystems/cast-module-notes", "subsystems/cast-module-notes-later",
        "subsystems/cast-module-notes-gizam", "subsystems/cast-module-notes-swordie", "subsystems/cast-module-evolved",
        "subsystems/cast-module-rules", "subsystems/cast-module-summon-directors",
        "subsystems/cast-module-enemy-casts-later", "subsystems/cast-module-enemy-casts-last"],
    "subsystems/script-vm": [
        "subsystems/script-vm-opcodes", "subsystems/script-vm-opcodes-2",
        "subsystems/script-vm-dialogue", "subsystems/script-vm-flag-bank",
        "subsystems/script-vm-overlay-0897"],
    "subsystems/engine": [
        "subsystems/engine-knobs", "subsystems/engine-frame-pacing", "subsystems/engine-view-window",
        "subsystems/engine-scene-picker", "subsystems/engine-runtime", "subsystems/engine-field-frame-cost",
        "subsystems/engine-derived-frame-cost", "subsystems/engine-frame-cost-terms"],
    "subsystems/battle-hud": ["subsystems/battle-hud-windows", "subsystems/battle-hud-phases", "subsystems/battle-hud-action", "subsystems/battle-hud-chrome", "subsystems/battle-hud-tables"],
}

FENCE_RE = re.compile(r"^(```|~~~)")
MD_LINK_RE = re.compile(r"\[((?:[^\]\[]|\[[^\]]*\])*)\]\(([^)\s]+)\)")
A_RE = re.compile(r"""<a\b[^>]*?\bhref\s*=\s*["']([^"']*)["'][^>]*>(.*?)</a>""", re.I | re.S)
TAG_RE = re.compile(r"<[^>]+>")
OPEN_RE = re.compile(r"<[a-zA-Z][^>]*>")
ID_RE = re.compile(r"""\bid\s*=\s*["']([^"']+)["']""")
CLAIM_RE = re.compile(r"""\bdata-doc(?:-sub)?\s*=\s*["']([^"']*)["']""")


def page_pairs() -> dict[str, str]:
    """site page key -> repo-relative doc path, for every page that restates a doc."""
    out: dict[str, str] = {}
    for doc_rel, site_rel in mirrors.MIRRORS:
        out[site_rel[len("site/_content/"):-len(".html")]] = doc_rel
    for frag in sorted(CONTENT.rglob("*.html")):
        key = frag.relative_to(CONTENT).as_posix()[:-len(".html")]
        if key not in out and (REPO / "docs" / (key + ".md")).is_file():
            out[key] = "docs/" + key + ".md"
    return out


def group_of(key: str) -> list[str]:
    members = dict.fromkeys([key + "-internals"] + SPLITS.get(key, []))
    return [key] + [k for k in members if (CONTENT / (k + ".html")).is_file()]


def tours() -> dict[str, str]:
    """reference page key -> the tour it was split off."""
    out = {m: tour for tour, ms in SPLITS.items() for m in ms}
    for frag in CONTENT.rglob("*-internals.html"):
        key = frag.relative_to(CONTENT).as_posix()[:-len(".html")]
        if (CONTENT / (key[:-len("-internals")] + ".html")).is_file():
            out[key] = key[:-len("-internals")]
    return out


def fragment(key: str) -> str:
    rel = "site/_content/" + key + ".html"
    try:
        return mirrors.mirror_html(rel)     # expands the register markers
    except Exception:                       # noqa: BLE001 - a report reads what it can
        return (REPO / rel).read_text(encoding="utf-8")


def md_links(doc_rel: str) -> list[tuple[int, str, str, str]]:
    """(line, target doc repo path, slug, link text) for each cross-doc link with a fragment
    or without one (slug ''), outside code fences."""
    out = []
    fenced = False
    base = posixpath.dirname(doc_rel)
    for n, line in enumerate((REPO / doc_rel).read_text(encoding="utf-8").splitlines(), 1):
        if FENCE_RE.match(line.strip()):
            fenced = not fenced
            continue
        if fenced:
            continue
        for m in MD_LINK_RE.finditer(re.sub(r"`[^`]*`", lambda c: "`" + "x" * (len(c.group()) - 2) + "`"
                                            if "](" in c.group() else c.group(), line)):
            href = m.group(2)
            if re.match(r"[a-z]+:", href) or href.startswith("#"):
                continue
            path, _, frag = href.partition("#")
            if not path.endswith(".md"):
                continue
            target = posixpath.normpath(posixpath.join(base, path))
            if target == doc_rel:
                continue
            out.append((n, target, frag.lower(), m.group(1)))
    return out


def site_links(key: str, html: str) -> list[tuple[str, str]]:
    """(target page key, fragment) for each link of a fragment to another site page."""
    out = []
    base = posixpath.dirname(key)
    for m in A_RE.finditer(html):
        href = m.group(1)
        if re.match(r"[a-z]+:", href) or href.startswith("#"):
            continue
        path, _, frag = href.partition("#")
        if not path.endswith(".html"):
            continue
        out.append((posixpath.normpath(posixpath.join(base, path))[:-len(".html")], frag))
    return out


STUB_RE = re.compile(r'<a\s+id="([^"]+)"\s*>\s*</a>\s*\[[^\]]*\]\(([^)\s#]+\.md)#([^)\s]+)\)')
ALIAS_RE = re.compile(r'<a\s+id="([^"]+)"\s*>\s*</a>')
MD_HEAD_RE = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
HEAD_RE = re.compile(r"<(h[2-6]|summary|dt)\b([^>]*)>(.*?)</\1>", re.I | re.S)
SECTION_OPEN_RE = re.compile(r"<(section|details)\b([^>]*)>\s*$", re.I)


def norm(text: str) -> str:
    """A heading's words: markup, entities, case and punctuation dropped."""
    text = TAG_RE.sub("", text)
    text = re.sub(r"&[a-z]+;|&#\d+;", " ", text)
    return " ".join(re.findall(r"[a-z0-9]+", text.lower()))


def md_anchors(doc_rel: str) -> tuple[dict[str, str], dict[str, tuple[str, str]]]:
    """(slug -> heading text, explicit anchor -> (doc, slug) it stands for).

    A doc carries two kinds of explicit `<a id>`: a moved-heading stub
    (`<a id="x"></a>[Title](other.md#y)`), which redirects, and a bare anchor
    in front of a heading (an older name for it) or inside a section, which
    stands for that heading."""
    heads: dict[str, str] = {}
    redirect: dict[str, tuple[str, str]] = {}
    pending: list[str] = []
    seen: Counter = Counter()
    last = ""
    fenced = False
    base = posixpath.dirname(doc_rel)
    for line in (REPO / doc_rel).read_text(encoding="utf-8").splitlines():
        if FENCE_RE.match(line.strip()):
            fenced = not fenced
            continue
        if fenced:
            continue
        m = MD_HEAD_RE.match(line)
        if m:
            s = mirrors.slug(m.group(2))
            n = seen[s]
            seen[s] += 1
            if n:
                s = f"{s}-{n}"
            heads[s] = m.group(2)
            last = s
            for a in pending:
                redirect[a] = (doc_rel, s)
            pending = []
            continue
        stubs = STUB_RE.findall(line)
        for a, path, frag in stubs:
            redirect[a] = (posixpath.normpath(posixpath.join(base, path)), frag.lower())
        if stubs:
            continue
        aliases = ALIAS_RE.findall(line)
        if aliases and not ALIAS_RE.sub("", line).strip():
            pending += aliases              # names the heading that follows
        else:
            for a in aliases:
                redirect[a] = (doc_rel, last)
            if line.strip() and pending:
                for a in pending:
                    redirect[a] = (doc_rel, last)
                pending = []
    return heads, redirect


def heading_ids(html: str) -> dict[str, str]:
    """heading words -> id, for a heading that carries an id or opens an
    element (`section`, `details`) that does. First one wins."""
    out: dict[str, str] = {}
    for m in HEAD_RE.finditer(html):
        ident = ID_RE.search(m.group(2))
        if not ident:
            opener = SECTION_OPEN_RE.search(html[max(0, m.start() - 400):m.start()])
            ident = ID_RE.search(opener.group(2)) if opener else None
        if ident:
            out.setdefault(norm(m.group(3)), ident.group(1))
    return out


def ids_of(html: str) -> dict[str, str]:
    """slug-or-id -> id, for every element of a fragment that carries an id."""
    out: dict[str, str] = {}
    for tag in OPEN_RE.findall(html):
        ident = ID_RE.search(tag)
        if not ident:
            continue
        out.setdefault(ident.group(1), ident.group(1))
        for claim in CLAIM_RE.finditer(tag):    # data-doc and data-doc-sub alike
            for s in claim.group(1).split(","):
                s = s.strip()
                if s and s != "-":
                    out.setdefault(s, ident.group(1))
    return out


class Scan:
    """Every doc link with a fragment, classified. `records` holds one dict per
    link: kind, key (the site page), doc, line, target, slug, text, hit."""

    def __init__(self, page: str | None = None):
        self.pairs = page_pairs()
        self.doc_to_key = {doc: key for key, doc in self.pairs.items()}
        self.member_of = tours()
        self._html: dict[str, str] = {}
        self._anchors: dict[str, tuple[dict, dict]] = {}
        try:
            self.reg = _load("registers", "site/_registers.py").build_anchors()
        except Exception:                   # noqa: BLE001 - a report reads what it can
            self.reg = {}
        self.records: list[dict] = []
        for key in sorted(self.pairs):
            if key in self.member_of or (page and key != page):
                continue
            self._scan_page(key)

    def html(self, key: str) -> str:
        if key not in self._html:
            self._html[key] = fragment(key)
        return self._html[key]

    def anchors(self, doc_rel: str) -> tuple[dict, dict]:
        if doc_rel not in self._anchors:
            ok = (REPO / doc_rel).is_file()
            self._anchors[doc_rel] = md_anchors(doc_rel) if ok else ({}, {})
        return self._anchors[doc_rel]

    def follow(self, target_doc: str, slug: str) -> tuple[str, str]:
        for _ in range(6):
            nxt = self.anchors(target_doc)[1].get(slug)
            if nxt is None or nxt == (target_doc, slug):
                break
            target_doc, slug = nxt
        return target_doc, slug

    def resolve_all(self, target_doc: str, slug: str) -> list[tuple[str, str]]:
        """Every (site page key, id) a doc heading lands on: a tour's stub and
        the reference page that took the section may both claim it."""
        if (target_doc, slug) in self.reg:
            page, ident = self.reg[(target_doc, slug)]
            return [(page[:-len(".html")], ident)]
        tkey = self.doc_to_key.get(target_doc)
        if tkey is None:
            return []
        out = []
        words = norm(self.anchors(target_doc)[0].get(slug, ""))
        for k in group_of(tkey):
            ident = ids_of(self.html(k)).get(slug)
            if ident:
                out.append((k, ident))
        if words:
            for k in group_of(tkey):
                ident = heading_ids(self.html(k)).get(words)
                if ident and (k, ident) not in out:
                    out.append((k, ident))
        return out

    def resolve(self, target_doc: str, slug: str) -> tuple[str, str] | None:
        """The first (site page key, id) a doc heading lands on, or None."""
        hits = self.resolve_all(target_doc, slug)
        return hits[0] if hits else None

    def tour_of(self, target: str, hit: tuple[str, str] | None) -> str:
        if hit:
            return self.member_of.get(hit[0], hit[0])
        tkey = self.doc_to_key.get(target)
        if tkey is None:                    # a register doc
            return self.reg.get((target, ""), ("", ""))[0][:-len(".html")]
        return tkey

    def _scan_page(self, key: str) -> None:
        doc_rel = self.pairs[key]
        bare_site: Counter = Counter()
        linked: set[tuple[str, str]] = set()
        for k in group_of(key):
            for tkey, frag in site_links(k, self.html(k)):
                if frag:
                    linked.add((tkey, frag))
                else:
                    bare_site[self.member_of.get(tkey, tkey)] += 1
        links = md_links(doc_rel)
        bare_md: Counter = Counter()
        for _n, target, slug, _t in links:
            tkey = self.doc_to_key.get(target)
            if not slug and tkey:
                bare_md[tkey] += 1
        spare = {t: bare_site[t] - bare_md[t] for t in bare_site}
        for n, target, slug, text in links:
            if not slug:
                continue
            target, slug = self.follow(target, slug)
            if (self.doc_to_key.get(target) is None and (target, slug) not in self.reg
                    and (target, "") not in self.reg):
                continue                    # the target doc has no site page
            hit = self.resolve(target, slug)
            tour = self.tour_of(target, hit)
            if any(h in linked for h in self.resolve_all(target, slug)):
                kind = "OK"
            elif spare.get(tour, 0) > 0:
                kind = "BARE" if hit else "NO-ID"
                spare[tour] -= 1
            else:
                kind = "UNMIRRORED"
            self.records.append(dict(kind=kind, key=key, doc=doc_rel, line=n, target=target,
                                     slug=slug, text=text, hit=hit))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--list", action="store_true", help="name each finding")
    ap.add_argument("--all", action="store_true", help="include UNMIRRORED links")
    ap.add_argument("--page", help="one site page key, e.g. tooling/retail-compare")
    args = ap.parse_args()

    scan = Scan(args.page)
    totals: Counter = Counter(r["kind"] for r in scan.records)
    per_page: dict[str, Counter] = defaultdict(Counter)
    findings: dict[str, list[str]] = defaultdict(list)
    for r in scan.records:
        per_page[r["key"]][r["kind"]] += 1
        if r["kind"] in ("NO-ID", "BARE") or (r["kind"] == "UNMIRRORED" and args.all):
            to = f" -> {r['hit'][0]}.html#{r['hit'][1]}" if r["hit"] else ""
            findings[r["key"]].append(
                f"  {r['kind']:10} {r['doc']}:{r['line']}: [{r['text'][:50]}]"
                f"({posixpath.basename(r['target'])}#{r['slug']}){to}")

    for key in sorted(per_page, key=lambda k: -(per_page[k]["NO-ID"] + per_page[k]["BARE"])):
        c = per_page[key]
        if not (c["NO-ID"] or c["BARE"] or (args.all and c["UNMIRRORED"])):
            continue
        print(f"{key}: {c['NO-ID']} no-id, {c['BARE']} bare, {c['UNMIRRORED']} unmirrored, {c['OK']} ok")
        if args.list:
            print("\n".join(findings[key]))
    no_id = {(r["target"], r["slug"]) for r in scan.records if r["kind"] == "NO-ID"}
    unresolved = sum(1 for r in scan.records if r["kind"] == "UNMIRRORED" and not r["hit"])
    print(f"doc links with a fragment, to a doc that has a site page: {len(scan.records)}")
    print(f"  OK {totals['OK']}  NO-ID {totals['NO-ID']}  BARE {totals['BARE']}  "
          f"UNMIRRORED {totals['UNMIRRORED']} (of which {unresolved} name a heading "
          f"with no site element)")
    print(f"  distinct headings the NO-ID links name: {len(no_id)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
