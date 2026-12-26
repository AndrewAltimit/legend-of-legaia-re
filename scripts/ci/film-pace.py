#!/usr/bin/env python3
"""Rank the battle films by how far the port drifts from retail on the port's own pacing.

    scripts/ci/film-pace.py --out DIR --jobs 8                    # film every set, then rank
    scripts/ci/film-pace.py --out DIR --only FILM,FILM --engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1
    scripts/ci/film-pace.py --out DIR --score-only --against OLD.json
    scripts/ci/film-pace.py --self-test

The strict films (`film-strict.py`) run the port on retail's frame steps and random words, so
they say nothing about pace. Here each film runs on the port's own steps and stream from the
recording's first frame on, both sides are laid over each other once, on the first frame the
scorer pairs, and never again. Everything after that is compared vsync against vsync:

    drift    mean over the action's vsyncs of |port - retail|, in vsyncs, of the frame each side shows
    worst    the widest of them
    game     the same drift with the vsyncs a frame ran past its step left out on both sides:
             what the frame steps and the pass counts part by
    over     vsyncs the action's frames ran past their step, retail / port
    length   vsyncs from the first frame to the Done band, retail / port
    steps    share of vsyncs both sides run the same frame step
    camera   share of vsyncs whose camera words (pitch, yaw, translation) differ
    picture  mean share of pixels within one 5-bit step of retail's at the same vsync (`--pictures`)
    cues     widest offset of a matched sound cue, in vsyncs; `+n` unmatched on either side
    parts at the state or arm whose length first moves the drift

A film whose state runs differ from retail's (another reaction, another turn) carries `*`: its later
drift is another game and not a price. The recordings are PCSX-Redux's and so is the timing the port
runs on; a player's session runs on a console's (`play-clock-films.py`). `--json` writes the rows,
`--against` prints every film that moved. Report only.
See docs/tooling/cast-sequence-oracle/own-pace.md.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import csv
import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
DRIVER = REPO / "scripts" / "ci" / "cast-sequence.py"
_spec = importlib.util.spec_from_file_location("film_strict", REPO / "scripts" / "ci" / "film-strict.py")
film_strict = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(film_strict)

SETS = ("seru", "seru-level", "enemy", "enemy-gaps", "strike", "monster-reaction", "arts", "reaction", "item")
GROUP = {"enemy": "enemy casts", "enemy-gaps": "enemy casts", "strike": "enemy strikes",
         "monster-reaction": "enemy strikes", "arts": "arts", "reaction": "party strings", "item": "items"}
GROUPS = ("enemy casts", "enemy strikes", "Seru", "summons", "arts", "party strings", "items")
FIRST_SUMMON = 0x99  # Juggernaut, the Sim-Seru and the Ra-Seru, above the Seru a party member learns
DONE = range(0x50, 0x53)
MODULE_BANDS = (0x35, 0x36, 0x70)  # states a cast module runs its own arms in
CAMERA = ("pitch", "yaw", "trx", "try", "trz")


def group(set_name: str, args: list[str]) -> str:
    # A monster's reaction is filmed through a party summon that hits it.
    if set_name.startswith("seru") or set_name == "monster-reaction" and "--spell" in args:
        return "summons" if int(args[args.index("--spell") + 1], 0) >= FIRST_SUMMON else "Seru"
    return GROUP[set_name]


def rows(path: Path) -> list[dict]:
    with open(path) as f:
        return list(csv.DictReader(f))


def key(r: dict) -> tuple[int, int]:
    st = int(r["st7"])
    return st, int(r["phase"]) if st in MODULE_BANDS else 0


def runs(table: list[tuple[int, tuple[int, int]]]) -> list[tuple[tuple[int, int], int, int]]:
    """`(key, first vsync, length)` of each run of one key."""
    out: list[tuple[tuple[int, int], int, int]] = []
    for t, k in table:
        if out and out[-1][0] == k:
            out[-1] = (k, out[-1][1], t - out[-1][1] + 1)
        else:
            out.append((k, t, 1))
    return out


def action_end(table: list[tuple[int, tuple[int, int]]]) -> int | None:
    """The vsync an action hands over to its Done band."""
    acted = False
    for t, (st, _) in table:
        if st in DONE:
            if acted:
                return t
        else:
            acted = True
    return None


def key_name(k: tuple[int, int]) -> str:
    return f"{k[0]:#04x}" + (f"/{k[1]}" if k[0] in MODULE_BANDS else "")


def game_times(cam: list[dict]) -> list[int]:
    """The recording's game clock on each paired row: `into`, the row's place in its state or arm with
    the vsyncs a frame ran past its step left out, over the segments behind it."""
    out, base, last = [], 0, None
    for r in cam:
        at = int(r["into"])
        if last and last[0] != r["key"]:
            base += last[1] + 1
        out.append(base + at)
        last = r["key"], at
    return out


def pixels_like(film: Path, meta: dict, tick: int):
    """Share of pixels within one 5-bit step a channel, or `None` without a frame on both sides."""
    import numpy as np
    from PIL import Image
    png = film / "engine" / f"e_{tick:05}.png"
    if meta["bpp"] != "16" or not png.is_file():
        return None
    w, h = int(meta["w"]), int(meta["h"])
    raw = np.fromfile(film / "retail" / meta["shot"], dtype="<u2")
    im = np.asarray(Image.open(png).convert("RGB"), dtype=np.int16) >> 3
    # The recorder keeps the display's top 224 rows, as the scorer crops retail's.
    n = im.shape[0]
    if raw.size != w * h or im.shape[1] != w or h < n:
        return None
    raw = raw.reshape(h, w)[:n].astype(np.int16)
    apart = np.maximum.reduce([np.abs(((raw >> (5 * c)) & 31) - im[:, :, c]) for c in range(3)])
    return float((apart <= 1).mean())


def drift_track(film: Path) -> list[tuple[int, int]]:
    """`(vsync, port - retail)` over the action's paired vsyncs, on the game clock: `score`'s `game`, a
    vsync at a time, with the vsyncs a frame ran past its step left out on both sides."""
    try:
        cam = [r for r in rows(film / "camera.csv") if r["tick"]]
        r_meta, e_meta = rows(film / "retail/meta.csv"), rows(film / "engine/meta.csv")
    except (OSError, ValueError, KeyError):
        return []
    if not cam:
        return []
    start, base = int(cam[0]["vsync"]), int(cam[0]["tick"]) - int(cam[0]["vsync"])
    stop = action_end([(int(r["vsync"]), key(r)) for r in r_meta if int(r["vsync"]) >= start])
    spent, over = {}, 0
    for r in e_meta:
        spent[int(r["tick"])] = over
        over += r.get("over") == "1"
    return [(int(r["vsync"]), int(r["tick"]) - base - start - spent[int(r["tick"])] - g)
            for r, g in zip(cam, game_times(cam))
            if (stop is None or int(r["vsync"]) < stop) and int(r["tick"]) in spent]


def score(film: Path, pictures: bool = False) -> dict | None:
    """One film's row, or `None` when it holds no pairing of both sides."""
    try:
        cam = [r for r in rows(film / "camera.csv") if r["tick"]]
        r_meta, e_meta = rows(film / "retail/meta.csv"), rows(film / "engine/meta.csv")
        r_cam = {int(r["vsync"]): r for r in rows(film / "retail/cam.csv")}
        e_cam = {int(r["tick"]): r for r in rows(film / "engine/cam.csv")}
    except (OSError, ValueError, KeyError):
        return None
    if not cam:
        return None
    start = int(cam[0]["vsync"])
    base = int(cam[0]["tick"]) - start
    r_table = [(int(r["vsync"]), key(r)) for r in r_meta if int(r["vsync"]) >= start]
    e_table = [(int(r["tick"]) - base, key(r)) for r in e_meta if int(r["tick"]) - base >= start]
    r_end, e_end = action_end(r_table), action_end(e_table)
    stop = r_end if r_end is not None else r_table[-1][0] + 1
    e_stop = e_end if e_end is not None else e_table[-1][0] + 1
    # The runs up to the Done band: what the action is made of.
    r_runs = runs([x for x in r_table if x[0] < stop])
    e_runs = runs([x for x in e_table if x[0] < e_stop])
    # A film that ends inside the action holds its last run over part of its length.
    same_game = [k for k, _, _ in r_runs] == [k for k, _, _ in e_runs]
    acted = [(int(r["vsync"]), int(r["tick"]) - base, g) for r, g in zip(cam, game_times(cam)) if int(r["vsync"]) < stop]
    spent, over = {}, 0  # the port's own game clock: the vsyncs before each tick that ran past a step
    for r in e_meta:
        spent[int(r["tick"]) - base] = over
        over += r.get("over") == "1"
    drift = [t - v for v, t, _ in acted]
    game = [(t - start - spent[t]) - g for _, t, g in acted if t in spent]
    r_over = (acted[-1][0] - start) - acted[-1][2]
    # The first length to move, and each aligned run's own share.
    shares = []
    for (rk, _, rl), (ek, _, el) in zip(r_runs, e_runs):
        if rk != ek:
            break
        shares.append((key_name(rk), el - rl))
    first = next((s for s in shares if s[1]), None)
    both = [v for v in r_cam if start <= v < stop and v + base in e_cam]
    n = max(1, len(both))
    pics = []
    if pictures and (film / "report.json").is_file():
        shown = {p["retail_vsync"]: p.get("shown_vsync") or p["retail_vsync"]
                 for p in json.loads((film / "report.json").read_text())["pairs"]}
        pics = [pixels_like(film, r, shown[int(r["vsync"])] + base) for r in r_meta
                if r["shot"] and shown.get(int(r["vsync"]), stop) < stop]
        pics = [x for x in pics if x is not None]
    try:
        snd = json.loads((film / "sound.json").read_text())
    except (OSError, ValueError):
        snd = {}
    cue = [m["engine_tick"] - base - m["retail_vsync"] for m in (*snd.get("matched", ()), *snd.get("timing", ()))
           if m.get("engine_tick") is not None]
    wide = lambda v: max(v, key=abs, default=0)  # noqa: E731
    return {
        "drift": round(sum(map(abs, drift)) / len(drift), 3), "worst": wide(drift),
        "game": round(sum(map(abs, game)) / max(1, len(game)), 3), "over": [r_over, spent.get(e_stop - 1, over)],
        "length": [stop - start, e_stop - start],
        "steps": round(sum(r_cam[v]["step"] == e_cam[v + base]["step"] for v in both) / n, 4),
        "camera": round(sum(any(r_cam[v][c] != e_cam[v + base][c] for c in CAMERA) for v in both) / n, 4),
        "picture": round(sum(pics) / len(pics), 4) if pics else None,
        "cue": wide(cue), "cues": len(cue), "cues_apart": len(snd.get("missing", ())) + len(snd.get("extra", ())),
        "same_game": same_game, "parts_at": f"{first[0]} {first[1]:+d}" if first else "-",
        "shares": [s for s in shares if s[1]],
    }


def film(name: str, args: list[str], rec: Path, out: Path, engine_env: list[str], extra: list[str], pictures: bool,
         env: dict) -> dict | None:
    """Film one cast on the port's own pacing and score it; its frames are deleted behind it."""
    d = out / name
    d.mkdir(parents=True, exist_ok=True)
    for r in ("camera.csv", "sound.json"):
        (d / r).unlink(missing_ok=True)
    if (d / "retail").is_symlink():
        (d / "retail").unlink()
    (d / "retail").symlink_to(rec)
    if "--retail-from" in args:
        i = args.index("--retail-from")
        args = args[:i] + args[i + 2:]
    # Counts, not pictures: a film's pace is in its rows, and its frames cost the GPU most of the run.
    if not pictures:
        engine_env = ["LEGAIA_DIAG_CAST_SEQ_EVERY=0", *engine_env]
        extra = ["--camera-only", *extra]
    with open(d / "film.log", "w") as log:
        subprocess.run([sys.executable, str(DRIVER), *args, *extra, "--no-build", "--engine-only",
                        *(x for kv in engine_env for x in ("--engine-env", kv)), "--out", str(d)],
                       cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT)
    got = score(d, pictures)
    if pictures:
        for f in (d / "engine").glob("e_*.png"):
            f.unlink()
        (d / "engine-key.txt").unlink(missing_ok=True)
    return got


@contextlib.contextmanager
def display():
    """The films' environment on a display of their own: on a desktop's, every tick waits its turn there."""
    env = {k: v for k, v in os.environ.items() if not k.startswith("LEGAIA_") or k in film_strict.KEPT_ENV}
    env.setdefault("XMODIFIERS", "@im=none")
    # Building every pipeline ahead takes a child longer than its film.
    env["LEGAIA_DIAG_PIPELINE_THREADS"] = "0"
    if not shutil.which("Xvfb"):
        yield env
        return
    r, w = os.pipe()
    x = subprocess.Popen(["Xvfb", "-displayfd", str(w), "-screen", "0", "1280x800x24", "-nolisten", "tcp"],
                         pass_fds=(w,), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    os.close(w)
    try:
        with os.fdopen(r) as f:
            n = f.readline().strip()
        yield env | ({"DISPLAY": f":{n}"} if n else {})
    finally:
        x.terminate()


def table(films: dict[str, dict], top: int) -> None:
    head = f"{'group':14} {'films':>5} {'drift':>7} {'game':>6} {'over R':>7} {'over P':>6} {'worst':>6} {'|length|':>8} {'steps':>6} {'camera':>6} {'picture':>7} {'cues>2':>6} {'exact pace':>10}"
    print(head)
    for g in (*GROUPS, "all"):
        v = [f for f in films.values() if g in (f["group"], "all")]
        if not v:
            continue
        mean = lambda k: sum(f[k] for f in v if f[k] is not None) / max(1, sum(f[k] is not None for f in v))  # noqa: E731,B023
        print(f"{g:14} {len(v):5} {mean('drift'):7.3f} {mean('game'):6.3f} "
              f"{sum(f['over'][0] for f in v):7} {sum(f['over'][1] for f in v):6} {max(abs(f['worst']) for f in v):6} "
              f"{sum(abs(f['length'][1] - f['length'][0]) for f in v):8} {mean('steps'):6.3f} {mean('camera'):6.3f} "
              f"{(mean('picture') or float('nan')):7.4f} {sum(abs(f['cue']) > 2 for f in v):6} {sum(f['worst'] == 0 for f in v):10}")
    print(f"\n{'film':46} {'group':14} drift  game worst  length     over      steps  camera picture  cue     parts at")
    for name, f in sorted(films.items(), key=lambda x: -x[1]["drift"])[:top]:
        pic = "-" if f["picture"] is None else f"{f['picture']:.4f}"
        apart = f"+{f['cues_apart']}" if f["cues_apart"] else ""
        print(f"{name + ('' if f['same_game'] else '*'):46} {f['group']:14} {f['drift']:5.2f} {f['game']:5.2f} {f['worst']:+5} "
              f"{f['length'][0]:5}/{f['length'][1]:<5} {f['over'][0]:4}/{f['over'][1]:<4} {f['steps']:.3f}  {f['camera']:.3f}  {pic:7} {f['cue']:+3}{apart:4}  {f['parts_at']}")


def compare(old: dict[str, dict], new: dict[str, dict], least: float) -> None:
    both = old.keys() & new.keys()
    total = lambda s, k: sum(s[f][k] for f in both)  # noqa: E731
    print(f"\n{len(both)} films on both sides: summed drift {total(old, 'drift'):.1f} -> {total(new, 'drift'):.1f}, summed "
          f"|length| {sum(abs(old[f]['length'][1] - old[f]['length'][0]) for f in both)} -> "
          f"{sum(abs(new[f]['length'][1] - new[f]['length'][0]) for f in both)}, worst film "
          f"{max(old[f]['drift'] for f in both):.2f} -> {max(new[f]['drift'] for f in both):.2f}")
    moved = sorted((new[f]["drift"] - old[f]["drift"], f) for f in both if abs(new[f]["drift"] - old[f]["drift"]) >= least)
    print(f"nearer {sum(d < 0 for d, _ in moved)}, farther {sum(d > 0 for d, _ in moved)} (by {least} or more)")
    for d, f in sorted(moved, key=lambda x: -x[0]):
        p = [("-" if s[f]["picture"] is None else f"{s[f]['picture']:.4f}") for s in (old, new)]
        print(f"  {d:+7.3f} {f:46} drift {old[f]['drift']:.2f} -> {new[f]['drift']:.2f}, picture {p[0]} -> {p[1]}, "
              f"parts at {old[f]['parts_at']} -> {new[f]['parts_at']}")


def self_test() -> int:
    t = [(0, (0x51, 0)), (1, (0x1E, 0)), (2, (0x1E, 0)), (3, (0x70, 1)), (4, (0x70, 2)), (5, (0x51, 0))]
    assert runs(t) == [((0x51, 0), 0, 1), ((0x1E, 0), 1, 2), ((0x70, 1), 3, 1), ((0x70, 2), 4, 1), ((0x51, 0), 5, 1)]
    assert action_end(t) == 5 and action_end(t[:4]) is None
    assert key_name((0x70, 3)) == "0x70/3" and key({"st7": "30", "phase": "9"}) == (30, 0)
    assert group("seru", ["--spell", "0x99"]) == "summons" and group("seru-level", ["--spell", "0x81"]) == "Seru"
    print("[film-pace] self-test ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--out", type=Path, help="one directory a set and film under here")
    ap.add_argument("--jobs", type=int, default=8, help="films at once")
    ap.add_argument("--sets", default=",".join(SETS), help="film-sets/*.txt names")
    ap.add_argument("--only", default="", metavar="FILM,..")
    ap.add_argument("--engine-env", action="append", default=[], metavar="K=V")
    ap.add_argument("--retail-steps", action="store_true", help="on retail's steps: what is left is not the pace")
    ap.add_argument("--pictures", action="store_true", help="draw and compare the frames too (several times the run)")
    ap.add_argument("--json", type=Path, help="write the rows (default <out>/pace.json)")
    ap.add_argument("--against", type=Path, metavar="JSON", help="another run's rows: print what moved")
    ap.add_argument("--least", type=float, default=0.25, help="with --against: the smallest move listed")
    ap.add_argument("--top", type=int, default=40)
    ap.add_argument("--score-only", action="store_true", help="read the rows <out>/pace.json holds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if not a.out:
        ap.error("--out is required")
    dest = a.json or a.out / "pace.json"
    if a.score_only:
        films = json.loads(dest.read_text())
    else:
        only = {f for f in a.only.split(",") if f}
        todo = []
        for s in a.sets.split(","):
            for name, words, _ in film_strict.set_films((s,)):
                if (not only or name in only) and (rec := film_strict.recording(name, words[1:])):
                    todo.append((name, words[1:], rec, s))
        if not todo or not os.environ.get("LEGAIA_DISC_BIN"):
            print("[skip] no recording of these films, or LEGAIA_DISC_BIN is unset")
            return 0
        extra = ["--retail-steps"] if a.retail_steps else []
        # The longest recordings first, so no job is left running alone at the end.
        todo.sort(key=lambda t: -(t[2] / "meta.csv").stat().st_size)
        with display() as env, concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            got = list(pool.map(lambda t: film(t[0], t[1], t[2], a.out / t[3], a.engine_env, extra, a.pictures, env), todo))
        films = {t[0]: {"group": group(t[3], t[1]), **g} for t, g in zip(todo, got) if g}
        for t, g in zip(todo, got):
            if g is None:
                print(f"[no score] {t[0]}: see {a.out / t[3] / t[0] / 'film.log'}")
        dest.write_text(json.dumps(films, indent=1) + "\n")
    table(films, a.top)
    if a.against:
        compare(json.loads(a.against.read_text()), films, a.least)
    return 0


if __name__ == "__main__":
    sys.exit(main())
