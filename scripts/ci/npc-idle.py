#!/usr/bin/env python3
"""People over time: a town left alone for 45 seconds, retail beside the port.

    scripts/ci/npc-idle.py --record               # retail side, only what the cache lacks
    scripts/ci/npc-idle.py                        # engine side, then the table
    scripts/ci/npc-idle.py --only izumi_hunters_field
    scripts/ci/npc-idle.py --own-words            # on the port's own random words and steps
    scripts/ci/npc-idle.py --check                # against the baseline
    scripts/ci/npc-idle.py --propose /tmp/npc-idle.json
    scripts/ci/npc-idle.py --self-test

The other placement checks compare an instant (a state, a scene entry) or the
seconds of one talk. This one presses nothing and compares every placement on
every vsync: where it stands, where it faces and which clip it plays.

Retail is `scripts/pcsx-redux/autorun_field_walk_film.lua` with no pad; the
engine is the walk film of the same state on retail's recorded random word and
frame step (`LEGAIA_SEAT_WALK_RAND`, `_STEP`), so a wanderer picks what retail's
picked and a difference is the port's. A vsync counts as off when retail does
not hold the engine's pose within one frame of it (`NEAR`).

See `docs/tooling/walk-film.md`, "People over time".
Output is retail-derived: never commit it.
"""
import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
import os
import subprocess
from pathlib import Path

import lane_guards

REPO = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location("npc_talks", REPO / "scripts/ci/npc-talks.py")
nt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(nt)

SET = REPO / "scripts/ci/film-sets/npc-idle.txt"
CACHE = REPO / "captures/film-retail/npc-idle"
BASELINE = REPO / "scripts/ci/npc-idle-baseline.json"
# One game frame at the slowest step the field runs at.
NEAR = 4
NO_PAD = "99999-99999:L2"


def films(path):
    rows = (line.split("#")[0].split() for line in Path(path).read_text().splitlines())
    return [(f[0], int(f[1])) for f in rows if len(f) == 2]


def record(todo, cache, iso):
    for label, vsyncs in todo:
        out = cache / label
        if (out / "walk_film.csv").is_file():
            continue
        out.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["timeout", "--kill-after=5", str(60 + vsyncs // 20), "bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"),
             "--fast", "--turbo", "--headless", "--iso", iso, "--scenario", label,
             "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_walk_film.lua"),
             "--frames", str(vsyncs), "--out-dir", str(out)],
            cwd=REPO, env=dict(os.environ, LEGAIA_PAD_SCRIPT=NO_PAD), check=False,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        n = len(nt.read(out / "walk_film.csv")) if (out / "walk_film.csv").is_file() else 0
        print(f"{label}: {n} of {vsyncs} vsyncs", flush=True)


def film(job):
    label, vsyncs, cache, out, exe, own = job
    src, dst = cache / label / "walk_film.csv", out / label
    dst.mkdir(parents=True, exist_ok=True)
    (dst / "engine.actors.csv").unlink(missing_ok=True)
    env = dict(os.environ, RUST_LOG="error", LEGAIA_RC_WALK_FILM=NO_PAD, LEGAIA_RC_WALK_TICKS=str(vsyncs),
               LEGAIA_RC_WALK_OUT=str(dst / "engine.csv"))
    if not own:
        env.update(LEGAIA_SEAT_WALK_RAND=str(src), LEGAIA_SEAT_WALK_STEP=str(src))
    r = subprocess.run(
        [str(exe), "retail-compare", "--out", str(dst / "rc"), "--library", str(nt.LIBRARY),
         "--extracted-root", str(REPO / "extracted"), "--manifest", str(nt.MANIFEST), "--filter", f"={label}"],
        cwd=REPO, env=env, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    return None if (dst / "engine.actors.csv").is_file() else f"{label}: {r.stderr.strip()[-300:]}"


def poses(track, end):
    """The pose on every vsync `1..=end`, `None` ahead of the first row."""
    out, i, hit = [], 0, None
    for v in range(1, end + 1):
        while i < len(track) and track[i][0] <= v:
            hit = nt.pose(track[i][1])
            i += 1
        out.append(hit)
    return out


def apart(retail, engine, near=NEAR):
    """`(vsyncs off, first of them, the parts that part there)`."""
    off, first, parts = 0, None, []
    for i, e in enumerate(engine):
        around = retail[max(i - near, 0):i + near + 1]
        if e in around:
            continue
        off += 1
        if first is None:
            first, r = i + 1, retail[i]
            names = ("heading", "clip", "x", "z")
            parts = [n for k, n in enumerate(names) if r is None or e is None or r[k] != e[k]]
    return off, first, parts


def compare(cache, out, label):
    """`{flat: row}` for every placement retail stands on the map."""
    raw = (cache / label / "walk_film_actors.csv").read_bytes()
    digest = hashlib.sha1(raw).hexdigest()[:12]
    ra = nt.read(cache / label / "walk_film_actors.csv")
    # Placements carry `+0x10 & 0x20000`, placed objects do not.
    rt = nt.actor_tracks([r for r in ra if r["flags"] != "" and int(str(r["flags"]), 16) & 0x20000], "vsync")
    et = nt.actor_tracks(nt.read(out / label / "engine.actors.csv"), "tick")
    end = min(nt.read(cache / label / "walk_film.csv")[-1]["vsync"], nt.read(out / label / "engine.csv")[-1]["tick"])
    rows = {}
    # A partition-0 object can carry the placement bit (`town0d` flat 8); the
    # engine's film lists partition 1 alone, whose indices follow. A placement
    # the engine drops is still caught: its baseline row is then missing.
    first_placement = min(et, default=0)
    for flat, track in sorted(rt.items()):
        if flat < first_placement or any(nt.parked(r) for _, r in track):
            continue
        r = poses(track, end)
        off, first, parts = apart(r, poses(et.get(flat, []), end)) if flat in et else (end, 1, ["absent"])
        rows[flat] = {"recording": digest, "vsyncs": end, "moves": len(set(r) - {None}) > 1,
                      "off": off, "first": first, "parts": parts}
    return rows


def check(rows, baseline):
    base, bad = json.loads(baseline.read_text())["people"], 0
    for name, r in sorted(rows.items()):
        b = base.get(name)
        if b is None:
            continue
        if b["recording"] != r["recording"]:
            print(f"[worse] {name}: the recording is another one: propose the row again")
        elif r["vsyncs"] < b["vsyncs"]:
            print(f"[worse] {name}: the film ends at vsync {r['vsyncs']}, not {b['vsyncs']}")
        elif r["off"] > b["off"]:
            print(f"[worse] {name}: {b['off']} -> {r['off']} vsyncs off, first {r['first']}")
        else:
            continue
        bad += 1
    films_here = {n.split(":")[0] for n in rows}
    gone = [n for n in base if n not in rows and n.split(":")[0] in films_here]
    for n in gone:
        print(f"[worse] {n}: no longer compared")
    print(f"[npc-idle] {len(rows)} people checked, {bad + len(gone)} worse; "
          f"{len(set(rows) - set(base))} not in the baseline")
    return 1 if bad or gone else 0


def self_test():
    def track(rows):
        return [(v, {"heading": h, "clip": c, "x": x, "z": 0}) for v, h, c, x in rows]
    a = track([(1, 0, 1, 0), (10, 0, 2, 0), (20, 0, 2, 8), (30, 0, 1, 8)])
    late = [(v + 3 * (v > 1), r) for v, r in a]
    assert apart(poses(a, 40), poses(a, 40)) == (0, None, [])
    # A frame late is the same walk, two frames late is not.
    assert apart(poses(a, 40), poses(late, 40))[0] == 0
    assert apart(poses(a, 40), poses([(v + 6 * (v > 1), r) for v, r in a], 40))[0] > 0
    # Another clip, and nobody there at all.
    assert apart(poses(a, 40), poses(track([(1, 0, 1, 0), (10, 0, 3, 0)]), 40))[1:] == (10, ["clip"])
    assert apart(poses(a, 40), poses([], 40))[0] == 40
    print("npc-idle self-test ok")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--record", action="store_true")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--cache", type=Path, default=CACHE)
    ap.add_argument("--baseline", type=Path, default=BASELINE)
    ap.add_argument("--out", type=Path, default=REPO / "target/npc-idle")
    ap.add_argument("--only", default="", help="labels, comma-separated")
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--no-engine", action="store_true", help="score the engine films already in --out")
    ap.add_argument("--own-words", action="store_true", help="film on the port's own random words and steps (no baseline)")
    ap.add_argument("--propose", type=Path)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.own_words and (a.check or a.propose):
        ap.error("--own-words has no baseline")
    only = [s for s in a.only.split(",") if s]
    todo = [f for f in films(a.set) if not only or f[0] in only]
    cache, out = a.cache.resolve(), a.out.resolve()
    if a.record:
        record(todo, cache, a.iso)
    have = [t for t in todo if (cache / t[0] / "walk_film.csv").is_file()]
    if not have:
        print("[skip] no recording of the set on this machine")
        return 0
    if not a.no_engine:
        exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine"
        lane_guards.require_oracles(exe, "npc-idle")
        with cf.ThreadPoolExecutor(a.jobs) as ex:
            for err in ex.map(film, [(*t, cache, out, exe, a.own_words) for t in have]):
                if err:
                    print("[no film]", err)
    rows = {}
    for label, _ in have:
        if (out / label / "engine.actors.csv").is_file():
            here = compare(cache, out, label)
            rows.update({f"{label}:{f}": r for f, r in here.items()})
            off = {f: r for f, r in here.items() if r["off"]}
            print(f"{label}: {len(here)} people, {sum(r['moves'] for r in here.values())} of them move, {len(off)} part")
            for f, r in off.items():
                print(f"    {f:4} {r['off']:5} of {r['vsyncs']} vsyncs off, first {r['first']} ({', '.join(r['parts'])})")
    print(f"{len(rows)} people, {sum(not r['off'] for r in rows.values())} the same on every vsync; "
          f"of {sum(r['moves'] for r in rows.values())} that move, {sum(r['moves'] and not r['off'] for r in rows.values())}")
    (out / "rows.json").write_text(json.dumps(rows, indent=1) + "\n")
    if a.propose:
        body = ",\n".join(f"  {json.dumps(n)}: {json.dumps(r)}" for n, r in sorted(rows.items()))
        a.propose.write_text('{"people": {\n' + body + "\n}}\n")
    if a.check and not a.baseline.is_file():
        print(f"[skip] no baseline at {a.baseline}")
        return 0
    return check(rows, a.baseline) if a.check else 0


if __name__ == "__main__":
    raise SystemExit(main())
