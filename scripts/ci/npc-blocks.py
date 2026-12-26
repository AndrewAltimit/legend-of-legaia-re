#!/usr/bin/env python3
"""NPCs that walk, with the player in their way: retail against the engine.

Each entry of `scripts/ci/film-sets/npc-blocks.txt` is a placement that walks.
The player is stood in front of it, left there while it walks up, and then
held into it by the pad. Both sides run on retail's random words and frame
steps, so what is compared is the port's own: the path of every placement of
the scene that walked or turned, pose by pose (seat, heading, animation), and
the path of the player.

    scripts/ci/npc-blocks.py                       # every entry with a recording
    scripts/ci/npc-blocks.py --only town01_field_card_boot:12
    scripts/ci/npc-blocks.py --record --iso DISC   # record the missing retail sides
    scripts/ci/npc-blocks.py --check               # against the baseline
    scripts/ci/npc-blocks.py --propose /tmp/b.json # a candidate baseline
    scripts/ci/npc-blocks.py --plan > scripts/ci/film-sets/npc-blocks.txt

The retail side is recorded by `autorun_field_talk_sweep.lua` into
`captures/film-retail/npc-blocks/`. The baseline holds how many paths of each
film differ; `--check` exits 1 when a film has more. Without `--check` the
exit is 1 when any path differs. No recording on this machine is a `[skip]`.
"""

import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import lane_guards  # noqa: E402
_spec = importlib.util.spec_from_file_location("npc_talks", REPO / "scripts/ci/npc-talks.py")
nt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(nt)

SET = REPO / "scripts/ci/film-sets/npc-blocks.txt"
CACHE = REPO / "captures/film-retail/npc-blocks"
# Films whose frames run past their step on some vsyncs, recorded again with
# the pacer's columns (`ring_cur`, `frame_cost`), which say when each opened.
CACHE_RING = REPO / "captures/film-retail/npc-blocks-ring"
BASELINE = REPO / "scripts/ci/npc-blocks-baseline.json"
A_SCENE = 3


def plan():
    """The placements that walked during a recorded talk, the ones that walked
    furthest first, at most `A_SCENE` a state."""
    print("# Walking placements the player is stood in front of (scripts/ci/npc-blocks.py).")
    print("# Each line: `<capture label> <flat MAN index>;...`. Written by `--plan`, from the")
    print("# placements that walked during the recordings of scripts/ci/npc-talks.py.")
    far = {}
    for path in sorted(nt.CACHE.glob("*/*.a.csv")):
        for flat, tr in nt.actor_tracks([r for r in nt.read(path) if r["flags"] != ""], "vsync").items():
            if any(nt.parked(r) or int(str(r["flags"]), 16) & 1 for _, r in tr[:1]):
                continue
            d = sum(abs(b["x"] - a["x"]) + abs(b["z"] - a["z"]) for (_, a), (_, b) in zip(tr, tr[1:])
                    if max(abs(b["x"] - a["x"]), abs(b["z"] - a["z"])) < 64)
            hit = far.setdefault(path.parent.name, {})
            hit[flat] = max(hit.get(flat, 0), d)
    for label, hit in far.items():
        best = sorted((f for f, d in hit.items() if d >= 8), key=lambda f: (-hit[f], f))[:A_SCENE]
        if best:
            print(label, ";".join(map(str, sorted(best))))


def record(todo, cache, iso):
    by_state = {}
    for label, flat in todo:
        if not (cache / label / f"{flat}.poke").is_file():
            by_state.setdefault(label, []).append(flat)
    for label, flats in by_state.items():
        out = cache / label
        out.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["timeout", "--kill-after=5", str(60 + 25 * len(flats)), "bash",
             str(REPO / "scripts/pcsx-redux/run_probe.sh"), "--turbo", "--iso", iso, "--scenario", label,
             "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_talk_sweep.lua"),
             "--frames", "999999", "--out-dir", str(out)],
            cwd=REPO, env=dict(os.environ, LEGAIA_TALKS=";".join(map(str, flats)), LEGAIA_TALK_BLOCK="1"),
            check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        done = sum((out / f"{f}.poke").is_file() for f in flats)
        print(f"{label}: {done} of {len(flats)}", flush=True)


def film(job):
    label, flat, cache, out, exe = job
    src, dst = cache / label, out / label
    dst.mkdir(parents=True, exist_ok=True)
    n = nt.read(src / f"{flat}.p.csv")[-1]["vsync"]
    poke, hold = (src / f"{flat}.poke").read_text().split()[:2]
    env = dict(os.environ, RUST_LOG="error", LEGAIA_RC_WALK_FILM=hold, LEGAIA_RC_WALK_POKE=poke,
               LEGAIA_RC_WALK_TICKS=str(n + 1), LEGAIA_RC_WALK_OUT=str(dst / f"{flat}.csv"),
               **{f"LEGAIA_SEAT_WALK_{k}": str(src / f"{flat}.p.csv") for k in nt.SEATS["rand+step"]})
    r = subprocess.run(
        [str(exe), "retail-compare", "--out", str(dst / "rc" / str(flat)), "--library", str(nt.LIBRARY),
         "--extracted-root", str(REPO / "extracted"), "--manifest", str(nt.MANIFEST), "--filter", f"={label}"],
        cwd=REPO, env=env, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    return None if (dst / f"{flat}.csv").is_file() else f"{label}:{flat}: {r.stderr.strip()[-300:]}"


def kept(caches, label, flat):
    """The first cache that holds the film."""
    return next((c for c in caches if (c / label / f"{flat}.poke").is_file()), None)


def digest(cache, label, flat):
    return hashlib.sha1((cache / label / f"{flat}.a.csv").read_bytes()).hexdigest()[:12]


def player(rows, key):
    # The engine's player clips are the locomotion bank's own numbers, and
    # retail's column holds a clip id: the path is place and heading.
    return [(r[key], dict(r, clip=0)) for r in rows]


def score(cache, out, label, flat):
    """`{who: vsyncs apart or None}`: the player, and each placement that moved."""
    paths = nt.walks(cache, out, label, flat, talker=True)
    rp, ep = nt.read(cache / label / f"{flat}.p.csv"), nt.read(out / label / f"{flat}.csv")
    # From the vsync the player is stood there, which is a poke, not a walk.
    rt, et = player(rp[8:], "vsync"), player(ep[9:], "tick")
    paths["player"] = nt.paced(rt, et, min(rp[-1]["vsync"], ep[-1]["tick"]) - nt.SETTLE)
    return paths


def check(rows, baseline):
    """The films with more paths off than their baseline row."""
    base = json.loads(baseline.read_text())["films"]
    worse = 0
    for name, r in sorted(rows.items()):
        b = base.get(name)
        if b is None:
            print(f"{name}: not in the baseline")
        elif b["recording"] != r["recording"]:
            worse += 1
            print(f"{name}: the recording is another one: propose the row again")
        elif r["off"] > b["off"]:
            worse += 1
            print(f"{name}: {r['off']} paths differ, {b['off']} in the baseline")
    gone = len(set(base) - set(rows))
    print(f"[npc-blocks] {len(rows)} films checked, {worse} worse; {gone} of the baseline not run here")
    return int(bool(worse))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--plan", action="store_true")
    ap.add_argument("--record", action="store_true")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--cache", type=Path, help="one cache in place of the two under captures/film-retail")
    ap.add_argument("--out", type=Path, default=REPO / "target/npc-blocks")
    ap.add_argument("--only", default="", help="labels, or label:flat, comma-separated")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--no-engine", action="store_true", help="score the engine films already in --out")
    ap.add_argument("--baseline", type=Path, default=BASELINE)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--propose", type=Path)
    a = ap.parse_args()
    if a.plan:
        return plan()
    only = [s for s in a.only.split(",") if s]
    todo = [(l, f) for l, f in nt.talks(a.set) if not only or l in only or f"{l}:{f}" in only]
    caches, out = [c.resolve() for c in ([a.cache] if a.cache else [CACHE_RING, CACHE])], a.out.resolve()
    if a.record:
        record([t for t in todo if not kept(caches, *t)], caches[-1], a.iso)
    have = [(l, f, c) for l, f in todo if (c := kept(caches, l, f))]
    if not have:
        print("[skip] no recording of the set on this machine")
        return 0
    if not a.no_engine:
        exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine"
        lane_guards.require_oracles(exe, "npc-blocks")
        with cf.ThreadPoolExecutor(a.jobs) as ex:
            for err in ex.map(film, [(l, f, cache, out, exe) for l, f, cache in have]):
                if err:
                    print("[no film]", err)
    rows, n, off = {}, 0, 0
    for label, flat, cache in have:
        if not (out / label / f"{flat}.actors.csv").is_file():
            off += 1
            rows[f"{label}:{flat}"] = {"off": 1 << 16, "recording": digest(cache, label, flat)}
            continue
        paths = score(cache, out, label, flat)
        n += len(paths)
        bad = [str(w) for w, d in paths.items() if d is None]
        off += len(bad)
        rows[f"{label}:{flat}"] = {"off": len(bad), "recording": digest(cache, label, flat)}
        if bad:
            print(f"{label}:{flat}: another path: {', '.join(bad)}")
    print(f"{len(have)} films of {len(todo)} planned, {n} paths, {off} differ")
    if a.propose:
        a.propose.write_text(json.dumps({"films": rows}, indent=1, sort_keys=True) + "\n")
        print(f"candidate baseline: {a.propose}")
    if a.check:
        if not a.baseline.is_file():
            print(f"[skip] no baseline at {a.baseline}")
            return 0
        return check(rows, a.baseline)
    return int(bool(off))


if __name__ == "__main__":
    sys.exit(main())
