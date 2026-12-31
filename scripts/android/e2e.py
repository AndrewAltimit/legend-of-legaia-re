#!/usr/bin/env python3
"""End-to-end test of the Android app on an emulator, driven by real input.

    python3 scripts/android/e2e.py --serial 127.0.0.1:6520 --apk app.apk [--tier nodisc|disc]

Installs the APK (a `--test` build: package `org.legaiaengine.app.test`,
debuggable, so its files are readable with `run-as`), then works it the way a
player does. Controllers are virtual kernel devices made with the system's
`uinput` command, so they go through Android's own input stack and the app's
detection path; touches come from `input` and, for several fingers at once,
from a virtual touchscreen made the same way. What it checks comes from the
screen (screenshots) and from the `state:` lines the app logs while the
`debug.legaia.state` property is 1.

Tiers:
  nodisc  first launch, the disc picker opened and cancelled, touch and pad
          navigation, every controller kind, unplug and replug, Back,
          suspend and resume, the touch settings and their persistence,
          swiped out of recents and launched again.
          Needs no game data: what CI runs.
  disc    with LEGAIA_DISC_BIN, after nodisc: the disc picked through the
          system picker, the title, New Game, a walk, the menu, a save,
          the app killed and started again, the save loaded, and frames
          compared with the desktop build. Local only: its screenshots show
          game content and are never uploaded.

Only the device named by --serial is touched. Screenshots and a JSON report
go to --out.
"""

import argparse
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import time
import zlib

PACKAGE = "org.legaiaengine.app.test"
ACTIVITY = f"{PACKAGE}/legaia.android.MainActivity"


# Hard ceilings on the startup path, generous enough for SwiftShader (a CPU
# Vulkan, ~1.5 s to the launcher and ~5 s from Play to the logos there). A
# real GPU is far under them; the measured times go to `startup.json` as a
# soft report either way.
LAUNCHER_FIRST_FRAME_CEILING_S = 10.0
PLAY_TO_FIRST_FRAME_CEILING_S = 60.0

STARTUP_RX = re.compile(r"startup: (.+?) ([0-9.]+) ms \(at ([0-9.]+)\)")


def startup_steps(lines):
    """The `startup:` debug lines (`legaia_engine_render::profile::startup`)
    as `(step, ms since the previous step, ms since the process's first)`."""
    out = []
    for line in lines:
        m = STARTUP_RX.search(line)
        if m:
            out.append((m.group(1), float(m.group(2)), float(m.group(3))))
    return out


def step_at(steps, name):
    """The `at` time of the first step named `name`, in ms, or None."""
    return next((at for step, _, at in steps if step == name), None)


# --- adb ------------------------------------------------------------------


class Device:
    def __init__(self, serial, out):
        self.serial = serial
        self.out = out
        self.shots = 0

    def adb(self, *args, check=True, timeout=120, input=None):
        r = subprocess.run(["adb", "-s", self.serial, *args], capture_output=True,
                           timeout=timeout, input=input)
        if check and r.returncode != 0:
            raise RuntimeError(f"adb {' '.join(args)}: {r.stderr.decode(errors='replace')}")
        return r.stdout.decode(errors="replace")

    def sh(self, cmd, **kw):
        return self.adb("shell", cmd, **kw)

    def pid(self):
        return self.sh(f"pidof {PACKAGE}", check=False).strip()

    def screenshot(self, name):
        data = self.adb_bytes("exec-out", "screencap", "-p")
        self.shots += 1
        path = self.out / f"{self.shots:02d}-{name}.png"
        path.write_bytes(data)
        return path, decode_png(data)

    def adb_bytes(self, *args):
        return subprocess.run(["adb", "-s", self.serial, *args], capture_output=True,
                              timeout=60, check=True).stdout

    def files(self, name):
        return self.sh(f"run-as {PACKAGE} cat files/{name}", check=False)


class Log:
    """The app's log lines since the last clear."""

    def __init__(self, dev):
        self.dev = dev
        self.seen = ""

    def clear(self):
        self.dev.adb("logcat", "-c")
        self.seen = ""

    def lines(self):
        return self.dev.adb("logcat", "-d", "-s", "legaia:*").splitlines()

    def wait(self, pattern, timeout=120):
        """The first new line matching `pattern` within `timeout` seconds."""
        rx = re.compile(pattern)
        end = time.time() + timeout
        while time.time() < end:
            for line in self.since(self.seen):
                if rx.search(line):
                    self.seen = line[:18]
                    return line
            time.sleep(0.5)
        raise TimeoutError(f"no log line /{pattern}/ in {timeout}s")

    def since(self, mark):
        """Lines stamped after `mark` (logcat's `MM-DD hh:mm:ss.mmm`). The
        log is a ring, so a line count is no position once it is full."""
        return [line for line in self.lines() if line[:18] > mark]

    def mark(self):
        lines = self.lines()
        return lines[-1][:18] if lines else ""

    def state(self, kind, timeout=30, **want):
        """Wait for a `state: <kind>` line whose fields hold `want`."""
        end = time.time() + timeout
        last = None
        # Only a line written after this call: the app writes one every half
        # second, so a press just made has landed in it.
        start = self.mark()
        while time.time() < end:
            for line in reversed(self.since(start)):
                m = re.search(rf"state: {kind} (.*)$", line)
                if not m:
                    continue
                fields = parse_fields(m.group(1))
                last = fields
                if all(str(fields.get(k)) == str(v) for k, v in want.items()):
                    return fields
                break
            time.sleep(0.5)
        raise TimeoutError(f"state {kind} never had {want}; last {last}")


def parse_fields(text):
    out = {}
    for m in re.finditer(r'(\w+)=("(?:[^"\\]|\\.)*"|\S+)', text):
        v = m.group(2)
        out[m.group(1)] = v[1:-1] if v.startswith('"') else v
    return out


# --- PNG -----------------------------------------------------------------


def decode_png(data):
    """(width, height, rows of RGB tuples) of an 8-bit RGB/RGBA PNG."""
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, w = 8, b"", 0
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            w, h, depth, ctype = struct.unpack(">IIBB", body[:10])
            assert depth == 8 and ctype in (2, 6), (depth, ctype)
            bpp = 3 if ctype == 2 else 4
        elif kind == b"IDAT":
            idat += body
        pos += 12 + n
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, bpp, rows


def mean(img, x0, y0, x1, y1):
    w, h, bpp, rows = img
    total, n = 0, 0
    for y in range(max(0, y0), min(h, y1), 2):
        row = rows[y]
        for x in range(max(0, x0), min(w, x1), 2):
            o = x * bpp
            total += row[o] + row[o + 1] + row[o + 2]
            n += 3
    return total / max(n, 1)


def lit_fraction(img):
    w, h, bpp, rows = img
    lit = sum(1 for y in range(0, h, 8) for x in range(0, w, 8)
              if sum(rows[y][x * bpp:x * bpp + 3]) > 60)
    return lit / ((h // 8) * (w // 8))


# --- Virtual devices -------------------------------------------------------


EV = {"EV_SYN": 0, "EV_KEY": 1, "EV_ABS": 3}


class Uinput:
    """A kernel input device made with the system's `uinput` command: it
    lives while the command runs, so closing it is unplugging it."""

    def __init__(self, dev, spec):
        self.proc = subprocess.Popen(["adb", "-s", dev.serial, "shell", "uinput", "-"],
                                     stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                     stderr=subprocess.DEVNULL)
        self.send({"id": 1, "command": "register", **spec})
        time.sleep(1.5)

    def send(self, obj):
        self.proc.stdin.write((json.dumps(obj) + "\n").encode())
        self.proc.stdin.flush()

    def events(self, *evs):
        flat = []
        for e in evs:
            flat.extend(e)
        flat.extend(["EV_SYN", "SYN_REPORT", 0])
        self.send({"id": 1, "command": "inject", "events": flat})

    def close(self):
        try:
            self.proc.stdin.close()
        except OSError:
            pass
        self.proc.terminate()
        self.proc.wait(timeout=10)


def axis(code, lo=-32768, hi=32767, flat=0):
    return {"code": code, "info": {"value": 0, "minimum": lo, "maximum": hi, "fuzz": 0,
                                   "flat": flat, "resolution": 0}}


# Each pad: its identity and capabilities, and which kernel code each position
# sends (canonical names: the `uinput` command knows BTN_SOUTH, not BTN_A).
# The codes follow the device's key layout file on the emulator (or
# Generic.kl): pressing "south" sends what that controller's south button
# sends. The layout file of the Xbox pad 02e0 reads 0x132 as BUTTON_X and 0x134
# as L1. The Retroid entry is the research's hypothesis of its default mode
# (the east button sends BUTTON_A), not a capture of the device.
# "glyphs" is the button set the app shows for the pad: its maker's only when
# the ids are the pad's own (crates/engine-system/src/pad_identity.rs). Other
# makers' pads borrow 045e:02e0, so it gets the game's own set; the Series X|S
# pad's 045e:0b13 is Xbox.
PADS = {
    "retroid": {
        "spec": {"name": "Retroid Pocket Controller", "vid": 0x2022, "pid": 0x3001, "bus": "usb"},
        "buttons": {"south": "BTN_EAST", "east": "BTN_SOUTH", "west": "BTN_WEST", "north": "BTN_NORTH",
                    "l1": "BTN_TL", "r1": "BTN_TR", "select": "BTN_SELECT", "start": "BTN_START"},
        "triggers": ("ABS_BRAKE", "ABS_GAS"),
        "glyphs": "Nintendo",
    },
    "xbox": {
        "spec": {"name": "Xbox Wireless Controller", "vid": 0x045E, "pid": 0x02E0, "bus": "bluetooth"},
        "buttons": {"south": "BTN_SOUTH", "east": "BTN_EAST", "west": "BTN_C", "north": "BTN_NORTH",
                    "l1": "BTN_WEST", "r1": "BTN_Z", "select": "BTN_TL", "start": "BTN_TR"},
        "triggers": ("ABS_Z", "ABS_RZ"),
        "glyphs": "Retail",
    },
    "xbox-series": {
        "spec": {"name": "Xbox Wireless Controller", "vid": 0x045E, "pid": 0x0B13, "bus": "bluetooth"},
        "buttons": {"south": "BTN_SOUTH", "east": "BTN_EAST", "west": "BTN_NORTH", "north": "BTN_WEST",
                    "l1": "BTN_TL", "r1": "BTN_TR", "select": "BTN_SELECT", "start": "BTN_START"},
        "triggers": ("ABS_BRAKE", "ABS_GAS"),
        "glyphs": "Xbox",
    },
    "dualsense": {
        "spec": {"name": "DualSense Wireless Controller", "vid": 0x054C, "pid": 0x0CE6, "bus": "bluetooth"},
        "buttons": {"south": "BTN_SOUTH", "east": "BTN_EAST", "west": "BTN_WEST", "north": "BTN_NORTH",
                    "l1": "BTN_TL", "r1": "BTN_TR", "select": "BTN_SELECT", "start": "BTN_START"},
        "triggers": ("ABS_Z", "ABS_RZ"),
        "glyphs": "PlayStation",
    },
}


class Pad(Uinput):
    def __init__(self, dev, kind):
        self.kind = PADS[kind]
        keys = sorted(set(self.kind["buttons"].values()) | {"BTN_THUMBL", "BTN_THUMBR", "BTN_MODE"})
        lt, rt = self.kind["triggers"]
        absbits = ["ABS_X", "ABS_Y", "ABS_RX", "ABS_RY", "ABS_HAT0X", "ABS_HAT0Y", lt, rt]
        spec = dict(self.kind["spec"])
        spec["configuration"] = [
            {"type": "UI_SET_EVBIT", "data": ["EV_KEY", "EV_ABS"]},
            {"type": "UI_SET_KEYBIT", "data": keys},
            {"type": "UI_SET_ABSBIT", "data": absbits},
        ]
        spec["abs_info"] = [axis(a, flat=4000) for a in ("ABS_X", "ABS_Y", "ABS_RX", "ABS_RY")] + [
            axis("ABS_HAT0X", -1, 1), axis("ABS_HAT0Y", -1, 1), axis(lt, 0, 255), axis(rt, 0, 255)]
        super().__init__(dev, spec)

    def tap(self, button, hold=0.15):
        code = self.kind["buttons"][button]
        self.events(["EV_KEY", code, 1])
        time.sleep(hold)
        self.events(["EV_KEY", code, 0])
        time.sleep(0.25)

    def hat(self, x, y, hold=0.15):
        self.events(["EV_ABS", "ABS_HAT0X", x], ["EV_ABS", "ABS_HAT0Y", y])
        time.sleep(hold)
        self.events(["EV_ABS", "ABS_HAT0X", 0], ["EV_ABS", "ABS_HAT0Y", 0])
        time.sleep(0.25)

    def stick(self, x, y):
        self.events(["EV_ABS", "ABS_X", x], ["EV_ABS", "ABS_Y", y])

    def trigger(self, side, value):
        code = self.kind["triggers"][0 if side == "l" else 1]
        self.events(["EV_ABS", code, value])


class NumberedPad(Uinput):
    """A USB joystick no key layout names: Android sends BUTTON_1 and up."""

    BUTTONS = ("BTN_TRIGGER", "BTN_THUMB", "BTN_THUMB2", "BTN_TOP", "BTN_TOP2", "BTN_PINKIE",
               "BTN_BASE", "BTN_BASE2", "BTN_BASE3", "BTN_BASE4", "BTN_BASE5", "BTN_BASE6")

    def __init__(self, dev):
        super().__init__(dev, {
            "name": "Numbered Joystick", "vid": 0x1209, "pid": 0x0002, "bus": "usb",
            "configuration": [{"type": "UI_SET_EVBIT", "data": ["EV_KEY", "EV_ABS"]},
                              {"type": "UI_SET_KEYBIT", "data": list(self.BUTTONS)},
                              {"type": "UI_SET_ABSBIT", "data": ["ABS_X", "ABS_Y", "ABS_HAT0X", "ABS_HAT0Y"]}],
            "abs_info": [axis("ABS_X"), axis("ABS_Y"), axis("ABS_HAT0X", -1, 1), axis("ABS_HAT0Y", -1, 1)]})

    def tap(self, number):
        self.events(["EV_KEY", self.BUTTONS[number], 1])
        time.sleep(0.15)
        self.events(["EV_KEY", self.BUTTONS[number], 0])
        time.sleep(0.25)

    hat = Pad.hat


class KeyboardButtons(Uinput):
    """A handheld whose buttons come up as keyboard keys."""

    KEYS = {"up": "KEY_UP", "down": "KEY_DOWN", "left": "KEY_LEFT", "right": "KEY_RIGHT",
            "enter": "KEY_ENTER", "esc": "KEY_ESC"}

    def __init__(self, dev):
        super().__init__(dev, {"name": "Handheld Buttons", "vid": 0x1209, "pid": 0x0001, "bus": "usb",
                               "configuration": [{"type": "UI_SET_EVBIT", "data": ["EV_KEY"]},
                                                 {"type": "UI_SET_KEYBIT", "data": list(self.KEYS.values())}]})

    def tap(self, key):
        self.events(["EV_KEY", self.KEYS[key], 1])
        time.sleep(0.12)
        self.events(["EV_KEY", self.KEYS[key], 0])
        time.sleep(0.25)


class Fingerprint(Uinput):
    """A sensor that reports gamepad buttons, as Pixel fingerprint readers do."""

    def __init__(self, dev):
        super().__init__(dev, {"name": "uinput-fpc", "vid": 0, "pid": 0, "bus": "virtual",
                               "configuration": [{"type": "UI_SET_EVBIT", "data": ["EV_KEY"]},
                                                 {"type": "UI_SET_KEYBIT",
                                                  "data": ["BTN_SOUTH", "BTN_EAST", "KEY_UP", "KEY_DOWN"]}]})


class Touchscreen(Uinput):
    """A multi-touch screen over the display, for several fingers at once."""

    def __init__(self, dev, w, h):
        super().__init__(dev, {
            "name": "Test Touchscreen", "vid": 0x1209, "pid": 0x0002, "bus": "usb",
            "configuration": [
                {"type": "UI_SET_EVBIT", "data": ["EV_KEY", "EV_ABS"]},
                {"type": "UI_SET_KEYBIT", "data": ["BTN_TOUCH"]},
                {"type": "UI_SET_ABSBIT", "data": ["ABS_MT_SLOT", "ABS_MT_TRACKING_ID",
                                                   "ABS_MT_POSITION_X", "ABS_MT_POSITION_Y"]},
                {"type": "UI_SET_PROPBIT", "data": ["INPUT_PROP_DIRECT"]}],
            "abs_info": [axis("ABS_MT_SLOT", 0, 9), axis("ABS_MT_TRACKING_ID", 0, 65535),
                         axis("ABS_MT_POSITION_X", 0, w - 1), axis("ABS_MT_POSITION_Y", 0, h - 1)]})
        self.next_id = 1

    def down(self, points):
        evs = []
        for slot, (x, y) in enumerate(points):
            evs += [["EV_ABS", "ABS_MT_SLOT", slot], ["EV_ABS", "ABS_MT_TRACKING_ID", self.next_id],
                    ["EV_ABS", "ABS_MT_POSITION_X", x], ["EV_ABS", "ABS_MT_POSITION_Y", y]]
            self.next_id += 1
        self.events(*evs, ["EV_KEY", "BTN_TOUCH", 1])

    def up(self, n):
        evs = [e for slot in range(n) for e in (["EV_ABS", "ABS_MT_SLOT", slot],
                                                ["EV_ABS", "ABS_MT_TRACKING_ID", -1])]
        self.events(*evs, ["EV_KEY", "BTN_TOUCH", 0])


# --- The tests ---------------------------------------------------------------


class Run:
    def __init__(self, dev, apk):
        self.dev, self.apk = dev, apk
        self.log = Log(dev)
        self.results = []
        self.timings = {}

    def time_startup(self, key, steps, start, end, ceiling):
        """Record the time from step `start` to step `end` under `key` in the
        soft report, and check it against `ceiling` seconds."""
        a, b = step_at(steps, start), step_at(steps, end)
        if a is None or b is None:
            self.check(f"{key} is timed in the log", False, f"no `{start}` / `{end}` startup line")
            return
        secs = (b - a) / 1000.0
        self.timings[key] = {"seconds": round(secs, 2), "steps": steps}
        self.check(f"{key} within {ceiling:.0f}s", secs < ceiling, f"{secs:.2f}s")

    def check(self, name, ok, detail=""):
        self.results.append({"check": name, "ok": bool(ok), "detail": str(detail)})
        print(f"[{'ok' if ok else 'FAIL'}] {name}{': ' + str(detail) if detail else ''}", flush=True)

    def start(self, fresh=False):
        # A wait after this reads this launch's lines only.
        self.log.seen = self.log.mark()
        if fresh:
            self.dev.sh(f"pm clear {PACKAGE}", check=False)
        self.dev.sh(f"am start -n {ACTIVITY}")

    def stop(self):
        self.dev.sh(f"am force-stop {PACKAGE}")

    def size(self):
        m = re.search(r"(\d+)x(\d+)", self.dev.sh("wm size"))
        return int(m.group(1)), int(m.group(2))

    def tap(self, x, y):
        self.dev.sh(f"input tap {x} {y}")
        time.sleep(0.6)

    def setup(self):
        d = self.dev
        d.sh("settings put secure immersive_mode_confirmations confirmed", check=False)
        d.sh("settings put system screen_off_timeout 2147483647", check=False)
        d.sh("svc power stayon true", check=False)
        d.sh("input keyevent KEYCODE_WAKEUP", check=False)
        d.sh("wm dismiss-keyguard", check=False)
        d.sh("setprop debug.legaia.state 1")
        d.adb("install", "-r", str(self.apk), timeout=600)

    def nodisc(self):
        d, log = self.dev, self.log
        w, h = self.size()
        log.clear()
        t0 = time.time()
        self.start(fresh=True)
        log.wait("launcher: first frame drawn", timeout=300)
        self.check("first launch draws the launcher", True, f"{time.time() - t0:.1f}s to the first frame")
        self.time_startup("launcher first frame", startup_steps(log.lines()),
                          "launcher: settings read", "launcher: first frame",
                          LAUNCHER_FIRST_FRAME_CEILING_S)
        st = log.state("launcher", disc="-")
        self.check("a phone with no controller shows the touch controls", st["touch"] == "true", st)
        _, img = d.screenshot("launcher-first")
        dpad = mean(img, int(w * 0.02), int(h * 0.7), int(w * 0.17), int(h * 0.97))
        middle = mean(img, int(w * 0.25), int(h * 0.4), int(w * 0.75), int(h * 0.6))
        self.check("the screen is drawn, the d-pad in its corner", lit_fraction(img) > 0.2 and dpad > 15,
                   f"lit {lit_fraction(img):.2f}, d-pad corner {dpad:.0f}, middle {middle:.0f}")
        self.check("landscape full screen", w > h and "mCurrentFocus" in d.sh("dumpsys window") , f"{w}x{h}")

        # Touch: open Controls, then back.
        self.tap(int(w * 0.263), int(h * 0.54))
        st = log.state("launcher", panel="Controls")
        self.check("a tap opens the Controls page", True, st["focus"])
        d.sh("input keyevent KEYCODE_BACK")
        st = log.state("launcher", panel="Options")
        self.check("Back leaves the Controls page", True)

        # A controller: the built-in kind first.
        pid = d.pid()
        pad = Pad(d, "retroid")
        st = log.state("launcher", touch="false")
        self.check("a handheld's buttons hide the touch controls", True, st)
        pad.hat(0, 1)
        pad.hat(0, -1)
        pad.tap("select")
        st = log.state("launcher", pad_last="Some(Nintendo)")
        self.check("the handheld names its buttons in the Nintendo positions", True, st["focus"])
        # Cross on Choose disc opens the system picker.
        self.focus_choose_disc(pad)
        pad.tap("south")
        time.sleep(3)
        top = d.sh("dumpsys window | grep mCurrentFocus")
        self.check("Choose disc opens the system file picker", "documentsui" in top.lower(), top.strip())
        d.screenshot("picker")
        d.sh("input keyevent KEYCODE_BACK")
        st = log.state("launcher", status="No file chosen.")
        self.check("cancelling the picker comes back to the launcher", True)

        # Back on the main page leaves the app without ending it. The window
        # takes the focus back from the picker first.
        time.sleep(4)
        d.sh("input keyevent KEYCODE_BACK")
        time.sleep(2)
        top = d.sh("dumpsys window | grep mCurrentFocus")
        self.check("Back leaves for the home screen", PACKAGE not in top, top.strip())
        self.check("and the app keeps running", d.pid() == pid, d.pid())
        self.start()
        log.wait("launcher: first frame drawn|state: launcher", timeout=60)
        _, img = d.screenshot("resumed")
        self.check("back on the screen after leaving", lit_fraction(img) > 0.2 and d.pid() == pid,
                   f"lit {lit_fraction(img):.2f}")

        # A direction held as the app leaves and let go meanwhile is not
        # held on the way back: a held one keeps moving the focus.
        pad.events(["EV_ABS", "ABS_HAT0Y", 1])
        time.sleep(0.3)
        d.sh("input keyevent KEYCODE_HOME")
        time.sleep(2)
        pad.events(["EV_ABS", "ABS_HAT0Y", 0])
        time.sleep(0.5)
        self.start()
        time.sleep(3)
        seen = []
        for _ in range(4):
            seen.append(log.state("launcher")["focus"])
            time.sleep(0.7)
        self.check("a direction let go away from the app is not held on the way back",
                   len(set(seen)) == 1, seen)

        # Suspend and resume with the power key.
        d.sh("input keyevent KEYCODE_SLEEP")
        time.sleep(3)
        d.sh("input keyevent KEYCODE_WAKEUP")
        d.sh("wm dismiss-keyguard", check=False)
        time.sleep(4)
        _, img = d.screenshot("after-sleep")
        self.check("sleep and wake: still running, still drawn",
                   d.pid() == pid and lit_fraction(img) > 0.2, f"pid {d.pid()} lit {lit_fraction(img):.2f}")

        # Unplug, then the touch controls are back.
        pad.close()
        st = log.state("launcher", touch="true")
        self.check("unplugging the last controller brings the touch controls back", True)
        pad = Pad(d, "retroid")
        st = log.state("launcher", touch="false")
        pad.tap("east")
        self.check("replugging hides them again", True)
        pad.close()
        log.state("launcher", touch="true")

        for kind in ("xbox", "xbox-series", "dualsense"):
            p = Pad(d, kind)
            log.state("launcher", touch="false")
            # Select names the pad and does nothing on this screen.
            p.tap("select")
            st = log.state("launcher", pad_last=f"Some({PADS[kind]['glyphs']})")
            self.check(f"{kind}: detected, shown with the right buttons", True, st["pad_last"])
            p.trigger("r", 255)
            time.sleep(0.4)
            p.trigger("r", 0)
            p.close()
            log.state("launcher", touch="true")

        # A joystick with numbered buttons: the second one is Cross.
        p = NumberedPad(d)
        log.wait("Buttons guessed: Numbered Joystick", timeout=30)
        self.focus_choose_disc(p)
        d.screenshot("numbered-joystick")
        p.tap(1)
        time.sleep(3)
        top = d.sh("dumpsys window | grep mCurrentFocus")
        self.check("a joystick with numbered buttons plays by the guess", "documentsui" in top.lower(), top.strip())
        d.sh("input keyevent KEYCODE_BACK")
        log.state("launcher", status="No file chosen.")
        p.close()
        log.state("launcher", touch="true")

        fp = Fingerprint(d)
        time.sleep(2)
        st = log.state("launcher")
        self.check("a fingerprint reader is not taken for a controller", st["touch"] == "true", st)
        fp.close()

        kb = KeyboardButtons(d)
        before = log.state("launcher")["focus"]
        kb.tap("down")
        st = log.state("launcher", touch="false")
        self.check("buttons that come up as a keyboard work the screen and hide the controls",
                   st["focus"] != before, f"{before} -> {st['focus']}")
        kb.close()

        # The touch settings: Never by pad, kept across a restart.
        pad = Pad(d, "dualsense")
        log.state("launcher", touch="false")
        self.set_touch_controls(pad, "Never")
        pad.close()
        time.sleep(1)
        st = log.state("launcher")
        self.check("Never keeps the controls off with no controller", st["touch"] == "false", st)
        opts = d.files("legaia-options.toml")
        self.check("the setting is written", 'touch_controls = "never"' in opts,
                   [l for l in opts.splitlines() if l.startswith("touch")])
        self.stop()
        self.start()
        log.wait("launcher: first frame drawn", timeout=300)
        st = log.state("launcher")
        self.check("and kept across a restart", st["touch_controls"] == "Never", st)
        # The way back by touch: the rows are tappable, and the three-finger
        # hold goes to them.
        ts = Touchscreen(d, w, h)
        ts.down([(int(w * 0.4), int(h * 0.3)), (int(w * 0.5), int(h * 0.5)), (int(w * 0.6), int(h * 0.7))])
        time.sleep(1.4)
        ts.up(3)
        st = log.state("launcher")
        self.check("three fingers held reach the options with the controls off",
                   st["focus"].startswith("Opt("), st["focus"])
        ts.close()
        pad = Pad(d, "retroid")
        log.state("launcher")
        self.set_touch_controls(pad, "Auto")
        pad.close()
        log.state("launcher", touch="true", touch_controls="Auto")
        self.check("back to Auto: the controls show", True)
        self.swipe_away(w, h)

    def swipe_away(self, w, h):
        """Swiped out of recents, the process ends with the activity, and the
        next launch draws the launcher. The activity ends the process before
        NativeActivity's onDestroy, whose native handler would otherwise wait
        forever on the game's loop: the stuck splash screen of a phone that
        does not kill the process itself (AOSP does, after its remove-task
        destroy timeout, which is what this checks never fires)."""
        d, log = self.dev, self.log
        pid = d.pid()
        d.adb("logcat", "-c")
        log.seen = ""
        d.sh("input keyevent KEYCODE_APP_SWITCH")
        time.sleep(3)
        # The recents card fills the middle of the screen: a drag up from its
        # centre removes the task. `input swipe` is too quick for the
        # launcher's gesture, so the move is spelt out.
        x, y0 = w // 2, int(h * 0.55)
        moves = "; ".join(f"input motionevent MOVE {x} {int(y0 * (1 - k / 10))}" for k in range(1, 10))
        d.sh(f"input motionevent DOWN {x} {y0}; {moves}; input motionevent UP {x} {int(h * 0.03)}")
        end = time.time() + 15
        while time.time() < end and d.pid() == pid:
            time.sleep(0.5)
        system = d.adb("logcat", "-d", "-s", "ActivityTaskManager:*", "legaia:*")
        self.check("swiped out of recents, the process ends with the activity",
                   d.pid() != pid and "activity destroyed: ending the process" in system,
                   f"pid {pid} -> {d.pid() or 'none'}")
        self.check("and its destroy does not wait on the game's loop",
                   "Destroy timeout" not in system,
                   [l for l in system.splitlines() if "Destroy timeout" in l][:1])
        self.start()
        log.wait("launcher: first frame drawn", timeout=300)
        _, img = d.screenshot("after-swipe-away")
        self.check("launched again after the swipe, the launcher is drawn",
                   lit_fraction(img) > 0.2, f"lit {lit_fraction(img):.2f}")

    def focus_choose_disc(self, pad):
        """Walk to Choose disc. Only the buttons above it are named, so one
        added below it does not turn the walk back."""
        for _ in range(20):
            focus = self.log.state("launcher")["focus"]
            if focus == "ChooseDisc":
                return
            pad.hat(0, 1 if focus in ("Play", "Title", "Online", "Update") else -1)
        raise RuntimeError(f"the pad never reached Choose disc; last on {focus}")

    def set_touch_controls(self, pad, want):
        """Walk to the On-screen controls row and step it to `want`."""
        log = self.log
        for _ in range(40):
            st = log.state("launcher")
            if st["focus"] == "Opt(TouchControls)":
                break
            if not st["focus"].startswith("Opt("):
                pad.hat(1, 0)
                continue
            pad.hat(0, -1 if st["focus"] not in ("Opt(Preset)", "Opt(Picture)") else 1)
        for _ in range(3):
            if log.state("launcher")["touch_controls"] == want:
                return
            pad.hat(1, 0)
        raise RuntimeError(f"touch controls never reached {want}")

    def report(self, out):
        (out / "report.json").write_text(json.dumps(self.results, indent=1))
        (out / "startup.json").write_text(json.dumps(self.timings, indent=1))
        for key, t in self.timings.items():
            print(f"startup: {key} {t['seconds']:.2f}s")
        bad = [r for r in self.results if not r["ok"]]
        print(f"{len(self.results) - len(bad)}/{len(self.results)} checks passed")
        return not bad


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--serial", required=True)
    ap.add_argument("--apk", required=True, type=pathlib.Path)
    ap.add_argument("--tier", choices=["nodisc", "disc"], default="nodisc")
    ap.add_argument("--skip-nodisc", action="store_true", help="disc tier only (local iteration)")
    ap.add_argument("--out", type=pathlib.Path, default=pathlib.Path("target/android-e2e"))
    a = ap.parse_args()
    if a.out.exists():
        shutil.rmtree(a.out)
    a.out.mkdir(parents=True)
    dev = Device(a.serial, a.out)
    run = Run(dev, a.apk)
    run.setup()
    try:
        if not a.skip_nodisc:
            run.nodisc()
        if a.tier == "disc":
            disc = os.environ.get("LEGAIA_DISC_BIN")
            if not disc:
                print("disc tier: LEGAIA_DISC_BIN is not set; skipped")
            else:
                from e2e_disc import disc_tier  # noqa: E402
                disc_tier(run, pathlib.Path(disc))
    except Exception as e:  # a step that cannot go on is a failed check
        run.check("the run reached its end", False, repr(e))
        dev.screenshot("failure")
        (a.out / "logcat.txt").write_text(dev.adb("logcat", "-d", "-s", "legaia:*", check=False))
    ok = run.report(a.out)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
