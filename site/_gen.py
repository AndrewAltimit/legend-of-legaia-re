#!/usr/bin/env python3
"""Generate the multi-page site from per-page content fragments.

Layout is shared via JS (site/js/layout.js), so each generated HTML file is
just <head> + <main> with the page-specific content. The sidebar nav, TOC
rail, and prev/next footer are injected at runtime by layout.js.

Also writes:
  - site/search-index.json: one entry per (page, h2/h3 heading, and each h4
    that carries an id) plus one
    root entry per page. Drives the in-page search overlay.
  - site/scenes.json: curated CDNAME -> category map for the asset viewer's
    Scene filter (Towns / Field areas / Battle / Cutscenes / Audio / Other).
  - site/shops.json: joined shop + item + weapon + armor + accessory data
    that the interactive shops page consumes.
  - site/world.json: per-town summary (CDNAME labels, enemies, bosses,
    shops, casino, fishing) for the world page.
  - site/sitemap.xml, site/robots.txt, site/404.html: SEO surface. Every
    page also gets a meta description (curated for landing pages, derived
    from the lede otherwise), a canonical URL, Open Graph / Twitter cards
    pointing at img/social-card.png, and schema.org JSON-LD.

Run from the repo root:
    python3 site/_gen.py
"""
from __future__ import annotations
import base64
import hashlib
import html
import json
import posixpath
import re
import sys
import tomllib
from html.parser import HTMLParser
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import _registers  # noqa: E402
import _scores  # noqa: E402

ROOT = Path(__file__).resolve().parent
CONTENT = ROOT / "_content"
REPO_ROOT = ROOT.parent
GAMEDATA = REPO_ROOT / "data" / "gamedata"
DISC_PATCHING_TOML = CONTENT / "writeups" / "disc-patching" / "mods.toml"

# Base for linking a committed repo file (the `<repo>/blob/main/<path>` form the
# pages already use for "full reference" links).
REPO_BLOB = "https://github.com/AndrewAltimit/legend-of-legaia-re/blob/main"

# ---------------------------------------------------------------------------
# SEO / social metadata
# ---------------------------------------------------------------------------
# GitHub Pages project-site origin. Canonical URLs, the sitemap, and the
# Open Graph tags are all absolute against this base.
SITE_URL = "https://andrewaltimit.github.io/legend-of-legaia-re"
SITE_NAME = "Legend of Legaia RE"
SOCIAL_CARD = f"{SITE_URL}/img/social-card.png"
THEME_COLOR = "#0d1117"

# Site-wide fallback description (also the home page's og:description).
DEFAULT_DESCRIPTION = (
    "Legend of Legaia (PSX, 1998) reverse engineered: play the "
    "from-scratch engine port in your browser via WebAssembly, browse every "
    "asset, patch your disc with the randomizer, and read byte-level format "
    "docs. Bring your own disc image - no Sony data is distributed."
)

# Hand-written <title> overrides for the landing pages search engines should
# surface. Everything else gets "{title} - Legend of Legaia RE". The override
# is the FULL title (no suffix appended), so it can lead with the game name.
TITLE_OVERRIDES: dict[str, str] = {
    "home": "Legend of Legaia Reverse Engineering - Playable Engine Port, Asset Viewers & Randomizer",
    "play": "Play Legend of Legaia in the Browser - WASM Engine Port",
    "viewer": "Legend of Legaia Asset Viewer - Textures, Models & Sound (WASM)",
    "media": "Legend of Legaia Media Browser - Music, FMVs & Voice (WASM)",
    "monsters": "Legend of Legaia Enemy Table - Stats, Drops & 3D Models",
    "characters": "Legend of Legaia Characters - Field & Battle Models",
    "npcs": "Legend of Legaia NPCs - Every Townsperson in 3D",
    "minigames": "Play Legend of Legaia Minigames in the Browser",
    "modes": "Legend of Legaia Port Custom Game Modes (Experimental) - Hold'em, Grid Duel, Golf & Racing in 3D in the Browser",
    "world": "Legend of Legaia World Guide - Towns, Enemies, Shops & Fishing",
    "world-overview": "Legend of Legaia World Map in 3D - WebGL Viewer",
    "disc-map": "Legend of Legaia Disc Map - Every Sector, File and PROT.DAT Entry",
    "shops": "Legend of Legaia Shops & Vendors - Full Inventories and Prices",
    "arts": "Legend of Legaia Tactical Arts List - Inputs, AP & Damage",
    "magic": "Legend of Legaia Seru Magic & Summons - Every Cast in 3D",
    "tooling/rom-patcher": "Legend of Legaia Randomizer - In-Browser ROM Patcher",
    "tooling/save-editor": "Legend of Legaia Save Editor - Edit a Memory Card in the Browser",
    "tooling/translation-workbench": "Legend of Legaia Translation Workbench - Edit a Language Pack in the Browser",
    "tooling/expansion-workbench": "Legend of Legaia Expansion Workbench - Build an Expansion Pack in the Browser",
    "guides/vrchat-world": "Legend of Legaia in VRChat - Build a World from Your Own Disc",
    "guides/index": "Legend of Legaia Guides - Play, Mod, Translate, Glitches Explained",
    "guides/desktop-apps": "Legaia Explorer and the Native Legend of Legaia Port - Download and Run",
    "guides/android": "Legend of Legaia on Android - Phones, Tablets and Retroid Handhelds",
    "guides/faq": "Legend of Legaia Port Player FAQ - Disc, Saves, Original Mode, Controls, Party, Packs",
}

# Hand-written meta descriptions for the same landing pages. Everything else
# derives its description from the page's own lede paragraph, falling back to
# DEFAULT_DESCRIPTION when a page has no lede.
DESCRIPTIONS: dict[str, str] = {
    "home": DEFAULT_DESCRIPTION,
    "play": (
        "Play Legend of Legaia in your browser, New Game to the credits: a "
        "WebAssembly engine port with retail movement, NPC dialogue, battles, "
        "menus, and memory-card saves, running from your own disc image. Plays with a "
        "controller, keyboard or touch, or in VR (WebXR)."
    ),
    "viewer": (
        "Browse Legend of Legaia's textures, 3D models, dialog, and sound "
        "banks in your browser. The WASM asset viewer decodes everything "
        "locally from your own disc image - nothing is uploaded."
    ),
    "media": (
        "Listen to Legend of Legaia's music, watch its FMV cutscenes, and "
        "hear the voice audio in your browser - decoded locally from your "
        "own disc image."
    ),
    "monsters": (
        "Every Legend of Legaia enemy with stats, item drops, steals, which "
        "Seru-magic side-effects it can take, and rotating 3D battle models, "
        "decoded from the disc's own data tables."
    ),
    "characters": (
        "Legend of Legaia's party in 3D: Vahn, Noa, Gala and their Ra-Seru "
        "forms, with field and battle meshes assembled the way the game "
        "builds them."
    ),
    "npcs": (
        "Every Legend of Legaia NPC rendered in 3D from the scene files: "
        "townsfolk, shopkeepers, and story characters, browsable per town."
    ),
    "minigames": (
        "Play Legend of Legaia's minigames in the browser: the casino slot "
        "machine, Noa's dance, and Baka Fighter - with the retail step "
        "charts, odds, and payout tables read from your disc."
    ),
    "modes": (
        "Play the Legend of Legaia port's custom game modes - part of the experimental, unfinished expansion pack - in 3D in your browser, "
        "from your own disc: Texas Hold'em, the Grid Duel card game, mini-golf "
        "and checkpoint racing, laid out in the world."
    ),
    "world": (
        "Town-by-town guide to Legend of Legaia's world, assembled from the "
        "disc: enemies, bosses, shops, casino games, and fishing spots per "
        "area."
    ),
    "world-overview": (
        "Fly through Legend of Legaia's entire world in 3D: every kingdom, "
        "town, and field scene rendered in WebGL from your own disc image, "
        "with VR support."
    ),
    "disc-map": (
        "An interactive map of the Legend of Legaia disc: every ISO9660 file and "
        "every PROT.DAT entry as nested boxes sized by sector count, coloured by "
        "format and linked to its format documentation."
    ),
    "shops": (
        "Every shop and vendor in Legend of Legaia with full inventories and "
        "prices, joined from the game's own item, weapon, and armor tables."
    ),
    "arts": (
        "Complete Legend of Legaia Tactical Arts list with button inputs, AP "
        "costs, and damage data, cross-checked against the game's own move "
        "tables."
    ),
    "magic": (
        "Every Legend of Legaia Seru-magic cast animated in 3D, including the "
        "Ra-Seru and Sim-Seru summons Meta, Ozma, Terra, Horn, Jedo, Palma "
        "and Mule - decoded in your browser from your own disc image."
    ),
    "tooling/rom-patcher": (
        "Randomize Legend of Legaia in your browser: drops, encounters, "
        "chests, shops, doors, and more, patched client-side onto your own "
        "disc image. The disc never leaves your machine."
    ),
    "tooling/save-editor": (
        "Edit a Legend of Legaia memory card or save in your browser: coins, "
        "gold, party stats and items within the game's limits, with fixes for "
        "broken values. Reads .mcr, .mcd, .srm, .gme, .vmp, .mcs, .psx, .psv "
        "and more; nothing is uploaded."
    ),
    "tooling/translation-workbench": (
        "Translate Legend of Legaia in your browser: edit a language pack "
        "against your own disc with live byte and on-screen width checks, see "
        "how much room every name, label and scene has, and download a "
        "shareable pack. The disc never leaves your machine."
    ),
    "tooling/expansion-workbench": (
        "Build a Legend of Legaia expansion pack in your browser: new monsters, "
        "bosses, quests, dialogue, trading cards, game modes and tile-painted "
        "maps, validated against your own disc and exported as one shareable "
        ".lxpack. The disc never leaves your machine."
    ),
    "quickstart": (
        "Get started with the Legend of Legaia RE tools: extract every asset "
        "from your disc, view them interactively, and boot the engine port "
        "in minutes."
    ),
    "architecture": (
        "The layers of the Legend of Legaia RE project, from raw PSX disc "
        "sectors to a running from-scratch engine: formats, parsers, "
        "subsystems, and the WASM port."
    ),
    "crates": (
        "An interactive map of the Legend of Legaia RE workspace: every crate "
        "in its layer, what it uses and what uses it, and the path a scene "
        "takes from disc sectors to pixels in the native and browser hosts."
    ),
    "guides/vrchat-world": (
        "Turn a Legend of Legaia town into a private VRChat world: export any "
        "scene from your own disc as glTF, then build it in Unity with the "
        "project's kit - walkable retail terrain, animated villagers, doors "
        "that teleport you inside, and the scene's music on loop."
    ),
    "guides/index": (
        "Guides to playing the Legend of Legaia port, using its tools, modding and "
        "translating your disc, expansion packs, and the game's glitches explained."
    ),
    "guides/desktop-apps": (
        "Download Legaia Explorer and the native Legend of Legaia port for "
        "Windows, macOS or Linux, get past SmartScreen and Gatekeeper on the "
        "first start, and make a disc image from your own copy of the game."
    ),
    "guides/android": (
        "Play the Legend of Legaia port on Android: install the APK, choose "
        "your own disc image with the file picker, touch controls, Retroid and "
        "Bluetooth controllers, where saves live and how updates install."
    ),
    "guides/faq": (
        "Answers for players of the Legend of Legaia port: which disc image it "
        "needs, where saves live, playing the original with no enhancements, "
        "controllers, changing the party mid-game, expansion packs, other "
        "languages, and what to try when something goes wrong."
    ),
    "writeups/index": (
        "Technical articles from reverse engineering Legend of Legaia: the cause of "
        "a retail softlock, fishing's rarest catch, the causes of the glitches on the "
        "community's list, and the methods used to patch a finished disc."
    ),
    "writeups/glitches/index": (
        "Legend of Legaia's known glitches and oversights, listed by what you see: "
        "how to make each one happen, why it happens in plain words, whether it "
        "helps you, and the addresses behind it."
    ),
}

# Pages that are interactive WASM/WebGL applications rather than articles -
# they get WebApplication JSON-LD and og:type=website.
APP_PAGE_KEYS: set[str] = {
    "play", "viewer", "media", "minigames", "modes", "monsters", "characters",
    "npcs", "world-overview", "disc-map", "tooling/rom-patcher", "tooling/save-editor",
    "tooling/translation-workbench", "tooling/expansion-workbench",
}


def canonical_url(out_path: str) -> str:
    """Canonical URL for a generated page (directory indexes canonicalize to
    the trailing-slash form GitHub Pages serves)."""
    if out_path == "index.html":
        return SITE_URL + "/"
    if out_path.endswith("/index.html"):
        return f"{SITE_URL}/{out_path[: -len('index.html')]}"
    return f"{SITE_URL}/{out_path}"


def _clip_description(text: str, limit: int = 220) -> str:
    """Clip lede text to a meta-description length on a word boundary."""
    text = re.sub(r"\s+", " ", text).strip()
    if len(text) <= limit:
        return text
    cut = text[:limit].rsplit(" ", 1)[0].rstrip(",;:")
    return cut + "…"


def _jsonld_for(active_key: str, page_title: str, description: str, canonical: str) -> str:
    """Structured data: the home page declares the site + the application and
    ties both to the original game; app pages are WebApplications; everything
    else is a TechArticle."""
    website = {"@type": "WebSite", "name": SITE_NAME, "url": SITE_URL + "/"}
    if active_key == "home":
        data: dict = {
            "@context": "https://schema.org",
            "@graph": [
                {**website, "description": DEFAULT_DESCRIPTION},
                {
                    "@type": "SoftwareApplication",
                    "name": SITE_NAME,
                    "url": SITE_URL + "/",
                    "description": DEFAULT_DESCRIPTION,
                    "applicationCategory": "GameApplication",
                    "operatingSystem": "Web browser (WebAssembly), Linux, Windows",
                    "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
                    "license": f"{REPO_BLOB}/LICENSE",
                    "codeRepository": "https://github.com/AndrewAltimit/legend-of-legaia-re",
                    "about": {
                        "@type": "VideoGame",
                        "name": "Legend of Legaia",
                        "gamePlatform": "PlayStation",
                        "datePublished": "1998",
                    },
                },
            ],
        }
    elif active_key in APP_PAGE_KEYS:
        data = {
            "@context": "https://schema.org",
            "@type": "WebApplication",
            "name": page_title,
            "url": canonical,
            "description": description,
            "applicationCategory": "GameApplication",
            "browserRequirements": "Requires WebAssembly",
            "isPartOf": website,
        }
    else:
        data = {
            "@context": "https://schema.org",
            "@type": "TechArticle",
            "headline": page_title,
            "url": canonical,
            "description": description,
            "isPartOf": website,
        }
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"))


def seo_head(out_path: str, active_key: str, title: str, description: str) -> tuple[str, str]:
    """Return (page_title, head-metadata block) for a generated page."""
    page_title = TITLE_OVERRIDES.get(active_key, f"{title} - {SITE_NAME}")
    canonical = canonical_url(out_path)
    og_type = "website" if active_key == "home" or active_key in APP_PAGE_KEYS else "article"
    esc_title = html.escape(page_title, quote=True)
    esc_desc = html.escape(description, quote=True)
    jsonld = _jsonld_for(active_key, page_title, description, canonical)
    # </script> can't appear inside an inline script; escape defensively.
    jsonld = jsonld.replace("</", "<\\/")
    lines = [
        f'<meta name="description" content="{esc_desc}">',
        f'  <link rel="canonical" href="{canonical}">',
        f'  <meta name="theme-color" content="{THEME_COLOR}">',
        f'  <meta property="og:site_name" content="{SITE_NAME}">',
        f'  <meta property="og:type" content="{og_type}">',
        f'  <meta property="og:title" content="{esc_title}">',
        f'  <meta property="og:description" content="{esc_desc}">',
        f'  <meta property="og:url" content="{canonical}">',
        f'  <meta property="og:image" content="{SOCIAL_CARD}">',
        '  <meta property="og:image:width" content="1200">',
        '  <meta property="og:image:height" content="630">',
        '  <meta name="twitter:card" content="summary_large_image">',
        f'  <meta name="twitter:title" content="{esc_title}">',
        f'  <meta name="twitter:description" content="{esc_desc}">',
        f'  <meta name="twitter:image" content="{SOCIAL_CARD}">',
        f'  <script type="application/ld+json">{jsonld}</script>',
    ]
    return page_title, "\n".join(lines)


def _committed_md_index() -> tuple[set[str], dict[str, str]]:
    """Index the committed Markdown files the site can link to: everything under
    `docs/` and `crates/` plus the top-level `*.md` (README / CLAUDE). Returns
    `(paths, by_basename)` where `paths` is the set of repo-relative paths and
    `by_basename` maps a basename to its path **only when that basename is
    unique** (ambiguous basenames like `README.md` are left out so they only
    resolve via an exact path). Deliberately excludes generated trees (`target/`)
    and the agent-only memory files (which live outside the repo), so an
    unresolved reference - e.g. a `project_*.md` memory note - is left as plain
    text rather than linked to a 404."""
    paths: set[str] = set()
    for base in ("docs", "crates"):
        for p in (REPO_ROOT / base).rglob("*.md"):
            paths.add(p.relative_to(REPO_ROOT).as_posix())
    for p in REPO_ROOT.glob("*.md"):
        paths.add(p.name)
    by_basename: dict[str, str] = {}
    clash: set[str] = set()
    for path in paths:
        name = path.rsplit("/", 1)[-1]
        if name in by_basename:
            clash.add(name)
        by_basename[name] = path
    for name in clash:
        by_basename.pop(name, None)
    return paths, by_basename


def _resolve_md(ref: str, paths: set[str], by_basename: dict[str, str]) -> str | None:
    """Resolve a Markdown reference as written in page prose to a committed
    repo-relative path, or `None` if it isn't a committed file. Tries the
    reference verbatim, then under `docs/`, then by unique basename - covering
    full paths (`docs/...`, `crates/.../README.md`), docs-relative paths
    (`subsystems/foo.md`), and bare filenames (`extraction.md`)."""
    ref = ref.strip().removeprefix("./")
    if ref in paths:
        return ref
    docs_rel = f"docs/{ref}"
    if docs_rel in paths:
        return docs_rel
    return by_basename.get(ref.rsplit("/", 1)[-1])


_MD_CODE_RE = re.compile(r"<code>([^<>]+?\.md)</code>")


def autolink_md_refs(body: str, paths: set[str], by_basename: dict[str, str]) -> str:
    """Wrap every bare `<code>PATH.md</code>` whose path resolves to a committed
    repo file in a link to that file on GitHub. Skips `<code>` spans already
    inside an `<a>` (so the existing full-reference links aren't double-wrapped)
    and references that don't resolve to a committed file."""

    def inside_anchor(upto: str) -> bool:
        return upto.rfind("<a ") > upto.rfind("</a>")

    def repl(m: re.Match) -> str:
        if inside_anchor(body[: m.start()]):
            return m.group(0)
        resolved = _resolve_md(m.group(1), paths, by_basename)
        if resolved is None:
            return m.group(0)
        return (
            f'<a href="{REPO_BLOB}/{resolved}" target="_blank" rel="noopener">'
            f"{m.group(0)}</a>"
        )

    return _MD_CODE_RE.sub(repl, body)


# ---------------------------------------------------------------------------
# Inline code that must not break
# ---------------------------------------------------------------------------
# A browser may break a line after any hyphen, so `--equipment-drops` and
# `engine-core` split mid-name in running prose and in narrow table cells. An
# inline <code> that is ONE short hyphenated token gets `class="nb"`
# (`white-space: nowrap` in styles.css). The length cap is what keeps it safe
# on a phone: 32 monospace characters fit a 360px screen's text column, and a
# longer span keeps its break opportunities. Spans with attributes are left
# alone, so a hand-written class always wins.
_NB_CODE_RE = re.compile(r"<code>([^<>\s]{2,32})</code>")


def mark_unbreakable_code(body: str) -> str:
    def repl(m: re.Match) -> str:
        token = html.unescape(m.group(1))
        if "-" not in token.strip("-") and not token.startswith("-"):
            return m.group(0)
        if len(token) > 32:
            return m.group(0)
        return f'<code class="nb">{m.group(1)}</code>'

    return _NB_CODE_RE.sub(repl, body)


# A figure several pages share: `<!--SHARED:disc-path:prot-->` in a fragment is
# replaced by `_content/_shared/disc-path.html`, with the parts between
# `<!--[prot]-->` and `<!--[/]-->` kept and the other pages' parts dropped.
_SHARED_RE = re.compile(r"<!--SHARED:([\w-]+):([\w-]+)-->")
_SHARED_PART_RE = re.compile(r"<!--\[([\w-]+)\]-->(.*?)<!--\[/\]-->", re.S)


def expand_shared(body: str) -> str:
    def repl(m: re.Match) -> str:
        name, step = m.group(1), m.group(2)
        text = (CONTENT / "_shared" / f"{name}.html").read_text(encoding="utf-8")
        if f"<!--[{step}]-->" not in text:
            raise SystemExit(f"shared figure {name} has no part for {step!r}")
        return _SHARED_PART_RE.sub(lambda p: p.group(2) if p.group(1) == step else "", text).strip()

    return _SHARED_RE.sub(repl, body)


# ---------------------------------------------------------------------------
# Glossary auto-linking
# ---------------------------------------------------------------------------
# On a docs page, the FIRST prose occurrence of a glossary term becomes a
# link to its entry on reference/glossary.html (`<a class="gl">`, styled as a
# dotted underline in the text colour so it does not read as navigation).
#
# The list is an allowlist on purpose. Much of the glossary is project
# shorthand whose word has a second, ordinary sense on the same pages (arm,
# seat, pass, gate, cue, band, lane, host, port, overlay, kernel, probe,
# scene, pack, sector, actor, film, still, formation, "the hand"); a matcher
# cannot tell the senses apart, and a wrong-sense link is worse than none.
# Only terms with one sense across the site are here. Those others stay
# hand-linked, where an author has read the sentence.
#
# Rules, all of which keep the pass deterministic and conservative:
#   - docs sections only (GLOSSARY_SECTIONS), never the glossary itself, and
#     never a term on the page its own glossary entry points at;
#   - text inside `section.doc-section` and inside a <p>, <li> or <dd>;
#   - never inside a link, code, a heading, a table, a figure, an SVG, a
#     <pre>, a <summary>, a <dt>, a `.lede`, a page's own vocabulary box
#     (`dl.kv.terms`), a provenance line, or any element (or descendant of
#     one) that carries `data-no-glossary` - the opt-out, on a paragraph, a
#     section or a whole list;
#   - a term the page already links by hand (any href ending in its
#     `glossary.html#t-...`) is not linked again;
#   - acronyms match case-sensitively and whole (an optional plural `s`),
#     phrases case-insensitively; neither matches inside a longer identifier
#     (`CDNAME.TXT`, `engine-seru-x`);
#   - a slug missing from the glossary fragment is skipped with a warning,
#     so a glossary edit cannot produce a dead link.
GLOSSARY_SECTIONS = ("subsystems/", "formats/", "reference/", "tooling/", "guides/", "writeups/")
GLOSSARY_PAGE = "reference/glossary.html"
# (term, glossary slug, case-sensitive)
GLOSSARY_AUTOLINK: list[tuple[str, str, bool]] = [
    ("PROT.DAT", "t-prot-dat", True),
    ("CDNAME", "t-cdname", True),
    ("LZS", "t-lzs", True),
    ("DATA_FIELD", "t-data-field", True),
    ("CLUT", "t-clut", True),
    ("TMD", "t-tmd", True),
    ("TIM", "t-tim", True),
    ("ANM", "t-anm", True),
    ("VAB", "t-vab-seq", True),
    ("XA", "t-xa", True),
    ("MDEC", "t-str-mdec", True),
    ("GTE", "t-gte", True),
    ("EDC", "t-sector-edc-ecc", True),
    ("PPF", "t-patcher-ppf", True),
    ("Ghidra", "t-mips-ghidra", True),
    ("GameShark", "t-gameshark", True),
    ("Seru", "t-seru", True),
    ("Tactical Arts", "t-tactical-arts", True),
    ("AP gauge", "t-ap-gauge", False),
    ("ordering table", "t-ordering-table", False),
    ("depth cue", "t-depth-cue", False),
    ("PSX mode", "t-psx-mode", False),
    ("hblank", "t-hblank-frame-cost", False),
    ("vsync", "t-vsync-pass-frame-step", False),
    ("story flag", "t-story-flag", False),
    ("save block", "t-save-block", False),
    ("battle context", "t-battle-context-ctx", False),
    ("action state machine", "t-action-state-machine", False),
    ("cast module", "t-cast-module", False),
    ("field VM", "t-field-vm", False),
    ("move VM", "t-move-vm", False),
    ("save state", "t-save-state", False),
    ("cold boot", "t-capture-provenance", False),
    ("kernel differential", "t-kernel-differential", False),
    ("full-game ladder", "t-full-game-ladder", False),
    ("evidence grade", "t-evidence-grade", False),
    ("disc-gated test", "t-disc-gated-test", False),
    ("forced formation", "t-forced-formation", False),
    ("faithful mode", "t-faithful-mode-enhancement", False),
    ("sidecar", "t-sidecar", False),
    ("stager", "t-stager", False),
]

_GL_VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta",
            "source", "track", "wbr"}
# Elements whose text is never linked.
_GL_SKIP = {"a", "code", "pre", "kbd", "samp", "h1", "h2", "h3", "h4", "h5", "h6", "table",
            "figure", "svg", "summary", "dt", "button", "label", "select", "textarea",
            "script", "style", "template", "nav"}
# Raw-text or foreign content: skipped wholesale, without tokenising inside.
_GL_OPAQUE = ("script", "style", "svg", "pre", "textarea", "template")
_GL_PROSE = {"p", "li", "dd"}
# Classes that opt an element out: the lede, a page's own vocabulary box (it
# defines the term right there), and the secondary lines under a block.
_GL_OFF_CLASSES = {"lede", "terms", "callout-title", "provenance", "dg-note", "see-also",
                   "card-grid", "status-list"}
# An open <p> ends at the next block-level start tag.
_GL_BLOCK = {"p", "ul", "ol", "dl", "div", "section", "table", "pre", "figure", "aside",
             "details", "blockquote", "h1", "h2", "h3", "h4", "h5", "h6", "header", "footer"}
_GL_TAG_RE = re.compile(r"<(/?)([A-Za-z][A-Za-z0-9-]*)((?:\"[^\"]*\"|'[^']*'|[^>\"'])*)>")
_GL_CLASS_RE = re.compile(r"""\bclass\s*=\s*(?:"([^"]*)"|'([^']*)')""")
_glossary_cache: dict[str, str] | None = None


def _glossary_entries() -> dict[str, str]:
    """slug -> the site path its "More" link points at ('' when it has none)."""
    global _glossary_cache
    if _glossary_cache is None:
        _glossary_cache = {}
        src = CONTENT / GLOSSARY_PAGE
        text = src.read_text(encoding="utf-8") if src.exists() else ""
        for m in re.finditer(r'<dt id="(t-[a-z0-9-]+)"[^>]*>.*?</dt>\s*<dd>(.*?)</dd>', text, re.S):
            more = re.findall(r'<a href="([^"#]+)(?:#[^"]*)?">More</a>', m.group(2))
            target = ""
            if more:
                target = posixpath.normpath(posixpath.join("reference", more[-1]))
            _glossary_cache[m.group(1)] = target
    return _glossary_cache


def _glossary_pattern(term: str, case_sensitive: bool) -> re.Pattern:
    # Whole term, optional plural, and not a piece of a longer identifier or
    # file name (`CDNAME.TXT`, `TMD-like` is fine, `engine-seru` is not).
    pat = r"(?<![\w./\\-])(" + re.escape(term).replace(r"\ ", r"\s+") + r")(?=s?(?![\w-])(?!\.\w))"
    return re.compile(pat, 0 if case_sensitive else re.I)


def autolink_glossary(body: str, out_path: str) -> str:
    if not out_path.startswith(GLOSSARY_SECTIONS) or out_path == GLOSSARY_PAGE:
        return body
    if out_path.endswith("/index.html"):
        return body  # section indexes are navigation, not prose
    entries = _glossary_entries()
    prefix = "../" * out_path.count("/")
    pending: list[tuple[re.Pattern, str]] = []
    for term, slug, cs in GLOSSARY_AUTOLINK:
        if slug not in entries:
            print(f"  glossary autolink: no entry #{slug} for {term!r}; skipped", file=sys.stderr)
            continue
        if entries[slug] == out_path:
            continue  # the page that owns the term
        if f"glossary.html#{slug}\"" in body:
            continue  # linked by hand already
        pending.append((_glossary_pattern(term, cs), slug))
    if not pending:
        return body

    out: list[str] = []
    # (tag, opts_out, is_doc_section) per open element; opts_out covers
    # data-no-glossary and .lede.
    stack: list[tuple[str, bool, bool]] = []
    pos = 0
    n = len(body)

    def linkable() -> bool:
        in_section = prose = False
        for tag, off, doc in stack:
            if off or tag in _GL_SKIP:
                return False
            if doc:
                in_section = True
            elif tag in _GL_PROSE:
                prose = True
        return in_section and prose

    def emit_text(text: str) -> None:
        nonlocal pending
        if not text.strip() or not pending or not linkable():
            out.append(text)
            return
        # Earliest match in this run wins; one link per term per page.
        while pending:
            best = None
            for i, (pat, slug) in enumerate(pending):
                m = pat.search(text)
                if m and (best is None or m.start() < best[1].start()):
                    best = (i, m, slug)
            if best is None:
                break
            i, m, slug = best
            out.append(text[: m.start()])
            out.append(f'<a class="gl" href="{prefix}{GLOSSARY_PAGE}#{slug}">{m.group(1)}</a>')
            text = text[m.end(1):]
            del pending[i]
        out.append(text)

    while pos < n:
        lt = body.find("<", pos)
        if lt < 0:
            emit_text(body[pos:])
            break
        if lt > pos:
            emit_text(body[pos:lt])
        if body.startswith("<!--", lt):
            end = body.find("-->", lt)
            end = n if end < 0 else end + 3
            out.append(body[lt:end])
            pos = end
            continue
        m = _GL_TAG_RE.match(body, lt)
        if not m:
            out.append("<")
            pos = lt + 1
            continue
        closing, tag, attrs = m.group(1), m.group(2).lower(), m.group(3)
        out.append(m.group(0))
        pos = m.end()
        if closing:
            for k in range(len(stack) - 1, -1, -1):
                if stack[k][0] == tag:
                    del stack[k:]
                    break
            continue
        if tag in _GL_VOID or attrs.rstrip().endswith("/"):
            continue
        if tag in _GL_OPAQUE:
            end = body.lower().find(f"</{tag}", pos)
            if end < 0:
                out.append(body[pos:])
                pos = n
                continue
            close_end = body.find(">", end)
            close_end = n if close_end < 0 else close_end + 1
            out.append(body[pos:close_end])
            pos = close_end
            continue
        if tag in _GL_BLOCK and stack and stack[-1][0] == "p":
            stack.pop()
        if tag == "li" and stack and stack[-1][0] == "li":
            stack.pop()
        if tag in ("dd", "dt") and stack and stack[-1][0] in ("dd", "dt"):
            stack.pop()
        cls = _GL_CLASS_RE.search(attrs)
        classes = (cls.group(1) or cls.group(2) or "").split() if cls else []
        off = "data-no-glossary" in attrs or not _GL_OFF_CLASSES.isdisjoint(classes)
        stack.append((tag, off, tag == "section" and "doc-section" in classes))
    return "".join(out)


# Pages that benefit from breaking out of the prose reading-width cap.
# Multi-pane interactive surfaces; everything else (format / subsystem /
# tooling / reference) stays narrow for readability.
WIDE_PAGES: set[str] = {
    "play",
    "shops",
    "world",
    "minigames",
    "modes",
    "arts",
    "magic",
    "monsters",
    "characters",
    "npcs",
    "viewer",
    "media",
    "world-overview",
    "disc-map",
    "reference/music-tracks",
    "reference/scene-names",
    "tooling/rom-patcher",
    "tooling/translation-workbench",
    "tooling/expansion-workbench",
}

# Wide pages that are long-form prose with one wide exhibit. They keep the
# docs column and its reading measure; only a `section.doc-section.breakout`
# spans the wide column. See "Column width policy" in css/styles.css.
PROSE_WIDE_PAGES: set[str] = {
    "disc-map",
    "reference/music-tracks",
    "reference/scene-names",
}


# ---------------------------------------------------------------------------
# Script and stylesheet cache-busting
# ---------------------------------------------------------------------------
# Every `js/*.js` a page loads, and every `css/*.css` it links, is rewritten to
# carry `?v=<content hash>`, replacing whatever hand-written marker was there.
#
# Hand-written markers are the failure: they only bust when someone remembers
# to bump them, and forgetting is silent - a stale script and a current one
# deploy identically and read identically in a diff. `webgl-tmd.js` and
# `webgl-math.js` both changed while still shipping `?v=zfight-1`, and
# `layout.js` never carried a marker at all, so a returning browser kept
# running the old file against a rebuilt engine until its cache expired on its
# own. A content hash cannot be forgotten: it changes exactly when the bytes
# change, and only then.
#
# The stylesheet is the same hazard, and it went unstamped longest. A static
# server that sends `Last-Modified` and no `Cache-Control` (`python3 -m
# http.server`) lets Firefox reuse a heuristically fresh `styles.css` for hours
# after it changed, while the stamped `layout.js` beside it is current - so new
# chrome rendered against old rules and a page came up partly styled. GitHub
# Pages sends `max-age=600`, which is why the mismatch showed only on a LAN
# server.
_SCRIPT_SRC_RE = re.compile(r'(src=")((?:\.\./)*js/[A-Za-z0-9._-]+\.js)(?:\?[^"]*)?(")')
_STYLE_HREF_RE = re.compile(r'(<link rel="stylesheet" href=")((?:\.\./)*css/[A-Za-z0-9._-]+\.css)(?:\?[^"]*)?(")')
_asset_hash_cache: dict[str, str] = {}


def _asset_hash(rel: str) -> str | None:
    """Short content hash of `site/<rel>`; None when there is no such file."""
    if rel not in _asset_hash_cache:
        path = ROOT / rel
        _asset_hash_cache[rel] = (
            hashlib.sha256(path.read_bytes()).hexdigest()[:10] if path.exists() else ""
        )
    return _asset_hash_cache[rel] or None


def version_script_srcs(page: str) -> str:
    """Stamp every `js/*.js` and `css/*.css` reference in one page with its content hash."""

    def sub(m: re.Match[str]) -> str:
        head, ref, tail = m.group(1), m.group(2), m.group(3)
        digest = _asset_hash(ref.replace("../", ""))
        # An unresolvable reference keeps whatever it had: inventing a version
        # for a file that is not there would hide the missing file.
        return m.group(0) if digest is None else f"{head}{ref}?v={digest}{tail}"

    return _STYLE_HREF_RE.sub(sub, _SCRIPT_SRC_RE.sub(sub, page))


def _page_bundle(active_key: str) -> str:
    """The bundle a page holds: `play` for a row of page-bundles.toml, else `tool`."""
    table = tomllib.loads((REPO_ROOT / "scripts/ci/page-bundles.toml").read_text(encoding="utf-8"))
    return "play" if active_key in table["play"] else "tool"


def _wasm_version(bundle: str = "tool") -> str:
    """Short content version of one shipped WASM bundle (glue + binary).

    Injected into every page as `window.LEGAIA_WASM_V`; the JS wasm
    loaders append it as `?v=` to BOTH the glue module import and the
    `_bg.wasm` binary URL. Dynamic `import()` runs after page load, so
    even a hard refresh does not reliably bypass the HTTP cache for the
    module - only a URL that changes with the bytes does. `0` when the
    bundle is absent (CI builds it at deploy).
    """
    stem = "wasm/play/legaia_web_play_bundle" if bundle == "play" else "wasm/legaia_web_viewer"
    glue = _asset_hash(f"{stem}.js") or ""
    bg = _asset_hash(f"{stem}_bg.wasm") or ""
    return f"{glue[:6]}{bg[:6]}" if glue or bg else "0"


def _party_version() -> str:
    """Content version of the play page's party module (`site/wasm/party/`),
    `window.LEGAIA_PARTY_WASM_V` on a play-bundle page: the module is built from
    crates the play bundle does not compile, so it carries its own `?v=`."""
    stem = "wasm/party/legaia_web_party"
    glue = _asset_hash(f"{stem}.js") or ""
    bg = _asset_hash(f"{stem}_bg.wasm") or ""
    return f"{glue[:6]}{bg[:6]}" if glue or bg else "0"


def _wasm_globals(active_key: str) -> str:
    """What `js/wasm-loader.js` reads: the page's bundle, and that bundle's version."""
    bundle = _page_bundle(active_key)
    version = f'window.LEGAIA_WASM_V="{_wasm_version(bundle)}";'
    if bundle != "play":
        return version
    party = f'window.LEGAIA_PARTY_WASM_V="{_party_version()}";'
    return f'window.LEGAIA_WASM_BUNDLE="play";{version}{party}'


# Applies a stored light-theme choice before first paint, so a reader who
# picked it never sees the dark page flash. Dark is the default and needs no
# attribute; the toggle itself lives in layout.js (`buildThemeToggle`).
THEME_BOOT_JS = (
    "try{if(localStorage.getItem('site-theme')==='light')"
    "document.documentElement.setAttribute('data-theme','light')}catch(e){}"
)


# The web fonts, linked from the page head rather than `@import`ed from the
# top of styles.css. An `@import` is fetched only after styles.css has arrived
# and parsed, and the sheet does not count as loaded until the import does -
# so every page's first styled paint waited on two round trips in series, the
# second one to a third-party origin. A plain <link> would still block: the
# page could not paint, nor its scripts run, until the font origin answered,
# which on a LAN client with slow or no route to it is a blank or half-built
# page for as long as the request takes to fail. So the font sheet loads as
# `media="print"` (fetched, never render-blocking) and switches itself to
# `all` on load; text paints on the fallback stack meanwhile, exactly as
# `display=swap` already does once the sheet is in. The preconnects open both
# font origins before the sheet is parsed.
FONT_CSS_URL = (
    "https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700;800"
    "&family=Source+Serif+4:ital,opsz,wght@0,8..60,400;0,8..60,600;0,8..60,700;1,8..60,400"
    "&family=JetBrains+Mono:wght@400;500;600;700&display=swap"
)
FONT_LINKS = (
    '<link rel="preconnect" href="https://fonts.googleapis.com">\n'
    '  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>\n'
    f'  <link rel="stylesheet" href="{html.escape(FONT_CSS_URL)}" media="print" onload="this.media=\'all\'">\n'
    f'  <noscript><link rel="stylesheet" href="{html.escape(FONT_CSS_URL)}"></noscript>'
)


# The sections whose pages load js/doc-figures.js.
DOC_FIGURE_SECTIONS = ("subsystems", "formats", "reference", "tooling", "guides", "writeups")


def html_template(page_title: str, depth: int, active_key: str, body: str, extra_head: str = "", head_meta: str = "") -> str:
    css = "../" * depth + "css/styles.css"
    layout_js = "../" * depth + "js/layout.js"
    main_js = "../" * depth + "js/main.js"
    wasm_js = "../" * depth + "js/wasm-loader.js"
    util_js = "../" * depth + "js/site-util.js"
    favicon = "../" * depth + "img/favicon.svg"
    # Figures and tables wider than their column: folding on a phone, scroll hints.
    figures = ""
    if active_key.split("/")[0] in DOC_FIGURE_SECTIONS:
        figures = f'\n<script src="{"../" * depth}js/doc-figures.js"></script>'
    if active_key in PROSE_WIDE_PAGES:
        content_cls = "content wide-page prose-page"
    elif active_key in WIDE_PAGES:
        content_cls = "content wide-page"
    elif active_key.startswith("writeups/disc-patching/"):
        # Write-up pages use one consistent measure for prose, diagrams, and the
        # mod-catalog table so nothing is wider than the running text.
        content_cls = "content dp-page"
    else:
        content_cls = "content"
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{html.escape(page_title)}</title>
  {head_meta}
  <link rel="icon" href="{favicon}" type="image/svg+xml">
  <script>{THEME_BOOT_JS}</script>
  {FONT_LINKS}
  <link rel="stylesheet" href="{css}">
  <script>{_wasm_globals(active_key)}</script>
  <script src="{util_js}"></script>
  <script src="{wasm_js}"></script>
  {extra_head}
</head>
<body>
<a class="skip-link" href="#content">Skip to content</a>
<div class="app">
<main class="{content_cls}" id="content">
{body}
</main>
</div>
<script src="{layout_js}"></script>
<script>injectLayout({{ active: {active_key!r} }});</script>
<script src="{main_js}"></script>{figures}
</body>
</html>
"""


# (out_path, title, active_key, body_file)
PAGES: list[tuple[str, str, str, str]] = [
    # depth = 0 (root)
    ("index.html",                 "Home",                          "home",                       "home.html"),
    ("architecture.html",          "How the layers stack",          "architecture",               "architecture.html"),
    ("crates.html",                "Crate map",                     "crates",                     "crates.html"),
    ("quickstart.html",            "Quick start",                   "quickstart",                 "quickstart.html"),
    ("play.html",                  "Play the port (WASM)",          "play",                       "play.html"),
    ("viewer.html",                "Asset viewer (WASM)",           "viewer",                     "viewer.html"),
    ("media.html",                 "Media browser (WASM)",          "media",                      "media.html"),
    ("world.html",                 "Game world",                    "world",                      "world.html"),
    ("shops.html",                 "Shops & vendors",               "shops",                      "shops.html"),
    ("minigames.html",             "Minigames",                     "minigames",                  "minigames.html"),
    ("modes.html",                 "Custom game modes",             "modes",                      "modes.html"),
    ("arts.html",                  "Tactical Arts",                 "arts",                       "arts.html"),
    ("magic.html",                 "Seru Magic & Summons",          "magic",                      "magic.html"),
    ("monsters.html",              "Enemy table (WASM)",            "monsters",                   "monsters.html"),
    ("characters.html",            "Characters (WASM)",             "characters",                 "characters.html"),
    ("npcs.html",                  "NPCs (WASM)",                   "npcs",                       "npcs.html"),
    ("world-overview.html",        "World overview",                "world-overview",             "world-overview.html"),
    ("disc-map.html",              "Disc map",                      "disc-map",                   "disc-map.html"),
    # depth = 1
    # User guides (release-binary walkthroughs, mirrored from docs/guides/)
    ("guides/index.html",          "Guides",                         "guides/index",               "guides/index.html"),
    ("guides/getting-started.html", "Getting started (release tools)", "guides/getting-started",     "guides/getting-started.html"),
    ("guides/extracting-assets.html","Extracting assets",             "guides/extracting-assets",   "guides/extracting-assets.html"),
    ("guides/playing-and-viewing.html","Playing the game",            "guides/playing-and-viewing", "guides/playing-and-viewing.html"),
    ("guides/launcher.html",       "The launcher",                   "guides/launcher",            "guides/launcher.html"),
    ("guides/playing-and-viewing-options.html","Options and the F12 panel", "guides/playing-and-viewing-options", "guides/playing-and-viewing-options.html"),
    ("guides/troubleshooting.html", "Troubleshooting",               "guides/troubleshooting",     "guides/troubleshooting.html"),
    ("guides/playing-from-a-terminal.html", "Playing from a terminal", "guides/playing-from-a-terminal", "guides/playing-from-a-terminal.html"),
    ("guides/desktop-apps.html",   "Desktop apps: download and first start", "guides/desktop-apps", "guides/desktop-apps.html"),
    ("guides/legaia-explorer.html", "Legaia Explorer",               "guides/legaia-explorer",     "guides/legaia-explorer.html"),
    ("guides/android.html",        "Playing on Android",             "guides/android",             "guides/android.html"),
    ("guides/faq.html",            "Player FAQ",                     "guides/faq",                 "guides/faq.html"),
    ("guides/installing-mods.html", "Installing and using mods",     "guides/installing-mods",     "guides/installing-mods.html"),
    ("guides/contributing-mods.html", "Contributing a mod",          "guides/contributing-mods",   "guides/contributing-mods.html"),
    ("guides/modding-and-translation.html","Modding and translation", "guides/modding-and-translation","guides/modding-and-translation.html"),
    ("guides/translating.html",    "Translating the game",           "guides/translating",         "guides/translating.html"),
    ("guides/vrchat-world.html",   "Importing a world into VRChat",  "guides/vrchat-world",        "guides/vrchat-world.html"),
    ("guides/expansion-packs.html", "Expansion packs",               "guides/expansion-packs",     "guides/expansion-packs.html"),
    ("guides/playing-expansion-packs.html", "Playing an expansion pack", "guides/playing-expansion-packs", "guides/playing-expansion-packs.html"),
    ("guides/making-expansion-packs.html", "Making an expansion pack", "guides/making-expansion-packs", "guides/making-expansion-packs.html"),
    ("guides/modding-sdk.html",    "The modding SDK",                "guides/modding-sdk",         "guides/modding-sdk.html"),
    ("guides/playing-online.html", "Playing online",                 "guides/playing-online",      "guides/playing-online.html"),
    ("guides/sample-pack.html",    "Sample Expansion Pack",      "guides/sample-pack",         "guides/sample-pack.html"),
    # Technical write-ups (narrative deep-dives)
    ("writeups/index.html",        "Technical write-ups",           "writeups/index",             "writeups/index.html"),
    ("writeups/gaza-orbit-softlock.html", "The endless camera orbit - anatomy of a retail softlock", "writeups/gaza-orbit-softlock", "writeups/gaza-orbit-softlock.html"),
    ("writeups/spirit-fish.html", "The Spirit fish gate - fishing's rarest catch, decompiled", "writeups/spirit-fish", "writeups/spirit-fish.html"),
    ("writeups/glitches/index.html", "Glitches and oversights, traced", "writeups/glitches/index", "writeups/glitches/index.html"),
    ("writeups/glitches/name-centering.html", "Off-centre attack names", "writeups/glitches/name-centering", "writeups/glitches/name-centering.html"),
    ("writeups/glitches/turn-order-and-arts.html", "Turn order, double attacks and kicks", "writeups/glitches/turn-order-and-arts", "writeups/glitches/turn-order-and-arts.html"),
    ("writeups/glitches/status-and-damage.html", "Status rolls, jewels and boss immunities", "writeups/glitches/status-and-damage", "writeups/glitches/status-and-damage.html"),
    ("writeups/glitches/lapis-and-cort.html", "Lapis and Mystic Shield Cort", "writeups/glitches/lapis-and-cort", "writeups/glitches/lapis-and-cort.html"),
    ("writeups/glitches/summons-and-jette.html", "Ra-Seru levels, Orb and Jette's Clone", "writeups/glitches/summons-and-jette", "writeups/glitches/summons-and-jette.html"),
    ("writeups/glitches/items-and-equipment.html", "Items, stats and equipment", "writeups/glitches/items-and-equipment", "writeups/glitches/items-and-equipment.html"),
    ("writeups/glitches/field-sequence-breaks.html", "Incense, doors and the Door of Light", "writeups/glitches/field-sequence-breaks", "writeups/glitches/field-sequence-breaks.html"),
    ("writeups/glitches/field-oddities.html", "Missing encounters, a softlock and a freeze", "writeups/glitches/field-oddities", "writeups/glitches/field-oddities.html"),
    ("writeups/glitches/spikefish-freeze.html", "Spikefish Flute escape can freeze the game", "writeups/glitches/spikefish-freeze", "writeups/glitches/spikefish-freeze.html"),
    ("writeups/glitches/work-err.html", "WORK ERR on Mt. Rikuroa", "writeups/glitches/work-err", "writeups/glitches/work-err.html"),
    ("writeups/glitches/script-slips.html", "Slips in the English script", "writeups/glitches/script-slips", "writeups/glitches/script-slips.html"),
    ("writeups/disc-patching/index.html","Disc patching",   "writeups/disc-patching/index","writeups/disc-patching/index.html"),
    ("writeups/disc-patching/a-static-tables.html","Tier A - static-table overwrites","writeups/disc-patching/a-static-tables","writeups/disc-patching/a-static-tables.html"),
    ("writeups/disc-patching/b-lzs-slots.html","Tier B - editing inside LZS","writeups/disc-patching/b-lzs-slots","writeups/disc-patching/b-lzs-slots.html"),
    ("writeups/disc-patching/c-field-vm-operands.html","Tier C - rewriting field-VM bytecode","writeups/disc-patching/c-field-vm-operands","writeups/disc-patching/c-field-vm-operands.html"),
    ("writeups/disc-patching/d-man-relocation.html","Tier D - variable-length relocation","writeups/disc-patching/d-man-relocation","writeups/disc-patching/d-man-relocation.html"),
    ("writeups/disc-patching/e-rodata-gap-code.html","Tier E - rodata-gap code injection","writeups/disc-patching/e-rodata-gap-code","writeups/disc-patching/e-rodata-gap-code.html"),
    ("writeups/disc-patching/f-overlay-dead-region.html","Tier F - overlay dead-region injection","writeups/disc-patching/f-overlay-dead-region","writeups/disc-patching/f-overlay-dead-region.html"),
    ("writeups/disc-patching/g-ram-payload-carrier.html","Tier G - carrying a RAM patch on disc","writeups/disc-patching/g-ram-payload-carrier","writeups/disc-patching/g-ram-payload-carrier.html"),
    ("subsystems/index.html",      "Subsystems",                    "subsystems/index",           "subsystems/index.html"),
    ("subsystems/boot.html",       "Boot path",                     "subsystems/boot",            "subsystems/boot.html"),
    ("subsystems/boot-internals.html","Boot path: internals",       "subsystems/boot-internals",  "subsystems/boot-internals.html"),
    ("subsystems/asset-loader.html","Asset loader",                 "subsystems/asset-loader",    "subsystems/asset-loader.html"),
    ("subsystems/asset-loader-internals.html", "Asset loader: internals", "subsystems/asset-loader-internals", "subsystems/asset-loader-internals.html"),
    ("subsystems/script-vm.html",  "Field VM (event scripts)",      "subsystems/script-vm",       "subsystems/script-vm.html"),
    ("subsystems/script-vm-internals.html","Field VM: scheduling",  "subsystems/script-vm-internals","subsystems/script-vm-internals.html"),
    ("subsystems/script-vm-engagement.html", "Field VM: engagement and targets", "subsystems/script-vm-engagement", "subsystems/script-vm-engagement.html"),
    ("subsystems/script-vm-records.html", "Field VM: records and contexts", "subsystems/script-vm-records", "subsystems/script-vm-records.html"),
    ("subsystems/script-vm-decoding.html", "Field VM: decoder and dump notes", "subsystems/script-vm-decoding", "subsystems/script-vm-decoding.html"),
    ("subsystems/script-vm-dialogue.html", "Field VM: dialogue", "subsystems/script-vm-dialogue", "subsystems/script-vm-dialogue.html"),
    ("subsystems/script-vm-menuctrl.html", "Field VM op 0x4C dispatchers", "subsystems/script-vm-menuctrl", "subsystems/script-vm-menuctrl.html"),
    ("subsystems/script-vm-opcodes.html", "Field VM: opcode reference", "subsystems/script-vm-opcodes", "subsystems/script-vm-opcodes.html"),
    ("subsystems/script-vm-opcodes-2.html", "Field VM: opcodes 0x43 to 0x4F", "subsystems/script-vm-opcodes-2", "subsystems/script-vm-opcodes-2.html"),
    ("subsystems/script-vm-screens.html", "Field VM: screens a script opens", "subsystems/script-vm-screens", "subsystems/script-vm-screens.html"),
    ("subsystems/script-vm-flag-bank.html", "Field VM: story flags", "subsystems/script-vm-flag-bank", "subsystems/script-vm-flag-bank.html"),
    ("subsystems/script-vm-flag-census.html", "Field VM: the flag census", "subsystems/script-vm-flag-census", "subsystems/script-vm-flag-census.html"),
    ("subsystems/script-vm-flag-cases.html", "Field VM: flag case notes", "subsystems/script-vm-flag-cases", "subsystems/script-vm-flag-cases.html"),
    ("subsystems/script-vm-overlay-0897.html", "Field VM: overlay 0897 support functions", "subsystems/script-vm-overlay-0897", "subsystems/script-vm-overlay-0897.html"),
    ("subsystems/field-locomotion.html","Field locomotion",          "subsystems/field-locomotion","subsystems/field-locomotion.html"),
    ("subsystems/field-locomotion-internals.html","Field locomotion: internals","subsystems/field-locomotion-internals","subsystems/field-locomotion-internals.html"),
    ("subsystems/actor-vm.html",   "Window-widget VM",              "subsystems/actor-vm",        "subsystems/actor-vm.html"),
    ("subsystems/actor-tick.html", "Per-actor animation tick",      "subsystems/actor-tick",      "subsystems/actor-tick.html"),
    ("subsystems/move-vm.html",    "Move-table VM",                 "subsystems/move-vm",         "subsystems/move-vm.html"),
    ("subsystems/motion-vm.html",  "Motion VMs",                    "subsystems/motion-vm",       "subsystems/motion-vm.html"),
    ("subsystems/effect-vm.html",  "Effect VM",                     "subsystems/effect-vm",       "subsystems/effect-vm.html"),
    ("subsystems/battle.html",     "Battle",                        "subsystems/battle",          "subsystems/battle.html"),
    ("subsystems/battle-internals.html","Battle: internals",       "subsystems/battle-internals","subsystems/battle-internals.html"),
    ("subsystems/battle-frame-step.html", "Battle: how long a frame lasts", "subsystems/battle-frame-step", "subsystems/battle-frame-step.html"),
    ("subsystems/battle-action.html","Battle action state machine", "subsystems/battle-action",   "subsystems/battle-action.html"),
    ("subsystems/battle-action-internals.html","Battle action: internals", "subsystems/battle-action-internals", "subsystems/battle-action-internals.html"),
    ("subsystems/history-battle.html","Battle: capture notes",      "subsystems/history-battle",  "subsystems/history-battle.html"),
    ("subsystems/battle-command-flow.html", "Battle command flow", "subsystems/battle-command-flow", "subsystems/battle-command-flow.html"),
    ("subsystems/battle-round-loop.html", "Battle round loop", "subsystems/battle-round-loop", "subsystems/battle-round-loop.html"),
    ("subsystems/battle-action-queue.html", "Battle action queue", "subsystems/battle-action-queue", "subsystems/battle-action-queue.html"),
    ("subsystems/battle-action-exit-gates.html", "Battle exit gates and softlocks", "subsystems/battle-action-exit-gates", "subsystems/battle-action-exit-gates.html"),
    ("subsystems/battle-stage-camera.html", "Battle stage and camera", "subsystems/battle-stage-camera", "subsystems/battle-stage-camera.html"),
    ("subsystems/battle-stage-camera-case-notes.html", "Battle stage and camera: case notes", "subsystems/battle-stage-camera-case-notes", "subsystems/battle-stage-camera-case-notes.html"),
    ("subsystems/battle-transition.html", "Battle stage and camera: transition from the field", "subsystems/battle-transition", "subsystems/battle-transition.html"),
    ("subsystems/battle-smooth-camera.html", "Battle stage and camera: smooth camera", "subsystems/battle-smooth-camera", "subsystems/battle-smooth-camera.html"),
    ("subsystems/battle-frame-cost.html", "Battle frame cost", "subsystems/battle-frame-cost", "subsystems/battle-frame-cost.html"),
    ("subsystems/battle-frame-cost-case-notes.html", "Battle frame cost: case notes", "subsystems/battle-frame-cost-case-notes", "subsystems/battle-frame-cost-case-notes.html"),
    ("subsystems/battle-hud.html", "Battle HUD", "subsystems/battle-hud", "subsystems/battle-hud.html"),
    ("subsystems/battle-hud-numbers.html", "Battle HUD: damage numbers and HP figures", "subsystems/battle-hud-numbers", "subsystems/battle-hud-numbers.html"),
    ("subsystems/battle-hud-phases.html", "Battle HUD: what is on screen when", "subsystems/battle-hud-phases", "subsystems/battle-hud-phases.html"),
    ("subsystems/battle-hud-action.html", "Battle HUD: during an action", "subsystems/battle-hud-action", "subsystems/battle-hud-action.html"),
    ("subsystems/battle-hud-glides.html", "Battle HUD: glides", "subsystems/battle-hud-glides", "subsystems/battle-hud-glides.html"),
    ("subsystems/battle-hud-port.html", "Battle HUD: in the port", "subsystems/battle-hud-port", "subsystems/battle-hud-port.html"),
    ("subsystems/battle-hud-chrome.html", "Battle HUD: plates and chips", "subsystems/battle-hud-chrome", "subsystems/battle-hud-chrome.html"),
    ("subsystems/battle-hud-tables.html", "Battle HUD: tables", "subsystems/battle-hud-tables", "subsystems/battle-hud-tables.html"),
    ("subsystems/battle-hud-windows.html", "Battle HUD: banners and windows", "subsystems/battle-hud-windows", "subsystems/battle-hud-windows.html"),
    ("subsystems/cast-module.html", "Cast modules", "subsystems/cast-module", "subsystems/cast-module.html"),
    ("subsystems/cast-module-internals.html", "Cast modules: image, tick ABI, voice", "subsystems/cast-module-internals", "subsystems/cast-module-internals.html"),
    ("subsystems/cast-module-voice.html", "Cast modules: the cast voice", "subsystems/cast-module-voice", "subsystems/cast-module-voice.html"),
    ("subsystems/cast-module-damage.html", "Cast modules: damage", "subsystems/cast-module-damage", "subsystems/cast-module-damage.html"),
    ("subsystems/cast-module-effects.html", "Cast modules: hit colour, random draws and clips", "subsystems/cast-module-effects", "subsystems/cast-module-effects.html"),
    ("subsystems/cast-module-routines.html", "Cast modules: routine catalogue", "subsystems/cast-module-routines", "subsystems/cast-module-routines.html"),
    ("subsystems/cast-module-case-notes.html", "Cast modules: case notes", "subsystems/cast-module-case-notes", "subsystems/cast-module-case-notes.html"),
    ("subsystems/cast-module-rules.html", "Cast modules: spell by spell", "subsystems/cast-module-rules", "subsystems/cast-module-rules.html"),
    ("subsystems/cast-module-summon-directors.html", "Cast modules: how summon directors work", "subsystems/cast-module-summon-directors", "subsystems/cast-module-summon-directors.html"),
    ("subsystems/cast-module-notes.html", "Cast modules: Gimard to Vera", "subsystems/cast-module-notes", "subsystems/cast-module-notes.html"),
    ("subsystems/cast-module-notes-gizam.html", "Cast modules: Gizam to Viguro", "subsystems/cast-module-notes-gizam", "subsystems/cast-module-notes-gizam.html"),
    ("subsystems/cast-module-notes-swordie.html", "Cast modules: Swordie to Nova", "subsystems/cast-module-notes-swordie", "subsystems/cast-module-notes-swordie.html"),
    ("subsystems/cast-module-evolved.html", "Cast modules: Gola Gola to Barra", "subsystems/cast-module-evolved", "subsystems/cast-module-evolved.html"),
    ("subsystems/cast-module-notes-later.html", "Cast modules: Kemaro to Gilium, flutes", "subsystems/cast-module-notes-later", "subsystems/cast-module-notes-later.html"),
    ("subsystems/cast-module-summons.html", "Cast modules: Juggernaut, Palma to Ozma", "subsystems/cast-module-summons", "subsystems/cast-module-summons.html"),
    ("subsystems/cast-module-enemy-casts.html", "Cast modules: Earthquake to Bloody Horns", "subsystems/cast-module-enemy-casts", "subsystems/cast-module-enemy-casts.html"),
    ("subsystems/cast-module-enemy-casts-later.html", "Cast modules: Fatal Decision to Death Game", "subsystems/cast-module-enemy-casts-later", "subsystems/cast-module-enemy-casts-later.html"),
    ("subsystems/cast-module-enemy-casts-last.html", "Cast modules: Genocidal Cannon to Evil Seru Magic", "subsystems/cast-module-enemy-casts-last", "subsystems/cast-module-enemy-casts-last.html"),
    ("subsystems/cast-module-enemy-casts-other.html", "Cast modules: Chaos Breath, Steal, Divide and others", "subsystems/cast-module-enemy-casts-other", "subsystems/cast-module-enemy-casts-other.html"),
    ("subsystems/cast-module-camera.html", "Cast modules: the camera", "subsystems/cast-module-camera", "subsystems/cast-module-camera.html"),
    ("subsystems/cast-module-camera-port.html", "Cast modules: the camera in the port", "subsystems/cast-module-camera-port", "subsystems/cast-module-camera-port.html"),
    ("subsystems/cast-module-camera-bodies.html", "Cast modules: the camera of each enemy cast", "subsystems/cast-module-camera-bodies", "subsystems/cast-module-camera-bodies.html"),
    ("subsystems/cast-module-camera-notes.html", "Cast camera notes: Hyper Crush to Thunder Storm", "subsystems/cast-module-camera-notes", "subsystems/cast-module-camera-notes.html"),
    ("subsystems/cast-module-camera-notes-delilas.html", "Cast camera notes: the Delilas", "subsystems/cast-module-camera-notes-delilas", "subsystems/cast-module-camera-notes-delilas.html"),
    ("subsystems/cast-module-camera-notes-bosses.html", "Cast camera notes: walk-ins, Koru, Gaza and Cort", "subsystems/cast-module-camera-notes-bosses", "subsystems/cast-module-camera-notes-bosses.html"),
    ("subsystems/cast-module-port.html", "Cast modules: what the port runs", "subsystems/cast-module-port", "subsystems/cast-module-port.html"),
    ("subsystems/cast-module-port-rules.html", "Cast modules: how the port keeps time", "subsystems/cast-module-port-rules", "subsystems/cast-module-port-rules.html"),
    ("subsystems/cast-module-port-creature.html", "Cast modules: the creature in the port", "subsystems/cast-module-port-creature", "subsystems/cast-module-port-creature.html"),
    ("subsystems/cast-module-port-screen.html", "Cast modules: fades and washes in the port", "subsystems/cast-module-port-screen", "subsystems/cast-module-port-screen.html"),
    ("subsystems/cast-module-port-timing.html", "Cast modules: measured arm timing", "subsystems/cast-module-port-timing", "subsystems/cast-module-port-timing.html"),
    ("subsystems/cast-pipeline.html", "How a spell is cast", "subsystems/cast-pipeline", "subsystems/cast-pipeline.html"),
    ("subsystems/battle-frame.html", "Battle frame overview", "subsystems/battle-frame", "subsystems/battle-frame.html"),
    ("subsystems/battle-action-helpers.html", "Battle action helpers", "subsystems/battle-action-helpers", "subsystems/battle-action-helpers.html"),
    ("subsystems/battle-actor-rendering.html", "Battle actor rendering", "subsystems/battle-actor-rendering", "subsystems/battle-actor-rendering.html"),
    ("subsystems/field-ambient-fx.html", "Field ambient effects", "subsystems/field-ambient-fx", "subsystems/field-ambient-fx.html"),
    ("subsystems/tile-board.html", "Tile-board grid mode", "subsystems/tile-board", "subsystems/tile-board.html"),
    ("subsystems/move-vm-overlay-ext.html", "Move VM: 0x2F overlay extension", "subsystems/move-vm-overlay-ext", "subsystems/move-vm-overlay-ext.html"),
    ("subsystems/vm-inventory.html", "Inventory of interpreters", "subsystems/vm-inventory", "subsystems/vm-inventory.html"),
    ("subsystems/renderer-port.html", "The port's wgpu renderer", "subsystems/renderer-port", "subsystems/renderer-port.html"),
    ("subsystems/renderer-port-enhancements.html", "Port renderer: the enhancement passes", "subsystems/renderer-port-enhancements", "subsystems/renderer-port-enhancements.html"),
    ("subsystems/renderer-port-pixel-rules.html", "Port renderer: pixel rules in PSX mode", "subsystems/renderer-port-pixel-rules", "subsystems/renderer-port-pixel-rules.html"),
    ("subsystems/renderer-port-pcsx-rules.html", "Port renderer: PCSX-Redux rules", "subsystems/renderer-port-pcsx-rules", "subsystems/renderer-port-pcsx-rules.html"),
    ("subsystems/renderer-port-bodies.html", "Port renderer: placement of bodies", "subsystems/renderer-port-bodies", "subsystems/renderer-port-bodies.html"),
    ("subsystems/renderer-port-case-notes.html", "Port renderer: draw-order cases", "subsystems/renderer-port-case-notes", "subsystems/renderer-port-case-notes.html"),
    ("subsystems/browser-host.html", "The browser host", "subsystems/browser-host", "subsystems/browser-host.html"),
    ("subsystems/minigame-fishing.html", "Fishing minigame", "subsystems/minigame-fishing", "subsystems/minigame-fishing.html"),
    ("subsystems/minigame-fishing-presentation.html", "Fishing: presentation and code", "subsystems/minigame-fishing-presentation", "subsystems/minigame-fishing-presentation.html"),
    ("subsystems/minigame-slot-machine.html", "Casino slot machine", "subsystems/minigame-slot-machine", "subsystems/minigame-slot-machine.html"),
    ("subsystems/minigame-slot-machine-presentation.html", "Slot machine: presentation and code", "subsystems/minigame-slot-machine-presentation", "subsystems/minigame-slot-machine-presentation.html"),
    ("subsystems/minigame-baka-fighter.html", "Baka Fighter minigame", "subsystems/minigame-baka-fighter", "subsystems/minigame-baka-fighter.html"),
    ("subsystems/minigame-baka-fighter-presentation.html", "Baka Fighter: presentation and code", "subsystems/minigame-baka-fighter-presentation", "subsystems/minigame-baka-fighter-presentation.html"),
    ("subsystems/minigame-dance.html", "Dance minigame", "subsystems/minigame-dance", "subsystems/minigame-dance.html"),
    ("subsystems/minigame-dance-presentation.html", "Dance: presentation and code", "subsystems/minigame-dance-presentation", "subsystems/minigame-dance-presentation.html"),
    ("subsystems/minigame-muscle-dome.html", "Muscle Dome", "subsystems/minigame-muscle-dome", "subsystems/minigame-muscle-dome.html"),
    ("subsystems/minigame-muscle-dome-presentation.html", "Muscle Dome: presentation and code", "subsystems/minigame-muscle-dome-presentation", "subsystems/minigame-muscle-dome-presentation.html"),
    ("subsystems/battle-formulas.html","Battle formulas",            "subsystems/battle-formulas", "subsystems/battle-formulas.html"),
    ("subsystems/battle-formulas-physical.html", "Battle formulas: physical damage", "subsystems/battle-formulas-physical", "subsystems/battle-formulas-physical.html"),
    ("subsystems/battle-formulas-magic.html", "Battle formulas: Seru magic", "subsystems/battle-formulas-magic", "subsystems/battle-formulas-magic.html"),
    ("subsystems/battle-formulas-rounds.html", "Battle formulas: rounds and rewards", "subsystems/battle-formulas-rounds", "subsystems/battle-formulas-rounds.html"),
    ("subsystems/arts-command-gauge.html","Arts command gauge",      "subsystems/arts-command-gauge","subsystems/arts-command-gauge.html"),
    ("subsystems/inventory.html",  "Inventory",                     "subsystems/inventory",       "subsystems/inventory.html"),
    ("subsystems/audio.html",      "Audio",                         "subsystems/audio",           "subsystems/audio.html"),
    ("subsystems/audio-internals.html","Audio: internals",          "subsystems/audio-internals", "subsystems/audio-internals.html"),
    ("subsystems/audio-case-notes.html", "Audio: case notes", "subsystems/audio-case-notes", "subsystems/audio-case-notes.html"),
    ("subsystems/renderer.html",   "Renderer",                      "subsystems/renderer",        "subsystems/renderer.html"),
    ("subsystems/renderer-internals.html","Renderer: internals",     "subsystems/renderer-internals","subsystems/renderer-internals.html"),
    ("subsystems/shading.html",    "Shading and palettes",          "subsystems/shading",         "subsystems/shading.html"),
    ("subsystems/world-map.html",  "World map",                     "subsystems/world-map",       "subsystems/world-map.html"),
    ("subsystems/world-map-internals.html","World map: internals",  "subsystems/world-map-internals","subsystems/world-map-internals.html"),
    ("subsystems/world-map-case-notes.html", "World map: case notes", "subsystems/world-map-case-notes", "subsystems/world-map-case-notes.html"),
    ("subsystems/history-world-map.html","Chapter-1 hub sweep (history)","subsystems/history-world-map","subsystems/history-world-map.html"),
    ("subsystems/world-overview-viewer.html","World-overview viewer", "subsystems/world-overview-viewer","subsystems/world-overview-viewer.html"),
    ("subsystems/vr-mode.html",   "VR mode (WebXR)",               "subsystems/vr-mode",         "subsystems/vr-mode.html"),
    ("subsystems/save-screen.html","Save screen",                   "subsystems/save-screen",     "subsystems/save-screen.html"),
    ("subsystems/save-screen-internals.html", "Save screen: internals", "subsystems/save-screen-internals", "subsystems/save-screen-internals.html"),
    ("subsystems/field-menu.html", "Field menu (status panel)",     "subsystems/field-menu",      "subsystems/field-menu.html"),
    ("subsystems/field-menu-internals.html", "Pause menu: internals", "subsystems/field-menu-internals", "subsystems/field-menu-internals.html"),
    ("subsystems/shop.html",       "Shop",                          "subsystems/shop",            "subsystems/shop.html"),
    ("subsystems/inn.html",        "Inn",                           "subsystems/inn",             "subsystems/inn.html"),
    ("subsystems/level-up.html",   "Level-up",                      "subsystems/level-up",        "subsystems/level-up.html"),
    ("subsystems/cutscene.html",   "Cutscene (STR mode)",           "subsystems/cutscene",        "subsystems/cutscene.html"),
    ("subsystems/cutscene-internals.html","Cutscene: internals",     "subsystems/cutscene-internals","subsystems/cutscene-internals.html"),
    ("subsystems/cutscene-case-notes.html","Cutscene: case notes",   "subsystems/cutscene-case-notes","subsystems/cutscene-case-notes.html"),
    ("subsystems/engine.html",     "Engine reimplementation",       "subsystems/engine",          "subsystems/engine.html"),
    ("subsystems/engine-knobs.html", "Engine: settings reference", "subsystems/engine-knobs", "subsystems/engine-knobs.html"),
    ("subsystems/engine-frame-pacing.html", "Engine: frame-pacing settings", "subsystems/engine-frame-pacing", "subsystems/engine-frame-pacing.html"),
    ("subsystems/engine-view-window.html", "Engine: drawn area and camera", "subsystems/engine-view-window", "subsystems/engine-view-window.html"),
    ("subsystems/engine-scene-picker.html", "Engine: scene picker", "subsystems/engine-scene-picker", "subsystems/engine-scene-picker.html"),
    ("subsystems/engine-internals.html", "Engine: crates and layering", "subsystems/engine-internals", "subsystems/engine-internals.html"),
    ("subsystems/engine-runtime.html", "Engine: runtime architecture", "subsystems/engine-runtime", "subsystems/engine-runtime.html"),
    ("subsystems/engine-field-frame-cost.html", "Engine: field frame cost", "subsystems/engine-field-frame-cost", "subsystems/engine-field-frame-cost.html"),
    ("subsystems/engine-derived-frame-cost.html", "Engine: derived cost model", "subsystems/engine-derived-frame-cost", "subsystems/engine-derived-frame-cost.html"),
    ("subsystems/engine-frame-cost-terms.html", "Engine: interrupts, overworld and accuracy", "subsystems/engine-frame-cost-terms", "subsystems/engine-frame-cost-terms.html"),
    ("subsystems/gameplay-tweaks.html","Gameplay tweaks",           "subsystems/gameplay-tweaks", "subsystems/gameplay-tweaks.html"),
    ("subsystems/expansion-modes.html","Expansion game modes",      "subsystems/expansion-modes", "subsystems/expansion-modes.html"),
    ("subsystems/expansion-modes-tables.html", "Card and poker games", "subsystems/expansion-modes-tables", "subsystems/expansion-modes-tables.html"),
    ("subsystems/run-rules.html",  "Run rules",                     "subsystems/run-rules",       "subsystems/run-rules.html"),
    ("subsystems/netplay.html",    "Netplay",                       "subsystems/netplay",         "subsystems/netplay.html"),
    ("subsystems/netplay-protocol.html", "Netplay protocol", "subsystems/netplay-protocol", "subsystems/netplay-protocol.html"),
    ("formats/index.html",         "Formats",                       "formats/index",              "formats/index.html"),
    # Per-format pages (mirrored from docs/formats/)
    ("formats/disc.html",          "PSX disc geometry",             "formats/disc",               "formats/disc.html"),
    ("formats/prot.html",          "PROT.DAT TOC",                  "formats/prot",               "formats/prot.html"),
    ("formats/cdname.html",        "CDNAME.TXT name map",           "formats/cdname",             "formats/cdname.html"),
    ("formats/dmy.html",           "DMY.DAT (dev fixtures)",        "formats/dmy",                "formats/dmy.html"),
    ("formats/lzs.html",           "Legaia LZS",                    "formats/lzs",                "formats/lzs.html"),
    ("formats/asset-type.html",    "Asset type dispatcher",         "formats/asset-type",         "formats/asset-type.html"),
    ("formats/asset-descriptor.html","Asset descriptor",            "formats/asset-descriptor",   "formats/asset-descriptor.html"),
    ("formats/data-field.html",    "DATA_FIELD streaming",          "formats/data-field",         "formats/data-field.html"),
    ("formats/pack.html",          "Pack format",                   "formats/pack",               "formats/pack.html"),
    ("formats/tim-pack.html",      "Standalone TIM-pack",           "formats/tim-pack",           "formats/tim-pack.html"),
    ("formats/field-pack.html",    "Field-pack format",             "formats/field-pack",         "formats/field-pack.html"),
    ("formats/battle-data-pack.html","Battle-data pack",             "formats/battle-data-pack",   "formats/battle-data-pack.html"),
    ("formats/battle-data-pack-animations.html","Player battle files: battle animations", "formats/battle-data-pack-animations", "formats/battle-data-pack-animations.html"),
    ("formats/battle-data-pack-faces.html", "Player battle files: faces and part swaps", "formats/battle-data-pack-faces", "formats/battle-data-pack-faces.html"),
    ("formats/battle-data-pack-textures.html", "Player battle files: textures in video memory", "formats/battle-data-pack-textures", "formats/battle-data-pack-textures.html"),
    ("formats/battle-data-pack-items.html", "Player battle files: cutting out an item", "formats/battle-data-pack-items", "formats/battle-data-pack-items.html"),
    ("formats/npc-palette.html",   "Row-479 NPC CLUTs",             "formats/npc-palette",        "formats/npc-palette.html"),
    ("formats/effect.html",        "Effect bundles",                "formats/effect",             "formats/effect.html"),
    ("formats/effect-textures.html", "Battle effects: textures, numerals and models", "formats/effect-textures", "formats/effect-textures.html"),
    ("formats/scene-bundles.html", "Scene bundles",                 "formats/scene-bundles",      "formats/scene-bundles.html"),
    ("formats/scene-v12-table.html","Walk-on trigger sidecar (.PCH)",              "formats/scene-v12-table",    "formats/scene-v12-table.html"),
    ("formats/slot-b-module-layout.html","Slot-B module layout",     "formats/slot-b-module-layout","formats/slot-b-module-layout.html"),
    ("formats/world-map-overlay.html","World-map animation bank (slot 4)",              "formats/world-map-overlay",  "formats/world-map-overlay.html"),
    ("formats/world-map-overlay-draw.html", "World-map animation: from the bank to the screen", "formats/world-map-overlay-draw", "formats/world-map-overlay-draw.html"),
    ("formats/place-names.html",   "Place names",                   "formats/place-names",        "formats/place-names.html"),
    ("formats/tim.html",           "PSX TIM",                       "formats/tim",                "formats/tim.html"),
    ("formats/tmd.html",           "Legaia TMD",                    "formats/tmd",                "formats/tmd.html"),
    ("formats/vab.html",           "VAB sound bank",                "formats/vab",                "formats/vab.html"),
    ("formats/seq.html",           "PsyQ SEQ",                      "formats/seq",                "formats/seq.html"),
    ("formats/xa.html",            "XA-ADPCM",                      "formats/xa",                 "formats/xa.html"),
    ("formats/mes.html",           "MES dialog",                    "formats/mes",                "formats/mes.html"),
    ("formats/mes-pager.html",    "MES: dialogue window",          "formats/mes-pager",          "formats/mes-pager.html"),
    ("formats/anm.html",           "ANM animation",                 "formats/anm",                "formats/anm.html"),
    ("formats/monster-animation.html","Monster animation",           "formats/monster-animation",  "formats/monster-animation.html"),
    ("formats/monster-animation-playback.html", "Monster animation: playback", "formats/monster-animation-playback", "formats/monster-animation-playback.html"),
    ("formats/character-mesh.html","Player-character mesh pack",     "formats/character-mesh",     "formats/character-mesh.html"),
    ("formats/character-mesh-battle.html", "Character meshes: battle form", "formats/character-mesh-battle", "formats/character-mesh-battle.html"),
    ("formats/mdt.html",           "MDT - the MOVE clip bank",                "formats/mdt",                "formats/mdt.html"),
    ("formats/move-power.html",    "Move-power table",              "formats/move-power",         "formats/move-power.html"),
    ("formats/move-power-effects.html", "Move effects", "formats/move-power-effects", "formats/move-power-effects.html"),
    ("formats/art-data.html",      "Art data",                      "formats/art-data",           "formats/art-data.html"),
    ("formats/art-data-cues.html", "Tactical Arts: hit effects during play", "formats/art-data-cues", "formats/art-data-cues.html"),
    ("formats/dialog-font.html",   "Dialog font",                   "formats/dialog-font",        "formats/dialog-font.html"),
    ("formats/dialog-font-lines.html", "Dialog font: line width and typing speed", "formats/dialog-font-lines", "formats/dialog-font-lines.html"),
    ("formats/dialog-font-accents.html", "Dialog font: accented letters", "formats/dialog-font-accents", "formats/dialog-font-accents.html"),
    ("formats/sfx-table.html",     "SFX descriptor table",          "formats/sfx-table",          "formats/sfx-table.html"),
    ("formats/sfx-table-playback.html", "Sound effects: open banks and playback", "formats/sfx-table-playback", "formats/sfx-table-playback.html"),
    ("formats/sound-driver.html",  "Sound-driver paths",            "formats/sound-driver",       "formats/sound-driver.html"),
    ("formats/pochi.html",         "Pochi-filler placeholders",     "formats/pochi",              "formats/pochi.html"),
    ("formats/ringside-still.html","Headerless 16bpp stills",       "formats/ringside-still",     "formats/ringside-still.html"),
    ("formats/mips-overlay.html",  "MIPS overlay code",             "formats/mips-overlay",       "formats/mips-overlay.html"),
    ("formats/overlay-ptr-table.html","Overlay pointer-table code", "formats/overlay-ptr-table",  "formats/overlay-ptr-table.html"),
    ("formats/navmesh.html",       "The navmesh that wasn't", "formats/navmesh",       "formats/navmesh.html"),
    ("formats/encounter.html",     "Encounter record",              "formats/encounter",          "formats/encounter.html"),
    ("formats/battle-id-expander.html", "Encounter record: battle-id expander", "formats/battle-id-expander", "formats/battle-id-expander.html"),
    ("formats/camera-regions.html", "Camera regions",               "formats/camera-regions",     "formats/camera-regions.html"),
    ("formats/man-relocation.html", "MAN relocation",               "formats/man-relocation",     "formats/man-relocation.html"),
    ("formats/str-fmv-table.html", "STR FMV table",                 "formats/str-fmv-table",      "formats/str-fmv-table.html"),
    ("formats/save-record.html",   "Per-character save record",     "formats/save-record",        "formats/save-record.html"),
    ("formats/window-script.html", "Window widget scripts",         "formats/window-script",      "formats/window-script.html"),
    ("formats/field-map.html", "Per-scene field map", "formats/field-map", "formats/field-map.html"),
    ("formats/save-icon.html", "Save-slot portrait sheet", "formats/save-icon", "formats/save-icon.html"),
    ("formats/bse-dat.html", "bse.dat battle SFX bank", "formats/bse-dat", "formats/bse-dat.html"),
    ("formats/battle-attack-camera-table.html", "Battle attack-camera table", "formats/battle-attack-camera-table", "formats/battle-attack-camera-table.html"),
    # Battle / stat tables (static SCUS_942.54 data)
    ("formats/spell-table.html",   "Spell table",                   "formats/spell-table",        "formats/spell-table.html"),
    ("formats/item-table.html",    "Item-name table",               "formats/item-table",         "formats/item-table.html"),
    ("formats/item-effect-table.html","Item-effect table",          "formats/item-effect-table",  "formats/item-effect-table.html"),
    ("formats/equipment-table.html","Equipment stat-bonus table",   "formats/equipment-table",    "formats/equipment-table.html"),
    ("formats/accessory-passive-table.html","Accessory passive table","formats/accessory-passive-table","formats/accessory-passive-table.html"),
    ("formats/steal-table.html",   "Steal table",                   "formats/steal-table",        "formats/steal-table.html"),
    ("formats/new-game-table.html","New-game party template",       "formats/new-game-table",     "formats/new-game-table.html"),
    ("formats/summon-readef.html", "summon.dat / readef.DAT slots", "formats/summon-readef",      "formats/summon-readef.html"),
    ("formats/summon-readef-playback.html", "Summon and art files: streaming and playback", "formats/summon-readef-playback", "formats/summon-readef-playback.html"),
    # The port's own formats
    ("formats/expansion-pack.html", "Expansion packs: format",      "formats/expansion-pack",     "formats/expansion-pack.html"),
    ("formats/expansion-pack-battle.html", "Expansion packs: battles", "formats/expansion-pack-battle", "formats/expansion-pack-battle.html"),
    ("formats/expansion-pack-boss-scripts.html", "Expansion packs: boss scripts", "formats/expansion-pack-boss-scripts", "formats/expansion-pack-boss-scripts.html"),
    ("formats/expansion-pack-quests.html", "Expansion packs: quests", "formats/expansion-pack-quests", "formats/expansion-pack-quests.html"),
    ("formats/expansion-pack-cutscenes.html", "Expansion packs: cutscenes", "formats/expansion-pack-cutscenes", "formats/expansion-pack-cutscenes.html"),
    ("formats/expansion-pack-maps.html", "Expansion packs: maps",   "formats/expansion-pack-maps", "formats/expansion-pack-maps.html"),
    ("formats/expansion-pack-map-objects.html", "Expansion packs: NPCs and props", "formats/expansion-pack-map-objects", "formats/expansion-pack-map-objects.html"),
    ("formats/expansion-pack-map-running.html", "Expansion packs: checking and running a map", "formats/expansion-pack-map-running", "formats/expansion-pack-map-running.html"),
    ("formats/expansion-pack-map-dressing.html", "Expansion packs: map dressing", "formats/expansion-pack-map-dressing", "formats/expansion-pack-map-dressing.html"),
    ("formats/expansion-pack-map-atmosphere.html", "Expansion packs: light, motion and air", "formats/expansion-pack-map-atmosphere", "formats/expansion-pack-map-atmosphere.html"),
    ("formats/expansion-pack-map-terrain.html", "Expansion packs: map terrain and surroundings", "formats/expansion-pack-map-terrain", "formats/expansion-pack-map-terrain.html"),
    ("formats/expansion-pack-items.html", "Expansion packs: items", "formats/expansion-pack-items", "formats/expansion-pack-items.html"),
    ("formats/expansion-pack-audio.html", "Expansion packs: audio", "formats/expansion-pack-audio", "formats/expansion-pack-audio.html"),
    ("formats/expansion-pack-modes.html", "Expansion packs: cards and game modes", "formats/expansion-pack-modes", "formats/expansion-pack-modes.html"),
    ("formats/expansion-pack-bundle.html", "Expansion packs: sharing and updating", "formats/expansion-pack-bundle", "formats/expansion-pack-bundle.html"),
    ("formats/expansion-pack-saves.html", "Expansion packs: saves", "formats/expansion-pack-saves", "formats/expansion-pack-saves.html"),
    ("formats/expansion-pack-arts.html", "Expansion packs: arts and Seru", "formats/expansion-pack-arts", "formats/expansion-pack-arts.html"),
    ("tooling/index.html",         "Tooling",                       "tooling/index",              "tooling/index.html"),
    # Per-tooling pages (mirrored from docs/tooling/)
    ("tooling/extraction.html",    "Extraction CLIs",               "tooling/extraction",         "tooling/extraction.html"),
    ("tooling/ghidra.html",        "Ghidra in Docker",              "tooling/ghidra",             "tooling/ghidra.html"),
    ("tooling/overlay-capture.html","Overlay capture",              "tooling/overlay-capture",    "tooling/overlay-capture.html"),
    ("tooling/static-overlay-pipeline.html","Static overlay pipeline","tooling/static-overlay-pipeline","tooling/static-overlay-pipeline.html"),
    ("tooling/mednafen-automation.html","Mednafen automation",      "tooling/mednafen-automation","tooling/mednafen-automation.html"),
    ("tooling/pcsx-redux-automation.html","PCSX-Redux automation",  "tooling/pcsx-redux-automation","tooling/pcsx-redux-automation.html"),
    ("tooling/recomp-differential.html","Recomp differential oracle","tooling/recomp-differential","tooling/recomp-differential.html"),
    ("tooling/retail-kernel-differential.html", "Retail kernel differential", "tooling/retail-kernel-differential", "tooling/retail-kernel-differential.html"),
    ("tooling/retail-kernel-differential-findings.html", "Kernel differential: battle and minigame findings", "tooling/retail-kernel-differential-findings", "tooling/retail-kernel-differential-findings.html"),
    ("tooling/retail-kernel-differential-findings-field.html", "Kernel differential: field, menu and system findings", "tooling/retail-kernel-differential-findings-field", "tooling/retail-kernel-differential-findings-field.html"),
    ("tooling/retail-kernel-differential-cast-walks.html", "Kernel differential: the cast walks", "tooling/retail-kernel-differential-cast-walks", "tooling/retail-kernel-differential-cast-walks.html"),
    ("tooling/retail-kernel-differential-frame-steps.html", "Kernel differential: tick bodies and frame steps", "tooling/retail-kernel-differential-frame-steps", "tooling/retail-kernel-differential-frame-steps.html"),
    ("tooling/spine-flag-writers-capture.html","Spine flag-writers capture","tooling/spine-flag-writers-capture","tooling/spine-flag-writers-capture.html"),
    ("tooling/determinism-replay.html","Determinism + replay",      "tooling/determinism-replay", "tooling/determinism-replay.html"),
    ("tooling/measuring-parity.html", "Measuring against retail", "tooling/measuring-parity", "tooling/measuring-parity.html"),
    ("tooling/verification-ladder.html", "The verification ladder", "tooling/verification-ladder", "tooling/verification-ladder.html"),
    ("tooling/score-distribution.html", "Score distribution", "tooling/score-distribution", "tooling/score-distribution.html"),
    ("tooling/retail-compare.html", "Retail comparison corpus", "tooling/retail-compare", "tooling/retail-compare.html"),
    ("tooling/retail-compare-reference.html", "Retail compare: reference", "tooling/retail-compare-reference", "tooling/retail-compare-reference.html"),
    ("tooling/retail-compare-case-notes.html", "Retail compare: case notes", "tooling/retail-compare-case-notes", "tooling/retail-compare-case-notes.html"),
    ("tooling/retail-compare-seeding.html", "Retail compare: seeding and state kinds", "tooling/retail-compare-seeding", "tooling/retail-compare-seeding.html"),
    ("tooling/retail-compare-battle-seed.html", "Retail compare: what a battle capture holds", "tooling/retail-compare-battle-seed", "tooling/retail-compare-battle-seed.html"),
    ("tooling/retail-compare-battle-drive.html", "Retail compare: driving a battle to its phase", "tooling/retail-compare-battle-drive", "tooling/retail-compare-battle-drive.html"),
    ("tooling/retail-compare-image.html", "Retail compare: image channel instruments", "tooling/retail-compare-image", "tooling/retail-compare-image.html"),
    ("tooling/retail-compare-divergence.html", "Retail compare: divergence shapes", "tooling/retail-compare-divergence", "tooling/retail-compare-divergence.html"),
    ("tooling/cast-sequence-oracle.html", "Cast-sequence oracle", "tooling/cast-sequence-oracle", "tooling/cast-sequence-oracle.html"),
    ("tooling/cast-sequence-oracle-alignment.html", "Cast-sequence oracle: keeping both sides on one fight", "tooling/cast-sequence-oracle-alignment", "tooling/cast-sequence-oracle-alignment.html"),
    ("tooling/cast-sequence-oracle-scores.html", "Cast-sequence oracle: sound, strict score and ratchets", "tooling/cast-sequence-oracle-scores", "tooling/cast-sequence-oracle-scores.html"),
    ("tooling/cast-sequence-oracle-notes.html", "Cast-sequence oracle: case notes", "tooling/cast-sequence-oracle-notes", "tooling/cast-sequence-oracle-notes.html"),
    ("tooling/walk-film.html", "Field walk film", "tooling/walk-film", "tooling/walk-film.html"),
    ("tooling/walk-film-sets.html", "Walk film: the film sets", "tooling/walk-film-sets", "tooling/walk-film-sets.html"),
    ("tooling/walk-film-sound.html", "Walk film: sound and menus", "tooling/walk-film-sound", "tooling/walk-film-sound.html"),
    ("tooling/walk-film-state.html", "Walk film: state from the save", "tooling/walk-film-state", "tooling/walk-film-state.html"),
    ("tooling/walk-film-phase.html", "Walk film: frame phase and cost", "tooling/walk-film-phase", "tooling/walk-film-phase.html"),
    ("tooling/walk-film-findings.html", "Walk film findings: camera and placements", "tooling/walk-film-findings", "tooling/walk-film-findings.html"),
    ("tooling/walk-film-findings-scripts.html", "Walk film findings: talks and scripts", "tooling/walk-film-findings-scripts", "tooling/walk-film-findings-scripts.html"),
    ("tooling/minigame-film.html", "Minigame film", "tooling/minigame-film", "tooling/minigame-film.html"),
    ("tooling/gate-replay.html", "Gate replay", "tooling/gate-replay", "tooling/gate-replay.html"),
    ("tooling/free-run.html", "Free-running comparison", "tooling/free-run", "tooling/free-run.html"),
    ("tooling/pixel-reasons.html", "Pixel reasons", "tooling/pixel-reasons", "tooling/pixel-reasons.html"),
    ("tooling/ratchet-integrity.html", "Ratchet integrity", "tooling/ratchet-integrity", "tooling/ratchet-integrity.html"),
    ("tooling/capture-coverage.html", "Capture coverage", "tooling/capture-coverage", "tooling/capture-coverage.html"),
    ("tooling/host-drift.html", "Host drift", "tooling/host-drift", "tooling/host-drift.html"),
    ("tooling/field-op-census.html", "Field-op census", "tooling/field-op-census", "tooling/field-op-census.html"),
    ("tooling/execution-census.html", "Execution census", "tooling/execution-census", "tooling/execution-census.html"),
    ("tooling/vrchat-world-export.html", "World export reference", "tooling/vrchat-world-export", "tooling/vrchat-world-export.html"),
    ("tooling/full-game-ladder.html", "Full-game ladder", "tooling/full-game-ladder", "tooling/full-game-ladder.html"),
    ("tooling/soak-harness.html", "Soak harness", "tooling/soak-harness", "tooling/soak-harness.html"),
    ("tooling/frame-bench.html", "Frame benchmark", "tooling/frame-bench", "tooling/frame-bench.html"),
    ("tooling/frame-hash.html", "Browser frame hash", "tooling/frame-hash", "tooling/frame-hash.html"),
    ("tooling/build-and-test-speed.html", "Build and test speed", "tooling/build-and-test-speed", "tooling/build-and-test-speed.html"),
    ("tooling/decomp-recomp-reimplementation.html", "Three ways to port a game", "tooling/decomp-recomp-reimplementation", "tooling/decomp-recomp-reimplementation.html"),
    ("tooling/porting-by-reimplementation.html", "The porting method", "tooling/porting-by-reimplementation", "tooling/porting-by-reimplementation.html"),
    ("tooling/porting-by-reimplementation-example.html", "The porting method: worked examples", "tooling/porting-by-reimplementation-example", "tooling/porting-by-reimplementation-example.html"),
    ("tooling/porting-by-reimplementation-checks.html", "The verification ladder: table of checks", "tooling/porting-by-reimplementation-checks", "tooling/porting-by-reimplementation-checks.html"),
    ("tooling/reusing-for-other-ps1-games.html", "Reusing the code for another PS1 game", "tooling/reusing-for-other-ps1-games", "tooling/reusing-for-other-ps1-games.html"),
    ("tooling/retail-oracle-method.html", "Checking a port against the original", "tooling/retail-oracle-method", "tooling/retail-oracle-method.html"),
    ("tooling/randomizer.html",    "Randomizer / disc patcher",     "tooling/randomizer",         "tooling/randomizer.html"),
    ("tooling/randomizer-internals.html","Randomizer: internals",   "tooling/randomizer-internals","tooling/randomizer-internals.html"),
    ("tooling/randomizer-code-hooks.html", "Randomizer: code hooks and free space", "tooling/randomizer-code-hooks", "tooling/randomizer-code-hooks.html"),
    ("tooling/randomizer-delilas.html", "Delilas Challenge and party swap", "tooling/randomizer-delilas", "tooling/randomizer-delilas.html"),
    ("tooling/randomizer-delilas-challenge.html", "Delilas Challenge: the course and the custom items", "tooling/randomizer-delilas-challenge", "tooling/randomizer-delilas-challenge.html"),
    ("tooling/randomizer-delilas-models.html", "Delilas party swap: models, poses and voices", "tooling/randomizer-delilas-models", "tooling/randomizer-delilas-models.html"),
    ("tooling/randomizer-delilas-arts.html", "Delilas party swap: the signature arts", "tooling/randomizer-delilas-arts", "tooling/randomizer-delilas-arts.html"),
    ("tooling/rom-patcher-options.html", "ROM patcher: every option", "tooling/rom-patcher-options", "tooling/rom-patcher-options.html"),
    ("tooling/translation.html",   "Translation / language packs",  "tooling/translation",        "tooling/translation.html"),
    ("tooling/pal-localizations.html", "Official PAL localizations", "tooling/pal-localizations", "tooling/pal-localizations.html"),
    ("tooling/port-catalog.html",  "Port catalog",                  "tooling/port-catalog",       "tooling/port-catalog.html"),
    ("tooling/port-provenance.html", "Port provenance", "tooling/port-provenance", "tooling/port-provenance.html"),
    ("tooling/playthrough-coverage.html", "Playthrough coverage", "tooling/playthrough-coverage", "tooling/playthrough-coverage.html"),
    ("tooling/releases.html", "Tagged releases", "tooling/releases", "tooling/releases.html"),
    ("tooling/disc-coverage.html","Disc coverage",                 "tooling/disc-coverage",      "tooling/disc-coverage.html"),
    ("tooling/byte-accounting.html","Byte accounting",              "tooling/byte-accounting",    "tooling/byte-accounting.html"),
    ("tooling/byte-accounting-residue.html", "Byte accounting: what the residue was", "tooling/byte-accounting-residue", "tooling/byte-accounting-residue.html"),
    ("tooling/address-reference-scan.html","Address-reference scan","tooling/address-reference-scan","tooling/address-reference-scan.html"),
    ("tooling/rom-patcher.html",   "ROM patcher (in browser)",      "tooling/rom-patcher",        "tooling/rom-patcher.html"),
    ("tooling/save-editor.html",   "Save editor (in browser)",      "tooling/save-editor",        "tooling/save-editor.html"),
    ("tooling/translation-workbench.html","Translation workbench",   "tooling/translation-workbench","tooling/translation-workbench.html"),
    ("tooling/expansion-workbench.html","Expansion workbench",       "tooling/expansion-workbench","tooling/expansion-workbench.html"),
    ("reference/index.html",       "Reference",                     "reference/index",            "reference/index.html"),
    ("reference/glossary.html",    "Glossary",                      "reference/glossary",         "reference/glossary.html"),
    ("reference/functions.html",   "Key functions",                 "reference/functions",        "reference/functions.html"),
    ("reference/memory-map.html",  "PSX RAM map",                   "reference/memory-map",       "reference/memory-map.html"),
    ("reference/cheats.html",      "Cheat databases",               "reference/cheats",           "reference/cheats.html"),
    ("reference/gamedata.html",    "Curated game-data tables",      "reference/gamedata",         "reference/gamedata.html"),
    ("reference/music-tracks.html","Music-track disambiguation",     "reference/music-tracks",     "reference/music-tracks.html"),
    ("reference/scene-names.html", "Scene names",                   "reference/scene-names",      "reference/scene-names.html"),
    ("reference/builds.html",      "Builds and debug features",     "reference/builds",           "reference/builds.html"),
    ("reference/pal-builds.html",  "PAL builds",                    "reference/pal-builds",       "reference/pal-builds.html"),
    ("reference/open-rev-eng-threads.html","Open RE threads",        "reference/open-rev-eng-threads","reference/open-rev-eng-threads.html"),
    ("reference/re-settled-threads.html","Settled RE threads",       "reference/re-settled-threads","reference/re-settled-threads.html"),
    ("reference/re-do-not-re-walk.html","Do not re-walk",            "reference/re-do-not-re-walk","reference/re-do-not-re-walk.html"),
]


# ---------------------------------------------------------------------------
# CDNAME -> display name / category map.
#
# Read from data/gamedata/scenes.toml, the one scene-name table (the Rust side
# is `legaia_gamedata::Database::scene_names`; provenance and the per-scene
# evidence live in docs/reference/scene-names.md). Each row's `cdname` is the
# block's `#define <label> N` number: a **raw in-RAM PROT-TOC** index, not the
# extraction space every consumer of scenes.json indexes in, so
# `build_scenes_json` converts it (`RAW_TOC_INDEX_OFFSET`) on the way out.
# Coverage runs from each label's converted start to the next label's
# converted start - 1, inclusive. The category drives the asset viewer's
# Scene filter and the play page's scene picker.
#
# Categories:
#   town       - visitable settlement (NPC dialog, shops, inn)
#   field      - field map (dungeon / overworld pocket / mountain / cave)
#   world_map  - world-map scenes (map01/02/03)
#   cutscene   - op*/ed* engine cutscene scenes
#   battle     - battle-only data blocks (battle_data, monster_data, ...)
#   audio      - audio-only data blocks (sound_data, vab_*, music_*)
#   system     - everything else (init, gameover, level_up, card_data, ...)
# ---------------------------------------------------------------------------

def _load_scene_names() -> list[dict]:
    """The one scene-name table: `data/gamedata/scenes.toml`.

    Also compiled into `legaia_gamedata::Database::scene_names`, so the site,
    the CLIs and the engine name a scene the same way. Rows keep the raw
    `#define` number as `start` and the display name as `display` - the shape
    the rest of this generator reads.
    """
    with (GAMEDATA / "scenes.toml").open("rb") as f:
        rows = tomllib.load(f).get("scene", [])
    return [
        {"label": r["id"], "start": r["cdname"], "category": r["category"],
         "display": r["name"], "banner": r.get("banner"),
         "contributor": r.get("contributor"), "note": r.get("note")}
        for r in rows
    ]


CDNAME_SCENES: list[dict] = _load_scene_names()


# The boot TOC loader copies PROT.DAT verbatim - 8-byte header included - into
# 0x801C70F0, so a CDNAME `#define` number is two rows ahead of the same
# content's extraction-entry index: `extraction = raw - 2`. Mirrors
# `legaia_prot::cdname::RAW_TOC_INDEX_OFFSET`; see docs/formats/cdname.md
# "Numbering space" for the loader-constant identities that pin it.
RAW_TOC_INDEX_OFFSET = 2


def build_scenes_json() -> list[dict]:
    """Expand CDNAME_SCENES into a sorted list with prot_end inclusive.

    Starts are converted from the raw-TOC frame the `#define` numbers use to
    the extraction frame, because that is the space every consumer indexes:
    `prot_index` in the WASM viewer's entry list is `legaia_prot::Entry::index`,
    the TOC row `p` whose start LBA is `toc[p + 2]`. Left unconverted, a block's
    window drops its own field `.MAP` and v12 sidecar (retail slots 0 and 1)
    and bleeds in the next block's - so `town01` would cover the two entries
    that open `town0b` while hiding its own map. Same conversion as
    `legaia_prot::cdname::block_range_for_name_extraction`.

    `init_data` drops out: its raw 0..1 rows *are* the TOC header, so it owns
    no extraction entry, and extraction 0 belongs to `gameover_data`'s second
    slot (the `0000_init_data.BIN` filename label carries the same +2 skew).

    The last entry runs to PROT_LAST, the archive's last extraction index
    (1233 entries, numbered 0..1232), so the viewer always has coverage.
    """
    PROT_LAST = 1232
    entries = sorted(CDNAME_SCENES, key=lambda s: s["start"])
    starts = [max(s["start"] - RAW_TOC_INDEX_OFFSET, 0) for s in entries]
    out: list[dict] = []
    for i, s in enumerate(entries):
        start = starts[i]
        end = starts[i + 1] - 1 if i + 1 < len(entries) else PROT_LAST
        if end < start:
            # A block whose whole window fell inside the TOC header rows.
            continue
        row = {
            "label": s["label"],
            "display": s["display"],
            "category": s["category"],
            "prot_start": start,
            "prot_end": end,
        }
        for k in ("banner", "contributor", "note"):
            if s.get(k):
                row[k] = s[k]
        out.append(row)
    return out


# ---------------------------------------------------------------------------
# Gamedata aggregation (drives shops.html + world.html).
# ---------------------------------------------------------------------------

def _load_toml(name: str) -> dict:
    p = GAMEDATA / name
    if not p.exists():
        return {}
    with p.open("rb") as f:
        return tomllib.load(f)


def _index_by_key(rows: list[dict], plural: str, singular: str) -> dict[str, dict]:
    """Index rows from a TOML table-array by their `key` field, tagging origin."""
    out: dict[str, dict] = {}
    for r in rows:
        if "key" not in r:
            continue
        rec = dict(r)
        rec["_kind"] = singular  # one of: item / weapon / armor / accessory
        out[r["key"]] = rec
    return out


def build_gamedata_json() -> tuple[dict, dict]:
    """Build (shops_json, world_json) from data/gamedata/*.toml.

    shops_json shape:
        {
          "towns": [
            { "name": "Rim Elm", "scene_label": "town01",
              "shops": [
                { "name": "Variety Shop", "merchant": null, "phase": null,
                  "featured": [...keys...],
                  "items": [ <item-detail>, ... ]
                }, ...
              ]
            }, ...
          ],
          "lookup_origin": "data/gamedata/*.toml"
        }

    world_json shape:
        {
          "locations": [
            { "name": "Rim Elm", "scene_label": "town01",
              "category": "town", "display": "Rim Elm",
              "enemies": [...], "bosses": [...],
              "shop_count": N, "has_casino": bool, "has_fishing": bool
            }, ...
          ]
        }
    """
    items     = _index_by_key(_load_toml("items.toml").get("item", []),         "items",       "item")
    weapons   = _index_by_key(_load_toml("weapons.toml").get("weapon", []),     "weapons",     "weapon")
    armor     = _index_by_key(_load_toml("armor.toml").get("armor", []),        "armor",       "armor")
    accs      = _index_by_key(_load_toml("accessories.toml").get("accessory", []), "accessories", "accessory")

    catalog: dict[str, dict] = {}
    catalog.update(items)
    catalog.update(weapons)
    catalog.update(armor)
    catalog.update(accs)

    def resolve(key: str) -> dict:
        r = catalog.get(key)
        if r is None:
            return {"key": key, "name": key, "_kind": "unknown",
                    "missing": True}
        return r

    # Reverse map: walkthrough town name -> the scene that town's shops live
    # in (data/gamedata/scenes.toml names every scene; this only picks which of
    # a town's scenes the walkthrough's shop list belongs to). Each pick is the
    # scene whose MAN carries that town's op-0x49 shop records
    # (`asset shop-stock`), not a guess from the label.
    TOWN_TO_SCENE = {
        "Rim Elm":              "town01",
        "Hunter's Spring":      "izumi",
        "Drake Castle":         "dolk2",
        "Biron Monastery":      "bylon",
        "Wind Cave":            "jiji",      # banner "Ancient Wind Cave"
        "Jeremi":               "geremi",
        "Vidna":                "balden",
        "Octam":                "ropeway",   # surface Octam after the Mist
        "Underground Octam":    "rayman",    # Hari's underground city
        "Ratayu":               "retock",
        "Karisto Station":      "station3",
        "Sol":                  "koin4",     # Sol Tower's shop floor
        "Buma":                 "bubu1",     # the thawed town; bubu2 is frozen
        "Usha Research Center": "doman",
        "Soren Camp":           "son",
        "Conkram":              "conc",      # past Conkram (banner "Conkram (Past)")
    }

    # Town -> every scene whose MAN carries one of that town's op-0x49 gold
    # shop records, from the disc-wide `asset shop-stock` scan. It differs
    # from TOWN_TO_SCENE where a town's merchants live in a story-phase or
    # interior variant (Rim Elm's are town0b / town0c / town0d, not town01).
    # The shops page loads these scenes from the visitor's disc to find the
    # actor that opens each shop. A town absent here has no record the scan
    # finds, and the page says so instead of drawing a vendor.
    TOWN_SHOP_SCENES = {
        "Rim Elm":           ["town0b", "town0c", "town0d"],
        "Hunter's Spring":   ["izumi"],
        "Biron Monastery":   ["bylon"],
        "Wind Cave":         ["jiji"],
        "Jeremi":            ["geremi"],
        "Vidna":             ["balden"],
        "Octam":             ["ropeway"],
        "Underground Octam": ["rayman2"],
        "Ratayu":            ["retock"],
        "Karisto Station":   ["station3"],
        "Sol":               ["koin2", "koin4"],
        "Buma":              ["bubu1"],
        "Soren Camp":        ["son"],
        "Conkram":           ["conc", "conc3"],
    }

    shops_raw = _load_toml("shops.toml").get("shop", [])
    casino_raw = _load_toml("casino.toml")
    slot_prizes = casino_raw.get("slot_prize", [])
    muscle_courses = casino_raw.get("muscle_dome_course", [])
    muscle_bosses_raw = casino_raw.get("muscle_dome_boss", [])
    muscle_rounds_raw = casino_raw.get("muscle_dome_round", [])
    baka_fighter_meta = casino_raw.get("baka_fighter_meta", {})
    baka_fighter_rounds = casino_raw.get("baka_fighter", [])
    muscle_secrets = casino_raw.get("muscle_paradise_secret", [])
    sol_tower_raw = _load_toml("sol_tower.toml")
    fishing_raw = _load_toml("fishing.toml").get("fishing_prize", [])
    enemies_raw = _load_toml("enemies.toml").get("enemy", [])
    bosses_raw  = _load_toml("bosses.toml").get("boss",  [])

    # Group shops by town
    towns_to_shops: dict[str, list[dict]] = {}
    for sh in shops_raw:
        town = sh.get("town", "Unknown")
        shop_record = {
            "name":     sh.get("name") or "(shop)",
            "merchant": sh.get("merchant"),
            "phase":    sh.get("phase"),
            "featured": sh.get("featured", []),
            "items":    [resolve(k) for k in sh.get("inventory", [])],
        }
        towns_to_shops.setdefault(town, []).append(shop_record)

    # Casino + fishing prize lists, keyed by location
    casino_by_town: dict[str, list[dict]] = {}
    for p in slot_prizes:
        item = resolve(p["item"])
        casino_by_town.setdefault(p["location"], []).append({
            "kind": "slot",
            "cost_coins": p.get("cost_coins"),
            "item": item,
        })

    fishing_by_town: dict[str, list[dict]] = {}
    for p in fishing_raw:
        item = resolve(p["item"])
        fishing_by_town.setdefault(p["location"], []).append({
            "kind": "fishing",
            "cost_points": p.get("cost_points"),
            "notes":       p.get("notes"),
            "item": item,
        })

    # Walkthrough's `location` strings on enemies/bosses cover a much wider
    # taxonomy than just towns (Mt. Letona, Snowdrift Cave, ...). For the
    # world page we surface every location that has at least one enemy.
    all_locations: dict[str, dict] = {}
    for e in enemies_raw:
        loc = e.get("location") or "(unknown)"
        for piece in [p.strip() for p in re.split(r"[,/]", loc)]:
            if not piece:
                continue
            all_locations.setdefault(piece, {"enemies": [], "bosses": []})
            all_locations[piece]["enemies"].append(e)
    for b in bosses_raw:
        loc = b.get("location") or "(unknown)"
        for piece in [p.strip() for p in re.split(r"[,/]", loc)]:
            if not piece:
                continue
            all_locations.setdefault(piece, {"enemies": [], "bosses": []})
            all_locations[piece]["bosses"].append(b)

    # ------ shops_json
    shops_payload = {
        "towns": [
            {
                "name":        town,
                "scene_label": TOWN_TO_SCENE.get(town),
                "shop_scenes": TOWN_SHOP_SCENES.get(town, []),
                # Display name per shop scene, for the map pane's scene tabs.
                "shop_scene_names": {
                    s["label"]: s["display"] for s in CDNAME_SCENES
                    if s["label"] in TOWN_SHOP_SCENES.get(town, [])
                },
                "shops":       shops_list,
                "casino":      casino_by_town.get(town, []),
                "fishing":     fishing_by_town.get(town, []),
            }
            for town, shops_list in sorted(towns_to_shops.items())
        ],
    }

    # ------ world_json: every walkthrough location, joined w/ scene info
    world_locations: list[dict] = []
    for loc, agg in sorted(all_locations.items()):
        scene_label = TOWN_TO_SCENE.get(loc)
        scene = None
        if scene_label:
            for s in CDNAME_SCENES:
                if s["label"] == scene_label:
                    scene = {"label": s["label"], "category": s["category"],
                             "display": s["display"]}
                    break
        # Enemy / boss summaries (drop bulky fields for the JSON payload)
        def short_enemy(e: dict) -> dict:
            return {
                "name":    e.get("name"),
                "element": e.get("element"),
                "drop":    e.get("drop"),
                "steal":   e.get("steal"),
                "steal_chance": e.get("steal_chance"),
            }
        def short_boss(b: dict) -> dict:
            return {
                "name":    b.get("name"),
                "hp_min":  b.get("hp_min"),
                "hp_max":  b.get("hp_max"),
                "tournament": b.get("tournament"),
            }
        world_locations.append({
            "name":        loc,
            "scene":       scene,
            "is_town":     loc in TOWN_TO_SCENE,
            "enemy_count": len(agg["enemies"]),
            "boss_count":  len(agg["bosses"]),
            "enemies":     [short_enemy(e) for e in agg["enemies"][:40]],
            "bosses":      [short_boss(b)  for b in agg["bosses"]],
            "shop_count":  len(towns_to_shops.get(loc, [])),
            "has_casino":  bool(casino_by_town.get(loc)),
            "has_fishing": bool(fishing_by_town.get(loc)),
        })

    world_payload = {"locations": world_locations}

    # ------ minigames_json: a single payload that drives the minigames page.
    # Joins the casino + sol_tower tables, resolves item references against
    # the unified catalog so the page renders effects without a second fetch.
    def resolve_or_none(key):
        r = catalog.get(key)
        if r is None:
            return {"key": key, "name": key, "_kind": "unknown", "missing": True}
        return r

    # Build a lookup from boss-slug -> normalised boss record. Each Seru carries
    # an array of `seru_levels`; monster/boss kinds have stats at top-level.
    boss_by_key: dict[str, dict] = {}
    for b in muscle_bosses_raw:
        key = b.get("key")
        if not key:
            continue
        boss_by_key[key] = {
            "key":         key,
            "name":        b.get("name"),
            "kind":        b.get("kind"),
            "romaji":      b.get("romaji"),
            "script":      b.get("script"),
            "element":     b.get("element"),
            "weakness":    b.get("weakness", []),
            "strength":    b.get("strength", []),
            "hp":          b.get("hp"),
            "mp":          b.get("mp"),
            "atk":         b.get("atk"),
            "udf":         b.get("udf"),
            "ldf":         b.get("ldf"),
            "intelligence": b.get("intelligence"),
            "spd":         b.get("spd"),
            "agl":         b.get("agl"),
            "exp":         b.get("exp"),
            "gold":        b.get("gold"),
            "location":    b.get("location"),
            "steal":       b.get("steal"),
            "steal_chance": b.get("steal_chance"),
            "drop":        b.get("drop"),
            "drop_chance": b.get("drop_chance"),
            "attacks":     b.get("attacks", []),
            "immune_to":   b.get("immune_to", []),
            "courses":     b.get("courses", []),
            "wiki_path":   b.get("wiki_path"),
            "seru_levels": b.get("seru_level", []),
        }

    # Group rounds by course_key for ordered roster output.
    rounds_by_course: dict[str, list[dict]] = {}
    for r in muscle_rounds_raw:
        rounds_by_course.setdefault(r["course_key"], []).append(r)
    for cs in rounds_by_course.values():
        cs.sort(key=lambda x: x.get("round", 0))

    muscle_dome_payload = []
    for course in muscle_courses:
        course_key = course.get("key") or course.get("name", "").lower()
        roster = []
        for r in rounds_by_course.get(course_key, []):
            roster.append({
                "round":       r.get("round"),
                "boss_key":    r.get("boss_key"),
                "seru_level":  r.get("seru_level"),
            })
        muscle_dome_payload.append({
            "key":             course_key,
            "name":            course.get("name"),
            "entry_fee":       course.get("entry_fee"),
            "reward_coins":    course.get("reward_coins"),
            "restrictions":    course.get("restrictions", []),
            "allowed":         course.get("allowed", []),
            "roster":          roster,
            "reward_first_clear":          course.get("reward_first_clear"),
            "reward_first_clear_item":     resolve_or_none(course["reward_first_clear"]) if course.get("reward_first_clear") else None,
            "reward_first_clear_requires": course.get("reward_first_clear_requires"),
        })

    slot_payload_by_loc: dict[str, list[dict]] = {}
    for p in slot_prizes:
        slot_payload_by_loc.setdefault(p["location"], []).append({
            "cost_coins": p.get("cost_coins"),
            "notes":      p.get("notes"),
            "item":       resolve_or_none(p["item"]),
        })

    secrets_payload = []
    for s in muscle_secrets:
        secrets_payload.append({
            "key":     s.get("key"),
            "name":    s.get("name"),
            "trigger": s.get("trigger"),
            "notes":   s.get("notes"),
            "reward_item": resolve_or_none(s["reward"]) if s.get("reward") else None,
        })

    side_quests_payload = []
    for sq in sol_tower_raw.get("side_quest", []):
        side_quests_payload.append({
            "key":         sq.get("key"),
            "name":        sq.get("name"),
            "chain":       sq.get("chain", []),
            "reward":      sq.get("reward"),
            "reward_item": resolve_or_none(sq["reward_item"]) if sq.get("reward_item") else None,
            "notes":       sq.get("notes"),
        })

    minigames_payload = {
        "muscle_dome":     muscle_dome_payload,
        "bosses":          boss_by_key,
        "slot_machines":   [
            {"location": loc, "prizes": prizes}
            for loc, prizes in sorted(slot_payload_by_loc.items())
        ],
        "baka_fighter": {
            "meta":   baka_fighter_meta,
            "rounds": baka_fighter_rounds,
        },
        "secrets":      secrets_payload,
        "sol_tower":    {
            "meta":        sol_tower_raw.get("meta", {}),
            "floors":      sol_tower_raw.get("floor", []),
            "side_quests": side_quests_payload,
        },
    }

    return shops_payload, world_payload, minigames_payload


# ---------------------------------------------------------------------------
# Arts payload (drives arts.html).
#
# Per-character grouping by kind (regular / hyper / super / miracle), preserving
# the order rows appear in arts.toml so the page mirrors the curated layout.
# ---------------------------------------------------------------------------

ARTS_CHARACTERS: list[str] = ["Vahn", "Noa", "Gala"]
ARTS_KINDS: list[str] = ["regular", "hyper", "super", "miracle"]


def _esc(s: str) -> str:
    """Minimal HTML-escape for text pulled from the TOML catalog."""
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def build_progress_meter() -> str:
    """Render the landing page's per-track progress meter from
    `scripts/ci/progress-metrics.json`.

    The metrics are a COMMITTED build input, not something computed here: they
    are derived from the Ghidra dump corpus and the extracted disc tree, both of
    which are gitignored and absent wherever the site is deployed. A machine
    with the disc refreshes them via `scripts/ci/update-progress-metrics.py`.

    Each bar carries its own denominator, because the tracks are not comparable
    with one another - two are measured against the game's own bytes and two
    against the set of functions this project has identified. Presenting them as
    one number would be the obvious way to mislead, so the markup keeps the
    denominator attached to the bar rather than in a footnote.

    Returns "" when the metrics file is missing, so the page degrades to its
    static status pills rather than failing the build.
    """
    src = ROOT.parent / "scripts" / "ci" / "progress-metrics.json"
    tracks: list = []
    verification: list = []
    if src.exists():
        try:
            doc = json.loads(src.read_text(encoding="utf-8"))
            tracks = doc.get("tracks", [])
            verification = doc.get("verification", [])
        except (ValueError, OSError):
            tracks = []
    play = _playability_tiles()
    checked = _verification_tiles(verification)
    if not tracks and not play and not checked:
        return ""

    # Compact stat strip: big number + one-line label + thin meter. The full
    # methodology paragraph moves off the landing page - each tile links out
    # via the strip's single "How these are measured" link, and the per-track
    # detail survives as the tile's title (hover) text.
    compact = {
        "decompilation": ("{pct:.1f}<small>%</small>", "of the executable's code traced in Ghidra"),
        "formats": ("{pct:.1f}<small>%</small>", "of disc bytes resolve to a documented format"),
        "port": ("{count}", "retail functions reimplemented in Rust"),
        "wiring": ("{pct:.1f}<small>%</small>", "of ported code a host is owed for, wired"),
    }
    rows = []
    for t in tracks:
        pct = max(0.0, min(100.0, float(t.get("pct", 0.0))))
        key = str(t.get("key", ""))
        label = html.escape(str(t.get("label", "")))
        headline = str(t.get("headline", ""))
        detail = html.escape(str(t.get("detail", "")))
        denom = html.escape(str(t.get("denominator", "")))
        count = headline.split(" ", 1)[0] if headline else ""
        num_tpl, lbl = compact.get(key, ("{pct:.1f}<small>%</small>", ""))
        num = num_tpl.format(pct=pct, count=html.escape(count))
        if not lbl:
            lbl = f"{t.get('label', '')} — {t.get('denominator', '')}"
        rows.append(
            f'  <div class="stat" title="{detail}" role="img" '
            f'aria-label="{label}: {pct:.1f} percent of {denom}">\n'
            f'    <div class="num">{num}</div>\n'
            f'    <div class="lbl">{html.escape(lbl)}</div>\n'
            f'    <div class="meter"><i style="width: {pct:.1f}%"></i></div>\n'
            f'  </div>'
        )
    # Once every track is complete the meters carry no information - four full
    # bars - so they collapse into one checklist line each. Any track below
    # 100% brings the meters back, for all four, so a regression is visible.
    all_done = bool(tracks) and all(float(t.get("pct", 0.0)) >= 100.0 for t in tracks)
    if all_done:
        done_txt = {
            "decompilation": "of the executable's code traced in Ghidra",
            "formats": "of disc bytes resolve to a documented format",
            "port": "retail functions reimplemented in Rust",
            "wiring": "of the ported code a host is owed for is wired",
        }
        rows = []
        for t in tracks:
            key = str(t.get("key", ""))
            headline = str(t.get("headline", ""))
            num = (headline.split(" ", 1)[0] if key == "port" and headline else "100%")
            lbl = done_txt.get(key, str(t.get("label", "")))
            href = html.escape(str(t.get("href", "tooling/disc-coverage.html")))
            rows.append(
                f'  <li><a href="{href}" title="{html.escape(str(t.get("detail", "")))}">'
                f'<b>{html.escape(num)}</b> {html.escape(lbl)}</a></li>'
            )
    out = ['<div class="stats-block">']
    if play:
        out += [
            '<div class="stats-group">How far it plays</div>',
            f'<div class="stats stats-{len(play)}">',
            *play,
            "</div>",
        ]
    if rows and all_done:
        out += [
            '<div class="stats-group">How much is traced and ported</div>',
            '<ul class="done-strip">',
            *rows,
            "</ul>",
            '<div class="stats-foot"><a href="tooling/disc-coverage.html">'
            "How these are measured →</a></div>",
        ]
    elif rows:
        out += [
            '<div class="stats-group">How much is traced and ported</div>',
            '<div class="stats">',
            *rows,
            "</div>",
            '<div class="stats-foot"><a href="tooling/disc-coverage.html">'
            "How these are measured →</a></div>",
        ]
    if checked:
        out += [
            '<div class="stats-group">How much is checked against retail\'s own code</div>',
            f'<div class="stats stats-{len(checked)}">',
            *checked,
            "</div>",
            '<div class="stats-foot"><a href="tooling/verification-ladder.html">'
            "The verification ladder →</a></div>",
        ]
    out.append("</div>")
    return "\n".join(out)


def build_differential_coverage() -> str:
    """One generated line stating the retail kernel differential's coverage,
    for the pages that explain it (`<!--DIFFERENTIAL_COVERAGE-->`).

    Read from the `verification` block of `scripts/ci/progress-metrics.json`,
    the same source as the landing tile, so no page carries a hand-typed
    figure. Returns "" when the block is missing.
    """
    src = ROOT.parent / "scripts" / "ci" / "progress-metrics.json"
    try:
        blocks = json.loads(src.read_text(encoding="utf-8")).get("verification", [])
    except (OSError, ValueError):
        return ""
    for t in blocks:
        if t.get("key") != "differential":
            continue
        try:
            covered, ported = int(t["covered"]), int(t["ported"])
            routines, tests = int(t["routines"]), int(t["tests"])
        except (KeyError, TypeError, ValueError):
            return ""
        pct = float(t.get("pct", 0.0))
        return (
            '<p class="hint"><strong>Coverage.</strong> '
            f"{covered} of the {ported} retail addresses a <code>// PORT:</code> tag "
            f"names ({pct:.1f}%) are run by a differential; {tests} tests run "
            f"{routines} retail routines in all. Generated from the tests' "
            "declarations by <code>scripts/ci/update-progress-metrics.py</code>, "
            "and ratcheted by <code>differential-coverage.py --check</code>.</p>"
        )
    return ""


def _verification_tiles(blocks: list) -> list[str]:
    """The landing page's "checked against retail" tiles, from the
    `verification` block of `scripts/ci/progress-metrics.json`.

    The block is written by `update-progress-metrics.py` from the retail kernel
    differential's `differential!` declarations and the `// PORT:` tags (no
    disc needed), and `check-progress-metrics-freshness.py` recomputes it
    exactly. It sits in its own group rather than among the four tracks: those
    say how much is traced and ported and have reached their ceiling, this says
    how much of the port has been run against retail's own bytes, and it is far
    from complete. Each tile names its denominator.
    """
    tiles: list[str] = []
    for t in blocks:
        if t.get("key") != "differential":
            continue
        try:
            covered, ported = int(t["covered"]), int(t["ported"])
            routines, tests = int(t["routines"]), int(t["tests"])
        except (KeyError, TypeError, ValueError):
            continue
        pct = max(0.0, min(100.0, float(t.get("pct", 0.0))))
        href = html.escape(str(t.get("href", "tooling/retail-kernel-differential.html")))
        detail = html.escape(str(t.get("detail", "")))
        tiles.append(
            f'  <a class="stat stat-link" href="{href}" title="{detail}" '
            f'aria-label="Retail kernel differential: {covered} of {ported} ported '
            f'routines, {pct:.1f} percent, run off the disc against their port">\n'
            f'    <div class="num">{pct:.1f}<small>%</small></div>\n'
            f'    <div class="lbl">of ported routines run off the disc beside their Rust kernel '
            f'({covered} of {ported})</div>\n'
            f'    <div class="meter" aria-hidden="true"><i style="width: {pct:.1f}%"></i></div>\n'
            f'  </a>'
        )
        tiles.append(
            f'  <a class="stat stat-link" href="{href}#what-it-has-found" title="{detail}" '
            f'aria-label="Retail kernel differential: {tests} tests run {routines} retail '
            f'routines in an R3000 interpreter">\n'
            f'    <div class="num">{routines}</div>\n'
            f'    <div class="lbl">retail routines executed in an R3000 interpreter, '
            f'by {tests} tests that prove which bytes they ran</div>\n'
            f'  </a>'
        )
    return tiles


DOCS_BLOB = "https://github.com/AndrewAltimit/legend-of-legaia-re/blob/main/docs/"


def _playability_tiles() -> list[str]:
    """The landing page's "how far it plays" tiles, read at build time from
    two committed instrument baselines (no disc needed, so they cannot go
    stale against the tree the way the corpus-derived tiles can).

    Same convention as the structural tiles: every tile names its own
    denominator, in its label and its aria-label, and links to the page that
    defines the measurement.

    * Full-game ladder (`scripts/replays/full_game_baseline.toml`): of the
      story segments the spine defines, how many reach their next milestone
      at tier `progresses` (scripted traversal) and at tier `pad` (pad input
      alone). Every segment starts from a retail save at its milestone, and
      both tiles say so. The denominator is the baseline's own segment count.
    * The continuous run (`[continuous] reached` in the same baseline): how
      many of those milestones one New Game reaches in order when it is never
      re-seeded, drawn beside the segmented tiles: the distance between them
      is how much of each stretch rests on a retail player's party.
    * Retail compare (`scripts/ci/retail-compare-baseline.json`): the mean
      share of pixels identical to retail's frame (the baseline's `pixels`
      map, the `exact` score in PSX mode at 320x240), over the baselined
      retail-disc states that carry one, beside how many frames are identical
      outright. Only 100% identical counts as a match; the block-tolerance
      `image` score is an alarm in the ratchet, never a headline. The mean
      rather than the median, so a few badly drawn states move the number.
    """
    tiles: list[str] = []

    def tile(num: str, lbl: str, pct: float, aria: str, detail: str, href: str) -> str:
        pct = max(0.0, min(100.0, pct))
        return (
            f'  <a class="stat stat-link" href="{href}" title="{html.escape(detail)}" '
            f'aria-label="{html.escape(aria)}">\n'
            f'    <div class="num">{num}</div>\n'
            f'    <div class="lbl">{html.escape(lbl)}</div>\n'
            f'    <div class="meter" aria-hidden="true"><i style="width: {pct:.1f}%"></i></div>\n'
            f'  </a>'
        )

    ladder = ROOT.parent / "scripts" / "replays" / "full_game_baseline.toml"
    try:
        with ladder.open("rb") as fh:
            lb = tomllib.load(fh)
    except (OSError, tomllib.TOMLDecodeError):
        lb = {}
    n = len(lb.get("segments", {}))
    head = lb.get("headline", {})
    href = DOCS_BLOB + "tooling/full-game-ladder.md"
    reached = lb.get("continuous", {}).get("reached")
    # One unbroken New Game reaching every milestone is the stronger claim; the
    # segmented tiles (each segment seeded from a retail save) only add
    # information while the continuous run falls short of them.
    whole = bool(n) and reached == n
    lad = _scores.ladder()
    shortcuts = lad["shortcuts"]
    if lad["pad_only"]:
        how = "on pad input alone by an automated player, with no shortcuts"
        rule = ("The automated player never places or turns the player directly: the "
                "baseline allows no shortcut use on this run or any seeded run.")
    else:
        how = (f"on pad input by an automated player ({shortcuts} shortcut uses where it "
               f"found no pad route)")
        rule = (f"Where the automated player finds no pad route to a prop it places or "
                f"turns the player directly; the default run's baseline allows {shortcuts} "
                f"such uses.")
    if whole:
        tiles.append(tile(
            f"{n}<small>/{n}</small>",
            f"story milestones, New Game to the credits in one unbroken run {how}",
            100.0,
            f"Continuous run: one New Game reaches all {n} story milestones in order "
            f"on pad input, without a retail save",
            f"Continuous run: one New Game plays toward each milestone in turn on pad "
            f"input, never re-seeded from a retail save and reloading only the engine's "
            f"own saves; it reaches all {n}, through the credits. {rule}",
            href + "#the-continuous-run"))
    if n and not whole and "contiguous_progresses" in head:
        k = int(head["contiguous_progresses"])
        tiles.append(tile(
            f"{k}<small>/{n}</small>",
            "story segments that reach their next milestone, each started from a retail save",
            100.0 * k / n,
            f"Full-game ladder: {k} of {n} story segments reach their next milestone, "
            f"each started from a retail save",
            f"Full-game ladder: the story is played segment by segment, each "
            f"segment seeded from the retail save taken at its milestone; {k} of the "
            f"{n} segments reach their next milestone (tier 'progresses': scripted "
            f"traversal plus the story beats).",
            href))
    if n and not whole and "contiguous_pad" in head:
        k = int(head["contiguous_pad"])
        tiles.append(tile(
            f"{k}<small>/{n}</small>",
            "of them on pad input alone, still from a retail save each",
            100.0 * k / n,
            f"Full-game ladder: {k} of {n} story segments reach their next milestone "
            f"on pad input only, each started from a retail save",
            f"Full-game ladder, tier 'pad': {k} of {n} segments reach their next "
            f"milestone with nothing but pad input. Each still starts from the retail "
            f"save at its milestone, with a retail player's party and bag.",
            href))
    if n and not whole and isinstance(reached, int):
        tiles.append(tile(
            f"{reached}<small>/{n}</small>",
            "milestones one unbroken New Game reaches on its own saves",
            100.0 * reached / n,
            f"Continuous run: one New Game reaches {reached} of {n} story milestones "
            f"in order without a retail save",
            f"Continuous run: one New Game plays toward each milestone in turn on pad "
            f"input, never re-seeded from a retail save and reloading only the engine's "
            f"own saves; it reaches {reached} of {n}. The gap to the segmented tiles "
            f"is how much of each stretch rests on arriving with a retail player's "
            f"party.",
            href + "#the-continuous-run"))

    rc = ROOT.parent / "scripts" / "ci" / "retail-compare-baseline.json"
    try:
        states = json.loads(rc.read_text(encoding="utf-8")).get("states", {})
    except (OSError, ValueError):
        states = {}
    try:
        pixels = json.loads(rc.read_text(encoding="utf-8")).get("pixels", {})
    except (OSError, ValueError):
        pixels = {}
    # `pixels` also holds the patched-disc states' rows; read only the
    # retail-disc ones `states` names.
    scores = [float(v) for k, v in pixels.items()
              if k in states and isinstance(v, (int, float))]
    if scores:
        mean = 100.0 * sum(scores) / len(scores)
        identical = sum(1 for s in scores if s >= 1.0)
        # The caption names only what the mean is taken over (the scored
        # frames); the catalogue of retail saves is larger, since not every
        # state is scored, so it stays out of the figure's line and
        # is named, with that reason, in the long title only.
        try:
            manifest = ROOT.parent / "scripts" / "scenarios.toml"
            total = sum(1 for sc in tomllib.loads(manifest.read_text(encoding="utf-8"))
                        .get("scenarios", []) if "resident_patch" not in sc)
        except (OSError, ValueError):
            total = 0
        total = max(total, len(states))
        tiles.append(tile(
            f"{mean:.1f}<small>%</small>",
            f"of pixels identical to retail's, averaged over {len(scores)} still frames "
            f"set up from retail save states ({identical} identical outright)",
            mean,
            f"Retail compare: {mean:.1f} percent of pixels identical to retail on average "
            f"over {len(scores)} scored frames; {identical} frames identical outright",
            f"Retail compare: the engine is seeded from a retail save state and its "
            f"PSX-mode frame at the native 320x240 is compared with retail's own, pixel "
            f"for pixel. {len(scores)} states carry a scored frame (of {total} catalogued "
            f"retail saves; the rest are not scored). The figure is the share "
            f"of pixels identical to retail's, averaged over the scored frames; only a "
            f"frame at 100% counts as a match, and {identical} are. Values the save cannot "
            f"replay (camera, animation, effect and palette phases) are copied from the "
            f"capture, so this measures the renderer at that instant, not free play.",
            "tooling/score-distribution.html"))
    return tiles


def build_image_port_status() -> str:
    """Render the landing page's per-image port table from
    `scripts/ci/image-port-status.json`.

    The whole-project tiles above it sit at 100% and no longer move; this is
    the figure that still does. One card per runtime code image (the main
    executable and each overlay, the 64 slot-B cast modules folded into one
    band), named by what the image does in the game.

    Each card carries two numbers on purpose. The big one is the share of the
    image's functions that are ported or excused natively; it is measured over
    the functions the dump corpus places in the image, so it cannot see a
    routine nobody dumped. The second, "code identified", is the share of the
    image's code BYTES inside a placed dump - the companion that keeps a 100%
    honest. "Fully ported" needs both (see `update-progress-metrics.py`).

    Like the tiles, the JSON is a committed build input (the corpus and the
    disc are absent at deploy time), so a missing file renders nothing.
    """
    src = ROOT.parent / "scripts" / "ci" / "image-port-status.json"
    if not src.exists():
        return ""
    try:
        images = json.loads(src.read_text(encoding="utf-8")).get("images", [])
    except (ValueError, OSError):
        return ""
    if not images:
        return ""

    def pct(n: int, d: int) -> float:
        return max(0.0, min(100.0, 100.0 * n / d)) if d else 0.0

    def card(r: dict) -> str:
        fn = int(r.get("functions", 0))

        def seg(cls: str, n: int) -> str:
            # A zero-count segment is left out rather than drawn at 0 width,
            # so the 2px gap between segments never stacks into a visible
            # empty notch.
            return f'<i class="{cls}" style="width: {pct(n, fn):.2f}%"></i>' if n else ""
        ported = int(r.get("ported", 0))
        native = int(r.get("native", 0))
        nobeh = int(r.get("no_behaviour", 0))
        open_ = int(r.get("open", 0))
        done = bool(r.get("fully_ported"))
        acc = float(r.get("pct_accounted", 0.0))
        ident = float(r.get("pct_identified", 0.0))
        name = html.escape(str(r.get("name", r.get("key", ""))))
        desc = html.escape(str(r.get("desc", "")))
        prot = r.get("prot")
        where = "SCUS_942.54" if prot is None else f"PROT {html.escape(str(prot))}"
        if r.get("images"):
            sub = (f'{int(r.get("images_complete", 0))} of '
                   f'{int(r["images"]) - int(r.get("images_no_code", 0))} modules complete')
        else:
            sub = ""
        tip = (
            f"{fn} functions placed in this image by the dump corpus: {ported} ported "
            f"(of which {int(r.get('replaced', 0))} replaced by an engine mechanism), "
            f"{native} covered natively by the engine (PsyQ libraries, BIOS, GPU and CD "
            f"plumbing, data-driven layers), {nobeh} with no retail behaviour "
            f"(unreferenced, dev-only or empty), {open_} open. "
            f"Code identified: {ident:.1f}% of the image's code bytes sit in a dump "
            f"placed here; {int(r.get('undumped_code_bytes', 0)):,} code bytes are un-dumped. "
            f"{int(r.get('unplaced', 0))} further dumps fall in its address span but "
            f"the bytes could not place them."
        )
        # "Fully ported" on an image with nothing ported (a dev harness whose
        # every routine is unreachable, the never-loaded JP image) said the
        # opposite of the card's own counts.
        if not done:
            badge_txt = ""
        elif ported:
            badge_txt = "Fully ported"
        elif native:
            badge_txt = "Covered natively"
        else:
            badge_txt = "Nothing to port"
        badge = f'<span class="ip-badge">{badge_txt}</span>' if badge_txt else ""
        nb = "\u00a0"  # keep each "N word" item on one line
        open_txt = (f'<b class="ip-open">{open_}{nb}open</b>' if open_ else f"0{nb}open")
        items = [f"{ported:,}{nb}ported", f"{native:,}{nb}native"]
        if nobeh:
            items.append(f"{nobeh:,}{nb}no{nb}behaviour")
        items.append(open_txt)
        return (
            f'<div class="ip-card{" done" if done else ""}" title="{html.escape(tip)}" '
            f'role="img" aria-label="{name}: {acc:.1f} percent of {fn} functions '
            f'accounted for, {open_} open; code identified {ident:.1f} percent'
            f'{", " + badge_txt.lower() if badge_txt else ""}">\n'
            f'  <div class="ip-top"><span class="ip-name">{name}</span>{badge}</div>\n'
            f'  <div class="ip-desc">{desc} <span class="ip-where">{where}</span></div>\n'
            f'  <div class="ip-num">{acc:.1f}<small>%</small>'
            f'<span class="ip-of">of {fn:,} functions</span></div>\n'
            f'  <div class="ip-bar">{seg("p", ported)}{seg("n", native)}{seg("b", nobeh)}</div>\n'
            f'  <div class="ip-foot">{" · ".join(items)}'
            f'{" · " + sub if sub else ""}<br>code identified {ident:.1f}%</div>\n'
            f'</div>'
        )

    game = [r for r in images if r.get("kind", "game") == "game"]
    other = [r for r in images if r.get("kind", "game") != "game"]
    n_done = sum(1 for r in game if r.get("fully_ported"))
    if game and n_done == len(game):
        # Every card would read 100% / Fully ported, so the grid is folded
        # behind one line; a single incomplete image brings it back open.
        everything = game + other
        return "\n".join([
            '<div class="ip-block">',
            '<div class="ip-head"><h2>Port status by code image</h2>'
            f'<span class="ip-count">{n_done} of {len(game)} game images complete</span></div>',
            '<p class="ip-lede">The game\'s logic ships as one executable plus overlays the '
            'disc swaps in per mode. In every one of them, each function is ported to Rust, '
            'covered natively by the engine (PsyQ libraries, BIOS, GPU and CD plumbing), or '
            'has no retail behaviour to carry, and every code byte sits in an identified '
            'function.</p>',
            f'<details class="ip-more"><summary>All {len(everything)} images, '
            'card by card</summary>',
            '<div class="ip-grid">',
            *(card(r) for r in everything),
            "</div></details>",
            '<div class="stats-foot"><a href="tooling/disc-coverage.html'
            '#per-image-port-status">How this is measured →</a></div>',
            "</div>",
        ])
    out = [
        '<div class="ip-block">',
        '<div class="ip-head"><h2>Port status by code image</h2>'
        f'<span class="ip-count">{n_done} of {len(game)} game images complete</span></div>',
        '<p class="ip-lede">The game\'s logic ships as one executable plus overlays the disc '
        'swaps in per mode. Each card counts the functions the disc places in that image: '
        '<span class="ip-key p"></span>ported to Rust, '
        '<span class="ip-key n"></span>covered natively by the engine (PsyQ libraries, '
        'BIOS, GPU and CD plumbing, data-driven layers), '
        '<span class="ip-key b"></span>no retail behaviour to carry (unreferenced, '
        'dev-only or empty), and the empty remainder of the bar is what is still open. '
        '<em>Code identified</em> is the share of the image\'s code bytes inside an identified '
        'function, so a 100% never hides code nobody has looked at.</p>',
        '<div class="ip-grid">',
        *(card(r) for r in game),
        "</div>",
    ]
    if other:
        out += [
            '<details class="ip-more"><summary>Developer and unused images '
            f"({len(other)})</summary>",
            '<div class="ip-grid">',
            *(card(r) for r in other),
            "</div></details>",
        ]
    out.append('<div class="stats-foot"><a href="tooling/disc-coverage.html'
               '#per-image-port-status">How this is measured →</a></div>')
    out.append("</div>")
    return "\n".join(out)


# ---------------------------------------------------------------------------
# The sample pack showcase's content tables, read from packs/sample/ at build
# time so the page cannot fall behind the pack. Only the pack's own text
# (names, titles, descriptions) and its coordinates are shown - a retail
# monster is named by its archive id, as the pack itself names it.

SAMPLE_PACK_DIR = REPO_ROOT / "packs" / "sample"


def _pack_toml(name: str) -> dict:
    path = SAMPLE_PACK_DIR / name
    if not path.exists():
        return {}
    with path.open("rb") as f:
        return tomllib.load(f)


def _scene_display(label: str) -> str:
    for r in CDNAME_SCENES:
        if r["label"] == label:
            return f"{_esc(r['display'])} (<code>{_esc(label)}</code>)"
    return f"<code>{_esc(label)}</code>"


def _stat_text(v) -> str:
    if isinstance(v, dict) and "mul" in v:
        return f"x{v['mul']:g}"
    return f"{v:,}" if isinstance(v, int) else _esc(str(v))


def _count(n: int, noun: str) -> str:
    return f"{n} {noun}" + ("" if n == 1 else "s")


def _table(head: list[str], rows: list[list[str]]) -> str:
    if not rows:
        return '<p class="hint">None in this version of the pack.</p>'
    th = "".join(f"<th>{h}</th>" for h in head)
    body = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>" for r in rows)
    return f"<table><thead><tr>{th}</tr></thead><tbody>{body}</tbody></table>"


def build_sample_pack_contents() -> str:
    """The <!--SAMPLE_PACK_CONTENTS--> expansion: what packs/sample holds."""
    if not (SAMPLE_PACK_DIR / "pack.toml").exists():
        return '<p class="hint">The sample pack is not in this checkout.</p>'
    manifest = _pack_toml("pack.toml")
    battle = _pack_toml("battle.toml")
    prog = _pack_toml("progression.toml")
    quests = _pack_toml("quests.toml")
    dialog = _pack_toml("dialog.toml")
    cards = _pack_toml("cards.toml")
    modes = _pack_toml("modes.toml")
    maps = []
    for f in sorted((SAMPLE_PACK_DIR / "maps").glob("*.toml")):
        with f.open("rb") as fh:
            maps.append((f.stem, tomllib.load(fh)))

    monsters = battle.get("monsters", {})
    formations = battle.get("formations", {})
    bosses = battle.get("bosses", {})
    card_list = cards.get("cards", [])
    mode_kinds = [("poker", "Poker table"), ("card_duels", "Grid Duel"), ("golf", "Golf course"),
                  ("races", "Race track"), ("prop_hunt", "Prop-hunt arena")]
    mode_rows = [(label, m) for key, label in mode_kinds for m in modes.get(key, [])]

    out = [f'<p class="dg-note">Generated from <code>packs/sample/</code> at site build: '
           f'{_esc(manifest.get("name", "sample"))} version {_esc(str(manifest.get("version", "?")))}'
           + (f', licensed {_esc(manifest["license"])}' if manifest.get("license") else "") + ".</p>"]
    tiles = [
        (len(monsters), "monsters"), (len(formations), "formations"), (len(bosses), "bosses"),
        (len(quests.get("quests", [])), "quests"), (len(quests.get("challenges", [])), "challenges"),
        (len(dialog.get("lines", {})), "lines"), (len(card_list), "cards"),
        (len(mode_rows), "modes"), (len(maps), "maps"),
    ]
    out.append('<div class="byte-map">' + "".join(
        f'<div class="bm-cell{" bm-accent" if n else " bm-dim"}" style="--w:1"><span class="bm-name">{n}</span>'
        f'<span class="bm-size">{lbl}</span></div>' for n, lbl in tiles) + "</div>")

    # Monsters
    rows = []
    for key, m in monsters.items():
        base = m.get("base", {})
        changed = [f"{k} {_stat_text(m[k])}" for k in
                   ("hp", "mp", "attack", "defence", "speed", "intelligence", "exp", "gold") if k in m]
        rows.append([_esc(m.get("name", key)), f"monster&nbsp;{base.get('id', '?')}", ", ".join(changed)])
    out.append('<h3 id="sample-monsters">Monsters</h3>')
    out.append(_table(["Name", "Built on", "Changes"], rows))

    # Formations and bosses
    rows = []
    for key, f in formations.items():
        names = [monsters.get(x, {}).get("name", x) if isinstance(x, str) else f"monster {x.get('id', '?')}"
                 for x in f.get("monsters", [])]
        waves = f.get("waves", [])
        extra = sum(w.get("count", len(w.get("monsters", []))) for w in waves)
        rows.append([_esc(f.get("label", key)), _esc(", ".join(names)),
                     f"{len(waves)} more, {extra} monsters" if waves else "-",
                     "boss" if any(b.get("formation") == key for b in bosses.values()) else ""])
    out.append('<h3 id="sample-formations">Formations</h3>')
    out.append(_table(["Formation", "First enemies", "Waves", ""], rows))
    enc = battle.get("encounters", [])
    if enc:
        rows = [[_scene_display(e.get("scene", "")) if any(r["label"] == e.get("scene") for r in CDNAME_SCENES)
                 else f"map table <code>{_esc(e.get('scene', ''))}</code>",
                 _esc(", ".join(formations.get(x.get("formation"), {}).get("label", x.get("formation", ""))
                                for x in e.get("formations", []))),
                 "pack steps " + "-".join(str(v) for v in e["steps"]) if "steps" in e
                 else f"retail rate, retail weight {e.get('retail_weight', 0)}"]
                for e in enc]
        out.append('<h3 id="sample-encounters">Encounters</h3>')
        out.append(_table(["Where", "Formations", "Rate"], rows))

    # Progression
    curve = prog.get("xp_curve", {})
    items = []
    if prog.get("xp_mul"):
        items.append(f"EXP x{prog['xp_mul']:g}")
    if prog.get("gold_mul"):
        items.append(f"gold x{prog['gold_mul']:g}")
    if curve.get("kind") == "banded":
        items.append("XP curve: retail steps, then " + ", ".join(
            f"x{b['mul']:g} from level {b['from_level']}" for b in curve.get("bands", [])))
    elif curve.get("kind"):
        items.append(f"XP curve: {_esc(curve['kind'])}")
    es = prog.get("enemy_scaling")
    if es:
        items.append(f"pack enemies grow {es.get('per_level', 0) * 100:g}% a level past level {es.get('from_level')}, "
                     f"up to x{es.get('max_mul', 1):g}" + (", rewards too" if es.get("rewards") else ""))
    lv = prog.get("level_rewards", [])
    if lv:
        items.append("item rewards at levels " + ", ".join(str(r["level"]) for r in lv))
    if items:
        out.append('<h3 id="sample-progression">Progression</h3>')
        out.append('<ul class="bullets">' + "".join(f"<li>{i}</li>" for i in items) + "</ul>")

    # Quests and challenges
    rows = []
    for q in quests.get("quests", []):
        pre = q.get("prerequisites", {})
        gate = []
        if pre.get("min_level"):
            gate.append(f"level {pre['min_level']}")
        gate += [next((x.get("title", x["id"]) for x in quests.get("quests", []) if x["id"] == r), r)
                 for r in pre.get("quests", [])]
        obj = "; ".join(o.get("text", o.get("kind", "")) for o in q.get("objectives", []))
        rows.append([_esc(q.get("title", q["id"])), _esc(", ".join(gate)) or "-", _esc(obj)])
    out.append('<h3 id="sample-quests">Quests</h3>')
    out.append(_table(["Quest", "Opens after", "Objectives"], rows))
    ch = quests.get("challenges", [])
    if ch:
        out.append(_table(["Challenge", "Rules"], [[_esc(c.get("title", c["id"])), _esc(c.get("description", ""))]
                                                    for c in ch]))

    # Cards
    if card_list:
        by_rarity: dict[str, int] = {}
        for c in card_list:
            by_rarity[c.get("rarity", "common")] = by_rarity.get(c.get("rarity", "common"), 0) + 1
        out.append('<h3 id="sample-cards">Trading cards</h3>')
        out.append("<p>" + f"{len(card_list)} cards: " + ", ".join(
            f"{n} {r}" for r, n in sorted(by_rarity.items(), key=lambda kv: ["common", "uncommon", "rare", "legendary"].index(kv[0])
                                          if kv[0] in ["common", "uncommon", "rare", "legendary"] else 9))
                   + f"; {_count(len(cards.get('boosters', [])), 'booster')}, {_count(len(cards.get('dealers', [])), 'dealer')}, "
                   f"{_count(len(cards.get('rewards', [])), 'reward rule')}.</p>")
        out.append(_table(["Booster", "Cards a pack", "Price"],
                          [[_esc(b.get("name", b["id"])), str(b.get("cards_per_pack", "")),
                            f"{b['price']:,} gold" if b.get("price") else "not sold"]
                           for b in cards.get("boosters", [])]))

    # Cutscenes
    scenes = _pack_toml("cutscenes.toml").get("cutscenes", {})
    if scenes:
        out.append('<h3 id="sample-cutscenes">Cutscenes</h3>')
        out.append(_table(["Cutscene", "Plays on", "Steps"],
                          [[_esc(c.get("title", cid)), _esc(c.get("map", "any scene")),
                            str(len(c.get("steps", [])) + sum(len(t.get("steps", [])) for t in c.get("tracks", {}).values()))]
                           for cid, c in scenes.items()]))

    # Modes
    out.append('<h3 id="sample-modes">Game modes</h3>')
    out.append(_table(["Instance", "Mode"], [[_esc(m.get("name", m.get("id", ""))), label] for label, m in mode_rows]))

    # Maps
    rows = []
    for stem, m in maps:
        base = m.get("base", {}).get("scene", {}).get("name", "")
        size = m.get("size") or [max((len(r) for r in m.get("tiles", {}).get("rows", [])), default=0),
                                 len(m.get("tiles", {}).get("rows", []))]
        ways = []
        for e in m.get("entrances", []):
            req = e.get("requires", {})
            gate = f", level {req['min_level']}+" if req.get("min_level") else ""
            ways.append(f"from {_scene_display(e.get('scene', {}).get('name', ''))}{gate}")
        rows.append([_esc(m.get("name", stem)), f"{size[0]}&nbsp;x&nbsp;{size[1]}", _scene_display(base),
                     ", ".join(_count(len(m.get(k, [])), noun) for k, noun in
                               (("props", "prop"), ("npcs", "NPC"), ("triggers", "trigger"),
                                ("encounters", "encounter zone"))),
                     "; ".join(ways) or "Travel page"])
    out.append('<h3 id="sample-maps">Maps</h3>')
    out.append(_table(["Map", "Tiles", "Scenery from", "Contents", "Entrances"], rows))
    return "\n".join(out)


def build_disc_patching_table() -> str:
    """Render the mod -> technique-tier master table for the disc-patching
    write-up index from `mods.toml`, grouped by tier. Returns
    the HTML substituted for the `<!--DISC_PATCHING_TABLE-->` placeholder, or ""
    if the catalog is absent. A tier title links to its page only when that page
    is published (`published = true`), so the internal-link gate stays green
    while tier pages are still being written."""
    if not DISC_PATCHING_TOML.exists():
        return ""
    with DISC_PATCHING_TOML.open("rb") as f:
        data = tomllib.load(f)
    tiers = data.get("tier", [])
    variants = {v["id"]: v["title"] for v in data.get("variant", [])}
    by_tier: dict[str, list[dict]] = {}
    for m in data.get("mod", []):
        by_tier.setdefault(m["tier"], []).append(m)

    out = [
        '<div class="table-wrap">',
        '<table class="stack">',
        "<thead><tr>"
        "<th>Mod</th><th>Flag</th><th>Target</th>"
        "<th>Edit</th><th>Status</th>"
        "</tr></thead>",
        "<tbody>",
    ]
    for t in tiers:
        tid = t["id"]
        title = f'Tier {tid} - {_esc(t["title"])}'
        if t.get("published"):
            title = f'<a href="{t["page"]}">{title}</a>'
        out.append(
            f'<tr class="dp-tier"><th colspan="5"><strong>{title}</strong> '
            f'- {_esc(t.get("summary", ""))}</th></tr>'
        )
        for m in by_tier.get(tid, []):
            name = f'<strong>{_esc(m["name"])}</strong>'
            var = m.get("variant")
            if var:
                name += f' <span class="tag" title="{_esc(variants.get(var, var))}">{var}</span>'
            target = _esc(m.get("target", ""))
            notes = m.get("notes")
            if notes:
                # `more` is the mod's section id on the randomizer page.
                more = m.get("more")
                link = (
                    f' <a href="../../tooling/randomizer.html#{_esc(more)}">Full entry</a>'
                    if more else ""
                )
                target += f'<span class="dp-note">{_esc(notes)}{link}</span>'
            gap = ", shared gap" if m.get("gap") else ""
            status = m.get("status", "")
            status_cls = "tag-done" if status == "shipped" else "tag-planned"
            test = m.get("test")
            if test:
                target += f'<span class="dp-note">Test: <code>{_esc(test)}</code></span>'
            out.append(
                f"<tr><td>{name}</td>"
                f'<td><code>{_esc(m.get("flag", ""))}</code></td>'
                f"<td>{target}</td>"
                f'<td>{_esc(m.get("edit", ""))}{gap}</td>'
                f'<td class="col-status"><span class="tag {status_cls}">{status}</span></td></tr>'
            )
    out += ["</tbody>", "</table>", "</div>"]
    return "\n".join(out)


def build_arts_json() -> dict:
    arts_raw = _load_toml("arts.toml").get("arts", [])
    by_char: dict[str, dict[str, list[dict]]] = {
        c: {k: [] for k in ARTS_KINDS} for c in ARTS_CHARACTERS
    }
    for a in arts_raw:
        ch = a.get("character")
        kd = a.get("kind")
        if ch not in by_char or kd not in by_char[ch]:
            continue
        by_char[ch][kd].append({
            "name":            a.get("name"),
            "kind":            kd,
            "ap":              a.get("ap"),
            "command":         a.get("command", []),
            "directions":      a.get("directions", []),
            "action_constant": a.get("action_constant"),
        })
    return {
        "characters": [
            {
                "name":         ch,
                "arts_by_kind": by_char[ch],
                "total":        sum(len(v) for v in by_char[ch].values()),
            }
            for ch in ARTS_CHARACTERS
        ],
    }


# ---------------------------------------------------------------------------
# Search-index extraction
# ---------------------------------------------------------------------------

class _IndexParser(HTMLParser):
    """Extract: lede paragraph, h2/h3 headings, and surrounding text snippets.

    An h4 is indexed only when it carries an `id`: pages use h4 for
    third-level structure, and the ones worth landing on are the ones an
    author gave an anchor. An id-less h4 stays part of its h3's snippet.
    The TOC rail (layout.js `buildTocRail`) lists h2 and h3 only."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.lede: list[str] = []
        self.headings: list[dict] = []  # [{level, text, id, snippet}]
        self._current_heading: dict | None = None
        self._capture_into: list[str] | None = None
        self._lede_open = False
        self._h_open = False
        self._h_level = 0
        self._h_attrs: dict[str, str] = {}
        self._section_id: str | None = None
        self._snippet_buf: list[str] = []
        self._section_text_buf: list[str] = []
        self._in_code = False  # inside a <script> or <style>, whose text is no reader's

    def handle_starttag(self, tag, attrs):
        attrs_d = dict(attrs)
        if tag in ("script", "style"):
            self._in_code = True
        if tag == "p" and self._lede_open is False and "lede" in (attrs_d.get("class") or ""):
            self._lede_open = True
            self._capture_into = self.lede
        elif tag in ("h2", "h3") or (tag == "h4" and attrs_d.get("id")):
            # close any prior heading: store accumulated snippet
            if self._current_heading is not None:
                self._finish_heading()
            self._h_open = True
            self._h_level = int(tag[1])
            self._h_attrs = attrs_d
            self._capture_into = []
            self._snippet_buf = []
        elif tag == "section" and "doc-section" in (attrs_d.get("class") or ""):
            self._section_id = attrs_d.get("id")

    def handle_endtag(self, tag):
        if tag in ("script", "style"):
            self._in_code = False
        if tag == "p" and self._lede_open:
            self._lede_open = False
            self._capture_into = None
        elif tag in ("h2", "h3", "h4") and self._h_open and tag == f"h{self._h_level}":
            # A tooltip's "?" ends some headings of the tool pages.
            text = re.sub(r"\s+", " ", "".join(self._capture_into or "")).strip()
            text = re.split(r" \?", text)[0]
            self._h_open = False
            heading_id = self._h_attrs.get("id") or self._section_id or _slugify(text)
            self._current_heading = {
                "level": self._h_level,
                "text": text,
                "id": heading_id,
                "search": self._h_attrs.get("data-search") or "",
            }
            self._capture_into = None
            # subsequent text feeds into snippet
            self._snippet_buf = []
        elif tag == "section" and self._current_heading is not None:
            # finalize last heading on section close
            self._finish_heading()
            self._snippet_buf = []
            self._section_id = None

    def handle_data(self, data):
        if self._in_code:
            return
        if self._capture_into is not None:
            self._capture_into.append(data)
        elif self._current_heading is not None:
            self._snippet_buf.append(data)

    def _finish_heading(self) -> None:
        """Store the open heading with the start of its text as the snippet and
        every RAM address of the text for the address index."""
        text = re.sub(r"\s+", " ", " ".join(self._snippet_buf)).strip()
        self._current_heading["snippet"] = text[:200]
        self._current_heading["rest"] = text[200:]
        self._current_heading["addresses"] = _addresses(self._current_heading["text"] + " " + text)
        self.headings.append(self._current_heading)
        self._current_heading = None

    def close(self) -> None:
        if self._current_heading is not None:
            self._finish_heading()
        super().close()


_ADDRESS_RE = re.compile(r"(?<![0-9A-Za-z])(?:0x|(?:FUN|DAT|PTR|LAB|_DAT|_FUN)_)(80[0-9A-Fa-f]{6}|1[Ff]80[0-9A-Fa-f]{4})(?![0-9A-Za-z])")


def _addresses(text: str) -> list[str]:
    """The RAM addresses a text names, as eight lower-case hex digits: `FUN_801E295C`,
    `DAT_8007326c` and `0x801E295C` are all one form."""
    return sorted({a.lower() for a in _ADDRESS_RE.findall(text)})


_INDEX_WORD_RE = re.compile(r"[^\W\d_][\w.+-]*[^\W_]")


def _further_words(text: str, shown: str) -> str:
    """The words of `text` that `shown` does not have, each once. A player's page carries
    them in the index, so that a word past a section's first lines finds it."""
    seen = {w.lower() for w in _INDEX_WORD_RE.findall(shown)}
    out = []
    for w in (m.lower() for m in _INDEX_WORD_RE.findall(text)):
        if w not in seen and len(w) > 2:
            seen.add(w)
            out.append(w)
    return " ".join(out)


def _slugify(s: str) -> str:
    out = re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")
    return out or "section"


# Pages that were merged into another one: old address -> (the page that took the
# content, {old section id: "page#section" where that differs}). Each gets a small
# generated page that leads to the new place, so old links keep working. The page is
# not in the sidebar, the search index or the sitemap, and no page of the site links
# to it (`scripts/ci/check-site-links.py`).
REDIRECTS: dict[str, tuple[str, dict[str, str]]] = {
    "tooling/method-overview.html": ("tooling/porting-by-reimplementation.html", {
        "loop": "tooling/porting-by-reimplementation.html#at-a-glance",
        "disc": "tooling/porting-by-reimplementation.html#step-1",
        "disassembly": "tooling/porting-by-reimplementation.html#disassembly",
        "rule": "tooling/porting-by-reimplementation.html#rule",
        "port": "tooling/porting-by-reimplementation.html#port",
        "next": "tooling/porting-by-reimplementation.html#returns",
        "read-next": "tooling/porting-by-reimplementation.html#see-also",
        "recordings": "tooling/retail-oracle-method.html#capture",
        "difference": "tooling/retail-oracle-method.html#channels",
        "two-scores": "tooling/retail-oracle-method.html#two-scores",
        "baselines": "tooling/retail-oracle-method.html#ratchet",
        "device": "tooling/retail-oracle-method.html#device",
        "device-safety": "tooling/retail-oracle-method.html#device-safety",
        "device-limits": "tooling/retail-oracle-method.html#device-limits",
    }),
    "tooling/porting-by-reimplementation-mistakes.html": ("tooling/retail-oracle-method.html#traps", {
        "mistakes-tests": "tooling/retail-oracle-method.html#traps",
        "green-tests": "tooling/retail-oracle-method.html#green-tests",
        "could-have-failed": "tooling/retail-oracle-method.html#could-have-failed",
        "a-test-player-can-do-what-a-person-cannot": "tooling/retail-oracle-method.html#a-test-player-can-do-what-a-person-cannot",
        "mistakes-scores": "tooling/retail-oracle-method.html#identical",
        "still-cast": "tooling/retail-oracle-method.html#films",
        "tolerance": "tooling/retail-oracle-method.html#identical",
        "score-fall": "tooling/retail-oracle-method.html#score-fall",
        "mistakes-data": "tooling/retail-oracle-method.html#old-ram",
        "old-ram": "tooling/retail-oracle-method.html#old-ram",
        "no-static-caller": "tooling/retail-oracle-method.html#no-static-caller",
        "speedup": "tooling/retail-oracle-method.html#speedup",
    }),
}


def redirect_page(out_path: str, target: str, sections: dict[str, str]) -> str:
    """The page left at `out_path`. The script keeps the section of an old link; without
    scripts the refresh and the visible link lead to the default place."""
    here = posixpath.dirname(out_path)

    def rel(ref: str) -> str:
        path, _, frag = ref.partition("#")
        return posixpath.relpath(path, here or ".") + (f"#{frag}" if frag else "")

    default = rel(target)
    places = json.dumps({old: rel(new) for old, new in sections.items()}, indent=1)
    title = next(t for path, t, _key, _body in PAGES if path == target.partition("#")[0])
    spans = "".join(f'<li id="{old}"><a href="{rel(new)}">#{old}</a></li>' for old, new in sections.items())
    return f"""<!DOCTYPE html>
<html lang="en" data-redirect="{default}">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <meta name="robots" content="noindex">
  <link rel="canonical" href="{canonical_url(target.partition('#')[0])}">
  <title>Moved: {html.escape(title)} - {SITE_NAME}</title>
  <script>
    location.replace(({places})[decodeURIComponent(location.hash.slice(1))] || "{default}");
  </script>
  <noscript><meta http-equiv="refresh" content="0; url={default}"></noscript>
</head>
<body>
<p>This page is now part of <a href="{default}">{html.escape(title)}</a>.</p>
<ul>{spans}</ul>
</body>
</html>
"""


def nav_rows() -> dict[str, dict[str, str]]:
    """The sidebar's page rows out of layout.js's NAV, by page key: the row's text,
    its section's reader-facing title and label, and its `kind`. The search index
    names a page the way the sidebar does."""
    js = (ROOT / "js" / "layout.js").read_text(encoding="utf-8")
    start = js.index("const NAV = [")
    block = js[start:js.index("\n];", start)]
    rows: dict[str, dict[str, str]] = {}
    label = title = ""
    for line in block.splitlines():
        if m := re.search(r"^\s*label: '((?:[^'\\]|\\.)*)'", line):
            label = title = m.group(1)
        elif m := re.search(r"^\s*title: '((?:[^'\\]|\\.)*)'", line):
            title = m.group(1)
        elif m := re.search(r"text: '((?:[^'\\]|\\.)*)',\s+key: '([^']+)'", line):
            kind = re.search(r"kind: '(\w+)'", line)
            rows[m.group(2)] = {
                "text": m.group(1).replace("\\'", "'"),
                "section": title.replace("\\'", "'"),
                "label": label,
                "kind": kind.group(1) if kind else "",
            }
    return rows


# How a search result ranks among equals, by the page it is on (`site/js/main.js`):
# 1 for a page a player opens, 0 (left out) for a technical page, -0.5 for a
# companion page, -1 for one that holds single cases or lists of findings.
_SEARCH_PLAYER_SECTIONS = {"guides", "using the tools", "mods", "packs", "write-ups", "explore"}
_SEARCH_CASE_PAGES = {"reference/re-settled-threads", "reference/re-do-not-re-walk"}


def build_search_entries(out_path: str, title: str, body: str, nav: dict[str, str] | None, key: str = "") -> list[dict]:
    """A page's search entries: the page itself, then one per heading. `title` is the
    page's title and `nav` its sidebar row (`nav_rows`)."""
    parser = _IndexParser()
    parser.feed(body)
    parser.close()

    lede_text = re.sub(r"\s+", " ", "".join(parser.lede)).strip()
    page_name = nav["text"] if nav else title
    rank: float = 0
    if nav and nav["label"] in _SEARCH_PLAYER_SECTIONS:
        rank = 1
    elif key in _SEARCH_CASE_PAGES or (nav and nav["kind"] == "notes"):
        rank = -1
    elif nav and nav["kind"]:
        rank = -0.5
    extra = {"rank": rank} if rank else {}
    h1 = re.search(r"<h1[^>]*>(.*?)</h1>", body, re.S)
    alt = _plain_text(re.sub(r'<span class="status-badge.*?</span>', "", h1.group(1), flags=re.S)) if h1 else title
    if asked := re.search(r'<h1[^>]* data-search="([^"]*)"', body):
        alt = f"{alt}, {html.unescape(asked.group(1))}"

    # Page-root entry. The heading of the page is searched too when it is worded
    # differently from the sidebar.
    entries: list[dict] = [{
        "href": out_path,
        "title": page_name,
        "section": nav["section"] if nav else "",
        "snippet": lede_text[:240],
        **({"alt": alt} if alt and alt != page_name else {}),
        **extra,
    }]

    # Per-heading entries
    for h in parser.headings:
        if not h["text"]:
            continue
        snippet = h.get("snippet") or ""
        more = _further_words(h.get("rest", ""), f"{h['text']} {snippet}") if rank == 1 else ""
        entries.append({
            "href": out_path,
            "anchor": h["id"],
            "title": h["text"],
            "section": page_name,
            "snippet": snippet,
            **({"alt": h["search"]} if h["search"] else {}),
            **({"more": more} if more else {}),
            "addresses": h["addresses"],
            **extra,
        })

    return entries


def _plain_text(fragment: str) -> str:
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", fragment))).strip()


def write_gitignore(generated: list[str]) -> None:
    """Write site/.gitignore listing every artifact this run produced.

    Self-maintaining: the ignore list is exactly what _gen.py writes, so it
    can never drift from the real outputs. The .gitignore itself stays
    tracked (it's the manifest); the listed files do not.
    """
    header = [
        "# Generated by site/_gen.py - do NOT edit, do NOT commit the listed files.",
        "# These are build artifacts derived from _content/ + data/gamedata/.",
        "# Run `python3 site/_gen.py` for local file:// preview; CI regenerates",
        "# them on the GitHub Pages deploy. This manifest file is itself tracked.",
        "",
    ]
    # Anchor every entry to the site/ root with a leading slash. A bare path
    # like `index.html` would otherwise match that name anywhere in the tree -
    # including the source fragments under _content/ (e.g. the writeups index
    # pages), silently un-tracking them so CI checks out without their content.
    lines = header + [f"/{p}" for p in sorted(generated)] + [""]
    (ROOT / ".gitignore").write_text("\n".join(lines), encoding="utf-8", newline="\n")


# Example expansion packs the workbench offers, by directory under packs/.
EXAMPLE_PACKS = ("sample",)


def build_example_packs() -> list[str]:
    """Write site/packs/<id>.json for each example pack: every file of the
    pack tree, text as UTF-8 and anything else as base64, in path order."""
    out_paths: list[str] = []
    for pack_id in EXAMPLE_PACKS:
        src = REPO_ROOT / "packs" / pack_id
        if not src.is_dir():
            continue
        files = []
        for f in sorted(p for p in src.rglob("*") if p.is_file()):
            rel = f.relative_to(src).as_posix()
            data = f.read_bytes()
            try:
                files.append({"path": rel, "text": data.decode("utf-8")})
            except UnicodeDecodeError:
                files.append({"path": rel, "base64": base64.b64encode(data).decode("ascii")})
        out = ROOT / "packs" / f"{pack_id}.json"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps({"id": pack_id, "files": files}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        out_paths.append(f"packs/{pack_id}.json")
        print(f"  wrote packs/{pack_id}.json")
    return out_paths


def main() -> int:
    written = 0
    search_index: list[dict] = []
    # Every path this run writes under site/. Used to emit site/.gitignore
    # so the generated artifacts stay untracked (they're rebuilt by CI on
    # deploy and by `python3 site/_gen.py` for local preview).
    generated: list[str] = []

    nav = nav_rows()

    # Index the committed Markdown files once, so a bare `<code>...md</code>` in
    # any page links to the real file in the repo.
    md_paths, md_by_basename = _committed_md_index()

    # The disc-patching master table is rendered once from mods.toml and spliced
    # into whichever page carries the placeholder.
    disc_patching_table = build_disc_patching_table()
    progress_meter = build_progress_meter()
    differential_coverage = build_differential_coverage()
    image_port_status = build_image_port_status()
    site_pages = {p[0] for p in PAGES}

    for out_path, title, active, body_file in PAGES:
        depth = out_path.count("/")
        src = CONTENT / body_file
        if not src.exists():
            print(f"  skip {out_path:40s} (no content yet)")
            continue
        body = src.read_text(encoding="utf-8")

        extra_head = ""
        if body.startswith("<!--HEAD:"):
            end = body.find("-->")
            extra_head = body[len("<!--HEAD:"):end].strip()
            body = body[end + 3:].lstrip()

        # Register pages: rows, areas and write-ups render from docs/ here, so
        # the published page cannot drift from its source (site/_registers.py).
        body = _registers.expand(body, site_pages)
        body = expand_shared(body)
        body = autolink_md_refs(body, md_paths, md_by_basename)
        if "<!--DISC_PATCHING_TABLE-->" in body:
            body = body.replace("<!--DISC_PATCHING_TABLE-->", disc_patching_table)
        if "<!--PROGRESS_METER-->" in body:
            body = body.replace("<!--PROGRESS_METER-->", progress_meter)
        if "<!--DIFFERENTIAL_COVERAGE-->" in body:
            body = body.replace("<!--DIFFERENTIAL_COVERAGE-->", differential_coverage)
        if "<!--IMAGE_PORT_STATUS-->" in body:
            body = body.replace("<!--IMAGE_PORT_STATUS-->", image_port_status)
        if "<!--CLAIM_LIMITS-->" in body:
            body = body.replace("<!--CLAIM_LIMITS-->", _scores.claim_limits("../" * depth))
        if "<!--SCORE_DISTRIBUTION-->" in body:
            body = body.replace("<!--SCORE_DISTRIBUTION-->", _scores.score_distribution())
        if "<!--SAMPLE_PACK_CONTENTS-->" in body:
            body = body.replace("<!--SAMPLE_PACK_CONTENTS-->", build_sample_pack_contents())

        body = mark_unbreakable_code(body)
        body = autolink_glossary(body, out_path)

        # Build search index entries from body fragment (first entry carries
        # the page's lede paragraph, which doubles as the meta description).
        entries = build_search_entries(out_path, title, body, nav.get(active), active)
        search_index.extend(entries)

        lede = entries[0]["snippet"] if entries else ""
        description = DESCRIPTIONS.get(active) or _clip_description(lede) or DEFAULT_DESCRIPTION
        page_title, head_meta = seo_head(out_path, active, title, description)

        page = version_script_srcs(
            html_template(page_title, depth, active, body, extra_head, head_meta)
        )
        out = ROOT / out_path
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(page, encoding="utf-8")
        written += 1
        generated.append(out_path)
        print(f"  wrote {out_path}")

    for old_path, (target, sections) in REDIRECTS.items():
        (ROOT / old_path).write_text(redirect_page(old_path, target, sections), encoding="utf-8")
        generated.append(old_path)
        print(f"  wrote {old_path} (redirect)")

    # The expansion workbench's example pack: packs/<id>/ as one JSON
    # document the page loads like a picked folder. The packs are the
    # project's own content, not disc data.
    generated.extend(build_example_packs())

    # Write address-index.json: RAM address -> the search entries whose section names
    # it. The search box loads it only when a query looks like an address.
    by_address: dict[str, list[int]] = {}
    for i, entry in enumerate(search_index):
        for address in entry.pop("addresses", []):
            by_address.setdefault(address, []).append(i)
    (ROOT / "address-index.json").write_text(json.dumps(by_address, separators=(",", ":"), sort_keys=True), encoding="utf-8")
    generated.append("address-index.json")

    # Write search-index.json
    idx_path = ROOT / "search-index.json"
    idx_path.write_text(json.dumps(search_index, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    generated.append("search-index.json")

    # Write sitemap.xml over every generated page's canonical URL. GitHub
    # Pages serves it at <SITE_URL>/sitemap.xml; submit that URL in Google
    # Search Console (a project-site robots.txt is not at the domain root,
    # so crawlers only find the sitemap when it is submitted or the site
    # gains a custom domain).
    urls = [canonical_url(p) for p in generated if p.endswith(".html") and p not in REDIRECTS]
    sitemap = ['<?xml version="1.0" encoding="UTF-8"?>',
               '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    for u in urls:
        sitemap.append(f"  <url><loc>{html.escape(u)}</loc></url>")
    sitemap.append("</urlset>\n")
    (ROOT / "sitemap.xml").write_text("\n".join(sitemap), encoding="utf-8")
    generated.append("sitemap.xml")

    # robots.txt is only authoritative at a domain root, so on the project
    # subpath it is inert for crawlers - kept anyway so the site is ready if
    # it ever moves to a custom domain, and as a human-readable pointer.
    (ROOT / "robots.txt").write_text(
        "User-agent: *\n"
        "Allow: /\n"
        f"Sitemap: {SITE_URL}/sitemap.xml\n",
        encoding="utf-8",
    )
    generated.append("robots.txt")

    # 404.html - GitHub Pages serves this for any missing path, at any depth,
    # so every asset reference must be absolute. noindex keeps it out of
    # search results. It also carries no layout.js chrome (whose hrefs are
    # relative, hence depth-dependent), so `.app` has to opt out of the icon
    # rail's left offset - `no-chrome` does that.
    (ROOT / "404.html").write_text(f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <meta name="robots" content="noindex">
  <title>Page not found - {SITE_NAME}</title>
  <link rel="icon" href="{SITE_URL}/img/favicon.svg" type="image/svg+xml">
  <script>{THEME_BOOT_JS}</script>
  {FONT_LINKS}
  <link rel="stylesheet" href="{SITE_URL}/css/styles.css">
</head>
<body>
<div class="app no-chrome">
<main class="content" id="content">
<header class="page-header">
  <div class="breadcrumb">404</div>
  <h1>Page not found</h1>
  <p class="lede">That page doesn't exist (or moved). Head back to the
  <a href="{SITE_URL}/">project home</a>, or try the
  <a href="{SITE_URL}/viewer.html">asset viewer</a> /
  <a href="{SITE_URL}/play.html">playable port</a>.</p>
</header>
</main>
</div>
</body>
</html>
""", encoding="utf-8")
    generated.append("404.html")

    # Write scenes.json (CDNAME -> category map for the asset viewer's
    # Scene filter).
    scenes_payload = build_scenes_json()
    (ROOT / "scenes.json").write_text(
        json.dumps(scenes_payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    generated.append("scenes.json")

    # Write shops.json + world.json + minigames.json (gamedata join for the
    # interactive shops / world / minigames pages).
    shops_payload, world_payload, minigames_payload = build_gamedata_json()
    (ROOT / "shops.json").write_text(
        json.dumps(shops_payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    (ROOT / "world.json").write_text(
        json.dumps(world_payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    (ROOT / "minigames.json").write_text(
        json.dumps(minigames_payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    generated += ["shops.json", "world.json", "minigames.json"]

    arts_payload = build_arts_json()
    (ROOT / "arts.json").write_text(
        json.dumps(arts_payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    generated.append("arts.json")

    # Emit site/.gitignore so the generated artifacts above stay untracked.
    # They're rebuilt by CI on deploy (`python3 site/_gen.py`) and locally
    # for file:// preview, so committing them would only duplicate content
    # that already lives in _content/ + the gamedata TOMLs. This file is
    # itself tracked - it's the manifest of what _gen.py produces.
    write_gitignore(generated)

    print(f"\n{written} pages written, {len(search_index)} search entries")
    print(f"  scenes.json:    {len(scenes_payload)} CDNAME blocks")
    print(f"  shops.json:     {len(shops_payload['towns'])} towns")
    print(f"  world.json:     {len(world_payload['locations'])} locations")
    print(f"  minigames.json: {len(minigames_payload['muscle_dome'])} courses, "
          f"{sum(len(s['prizes']) for s in minigames_payload['slot_machines'])} slot prizes, "
          f"{len(minigames_payload['baka_fighter']['rounds'])} baka rounds, "
          f"{len(minigames_payload['sol_tower']['floors'])} sol-tower floors")
    print(f"  arts.json:      {sum(c['total'] for c in arts_payload['characters'])} arts across "
          f"{len(arts_payload['characters'])} characters")

    # Internal-link gate over the freshly generated pages: a broken relative
    # href/src or a dangling #anchor fails the build (and the deploy that
    # reruns this script). See scripts/ci/check-site-links.py.
    import subprocess
    link_check = subprocess.run(
        [sys.executable, str(REPO_ROOT / "scripts" / "ci" / "check-site-links.py")],
    )
    if link_check.returncode != 0:
        print("[_gen] broken internal links above -- fix the _content fragment hrefs",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
