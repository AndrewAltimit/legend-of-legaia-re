#!/usr/bin/env python3
"""The cost model's own frame-step agreement, on retail's trajectory.

    scripts/ci/film-step-model.py captures/films-rs/arts captures/films-rs/strike captures/films-rs/enemy
    scripts/ci/film-step-model.py captures/films-rs/enemy --edges     # each disagreeing pass, by its knife edge
    scripts/ci/film-step-model.py captures/films/enemy --plain        # per-frame agreement of a plain run

Each argument is a directory of `--retail-steps` films (`cast-sequence.py --retail-steps`):
the engine runs every pass on the recording's own step, and still prices each pass on its
census under both pricings (`meta.csv`: `p_leaf`, `p_derived`, and the raw push and what
priced it, `p_raw` / `p_kind`). On that one trajectory the step law (`FUN_80016B6C`'s
sixteen-entry ring, the raw-`0x2D0` rule) is replayed over the engine's prices and scored
against the step retail ran each pass at. Only census-priced passes take the engine's price;
a pass a clip's polls load, an arm table or a state table prices, and a frame retail's ring
clamped (an entry of `0x2BC`; one of `701..0x2CF` is raw and is scored), keep retail's own
entry, so what is left is the census pricing's error alone. `grounded` is the grounded
table's price (`p_grounded`) put in the same way.

A push row (where `meta.csv`'s `pushes` changes) holds the push of the pass that opened on
the push row before it: the scene host closes a pass at the head of the next tick. The step on
the push row (`cam.csv`) is the next pass's, the one the push decided; a pass's own step is the
one on the row it opened on. Engine pass `arm + i` runs track frame `i`'s step and leaves its
state; `arm` is where both keys meet. Retail frame `k`'s cost is the ring entry on frame
`k + 1`'s first row.

`retail_ring` is the same law replayed over retail's own entries: the ceiling the pairing
allows. `--edges` lists every disagreeing pass whose retail ring reproduces retail's step,
with how far retail's deciding entry stood from the edge between the two steps: a pass
within a few hblanks of the edge is a knife edge (two PCSX-Redux recordings of one film
differ by about one hblank a frame). `--plain` pairs a plain run's passes with retail's
frames by action-state key and ordinal, a retail frame keyed on its last row (the state its
own pass left, as an engine pass is keyed), and reports the share of frames on retail's step.
Report-only. See `docs/tooling/cast-sequence-oracle.md` (the step agreement table).
"""

import argparse
import collections
import csv
import re
import sys
from pathlib import Path

T2, T3, T4 = 0xF1, 0x1FF, 0x2D1
CLAMP = 0x2BC
BANDS = (0x34, 0x35, 0x36, 0x70)
# p_kind bits that mean the census did not price the push: loaded, state table, arm table, no census.
NOT_CENSUS = 1 | 2 | 4 | 64


def band(st: int) -> str:
    if st in (0x50, 0x51, 0x52, 0x5A, 0x65):
        return "done"
    if st in (0x1E, 0x1F, 0x20):
        return f"strike {st:02x}"
    if 0x33 <= st <= 0x38:
        return "summon"
    if st == 0x70:
        return "capture 70"
    if st == 0x71:
        return "finalize 71"
    if 0x28 <= st <= 0x2E:
        return f"cast {st:02x}"
    if 0x3C <= st <= 0x40:
        return "heal"
    if st < 0x1E:
        return "open"
    return f"other {st:02x}"


def law(entries, raw):
    longest = raw if raw >= 0x2D0 else max(entries)
    return 1 if longest < T2 else 2 if longest < T3 else 3 if longest < T4 else 4


class Ring:
    def __init__(self, entries, cursor):
        self.e, self.c = list(entries), cursor & 0xF

    def push(self, raw):
        self.e[self.c] = raw if raw < 0x2D0 else CLAMP
        self.c = (self.c + 1) & 0xF
        return law(self.e, raw)


def retail_frames(film: Path):
    rows = list(csv.DictReader(open(film / "retail/meta.csv")))
    frames = []
    for r in rows:
        if frames and frames[-1][0]["frame"] == r["frame"]:
            frames[-1][1] = r
        else:
            frames.append([r, r])
    out = []
    for i, (f, last) in enumerate(frames):
        nxt = frames[i + 1][0] if i + 1 < len(frames) else None
        try:
            cost = int(nxt["cost"]) if nxt else -1
        except (TypeError, ValueError):
            cost = -1
        # `st` / `ph` are the first row's, sampled at the vblank the frame opens on, before its
        # SM runs: the key the step track is written in. `post_st` / `post_ph` are the last
        # row's, after it, the state the frame's own pass left.
        out.append(dict(st=int(f["st7"]), ph=int(f["phase"]), post_st=int(last["st7"]), post_ph=int(last["phase"]),
                        step=max(1, int(last["step"])), cost=cost,
                        span=int(nxt["vsync"]) - int(f["vsync"]) if nxt else -1))
    return out


def engine_passes(film: Path):
    """One entry a priced pass: the state it left, the step it ran, its prices.

    The push row closes the pass that opened on the push row before it, so the step at the
    push row (`cam.csv`) is already the next pass's: the pass's own step is the one on the
    row it opened on. `next_step` keeps the push row's, the step the push decided, which is
    what a plain run's keyed pairing compares."""
    cam = {r["tick"]: int(r["step"]) for r in csv.DictReader(open(film / "engine/cam.csv"))}
    out, prev, last, opened = [], None, None, None
    for r in csv.DictReader(open(film / "engine/meta.csv")):
        if r["pushes"] != prev:
            prev = r["pushes"]
            if r["pushes"] not in ("-1", ""):
                o = last or r
                raw = int(r.get("p_raw") or -1)
                out.append(dict(st=int(o["st7"]), ph=int(o["phase"]),
                                step=cam.get(opened, 0) if opened is not None else 0,
                                next_step=cam.get(r["tick"], 0),
                                leaf=int(r["p_leaf"]), der=int(r["p_derived"]),
                                grd=int(r.get("p_grounded") or -1),
                                raw=raw if raw >= 0 else int(r["cost"]), kind=int(r.get("p_kind") or 0),
                                extra=int(r["d_extra"])))
                opened = r["tick"]
        last = r
    return out


def seed_ring(film: Path):
    m = re.search(r"LEGAIA_FILM_COST_RING='?([0-9,]+);(\d+)", (film / "engine-cmd.txt").read_text())
    return ([int(x) for x in m.group(1).split(",")], int(m.group(2))) if m else None


def priced(e, which):
    """The raw cost the pass pushed under `which`: p_raw is the default's; the derived
    pricing and the grounded table swap their census work in where the census priced the
    push (each holds the pass's `"ME"` decode and its interrupts already)."""
    alt = {"der": e["der"], "grd": e["grd"]}.get(which, -1)
    if which == "leaf" or e["kind"] & NOT_CENSUS or alt <= 0:
        return e["raw"]
    me = round(e["extra"] / 1162 * 1024 / 2152) if e["kind"] & 16 else 0
    return max(0, e["raw"] - e["leaf"] - me + alt)


def rs_rows(film: Path):
    track = film / "retail-steps.txt"
    if not track.exists():
        return []
    # A row is `state phase step`, then optional `key=value` words (`late=n`) the model skips.
    lines = [tuple(int(w) for w in x.split() if "=" not in w)
             for x in track.read_text().splitlines() if x.strip()]
    rf, E = retail_frames(film), engine_passes(film)
    for off in range(3):
        seq = rf[off:off + len(lines)]
        if len(seq) == len(lines) and all((r["st"], r["step"]) == (t[0], t[2]) for r, t in zip(seq, lines)):
            rf = seq
            break
    # A pass pairs with the frame that drew what it drew: its own step and the state its own
    # pass left (a retail frame's last row). Matched on the step alone, a run of equal steps
    # left the offset free, and the pass before's price stood against each frame's cost (the
    # camera pose the pair drew agreed on `.44` of pairs, against `.80` on both keys).
    best = max(range(8), key=lambda a: (sum(1 for i in range(min(len(rf), max(0, len(E) - a)))
                                            if E[a + i]["step"] == rf[i]["step"]
                                            and E[a + i]["st"] == rf[i]["post_st"]), -a))
    pairs = [(E[best + i], rf[i]) for i in range(len(rf)) if best + i < len(E)]
    if not pairs:
        return []
    seed, warm = seed_ring(film), 0
    if seed is None:
        c0 = next((r["cost"] for _, r in pairs if r["cost"] > 0), 400)
        seed, warm = ([min(c0, CLAMP)] * 16, 0), 16

    def retail_raw(i):
        c = pairs[i][1]["cost"]
        if c == CLAMP and i + 1 < len(pairs) and pairs[i + 1][1]["step"] == 4:
            return 1000
        return c

    rings = {w: Ring(*seed) for w in ("leaf", "der", "grd", "retail")}
    rows = []
    for i, (e, r) in enumerate(pairs[:-1]):
        rc = retail_raw(i)
        step, deciding = {}, {}
        for w, ring in rings.items():
            if w == "retail" or rc < 0:
                c = rc if rc >= 0 else e["raw"]
            elif e["kind"] & NOT_CENSUS or rc == CLAMP:
                c = rc
            else:
                c = priced(e, w)
            step[w] = ring.push(c)
            deciding[w] = c if c >= 0x2D0 else max(ring.e)
        if i < warm:
            continue
        ran = pairs[i + 1][1]["step"]
        rows.append(dict(film=film.name, band=band(pairs[i + 1][1]["st"]), ran=ran, step=step, deciding=deciding))
    return rows


def plain_rows(film: Path):
    rf, E = retail_frames(film), engine_passes(film)
    best = []
    for off in range(3):
        byk = collections.defaultdict(list)
        # Keyed on the state each frame's own pass left, as an engine pass is: the first row of
        # a retail frame is sampled at its opening vblank, ahead of the SM, so it holds the
        # pass before's state and pairs every pass with the frame after it.
        for r in rf[off:]:
            byk[(r["post_st"], r["post_ph"] if r["post_st"] in BANDS else 0)].append(r)
        for a in range(min(6, len(E))):
            n, prs = collections.Counter(), []
            for e in E[a:]:
                k = (e["st"], e["ph"] if e["st"] in BANDS else 0)
                if k in byk and n[k] < len(byk[k]):
                    prs.append((e, byk[k][n[k]]))
                n[k] += 1
            lead = next((i for i, (e, r) in enumerate(prs) if e["next_step"] != r["step"]), len(prs))
            if not best or lead > best[0]:
                best = [lead, prs]
    return [dict(film=film.name, band=band(r["post_st"]), agree=e["next_step"] == r["step"]) for e, r in best[1]] if best else []


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("sets", nargs="+", type=Path)
    ap.add_argument("--edges", action="store_true")
    ap.add_argument("--plain", action="store_true")
    a = ap.parse_args()
    agg = collections.defaultdict(collections.Counter)
    edges = []
    for root in a.sets:
        for film in sorted(p for p in root.iterdir() if (p / "engine/meta.csv").exists() and (p / "retail/meta.csv").exists()):
            try:
                rows = plain_rows(film) if a.plain else rs_rows(film)
            except (KeyError, ValueError, OSError) as ex:
                print(f"skip {film.name}: {ex}", file=sys.stderr)
                continue
            for r in rows:
                for k in ((root.name, "ALL"), (root.name, r["band"]), ("ALL", "ALL"), ("ALL", r["band"])):
                    c = agg[k]
                    c["n"] += 1
                    if a.plain:
                        c["agree"] += r["agree"]
                        continue
                    for w in ("leaf", "der", "grd", "retail"):
                        c[w] += r["step"][w] == r["ran"]
                if not a.plain and r["step"]["retail"] == r["ran"]:
                    for w in ("leaf", "der", "grd"):
                        if r["step"][w] != r["ran"]:
                            lo = min(r["step"][w], r["ran"])
                            edge = {1: T2, 2: T3, 3: T4}[lo]
                            rd = r["deciding"]["retail"]
                            # A raw entry: under the clamp's floor, or between it and `0x2D0`.
                            raw = rd < 0x2D0 and rd != CLAMP
                            margin = abs(rd - edge) if raw else 999
                            edges.append((w, root.name, r["film"], r["band"], r["ran"], r["step"][w], margin,
                                          r["deciding"][w] - rd if raw else None))
    if a.plain:
        print("set\tband\tframes\tagreement")
        for k in sorted(agg):
            if agg[k]["n"] >= 30:
                print(f"{k[0]}\t{k[1]}\t{agg[k]['n']}\t{agg[k]['agree'] / agg[k]['n']:.3f}")
        return 0
    print("set\tband\tpasses\tline\tderived\tgrounded\tretail_ring")
    for k in sorted(agg):
        c = agg[k]
        if c["n"] >= 30:
            print(f"{k[0]}\t{k[1]}\t{c['n']}\t{c['leaf'] / c['n']:.3f}\t{c['der'] / c['n']:.3f}\t{c['grd'] / c['n']:.3f}\t{c['retail'] / c['n']:.3f}")
    names = {"leaf": "line", "der": "derived", "grd": "grounded"}
    for w in ("leaf", "der", "grd"):
        d = [x for x in edges if x[0] == w]
        cuts = ", ".join(f"<= {n}: {sum(1 for x in d if x[6] <= n)}" for n in (2, 5, 10, 20, 50))
        print(f"\n# {names[w]}: {len(d)} passes off retail's step; retail's deciding entry within the edge by {cuts}")
    if a.edges:
        print("pricing\tset\tfilm\tband\tretail_step\tmodel_step\tretail_margin\tdeciding_error")
        for x in sorted(edges, key=lambda x: x[6]):
            print("\t".join(map(str, x)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
