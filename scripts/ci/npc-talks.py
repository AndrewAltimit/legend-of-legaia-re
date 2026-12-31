#!/usr/bin/env python3
"""NPC talks: the same press on the same placement, retail beside the port.

    scripts/ci/npc-talks.py --plan > scripts/ci/film-sets/npc-talks.txt   # choose the talks
    scripts/ci/npc-talks.py --record                                      # retail side, cached
    scripts/ci/npc-talks.py                                               # engine side, then the table
    scripts/ci/npc-talks.py --check                                       # against the baseline
    scripts/ci/npc-talks.py --propose /tmp/npc-talks.json                 # a candidate baseline
    scripts/ci/npc-talks.py --self-test

The retail comparison corpus scores where each placement stands and faces on
the instant a state was saved. It says nothing of a talk: whom the press
reaches, how the talker turns, what a record does to its heading and clip
while the pages run, and what the placement goes back to. This set talks to
one placement after another over the field states, with the player stood
beside it on both sides.

Retail is `scripts/pcsx-redux/autorun_field_talk_sweep.lua`; the engine is a
walk film (`legaia-engine retail-compare` with LEGAIA_RC_WALK_FILM) from the
same state, on the talk's own pokes and paging. Each talk scores:

  before    every drawn placement's position, heading and clip on the vsync
            before the press
  heading   the talker's headings from the press to the end, in order
  player    the player's, the same way
  clip      the talker's clips, in order
  others    the other drawn placements whose heading, clip or seat ends on
            another value
  after     the talker's heading and clip at the last vsync both sides logged
  open/close  engine minus retail, in vsyncs
  lag       vsyncs a placement runs behind retail on the same path

The film's input latency (up to two passes) and the end of a page are timing;
an order of values is not. A talk that differs is filmed again on retail's
recorded random word and frame step (`LEGAIA_SEAT_WALK_RAND`, `_STEP`), and
with its press moved by the frame the box opened apart: a part that agrees
there follows from the random sequence, the frame pacing or the press's race
with the pad read, and the row names which. What still differs is the row's
`fault`.
See `docs/tooling/walk-film.md`.
Output is retail-derived: never commit it.
"""
import argparse
import concurrent.futures as cf
import csv
import hashlib
import json
import os
import signal
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import lane_guards

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/npc-talks.txt"
CACHE = REPO / "captures/film-retail/npc-talks"
# Talks `CACHE` holds no recording of: a recorder that opened the walk-region
# box inside the ground pass left the placement culled, and nobody answered.
# New recordings go here.
CACHE_MORE = REPO / "captures/film-retail/npc-talks-region"
# The talks `--plan` added from the casts of scripts/ci/npc-casts.py and from
# the rooms of scenes no other state stands in.
CACHE_CASTS = REPO / "captures/film-retail/npc-talks-casts"
# Talks of `CACHE` recorded again with the pacer's columns (`ring_cur`,
# `frame_cost`), where a frame ran past its step and the step alone does not
# say when the next one opened. These win over the older film.
CACHE_RING = REPO / "captures/film-retail/npc-talks-ring"
# The recorder sets a breakpoint, so a talk runs on PCSX-Redux's interpreter,
# as its folder's `pcsx.log` says. These nine were recorded again with
# `run_probe.sh --fast` and copied beside another run's log: their frame times
# are the recompiler's. Each is named with its recording, so that a talk
# recorded once more goes by its own log.
ON_RECOMPILER = {
    "jiji_field_door_hop:14": "7c708ad61d37",
    "retockin_field_route_walk:36": "620c3a47b151",
    "retockin_field_route_walk:39": "3319cb1a9dfe",
    "retona_field_card_boot:22": "379f55fcbf27",
    "tunnelc_field_route_walk:10": "1750587a54e3",
    "tunnelc_field_route_walk:11": "1b655a6c1ce6",
    "tunnelc_field_route_walk:12": "dd61e5271aac",
    "tunnelc_field_route_walk:18": "3537023631a6",
    "vozz_field_card_boot:26": "e62c0c0f411a",
}
BASELINE = REPO / "scripts/ci/npc-talks-baseline.json"
MANIFEST = REPO / "scripts/scenarios.toml"
LIBRARY = REPO / "saves/library"
# The scenes scripts/ci/npc-casts.py entered on retail under another state's
# story: a label `<scene>@<story>` of the set is one of them.
CASTS = REPO / "captures/film-retail/npc-casts"
CAST_SET = REPO / "scripts/ci/film-sets/npc-casts.txt"
PAGE_AFTER = 25
# Vsyncs the two sides' passes may open apart: an end value is read once both
# have held it this long.
SETTLE = 8
PARK = 16256
# States saved on their way out of the field: nobody there can be talked to.
TRANSITIONS = {"drake_castle_to_worldmap", "town0e_epilogue_vahn_alone"}


def read(path):
    with open(path, newline="") as f:
        return [{k: int(v) if v.lstrip("-").isdigit() else v for k, v in r.items()} for r in csv.DictReader(f)]


def talks(path):
    out = []
    for line in Path(path).read_text().splitlines():
        f = line.split("#")[0].split()
        if len(f) == 2:
            out += [(f[0], int(n)) for n in f[1].split(";")]
    return out


def cast_print(label):
    return hashlib.sha256(label.encode()).hexdigest()


def cast_state(label):
    return CASTS / "pcsx-redux" / f"{cast_print(label)}.sstate"


# ---- the plan --------------------------------------------------------------

def field_candidates(backup):
    """`(scene, [flat])`: the touchable placements of a free-roam state."""
    sys.path.insert(0, str(REPO / "scripts/pcsx-redux"))
    import walk_actor_lists as w
    ram = w.extract_ram(backup)
    def u32(a):
        return w.read_u32(ram, a) or 0
    def ok(a):
        return 0x80010000 <= a < 0x80200000
    player = u32(0x8007C364)
    # Free roam, the player neither engaged nor under the script lock.
    if u32(0x8007B83C) & 0xFF != 3 or not ok(player) or u32(player + 0x10) & 0x80000:
        return None
    scene = w.psx(ram, 0x8007050C, 8).split(b"\0")[0].decode("ascii", "replace")
    flats, seen = [], set()
    for k in range(9):
        n = u32(0x8007C34C + 4 * k)
        while ok(n) and n not in seen:
            seen.add(n)
            flat, flags = w.read_u16(ram, n + 0x50), u32(n + 0x10)
            x, z = w.read_i16(ram, n + 0x14), w.read_i16(ram, n + 0x18)
            if (n != player and u32(n + 0x0C) == 0x8003BC08 and flags & 0x20000 and not flags & 1
                    and not (x >= PARK or z >= PARK) and flat not in flats):
                flats.append(flat)
            n = u32(n)
    return scene, sorted(flats)


def cover(todo, found, done):
    """`[(label, [flat])]`: the talks that reach every placement `done` lacks,
    the state that adds the most first."""
    left = [(label, {(hit[0], f) for f in hit[1]} - done) for label, hit in zip(todo, found) if hit]
    out = []
    while left:
        label, new = max(left, key=lambda x: len(x[1]))
        if not new:
            break
        out.append((label, sorted(f for _, f in new)))
        left = [(name, more - new) for name, more in left]
    return out


def plan():
    """One talk a placement. The lines of the set stay as they are: their
    recordings are kept. Behind them stand the library's other states, for the
    placements no line holds yet, and then the casts, for the placements that
    stand on no story the library was saved on."""
    kept = SET.read_text() if SET.is_file() else ""
    scen = tomllib.loads(MANIFEST.read_text())["scenarios"]
    base = json.loads((REPO / "scripts/ci/retail-compare-baseline.json").read_text())["states"]
    todo = [s for s in scen if s["label"] in base and "npcs" in base[s["label"]]
            and "resident_patch" not in s and s.get("backup_fingerprint")
            and s["label"] not in TRANSITIONS]
    states = {s["label"]: LIBRARY / "pcsx-redux" / f"{s['backup_fingerprint']}.sstate" for s in todo}
    names = ["@".join(line.split()[:2]) for line in CAST_SET.read_text().splitlines() if line[:1] not in ("#", "")]
    casts = {n: cast_state(n) for n in names}
    states, casts = ({k: p for k, p in d.items() if p.is_file()} for d in (states, casts))
    with cf.ProcessPoolExecutor(6) as ex:
        found = dict(zip([*states, *casts], ex.map(field_candidates, [*states.values(), *casts.values()], chunksize=8)))
    done = {(found[label][0], f) for label, f in talks(SET) if found.get(label)} if kept else set()
    print(kept, end="")
    for some in (states, casts):
        for label, flats in cover(some, [found[n] for n in some], done):
            done |= {(found[label][0], f) for f in flats}
            print(label, ";".join(map(str, flats)))


# ---- the recordings --------------------------------------------------------

# A scene that hangs once every cell of its map is drawn stops the recorder's
# log; the rest of the state is then recorded with the box this many tiles
# either side of the player.
STALL, NEAR = 90, 6


def refusals(caches, label):
    """The placements that answered from no side: the last side's line is the
    placement's."""
    out = set()
    for log in (c / label / "all.log" for c in caches):
        for line in log.read_text().splitlines() if log.is_file() else []:
            f = line.split()
            if len(f) > 2 and f[0].isdigit() and " ok " not in line and "another" not in line and (f[-1] == "4" or "absent" in line):
                out.add(int(f[0]))
    return out


def sweep(label, flats, out, iso, near):
    """One emulator run over `flats`; whether it reached the end."""
    env = dict(os.environ, LEGAIA_TALKS=";".join(map(str, flats)), LEGAIA_PAGE_AFTER=str(PAGE_AFTER),
               LEGAIA_TALK_MAX="520", LEGAIA_TALK_TAIL="60", **({"LEGAIA_TALK_REGION": str(NEAR)} if near else {}))
    log = out / "talks.log"
    log.unlink(missing_ok=True)
    start = time.time()
    p = subprocess.Popen(
        ["bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"), "--turbo", "--iso", iso,
         *(("--sstate", str(cast_state(label))) if "@" in label else ("--scenario", label)),
         "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_talk_sweep.lua"),
         "--frames", "999999", "--out-dir", str(out)],
        cwd=REPO, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    while p.poll() is None:
        time.sleep(1)
        if time.time() - max([start] + [f.stat().st_mtime for f in out.iterdir()]) > STALL:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
    text = log.read_text() if log.is_file() else "no log\n"
    with open(out / "all.log", "a") as f:
        f.write(text)
    return "done" in text.splitlines()


def record(todo, caches, iso):
    """The talks no cache holds, into the last of `caches`."""
    by_state = {}
    for label, flat in todo:
        by_state.setdefault(label, []).append(flat)
    for label, flats in by_state.items():
        out, near, hung = caches[-1] / label, False, set()

        def due():
            no = refusals(caches, label)
            return [f for f in flats if f not in no | hung and not any((c / label / f"{f}.poke").is_file() for c in caches)]
        left = due()
        while left:
            out.mkdir(parents=True, exist_ok=True)
            if sweep(label, left, out, iso, near):
                break
            now = due()
            # A placement that hangs the near box too is given up.
            if near and now == left:
                hung.add(now[0])
            left = due()
            near = True
        print(f"{label}: {sum((out / f'{f}.poke').is_file() for f in flats)} of {len(flats)}", flush=True)


# The seats a differing talk is filmed again on, and the cause each names. The
# first that clears a part is its cause.
# `PRESS` moves the engine's press by the frame its box opened apart, the race
# of a press that lands as a frame opens.
SEATS = {"rand": ("RAND",), "step": ("STEP",), "press": ("PRESS",), "rand+step": ("RAND", "STEP"),
         "press+rand": ("PRESS", "RAND"), "press+rand+step": ("PRESS", "RAND", "STEP")}
# The furthest a press can be read apart: one frame at step 4.
RACE = 4


def recording(src, flat):
    return hashlib.sha1((src / f"{flat}.a.csv").read_bytes()).hexdigest()[:12]


def copied_core(src, label, flat):
    """The core of a talk its folder's log does not speak for, or `None`."""
    return "recompiler" if ON_RECOMPILER.get(f"{label}:{flat}") == recording(src, flat) else None


def film(job, seats=(), early=0):
    label, flat, cache, out, exe = job
    src, dst = cache / label, out / label
    dst.mkdir(parents=True, exist_ok=True)
    n = read(src / f"{flat}.p.csv")[-1]["vsync"]
    poke, press = (src / f"{flat}.poke").read_text().split()[:2]
    press = int(press) - early
    env = dict(os.environ, RUST_LOG="error",
               LEGAIA_RC_WALK_FILM=f"{press}-{press + 4}:CROSS",
               LEGAIA_RC_WALK_POKE=poke,
               LEGAIA_RC_WALK_PAGE=str(PAGE_AFTER), LEGAIA_RC_WALK_TICKS=str(n + 1),
               LEGAIA_RC_WALK_OUT=str(dst / f"{flat}.csv"),
               **lane_guards.frame_price_env(src, "npc-talks", copied_core(src, label, flat)))
    env.update({f"LEGAIA_SEAT_WALK_{k}": str(src / f"{flat}.p.csv") for k in seats if k != "PRESS"})
    library, manifest = LIBRARY, MANIFEST
    if "@" in label:
        library, manifest = CASTS, dst / f"{flat}.toml"
        manifest.write_text(f'[[scenarios]]\nlabel = "{label}"\nbackup_fingerprint = "{cast_print(label)}"\n'
                            'description = "cast"\nphase = "field"\ntopics = ["field"]\n')
        # The walk-on trigger under the arrival has fired by the save.
        env["LEGAIA_DIAG_CAST_ARRIVAL"] = "1"
    r = subprocess.run(
        [str(exe), "retail-compare", "--out", str(dst / "rc" / str(flat)), "--library", str(library),
         "--extracted-root", str(REPO / "extracted"), "--manifest", str(manifest), "--filter", f"={label}"],
        cwd=REPO, env=env, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if not (dst / f"{flat}.csv").is_file():
        return f"{label}:{flat}: {r.stderr.strip()[-300:]}"
    return None


# ---- the comparison --------------------------------------------------------

def runs(series):
    """The values a series takes, in order, each once a stand."""
    out = []
    for v in series:
        if not out or out[-1] != v:
            out.append(v)
    return out


def actor_tracks(rows, key):
    """`{flat: [(vsync, row)]}`, a row on each change."""
    out = {}
    for r in rows:
        # The engine writes `-1` for a placement no clip is bound to.
        r["clip"] = max(r["clip"], 0)
        out.setdefault(r["flat"], []).append((r[key], r))
    return out


def at(track, v):
    """The row in force on vsync `v`."""
    hit = None
    for t, r in track:
        if t > v:
            break
        hit = r
    return hit


def settled(pair, rt, et):
    """`pair`, a value list a side, or the lists `rt` / `et` read to the end of
    the settle window where one of the pair is cut short and those agree."""
    n = min(len(pair[0]), len(pair[1]))
    cut = len(pair[0]) != len(pair[1]) and pair[0][:n] == pair[1][:n]
    return [rt, et] if cut and rt == et else pair


def span(track, a, b):
    hit = at(track, a)
    return ([hit] if hit else []) + [r for t, r in track if a < t <= b]


def h12(v):
    return v & 0xFFF


def pose(r):
    return (h12(r["heading"]), r["clip"], r["x"], r["z"])


def lag(rt, et, end, window=48, reach=SETTLE):
    """The vsyncs (engine minus retail) the engine's track runs apart from
    retail's over the last `window` vsyncs, where one shift within `reach`
    explains every one of them; `None` where none does."""
    for d in sorted(range(-reach, reach + 1), key=abs):
        pairs = [(at(rt, v), at(et, v + d)) for v in range(max(end - window, 1), end + 1 - max(d, 0))]
        if pairs and all(a and b and pose(a) == pose(b) for a, b in pairs):
            return d
    return None


def paced(rt, et, end, reach=SETTLE):
    """The furthest apart (engine minus retail) the two tracks stand on any
    pose, where both take the same poses in the same order and each within
    `reach` vsyncs of the other; `None` where they do not. `lag` wants one
    shift for the whole window, which a frame that falls a step late in the
    middle of a walk does not leave."""
    def stands(track):
        out = []
        for v, r in track:
            if v <= end and (not out or out[-1][1] != pose(r)):
                out.append((v, pose(r)))
        return out
    # The engine writes a row for the vsync ahead of the recording's first.
    a, b = stands(rt), stands([x for i, x in enumerate(et) if i + 1 == len(et) or et[i + 1][0] > rt[0][0]] if rt else [])
    n = min(len(a), len(b))
    if not n or any(x[1] != y[1] for x, y in zip(a, b)) or any(v <= end - reach for v, _ in a[n:] + b[n:]):
        return None
    apart = [y[0] - x[0] for x, y in list(zip(a, b))[1:]] or [0]
    far = max(apart, key=abs)
    return far if abs(far) <= reach else None


def shift(rt, et, end):
    d = lag(rt, et, end)
    return paced(rt, et, end) if d is None else d


def parked(r):
    return r["x"] >= PARK and r["z"] >= PARK


def retired(r):
    return bool(int(str(r["flags"] or 0), 16) & 8)


def compare(cache, out, label, flat):
    rp, ra = read(cache / label / f"{flat}.p.csv"), read(cache / label / f"{flat}.a.csv")
    digest = recording(cache / label, flat)
    ep, ea = read(out / label / f"{flat}.csv"), read(out / label / f"{flat}.actors.csv")
    rt, et = actor_tracks(ra, "vsync"), actor_tracks(ea, "tick")
    # The placement whose record ran, which need not be the one pressed at.
    press, *who = (cache / label / f"{flat}.poke").read_text().split()[1:]
    press = int(press)
    flat = int(who[0].split(";")[0]) if who else flat
    row = {"talker": flat, "recording": digest}
    # Placements carry `+0x10 & 0x20000`, placed objects do not.
    kinds = {"placed" for _, r in rt.get(flat, []) if not int(str(r["flags"] or 0), 16) & 0x20000}

    # The dialogue's edges: the pager leaves its rest state, and the touch
    # hold (`*(0x801C6EA4) + 0x62`) rises as the last page closes.
    def edges(rows, key):
        up = next((r[key] for r in rows if r[key] > press and r["pager"] > 1), None)
        shut = [r[key] for p, r in zip(rows, rows[1:]) if r[key] > press and r["talk"] > p["talk"]]
        return up, shut[-1] if shut else None
    ro, rc = edges(rp, "vsync")
    eo, ec = edges(ep, "tick")
    last = min(rp[-1]["vsync"], ep[-1]["tick"])
    left = rp[-1]["mode"] != 3 or rp[-1]["scene"] != rp[0]["scene"]
    # A talk still open at the recording's end has no close to pair.
    cut = rp[-1]["pager"] > 1
    row["open"] = None if None in (ro, eo) else eo - ro
    row["close"] = None if None in (rc, ec) or cut or left else ec - rc
    row["opens"] = [ro is not None, eo is not None]

    # Before the press.
    off = []
    for f, tr in rt.items():
        a, b = at(tr, press - 1), at(et.get(f, []), press - 1)
        if not a or not b or parked(a) or a["flags"] == "" or int(str(a["flags"]), 16) & 2:
            continue
        for k in ("seat", "heading", "clip"):
            x, y = ((a["x"], a["z"]), (b["x"], b["z"])) if k == "seat" else \
                   (h12(a[k]), h12(b[k])) if k == "heading" else (a[k], b[k])
            if x != y:
                off.append([f, k, str(x), str(y)])
    row["before"] = off

    end = last - SETTLE
    talker_r, talker_e = rt.get(flat, []), et.get(flat, [])
    row["heading"] = [runs(h12(r["heading"]) for r in span(talker_r, press - 1, end)),
                      runs(h12(r["heading"]) for r in span(talker_e, press - 1, end))]
    row["clip"] = [runs(r["clip"] for r in span(talker_r, press - 1, end)),
                   runs(r["clip"] for r in span(talker_e, press - 1, end))]
    row["player"] = [runs(h12(r["heading"]) for r in rp if press - 1 <= r["vsync"] <= end),
                     runs(h12(r["heading"]) for r in ep if press - 1 <= r["tick"] <= end)]
    # A value one side takes on the last vsyncs before `end` is read on both:
    # where one list is the start of the other, the settle window decides.
    late = {"heading": (talker_r, talker_e, lambda r: h12(r["heading"])),
            "clip": (talker_r, talker_e, lambda r: r["clip"]),
            "player": ([(r["vsync"], r) for r in rp], [(r["tick"], r) for r in ep], lambda r: h12(r["heading"]))}
    for k, (a, b, value) in late.items():
        row[k] = settled(row[k], *(runs(value(r) for r in span(t, press - 1, last)) for t in (a, b)))
    # A record spawned for the talk has a node of its own with no actor behind
    # it: nothing of it is drawn, so it has no pose to pair.
    # Nor does a placed object the talk ran through (a shop counter): the
    # engine's film holds the placements.
    if all(not (r["x"] or r["z"]) for _, r in talker_r) or (not talker_e and row["opens"][0] == row["opens"][1] and "placed" in kinds):
        row["heading"], row["clip"] = [[], []], [[], []]
        talker_r = talker_e = []
    a, b = at(talker_r, end), at(talker_e, end)
    # `31 03` retires the talker (a pickup): the port parks the seat, and
    # retail's node leaves the list where it stood.
    if a and b and retired(a) and parked(b):
        a = b = None
    row["after"] = [[h12(a["heading"]), a["clip"], a["x"], a["z"]] if a else None,
                    [h12(b["heading"]), b["clip"], b["x"], b["z"]] if b else None]
    others, lags = [], []
    # The talker likewise: a walk or turn it is still in at the end reads a
    # value short on the side that runs behind.
    if a and b and pose(a) != pose(b):
        d = shift(talker_r, talker_e, end)
        cut_short = all(x[:n] == y[:n] for x, y in (row["heading"], row["clip"]) for n in [min(len(x), len(y))])
        if d is not None and cut_short:
            lags.append([flat, d])
            for k in ("heading", "clip"):
                row[k] = [row[k][0]] * 2
            row["after"] = [row["after"][0]] * 2
    for f, tr in rt.items():
        a, b = at(tr, end), at(et.get(f, []), end)
        if f == flat or not a or not b or parked(a):
            continue
        moved = len({(r["x"], r["z"]) for _, r in tr}) > 1
        if pose(a) != pose(b):
            d = shift(tr, et.get(f, []), end)
            if d is not None:
                lags.append([f, d])
                continue
            others.append([f, "moved" if moved else "still",
                           [h12(a["heading"]), a["clip"], a["x"], a["z"]], [h12(b["heading"]), b["clip"], b["x"], b["z"]]])
    row["others"], row["lag"] = others, lags
    row["rng"] = next((r["vsync"] for r, e in zip(rp, ep[1:]) if int(str(r["rng"]), 16) != int(str(e["rng"]), 16)), None) \
        if "rng" in rp[0] else None
    return row


def walks(cache, out, label, flat, talker=False):
    """`{flat: vsyncs apart or None}` for every bystander that walked or
    turned during a talk (and for the one pressed at, with `talker`): its
    whole path, pose by pose, on films seated on retail's random words and
    frame steps."""
    rp = read(cache / label / f"{flat}.p.csv")
    rt = actor_tracks([r for r in read(cache / label / f"{flat}.a.csv") if r["flags"] != ""], "vsync")
    et = actor_tracks(read(out / label / f"{flat}.actors.csv"), "tick")
    end = min([rp[-1]["vsync"]] + [r["vsync"] for r in rp if r["mode"] != 3 or r["scene"] != rp[0]["scene"]]) - SETTLE
    return {f: paced(tr, et[f], end) for f, tr in rt.items()
            if (talker or f != flat) and f in et and not any(parked(r) for _, r in tr) and len({pose(r)[::2] + pose(r)[3:] for _, r in tr}) > 1}


def verdict(r):
    """The fields of a row that part, by name."""
    out = []
    if r["opens"][0] != r["opens"][1]:
        return ["opens"]
    out += [k for k in ("heading", "player", "clip", "after") if r[k][0] != r[k][1]]
    out += [k for k in ("before", "others") if r[k]]
    return out


# ---- the baseline ----------------------------------------------------------

def summary(r):
    off = verdict(r)
    edge = {k: None if r[k] is None else abs(r[k]) for k in ("open", "close")}
    fault = [k for k in off if k not in r.get("cause", {})]
    return {"recording": r["recording"], "off": off, "fault": fault, "parts": len(fault), **edge}


def worse(base, now):
    """What a talk lost against its baseline row, as text."""
    if base["recording"] != now["recording"]:
        return ["the recording is another one: propose the row again"]
    # A part that agrees on retail's own random word and step is another gate's:
    # the walk film's random ratchet or the frame-cost films.
    out = [f"{k} now differs" for k in now["fault"] if k not in base["fault"]]
    for k in ("open", "close"):
        a, b = base[k], now[k]
        if a is not None and b is None:
            out.append(f"{k} is no longer paired")
        elif b is not None and a is not None and b > a:
            out.append(f"{k} {a} -> {b} vsyncs apart")
    return out


def check(rows, baseline):
    base = json.loads(baseline.read_text())["talks"]
    bad = 0
    for name, r in sorted(rows.items()):
        for line in worse(base[name], summary(r)) if name in base else []:
            print(f"[worse] {name}: {line}")
            bad += 1
    gone = sorted(set(base) - set(rows))
    new = sorted(set(rows) - set(base))
    print(f"[npc-talks] {len(rows) - len(new)} talks checked, {bad} worse; {len(new)} not in the baseline, "
          f"{len(gone)} of the baseline not run here")
    return 1 if bad else 0


def self_test():
    assert runs([1, 1, 2, 2, 1]) == [1, 2, 1]
    tr = [(1, {"h": 1}), (5, {"h": 2}), (9, {"h": 3})]
    assert at(tr, 0) is None and at(tr, 5)["h"] == 2 and at(tr, 8)["h"] == 2
    assert [r["h"] for r in span(tr, 6, 9)] == [2, 3]
    # A turn on vsync 512 against 513, the score closing at 512.
    assert settled([[2048], [2048, 0]], [2048, 0], [2048, 0]) == [[2048, 0]] * 2
    assert settled([[2048], [2048, 0]], [2048], [2048, 0]) == [[2048], [2048, 0]]
    assert settled([[1, 2], [2, 1]], [1], [1]) == [[1, 2], [2, 1]]
    same = {"opens": [True, True], "heading": [[1, 2, 1], [1, 2, 1]], "player": [[0], [0]], "clip": [[5], [5]],
            "after": [[1], [1]], "before": [], "others": []}
    assert verdict(same) == []
    assert verdict(dict(same, heading=[[1, 2, 1], [1, 2]])) == ["heading"]
    assert verdict(dict(same, opens=[True, False])) == ["opens"]
    track = [(v, {"heading": v * 8, "clip": 1, "x": 0, "z": 0}) for v in range(1, 80, 2)]
    late = [(v + 2, r) for v, r in track]
    assert lag(track, track, 70) == 0 and lag(track, late, 70) == 2
    assert lag(track, [(v, dict(r, clip=2)) for v, r in track], 70) is None
    # A frame a step late half way leaves no one shift, and the same path.
    slip = [(v + (2 if v > 41 else 0), r) for v, r in track]
    assert lag(track, slip, 60) is None
    assert paced(track, slip, 60) == 2
    assert paced(track, [(v + 9 * (v > 41), r) for v, r in track], 60) is None
    assert paced(track, [(v, dict(r, x=int(v > 41))) for v, r in track], 60) is None
    apart = dict(same, heading=[[1, 2, 1], [1, 2]], recording="a", open=0, close=0)
    assert summary(apart)["fault"] == ["heading"]
    assert summary(dict(apart, cause={"heading": "rand"}))["fault"] == []
    row = {"recording": "a", "off": ["others"], "fault": ["others"], "parts": 1, "open": 2, "close": 0}
    assert worse(row, row) == []
    assert worse(row, dict(row, off=[], fault=[], open=1)) == []
    assert worse(row, dict(row, off=["heading"], fault=["heading"], open=4)) == ["heading now differs", "open 2 -> 4 vsyncs apart"]
    assert len(worse(row, dict(row, recording="b"))) == 1
    assert len(worse(row, dict(row, close=None))) == 1
    print("npc-talks self-test ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--plan", action="store_true")
    ap.add_argument("--record", action="store_true")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--cache", type=Path, help="one cache in place of the four under captures/film-retail")
    ap.add_argument("--baseline", type=Path, default=BASELINE)
    ap.add_argument("--out", type=Path, default=REPO / "target/npc-talks")
    ap.add_argument("--only", default="", help="labels, or label:flat, comma-separated")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--no-engine", action="store_true", help="score the engine films already in --out")
    ap.add_argument("--walks", action="store_true",
                    help="film every talk on retail's random words and steps, and compare the whole path of each bystander")
    ap.add_argument("--propose", type=Path)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.plan:
        return plan()
    only = [s for s in a.only.split(",") if s]
    todo = [(l, f) for l, f in talks(a.set) if not only or l in only or f"{l}:{f}" in only]
    caches = [c.resolve() for c in ([a.cache] if a.cache else [CACHE_RING, CACHE, CACHE_MORE, CACHE_CASTS])]
    out = a.out.resolve()
    if a.record:
        record([(l, f) for l, f in todo if not any((c / l / f"{f}.poke").is_file() for c in caches)], caches, a.iso)
    kept = {(l, f): c for l, f in todo for c in reversed(caches) if (c / l / f"{f}.poke").is_file()}
    have = [t for t in todo if t in kept]
    if not have:
        print("[skip] no recording of the set on this machine")
        return 0
    exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine"
    if not a.no_engine:
        lane_guards.require_oracles(exe, "npc-talks")
        with cf.ThreadPoolExecutor(a.jobs) as ex:
            for err in ex.map(film, [(l, f, kept[l, f], out, exe) for l, f in have]):
                if err:
                    print("[no film]", err)
    if a.walks:
        seated = out / "seat-rand+step"
        if not a.no_engine:
            with cf.ThreadPoolExecutor(a.jobs) as ex:
                list(ex.map(lambda t: film((*t, kept[t], seated, exe), SEATS["rand+step"]), have))
        paths = {(l, f, w): d for l, f in have if (seated / l / f"{f}.actors.csv").is_file()
                 for w, d in walks(kept[l, f], seated, l, f).items()}
        for (l, f, w), d in sorted(paths.items()):
            if d is None:
                print(f"{l}:{f}: placement {w} takes another path")
        apart = [abs(d) for d in paths.values() if d is not None]
        print(f"{len(paths)} paths, {len(apart)} the same pose by pose, {sum(d <= 1 for d in apart)} of them within a vsync")
        return 0
    rows = {}
    for l, f in have:
        if (out / l / f"{f}.actors.csv").is_file():
            rows[f"{l}:{f}"] = compare(kept[l, f], out, l, f)
    apart = [(l, f) for l, f in have if f"{l}:{f}" in rows and verdict(rows[f"{l}:{f}"])]
    for cause, seats in SEATS.items():
        seated = out / f"seat-{cause}"
        raced = {t: rows[f"{t[0]}:{t[1]}"]["open"] or 0 for t in apart}
        todo_here = [t for t in apart if "PRESS" not in seats or 0 < abs(raced[t]) <= RACE]
        if not a.no_engine:
            with cf.ThreadPoolExecutor(a.jobs) as ex:
                list(ex.map(lambda t: film((*t, kept[t], seated, exe), seats, raced[t] if "PRESS" in seats else 0), todo_here))
        for l, f in todo_here:
            if (seated / l / f"{f}.actors.csv").is_file():
                r, still = rows[f"{l}:{f}"], verdict(compare(kept[l, f], seated, l, f))
                # A talk that no longer opens says nothing of the other parts.
                for k in verdict(r) if "opens" not in still else []:
                    if k not in still:
                        r.setdefault("cause", {}).setdefault(k, cause)
    parts = {}
    for name, r in sorted(rows.items()):
        v = verdict(r)
        for k in v:
            parts[k] = parts.get(k, 0) + 1
        if v:
            cause = r.get("cause", {})
            print(f"{name}: " + " ".join(f"{k}({cause[k]})" if k in cause else k for k in v))
            for k in v:
                print(f"    {k:8} {r[k]}" if k in ("before", "others") else f"    {k:8} retail {r[k][0]} engine {r[k][1]}")
    faults = [n for n, r in rows.items() if summary(r)["fault"]]
    print(f"{len(rows)} talks of {len(todo)} planned, {sum(not verdict(r) for r in rows.values())} the same; off: "
          + (", ".join(f"{k} {n}" for k, n in sorted(parts.items())) or "none"))
    named = [c for r in rows.values() if not summary(r)["fault"] and verdict(r) for c in [sorted(set(r["cause"].values()))[-1]]]
    print(f"{len(named)} more agree once seated: " + (", ".join(f"{c} {named.count(c)}" for c in SEATS if c in named) or "nothing")
          + f"; {len(faults)} still differ")
    lags = [d for r in rows.values() for _, d in r["lag"]]
    if lags:
        print("lag: engine behind retail on the same path " + ", ".join(f"{d:+d} x{lags.count(d)}" for d in sorted(set(lags))))
    for k in ("open", "close"):
        dts = [r[k] for r in rows.values() if r[k] is not None]
        if dts:
            print(f"{k}: engine minus retail " + ", ".join(f"{d:+d} x{dts.count(d)}" for d in sorted(set(dts))))
    (out / "rows.json").write_text(json.dumps(rows, indent=1) + "\n")
    if a.propose:
        talk_rows = ",\n".join(f"  {json.dumps(n)}: {json.dumps(summary(r))}" for n, r in sorted(rows.items()))
        a.propose.write_text('{"talks": {\n' + talk_rows + "\n}}\n")
    if a.check:
        if not a.baseline.is_file():
            print(f"[skip] no baseline at {a.baseline}")
            return 0
        return check(rows, a.baseline)
    return 0


if __name__ == "__main__":
    sys.exit(main())
