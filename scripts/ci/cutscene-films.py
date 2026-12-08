#!/usr/bin/env python3
"""Cutscene films: scripted field beats, retail against the engine, op by op.

Each film of `scripts/ci/film-sets/cutscene.txt` starts from a retail library
state, stands the player on a beat's walk-on tile on both sides and lets the
record run. Per film this reports:

    ops       the record's program counter: how many of retail's stops the
              engine makes, and how many vsyncs off the last and the widest are
    camera    vsyncs on which any of the eight camera words differs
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
"""

import argparse
import bisect
import concurrent.futures
import contextlib
import csv
import importlib.util
import io
import json
import os
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/cutscene.txt"
CACHE = REPO / "captures/film-retail/cutscene"
CAMERA = ("pitch", "yaw", "h", "eye_x", "eye_y", "eye_z", "focus_x", "focus_z")
POKE_AT, PAGE_AFTER = 30, 16
NEAR, TURN = 32, 64


def films(path=SET):
    for line in Path(path).read_text().splitlines():
        line = line.split("#", 1)[0].split()
        if line:
            name, state, frames, x, z, flat = line
            yield {"name": name, "state": state, "frames": int(frames), "x": int(x), "z": int(z), "flat": int(flat)}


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
    ops = align(stops(ra, "vsync", "record", film["flat"]), stops(rr, "tick", "pc", film["flat"]))
    made = [(v, lag) for v, _, lag in ops if lag is not None]
    by_tick = {int(r["tick"]): r for r in we}
    shown = [(r, by_tick[int(r["vsync"])]) for r in wr if r["mode"] == "3" and int(r["vsync"]) in by_tick]
    off = sum(any(r[c] != e[c] for c in CAMERA) for r, e in shown)
    end = made[-1][0] if made else 0
    return {
        "ops": len(ops), "made": len(made),
        "last": made[-1][1] if made else None,
        "widest": max((abs(lag) for _, lag in made), default=None),
        "camera": off, "vsyncs": len(shown),
        "actors": actor_misses(ra, rows(out / "engine.actors.csv"), made, end),
        "scenes": visited(wr) == visited(we),
        "steps": ops,
    }


def run_engine(a, film):
    out = Path(a.out) / film["name"]
    out.mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        LEGAIA_RC_WALK_FILM=f"{film['frames'] + 1000}-{film['frames'] + 1001}:L2",
        LEGAIA_RC_WALK_PAGE=str(PAGE_AFTER),
        LEGAIA_RC_WALK_POKE=f"{POKE_AT}:{film['x']}:{film['z']}",
        LEGAIA_RC_WALK_OUT=str(out / "engine.csv"),
        LEGAIA_RC_WALK_TICKS=str(film["frames"]),
        RUST_LOG="error",
    )
    engine = os.environ.get("LEGAIA_ENGINE_BIN") or str(REPO / "target/release-test/legaia-engine")
    with open(out / "engine.log", "w") as log:
        subprocess.run(
            [engine, "retail-compare", "--out", str(out / "rc"),
             "--library", str(REPO / "saves/library"), "--extracted-root", str(REPO / "extracted"),
             "--manifest", str(REPO / "scripts/scenarios.toml"), "--filter", "=" + film["state"]],
            cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    return out


def record(a, film):
    out = Path(a.cache) / film["name"]
    out.mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ, LEGAIA_PAD_SCRIPT="", LEGAIA_PAGE_AFTER=str(PAGE_AFTER),
        LEGAIA_POKE=f"{POKE_AT}:{film['x']}:{film['z']}", LEGAIA_SHOT_EVERY=str(a.shots))
    with open(out / "probe.log", "w") as log:
        subprocess.run(
            ["timeout", "--kill-after=5", "1500", "bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"),
             "--fast", "--headless", "--iso", a.iso, "--scenario", film["state"],
             "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_walk_film.lua"),
             "--frames", str(film["frames"]), "--out-dir", str(out)],
            cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT, check=False)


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
    print("[cutscene-films] self-test ok")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--cache", default=str(CACHE), help="where the retail sides are kept")
    ap.add_argument("--out", default=str(REPO / "captures/films/cutscene"))
    ap.add_argument("--record", action="store_true", help="record the retail sides the cache lacks first")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--shots", type=int, default=60, help="a retail screenshot every this many vsyncs")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--no-engine", action="store_true", help="score the engine sides already under --out")
    ap.add_argument("--ops", action="store_true", help="list each op the lag changes on")
    ap.add_argument("--json", help="write every film's figures here")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    only = set(a.only.split(",")) if a.only else None
    todo = [f for f in films() if only is None or f["name"] in only]

    def held(f):
        return (Path(a.cache) / f["name"] / "walk_film_actors.csv").exists()

    if a.record:
        if not a.iso:
            print("[skip] --record needs --iso or LEGAIA_DISC_BIN")
            return 0
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            list(pool.map(lambda f: record(a, f), [f for f in todo if not held(f)]))
    missing = [f["name"] for f in todo if not held(f)]
    todo = [f for f in todo if held(f)]
    if missing:
        print(f"[skip] no retail side for {len(missing)}: {', '.join(missing[:6])}" + (" ..." if len(missing) > 6 else ""))
    if not todo:
        return 0
    if not a.no_engine:
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            list(pool.map(lambda f: run_engine(a, f), todo))
    cue_report = walk_film()
    print(f'{"film":<16}{"ops":>9}{"last":>6}{"widest":>7}{"camera off":>12}'
          f'{"actor rows":>11}{"place":>7}{"turn":>6}{"clip":>6}  cues R/pair/E-only')
    results = {}
    for f in todo:
        cache, out = Path(a.cache) / f["name"], Path(a.out) / f["name"]
        r = results[f["name"]] = measure(f, cache, out)
        r["cues"] = cue_counts(cue_report, cache, out)
        m, c = r["actors"], r["cues"]
        print(f'{f["name"]:<16}{r["made"]:>4}/{r["ops"]:<4}{r["last"]!s:>6}{r["widest"]!s:>7}'
              f'{r["camera"]:>6}/{r["vsyncs"]:<5}{m["rows"]:>11}{m["place"]:>7}{m["heading"]:>6}{m["clip"]:>6}'
              f'  {c[0]}/{c[1]}/{c[2]}' + ("" if r["scenes"] else "  SCENES DIFFER"))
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
    if a.json:
        Path(a.json).write_text(json.dumps(results, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
