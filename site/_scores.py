"""Generated score tables for the site, read from the committed baselines.

Two placeholders expand from here (see `site/_gen.py`):

* `<!--CLAIM_LIMITS-->` - the "what each headline number shows" table, on the
  landing page and the verification ladder. Every figure in it is read from the
  same files the landing tiles read, so no page carries a hand-typed copy.
* `<!--SCORE_DISTRIBUTION-->` - the spread of the retail-compare stills and the
  film scores, worst first, on `tooling/score-distribution.html`.

The inputs are committed build inputs and need no disc:
`scripts/ci/retail-compare-baseline.json`, `scripts/ci/film-strict-baseline.json`,
`scripts/ci/film-image-table.tsv`, `scripts/ci/battle-end-baseline.json`,
`scripts/replays/full_game_baseline.toml` and `scripts/ci/progress-metrics.json`.

`python3 site/_scores.py` prints the distribution as Markdown, for a reader of
`docs/tooling/score-distribution.md` without the built site.
"""

from __future__ import annotations

import csv
import html
import json
import statistics
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CI = REPO / "scripts" / "ci"
DOCS_BLOB = "https://github.com/AndrewAltimit/legend-of-legaia-re/blob/main/docs/"

# Score bands for the histograms, as (label, lower bound inclusive). A band
# runs up to the previous band's bound; 1.0 alone is "identical".
BANDS = [
    ("100% (identical)", 1.0),
    ("99.9% to 100%", 0.999),
    ("99% to 99.9%", 0.99),
    ("95% to 99%", 0.95),
    ("90% to 95%", 0.90),
    ("below 90%", -1.0),
]
WORST_N = 20


def _json(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def _toml(path: Path) -> dict:
    try:
        with path.open("rb") as fh:
            return tomllib.load(fh)
    except (OSError, tomllib.TOMLDecodeError):
        return {}


# ---------------------------------------------------------------------------
# Sources
# ---------------------------------------------------------------------------

def ladder() -> dict:
    """Milestones, the continuous run, its seed set and the default run's
    shortcut tally (`[shortcuts.walked.default]`, asserted `<=`)."""
    lb = _toml(REPO / "scripts" / "replays" / "full_game_baseline.toml")
    n = len(lb.get("segments", {}))
    shortcuts = lb.get("shortcuts", {}).get("walked", {}).get("default", {})
    cats = {k: int(v) for k, v in shortcuts.items() if isinstance(v, int) and v}
    seeds = lb.get("continuous_seeds", {})
    walked = lb.get("shortcuts", {}).get("walked", {})
    every_row_zero = bool(walked) and all(
        not any(isinstance(v, int) and v for v in row.values()) for row in walked.values()
    )
    return {
        "milestones": n,
        "reached": lb.get("continuous", {}).get("reached"),
        "seeds": len(seeds),
        "seeds_full": sum(1 for v in seeds.values() if v == n),
        "shortcuts": sum(cats.values()),
        "shortcut_cats": cats,
        # Every stream's row (default and each seed) holds no shortcut use.
        "pad_only": every_row_zero,
    }


def stills() -> list[tuple[str, str, float, float | None]]:
    """(state, class, exact, image) for every retail-disc state with a scored
    frame. `pixels` holds `exact`; the patched-disc states are left out."""
    d = _json(CI / "retail-compare-baseline.json")
    states, pixels, classes = d.get("states", {}), d.get("pixels", {}), d.get("classes", {})
    out = []
    for k, v in pixels.items():
        if k in states and isinstance(v, (int, float)):
            img = states[k].get("image")
            out.append((k, str(classes.get(k, "")), float(v),
                        float(img) if isinstance(img, (int, float)) else None))
    return out


def strict_films() -> list[tuple[str, float, int, int]]:
    """(film, exact, identical frames, pairs) from the strict film baseline."""
    d = _json(CI / "film-strict-baseline.json")
    return [(k, float(v["exact"]), int(v.get("identical", 0)), int(v.get("pairs", 0)))
            for k, v in d.items() if isinstance(v, dict) and "exact" in v]


def image_table() -> list[dict]:
    """Rows of `film-image-table.tsv`: set, film, image, min, pairs."""
    try:
        with (CI / "film-image-table.tsv").open(encoding="utf-8") as fh:
            rows = list(csv.DictReader(fh, delimiter="\t"))
    except OSError:
        return []
    out = []
    for r in rows:
        try:
            out.append({"set": r["set"], "film": r["film"], "image": float(r["image"]),
                        "min": float(r["min"]), "pairs": int(r["pairs"])})
        except (KeyError, ValueError):
            continue
    return out


def battle_end() -> list[tuple[str, float]]:
    d = _json(CI / "battle-end-baseline.json").get("films", {})
    return [(k, float(v["image"])) for k, v in d.items()
            if isinstance(v, dict) and isinstance(v.get("image"), (int, float))]


def accounted() -> float | None:
    """Share of the functions placed in the game images (not the developer and
    unused ones) that are ported, native or without behaviour, from
    `scripts/ci/image-port-status.json`."""
    imgs = [r for r in _json(CI / "image-port-status.json").get("images", [])
            if r.get("kind", "game") == "game"]
    total = sum(int(r.get("functions", 0)) for r in imgs)
    done = sum(int(r.get("ported", 0)) + int(r.get("native", 0)) + int(r.get("no_behaviour", 0))
               for r in imgs)
    return 100.0 * done / total if total else None


def tracks() -> dict:
    d = _json(CI / "progress-metrics.json")
    out = {t.get("key"): t for t in d.get("tracks", [])}
    for t in d.get("verification", []):
        out[t.get("key")] = t
    return out


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

def band_counts(values: list[float]) -> list[tuple[str, int]]:
    counts = [0] * len(BANDS)
    for v in values:
        for i, (_, lo) in enumerate(BANDS):
            if v >= lo:
                counts[i] += 1
                break
    return [(BANDS[i][0], counts[i]) for i in range(len(BANDS))]


def summary(values: list[float]) -> dict:
    s = sorted(values)
    n = len(s)
    return {
        "n": n,
        "mean": statistics.fmean(s) if s else 0.0,
        "median": statistics.median(s) if s else 0.0,
        "p10": s[max(0, int(0.1 * n) - 1)] if s else 0.0,
        "min": s[0] if s else 0.0,
        "identical": sum(1 for v in s if v >= 1.0),
    }


def pct(v: float, digits: int = 2) -> str:
    return f"{100.0 * v:.{digits}f}%"


# ---------------------------------------------------------------------------
# HTML
# ---------------------------------------------------------------------------

def _hist_html(values: list[float], caption: str) -> str:
    rows = band_counts(values)
    peak = max((c for _, c in rows), default=0) or 1
    total = len(values) or 1
    body = []
    for label, c in rows:
        w = 100.0 * c / peak
        body.append(
            f'<tr><td>{html.escape(label)}</td><td class="num">{c}</td>'
            f'<td class="num">{100.0 * c / total:.1f}%</td>'
            f'<td class="sd-bar-cell">'
            + (f'<span class="sd-bar" style="width:{w:.1f}%" title="{c} of {len(values)}"></span>'
               if c else "")
            + '</td></tr>'
        )
    return (
        '<div class="table-wrap"><table class="compact sd sd-hist">'
        f'<caption>{html.escape(caption)}</caption>'
        '<thead><tr><th>Score band</th><th>Count</th><th>Share</th>'
        '<th aria-label="Bar"></th></tr></thead>'
        f'<tbody>{"".join(body)}</tbody></table></div>'
    )


def _summary_html(values: list[float]) -> str:
    s = summary(values)
    return (
        f'<p>{s["n"]} scored. Mean <strong>{pct(s["mean"])}</strong>, median '
        f'<strong>{pct(s["median"])}</strong>, tenth percentile {pct(s["p10"])}, lowest '
        f'{pct(s["min"])}; {s["identical"]} identical outright.</p>'
    )


def _class_table(rows: list[tuple[str, str, float, float | None]]) -> str:
    by: dict[str, list[float]] = {}
    for _, c, e, _ in rows:
        by.setdefault(c or "other", []).append(e)
    body = []
    for c, vals in sorted(by.items(), key=lambda kv: -len(kv[1])):
        s = summary(vals)
        body.append(
            f'<tr><td><code>{html.escape(c)}</code></td><td class="num">{s["n"]}</td>'
            f'<td class="num">{pct(s["mean"])}</td><td class="num">{pct(s["median"])}</td>'
            f'<td class="num">{pct(s["min"])}</td><td class="num">{s["identical"]}</td></tr>'
        )
    return (
        '<div class="table-wrap"><table class="compact sd">'
        '<thead><tr><th>Class</th><th>States</th><th>Mean</th><th>Median</th>'
        '<th>Lowest</th><th>Identical</th></tr></thead>'
        f'<tbody>{"".join(body)}</tbody></table></div>'
    )


def claim_limits(prefix: str = "") -> str:
    """The "what each headline number shows" table. `prefix` is the relative
    path from the page to the site root ("" on the landing page, "../" one
    level down)."""
    t = tracks()
    lad = ladder()
    st = stills()
    rows = []
    n, reached = lad["milestones"], lad["reached"]
    if n and isinstance(reached, int):
        cats = ", ".join(f"{k} {v}" for k, v in sorted(lad["shortcut_cats"].items()))
        rows.append((
            f"{reached} of {n} story milestones in one run",
            f"An automated player (the test code that presses the buttons) plays one New Game "
            f"to the credits on pad input, and {lad['seeds_full']} of {lad['seeds']} other "
            f"random-number seeds do the same. "
            + (
                "Every one of those runs is played on the pad alone: the baseline allows "
                "no shortcut use (placing or turning the player directly) on any of them, "
                "so a run that needs one fails. A run may reload its own save after a "
                "lost fight."
                if lad["pad_only"]
                else f"Where it finds no pad route to a prop, it places or turns the player "
                f"directly and puts the player back afterwards: the default run's baseline "
                f"allows {lad['shortcuts']} such shortcut uses ({cats})."
            ),
            "That the run matches retail, or that optional content and free play off the "
            "route work. The test compares nothing with retail.",
            f'{DOCS_BLOB}tooling/full-game-ladder/shortcuts.md',
        ))
    if st:
        s = summary([e for _, _, e, _ in st])
        rows.append((
            f"{pct(s['mean'], 1)} of pixels identical to retail's",
            f"The mean over {s['n']} still frames, each drawn in PSX mode at 320x240 from a "
            f"retail save state, with {s['identical']} identical outright (median "
            f"{pct(s['median'])}). Before the frame is drawn, the comparison copies values "
            f"the save cannot replay from the capture: camera, animation, effect and palette "
            f"phases among them.",
            "How the port looks in free play, where nothing is copied from retail, or over "
            "time. It measures the renderer and the game state at the captured instant.",
            f"{prefix}tooling/score-distribution.html",
        ))
    if "decompilation" in t:
        rows.append((
            f"{float(t['decompilation'].get('pct', 0)):.0f}% of the executable's code traced",
            "Every code byte of the main executable sits inside a function dumped from "
            "Ghidra. Overlay code is measured per image on the port status cards.",
            "That each function is understood or correctly ported.",
            f"{prefix}tooling/disc-coverage.html",
        ))
    if "formats" in t:
        rows.append((
            f"{float(t['formats'].get('pct', 0)):.0f}% of disc bytes classified",
            "Every byte of the archive's content belongs to a container whose format is "
            "documented (dev filler excluded).",
            "That every field of every format is decoded or its meaning known; it is format "
            "recognition, an upper bound.",
            f"{prefix}tooling/disc-coverage.html",
        ))
    acc = accounted()
    if acc is not None:
        rows.append((
            f"{acc:.0f}% of functions accounted for",
            "Every function the dump corpus places in a game image is ported to Rust, "
            "covered natively by the engine, or has no retail behaviour to carry.",
            "That a ported function computes what retail does, or that it is called at the "
            "same time and with the same inputs.",
            f"{prefix}tooling/disc-coverage.html#per-image-port-status",
        ))
    d = t.get("differential")
    if d:
        rows.append((
            f"{float(d.get('pct', 0)):.0f}% differential coverage",
            f"Each of the {d.get('ported')} addresses a <code>// PORT:</code> tag names is run "
            f"off the disc in an interpreter beside its Rust function by at least one of "
            f"{d.get('tests')} tests, on generated inputs, and the memory both write must match.",
            "That every branch is exercised or its result compared (branch coverage and "
            "checked arms are separate, lower figures), or that the engine calls the "
            "function at the right moment.",
            f"{prefix}tooling/retail-kernel-differential.html#branch-coverage",
        ))
    if not rows:
        return ""
    body = "".join(
        f'<tr><td><a href="{html.escape(href)}">{claim}</a></td><td>{shows}</td>'
        f'<td>{not_}</td></tr>'
        for claim, shows, not_, href in rows
    )
    return (
        '<div class="table-wrap"><table class="compact sd claim-limits">'
        '<thead><tr><th>Number</th><th>What it shows</th><th>What it does not show</th></tr>'
        f'</thead><tbody>{body}</tbody></table></div>'
        '<p class="hint">None of these establishes that the port behaves as retail does. '
        'Each checks one property over a defined set; the '
        f'<a href="{prefix}tooling/verification-ladder.html">verification ladder</a> lists the '
        'checks and the limits of each.</p>'
    )


def _worst_stills(rows) -> str:
    worst = sorted(rows, key=lambda r: r[2])[:WORST_N]
    body = "".join(
        f'<tr><td><code>{html.escape(k)}</code></td><td><code>{html.escape(c)}</code></td>'
        f'<td class="num">{pct(e)}</td>'
        f'<td class="num">{"-" if i is None else f"{i:.3f}"}</td></tr>'
        for k, c, e, i in worst
    )
    return (
        '<div class="table-wrap"><table class="compact sd">'
        f'<caption>The {len(worst)} lowest-scoring stills</caption>'
        '<thead><tr><th>State</th><th>Class</th><th>Identical pixels</th>'
        '<th>Block score</th></tr></thead>'
        f'<tbody>{body}</tbody></table></div>'
    )


def score_distribution() -> str:
    out: list[str] = []
    st = stills()
    if st:
        ex = [e for _, _, e, _ in st]
        out += [
            '<section class="doc-section" id="stills">',
            "<h2>Retail-compare stills</h2>",
            "<p>One frame per retail save state, drawn in PSX mode on the native 320x240 "
            "target and compared pixel by pixel with the frame retail had on screen "
            '(<a href="retail-compare.html">retail comparison corpus</a>). The score is the '
            "share of identical pixels; only 100% is a match. Each state is set up from the "
            "save, with values the save cannot replay copied from the capture "
            '(<a href="' + DOCS_BLOB + 'tooling/retail-compare/seeding-timing.md#list-of-seats">'
            "the list of copied values</a>), so the score measures the renderer and game "
            "state at that instant, not free play.</p>",
            _summary_html(ex),
            _hist_html(ex, "Stills by share of identical pixels"),
            "<h3 id=\"stills-by-class\">By class of state</h3>",
            _class_table(st),
            "<h3 id=\"stills-worst\">Lowest-scoring stills</h3>",
            "<p>The block score counts 8x8 blocks whose mean colour is within a tolerance of "
            "retail's; it flags visible faults and stays high when the difference is "
            "scattered single pixels. The <a href=\"pixel-reasons.html\">register of pixel "
            "reasons</a> explains the measured causes.</p>",
            _worst_stills(st),
            "</section>",
        ]
    sf = strict_films()
    if sf:
        ex = [e for _, e, _, _ in sf]
        worst = sorted(sf, key=lambda r: r[1])[:10]
        body = "".join(
            f'<tr><td><code>{html.escape(f)}</code></td><td class="num">{pct(e)}</td>'
            f'<td class="num">{i} of {p}</td></tr>' for f, e, i, p in worst
        )
        out += [
            '<section class="doc-section" id="strict-films">',
            "<h2>Strict films</h2>",
            "<p>A film records one spell, summon or monster attack in an emulator and in the "
            "port and pairs the frames (<a href=\"cast-sequence-oracle.html\">cast-sequence "
            "oracle</a>). The strict set runs every film with retail's frame lengths and "
            "retail's random-number word at the start of every pass, so it isolates drawing "
            "from timing. The score is the share of identical pixels over all paired frames.</p>",
            _summary_html(ex),
            _hist_html(ex, "Strict films by share of identical pixels"),
            '<div class="table-wrap"><table class="compact sd">'
            "<caption>The 10 lowest-scoring strict films</caption>"
            "<thead><tr><th>Film</th><th>Identical pixels</th><th>Identical frames</th></tr>"
            f"</thead><tbody>{body}</tbody></table></div>",
            "</section>",
        ]
    it = image_table()
    if it:
        sets: dict[str, list[dict]] = {}
        for r in it:
            sets.setdefault(r["set"], []).append(r)
        set_rows = "".join(
            f'<tr><td><code>{html.escape(s)}</code></td><td class="num">{len(rs)}</td>'
            f'<td class="num">{statistics.fmean(r["image"] for r in rs):.4f}</td>'
            f'<td class="num">{statistics.median(r["image"] for r in rs):.4f}</td>'
            f'<td class="num">{min(r["image"] for r in rs):.4f}</td></tr>'
            for s, rs in sorted(sets.items())
        )
        worst = sorted(it, key=lambda r: r["image"])[:WORST_N]
        body = "".join(
            f'<tr><td><code>{html.escape(r["film"])}</code></td><td><code>{html.escape(r["set"])}'
            f'</code></td><td class="num">{r["image"]:.4f}</td><td class="num">{r["min"]:.4f}</td>'
            f'<td class="num">{r["pairs"]}</td></tr>' for r in worst
        )
        out += [
            '<section class="doc-section" id="film-images">',
            "<h2>Film block scores</h2>",
            "<p>The image table holds the last measured block score of every film in the "
            "four cast sets, run on the engine's own frame timing. The block score is "
            "reported, not ratcheted, because two retail recordings of one cast already "
            "differ a little; each row is one measurement on the build and recording it was "
            "taken with (<a href=\"cast-sequence-oracle.html\">the image table</a>).</p>",
            '<div class="table-wrap"><table class="compact sd">'
            "<thead><tr><th>Set</th><th>Films</th><th>Mean</th><th>Median</th><th>Lowest</th>"
            f"</tr></thead><tbody>{set_rows}</tbody></table></div>",
            _hist_html([r["image"] for r in it], "Films by block score"),
            '<div class="table-wrap"><table class="compact sd">'
            f"<caption>The {len(worst)} lowest-scoring films</caption>"
            "<thead><tr><th>Film</th><th>Set</th><th>Block score</th><th>Lowest pair</th>"
            f"<th>Pairs</th></tr></thead><tbody>{body}</tbody></table></div>",
            "</section>",
        ]
    be = battle_end()
    if be:
        body = "".join(
            f'<tr><td><code>{html.escape(f)}</code></td><td class="num">{v:.4f}</td></tr>'
            for f, v in sorted(be, key=lambda r: r[1])
        )
        out += [
            '<section class="doc-section" id="battle-end">',
            "<h2>Battle-end films</h2>",
            "<p>The end of a battle (results, level-up, the fade back to the field) as a "
            "film, scored with the same block score; the set's sound cues and state "
            "lengths have their own baseline.</p>",
            '<div class="table-wrap"><table class="compact sd">'
            "<thead><tr><th>Film</th><th>Block score</th></tr></thead>"
            f"<tbody>{body}</tbody></table></div>",
            "</section>",
        ]
    return "\n".join(out)


# ---------------------------------------------------------------------------
# Markdown (for the docs page's readers)
# ---------------------------------------------------------------------------

def markdown() -> str:
    lines = ["# Score distribution (generated from the committed baselines)", ""]
    st = stills()
    if st:
        s = summary([e for _, _, e, _ in st])
        lines += ["## Retail-compare stills", "",
                  f"{s['n']} scored; mean {pct(s['mean'])}, median {pct(s['median'])}, "
                  f"tenth percentile {pct(s['p10'])}, lowest {pct(s['min'])}, "
                  f"{s['identical']} identical.", "", "| Band | Count |", "|---|---|"]
        lines += [f"| {b} | {c} |" for b, c in band_counts([e for _, _, e, _ in st])]
        lines += ["", "| State | Class | Identical pixels | Block score |", "|---|---|---|---|"]
        lines += [f"| `{k}` | `{c}` | {pct(e)} | {'-' if i is None else f'{i:.3f}'} |"
                  for k, c, e, i in sorted(st, key=lambda r: r[2])[:WORST_N]]
    sf = strict_films()
    if sf:
        s = summary([e for _, e, _, _ in sf])
        lines += ["", "## Strict films", "",
                  f"{s['n']} films; mean {pct(s['mean'])}, median {pct(s['median'])}, "
                  f"lowest {pct(s['min'])}.", "", "| Film | Identical pixels |", "|---|---|"]
        lines += [f"| `{f}` | {pct(e)} |" for f, e, _, _ in sorted(sf, key=lambda r: r[1])[:10]]
    it = image_table()
    if it:
        lines += ["", "## Film block scores", "", "| Film | Set | Block score |", "|---|---|---|"]
        lines += [f"| `{r['film']}` | `{r['set']}` | {r['image']:.4f} |"
                  for r in sorted(it, key=lambda r: r["image"])[:WORST_N]]
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    sys.stdout.write(markdown())
