#!/usr/bin/env python3
"""Drive the test build of the Android app, or the desktop game, from here.

    phone.py pair IP:PORT CODE          pair with a phone's Wireless debugging
    phone.py connect IP:PORT            connect to a paired phone
    phone.py devices                    what adb sees
    phone.py -s SERIAL install APK      install or update the test app in place
    phone.py -s SERIAL disc             copy LEGAIA_DISC_BIN into the app
    phone.py -s SERIAL start            start the app and play to the title
    phone.py -s SERIAL do CMD [k=v ..]  one command; `do help` lists them
    phone.py -s SERIAL run SUITE.toml   run a suite, write a results folder
    phone.py -s SERIAL record 20 a.mp4  film the screen
    phone.py -s SERIAL compare SUITE.toml   the suite here and there, compared
    phone.py compare DIR DIR            two results folders, compared
    phone.py -s SERIAL stop             end the app
    phone.py --desktop run SUITE.toml   the same on a desktop game

The app is a `build-apk.sh --test` build (package `org.legaiaengine.app.test`),
whose test control server listens on a socket only the phone itself and its
debugging shell can reach; `adb forward` brings it to this machine. Every
adb call names the one device given by `--serial` and touches that package
alone: nothing here installs, reads or removes anything else.

`--desktop` starts `legaia-engine play-window` built with
`--features test-control` (`--engine`, default target/dev-fast/legaia-engine)
and speaks to it the same way. See docs/tooling/android.md#test-control.
"""

import argparse
import json
import os
import pathlib
import re
import shlex
import signal
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from e2e import decode_png  # noqa: E402

PACKAGE = "org.legaiaengine.app.test"
ACTIVITY = f"{PACKAGE}/legaia.android.MainActivity"
SOCKET = f"{PACKAGE}.control"
MARKER = b"legaia-test-control-server"
ENGINE = HERE.parents[1] / "target/dev-fast/legaia-engine"

PAIR_HELP = """\
On the phone (once):
  1. Settings > About phone: tap Build number seven times.
  2. Settings > System > Developer options > Wireless debugging: on, and
     allow it on this network.
  3. Tap "Wireless debugging" itself, then "Pair device with pairing code".
     It shows an address with a port, and a six-digit code.
Here:
  phone.py pair ADDRESS:PORT CODE
Then use the address and port on the Wireless debugging screen itself (the
port differs from the pairing one, and changes when it is turned off):
  phone.py connect ADDRESS:PORT
The phone's owner ends it with "Forget" on the same screen.
"""


class Failed(Exception):
    """What went wrong, for the person at the terminal."""


# --- The server's protocol -------------------------------------------------


class Client:
    """One connection to a test control server."""

    def __init__(self, sock):
        self.sock = sock
        self.file = sock.makefile("rb")
        self.n = 0

    def ask(self, cmd, timeout=120.0, **args):
        """`(data, png bytes)`; raises Failed with the server's own words."""
        self.n += 1
        req = {"id": self.n, "cmd": cmd, "timeout_ms": int(timeout * 1000), **args}
        self.sock.settimeout(timeout + 30)
        try:
            self.sock.sendall(json.dumps(req).encode() + b"\n")
            line = self.file.readline()
        except OSError as e:
            raise Failed(f"{cmd}: the connection broke: {e}") from e
        if not line:
            raise Failed(f"{cmd}: the game closed the connection (did it end?)")
        r = json.loads(line)
        if r.get("id") != self.n and r.get("id") is not None:
            raise Failed(f"{cmd}: answer {r.get('id')} to request {self.n}")
        if not r["ok"]:
            raise Failed(f"{cmd}: {r['error']}")
        body = self.file.read(r["bytes"]) if r.get("bytes") else b""
        if len(body) != r.get("bytes", 0):
            raise Failed(f"{cmd}: the picture was cut short")
        return r["data"], body

    def close(self):
        self.file.close()
        self.sock.close()


def connect_within(make, seconds, gone=lambda: False):
    """A client that answers `ping`, tried until `seconds` have passed."""
    end = time.time() + seconds
    why = None
    while time.time() < end and not gone():
        try:
            c = Client(make())
            c.ask("ping", timeout=5)
            return c
        except (OSError, Failed, ValueError) as e:
            why = e
            time.sleep(0.5)
    raise Failed(f"no answer from the test control server: {why}")


def wait_drawn(c, seconds):
    """Wait until the game has a picture to show."""
    end = time.time() + seconds
    while time.time() < end:
        st, _ = c.ask("state", timeout=seconds)
        if st.get("surface"):
            return
        time.sleep(0.5)
    raise Failed("the game is up but draws nothing: is it on the screen?")


# --- The phone ---------------------------------------------------------------


class Phone:
    name = "phone"

    def __init__(self, serial, port=0):
        if not serial:
            raise Failed("name one device: --serial (see `phone.py devices`)")
        self.serial = serial
        self.port = port
        self.client = None

    def adb(self, *args, check=True, timeout=120, **kw):
        r = subprocess.run(["adb", "-s", self.serial, *args], capture_output=True,
                           timeout=timeout, **kw)
        if check and r.returncode != 0:
            raise Failed(f"adb {args[0]}: {(r.stderr or r.stdout).decode(errors='replace').strip()}")
        return r.stdout.decode(errors="replace")

    def app(self, script, **kw):
        """Run `script` as the test app, in its own files folder."""
        inner = shlex.quote(f"mkdir -p files && cd files && {script}")
        return self.adb("shell", f"run-as {PACKAGE} sh -c {inner}", **kw)

    def install(self, apk):
        package = apk_package(apk)
        if package != PACKAGE:
            raise Failed(f"{apk} is {package}, not a --test build: refusing")
        try:
            self.adb("install", "-r", str(apk), timeout=600)
        except Failed as e:
            if "UPDATE_INCOMPATIBLE" in str(e):
                raise Failed(f"{e}\nAnother key signed the app that is there. Build with the "
                             "same LEGAIA_ANDROID_DEV_KEY_DIR, or have the owner remove "
                             "the (test) app; its saves go with it.") from e
            raise

    def disc_name(self):
        """The disc images in the app, by name and size."""
        out = {}
        for line in self.app("stat -c '%s %n' disc/* 2>/dev/null; true").splitlines():
            size, _, path = line.partition(" ")
            if size.isdigit():
                out[path.removeprefix("disc/")] = int(size)
        return out

    def push_disc(self, disc):
        """Stream `disc` into the app's own folder, where its file picker
        copies one: nothing is left in the phone's shared storage."""
        size = disc.stat().st_size
        name = re.sub(r"[^A-Za-z0-9 ._()-]", "_", disc.name)
        if self.disc_name().get(name) == size:
            return name
        free = self.app("df -k . | tail -1").split()
        if len(free) > 3 and free[3].isdigit() and int(free[3]) * 1024 < size * 1.1:
            raise Failed(f"the phone has {int(free[3]) // 1024} MB free, the disc needs "
                         f"{size // 1_000_000} MB")
        part = shlex.quote(f"disc/{name}.part")
        self.app("mkdir -p disc")
        with open(disc, "rb") as f:
            r = subprocess.run(["adb", "-s", self.serial, "exec-in",
                                f"run-as {PACKAGE} sh -c {shlex.quote(f'cat > files/{part}')}"],
                               stdin=f, capture_output=True, timeout=3600)
        # adb is done once it has sent the last byte, not once `cat` wrote it.
        got = before = None
        while got is None or (got != str(size) and got != before):
            before = got
            time.sleep(1)
            got = self.app(f"stat -c %s {part}", check=False).strip()
        if r.returncode != 0 or got != str(size):
            self.app(f"rm -f {part}", check=False)
            raise Failed(f"the copy stopped at {got or 0} of {size} bytes")
        self.app(f"mv {part} {shlex.quote(f'disc/{name}')}")
        return name

    def pid(self):
        return self.adb("shell", f"pidof {PACKAGE}", check=False).strip()

    def end(self):
        """End the app. Cut off while it builds a graphics pipeline it leaves
        the file that names it, which its next start takes for a crash of the
        graphics driver and answers with other shaders, all built anew; an
        end from here is no crash."""
        alive = self.pid()
        self.adb("shell", f"am force-stop {PACKAGE}")
        if alive:
            self.adb("shell", f"run-as {PACKAGE} sh -c 'rm -f files/pipeline-cache/building/*'", check=False)

    def connect(self, wait=60):
        self.port = int(self.adb("forward", f"tcp:{self.port}", f"localabstract:{SOCKET}")
                        .strip() or self.port)
        self.client = connect_within(
            lambda: socket.create_connection(("127.0.0.1", self.port), timeout=10), wait)
        return self.client

    def awake(self):
        """The screen on. A lock without a code is swiped away; one with a
        code is its owner's to open."""
        self.adb("shell", "input keyevent KEYCODE_WAKEUP")
        for _ in range(6):
            if "isKeyguardShowing=true" not in self.adb("shell", "dumpsys activity activities"):
                return
            self.adb("shell", "wm dismiss-keyguard", check=False)
            time.sleep(1)
        raise Failed("the phone is locked: unlock it, then try again")

    def start(self, wait=180, fresh=False):
        """The app up, its disc taken, the game at its first screen. `fresh`
        ends a running one first: some of what is drawn (a fight's backdrop)
        turns with counters that no scene change resets."""
        self.awake()
        if fresh:
            self.end()
        # Also brings a running one back to the front.
        self.adb("shell", f"am start -W -n {ACTIVITY}")
        c = self.connect()
        st, _ = c.ask("state", timeout=wait)
        if st["screen"] == "launcher":
            discs = self.disc_name()
            if not discs:
                raise Failed("no disc in the app: `phone.py disc` copies LEGAIA_DISC_BIN")
            if st["disc"] not in discs:
                c.ask("disc", path=f"disc/{sorted(discs)[0]}", timeout=wait)
            c.ask("play", timeout=wait, **({"frozen": True} if fresh else {}))
        wait_drawn(c, wait)
        return c

    def stop(self):
        if self.client:
            self.client.close()
        self.end()
        if self.port:
            self.adb("forward", "--remove", f"tcp:{self.port}", check=False)

    def release(self):
        """Leave the app as it is; take the forward away."""
        if self.client:
            self.client.close()
        if self.port:
            self.adb("forward", "--remove", f"tcp:{self.port}", check=False)

    def screen(self):
        """The whole screen as the system composes it."""
        r = subprocess.run(["adb", "-s", self.serial, "exec-out", "screencap", "-p"],
                           capture_output=True, timeout=60)
        if r.returncode != 0:
            raise Failed(r.stderr.decode(errors="replace"))
        return r.stdout

    def record(self, seconds, out, mbit=16):
        """Film the screen with the system's recorder (three minutes at most)."""
        if not 1 <= seconds <= 180:
            raise Failed("screenrecord films 1 to 180 seconds")
        tmp = f"/data/local/tmp/legaia-test-{os.getpid()}.mp4"
        try:
            self.adb("shell", f"screenrecord --time-limit {seconds} --bit-rate {mbit}000000 {tmp}",
                     timeout=seconds + 60)
            self.adb("pull", tmp, str(out), timeout=300)
        finally:
            self.adb("shell", f"rm -f {tmp}", check=False)


def apk_package(apk):
    """The package an APK installs as, read off its binary manifest: the only
    text there that is one of the app's two ids."""
    try:
        with zipfile.ZipFile(apk) as z:
            m = z.read("AndroidManifest.xml")
    except (OSError, KeyError, zipfile.BadZipFile) as e:
        raise Failed(f"{apk}: not an APK: {e}") from e
    for name in (PACKAGE, PACKAGE.removesuffix(".test")):
        for enc in ("utf-16-le", "utf-8"):
            # A string of the pool ends in a zero.
            if (name + "\0").encode(enc) in m:
                return name
    return "another app"


# --- The desktop -------------------------------------------------------------


class Desktop:
    name = "desktop"

    def __init__(self, engine, disc, out, name=None, extra=()):
        self.engine, self.disc, self.out, self.extra = engine, disc, out, extra
        self.socket = name or f"legaia-test-{os.getpid()}"
        self.running = name is not None
        self.proc = None
        self.client = None

    def _sock(self):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.settimeout(10)
        s.connect("\0" + self.socket)
        return s

    def start(self, wait=180, fresh=False):
        if fresh and self.running:
            print("a running game: its pictures may differ from a fresh one's")
        if not self.running:
            engine = pathlib.Path(self.engine)
            if not engine.is_file() or MARKER not in engine.read_bytes():
                raise Failed(f"{engine} is not a build with the server: cargo build -p legaia-engine-shell "
                             "--features test-control --profile dev-fast")
            if not self.disc:
                raise Failed("LEGAIA_DISC_BIN names no disc")
            # Its own folder: the settings and saves here are nobody's.
            self.home = tempfile.TemporaryDirectory(prefix="legaia-test-")
            self.out.mkdir(parents=True, exist_ok=True)
            env = {**os.environ, "LEGAIA_DIAG_CONTROL_SOCKET": self.socket,
                   "LEGAIA_DIAG_CONTROL_FROZEN": str(int(fresh)), "XMODIFIERS": "@im=none"}
            with open(self.out / "desktop.log", "wb") as log:
                self.proc = subprocess.Popen(
                    [str(self.engine), "play-window", "--disc", str(self.disc), "--boot-ui",
                     *self.extra],
                    cwd=self.home.name, env=env, stdout=log, stderr=log)
        self.client = connect_within(self._sock, wait,
                                     gone=lambda: self.proc and self.proc.poll() is not None)
        wait_drawn(self.client, wait)
        return self.client

    def stop(self):
        if self.client:
            self.client.close()
        if self.proc:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
            self.home.cleanup()
            self.proc = None

    release = stop


# --- Pictures ----------------------------------------------------------------


class Picture:
    """An RGB picture as rows of bytes, three a pixel."""

    def __init__(self, png):
        try:
            import io
            from PIL import Image
            im = Image.open(io.BytesIO(png)).convert("RGB")
            self.w, self.h = im.size
            self.rgb = im.tobytes()
        except ImportError:
            self.w, self.h, bpp, rows = decode_png(png)
            if bpp == 3:
                self.rgb = b"".join(rows)
            else:
                out = bytearray(self.w * self.h * 3)
                flat = b"".join(rows)
                for c in range(3):
                    out[c::3] = flat[c::4]
                self.rgb = bytes(out)

    def colours(self, most=4096):
        """How many different colours a grid of samples holds."""
        n = self.w * self.h
        step = max(1, n // 20000)
        return len({self.rgb[i * 3:i * 3 + 3] for i in range(0, n, step)} if most else ())


def difference(a, b, tolerance=8):
    """How two pictures of one size differ: the share of pixels with a
    channel off by more than `tolerance`, the mean and the worst channel
    error (0-255), and the box around the pixels that differ."""
    if (a.w, a.h) != (b.w, b.h):
        return {"sizes": [[a.w, a.h], [b.w, b.h]], "share": 1.0}
    try:
        import numpy as np
        x = np.frombuffer(a.rgb, np.uint8).reshape(a.h, a.w, 3).astype(np.int16)
        y = np.frombuffer(b.rgb, np.uint8).reshape(b.h, b.w, 3)
        d = np.abs(x - y)
        off = d.max(axis=2) > tolerance
        ys, xs = np.nonzero(off)
        box = [int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1] if len(xs) else None
        return {"share": float(off.mean()), "mean": float(d.mean()), "max": int(d.max()), "box": box}
    except ImportError:
        n = a.w * a.h
        off = total = worst = 0
        x0, y0, x1, y1 = a.w, a.h, 0, 0
        for i in range(n):
            e = [abs(a.rgb[i * 3 + c] - b.rgb[i * 3 + c]) for c in range(3)]
            m = max(e)
            total += sum(e)
            worst = max(worst, m)
            if m > tolerance:
                off += 1
                px, py = i % a.w, i // a.w
                x0, y0, x1, y1 = min(x0, px), min(y0, py), max(x1, px + 1), max(y1, py + 1)
        return {"share": off / n, "mean": total / (n * 3), "max": worst,
                "box": [x0, y0, x1, y1] if off else None}


def difference_picture(a, b):
    """The two pictures' difference, brightened, as a PNG; None without
    numpy and Pillow."""
    try:
        import io
        import numpy as np
        from PIL import Image
    except ImportError:
        return None
    if (a.w, a.h) != (b.w, b.h):
        return None
    x = np.frombuffer(a.rgb, np.uint8).reshape(a.h, a.w, 3).astype(np.int16)
    y = np.frombuffer(b.rgb, np.uint8).reshape(b.h, b.w, 3)
    out = io.BytesIO()
    Image.fromarray(np.minimum(np.abs(x - y) * 4, 255).astype(np.uint8)).save(out, "PNG")
    return out.getvalue()


# --- Suites ------------------------------------------------------------------
#
# A suite is a TOML file: `[options]` and `[toggles]` set before every case,
# and `[[case]]` tables with a `name` and `steps`. A step is one of
#
#   { cmd = "scene", label = "town01" }        any command and its arguments
#     .. expect = { "battle.prompt" = true }   its answer's fields
#   { cmd = "step", .., fails = "text" }       the command must be refused so
#   { shot = "town" }                          a picture, `source` as `shot`'s
#     .. differs_from = "other", at_least = 0.001   share of pixels
#     .. same_as = "other", at_most = 0.0
#
# A picture must show something: one flat colour fails unless `blank = true`.

STEP_KEYS = {"expect", "fails", "timeout"}
SHOT_KEYS = {"shot", "source", "blank", "differs_from", "at_least", "same_as", "at_most"}


def load_suite(path):
    try:
        with open(path, "rb") as f:
            suite = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError) as e:
        raise Failed(f"{path}: {e}") from e
    names, shots = set(), set()
    for case in suite.get("case", []):
        if "name" not in case or case["name"] in names:
            raise Failed(f"{path}: every case wants a name of its own")
        names.add(case["name"])
        for step in case.get("steps", []):
            if "shot" in step:
                if bad := set(step) - SHOT_KEYS:
                    raise Failed(f"{path}: {case['name']}: unknown {sorted(bad)}")
                if not re.fullmatch(r"[\w-]+", step["shot"]) or step["shot"] in shots:
                    raise Failed(f"{path}: `{step['shot']}`: a picture wants a plain name of its own")
                for k in ("differs_from", "same_as"):
                    if k in step and step[k] not in shots:
                        raise Failed(f"{path}: `{step['shot']}`: no earlier picture `{step[k]}`")
                shots.add(step["shot"])
            elif "cmd" not in step:
                raise Failed(f"{path}: {case['name']}: a step is a `cmd` or a `shot`")
    if not names:
        raise Failed(f"{path}: no cases")
    return suite


def field(data, path):
    for part in path.split("."):
        if isinstance(data, list) and part.lstrip("-").isdigit() and -len(data) <= int(part) < len(data):
            data = data[int(part)]
        elif isinstance(data, dict) and part in data:
            data = data[part]
        else:
            return None
    return data


def holds(have, want):
    """`want` is a value, or a comparison written as text: ">0", "<=3",
    "!=x"."""
    if isinstance(want, str) and (m := re.fullmatch(r"(>=|<=|!=|>|<)\s*(.+)", want)):
        op, to = m.groups()
        if op == "!=":
            return str(have) != to
        try:
            a, b = float(have), float(to)
        except (TypeError, ValueError):
            return False
        return {">": a > b, "<": a < b, ">=": a >= b, "<=": a <= b}[op]
    return have == want


class Runner:
    def __init__(self, target, out):
        self.target, self.out = target, out
        self.c = target.client
        self.pictures = {}
        self.checks = []

    def check(self, case, what, ok, detail=""):
        self.checks.append({"case": case, "check": what, "ok": bool(ok), "detail": detail})
        print(f"  {'ok  ' if ok else 'FAIL'} {what}" + ("" if ok else f": {detail}"), flush=True)

    def step(self, case, step):
        if "shot" in step:
            return self.shot(case, step)
        args = {k: v for k, v in step.items() if k not in STEP_KEYS | {"cmd"}}
        label = " ".join([step["cmd"], *(f"{k}={v}" for k, v in args.items())])
        try:
            data, _ = self.c.ask(step["cmd"], timeout=step.get("timeout", 600), **args)
        except Failed as e:
            if "fails" not in step:
                raise
            self.check(case, f"{label} is refused", step["fails"] in str(e), str(e))
            return None
        if "fails" in step:
            self.check(case, f"{label} is refused", False, "it was taken")
        for path, want in step.get("expect", {}).items():
            have = field(data, path)
            self.check(case, f"{label}: {path} {want}", holds(have, want), f"it is {have!r}")
        return data

    def shot(self, case, step):
        name = step["shot"]
        args = {"source": step["source"]} if "source" in step else {}
        data, png = self.c.ask("shot", timeout=300, **args)
        (self.out / f"{name}.png").write_bytes(png)
        pic = self.pictures[name] = Picture(png)
        (self.out / f"{name}.json").write_text(json.dumps(data, indent=1))
        n = pic.colours()
        if not step.get("blank"):
            self.check(case, f"{name} shows a picture", n > 8, f"{n} colours")
        if other := step.get("differs_from"):
            d = difference(self.pictures[other], pic, tolerance=0)
            least = step.get("at_least", 0.0001)
            self.check(case, f"{name} differs from {other}", d["share"] >= least, json.dumps(d))
        if other := step.get("same_as"):
            d = difference(self.pictures[other], pic, tolerance=0)
            most = step.get("at_most", 0.0)
            self.check(case, f"{name} is the picture of {other}", d["share"] <= most, json.dumps(d))

    def run(self, suite, only=()):
        self.out.mkdir(parents=True, exist_ok=True)
        began = time.time()
        for case in suite["case"]:
            if only and case["name"] not in only:
                continue
            print(case["name"], flush=True)
            try:
                # Also ends what a case that failed half-way left running.
                # The clock stays stopped from the first case to the last, so
                # what turns with the ticks stands alike on every machine.
                self.c.ask("freeze")
                for name, value in suite.get("options", {}).items():
                    self.c.ask("option", name=name, value=str(value))
                for name, on in suite.get("toggles", {}).items():
                    self.c.ask("toggle", name=name, on=on)
                for step in case["steps"]:
                    self.step(case["name"], step)
            except Failed as e:
                self.check(case["name"], "runs to its end", False, str(e))
                if "connection" in str(e):
                    break
        try:
            state, _ = self.c.ask("state")
            log, _ = self.c.ask("log", lines=2000)
            (self.out / "log.txt").write_text("\n".join(log["lines"]) + "\n")
        except Failed as e:
            state = {"error": str(e)}
        failed = [c for c in self.checks if not c["ok"]]
        report = {"target": self.target.name, "seconds": round(time.time() - began, 1),
                  "passed": len(self.checks) - len(failed), "failed": len(failed),
                  "checks": self.checks, "last_state": state}
        (self.out / "results.json").write_text(json.dumps(report, indent=1))
        print(f"{self.target.name}: {report['passed']} passed, {len(failed)} failed; {self.out}")
        return not failed


def compare(a, b, out, limit):
    """Every picture the two results folders share, side by side in numbers:
    the shots carry the tick they were taken at, which must be the same."""
    rows = []
    for p in sorted(a.glob("*.png")):
        q = b / p.name
        if not q.is_file():
            continue
        pa, pb = Picture(p.read_bytes()), Picture(q.read_bytes())
        ja, jb = (json.loads(x.with_suffix(".json").read_text()) for x in (p, q))
        sa, sb = ja["state"], jb["state"]
        if ja["source"] == "presented" and (pa.w, pa.h) != (pb.w, pb.h):
            # Two screens of two shapes; the off-screen shots are the ones to compare.
            rows.append({"name": p.stem, "ok": True, "compared": False,
                         "sizes": [[pa.w, pa.h], [pb.w, pb.h]]})
            print(f"  --   {p.stem}: not compared, the screens differ in size")
            continue
        d = difference(pa, pb)
        same_moment = sa["scene"] == sb["scene"] and sa["rng"] == sb["rng"]
        d.update(name=p.stem, ticks=[sa["tick"], sb["tick"]], same_moment=same_moment,
                 ok=d["share"] <= limit and same_moment)
        if (png := difference_picture(pa, pb)) and d["share"] > 0:
            (out / f"{p.stem}-difference.png").write_bytes(png)
        rows.append(d)
        print(f"  {'ok  ' if d['ok'] else 'FAIL'} {p.stem}: {d['share'] * 100:.3f}% of pixels, "
              f"mean {d.get('mean', 0):.3f}, worst {d.get('max', '-')}, box {d.get('box')}"
              + ("" if same_moment else " (not the same moment of the game)")
              + (f" sizes {d['sizes']}" if "sizes" in d else ""))
    (out / "compare.json").write_text(json.dumps(rows, indent=1))
    if not any(r.get("compared", True) for r in rows):
        raise Failed("no pictures to compare")
    return all(r["ok"] for r in rows)


# --- The command line --------------------------------------------------------


def values(words):
    """`k=v` words as arguments: a value that reads as JSON is that."""
    out = {}
    for w in words:
        k, eq, v = w.partition("=")
        if not eq:
            raise Failed(f"`{w}`: arguments are key=value")
        try:
            out[k] = json.loads(v)
        except ValueError:
            out[k] = v
    return out


def results_dir(args, what):
    if args.out:
        return pathlib.Path(args.out)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    return pathlib.Path(tempfile.gettempdir()) / "legaia-phone" / f"{what}-{stamp}"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-s", "--serial", default=os.environ.get("LEGAIA_PHONE_SERIAL"),
                    help="the one device to use (default $LEGAIA_PHONE_SERIAL)")
    ap.add_argument("--desktop", action="store_true", help="use a desktop game, a new one")
    ap.add_argument("--socket", help="with --desktop: the running game listening on this name")
    ap.add_argument("--engine", default=ENGINE, help="the desktop legaia-engine")
    ap.add_argument("--engine-arg", action="append", default=[],
                    help="one more argument for the desktop game")
    ap.add_argument("--disc", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--port", type=int, default=0, help="local port of the forward")
    ap.add_argument("--out", help="results folder")
    ap.add_argument("--case", action="append", default=[], help="only this case of a suite")
    ap.add_argument("--limit", type=float, default=0.02,
                    help="compare: the share of pixels that may differ")
    ap.add_argument("what", choices=["pair", "connect", "devices", "install", "disc", "start",
                                     "do", "run", "record", "screen", "compare", "stop"])
    ap.add_argument("rest", nargs="*")
    args = ap.parse_args(argv)
    disc = pathlib.Path(args.disc) if args.disc else None
    if disc and not disc.is_file():
        raise Failed(f"{disc}: no such disc image")

    def want(n, usage):
        if len(args.rest) != n:
            raise Failed(f"usage: phone.py {usage}")
        return args.rest

    if args.what == "pair":
        if len(args.rest) != 2:
            print(PAIR_HELP)
            return 0
        return subprocess.run(["adb", "pair", *args.rest], check=False).returncode
    if args.what == "connect":
        return subprocess.run(["adb", "connect", *want(1, "connect IP:PORT")], check=False).returncode
    if args.what == "devices":
        return subprocess.run(["adb", "devices", "-l"], check=False).returncode

    desktop = args.desktop
    if desktop and args.what in ("install", "disc", "record", "screen", "compare"):
        raise Failed(f"`{args.what}` is for a phone")
    if args.what == "compare" and len(args.rest) == 2:
        out = results_dir(args, "compare")
        out.mkdir(parents=True, exist_ok=True)
        ok = compare(*map(pathlib.Path, args.rest), out, args.limit)
        print(out)
        return 0 if ok else 1
    if args.what == "compare":
        suite = load_suite(want(1, "-s SERIAL compare SUITE.toml")[0])
        out = results_dir(args, "compare")
        ok = True
        for t in (Desktop(args.engine, disc, out / "desktop", extra=args.engine_arg),
                  Phone(args.serial, args.port)):
            try:
                t.start(fresh=True)
                ok &= Runner(t, out / t.name).run(suite, args.case)
            finally:
                t.release()
        return 0 if compare(out / "desktop", out / "phone", out, args.limit) and ok else 1

    out = results_dir(args, pathlib.Path(args.rest[0]).stem if args.what == "run" and args.rest else "do")
    t = (Desktop(args.engine, disc, out, args.socket, args.engine_arg) if desktop
         else Phone(args.serial, args.port))
    if args.what == "install":
        apk = pathlib.Path(want(1, "-s SERIAL install APK")[0])
        t.install(apk)
        print(f"{PACKAGE} installed on {t.serial}")
    elif args.what == "disc":
        if not disc:
            raise Failed("LEGAIA_DISC_BIN names no disc")
        print(f"in the app: {t.push_disc(disc)}")
    elif args.what == "start":
        try:
            st, _ = t.start().ask("state")
            print(json.dumps(st, indent=1))
            if desktop and t.proc:
                print(f"listening on {t.socket}; Ctrl+C ends it", flush=True)
                t.proc.wait()
        finally:
            t.release()
    elif args.what == "stop":
        t.stop()
    elif args.what == "screen":
        pathlib.Path(want(1, "screen OUT.png")[0]).write_bytes(t.screen())
    elif args.what == "record":
        secs, film = want(2, "record SECONDS OUT.mp4")
        t.record(int(secs), film)
        print(film)
    elif args.what == "do":
        if not args.rest:
            raise Failed("usage: phone.py do COMMAND [key=value ..]")
        try:
            c = t.start() if desktop else t.connect(10)
            kw = values(args.rest[1:])
            data, png = c.ask(args.rest[0], timeout=float(kw.pop("timeout", 120)), **kw)
            if args.rest[0] == "help":
                for h in data["commands"]:
                    print(f"{h['cmd']} {h['args']}\n    {h['does']}")
            elif args.rest[0] == "log":
                print("\n".join(data["lines"]))
            else:
                print(json.dumps(data, indent=1))
            if png:
                out.mkdir(parents=True, exist_ok=True)
                (out / "shot.png").write_bytes(png)
                print(out / "shot.png")
        finally:
            t.release()
    elif args.what == "run":
        suite = load_suite(want(1, "run SUITE.toml")[0])
        try:
            t.start(fresh=True)
            return 0 if Runner(t, out).run(suite, args.case) else 1
        finally:
            t.release()
    return 0


if __name__ == "__main__":
    # Ended from outside, it still ends the desktop game it started.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    try:
        sys.exit(main())
    except Failed as e:
        sys.exit(f"phone.py: {e}")
    except KeyboardInterrupt:
        sys.exit(130)
