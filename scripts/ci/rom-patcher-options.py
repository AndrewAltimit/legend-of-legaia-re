#!/usr/bin/env python3
"""Write the ROM patcher's option reference from the patcher's own form.

`site/_content/tooling/rom-patcher.html` is the in-browser patcher: a form of
option groups whose descriptions live in `?` pop-overs (`.tip-pop`) and in
`title` attributes on the choices. A reader who wants to read the options
through, search them or link one has nothing to read. The reference page
`site/_content/tooling/rom-patcher-options.html` restates every option as
visible text, group by group.

The form is the source. This script renders the block between the page's
`<!--OPTIONS:BEGIN-->` and `<!--OPTIONS:END-->` markers from it, so the two
cannot drift by hand:

    scripts/ci/rom-patcher-options.py           # report whether the block is current
    scripts/ci/rom-patcher-options.py --write   # rewrite the block

Without `--write` it is a report (exit 1 when the block is stale). What it
reads from the form, per option group (`details.rom-group`):

  - the group's name and note (`summary`, `.rom-summary-note`);
  - each option: a `.rom-opt` row, a `.rom-check-row` checkbox, a `.rom-row`
    field, a `.rom-edit-title` table heading or a `.rom-legend-item` line -
    its label, its short note (`.rom-opt-note`), its pop-over text;
  - its choices: the labels of a segmented control or the entries of a
    select, each with its `title` hint when it has one, and a button's
    `title`;
  - a nested `details.rom-art-advanced` as a sub-heading.

An option indented under another in the form (`.rom-sub`) is listed as "under"
the option above it.
"""
from __future__ import annotations

import re
import sys
from html import escape
from html.parser import HTMLParser
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FORM = REPO / "site/_content/tooling/rom-patcher.html"
PAGE = REPO / "site/_content/tooling/rom-patcher-options.html"
BEGIN, END = "<!--OPTIONS:BEGIN-->", "<!--OPTIONS:END-->"
VOID = {"input", "br", "hr", "img", "meta", "link", "wbr"}


class Node:
    def __init__(self, tag: str, attrs: dict, parent: "Node | None"):
        self.tag, self.attrs, self.parent = tag, attrs, parent
        self.kids: list[Node | str] = []

    @property
    def classes(self) -> set[str]:
        return set((self.attrs.get("class") or "").split())

    def has(self, cls: str) -> bool:
        return cls in self.classes

    def walk(self):
        for k in self.kids:
            if isinstance(k, Node):
                yield k
                yield from k.walk()

    def find(self, pred) -> "Node | None":
        return next((n for n in self.walk() if pred(n)), None)

    def inner(self, skip=lambda n: False) -> str:
        out = []
        for k in self.kids:
            if isinstance(k, str):
                out.append(k)
            elif not skip(k):
                attrs = "".join(f' {a}="{escape(v or "", quote=True)}"' for a, v in k.attrs.items()
                                if a in ("href", "class") and k.tag in ("a", "code"))
                if k.tag in VOID:
                    out.append(f"<{k.tag}>")
                else:
                    out.append(f"<{k.tag}{attrs}>{k.inner(skip)}</{k.tag}>")
        return "".join(out)

    def text(self, skip=lambda n: False) -> str:
        return re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", self.inner(skip))).strip()


class Tree(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=False)
        self.root = Node("root", {}, None)
        self.cur = self.root

    def handle_starttag(self, tag, attrs):
        node = Node(tag, dict(attrs), self.cur)
        self.cur.kids.append(node)
        if tag not in VOID:
            self.cur = node

    def handle_endtag(self, tag):
        n = self.cur
        while n is not self.root and n.tag != tag:
            n = n.parent
        if n is not self.root:
            self.cur = n.parent

    def handle_data(self, data):
        self.cur.kids.append(data)

    def handle_entityref(self, name):
        self.cur.kids.append(f"&{name};")

    def handle_charref(self, name):
        self.cur.kids.append(f"&#{name};")


def is_tip(n: Node) -> bool:
    return n.has("info-tip")


def is_aside(n: Node) -> bool:
    """Parts of a label that are not its name."""
    return (is_tip(n) or n.has("rom-opt-note") or n.has("rom-summary-note") or n.has("rom-author-pill")
            or n.tag in ("input", "select", "textarea", "button", "option"))


def clean(html: str) -> str:
    html = re.sub(r"\s+", " ", html).strip()
    return re.sub(r"^(?:&#8627;|↳)\s*", "", html)


def tip_html(n: Node) -> str:
    tip = n.find(lambda x: x.has("tip-pop"))
    if tip is None:
        return ""
    body = clean(tip.inner())
    return body if body.startswith("<p>") else f"<p>{body}</p>"


def choices(n: Node) -> list[str]:
    out = []
    for seg in [x for x in n.walk() if x.has("seg")]:
        for lab in [x for x in seg.walk() if x.tag == "label"]:
            hint = lab.attrs.get("title")
            out.append(f"<strong>{clean(lab.inner())}</strong>" + (f": {escape(hint)}" if hint else ""))
    for sel in [x for x in n.walk() if x.tag == "select"]:
        for opt in [x for x in sel.walk() if x.tag == "option"]:
            out.append(clean(opt.inner()))
    for btn in [x for x in n.walk() if x.tag == "button" and x.attrs.get("title")]:
        out.append(f"<strong>{clean(btn.inner(is_aside))}</strong> (button): {escape(btn.attrs['title'])}")
    return out


def entry(n: Node, name_node: Node | None = None, under: str = "") -> tuple[str, str] | None:
    name_node = name_node or n
    name = clean(name_node.inner(is_aside))
    name = clean(re.sub(r"</?(?!code\b|em\b|strong\b)[a-z]+[^>]*>", " ", name))   # keep inline emphasis only
    name = re.sub(r"\s+%", "%", re.sub(r"\s*-\s*$", "", name))
    if not re.sub(r"<[^>]+>", "", name).strip():
        name = " / ".join(clean(b.inner()) for b in n.walk() if b.tag == "button")
    if not name:
        return None
    body = []
    if under:
        body.append(f'<p class="provenance">Under <em>{under}</em>.</p>')
    pill = n.find(lambda x: x.has("rom-author-pill"))
    if pill is not None:
        body.append(f"<p>{clean(pill.text())}. {escape(pill.attrs.get('title', ''))}.</p>")
    note = n.find(lambda x: x.has("rom-opt-note"))
    if note is not None:
        body.append("<p>" + clean(re.sub(r"^\s*-\s*", "", note.inner())) + "</p>")
    tip = tip_html(n)
    if tip:
        body.append(tip)
    ch = choices(n)
    if ch and all(re.fullmatch(r"<strong>[^<]*</strong>", c) for c in ch):
        body.append("<p>Choices: " + ", ".join(ch) + ".</p>")   # nothing to say per choice
    elif ch:
        body.append("<ul>" + "".join(f"<li>{c}</li>" for c in ch) + "</ul>")
    if not body:
        return None
    return name, "".join(body)


def units(group: Node):
    """(kind, node) in document order: the option-bearing elements of a group,
    not descending into one once it is taken."""
    def visit(n: Node):
        for k in n.kids:
            if not isinstance(k, Node):
                continue
            c = k.classes
            if k.tag == "details" and "rom-art-advanced" in c:
                yield "sub", k
                yield from visit(k)
            elif c & {"rom-opt", "rom-check-row", "rom-edit-title", "rom-legend-item", "rom-earth-row",
                      "rom-equip-toolbar", "rom-art-intro"} or (k.tag == "label" and "rom-row" in c):
                yield "opt", k
            elif any(isinstance(x, Node) and is_tip(x) for x in k.kids):
                yield "opt", k              # a row that carries its own pop-over
            elif k.tag == "summary":
                continue
            else:
                yield from visit(k)
    yield from visit(group)


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", re.sub(r"<[^>]+>|&[a-z#0-9]+;", " ", text).lower()).strip("-")


def render() -> str:
    tree = Tree()
    src = FORM.read_text(encoding="utf-8")
    a = src.index('<section class="doc-section" id="patch">')
    tree.feed(src[a:src.index("</section>", a)])
    out = []
    seen: set[str] = set()
    for group in [n for n in tree.root.walk() if n.tag == "details" and n.has("rom-group")]:
        summary = group.find(lambda x: x.tag == "summary")
        title = clean(summary.inner(is_aside))
        note = summary.find(lambda x: x.has("rom-summary-note"))
        gid = "opt-" + slug(title)
        out.append(f'<section class="doc-section" id="{gid}">\n  <h2>{title}</h2>')
        if note is not None:
            out.append(f"  <p>In the form this group is labelled <em>{clean(note.inner())}</em>.</p>")
        rows: list[str] = []
        last_top = ""

        def flush():
            if rows:
                out.append('  <dl class="kv stack terms">\n' + "\n".join(rows) + "\n  </dl>")
                rows.clear()

        for kind, n in units(group):
            if kind == "sub":
                flush()
                sub = clean(n.find(lambda x: x.tag == "summary").inner())
                out.append(f"  <h3>{sub}</h3>")
                continue
            name_node = None
            if n.has("rom-opt"):
                name_node = n.find(lambda x: x.has("rom-opt-label"))
            elif n.has("rom-check-row"):
                name_node = n.find(lambda x: x.tag == "span" and not is_aside(x))
            elif n.tag == "label" and n.has("rom-row"):
                name_node = n.find(lambda x: x.has("rom-label"))
            elif n.has("rom-earth-row"):
                name_node = n.find(lambda x: x.has("rom-opt-label"))
            elif n.has("rom-equip-toolbar"):
                e = choices(n)
                if e:
                    rows.append("    <dt>Table tools</dt>\n    <dd><ul>"
                                + "".join(f"<li>{c}</li>" for c in e) + "</ul></dd>")
                continue
            sub = n.has("rom-sub")
            got = entry(n, name_node, under=last_top if sub else "")
            if got is None:
                continue
            name, body = got
            if not sub:
                last_top = name
            ident = gid + "-" + slug(name)[:48]
            while ident in seen:
                ident += "-2"
            seen.add(ident)
            rows.append(f'    <dt id="{ident}">{name}</dt>\n    <dd>{body}</dd>')
        flush()
        out.append("</section>\n")
    made = "\n".join(out)
    flat = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", "", made))
    for tip in [n for n in tree.root.walk() if n.has("tip-pop")]:
        if tip.text() not in flat:          # a row shape `units` does not know
            raise SystemExit(f"rom-patcher-options: a pop-over was not rendered: {tip.text()[:70]}")
    return made


def main() -> int:
    page = PAGE.read_text(encoding="utf-8")
    a, b = page.index(BEGIN) + len(BEGIN), page.index(END)
    want = "\n" + render() + "\n"
    if page[a:b] == want:
        print("rom-patcher-options.html restates the patcher form as it stands")
        return 0
    if "--write" in sys.argv:
        PAGE.write_text(page[:a] + want + page[b:], encoding="utf-8")
        print("rom-patcher-options.html: option block rewritten from the form")
        return 0
    print("rom-patcher-options.html is stale against the patcher form; run "
          "scripts/ci/rom-patcher-options.py --write")
    return 1


if __name__ == "__main__":
    sys.exit(main())
