#!/usr/bin/env python3
"""NPC casts: who stands where, which way and in what pose, scene by story.

    scripts/ci/npc-casts.py --plan             # choose the entries (writes the set)
    scripts/ci/npc-casts.py --record           # retail side, only what the cache lacks
    scripts/ci/npc-casts.py                    # engine side, then the table
    scripts/ci/npc-casts.py --check            # against the baseline
    scripts/ci/npc-casts.py --propose /tmp/c.json
    scripts/ci/npc-casts.py --self-test

Two kinds of row. A `state` is a field state of the save library, as the port's
own scene entry stands its placements under the state's story. A `cast` is a
scene entered on retail under another state's story
(`scripts/pcsx-redux/autorun_scene_cast_sweep.lua`): the library holds most
scenes on one story only, and a placement's script reads the flags when the
scene loads.

Every placement is compared word for word, not on a falloff: parked or drawn,
position, heading, clip and its step, model, scale, tint, and the flag bits
that hide it, hold its height or change its draw order. A placement that its own motion stream
walks is scored on what the stream does not decide. The finished beats' seats
the still corpus copies are off. For a placement that differs the port plays
the finished events that name it, and it is the same where one of them leaves
it as retail has it.
See `docs/tooling/npc-casts.md`.
Recordings are retail-derived: never commit them.
"""
import argparse
import csv
import gzip
import hashlib
import json
import math
import os
import shutil
import subprocess
import sys
import tomllib
from collections import Counter
from pathlib import Path

import lane_guards

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/npc-casts.txt"
CACHE = REPO / "captures/film-retail/npc-casts"
BASELINE = REPO / "scripts/ci/npc-casts-baseline.json"
MANIFEST = REPO / "scripts/scenarios.toml"
LIBRARY = REPO / "saves/library"
# The state one held press from a scene change, which every entry starts from.
DOOR_STATE = "drake_castle_to_worldmap"
WINDOW, WINDOW_LEN = 0x84140, 0x1A18
FLAG_BANK, FLAG_LEN = 0x85758 - WINDOW, 0x200
PARK = 16256
# How far a motion stream carries a placement that starts on the park tile
# (`town0e` 31 walks a closed course of four tiles each way).
PARK_REACH = 1024
# The most units a stream walks a placement in one game frame.
WALK_FRAME = 16
# `+0x10`: hidden, the held animation, the talk / sort / bank classes, the
# shadow drop and the held height. Bit 23, the draw-order bit the floor sampler
# writes, is read on a drawn placement only: retail leaves a culled one's.
FLAGS = {0: "hidden", 17: "talk", 20: "bit20", 21: "shadow", 22: "bit22", 24: "bank", 29: "height", 31: "near"}
SORT = 0x0080_0000
CULLED = 2
# The longest field frame, in vsyncs.
GAME_FRAME = 4


def casts(path):
    """`[(name, scene, story, x, z)]`."""
    out = []
    for line in Path(path).read_text().splitlines():
        f = line.split("#")[0].split()
        if len(f) == 4:
            out.append((f"{f[0]}@{f[1]}", f[0], f[1], int(f[2]), int(f[3])))
    return out


def engine(exe, *args, env=None):
    return subprocess.run([str(exe), "retail-compare", "--extracted-root", str(REPO / "extracted"), *map(str, args)],
                          cwd=REPO, env=dict(os.environ, RUST_LOG="error", **(env or {})), check=False,
                          stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)


# ---- the plan --------------------------------------------------------------

def plan(exe, out, jobs):
    csv_path = out / "plan.csv"
    r = engine(exe, "--library", LIBRARY, "--manifest", MANIFEST, "--plan-casts", csv_path, "--jobs", jobs)
    if r.returncode:
        sys.exit(r.stderr)
    with open(csv_path, newline="") as f:
        rows = [r for r in csv.DictReader(f) if r["digest"] != "error"]
    rank = Counter((r["scene"], r["digest"]) for r in rows)
    lines, seen = [], set()
    for r in rows:
        key = (r["scene"], r["digest"])
        if key not in seen:
            seen.add(key)
            lines.append((r["scene"], -rank[key], f"{r['scene']} {r['story']} {r['x']} {r['z']}"))
    head = ("# NPC casts: `<scene> <story> <x> <z>`, one retail entry a cast. The story is the\n"
            "# library state whose game state the scene is entered on; the seat is the player's.\n"
            "# Chosen by `scripts/ci/npc-casts.py --plan`, a scene's most common cast first.\n")
    SET.write_text(head + "".join(x[2] + "\n" for x in sorted(lines)))
    print(f"{len(rows)} entries, {len(lines)} casts of {len({k[0] for k in seen})} scenes")


# ---- the recordings --------------------------------------------------------

def fingerprint(name):
    return hashlib.sha256(name.encode()).hexdigest()


def recording(cache, name):
    return cache / "pcsx-redux" / f"{fingerprint(name)}.sstate"


def story_window(w, scen, story):
    """The live game state of a library backup of either emulator, its flags turned over."""
    label, *turned = story.split("^")
    fp = scen[label]["backup_fingerprint"]
    path = LIBRARY / "pcsx-redux" / f"{fp}.sstate"
    if path.is_file():
        ram = w.extract_ram(path)
    else:
        data = gzip.decompress(next((LIBRARY / "mednafen").glob(fp + "*")).read_bytes())
        at = data.index(b"\x0dMainRAM.data8") + 14
        ram = data[at + 4:at + 4 + int.from_bytes(data[at:at + 4], "little")]
    state = bytearray(ram[WINDOW:WINDOW + WINDOW_LEN])
    for flag in turned:
        state[FLAG_BANK + (int(flag, 16) >> 3)] ^= 0x80 >> (int(flag, 16) & 7)
    return bytes(state)


def record(todo, cache, iso):
    sys.path.insert(0, str(REPO / "scripts/pcsx-redux"))
    import walk_actor_lists as w
    scen = {s["label"]: s for s in tomllib.loads(MANIFEST.read_text())["scenarios"]}
    todo = [c for c in todo if not recording(cache, c[0]).is_file()]
    if not todo:
        return
    raw = cache / "_raw"
    raw.mkdir(parents=True, exist_ok=True)
    (cache / "pcsx-redux").mkdir(exist_ok=True)
    lines = []
    for name, scene, story, x, z in todo:
        win = raw / f"{story}.win"
        if not win.is_file():
            win.write_bytes(story_window(w, scen, story))
        lines.append(f"{name} {scene} {x} {z} {win}\n")
    # The emulator writes each state raw: a batch at a time, packed behind it.
    for i in range(0, len(lines), 40):
        listing = raw / "casts.txt"
        listing.write_text("".join(lines[i:i + 40]))
        subprocess.run(["timeout", "--kill-after=5", "600", "bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"),
                        "--turbo", "--iso", iso, "--scenario", DOOR_STATE,
                        "--lua", str(REPO / "scripts/pcsx-redux/autorun_scene_cast_sweep.lua"),
                        "--frames", "999999", "--out-dir", str(raw)],
                       cwd=REPO, env=dict(os.environ, LEGAIA_CASTS=str(listing)), check=False,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        log = (raw / "casts.log").read_text() if (raw / "casts.log").is_file() else "no log\n"
        with open(cache / "all.log", "a") as f:
            f.write(log)
        for line in log.splitlines():
            f = line.split()
            src = raw / f"{f[0]}.sstate"
            if len(f) > 1 and f[1] == "ok" and src.is_file():
                with open(src, "rb") as a, gzip.open(recording(cache, f[0]), "wb", compresslevel=4) as b:
                    shutil.copyfileobj(a, b)
                src.unlink()
        print(f"{min(i + 40, len(lines))} of {len(lines)}: {sum(' ok ' in x for x in log.splitlines())} entered", flush=True)
    shutil.rmtree(raw)


# ---- the engine side -------------------------------------------------------

def run_states(exe, out, only, jobs):
    base = json.loads((REPO / "scripts/ci/retail-compare-baseline.json").read_text())["states"]
    names = [k for k, v in base.items() if "npcs" in v and (not only or k in only)]
    if names:
        run(exe, out / "state", LIBRARY, MANIFEST, names, jobs, out)
    return names


def run_casts(exe, out, cache, todo, jobs):
    names = [c[0] for c in todo if recording(cache, c[0]).is_file()]
    if not names:
        return names
    manifest = out / "casts.toml"
    manifest.write_text("".join(
        f'[[scenarios]]\nlabel = "{n}"\nbackup_fingerprint = "{fingerprint(n)}"\n'
        f'description = "cast"\nphase = "field"\ntopics = ["field"]\n\n' for n in names))
    # The flags each was entered on: a record that runs from the entry has
    # raised its own by the save.
    sys.path.insert(0, str(REPO / "scripts/pcsx-redux"))
    import walk_actor_lists as w
    scen = {s["label"]: s for s in tomllib.loads(MANIFEST.read_text())["scenarios"]}
    banks = out / "flags"
    banks.mkdir(exist_ok=True)
    for n in names:
        if not (banks / f"{n}.flags").is_file():
            (banks / f"{n}.flags").write_bytes(story_window(w, scen, n.split("@")[1])[FLAG_BANK:FLAG_BANK + FLAG_LEN])
    run(exe, out / "cast", cache, manifest, names, jobs, out, banks)
    return names


def run(exe, dst, library, manifest, names, jobs, out, banks=None):
    shutil.rmtree(dst, ignore_errors=True)
    dst.mkdir(parents=True)
    for n in names if banks else []:
        shutil.copy(banks / f"{n}.flags", dst)
    r = engine(exe, "--library", library, "--manifest", manifest, "--out", out / "rc", "--jobs", jobs,
               "--filter", ",".join("=" + n for n in names),
               env={"LEGAIA_DIAG_NPC_CENSUS": str(dst), "LEGAIA_DIAG_NO_PLACEMENT_SEATS": "1",
                    "LEGAIA_DIAG_NPC_EVENTS": "1"})
    if r.returncode:
        print(r.stderr[-600:])


# ---- the comparison --------------------------------------------------------

def parked(r):
    """Whether it stands on the park tile, or on a course around it."""
    edge = PARK - PARK_REACH if r["ambient"] else PARK
    return r["x"] >= edge and r["z"] >= edge


def on_bearing(rows, r, flat):
    """Whether `r` is turned to `flat`, where that walker stands or stood up to
    a game frame ago: the turn runs ahead of the walk."""
    at = rows[flat]
    way = at["heading"] * math.pi / 2048
    for back in range(WALK_FRAME + 1):
        x, z = r["x"] - at["x"] - back * math.sin(way), r["z"] - at["z"] - back * math.cos(way)
        if (x or z) and abs((r["heading"] - math.atan2(x, z) * 2048 / math.pi + 2048) % 4096 - 2048) <= 2:
            return True
    return False


def same_watch(retail, port, f):
    """A script keeps it turned to somebody a motion stream walks: each side
    faces its own."""
    r, e = retail[f], port[f]
    to = r["watch"]
    return (to in retail and to in port and retail[to]["ambient"] and port[to]["ambient"]
            and on_bearing(retail, r, to) and on_bearing(port, e, to))


def read(path):
    """`(script phase, {flat: row}, {flat: row}, {event: {flat: row}})`:
    retail, the engine, and what each finished event leaves in the engine."""
    sides, script = {"r": {}, "e": {}}, "none"
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            script = r["script"]
            row = {k: int(v, 16) if k in ("flags", "tint", "local") else int(v)
                   for k, v in r.items() if k not in ("side", "scene", "script")}
            sides.setdefault(r["side"], {})[row["flat"]] = row
    return script, sides.pop("r"), sides.pop("e"), sides


def differences(r, e):
    """The parts of one placement that differ, `{part: [retail, engine]}`."""
    if e is None:
        return {"absent": [[r["x"], r["z"]], None]}
    if parked(r) or parked(e):
        # Nothing of a parked placement is on the map but its park seat.
        if parked(r) != parked(e):
            return {"parked": [parked(r), parked(e)]}
        # One a motion stream carries drifts along its park tile's row
        # (`town0e` 31), a walk of its own as on the map.
        same = r["ambient"] or (r["x"], r["z"]) == (e["x"], e["z"])
        return {} if same else {"seat": [[r["x"], r["z"]], [e["x"], e["z"]]]}
    out = {}
    own = r["ambient"]
    if not own:
        if (r["x"], r["z"]) != (e["x"], e["z"]):
            out["seat"] = [[r["x"], r["z"]], [e["x"], e["z"]]]
        if r["heading"] != e["heading"]:
            out["heading"] = [r["heading"], e["heading"]]
        if not r["flags"] & CULLED and "seat" not in out and abs(r["y"] - e["y"]) > 1:
            out["y"] = [r["y"], e["y"]]
        if r["clip"] != e["clip"]:
            out["clip"] = [r["clip"], e["clip"]]
    if r["clip"] and r["clip"] == e["clip"] and r["rate"] != e["rate"]:
        out["rate"] = [r["rate"], e["rate"]]
    if r["scale"] != e["scale"]:
        out["scale"] = [r["scale"], e["scale"]]
    hidden = r["flags"] & e["flags"] & 1
    if not hidden and (r["blend"] != e["blend"] or r["blend"] and (r["tint"] ^ e["tint"]) & 0xFFFFFF):
        out["tint"] = [[f"{r['tint']:08x}", r["blend"]], [f"{e['tint']:08x}", e["blend"]]]
    apart = r["flags"] ^ e["flags"]
    for bit, name in FLAGS.items():
        if apart >> bit & 1:
            out[name] = [r["flags"] >> bit & 1, e["flags"] >> bit & 1]
    if not own and not r["flags"] & CULLED and "seat" not in out and apart & SORT and r["flags"] & 0x2000_0000:
        out["sort"] = [int(bool(r["flags"] & SORT)), int(bool(e["flags"] & SORT))]
    return out


def compared(retail, port):
    """`{flat: differences}`."""
    # A placement carries `0x20000`; so does an object its record made
    # touchable (`31 11`), which the port keeps with the objects: those are
    # the flats below the first placement.
    first = min(port, default=0)
    rows = {f: differences(r, port.get(f)) for f, r in retail.items()
            if f in port or first < f <= r["last"] and r["flags"] & 0x20000}
    for f, d in rows.items():
        if "heading" in d and same_watch(retail, port, f):
            del d["heading"]
    return rows


def between(r, a, b):
    """Whether retail's placement is on the step the port takes from `a` to
    `b`: its class, model, scale and clip are those of one of them, and its
    seat, height, heading and tint lie from the one to the other."""
    if r["ambient"] or parked(r) or parked(a) or parked(b):
        return False
    moving = {"seat", "y", "heading", "tint"}
    if not any(set(differences(r, x)) <= moving for x in (a, b)):
        return False

    def on_way(v, lo, hi):
        return min(lo, hi) <= v <= max(lo, hi)

    turn = (b["heading"] - a["heading"] + 2048) % 4096 - 2048
    at = (r["heading"] - a["heading"] + 2048) % 4096 - 2048
    # The tint of a placement with no blend draws nothing.
    tints = [[x["tint"] >> k & 0xFF if x["blend"] else 0 for k in (0, 8, 16)] + [x["blend"]] for x in (r, a, b)]
    return (all(on_way(r[k], a[k], b[k]) for k in ("x", "y", "z")) and on_way(at, 0, turn)
            and all(map(on_way, *tints)))


def in_frame(retail, port, around, f):
    """Whether placement `f` is retail's within `GAME_FRAME` vsyncs of the
    moment a running script was met: the script and the walk beside it land on
    different vsyncs of one game frame."""
    near = {t: c for t, c in around.items() if abs(t) <= GAME_FRAME} | {0: port}
    line = [near[t][f] for t in sorted(near) if f in near[t]]
    return (any(not compared({f: retail[f]}, {f: x})[f] for x in line)
            or any(between(retail[f], a, b) for a, b in zip(line, line[1:])))


def score(path):
    script, retail, port, sides = read(path)
    events = {k: cast for k, cast in sides.items() if k[0] == "p"}
    around = {int(k[1:]): cast for k, cast in sides.items() if k[0] == "t"}
    rows = compared(retail, port)
    # A finished event moved it: the port's own run of the event leaves it
    # where retail's did.
    moved = {}
    for f, d in rows.items():
        by = [k for k, cast in events.items() if d and f in cast and not differences(retail[f], cast[f])]
        if by:
            moved[f] = by[0]
            rows[f] = {}
    phase = [f for f, d in rows.items() if d and "absent" not in d and in_frame(retail, port, around, f)]
    for f in phase:
        rows[f] = {}
    extra = [f for f, e in port.items() if f not in retail and not parked(e)]
    return {"script": script, "placements": len(rows), "own": sum(retail[f]["ambient"] for f in rows),
            "events": moved, "phase": phase,
            "off": {f"{f} {k}": v for f, d in rows.items() for k, v in d.items()} | {f"{f} extra": [None, 1] for f in extra}}


# ---- the baseline ----------------------------------------------------------

def summary(row):
    return sorted(row["off"], key=lambda k: (int(k.split()[0]), k))


def check(rows, baseline):
    base = json.loads(baseline.read_text())["casts"]
    bad = 0
    for name, r in sorted(rows.items()):
        held = base.get(name, {}).get("off", [])
        for part in summary(r):
            if part not in held:
                flat, what = part.split()
                a, b = r["off"][part]
                print(f"[worse] {name}: flat {flat} {what} retail {a} engine {b}")
                bad += 1
    print(f"[npc-casts] {len(rows)} entries checked, {bad} parts worse; "
          f"{sum(1 for n in base if n not in rows)} of the baseline not run here")
    return 1 if bad else 0


def self_test():
    r = dict(flat=1, x=64, y=0, z=64, heading=0, flags=0x20000, clip=3, cursor=0, rate=4, model=1, scale=4096,
             tint=0, blend=0, local=0, ambient=0, pc=0)
    assert differences(r, r) == {}
    assert differences(r, None) == {"absent": [[64, 64], None]}
    assert differences(r, dict(r, x=192, heading=1024)) == {"seat": [[64, 64], [192, 64]], "heading": [0, 1024]}
    assert differences(dict(r, ambient=1), dict(r, x=192, heading=1024, clip=4)) == {}
    assert differences(dict(r, ambient=1), dict(r, x=16320, z=16320)) == {"parked": [False, True]}
    assert differences(r, dict(r, flags=0x20001)) == {"hidden": [0, 1]}
    # A tint no blend shows is not a difference, and one that shows is.
    assert differences(r, dict(r, tint=0x808080)) == {}
    assert "tint" in differences(dict(r, blend=256, tint=1), dict(r, blend=256, tint=2))
    assert differences(dict(r, flags=0x20001, blend=256), dict(r, flags=0x20001)) == {}
    # Off the map only the park seat counts.
    park = dict(r, x=16320, z=16320)
    assert differences(park, dict(park, heading=9, clip=9)) == {}
    assert differences(park, dict(park, z=16256)) == {"seat": [[16320, 16320], [16320, 16256]]}
    assert differences(r, dict(r, y=40)) == {"y": [0, 40]}
    assert differences(dict(r, flags=0x20002), dict(r, y=40)) == {}
    # A watcher of a walker: each side is turned to its own.
    walker = dict(r, flat=2, z=640, ambient=1)
    mine, theirs = dict(r, heading=2048, watch=2, last=2), dict(r, heading=3072, watch=2, last=2)
    far = dict(walker, x=640, z=64)
    assert compared({1: mine, 2: walker}, {1: theirs, 2: far})[1] == {}
    assert compared({1: mine, 2: walker}, {1: dict(theirs, heading=900), 2: far})[1]
    # On the step the port takes, and past it.
    a, b = dict(r, last=1), dict(r, x=72, last=1)
    assert in_frame({1: dict(a, x=70)}, {1: b}, {-1: {1: a}}, 1)
    assert not in_frame({1: dict(a, x=60)}, {1: b}, {-1: {1: a}}, 1)
    assert not in_frame({1: dict(a, x=70)}, {1: b}, {-GAME_FRAME - 1: {1: a}}, 1)
    assert not in_frame({1: dict(a, x=70, clip=5)}, {1: b}, {-1: {1: a}}, 1)
    print("npc-casts self-test ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--plan", action="store_true")
    ap.add_argument("--record", action="store_true")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--cache", type=Path, default=CACHE)
    ap.add_argument("--baseline", type=Path, default=BASELINE)
    ap.add_argument("--out", type=Path, default=REPO / "target/npc-casts")
    ap.add_argument("--only", default="", help="scenes, casts (scene@story) or state labels, comma-separated")
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--no-engine", action="store_true", help="score the rows already in --out")
    ap.add_argument("--propose", type=Path)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine"
    a.out.mkdir(parents=True, exist_ok=True)
    out, cache = a.out.resolve(), a.cache.resolve()
    if not a.no_engine:
        lane_guards.require_oracles(exe, "npc-casts")
    if a.plan:
        return plan(exe, out, a.jobs)
    only = {s for s in a.only.split(",") if s}
    todo = [c for c in casts(a.set) if not only or c[0] in only or c[1] in only]
    if a.record:
        record(todo, cache, a.iso)
    if not (REPO / "extracted").is_dir() or not LIBRARY.is_dir():
        print("[skip] no extracted disc or no save library on this machine")
        return 0
    if not a.no_engine:
        run_states(exe, out, only, a.jobs)
        run_casts(exe, out, cache, todo, a.jobs)
    rows = {f"{kind} {p.stem}": score(p) for kind in ("state", "cast") for p in sorted((out / kind).glob("*.csv"))}
    parts = Counter()
    for name, r in rows.items():
        parts.update(k.split()[1] for k in r["off"])
        if r["off"]:
            print(f"{name} (script {r['script']}):")
            for k in summary(r):
                flat, what = k.split()
                print(f"    flat {flat:>3} {what:8} retail {r['off'][k][0]} engine {r['off'][k][1]}")
    for kind in ("state", "cast"):
        some = [r for n, r in rows.items() if n.startswith(kind)]
        print(f"{len(some)} {kind}s, {sum(not r['off'] for r in some)} the same; "
              f"{sum(r['placements'] for r in some)} placements, {sum(r['own'] for r in some)} on a motion stream, "
              f"{sum(len(r['events']) for r in some)} where a finished event left them")
    print("off: " + (", ".join(f"{k} {n}" for k, n in sorted(parts.items())) or "none"))
    missing = [c[0] for c in todo if not recording(cache, c[0]).is_file()]
    if missing:
        print(f"{len(missing)} casts of the set have no recording: " + ", ".join(missing[:8]))
    (out / "rows.json").write_text(json.dumps(rows, indent=1) + "\n")
    if a.propose:
        body = ",\n".join(f"  {json.dumps(n)}: {json.dumps({'off': summary(r), 'parts': len(r['off'])})}"
                          for n, r in sorted(rows.items()))
        a.propose.write_text('{"casts": {\n' + body + "\n}}\n")
    if a.check:
        if not a.baseline.is_file():
            print(f"[skip] no baseline at {a.baseline}")
            return 0
        return check(rows, a.baseline)
    return 0


if __name__ == "__main__":
    sys.exit(main())
