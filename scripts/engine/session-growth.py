#!/usr/bin/env python3
"""Play a desktop game for hours of its time and report what grows.

    session-growth.py --engine target/dev-fast/legaia-engine --rounds 40
    session-growth.py --engine ... --keys 600 --seed 7

The first form runs the same round again and again on the real window: a list
of scenes, the pause menu, a fight, a save and a load in each. After every
round it stands in the first scene and reads the process: resident memory,
GPU memory (nvidia-smi), open files, threads, and the CPU time of a frame.
A figure that climbs from round to round is a leak; one that settles is a
cache. The last line fits a slope over the second half.

The second form sends random keys and window sizes through X for as many
seconds, and prints every line the game logs as a warning of the GPU, an
error or a panic. It needs a display of its own and xdotool:

    xvfb-run -a -s "-screen 0 2560x1440x24" session-growth.py --keys 600 ...

The engine is a build with the test control server (`cargo build -p
legaia-engine-shell --features test-control --profile dev-fast`); see
docs/tooling/soak-harness.md.
"""
import argparse
import collections
import json
import os
import pathlib
import random
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "android"))
import phone  # noqa: E402

SCENES = ["town01", "map01", "keikoku", "koin1", "vell", "rikuroa", "jou",
          "town0b", "garmel", "retock", "map02", "nilboa", "doman", "uru"]
# Not Escape: pressed twice it quits.
KEYS = ("Up Down Left Right z x a s q w e Return BackSpace space Tab F1 F2 F3 F4 F5 F6 F7 "
        "F8 F9 F10 F11 F12 Insert Home Prior Next b c g i l m n o p r t u v 1 2 3 4 5 6 7 8 9").split()
BAD = re.compile(r"panicked|validation|wgpu.*error|\bERROR\b|out of memory|device lost", re.I)


def gpu_mib(pid):
    """GPU memory of `pid` in MiB, or None where nvidia-smi does not say."""
    try:
        out = subprocess.run(["nvidia-smi", "--query-compute-apps=pid,used_memory",
                              "--format=csv,noheader,nounits"],
                             capture_output=True, text=True, timeout=20).stdout
        rows = subprocess.run(["nvidia-smi"], capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.TimeoutExpired):
        return None
    for line in out.splitlines():
        p, _, m = line.partition(",")
        if p.strip() == str(pid) and m.strip().isdigit():
            return int(m)
    m = re.search(rf"\s{pid}\s.*?(\d+)MiB", rows)
    return int(m[1]) if m else None


def sample(pid):
    status = pathlib.Path(f"/proc/{pid}/status").read_text()
    word = lambda k: int(re.search(rf"^{k}:\s+(\d+)", status, re.M)[1])
    return {"rss_mib": round(word("VmRSS") / 1024, 1), "gpu_mib": gpu_mib(pid),
            "files": len(os.listdir(f"/proc/{pid}/fd")), "threads": word("Threads")}


DONE = collections.Counter()


def ask(c, cmd, **args):
    """A command the game may refuse in the state it is in; both are counted."""
    try:
        r = c.ask(cmd, **args)[0]
        DONE[cmd] += 1
        return r
    except phone.Failed as e:
        if "connection" in str(e):
            raise
        DONE[f"refused: {re.sub('[0-9]+', 'N', str(e))[:80]}"] += 1
        return None


def fight(c):
    """A fight from its start to its end, played by the game itself."""
    # A New Game party would lose most of them, and a lost fight ends on the title.
    ask(c, "member", slot=0, hp=9999, hp_max=9999)
    if ask(c, "auto_battle", on=True) is None or ask(c, "battle", formation="first") is None:
        return
    if ask(c, "wait", mode="Battle", ticks=1200, per_frame=10) is None:
        return
    for _ in range(100):
        ask(c, "press", buttons="cross", ticks=4, gap=26)
        ask(c, "step", ticks=300, per_frame=30)
        s = c.ask("state")[0]
        if s["mode"] != "Battle":
            DONE[f"fights ended on {s['screen']}"] += 1
            return
    DONE["fights cut off"] += 1


def one_round(c, scenes, ticks):
    for i, label in enumerate(scenes):
        ask(c, "skip_movie")
        if ask(c, "scene", label=label) is None:
            ask(c, "step", ticks=600, per_frame=20)
            ask(c, "scene", label=label)
        ask(c, "step", ticks=ticks, per_frame=10)
        ask(c, "press", buttons="start", ticks=4, gap=60)
        ask(c, "press", buttons="circle", ticks=4, gap=60)
        ask(c, "save", name="growth")
        if i % 2 == 0:
            fight(c)
        ask(c, "load", name="growth")
        ask(c, "step", ticks=120, per_frame=10)


def rounds(t, c, a):
    pid, rows = t.proc.pid, []
    for n in range(a.rounds):
        one_round(c, a.scenes, a.ticks)
        ask(c, "skip_movie")
        ask(c, "scene", label=a.scenes[0])
        ask(c, "step", ticks=300, per_frame=10)
        ask(c, "resume")
        perf = ask(c, "perf", frames=120) or {}
        state = c.ask("state")[0]
        row = {"round": n, "tick": state["tick"], **sample(pid),
               "cpu_ms": round((perf.get("cpu_ms") or {}).get("p50", 0), 2)}
        rows.append(row)
        print(json.dumps(row), flush=True)
    print(json.dumps(DONE))
    half = rows[len(rows) // 2:]
    for k in ("rss_mib", "gpu_mib", "files", "threads"):
        v = [r[k] for r in half if r[k] is not None]
        if len(v) > 1:
            print(f"{k}: {v[0]} -> {v[-1]} over the last {len(v)} rounds, "
                  f"{(v[-1] - v[0]) / (len(v) - 1):+.2f} a round")


def keys(t, c, a, log):
    if not os.environ.get("DISPLAY"):
        sys.exit("--keys needs a display")
    rng, end, pid = random.Random(a.seed), time.time() + a.keys, t.proc.pid
    win = subprocess.run(["xdotool", "search", "--sync", "--pid", str(pid)],
                         capture_output=True, text=True).stdout.split()[-1]
    x = lambda *w: subprocess.run(["xdotool", *map(str, w)], capture_output=True)
    x("windowfocus", win)
    sent, last = 0, time.time()
    while time.time() < end and t.proc.poll() is None:
        roll = rng.random()
        if roll < 0.02:
            step = ("windowsize", win, rng.randint(64, 2500), rng.randint(48, 1400))
        elif roll < 0.35:
            step = ("keydown", rng.choice(KEYS[:13]))
        elif roll < 0.6:
            step = ("keyup", rng.choice(KEYS[:13]))
        else:
            step = ("key", rng.choice(KEYS))
        sent += 1
        log.write(f"{time.time():.3f} {' '.join(map(str, step))}\n")
        x(*step)
        time.sleep(rng.choice((0.0, 0.01, 0.05, 0.2)))
        if time.time() - last > 15:
            last = time.time()
            if rng.random() < 0.5:
                ask(c, "scene", label=rng.choice(a.scenes))
            elif rng.random() < 0.5:
                ask(c, "battle", formation="first")
            s = c.ask("state", timeout=30)[0]
            print(json.dumps({"sent": sent, "screen": s["screen"], "mode": s["mode"],
                              "scene": s["scene"], "tick": s["tick"], "surface": s["surface"],
                              **sample(pid)}), flush=True)
    if t.proc.poll() is not None:
        print(f"the game ended with {t.proc.returncode} after {sent} events")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--engine", required=True)
    ap.add_argument("--disc", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--out", type=pathlib.Path, required=True, help="where the game's log goes")
    ap.add_argument("--rounds", type=int, default=20)
    ap.add_argument("--ticks", type=int, default=900, help="ticks stood in each scene")
    ap.add_argument("--scenes", type=lambda s: s.split(","), default=SCENES)
    ap.add_argument("--keys", type=float, help="seconds of random keys instead of rounds")
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    engine = pathlib.Path(a.engine).resolve()
    t = phone.Desktop(engine, a.disc, a.out, extra=("--no-audio",))
    try:
        c = t.start()
        if a.keys:
            with open(a.out / "keys.log", "w", buffering=1) as log:
                keys(t, c, a, log)
        else:
            rounds(t, c, a)
    finally:
        t.stop()
    lines = (a.out / "desktop.log").read_text(errors="replace").splitlines()
    bad = [x for x in lines if BAD.search(x)]
    print(f"{len(bad)} error lines")
    for x in bad[:20]:
        print(" ", x[:300])


if __name__ == "__main__":
    main()
