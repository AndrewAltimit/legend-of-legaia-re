"""Render the reverse-engineering register pages from their `docs/` sources.

The three register pages - open threads, settled threads, do not re-walk - are
row lists that change every time a thread opens, closes or is corrected. When
the site carried hand-written copies of them, every correction had to be made
twice, and the copy fell behind: hand-picked one-line verdicts kept stating
claims the docs had since overturned. So the rows are no longer copied. Each
site fragment keeps only its framing (header, lede, page-specific intro, the
filter box and its script) and marks where the register goes:

    <!--REGISTER-NAV:settled-->     the "Jump to" area list
    <!--REGISTER:settled-->         every area, every row, every write-up
    <!--REGISTER-SUMMARY:open-->    live hunts counted per area (open page only)
    <!--REGISTER-INDEX:open-->      every live thread on one line (open page only)

`site/_gen.py` expands the markers at build time from the current `docs/`, so
the published page cannot disagree with its source. Each expansion opens with a
`<!--register:<kind> sha=...-->` stamp of the source bytes it was rendered
from; `scripts/ci/check-site-doc-mirrors.py` recomputes it to tell a stale
local build from a fresh one, and runs its coverage checks over the expansion.

A thread renders as one card, not as a row of narrow columns: the question
and its status or grade on the first line, the short answer under it, and the
long text (what would close it, or why) as a body block the full width of the
card. It is still a `<tr>` - the mirror gate reads `data-row` off `<tr>` and
the page filter hides `<tr>`s - laid out by the `.reg-table` rules in
`site/css/styles.css`. A long cell is broken into paragraphs at sentence
boundaries (`split_paras`); no word of the source is added, dropped or moved.

Rendering is deliberately small: inline code, emphasis, links, paragraphs,
lists, tables, fenced blocks and `###` / `####` headings - the subset the
register docs use. A table row the renderer cannot place is an error, not a
silent drop: `render()` counts the thread rows of every source table and fails
when the page it built carries a different number.
"""

from __future__ import annotations

import hashlib
import html
import re
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
REPO_BLOB = "https://github.com/AndrewAltimit/legend-of-legaia-re/blob/main"

OPEN_DOC = "docs/reference/open-rev-eng-threads.md"
SETTLED_DOC = "docs/reference/re-settled-threads.md"
FALSIFIED_DOC = "docs/reference/re-do-not-re-walk.md"

# Site page each register kind renders onto (site-relative), and its source doc.
PAGE = {
    "open": ("reference/open-rev-eng-threads.html", OPEN_DOC),
    "settled": ("reference/re-settled-threads.html", SETTLED_DOC),
    "falsified": ("reference/re-do-not-re-walk.html", FALSIFIED_DOC),
}

# The site keeps short section ids for areas (inbound links use them); an area
# not listed here gets its heading slug.
AREA_IDS = {
    "open": {
        "recently-corrected": "recently-corrected",
        "field--locomotion": "field",
        "battle--rendering": "battle-rendering",
        "audio--bgm": "audio",
        "title--boot--overlays": "title-boot-overlays",
        "containers--data-blobs": "containers-data-blobs",
        "measurement--tooling": "measurement-tooling",
    },
    "settled": {
        "world-map--kingdom-bundles": "world-map",
        "battle--arts--level-up": "battle",
        "field--locomotion": "field",
        "text--fonts--dialog": "text-dialog",
        "animation": "animation",
        "audio": "audio",
        "title--boot--overlays": "title-boot-overlays",
        "rendering--camera": "rendering-camera",
        "measurement--corpus": "measurement",
    },
    "falsified": {
        "world-map--kingdom-bundles": "world-map",
        "battle--arts--level-up": "battle",
        "audio--sound-driver": "audio",
        "title--boot--overlays": "title-boot-overlays",
        "containers--placeholder-slots": "containers",
        "field--locomotion": "field",
        "no-overlay-function-lives-below-0x801ce818": "overlay-band",
        "menus--ui": "menus-ui",
        "rendering--camera": "rendering-camera",
        "measurement-readings": "measurement",
    },
}

# Sections of a source doc that the site fragment states in its own words
# (claimed there by a hand `data-doc`), so the renderer skips them.
HAND_SECTIONS = {
    "open": {"how-the-register-is-organised", "what-an-evidence-grade-means", "status-conventions",
             "how-a-thread-is-laid-out", "which-timing-a-measurement-is-on",
             "adding-a-thread", "related-pages"},
    "settled": {"index-by-subject", "the-evidence-column", "how-a-thread-is-laid-out", "related-pages"},
    "falsified": {"related-pages"},
}

# One-line area descriptions. They describe what an area covers, not what was
# found in it, so they do not drift with the rows.
BLURBS = {
    "open": {
        "field--locomotion": "Walking towns and dungeons, scripted events, scene boundaries: the field overlay (PROT 0897) and its script VM.",
        "battle--rendering": "The battle overlay, its screen chrome and the cast-module band; the overworld's rendering questions are filed here too.",
        "audio--bgm": "Music, sound effects and streamed voice: the SEQ sequencer, the VAB banks, and the field-VM opcodes that drive them.",
        "title--boot--overlays": "Boot, the title screen, and which overlay image sits in which RAM window at which moment.",
        "containers--data-blobs": "What a PROT entry's bytes are: the packer's layout, inherited tails, and which image a table belongs to.",
        "measurement--tooling": "The project's own measuring tools: save states, reference sweeps and census tools. Their results decide which other rows can be trusted.",
    },
    "falsified": {
        "world-map--kingdom-bundles": "Kingdom bundles and the slot-4 animation bank.",
        "battle--arts--level-up": "Battle load, the action state machine, damage, the HUD, Muscle Dome, boss softlocks.",
        "audio--sound-driver": "Sound driver, SPU transfers, audio-level globals.",
        "title--boot--overlays": "Boot order, the title screen and overlay identity.",
        "containers--placeholder-slots": "PROT entries, placeholder slots and stream layouts. Most of these errors came from an entry size that read past the end.",
        "field--locomotion": "Field overlay: locomotion, move-VM opcodes, the prologue grade, phantom function entries.",
        "no-overlay-function-lives-below-0x801ce818": "Slot A begins at <code>0x801CE818</code>; a \"function\" printed below it is not in any runtime image.",
        "menus--ui": "The pause menu and the window-widget interpreter.",
        "rendering--camera": "Readings about how the game draws, including one where the measuring tool caused the defect.",
        "measurement-readings": "Claims about the project's own measuring tools. A count can be right while the explanation given for it is wrong.",
    },
}

# Per-area reference links on the open-threads page.
OPEN_SEE_ALSO = {
    "field--locomotion": [("../subsystems/script-vm.html", "Field / event VM"),
                          ("../subsystems/field-locomotion.html", "Field locomotion"),
                          ("../subsystems/motion-vm.html", "Motion VMs"),
                          ("../subsystems/renderer.html", "Renderer")],
    "battle--rendering": [("../subsystems/battle.html", "Battle"),
                          ("../subsystems/cast-module.html", "Cast modules"),
                          ("../subsystems/world-map.html", "World map")],
    "audio--bgm": [("../subsystems/audio.html", "Audio subsystem"),
                   ("music-tracks.html", "Music tracks")],
    "title--boot--overlays": [("../subsystems/boot.html", "Boot sequence"),
                              ("../tooling/static-overlay-pipeline.html", "Static overlay pipeline"),
                              ("../tooling/overlay-capture.html", "Overlay capture")],
    "containers--data-blobs": [("../formats/prot.html", "PROT.DAT"),
                               ("../tooling/byte-accounting.html", "Byte accounting"),
                               ("../tooling/disc-coverage.html", "Disc coverage")],
    "measurement--tooling": [("../tooling/mednafen-automation.html", "Mednafen automation"),
                             ("../tooling/pcsx-redux-automation.html", "PCSX-Redux automation")],
}

# The open page's own area <-> the settled / falsified areas that hold what
# closed there.
OPEN_CLOSED_LINKS = {
    "field--locomotion": ("field", "field"),
    "battle--rendering": ("battle", "battle"),
    "audio--bgm": ("audio", "audio"),
    "title--boot--overlays": ("title-boot-overlays", "title-boot-overlays"),
    "containers--data-blobs": ("measurement", "containers"),
    "measurement--tooling": ("measurement", "measurement"),
}

GRADES = ("disassembly", "capture", "decompiled-C", "inference")
ID_MAX = 72
FENCE_RE = re.compile(r"^\s*(```|~~~)")
LIVE_STATUS_RE = re.compile(r"^(open|partial|mostly\s+resolved)\b", re.IGNORECASE)


# ---------------------------------------------------------------------------
# Slugs and ids
# ---------------------------------------------------------------------------

def slug(text: str) -> str:
    """GitHub's heading -> anchor slug (the rule check-md-links.py uses)."""
    text = re.sub(r"<a\s+id=\"[^\"]*\"\s*>\s*</a>", "", text)
    text = re.sub(r"`([^`]*)`", r"\1", text)
    text = re.sub(r"\*\*([^*]*)\*\*", r"\1", text)
    text = re.sub(r"\*([^*]*)\*", r"\1", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    s = text.strip().lower()
    s = re.sub(r"[^\w\s-]", "", s)
    return s.replace(" ", "-")


class Ids:
    """Unique element ids for one page."""

    def __init__(self) -> None:
        self.used: set[str] = set()

    def make(self, prefix: str, text: str) -> str:
        base = prefix + slug(text)[:ID_MAX]
        cand, n = base, 2
        while cand in self.used:
            cand = f"{base}-{n}"
            n += 1
        self.used.add(cand)
        return cand

    def reserve(self, ident: str) -> None:
        self.used.add(ident)


# ---------------------------------------------------------------------------
# Markdown parsing
# ---------------------------------------------------------------------------

def split_sections(md: str, level: int) -> list[tuple[str, list[str]]]:
    """Split a page at its `#`*level headings (fences respected). The first
    element is `("", lines before the first heading)`."""
    marker = "#" * level + " "
    out: list[tuple[str, list[str]]] = [("", [])]
    in_fence = False
    for line in md.splitlines():
        if FENCE_RE.match(line):
            in_fence = not in_fence
        if not in_fence and line.startswith(marker):
            out.append((line[len(marker):].strip(), []))
            continue
        out[-1][1].append(line)
    return out


def split_cells(line: str) -> list[str]:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not s.endswith("\\|"):
        s = s[:-1]
    cells, cur, in_code, i = [], [], False, 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s) and s[i + 1] == "|":
            cur.append("|")
            i += 2
            continue
        if c == "`":
            in_code = not in_code
        if c == "|" and not in_code:
            cells.append("".join(cur).strip())
            cur = []
        else:
            cur.append(c)
        i += 1
    cells.append("".join(cur).strip())
    return cells


def is_separator(cells: list[str]) -> bool:
    return all(c and set(c) <= set("-: ") for c in cells)


def parse_blocks(lines: list[str]) -> list[tuple]:
    """A flat block list: ("p", text) / ("table", header, rows) / ("list",
    ordered, items) / ("code", text) / ("h", level, text) / ("quote", lines)."""
    blocks: list[tuple] = []
    i, n = 0, len(lines)
    while i < n:
        line = lines[i]
        s = line.strip()
        if not s or s == "---":
            i += 1
            continue
        if FENCE_RE.match(line):
            j = i + 1
            while j < n and not FENCE_RE.match(lines[j]):
                j += 1
            blocks.append(("code", "\n".join(lines[i + 1:j])))
            i = j + 1
            continue
        m = re.match(r"^(#{3,6})\s+(.*)$", s)
        if m:
            blocks.append(("h", len(m.group(1)), m.group(2)))
            i += 1
            continue
        if s.startswith("|"):
            rows = []
            while i < n and lines[i].strip().startswith("|"):
                rows.append(split_cells(lines[i]))
                i += 1
            header = rows[0]
            body = [r for r in rows[1:] if not is_separator(r)]
            blocks.append(("table", header, body))
            continue
        if s.startswith(">"):
            q = []
            while i < n and lines[i].strip().startswith(">"):
                q.append(lines[i].strip()[1:].lstrip())
                i += 1
            blocks.append(("quote", q))
            continue
        if re.match(r"^([-*]|\d+\.)\s+", s):
            items: list[tuple[int, str]] = []
            ordered = bool(re.match(r"^\d+\.", s))
            while i < n:
                raw = lines[i]
                if not raw.strip():
                    # a blank line ends the list unless an item follows
                    if i + 1 < n and re.match(r"^\s*([-*]|\d+\.)\s+", lines[i + 1]):
                        i += 1
                        continue
                    break
                mm = re.match(r"^(\s*)([-*]|\d+\.)\s+(.*)$", raw)
                if mm:
                    items.append((len(mm.group(1)), mm.group(3)))
                elif raw.startswith(" ") and items:
                    d, t = items[-1]
                    items[-1] = (d, t + " " + raw.strip())
                else:
                    break
                i += 1
            blocks.append(("list", ordered, items))
            continue
        para = []
        while i < n:
            t = lines[i].strip()
            if (not t or t.startswith("|") or FENCE_RE.match(lines[i]) or t == "---"
                    or re.match(r"^#{3,6}\s", t) or re.match(r"^([-*]|\d+\.)\s+", t)
                    or t.startswith(">")):
                break
            para.append(t)
            i += 1
        blocks.append(("p", " ".join(para)))
    return blocks


# ---------------------------------------------------------------------------
# Rendering
# ---------------------------------------------------------------------------

_MIRROR_IDS: dict[str, dict[str, str]] = {}


def mirror_section(site: str, frag: str) -> str | None:
    """The id on site page `site` that stands for its `docs/` source's anchor
    `frag`: the first section claiming that heading through `data-doc` (the
    mirror gate's own claim), else an element carrying `frag` as its id. None
    when the mirror has no such place, and the link stays on the repo."""
    if site not in _MIRROR_IDS:
        ids: dict[str, str] = {}
        path = REPO / "site" / "_content" / site
        text = path.read_text(encoding="utf-8") if path.is_file() else ""
        for m in re.finditer(r'<section\b[^>]*>', text):
            tag = m.group(0)
            ident = re.search(r'\bid="([^"]+)"', tag)
            claims = re.search(r'\bdata-doc="([^"]+)"', tag)
            if ident and claims:
                for c in claims.group(1).split(","):
                    ids.setdefault(c.strip(), ident.group(1))
        for m in re.finditer(r'\bid="([^"]+)"', text):
            ids.setdefault(m.group(1), m.group(1))
        ids.pop("-", None)
        _MIRROR_IDS[site] = ids
    return _MIRROR_IDS[site].get(frag)


class Ctx:
    """Link resolution for one source doc rendered onto one site page."""

    def __init__(self, src_doc: str, page: str, anchors: dict, site_pages: set[str]):
        self.src_doc = src_doc          # repo-relative path of the markdown source
        self.page = page                # site-relative output page
        self.anchors = anchors          # (repo doc path, slug) -> (site page, id)
        self.site_pages = site_pages    # every generated page, site-relative

    def rel(self, target_page: str) -> str:
        here = self.page.rsplit("/", 1)[0] if "/" in self.page else ""
        there_dir, _, there_name = target_page.rpartition("/")
        if there_dir == here:
            return there_name
        up = "../" * (self.page.count("/"))
        return up + target_page

    def href(self, target: str) -> tuple[str, bool]:
        """(href, external) for a markdown link target."""
        if re.match(r"^[a-z]+:", target):
            return target, True
        path, _, frag = target.partition("#")
        if path:
            base = Path(self.src_doc).parent
            parts: list[str] = []
            for seg in (base / path).as_posix().split("/"):
                if seg == "..":
                    if parts:
                        parts.pop()
                elif seg and seg != ".":
                    parts.append(seg)
            repo_path = "/".join(parts)
        else:
            repo_path = self.src_doc
        key = (repo_path, frag.lower())
        if key in self.anchors:
            page, ident = self.anchors[key]
            if page == self.page and ident:
                return f"#{ident}", False
            return self.rel(page) + (f"#{ident}" if ident else ""), False
        if repo_path.startswith("docs/") and repo_path.endswith(".md"):
            site = repo_path[len("docs/"):-3] + ".html"
            if site in self.site_pages:
                if not frag:
                    return self.rel(site), False
                ident = mirror_section(site, frag.lower())
                if ident:
                    return self.rel(site) + f"#{ident}", False
        url = f"{REPO_BLOB}/{repo_path}"
        if frag:
            url += f"#{frag}"
        return url, True


def inline(md: str, ctx: Ctx) -> str:
    """Inline markdown -> HTML: code spans, links, bold, italics."""
    md = re.sub(r"<a\s+id=\"[^\"]*\"\s*>\s*</a>", "", md)
    md = md.replace("\\|", "|")
    codes: list[str] = []

    def stash(m: re.Match) -> str:
        codes.append(f"<code>{html.escape(m.group(1), quote=False)}</code>")
        return f"\x00{len(codes) - 1}\x00"

    md = re.sub(r"`([^`]+)`", stash, md)
    md = html.escape(md, quote=False)
    md = md.replace("&lt;br&gt;", "<br>")

    def link(m: re.Match) -> str:
        text, target = m.group(1), html.unescape(m.group(2))
        url, ext = ctx.href(target)
        attrs = ' target="_blank" rel="noopener"' if ext else ""
        return f'<a href="{html.escape(url)}"{attrs}>{text}</a>'

    md = re.sub(r"\[((?:[^\[\]]|\x00\d+\x00)+)\]\(([^)\s]+)\)", link, md)
    md = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", md)
    md = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", md)
    md = re.sub(r"(?<![\w])_(?!\s)([^_]+?)(?<!\s)_(?![\w])", r"<em>\1</em>", md)
    return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], md)


def render_list(items: list[tuple[int, str]], ordered: bool, ctx: Ctx) -> str:
    tag = "ol" if ordered else "ul"
    cls = "" if ordered else ' class="bullets"'
    out, stack = [], []
    for depth, text in items:
        if not stack:
            out.append(f"<{tag}{cls}>")
            stack.append(depth)
        elif depth > stack[-1]:
            out.append("<ul>")
            stack.append(depth)
        else:
            while len(stack) > 1 and depth < stack[-1]:
                out.append("</li></ul>")
                stack.pop()
            out.append("</li>")
        out.append(f"<li>{inline(text, ctx)}")
    while len(stack) > 1:
        out.append("</li></ul>")
        stack.pop()
    out.append(f"</li></{tag}>")
    return "".join(out)


def render_table(header: list[str], rows: list[list[str]], ctx: Ctx) -> str:
    h = "".join(f"<th>{inline(c, ctx)}</th>" for c in header)
    body = []
    for r in rows:
        cells = (r + [""] * len(header))[:max(len(header), len(r))]
        body.append("<tr>" + "".join(f"<td>{inline(c, ctx)}</td>" for c in cells) + "</tr>")
    return ('<div class="table-wrap"><table><thead><tr>' + h + "</tr></thead><tbody>"
            + "".join(body) + "</tbody></table></div>")


def render_blocks(blocks: list[tuple], ctx: Ctx, table_hook=None) -> str:
    out = []
    for b in blocks:
        kind = b[0]
        if kind == "p":
            out.append(f"<p>{inline(b[1], ctx)}</p>")
        elif kind == "h":
            lvl = min(6, b[1] + 1)
            out.append(f"<h{lvl}>{inline(b[2], ctx)}</h{lvl}>")
        elif kind == "code":
            out.append(f"<pre><code>{html.escape(b[1], quote=False)}</code></pre>")
        elif kind == "quote":
            out.append(f"<blockquote><p>{inline(' '.join(b[1]), ctx)}</p></blockquote>")
        elif kind == "list":
            out.append(render_list(b[2], b[1], ctx))
        elif kind == "table":
            done = table_hook(b[1], b[2]) if table_hook else None
            out.append(done if done is not None else render_table(b[1], b[2], ctx))
    return "\n".join(out)


def plain(md: str) -> str:
    md = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", md)
    return re.sub(r"[`*]", "", md).strip()


def paren_short(status: str, word: str) -> str | None:
    """`resolved (X)` -> `X`; `resolved` -> None. Anything else is returned whole."""
    s = status.strip()
    m = re.match(rf"^{word}\b\s*(.*)$", s, re.IGNORECASE)
    if not m:
        return s
    rest = m.group(1).strip()
    if not rest:
        return None
    if rest.startswith("(") and rest.endswith(")"):
        return rest[1:-1].strip()
    return rest.lstrip("-:, ").strip() or None


def grade_cell(evidence: str, ctx: Ctx) -> str:
    def tag(m: re.Match) -> str:
        return f'<span class="tag tag-done">{m.group(1)}</span>'
    out = inline(evidence, ctx)
    return re.sub(r"<code>(" + "|".join(re.escape(g) for g in GRADES) + r")</code>", tag, out)


# Words whose trailing full stop does not end a sentence.
_ABBR_RE = re.compile(r"(?:\b(?:e\.g|i\.e|vs|cf|etc|approx|ca|no|fig|eq)|\b[A-Za-z])\.$")
PARA_SOFT = 300     # a paragraph closes at the first sentence end past this many characters
PARA_MIN_CELL = 420  # a cell shorter than this stays one paragraph
PARA_MIN_TAIL = 90   # a shorter last paragraph joins the one before it


def split_paras(md: str) -> list[str]:
    """Break one long markdown cell into paragraphs at sentence boundaries.

    A register cell is a single line by construction (a table row), so a long
    answer arrives as one block of several hundred words. This cuts it where a
    sentence ends, never inside a code span, a link, a bracket or an emphasis
    run, and never after an abbreviation. The text is not changed: joining the
    result with single spaces gives back the cell.
    """
    parts = [p.strip() for p in re.split(r"(?:<br>\s*){2,}", md) if p.strip()]
    out: list[str] = []
    for part in parts:
        if len(part) < PARA_MIN_CELL:
            out.append(part)
            continue
        masked = re.sub(r"`[^`]*`|\[[^\]]*\]\([^)]*\)", lambda m: "\x01" * len(m.group(0)), part)
        cuts = []
        for m in re.finditer(r"(?<=[.?!])\s+(?=[A-Z\x01\[\"'(*])", masked):
            before = masked[:m.start()]
            if _ABBR_RE.search(before):
                continue
            if before.count("(") != before.count(")") or before.count("[") != before.count("]"):
                continue
            if before.count("**") % 2 or before.replace("**", "").count("*") % 2:
                continue
            if before.count('"') % 2:
                continue
            cuts.append((m.start(), m.end()))
        paras, start = [], 0
        for a, b in cuts:
            if a - start >= PARA_SOFT:
                paras.append(part[start:a])
                start = b
        paras.append(part[start:])
        if len(paras) > 1 and len(paras[-1]) < PARA_MIN_TAIL:
            paras[-2:] = [paras[-2] + " " + paras[-1]]
        out += paras
    return out


def body_paras(md: str, ctx: Ctx, lead: str = "") -> str:
    """A long cell as `<p>` paragraphs; `lead` (already HTML) opens the first."""
    paras = split_paras(md)
    return "".join(f"<p>{lead if i == 0 else ''}{inline(p, ctx)}</p>" for i, p in enumerate(paras))


def reg_label(text: str) -> str:
    return f'<span class="reg-label">{text}</span>'


def reg_row(ident: str, q: str, meta: str, short: str, body: str, extra_attr: str = "") -> str:
    """One thread as a card: question, status / grade, short answer, long body.

    Empty cells are still emitted (the stylesheet hides `td:empty`), so every
    row has the same four cells in the same order.
    """
    return (f'<tr id="{ident}"{extra_attr} role="listitem">'
            f'<td class="reg-q">{q}</td><td class="reg-meta">{meta}</td>'
            f'<td class="reg-short">{short}</td><td class="reg-body">{body}</td></tr>')


def reg_why(summary: str, body: str) -> str:
    return (f'<details class="disclosure reg-why"><summary>{summary}</summary>'
            f'<div class="disclosure-body">{body}</div></details>')


# ---------------------------------------------------------------------------
# Per-page renderers
# ---------------------------------------------------------------------------

def _read(rel: str) -> str:
    return (REPO / rel).read_text(encoding="utf-8")


AREA_INDEX = {"settled": SETTLED_DOC, "falsified": FALSIFIED_DOC}


def area_pages(kind: str) -> list[tuple[str, str, list[str]]]:
    """(area slug, area title, area page repo paths) from an index's area table.
    An area may list several pages; they render as one area, in order."""
    md = _read(AREA_INDEX[kind])
    out = []
    for line in md.splitlines():
        m = re.match(r"^\|\s*\[([^\]]+)\]\(#([^)]+)\)\s*\|([^|]*)\|", line)
        if m:
            docs = re.findall(r"\]\(([^)#]+\.md)\)", m.group(3))
            if docs:
                out.append((m.group(2), m.group(1), ["docs/reference/" + d for d in docs]))
    return out


def settled_area_pages() -> list[tuple[str, str, str]]:
    """(area slug, area title, area page repo path), one row per page."""
    return [(s, t, d) for s, t, docs in area_pages("settled") for d in docs]


def area_hub(area_doc: str) -> str | None:
    """`x.md` beside a topic page `x/<page>.md`: the hub of a split area page."""
    hub = str(Path(area_doc).parent) + ".md"
    return hub if (REPO / hub).is_file() and hub not in AREA_INDEX.values() else None


def source_files() -> list[str]:
    files = [OPEN_DOC, SETTLED_DOC, FALSIFIED_DOC]
    for kind in AREA_INDEX:
        for _, _, docs in area_pages(kind):
            files += docs
            files += [h for h in {area_hub(d) for d in docs} if h]
    return files


def stamp(kind: str) -> str:
    h = hashlib.sha256()
    h.update(Path(__file__).read_bytes())
    for f in source_files():
        h.update(f.encode())
        h.update((REPO / f).read_bytes())
    return f"<!--register:{kind} sha={h.hexdigest()[:16]}-->"


OLD_ID_RE = re.compile(r'^<a id="([^"]+)"></a>$')


def old_ids(md: str) -> dict[str, list[str]]:
    """Heading slug -> the `<a id>` lines directly above it. A renamed heading
    keeps its former slug there, and the site keeps the matching id."""
    out: dict[str, list[str]] = {}
    pend: list[str] = []
    for line in md.splitlines():
        m = OLD_ID_RE.match(line.strip())
        if m:
            pend.append(m.group(1))
        elif line.startswith("#"):
            if pend:
                out[slug(line.lstrip("#"))] = pend
            pend = []
        elif line.strip():
            pend = []
    return out


def add_old_anchors(anchors: dict) -> None:
    """Point every former slug at the write-up its heading names now."""
    for doc in {d for d, s in anchors if s}:
        path = REPO / doc
        if not path.is_file():
            continue
        for new, olds in old_ids(_read(doc)).items():
            hit = anchors.get((doc, new))
            for old in olds:
                if hit:
                    anchors.setdefault((doc, old), hit)


def build_anchors() -> dict:
    """(repo doc path, lower-case slug) -> (site page, element id) for every
    area and write-up the three pages render, plus each doc's page itself."""
    anchors: dict = {}
    for kind, (page, doc) in PAGE.items():
        anchors[(doc, "")] = (page, "")
    # open: areas and their ### write-ups on one page
    page, doc = PAGE["open"]
    ids = Ids()
    for title, lines in split_sections(_read(doc), 2)[1:]:
        s = slug(title)
        if s in HAND_SECTIONS["open"]:
            continue
        aid = AREA_IDS["open"].get(s, s)
        ids.reserve(aid)
        anchors[(doc, s)] = (page, aid)
        for sub, _ in split_sections("\n".join(lines), 3)[1:]:
            anchors[(doc, slug(sub))] = (page, ids.make("w-", sub))
    # settled + falsified: index areas + every area page's ### write-ups
    for kind in AREA_INDEX:
        page, doc = PAGE[kind]
        ids = Ids()
        for area_slug, _title, area_docs in area_pages(kind):
            aid = AREA_IDS[kind].get(area_slug, area_slug)
            ids.reserve(aid)
            anchors[(doc, area_slug)] = (page, aid)
            for area_doc in area_docs:
                anchors[(area_doc, "")] = (page, aid)
                hub = area_hub(area_doc)
                if hub:
                    anchors[(hub, "")] = (page, aid)
                for title, lines in split_sections(_read(area_doc), 2)[1:]:
                    for sub, _ in split_sections("\n".join(lines), 3)[1:]:
                        ident = ids.make("w-", sub)
                        anchors[(area_doc, slug(sub))] = (page, ident)
                        anchors[(doc, slug(sub))] = (page, ident)
                        if hub:
                            anchors[(hub, slug(sub))] = (page, ident)
    add_old_anchors(anchors)
    return anchors


def _writeups(sections: list[tuple[str, list[str]]], ctx: Ctx, ids_map: dict, doc: str) -> str:
    if not sections:
        return ""
    items = []
    former = old_ids(_read(doc))
    for title, lines in sections:
        ident = ids_map[(doc, slug(title))][1]
        items += [f'<span id="{Ids().make("w-", old)}"></span>' for old in former.get(slug(title), [])]
        body = render_blocks(parse_blocks(lines), ctx)
        items.append(f'<details class="disclosure reg-writeup" id="{ident}"><summary>'
                     f'{inline(title, ctx)}</summary><div class="disclosure-body">{body}'
                     f"</div></details>")
    return ('<p class="reg-writeups"><strong>Long write-ups in this area</strong></p>\n' + "\n".join(items))


class Counter:
    def __init__(self) -> None:
        self.source = 0
        self.rendered = 0


def first_sentence(md: str) -> str:
    """The first sentence of a markdown cell, cut where `split_paras` would cut.

    The open page's thread index shows each thread's next step by its first
    sentence. No word is changed; a cell of one sentence comes back whole.
    """
    md = md.strip()
    masked = re.sub(r"`[^`]*`|\[[^\]]*\]\([^)]*\)", lambda m: "\x01" * len(m.group(0)), md)
    for m in re.finditer(r"(?<=[.?!])\s+(?=[A-Z\x01\[\"'(*])", masked):
        before = masked[:m.start()]
        if _ABBR_RE.search(before):
            continue
        if before.count("(") != before.count(")") or before.count("[") != before.count("]"):
            continue
        if before.count("**") % 2 or before.replace("**", "").count("*") % 2 or before.count('"') % 2:
            continue
        return md[:m.start()]
    return md


def status_head(status_md: str, ctx: Ctx) -> str:
    """A live status as its tag plus the parenthesised qualifier, as HTML."""
    word = re.match(r"^(open|partial|mostly resolved)", plain(status_md), re.I)
    tagcls = {"open": "tag-open", "partial": "tag-partial"}.get(
        (word.group(1).lower() if word else ""), "tag-mostly")
    rest = inline(status_md[len(word.group(1)):].lstrip(" -") if word else status_md, ctx)
    head = f'<span class="tag {tagcls}">{word.group(1)}</span>' if word else ""
    return head + (f' <span class="reg-note">{rest}</span>' if rest else "")


def _thread_table_hook(kind: str, ctx: Ctx, ids: Ids, counter: Counter, index: list | None = None,
                       area: tuple[str, str] = ("", "")):
    """Turn a register table into a filterable reg-table; leave others alone.

    On the open page each live row also lands in `index` as (area id, area
    title, card id, question, status, first sentence of its next step).
    """

    def hook(header: list[str], rows: list[list[str]]) -> str | None:
        h0 = plain(header[0]).lower() if header else ""
        hl = [plain(c).lower() for c in header]
        if h0 not in ("thread", "reading"):
            return None
        if kind == "open" and not rows:
            # A doc may keep an area's table header with no row under it; a
            # header over nothing reads as a rendering fault, not as "none".
            return '<p class="ore-empty">No open threads in this area.</p>'
        out = []
        for r in rows:
            r = (r + [""] * len(header))[:len(header)]
            counter.source += 1
            q = inline(r[0], ctx)
            ident = ids.make("t-" if kind == "settled" else ("x-" if kind == "falsified" else "o-"), plain(r[0]))
            if kind == "settled" and hl[:4] == ["thread", "status", "evidence", "answer"]:
                short = paren_short(r[1], "resolved")
                short_html = inline(short, ctx) if short else '<span class="reg-kw">resolved</span>'
                out.append(reg_row(ident, q, grade_cell(r[2], ctx),
                                   reg_label("Answer") + short_html,
                                   reg_why("Why", body_paras(r[3], ctx))))
            elif kind == "falsified" and hl[:3] == ["thread", "verdict", "why"]:
                short = paren_short(r[1], "falsified")
                short_html = inline(short, ctx) if short else '<span class="reg-kw">falsified</span>'
                out.append(reg_row(ident, reg_label("The reading that looked right") + q, "",
                                   reg_label("What is true") + short_html,
                                   reg_why("Why it looked right, and what killed it",
                                           body_paras(r[2], ctx))))
            elif h0 == "reading" and len(header) == 3:
                why = (body_paras(r[1], ctx, "<strong>Why it looked right:</strong> ")
                       + body_paras(r[2], ctx, "<strong>What is true:</strong> "))
                out.append(reg_row(ident, reg_label("The reading that looked right") + q, "",
                                   reg_label("What is true") + '<span class="reg-kw">falsified</span>',
                                   reg_why("Why it looked right, and what killed it", why)))
            elif h0 == "reading" and len(header) == 2:
                out.append(reg_row(ident, reg_label("The reading that looked right") + q, "", "",
                                   reg_why("What is true", body_paras(r[1], ctx))))
            elif kind == "open" and h0 == "thread":
                status = r[1]
                word = re.match(r"^(open|partial|mostly resolved)", plain(status), re.I)
                tagcls = {"open": "tag-open", "partial": "tag-partial"}.get(
                    (word.group(1).lower() if word else ""), "tag-mostly")
                rest = inline(status[len(word.group(1)):].lstrip(" -") if word else status, ctx)
                head = f'<span class="tag {tagcls}">{word.group(1)}</span>' if word else ""
                attr = f' data-row="{slug(r[0])}"' if word and LIVE_STATUS_RE.match(plain(status)) else ""
                # Four cells: what is known (with its grade) stands as the
                # card's short line, the next step as its body. Three cells:
                # everything past the status is the body.
                known = ""
                tail = r[2:]
                if len(hl) >= 4 and hl[2] == "what is known":
                    if r[2].strip():
                        known = reg_label("What is known") + inline(r[2], ctx)
                    tail = r[3:]
                close = "".join(body_paras(c, ctx) for c in tail if c.strip())
                if close:
                    close = reg_label("What would close it") + close
                note = f' <span class="reg-note">{rest}</span>' if rest else ""
                out.append(reg_row(ident, q, head + note, known, close, attr))
                if index is not None and attr:
                    nxt = next((c for c in tail if c.strip()), "")
                    index.append((area[0], area[1], ident, q, status_head(status, ctx),
                                  inline(first_sentence(nxt), ctx) if nxt else ""))
            else:
                return None
            counter.rendered += 1
        # No <thead>: a card carries its own labels, and a header row over a
        # one-column list of cards would name columns that are not there.
        return (f'<div class="table-wrap reg-wrap"><table class="reg-table reg-{kind}" role="presentation">'
                '\n    <tbody role="list">\n      ' + "\n      ".join(out)
                + "\n    </tbody>\n  </table></div>")

    return hook


def _count_thread_rows(md: str) -> int:
    n = 0
    for b in parse_blocks(md.splitlines()):
        if b[0] == "table" and b[1] and plain(b[1][0]).lower() in ("thread", "reading"):
            n += len(b[2])
    return n


def render(kind: str, site_pages: set[str]) -> tuple[str, str, str]:
    """(nav html, body html, thread index html) for one register page.

    The thread index is the open page's one-line-per-thread list; the other
    kinds return it empty.
    """
    page, doc = PAGE[kind]
    anchors = build_anchors()
    ids = Ids()
    for (_, _), (p, ident) in anchors.items():
        if p == page and ident:
            ids.reserve(ident)
    counter = Counter()
    counter_src = 0
    nav, sections = [], []
    index: list = []

    def area(area_slug: str, title_md: str, parts: list, intro: str, extra: str = "") -> None:
        """One area section; `parts` is [(ctx, body lines, ### write-ups, source doc)]."""
        aid = AREA_IDS[kind].get(area_slug, area_slug)
        nonlocal counter_src
        first = counter.rendered
        body = ""
        for ctx, body_md, writeups, src_doc in parts:
            hook = _thread_table_hook(kind, ctx, ids, counter, index if kind == "open" else None,
                                      (aid, plain(title_md)))
            counter_src += _count_thread_rows("\n".join(body_md))
            body += render_blocks(parse_blocks(body_md), ctx, hook) + "\n" + _writeups(writeups, ctx, anchors, src_doc)
        cls = "doc-section reg-area" if kind != "open" else "doc-section"
        ctx0 = parts[0][0]
        n = counter.rendered - first
        chip = html.escape(plain(title_md))
        if kind != "open":
            chip += f" ({n})"
            noun = "readings" if kind == "falsified" else "threads"
            body = (f'<details class="reg-fold"><summary>{noun.capitalize()} in this area ({n})</summary>\n'
                    + body + extra + "\n</details>")
            extra = ""
        nav.append(f'<a href="#{aid}">{chip}</a>')
        sections.append(
            f'<section class="{cls}" id="{aid}" data-doc="{area_slug}">\n'
            f"  <h2>{inline(title_md, ctx0)}</h2>\n"
            + (f"  <p>{intro}</p>\n" if intro else "")
            + body + extra
            + "\n</section>")

    if kind == "open":
        md = _read(doc)
        for title, lines in split_sections(md, 2)[1:]:
            s = slug(title)
            if s in HAND_SECTIONS[kind]:
                continue
            ctx = Ctx(doc, page, anchors, site_pages)
            subs = split_sections("\n".join(lines), 3)
            extra = ""
            if s in OPEN_SEE_ALSO:
                links = " ".join(f'<a href="{h}">{t}</a>' for h, t in OPEN_SEE_ALSO[s])
                extra = ('\n  <div class="see-also"><span class="see-also-label">Reference</span> '
                         + links + "</div>")
            area(s, title, [(ctx, subs[0][1], subs[1:], doc)], BLURBS.get(kind, {}).get(s, ""), extra)
            index.extend(_section_threads(s, title, subs, ctx, anchors))
    else:
        for area_slug, title, area_docs in area_pages(kind):
            parts, intro = [], BLURBS.get(kind, {}).get(area_slug, "")
            for area_doc in area_docs:
                amd = _read(area_doc)
                ctx = Ctx(area_doc, page, anchors, site_pages)
                top = split_sections(amd, 2)
                if not intro:
                    # Intro: the area page's own description, past the register boilerplate.
                    intro_paras = [b for b in parse_blocks(top[0][1]) if b[0] == "p"
                                   and not b[1].startswith("# ")
                                   and not b[1].startswith("One area of")
                                   and not b[1].startswith("The evidence grades")]
                    intro = " ".join(inline(b[1], ctx) for b in intro_paras[:1])
                body_lines: list[str] = []
                writeups: list = []
                for t, lines in top[1:]:
                    if slug(t) == "detailed-write-ups":
                        continue
                    subs = split_sections("\n".join(lines), 3)
                    if slug(t) != "threads":
                        body_lines += ["", f"### {t}", ""]
                    body_lines += subs[0][1]
                    writeups += subs[1:]
                parts.append((ctx, body_lines, writeups, area_doc))
            srcs = ", ".join(f'<a href="{REPO_BLOB}/{d}" target="_blank" rel="noopener"><code>{d}</code></a>'
                             for d in area_docs)
            src = f'<p class="reg-src">Source: {srcs}</p>'
            area(area_slug, title, parts, intro, "\n" + src)

    if counter.rendered != counter_src:
        raise RuntimeError(
            f"register {kind}: rendered {counter.rendered} thread rows of {counter_src} in the source"
        )
    nav_html = ('<nav class="see-also reg-nav" aria-label="Areas on this page">\n'
                '    <span class="see-also-label">Jump to</span>\n    '
                + "\n    ".join(nav)
                + "\n  </nav>")
    return nav_html, stamp(kind) + "\n" + "\n\n".join(sections), render_index(index)


CLOSES_RE = re.compile(r"^\*?(?:closes it|next step)[:.]?\*?[:.]?\s*", re.IGNORECASE)


def _section_threads(area_slug: str, title_md: str, subs: list, ctx: Ctx, anchors: dict) -> list:
    """Index entries for the `###` write-ups that are threads of their own.

    Same rule as `open_area_counts`: the write-up opens on a live status line
    and no row of the area's table links to it. Its next step is the paragraph
    that opens `*Closes it:*`.
    """
    if area_slug in HAND_SECTIONS["open"] or area_slug == "recently-corrected":
        return []
    aid = AREA_IDS["open"].get(area_slug, area_slug)
    body = "\n".join(subs[0][1])
    out = []
    for t, sl in subs[1:]:
        if "#" + slug(t) in body:
            continue
        first = next((l for l in sl if l.strip()), "")
        bare = plain(first).strip().lstrip("*").strip()
        if not SECTION_STATUS_RE.match(bare):
            continue
        status = re.sub(r"^\*?status:\*?\s*", "", first.strip(), flags=re.IGNORECASE)
        status = re.split(r"\s+-\s+", status, maxsplit=1)[0]
        nxt = ""
        for b in parse_blocks(sl):
            if b[0] == "p" and CLOSES_RE.match(b[1]):
                nxt = CLOSES_RE.sub("", b[1], count=1)
                break
        ident = anchors.get((OPEN_DOC, slug(t)), (None, slug(t)))[1]
        out.append((aid, plain(title_md), ident, inline(t, ctx), status_head(status, ctx),
                    inline(first_sentence(nxt), ctx) if nxt else ""))
    return out


def render_index(index: list) -> str:
    """Every live thread on one line: question, status, first step to close it."""
    if not index:
        return ""
    rows, last = [], None
    for aid, atitle, ident, q, status, nxt in index:
        if aid != last:
            rows.append(f'<tr class="ore-index-area"><th colspan="3" scope="colgroup">'
                        f'<a href="#{aid}">{html.escape(atitle)}</a></th></tr>')
            last = aid
        rows.append(f'<tr><td><a href="#{ident}">{q}</a></td><td>{status}</td><td>{nxt}</td></tr>')
    return ('<div class="table-wrap"><table class="ore-index">\n'
            '    <thead><tr><th>Question</th><th>Status</th><th>What would close it</th></tr></thead>\n'
            '    <tbody>\n      ' + "\n      ".join(rows) + "\n    </tbody>\n  </table></div>")


# A `###` write-up on the open page is a thread of its own (not the long form
# of a table row) when its first line states a live status, in any of the
# three spellings the doc uses: `open`, **Status: open.**, *Status:* open.
SECTION_STATUS_RE = re.compile(r"^(?:status:\s*)?(open|partial|mostly\s+resolved)\b", re.IGNORECASE)


def open_area_counts() -> list[tuple[str, str, dict]]:
    """(area slug, area title, {status: count}) for each live-hunt area of the open doc.

    Counts the live rows of the area's thread table plus each `###` section
    that opens on a live status line and is not linked from the table (a
    linked section is a row's long form, already counted as the row).
    """
    md = _read(OPEN_DOC)
    out = []
    for title, lines in split_sections(md, 2)[1:]:
        s = slug(title)
        if s in HAND_SECTIONS["open"] or s == "recently-corrected":
            continue
        subs = split_sections("\n".join(lines), 3)
        top = subs[0][1]
        counts = {"open": 0, "partial": 0, "mostly resolved": 0}
        for b in parse_blocks(top):
            if b[0] == "table" and b[1] and plain(b[1][0]).lower() == "thread":
                for r in b[2]:
                    m = LIVE_STATUS_RE.match(plain(r[1]) if len(r) > 1 else "")
                    if m:
                        counts[re.sub(r"\s+", " ", m.group(1).lower())] += 1
        body = "\n".join(top)
        for t, sl in subs[1:]:
            if "#" + slug(t) in body:
                continue
            first = next((l for l in sl if l.strip()), "")
            m = SECTION_STATUS_RE.match(plain(first).strip().lstrip("*").strip())
            if m:
                counts[re.sub(r"\s+", " ", m.group(1).lower())] += 1
        out.append((s, title, counts))
    return out


def render_summary(kind: str) -> str:
    """The open page's at-a-glance table: live hunts per area, by status."""
    if kind != "open":
        return ""
    areas = open_area_counts()
    total = sum(sum(c.values()) for _, _, c in areas)
    peak = max([sum(c.values()) for _, _, c in areas] + [1])
    rows = []
    for s, title, c in areas:
        n = sum(c.values())
        aid = AREA_IDS["open"].get(s, s)
        parts = [f'<span class="tag {cls}">{c[w]} {w}</span>'
                 for w, cls in (("open", "tag-open"), ("partial", "tag-partial"),
                                ("mostly resolved", "tag-mostly")) if c[w]]
        split = " ".join(parts) if parts else '<span class="reg-kw">nothing open</span>'
        pct = round(100 * n / peak)
        bar = (f'<span class="ore-bar" role="img" aria-label="{n} live">'
               f'<span style="width:{pct}%"></span></span>')
        rows.append(
            f'<tr><td><a href="#{aid}">{html.escape(plain(title))}</a></td>'
            f'<td class="num">{n}</td><td>{bar}</td><td>{split}</td>'
            f'<td>{BLURBS["open"].get(s, "")}</td></tr>')
    return ('<div class="table-wrap"><table class="ore-summary">\n'
            '    <thead><tr><th>Area</th><th>Live</th><th></th><th>By status</th>'
            '<th>What the area covers</th></tr></thead>\n    <tbody>\n      '
            + "\n      ".join(rows)
            + f'\n    </tbody>\n    <tfoot><tr><td>All areas</td><td class="num">{total}</td>'
              '<td></td><td></td><td></td></tr></tfoot>\n  </table></div>')


def expand(body: str, site_pages: set[str]) -> str:
    """Replace every register marker in a fragment with its rendering."""
    for kind in PAGE:
        nav_m, body_m = f"<!--REGISTER-NAV:{kind}-->", f"<!--REGISTER:{kind}-->"
        idx_m = f"<!--REGISTER-INDEX:{kind}-->"
        if nav_m in body or body_m in body or idx_m in body:
            nav, rendered, index = render(kind, site_pages)
            body = body.replace(nav_m, nav).replace(body_m, rendered).replace(idx_m, index)
        sum_m = f"<!--REGISTER-SUMMARY:{kind}-->"
        if sum_m in body:
            body = body.replace(sum_m, render_summary(kind))
    return body
