#!/usr/bin/env python3
"""How long the game window stands still between the title and the game, and what the player
hears meanwhile. The browser page's half is start-stall-web.mjs.

    scripts/ci/start-stall.py --bin target/release/legaia-engine [--cold] [--cpus N]
        [--icd lvp] [--title-wait MS] [--rules-wait MS] [--path new-game|continue|resume]
        [--save FILE] [--walk S] [--home DIR] [--json out] [--check]

Opens the window on an Xvfb screen of its own, on new config, data and cache directories, and
presses keys through the X server as a player does: past the logos, New Game, a direction every
400 ms on the rules screen, Begin, six seconds of the opening. The window writes one line per
redraw (LEGAIA_DIAG_STALL_TRACE), and the sound is recorded off a null sink of its own, so
nothing plays on the machine's speakers.

--path continue takes the title's Continue into a copy of the save file FILE (a `saves/slot_NN.bin`);
resume starts on it as the launcher's Resume game does (`--resume-save`). --walk then walks left and
right for S seconds, over whatever doors and battles that meets. A second run on the same --home,
without --cold, is a start from the launcher after its "preparing graphics" step: its caches are full.

--cold gives every shader a salt (LEGAIA_DIAG_PIPELINE_SALT), so neither the driver's cache nor
the game's holds any of them. --icd names a Vulkan driver file (`lvp`: the CPU renderer).

--check exits 1 when a screen that takes presses stands still for more than MAX_GAP_MS or the
title's music has a hole of more than MAX_HOLE_MS before the game starts. Without
LEGAIA_DISC_BIN, Xvfb or xdotool it says so and passes.
"""

import argparse
import array
import json
import os
import random
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

MAX_GAP_MS = 150
MAX_HOLE_MS = 60
RATE = 48000
INTERACTIVE = ("title", "rules", "continue")


def say(s):
    print(f"[start-stall] {s}", flush=True)


def now_ms():
    return time.time() * 1e3


def read_trace(path):
    out = []
    try:
        with open(path) as f:
            for line in f:
                try:
                    out.append(json.loads(line))
                except ValueError:
                    pass
    except OSError:
        pass
    return out


class Run:
    def __init__(self, a, work):
        self.a, self.work = a, work
        self.trace = os.path.join(work, "trace.jsonl")
        self.level = []
        self.procs, self.keys, self.marks = [], [], {}
        self.sink = None

    def spawn(self, argv, **kw):
        p = subprocess.Popen(argv, **kw)
        self.procs.append(p)
        return p

    def open_sound(self):
        name = f"legaia_stall_{os.getpid()}"
        try:
            self.sink = subprocess.run(
                ["pactl", "load-module", "module-null-sink", f"sink_name={name}", f"rate={RATE}"],
                capture_output=True, text=True, check=True).stdout.strip()
        except (OSError, subprocess.CalledProcessError):
            say("no sound server: the music is not measured")
            return None
        self.rec = self.spawn(["parec", "-d", f"{name}.monitor", "--raw", "--format=s16le", "--channels=1",
                               f"--rate={RATE}", "--latency-msec=20"], stdout=subprocess.PIPE)
        threading.Thread(target=self.listen, daemon=True).start()
        return name

    def listen(self):
        """Every 10 ms of sound: when it arrived and its peak."""
        step = RATE // 100 * 2
        while block := self.rec.stdout.read(step):
            pcm = array.array("h", block[: len(block) // 2 * 2])
            self.level.append((now_ms(), max(map(abs, pcm), default=0)))

    def shot(self, name):
        if self.a.shots and shutil.which("ffmpeg"):
            os.makedirs(self.a.shots, exist_ok=True)
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "x11grab", "-video_size", "1280x800",
                            "-i", self.env["DISPLAY"], "-frames:v", "1", f"{self.a.shots}/{name}.png"], check=False)

    def key(self, name, hold=0.06):
        self.keys.append((now_ms(), name))
        subprocess.run(["xdotool", "keydown", name], env=self.env, check=False)
        time.sleep(hold)
        subprocess.run(["xdotool", "keyup", name], env=self.env, check=False)

    def wait_screen(self, name, timeout=120):
        end = time.time() + timeout
        while time.time() < end:
            t = read_trace(self.trace)
            if t and t[-1]["screen"] in name:
                return True
            if self.game.poll() is not None:
                raise SystemExit(f"[start-stall] the game ended ({self.game.returncode}); see {self.work}/log")
            time.sleep(0.03)
        raise SystemExit(f"[start-stall] never reached {name}; see {self.work}/log")

    def go(self):
        a = self.a
        display = f":{random.randint(3000, 9000)}"
        self.spawn(["Xvfb", display, "-screen", "0", "1280x800x24", "-nolisten", "tcp"], stderr=subprocess.DEVNULL)
        time.sleep(0.6)
        env = dict(os.environ, DISPLAY=display, XMODIFIERS="@im=none", LEGAIA_DIAG_STALL_TRACE=self.trace,
                   LEGAIA_PROFILE="1", RUST_LOG="info")
        env.pop("WAYLAND_DISPLAY", None)
        for k in ("CONFIG", "DATA", "CACHE", "STATE"):
            env[f"XDG_{k}_HOME"] = os.path.join(a.home or self.work, k.lower())
            os.makedirs(env[f"XDG_{k}_HOME"], exist_ok=True)
        env["__GL_SHADER_DISK_CACHE_PATH"] = env["XDG_CACHE_HOME"]
        env["MESA_SHADER_CACHE_DIR"] = env["XDG_CACHE_HOME"]
        if a.cold:
            env["LEGAIA_DIAG_PIPELINE_SALT"] = str(random.randint(1, 1 << 30))
        if a.icd:
            env["VK_DRIVER_FILES"] = env["VK_ICD_FILENAMES"] = f"/usr/share/vulkan/icd.d/{a.icd}_icd.json"
        sink = self.open_sound()
        if sink:
            # The ALSA default is PipeWire's own plugin or the PulseAudio one.
            env["PULSE_SINK"] = env["PIPEWIRE_NODE"] = sink
            env["PIPEWIRE_ALSA"] = json.dumps({"target.object": sink})
        self.env = env
        argv = [a.bin, "play-window", "--disc", os.environ["LEGAIA_DISC_BIN"]] + a.extra
        argv += [] if a.path == "resume" else ["--boot-ui"]
        if a.cpus:
            argv = ["taskset", "-c", f"0-{a.cpus - 1}"] + argv
        if a.save:
            saves = os.path.join(self.work, "saves")
            os.makedirs(saves)
            copy = os.path.join(saves, "slot_00.bin")
            shutil.copy(a.save, copy)
            argv += ["--save-dir", saves] + (["--resume-save", copy] if a.path == "resume" else [])
        self.marks["start"] = now_ms()
        self.game = self.spawn(argv, env=env, stdout=open(f"{self.work}/log", "w"), stderr=subprocess.STDOUT)
        if a.path == "resume":
            self.marks["picked"] = self.marks["begun"] = now_ms()
        self.wait_screen(("logos", "title") if a.path != "resume" else ("game",))
        subprocess.run("xdotool search --name Legaia windowfocus", shell=True, env=env, capture_output=True, check=False)
        if a.path == "resume":
            return self.play()
        time.sleep(1.8)
        self.key("Return")
        self.wait_screen(("title",))
        time.sleep(a.title_wait / 1e3)
        if a.path == "continue":
            self.key("Down")
            time.sleep(0.3)
        self.marks["picked"] = now_ms()
        self.key("Return")
        if a.path == "continue":
            # The slot, a few seconds of card check, the save, and Yes, which is above No.
            for wait, key in ((1, "z"), (6, "z"), (1.5, "Up"), (0.4, "z")):
                time.sleep(wait)
                self.shot(f"continue-{key}{wait}")
                self.marks["begun"] = now_ms()
                self.key(key)
            self.wait_screen(("loading", "game"), 10)
            return self.play()
        self.wait_screen(("rules",))
        end = time.time() + a.rules_wait / 1e3
        n = 0
        while time.time() < end:
            time.sleep(0.34)
            self.key("Up" if n % 2 else "Down")
            n += 1
        time.sleep(0.6)
        self.shot("rules")
        time.sleep(0.6)
        self.marks["begun"] = now_ms()
        self.key("Return")
        time.sleep(0.2)
        self.shot("loading")
        self.play()

    def play(self):
        self.wait_screen(("game",))
        time.sleep(6)
        self.shot("game")
        end = time.time() + self.a.walk
        n = 0
        while time.time() < end:
            self.key("Left" if n % 2 else "Right", hold=1.6)
            n += 1
        self.marks["end"] = now_ms()

    def close(self):
        for p in reversed(self.procs):
            p.terminate()
        for p in self.procs:
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()
        if self.sink:
            for _ in range(5):
                if not subprocess.run(["pactl", "unload-module", self.sink], capture_output=True).returncode:
                    break
                time.sleep(1)
            else:
                say(f"the null sink is still loaded: pactl unload-module {self.sink}")


def judge(run):
    m, frames = run.marks, read_trace(run.trace)
    gaps = {}
    for was, f in zip(frames, frames[1:]):
        # From the end of one redraw to the end of the next.
        t0, t1 = was["t"] + was["ms"], f["t"] + f["ms"]
        g = gaps.setdefault(f["screen"], {"frames": 0, "longest": 0, "over100": 0, "stood": 0, "at": 0})
        g["frames"] += 1
        if t1 - t0 > g["longest"]:
            g["longest"], g["at"] = t1 - t0, t0 - m["picked"]
        if t1 - t0 > 100:
            g["over100"] += 1
            g["stood"] += t1 - t0
    answers = []
    bits = {"Up": 0x10, "Down": 0x40}
    for t, k in run.keys:
        if k in bits and m["picked"] < t < m["begun"]:
            hit = next((f for f in frames if f["t"] + f["ms"] > t and f["took"] & bits[k]), None)
            answers.append(hit and round(hit["t"] + hit["ms"] - t))
    game = next((f["t"] + f["ms"] for f in frames if f["t"] > m["begun"] and f["screen"] == "game"), None)
    out = {"gaps": gaps, "answers": answers, "begin_to_game": game and game - m["begun"]}
    if run.level:
        def hole(a, b):
            """The longest silence in a..b, and the longest wait for the recorder itself, which on a
            busy machine is not the game's."""
            heard = [a] + [t for t, v in run.level if a <= t <= b and v > 3] + [b]
            came = [a] + [t for t, _ in run.level if a <= t <= b] + [b]
            longest = lambda ts: max((y - x, x - m["picked"]) for x, y in zip(ts, ts[1:]))
            return longest(heard) + (longest(came)[0],)
        out["music_hole"] = hole(m["picked"] - 1000, m["begun"])
        out["load_hole"] = hole(m["begun"], game or m["begun"])
        out["level"] = run.level
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--bin", default="target/release/legaia-engine")
    ap.add_argument("--cold", action="store_true")
    ap.add_argument("--cpus", type=int, default=0)
    ap.add_argument("--icd", default="")
    ap.add_argument("--title-wait", type=int, default=1500)
    ap.add_argument("--rules-wait", type=int, default=6000)
    ap.add_argument("--home", default="", help="keep the config, data and cache directories here")
    ap.add_argument("--path", choices=("new-game", "continue", "resume"), default="new-game")
    ap.add_argument("--save", default="")
    ap.add_argument("--walk", type=float, default=0)
    ap.add_argument("--json", default="")
    ap.add_argument("--shots", default="", help="keep a picture of each screen in this directory")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("extra", nargs="*", help="further play-window arguments, after --")
    a = ap.parse_args()
    if not os.path.exists(os.environ.get("LEGAIA_DISC_BIN", "")):
        say("skipped: LEGAIA_DISC_BIN is not set")
        return 0
    if not (shutil.which("Xvfb") and shutil.which("xdotool")):
        say("skipped: Xvfb and xdotool are needed")
        return 0
    if a.path != "new-game" and not a.save:
        ap.error(f"--path {a.path} needs --save")
    # A run stopped from outside still closes its game, its screen and its sink.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    work = tempfile.mkdtemp(prefix="legaia-stall-")
    run = Run(a, work)
    try:
        run.go()
        run.stopped = now_ms()
    finally:
        run.close()
    v = judge(run)
    if a.json:
        json.dump({"verdict": v, "marks": run.marks, "keys": run.keys, "frames": read_trace(run.trace)}, open(a.json, "w"))
    for s, g in v["gaps"].items():
        say(f"{s:9} {g['frames']:5} frames, longest gap {g['longest']:.0f} ms (at {g['at']:.0f} ms from New Game), "
            f"{g['over100']} over 100 ms, {g['stood']:.0f} ms of them")
    say(f"rules: presses answered after {', '.join(map(str, v['answers']))} ms")
    if "music_hole" in v:
        say(f"music: longest hole {v['music_hole'][0]:.0f} ms (at {v['music_hole'][1]:.0f}) from the title to Begin, "
            f"{v['load_hole'][0]:.0f} ms (at {v['load_hole'][1]:.0f}) from Begin to the game's first frame; "
            f"the recorder itself waited {v['music_hole'][2]:.0f} and {v['load_hole'][2]:.0f} ms at most")
    b = v["begin_to_game"]
    say(f"Begin to the game's first frame: {'never' if b is None else f'{b:.0f} ms'}")
    bad = [f"the {s} screen stood still for {v['gaps'][s]['longest']:.0f} ms"
           for s in INTERACTIVE if s in v["gaps"] and v["gaps"][s]["longest"] > MAX_GAP_MS]
    if None in v["answers"]:
        bad.append("a press on the rules screen was never answered")
    if v.get("music_hole", (0, 0, 0))[0] > max(MAX_HOLE_MS, v.get("music_hole", (0, 0, 0))[2] * 1.5):
        bad.append(f"the title's music stopped for {v['music_hole'][0]:.0f} ms")
    if v.get("load_hole", (0,))[0] > MAX_HOLE_MS + 400:
        bad.append(f"the loading screen's music stopped for {v['load_hole'][0]:.0f} ms")
    if a.home or a.json or bad:
        say(f"files in {work}")
    else:
        shutil.rmtree(work, ignore_errors=True)
    if a.check:
        for b in bad:
            say(f"FAIL {b}")
        if bad:
            return 1
        say("ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
