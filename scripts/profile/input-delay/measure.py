#!/usr/bin/env python3
"""Time a controller press until the frame that answers it is on the display.

Runs `play-window` under Xvfb with an imitated pad (`pad.py`) on an imitated
display (`display_layer.c`, a Vulkan layer), and prints for each press the time
until the window read it, a tick had it, its frame was presented and its frame
was shown; the refreshes that got no new frame; and what was written to the
pad's motors. docs/tooling/frame-bench.md#input-delay
"""

import argparse
import json
import os
import random
import re
import shlex
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from pad import Pad  # noqa: E402

LAYER = "VK_LAYER_LEGAIA_fake_display"


def build_layer(out):
    lib = os.path.join(out, "libfake_display.so")
    subprocess.run(
        ["gcc", "-O2", "-shared", "-fPIC", "-o", lib, f"{HERE}/display_layer.c", "-lpthread"],
        check=True,
    )
    layer = {
        "name": LAYER, "type": "GLOBAL", "library_path": lib, "api_version": "1.3.0",
        "implementation_version": "1", "description": "A display with a refresh of its own",
    }
    with open(os.path.join(out, "fake_display.json"), "w") as f:
        json.dump({"file_format_version": "1.2.0", "layer": layer}, f)


def environment(a, out):
    env = {
        k: v for k, v in os.environ.items()
        if not k.startswith("XDG_") and k not in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS")
    }
    for name in ("HOME", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        env[name] = out
    env.update(
        XMODIFIERS="@im=none", PULSE_SERVER="/nonexistent", PIPEWIRE_REMOTE="/nonexistent",
        LEGAIA_DIAG_INPUT_TIMES="1", VK_LAYER_PATH=out, VK_INSTANCE_LAYERS=LAYER,
        LEGAIA_DIAG_DISPLAY_HZ=str(a.hz), FAKE_DISPLAY_HZ=str(a.hz), FAKE_DISPLAY_MIN_IMAGES=str(a.images),
        FAKE_DISPLAY_GPU_MS=str(a.gpu_ms), FAKE_DISPLAY_GPU_FROM=str(a.gpu_from), FAKE_DISPLAY_LOG=f"{out}/display.log",
    )
    env.update(e.split("=", 1) for e in a.env)
    return env


def first(times, at):
    return next((t for t in times if t >= at), None)


def spread(values):
    v = sorted(values)
    return (
        f"mean {statistics.mean(v):5.1f}  median {v[len(v) // 2]:5.1f}  "
        f"p95 {v[int(len(v) * 0.95)]:5.1f}  max {v[-1]:5.1f} ms"
    )


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("engine", type=os.path.abspath)
    p.add_argument("--out", type=os.path.abspath, required=True, help="folder for logs and settings")
    p.add_argument("--hz", type=float, default=60)
    p.add_argument("--images", type=int, default=2, help="fewest pictures the display hands out")
    p.add_argument("--gpu-ms", type=float, default=0, help="graphics work added to every frame")
    p.add_argument("--gpu-from", type=float, default=0, help="seconds until that work starts")
    p.add_argument("--presses", type=int, default=60)
    p.add_argument("--warm", type=float, default=20, help="seconds before the first press")
    p.add_argument("--idle", type=float, default=5, help="seconds the untouched pad is watched")
    p.add_argument("--env", action="append", default=[], metavar="NAME=VALUE")
    p.add_argument("--scene", default="town01")
    p.add_argument("--play", default="", help="more play-window options, in one string")
    a = p.parse_args()
    os.makedirs(a.out, exist_ok=True)
    build_layer(a.out)
    pad = Pad()
    time.sleep(1)
    with open(f"{a.out}/engine.log", "w") as log:
        game = subprocess.Popen(
            ["xvfb-run", "-a", "-s", "-screen 0 1920x1440x24", a.engine, "play-window",
             "--no-audio", "--disc", os.environ["LEGAIA_DISC_BIN"], "--save-dir", a.out,
             "--scene", a.scene, *shlex.split(a.play)],
            cwd=a.out, env=environment(a, a.out), stdout=log, stderr=log,
        )
        time.sleep(a.warm)
        pad.log.clear()
        time.sleep(a.idle)
        idle = list(pad.log)
        rng = random.Random(1)
        presses = []
        for _ in range(a.presses):
            presses.append(pad.button("X", True))
            time.sleep(0.09)
            pad.button("X", False)
            time.sleep(0.11 + rng.random() * 0.05)
        ended = time.monotonic()
        time.sleep(0.5)
        # The game alone: xvfb-run has the same words in its command line, and
        # ended by a signal it leaves its display server running.
        subprocess.run(["pkill", "-TERM", "-P", str(game.pid), "-f", re.escape(f"--save-dir {a.out} ")])
        game.wait()
    pad.close()

    read, ticked, presented, shown, chains = [], [], [], {}, []
    for line in open(f"{a.out}/engine.log", errors="replace"):
        if m := re.search(r"input (poll|tick) (\d+) 8000", line):
            (read if m[1] == "poll" else ticked).append(int(m[2]) / 1e9)
    for line in open(f"{a.out}/display.log"):
        if not line.endswith("\n"):
            break  # cut off where the game was ended
        f = line.split()
        if f[0] == "present":
            presented.append((int(f[1]) / 1e9, f[2]))
        elif f[0] == "flip":
            shown[f[2]] = int(f[1]) / 1e9
        elif f[0] == "swapchain":
            chains.append((int(f[1]) / 1e9, " ".join(f[2:])))
        elif f[0] == "load":
            load = line.strip()
    if a.gpu_ms:
        print(load)
    # Each change of the swapchain, and how long the display went without a
    # new picture around it.
    everything = sorted(shown.values())
    for at, what in chains[-6:]:
        before = max((t for t in everything if t < at), default=at)
        after = min((t for t in everything if t > at), default=at)
        print(f"  {at - presses[0]:+7.1f} s: {what}; {(after - before) * 1e3:.0f} ms between pictures")
    rows = []
    for press in presses:
        r, t = first(read, press), first(ticked, press)
        if r is None or t is None or t - press > 0.15:
            continue
        when, frame = next(((w, n) for w, n in presented if w >= t), (None, None))
        if frame in shown:
            rows.append([(x - press) * 1e3 for x in (r, t, when, shown[frame])])
    print(f"{len(rows)} of {len(presses)} presses at {a.hz:g} Hz")
    if rows:
        for name, column in zip(("read", "ticked", "presented", "shown"), zip(*rows)):
            print(f"  {name:9} {spread(column)}")
    flips = [t for t in shown.values() if presses[0] <= t <= ended]
    gaps = [(b - c) * a.hz for c, b in zip(flips, flips[1:])]
    missed = sum(round(g) - 1 for g in gaps if g > 1.5)
    print(f"  {missed} refreshes without a new frame, of {round((ended - presses[0]) * a.hz)}")
    print(f"  {len(idle)} writes to the untouched pad's motors in {a.idle:g} s")


if __name__ == "__main__":
    main()
