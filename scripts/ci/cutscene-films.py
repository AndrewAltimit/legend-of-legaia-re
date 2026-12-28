#!/usr/bin/env python3
"""Cutscene films: scripted field beats, retail against the engine, op by op.

Each film of `scripts/ci/film-sets/cutscene.txt` starts from a retail library
state, stands the player on a beat's walk-on tile on both sides and lets the
record run. Per film this reports:

    ops       the record's program counter: how many of retail's stops the
              engine makes, and how many vsyncs off the last and the widest are
    camera    vsyncs on which any of the eight camera words differs; a line
              under each film names the first such vsync, the retail op
              running then, and the vsyncs each word differs on
    actors    the cast at the same op: rows more than a step (32 units) off in
              X / Z, more than 64 of 4096 off in heading, or on another clip
    cues      field cue-ring pushes: retail's, those the engine pairs, and the
              engine's own
    scenes    whether both sides visit the same scenes in the same order

    scripts/ci/cutscene-films.py                    # every film with a retail side
    scripts/ci/cutscene-films.py --only jiji_p2_7 --ops
    scripts/ci/cutscene-films.py --record --iso DISC  # record the missing retail sides

The retail side is kept under `captures/film-retail/cutscene/<film>/`
(`--cache`). The engine side needs `target/release-test/legaia-engine` built
with `--features oracles`. Exit 0 with a `[skip]` line when a side is missing.

The set is also a ratchet, held to `scripts/ci/cutscene-baseline.json`:

    scripts/ci/cutscene-films.py --check --out target/cutscene   # engine side, then the baseline
    scripts/ci/cutscene-films.py --propose /tmp/cs.json          # a candidate baseline
    scripts/ci/cutscene-films.py --bless                         # write the committed baseline

Another set (`--set`, `--cache`) is held to a baseline of its own, `--baseline`.

A film's row holds the stops the engine makes (`made`, which may not fall),
the lag on the last op both made (`last`, whose magnitude may not rise), the
widest lag (`widest`) and the vsyncs the camera is off (`camera`), which may
not rise, and whether both sides visit the same scenes (`scenes`). `--check`
never records and owes every film of the set: a film with no cached
recording, no engine film, no op made, or one scored against another
recording than the baseline's (a digest of the retail `walk_film_actors.csv`)
fails. A looser value needs a `scripts/ci/baseline-loosenings.toml` entry,
which `check-baseline-loosening.py` enforces.
"""

import argparse
import bisect
import concurrent.futures
import contextlib
import csv
import hashlib
import importlib.util
import io
import json
import os
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import lane_guards  # noqa: E402
SET = REPO / "scripts/ci/film-sets/cutscene.txt"
CACHE = REPO / "captures/film-retail/cutscene"
BASELINE = REPO / "scripts/ci/cutscene-baseline.json"
CAMERA = ("pitch", "yaw", "h", "eye_x", "eye_y", "eye_z", "focus_x", "focus_z")
POKE_AT, PAGE_AFTER = 30, 16
NEAR, TURN = 32, 64


def films(path=SET):
    for line in Path(path).read_text().splitlines():
        line = line.split("#", 1)[0].split()
        if line:
            name, state, frames, x, z, flat, *pad = line
            # A seventh field is a pad schedule (`A-B:BTN` spans), for a beat behind a door that is walked into.
            film = {"name": name, "state": state, "frames": int(frames), "pad": pad[0] if pad else None}
            # A story film's row ends `- - -`: nothing is placed, and the scene the state stands in runs on.
            if x == "-":
                yield film | dict(x=None, z=None, heading=None, flat=None)
                continue
            # `Z:H` places the player with a heading, which also moves the camera's focus and opens the map window.
            z, _, h = z.partition(":")
            yield film | dict(x=int(x), z=int(z), heading=int(h) if h else None, flat=int(flat))


def poke(film):
    """The placement as `LEGAIA_POKE` and `LEGAIA_RC_WALK_POKE` take it."""
    return ":".join(str(v) for v in (POKE_AT, film["x"], film["z"], film["heading"]) if v is not None)


def rows(path):
    with open(path) as f:
        return list(csv.DictReader(f))


def stops(table, clock, pc, flat):
    """The record's program counter as `(vsync, pc)`, one entry per change."""
    out = []
    for r in table:
        if int(r["flat"]) == flat and (not out or out[-1][1] != int(r[pc])):
            out.append((int(r[clock]), int(r[pc])))
    return out


def align(retail, engine):
    """Each retail stop with the engine's lag on it, `None` where it makes none.

    A stop is paired with the engine's next one on the same op, so a loop's
    passes pair in order."""
    out, j = [], 0
    for v, pc in retail:
        k = next((k for k in range(j, len(engine)) if engine[k][1] == pc), None)
        out.append((v, pc, None if k is None else engine[k][0] - v))
        j = j if k is None else k + 1
    return out


def align_all(retail, engine):
    """[`align`] over every record a story film runs, each paired with its
    own flat's stops, in retail's order. A context that repeats one short
    cycle of ops for the whole film (a flicker, a wanderer) is left out: its
    stops say nothing of the scene's own."""
    flats = {r["flat"] for r in retail}
    out = []
    for flat in sorted(flats, key=int):
        mine = stops(retail, "vsync", "record", int(flat))
        if len(mine) > 8 * len({pc for _, pc in mine}):
            continue
        out += align(mine, stops(engine, "tick", "pc", int(flat)))
    return sorted(out, key=lambda s: s[0])


def turn(a, b):
    return abs((int(a) - int(b) + 2048) % 4096 - 2048)


def visited(table):
    return list(dict.fromkeys(r["scene"] for r in table))


def actor_misses(retail, engine, lags, until):
    """Rows of the cast off in place, heading and clip, at the same op."""
    at = {(int(r["tick"]), r["flat"]): r for r in engine}
    marks = [v for v, _ in lags]
    miss = {"rows": 0, "place": 0, "heading": 0, "clip": 0}
    worst = defaultdict(int)
    for r in retail:
        v = int(r["vsync"])
        k = bisect.bisect_right(marks, v) - 1
        if k < 0 or v > until:
            continue
        e = at.get((v + lags[k][1], r["flat"]))
        if e is None:
            continue
        miss["rows"] += 1
        bad = max(abs(int(r["x"]) - int(e["x"])), abs(int(r["z"]) - int(e["z"]))) > NEAR
        miss["place"] += bad
        head = turn(r["heading"], e["heading"]) > TURN
        miss["heading"] += head
        # Clip 0 is an actor with none: the engine's column reads -1 there.
        clip = r["clip"] != "0" and r["clip"] != e["clip"]
        miss["clip"] += clip
        worst[r["flat"]] += bad or head or clip
    miss["worst"] = sorted(((n, f) for f, n in worst.items() if n), reverse=True)[:3]
    return miss


def cue_counts(film_mod, cache, out):
    """Retail's cue-ring pushes, those the engine makes, and the engine's own
    (`walk-film.py`'s pairing)."""
    link = out / "walk_film.csv"
    link.unlink(missing_ok=True)
    link.symlink_to((cache / "walk_film.csv").resolve())
    with contextlib.redirect_stdout(io.StringIO()):
        found = film_mod.report_cues(out) or []
    retail = [c for c in found if c["side"] == "retail"]
    return len(retail), sum(c["dt"] is not None for c in retail), len(found) - len(retail)


def walk_film():
    spec = importlib.util.spec_from_file_location("walk_film", REPO / "scripts/ci/walk-film.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def measure(film, cache, out):
    wr, we = rows(cache / "walk_film.csv"), rows(out / "engine.csv")
    ra, rr = rows(cache / "walk_film_actors.csv"), rows(out / "engine.records.csv")
    if film["flat"] is None:
        ops = align_all(ra, rr)
    else:
        ops = align(stops(ra, "vsync", "record", film["flat"]), stops(rr, "tick", "pc", film["flat"]))
    made = [(v, lag) for v, _, lag in ops if lag is not None]
    by_tick = {int(r["tick"]): r for r in we}
    shown = [(r, by_tick[int(r["vsync"])]) for r in wr if r["mode"] == "3" and int(r["vsync"]) in by_tick]
    off = sum(any(r[c] != e[c] for c in CAMERA) for r, e in shown)
    end = made[-1][0] if made else 0
    words, first = camera_words(shown, ops)
    return {
        "ops": len(ops), "made": len(made),
        "last": made[-1][1] if made else None,
        "widest": max((abs(lag) for _, lag in made), default=None),
        "camera": off, "vsyncs": len(shown),
        "camera_words": words, "camera_first": first,
        "actors": actor_misses(ra, rows(out / "engine.actors.csv"), made, end),
        "scenes": visited(wr) == visited(we),
        "steps": ops,
    }


def camera_words(shown, ops):
    """Per camera word, the vsyncs it differs on; and the first vsync any
    differs, with the retail op running then (`index` into `ops`, its `pc`,
    and the engine's lag there, `None` where the engine never made it)."""
    words, first = {c: 0 for c in CAMERA}, None
    marks = [v for v, _, _ in ops]
    for r, e in shown:
        bad = [c for c in CAMERA if r[c] != e[c]]
        for c in bad:
            words[c] += 1
        if bad and first is None:
            v = int(r["vsync"])
            k = bisect.bisect_right(marks, v) - 1
            first = {"vsync": v, "op": k, "pc": ops[k][1] if k >= 0 else None,
                     "lag": ops[k][2] if k >= 0 else None, "words": bad}
    return words, first


def camera_line(r):
    """The camera's first divergence and the words that differ, worst first."""
    f = r["camera_first"]
    if f is None:
        return "    camera: never off"
    at = "before the first op" if f["op"] < 0 else f"op {f['op']} ({f['pc']:#06x}, lag {f['lag']!s})"
    words = ", ".join(f"{c} {n}" for c, n in sorted(r["camera_words"].items(), key=lambda kv: -kv[1]) if n)
    return f"    camera first off at vsync {f['vsync']}, {at}: {'/'.join(f['words'])}; off per word: {words}"


def opening_costs(cache, film):
    """The frame-time samples retail's film measured before the walk-on
    poke, the frame in flight at the save left out: the anchor's level on
    the film's own CPU core (`LEGAIA_RC_ANCHOR_FILM`; a state's ring may
    have been measured on another, see `walk_film.rs`'s
    `film_opening_costs`). Empty without a cached film."""
    path = Path(cache) / film["name"] / "walk_film.csv"
    if not path.exists():
        return []
    out, last = [], None
    for r in rows(path):
        if int(r["vsync"]) >= POKE_AT:
            break
        cur = r.get("ring_cur")
        if cur is None or not r.get("frame_cost"):
            return []
        if last is not None and cur != last:
            out.append(r["frame_cost"])
        last = cur
    return out


def run_engine(a, film):
    out = Path(a.out) / film["name"]
    out.mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        LEGAIA_RC_WALK_FILM=film["pad"] or f"{film['frames'] + 1000}-{film['frames'] + 1001}:L2",
        LEGAIA_RC_WALK_PAGE=str(PAGE_AFTER),
        LEGAIA_RC_WALK_OUT=str(out / "engine.csv"),
        LEGAIA_RC_WALK_TICKS=str(film["frames"]),
        RUST_LOG="error",
    )
    # The model as a player runs it, unless an anchor is asked for: the level a
    # film opens on is not one play has.
    if not (a.state_anchor or a.film_anchor):
        env.setdefault("LEGAIA_RC_NO_COST_ANCHOR", "1")
    if a.film_anchor and (costs := opening_costs(a.cache, film)) and "LEGAIA_RC_ANCHOR_FILM" not in env:
        env["LEGAIA_RC_ANCHOR_FILM"] = ",".join(costs)
    if film["x"] is not None:
        env["LEGAIA_RC_WALK_POKE"] = poke(film)
    # Retail's own frame step and random word, a vsync at a time: what stays off is not the pacing model's.
    env.update({f"LEGAIA_SEAT_WALK_{k.upper()}": str(Path(a.cache).resolve() / film["name"] / "walk_film.csv")
                for k in a.seat})
    # No movie plays in a film: how long one runs is the recording's, and when it opens is the engine's.
    env["LEGAIA_SEAT_WALK_MOVIE"] = str(Path(a.cache).resolve() / film["name"] / "walk_film.csv")
    engine = os.environ.get("LEGAIA_ENGINE_BIN") or str(REPO / "target/release-test/legaia-engine")
    with open(out / "engine.log", "w") as log:
        subprocess.run(
            [engine, "retail-compare", "--out", str(out / "rc"),
             "--library", a.library, "--extracted-root", str(REPO / "extracted"),
             "--manifest", a.manifest, "--filter", "=" + film["state"]],
            cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    return out


def record(a, film):
    out = Path(a.cache) / film["name"]
    out.mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ, LEGAIA_PAD_SCRIPT=film["pad"] or "", LEGAIA_PAGE_AFTER=str(PAGE_AFTER),
        LEGAIA_SHOT_EVERY=str(a.shots))
    if film["x"] is not None:
        env["LEGAIA_POKE"] = poke(film)
    with open(out / "probe.log", "w") as log:
        subprocess.run(
            ["timeout", "--kill-after=5", "1500", "bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"),
             "--fast", "--headless", "--iso", a.iso, "--scenario", film["state"],
             "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_walk_film.lua"),
             "--frames", str(film["frames"]), "--out-dir", str(out)],
            cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)


def ratchet_row(r, cache):
    """One film's ratcheted row, or `None` when the engine made no stop."""
    if r["last"] is None:
        return None
    return {
        "recording": hashlib.sha1((cache / "walk_film_actors.csv").read_bytes()).hexdigest()[:12],
        "ops": r["ops"], "made": r["made"], "last": r["last"], "widest": r["widest"],
        "camera": r["camera"], "vsyncs": r["vsyncs"], "scenes": int(r["scenes"]),
    }


# Each ratcheted key: (better, key) where better compares (new, old).
RATCHET = (
    ("made", lambda new, old: new >= old),
    ("last", lambda new, old: abs(new) <= abs(old)),
    ("widest", lambda new, old: new <= old),
    ("camera", lambda new, old: new <= old),
    ("scenes", lambda new, old: new >= old),
)


def compare(base, got, errors, names):
    """`(failures, rises)` of the measured films against the baseline; every film of the set is owed."""
    failures, rises = [], []
    for name in names:
        g, w = got.get(name), base.get(name)
        if g is None:
            failures.append(f"{name}: {errors.get(name, 'not measured')}")
            continue
        if w is None:
            failures.append(f"{name}: no baseline row")
            continue
        if g["recording"] != w["recording"]:
            failures.append(f"{name}: scored against recording {g['recording']}, the baseline holds {w['recording']}")
            continue
        for key, ok in RATCHET:
            if g[key] == w[key]:
                continue
            line = f"{name}: {key} {w[key]} -> {g[key]}"
            (rises if ok(g[key], w[key]) else failures).append(line)
    return failures, rises


def propose(base, got):
    out = json.loads(json.dumps(base))
    for name, g in got.items():
        w = out.get(name)
        if w is None or w.get("recording") != g["recording"]:
            out[name] = dict(g)
            continue
        for key, ok in RATCHET:
            if ok(g[key], w[key]):
                w[key] = g[key]
        w["ops"], w["vsyncs"] = g["ops"], g["vsyncs"]
    return dict(sorted(out.items()))


def totals(rows):
    """The set's sums: |last|, widest, camera-off vsyncs over all vsyncs."""
    cam, vs = sum(r["camera"] for r in rows), sum(r["vsyncs"] for r in rows)
    return sum(abs(r["last"]) for r in rows), sum(r["widest"] for r in rows), cam, vs


def self_test():
    r = [(10, 1), (20, 2), (30, 1), (40, 3)]
    assert align(r, [(10, 1), (21, 2), (32, 1), (42, 3)]) == [(10, 1, 0), (20, 2, 1), (30, 1, 2), (40, 3, 2)]
    assert align(r[:2], [(10, 1), (33, 1)]) == [(10, 1, 0), (20, 2, None)]
    assert turn(4090, 5) == 11 and turn(3072, -1024) == 0
    lags = [(0, 0), (10, 2)]
    base = {"x": "0", "z": "0", "heading": "0", "clip": "1"}
    retail = [dict(base, vsync="12", flat="4"), dict(base, vsync="90", flat="4")]
    m = actor_misses(retail, [dict(base, tick="14", flat="4", x="100")], lags, 50)
    assert (m["rows"], m["place"], m["heading"]) == (1, 1, 0)
    assert len({f["name"] for f in films()}) == len(list(films())), "a film name repeats"
    row = {"recording": "x", "ops": 9, "made": 8, "last": -3, "widest": 5, "camera": 10, "vsyncs": 99, "scenes": 1}
    for change, worse in (({"last": 2}, False), ({"last": 4}, True), ({"last": -4}, True), ({"made": 7}, True),
                          ({"widest": 4, "camera": 9}, False), ({"scenes": 0}, True), ({"recording": "y"}, True)):
        f, _ = compare({"f": row}, {"f": {**row, **change}}, {}, ["f"])
        assert bool(f) == worse, (change, f)
    assert compare({}, {}, {"f": "no engine film"}, ["f"])[0] == ["f: no engine film"]
    assert propose({"f": row}, {"f": {**row, "last": 1, "widest": 7}})["f"] == {**row, "last": 1}
    shown = [({"vsync": str(v), **dict.fromkeys(CAMERA, "0")}, dict.fromkeys(CAMERA, "0")) for v in (5, 15, 25)]
    shown[1][1]["yaw"] = shown[2][1]["yaw"] = shown[2][1]["h"] = "1"
    words, first = camera_words(shown, [(10, 1, 0), (20, 2, None)])
    assert (words["yaw"], words["h"], words["pitch"]) == (2, 1, 0)
    assert first == {"vsync": 15, "op": 0, "pc": 1, "lag": 0, "words": ["yaw"]}
    assert camera_words(shown[:1], [])[1] is None
    print("[cutscene-films] self-test ok")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--set", default=str(SET), help="another film list (its recordings go with --cache); its ratchet needs --baseline")
    ap.add_argument("--baseline", help="the baseline another --set is held to (default: the committed set's)")
    ap.add_argument("--cache", default=str(CACHE), help="where the retail sides are kept")
    ap.add_argument("--library", default=str(REPO / "saves/library"), help="the save-state library the engine side seeds from")
    ap.add_argument("--manifest", default=str(REPO / "scripts/scenarios.toml"), help="the scenario manifest that names its states")
    ap.add_argument("--state-anchor", action="store_true",
                    help="anchor the frame-cost model on the state's measured frames; a film runs on the "
                         "model's own price without it, as play does; never with the ratchet")
    ap.add_argument("--film-anchor", action="store_true",
                    help="anchor the frame-cost model on retail's opening frames (the film's CPU core), "
                         "not the state's ring (LEGAIA_RC_ANCHOR_FILM; opt-in)")
    ap.add_argument("--seat", default="", type=lambda v: [k for k in v.split(",") if k],
                    help="run the engine on retail's recorded `step` and / or `rand` (comma list): "
                         "what stays off is not the frame-cost model's or the random stream's; never with the ratchet")
    ap.add_argument("--out", default=str(REPO / "captures/films/cutscene"))
    ap.add_argument("--record", action="store_true", help="record the retail sides the cache lacks first")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--shots", type=int, default=60, help="a retail screenshot every this many vsyncs")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--no-engine", action="store_true", help="score the engine sides already under --out")
    ap.add_argument("--ops", action="store_true", help="list each op the lag changes on")
    ap.add_argument("--brief", action="store_true", help="omit each film's camera divergence line")
    ap.add_argument("--json", help="write every film's figures here")
    ap.add_argument("--check", action="store_true", help="never record; fail below the baseline or on an owed film")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--bless", action="store_true", help="write the committed baseline (the better of it and the measurement)")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    baseline = Path(a.baseline) if a.baseline else BASELINE
    if a.propose and Path(a.propose).resolve() == baseline.resolve():
        sys.exit("--propose writes a candidate; --bless writes the committed baseline")
    if not set(a.seat) <= {"step", "rand"}:
        ap.error("--seat takes step and rand")
    ratchet = a.check or a.propose or a.bless
    if ratchet and a.seat:
        ap.error("--seat is a diagnosis: the baseline holds the engine's own steps")
    if ratchet and (a.state_anchor or a.film_anchor):
        ap.error("an anchor is a diagnosis: the baseline holds the price play runs on")
    if ratchet:
        a.record = False
    only = set(a.only.split(",")) if a.only else None
    if ratchet and (Path(a.set).resolve() == SET.resolve()) != (baseline.resolve() == BASELINE.resolve()):
        ap.error("the committed baseline holds the committed set only: another set names its own with --baseline")
    todo = [f for f in films(a.set) if only is None or f["name"] in only]

    def held(f):
        return (Path(a.cache) / f["name"] / "walk_film_actors.csv").exists()

    if ratchet and not any(held(f) for f in todo):
        print(f"[skip] none of the set's {len(todo)} recordings is on this machine ({a.cache})")
        return 0
    if a.record:
        if not a.iso:
            print("[skip] --record needs --iso or LEGAIA_DISC_BIN")
            return 0
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            list(pool.map(lambda f: record(a, f), [f for f in todo if not held(f)]))
    missing = [f["name"] for f in todo if not held(f)]
    todo = [f for f in todo if held(f)]
    if missing and not ratchet:
        print(f"[skip] no retail side for {len(missing)}: {', '.join(missing[:6])}" + (" ..." if len(missing) > 6 else ""))
    if not todo:
        return 0
    errors = {name: "no cached recording" for name in missing}

    def engine(f):
        try:
            run_engine(a, f)
        except subprocess.CalledProcessError as e:
            errors[f["name"]] = f"engine exited {e.returncode} (see {Path(a.out) / f['name'] / 'engine.log'})"

    if not a.no_engine:
        lane_guards.require_oracles(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine",
                                    "cutscene-films")
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            list(pool.map(engine, todo))
    todo = [f for f in todo if f["name"] not in errors]
    cue_report = walk_film()
    print(f'{"film":<16}{"ops":>9}{"last":>6}{"widest":>7}{"camera off":>12}'
          f'{"actor rows":>11}{"place":>7}{"turn":>6}{"clip":>6}  cues R/pair/E-only')
    results = {}
    rows_by = {}
    for f in todo:
        cache, out = Path(a.cache) / f["name"], Path(a.out) / f["name"]
        if not (out / "engine.records.csv").is_file():
            errors[f["name"]] = f"no engine film (see {out / 'engine.log'})"
            continue
        r = results[f["name"]] = measure(f, cache, out)
        row = ratchet_row(r, cache)
        if row is None:
            errors[f["name"]] = "the engine makes none of retail's stops"
        else:
            rows_by[f["name"]] = row
        r["cues"] = cue_counts(cue_report, cache, out)
        m, c = r["actors"], r["cues"]
        print(f'{f["name"]:<16}{r["made"]:>4}/{r["ops"]:<4}{r["last"]!s:>6}{r["widest"]!s:>7}'
              f'{r["camera"]:>6}/{r["vsyncs"]:<5}{m["rows"]:>11}{m["place"]:>7}{m["heading"]:>6}{m["clip"]:>6}'
              f'  {c[0]}/{c[1]}/{c[2]}' + ("" if r["scenes"] else "  SCENES DIFFER"))
        if not a.brief:
            print(camera_line(r))
        if a.ops:
            lag = 0
            for v, pc, d in r["steps"]:
                if d is None:
                    print(f"    {v:>6} {pc:#06x} not made")
                elif d != lag:
                    print(f"    {v:>6} {pc:#06x} {lag:+} -> {d:+}")
                    lag = d
    done = [r for r in results.values() if r["last"] is not None]
    within = sum(abs(r["last"]) <= 4 for r in done)
    cam, vs = sum(r["camera"] for r in done), sum(r["vsyncs"] for r in done)
    print(f"[cutscene-films] {len(results)} films; {within} end within 4 vsyncs of retail; "
          f"camera off on {cam} of {vs} vsyncs ({cam / max(vs, 1):.1%})")
    t = totals(list(rows_by.values()))
    print(f"[cutscene-films] set totals: |last| {t[0]}, widest {t[1]}, camera off {t[2]}/{t[3]} ({t[2] / max(t[3], 1):.1%})")
    if a.json:
        Path(a.json).write_text(json.dumps(results, indent=1) + "\n")
    if not ratchet:
        return 0
    names = [f["name"] for f in films(a.set) if only is None or f["name"] in only]
    full = json.loads(baseline.read_text())["films"] if baseline.exists() else {}
    base = {k: v for k, v in full.items() if k in names}
    failures, rises = compare(base, rows_by, errors, names)
    bt = totals([base[n] for n in names if n in base])
    print(f"[cutscene-films] {len(rows_by)} of {len(names)} films measured, {len(base)} baselined; "
          f"{len(failures)} below baseline or owed, {len(rises)} above; baseline totals |last| {bt[0]}, "
          f"widest {bt[1]}, camera off {bt[2]}/{bt[3]}")
    for line in failures:
        print(f"  [below] {line}")
    for line in rises:
        print(f"  [above] {line}")
    if a.propose or a.bless:
        target = baseline if a.bless else Path(a.propose)
        target.write_text(json.dumps({"films": propose(full, rows_by)}, indent=2) + "\n")
        print(f"[{'bless' if a.bless else 'propose'}] {target}")
    return 1 if (a.check and failures) else 0


if __name__ == "__main__":
    sys.exit(main())
