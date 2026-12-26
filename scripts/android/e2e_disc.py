"""The disc tier of e2e.py: the game itself, with the player's own disc.

Runs only when LEGAIA_DISC_BIN names a disc image, and only on a local
emulator: the disc is copied to the emulator's Download folder and picked
through the system file picker, and the screenshots this tier takes show
game content, so they stay in --out and are never uploaded.

What it does, as a player would with a controller: a fresh install picks the
disc, the app is restarted and still knows it; Play, the title (compared with
the desktop build's title when LEGAIA_ENGINE_BIN names a desktop
legaia-engine), New Game, the opening skipped, the first field reached, a
walk, the field menu opened and closed; the app sent to the background
(the interrupted-game save), killed, started again and the game continued
where it was, after a trip to the title that keeps it; suspend and resume, sleep and wake, the controller unplugged
and plugged back in. The field's frame rate is sampled and reported.
"""

import pathlib
import re
import subprocess
import time

from e2e import (
    ACTIVITY,
    PACKAGE,
    PLAY_TO_FIRST_FRAME_CEILING_S,
    Pad,
    lit_fraction,
    startup_steps,
)
from frame_compare import best

DOWNLOAD = "/sdcard/Download"


def ui_nodes(d):
    """(text, centre x, centre y) of every labelled node on the screen. The
    dump stays out of shared storage, or the picker lists it as recent."""
    d.sh("uiautomator dump /data/local/tmp/legaia-ui.xml", check=False)
    xml = d.sh("cat /data/local/tmp/legaia-ui.xml", check=False)
    out = []
    for m in re.finditer(r'text="([^"]*)"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml):
        x0, y0, x1, y1 = map(int, m.group(2, 3, 4, 5))
        out.append((m.group(1), (x0 + x1) // 2, (y0 + y1) // 2))
    return out


def tap_text(d, text, timeout=30):
    end = time.time() + timeout
    while time.time() < end:
        for t, x, y in ui_nodes(d):
            if t == text:
                d.sh(f"input tap {x} {y}")
                return True
        time.sleep(1)
    return False


def focused(d):
    return d.sh("dumpsys window | grep mCurrentFocus", check=False)


# The d-pad walk: how long a press is held, and the pause after a Cross that
# advances the opening's talk, in the game's own frames; and the wall-clock
# bound on the whole search, for a host that runs the field at a frame a
# second.
WALK_HOLD_FRAMES = 150
WALK_TALK_FRAMES = 60
WALK_CEILING_S = 15 * 60


def wait_frames(log, target, deadline, done=None):
    """The window's state once its frame count reaches `target` (or `done`
    holds for it), or the last state seen at `deadline`."""
    while True:
        st = log.state("window", timeout=60)
        if int(st["frames"]) >= target or (done and done(st)) or time.time() >= deadline:
            return st


def distance(a, b):
    ax, az = map(int, a.split(","))
    bx, bz = map(int, b.split(","))
    return ((ax - bx) ** 2 + (az - bz) ** 2) ** 0.5


def desktop_title(out):
    """The desktop build's title frames, or None without LEGAIA_ENGINE_BIN."""
    import os

    exe = os.environ.get("LEGAIA_ENGINE_BIN")
    disc = os.environ.get("LEGAIA_DISC_BIN")
    if not exe:
        return None
    shots = out / "desktop"
    shots.mkdir(exist_ok=True)
    subprocess.run(
        [exe, "play-window", "--disc", disc, "--boot-ui", "--screenshot-every", "100",
         "--screenshot-dir", str(shots), "--screenshot-last-tick", "1300"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=600, check=False,
        env={**os.environ, "XMODIFIERS": "@im=none"})
    # The title holds still from about tick 700 on.
    return sorted(shots.glob("tick_01*.png")) or None


def disc_tier(run, disc):
    d, log, check = run.dev, run.log, run.check
    size = disc.stat().st_size

    # --- The disc, picked once and remembered --------------------------------
    target = f"{DOWNLOAD}/{disc.name}"
    if d.sh(f"stat -c %s '{target}'", check=False).strip() != str(size):
        d.adb("push", str(disc), target, timeout=600)
    d.sh("content call --method scan_volume --uri content://media --arg external_primary", check=False)
    run.stop()
    run.start(fresh=True)
    d.sh("setprop debug.legaia.state 1")
    log.wait("first frame drawn", 300)
    pad = Pad(d, "xbox")
    log.state("launcher", focus="ChooseDisc", timeout=60)
    # The picker can take several seconds to come up; a second press while
    # it does would pick whatever it lists first.
    for _ in range(2):
        pad.tap("south")
        end = time.time() + 15
        while time.time() < end and "documentsui" not in focused(d):
            time.sleep(1)
        if "documentsui" in focused(d):
            break
    check("the system file picker opens for the disc", "documentsui" in focused(d), focused(d).strip())
    tap_text(d, "Large files", 15)
    time.sleep(3)
    picked = tap_text(d, disc.name, 30)
    check("the disc is listed in the picker and chosen", picked)
    st = log.state("launcher", timeout=300, focus="Play")
    check("the disc is copied in and ready", st["disc"] == disc.name, st)
    copy = d.sh(f"run-as {PACKAGE} stat -c %s 'files/disc/{disc.name}'", check=False).strip()
    check("the app's copy is the whole disc", copy == str(size), f"{copy} of {size} bytes")

    # The faithful 4:3 picture for the frame compare; then a restart, which
    # must still know the disc.
    run.stop()
    # A fresh install has no options file until a setting changes; the rest
    # of the file keeps its defaults.
    d.sh(f"run-as {PACKAGE} sh -c 'f=files/legaia-options.toml; touch $f; "
         f"grep -v ^view_aspect $f > $f.new; echo view_aspect = \\\"4:3\\\" >> $f.new; mv $f.new $f'")
    run.start()
    log.wait("first frame drawn", 300)
    st = log.state("launcher", timeout=60)
    check("a restart remembers the disc", st["disc"] == disc.name and st["focus"] == "Play", st)

    # --- Title ---------------------------------------------------------------
    pad.close()
    pad = Pad(d, "xbox")
    log.state("launcher", touch="false", timeout=30)
    pad.tap("start")
    t0 = time.time()
    st = log.state("window", timeout=300)
    for _ in range(120):
        st = log.state("window", timeout=60)
        if st["screen"] == "title" and st["movie"] == "false":
            break
        time.sleep(1)
    check("Play reaches the title", st["screen"] == "title", f"{time.time() - t0:.0f}s, {st['fps']} fps")
    run.time_startup("Play to the game's first frame", startup_steps(log.lines()),
                     "launcher: play pressed", "game: first frame", PLAY_TO_FIRST_FRAME_CEILING_S)
    time.sleep(3)
    shot, img = d.screenshot("title")
    check("the title is drawn", lit_fraction(img) > 0.05, f"lit {lit_fraction(img):.2f}")
    frames = desktop_title(d.out)
    if frames:
        diff, which, scale = best(shot, frames)
        # A black frame or another screen scores 17 or more against the title.
        check("the title matches the desktop build's", diff < 9,
              f"mean difference {diff:.1f}/255 against {pathlib.Path(which).name}, picture at {scale:.2f} of the height")
    else:
        print("[skip] desktop compare: LEGAIA_ENGINE_BIN is not set")

    # --- New Game to the first field ------------------------------------------
    pad.tap("start")
    sel = pad.kind["buttons"]["select"]
    for _ in range(80):
        st = log.state("window", timeout=60)
        if st["screen"] == "game" and st["scene"] == "town01":
            break
        if st["scene"] == "opdeene":
            # Holding Back (Select) skips the opening.
            pad.events(["EV_KEY", sel, 1])
            time.sleep(3)
            pad.events(["EV_KEY", sel, 0])
            time.sleep(2)
        else:
            pad.tap("south")
            time.sleep(1)
    check("New Game reaches the first field", st["scene"] == "town01" and st["screen"] == "game", st["scene"])

    # The opening's talk runs on Cross; a walk is the first press that moves
    # the lead. Every wait is counted in the game's own frames (the state
    # line's `frames`), not in seconds: on a loaded host the field draws a
    # frame or two a second, and a press held for a fixed time ended before
    # the lead took a step. The wall clock only bounds the whole search.
    moved = None
    deadline = time.time() + WALK_CEILING_S
    while moved is None and time.time() < deadline:
        st = log.state("window")
        before = st["player"]
        pad.events(["EV_ABS", "ABS_HAT0Y", 1])
        st = wait_frames(log, int(st["frames"]) + WALK_HOLD_FRAMES, deadline,
                         lambda f: distance(before, f["player"]) > 64)
        pad.events(["EV_ABS", "ABS_HAT0Y", 0])
        if distance(before, st["player"]) > 64:
            moved = (before, st["player"])
            break
        pad.tap("south")
        wait_frames(log, int(st["frames"]) + WALK_TALK_FRAMES, deadline)
    check("the d-pad walks the lead", moved, moved)
    d.screenshot("field")

    samples = []
    for _ in range(5):
        samples.append(float(log.state("window")["fps"]))
        time.sleep(2)
    check("the field's frame rate is sampled", samples, f"{min(samples):.1f}-{max(samples):.1f} fps")

    # The opening's talk holds the menu and saving shut; Cross through it
    # until the game could be saved (`save=true`: the field, no script).
    # On the way is the naming screen, where Cross types the letter under
    # the cursor: Start jumps to Select and Cross takes the name as it
    # stands ("Vahn"); its "Is this name okay?" opens on No, as in retail,
    # so Up before the last Cross.
    for _ in range(90):
        if log.state("window")["save"] == "true":
            break
        for button in ("start", "south", "up", "south"):
            if button == "up":
                pad.hat(0, -1, hold=0.4)
            else:
                pad.tap(button, hold=0.4)
            time.sleep(1)
    st = log.state("window")
    check("the opening ends in a field the game could save in", st["save"] == "true", st["player"])

    # --- Field menu -------------------------------------------------------------
    before = d.screenshot("before-menu")[1]
    pad.tap("north")
    time.sleep(5)
    menu = d.screenshot("menu")[1]
    pad.tap("east")
    time.sleep(5)
    after = d.screenshot("after-menu")[1]
    check("Triangle opens the field menu and Circle closes it",
          abs(lit_fraction(menu) - lit_fraction(before)) > 0.02
          and abs(lit_fraction(after) - lit_fraction(before)) < 0.05,
          f"lit {lit_fraction(before):.2f} -> {lit_fraction(menu):.2f} -> {lit_fraction(after):.2f}")

    # --- Leave, the save it makes, killed, started, continued ---------------------
    where = log.state("window")["player"]
    d.sh("input keyevent KEYCODE_HOME")
    st = log.state("window", away="true", timeout=60)
    check("leaving the screen holds the game and its sound", st["paused"] == "true", st)
    time.sleep(2)
    saved = d.sh(f"run-as {PACKAGE} ls files", check=False)
    check("leaving writes the interrupted-game save", "interrupted.lgsf" in saved)
    run.stop()
    check("the app is killed", not d.pid())
    run.start()
    log.wait("first frame drawn", 300)
    st = log.state("launcher", timeout=60)
    check("the launcher offers to continue", "interrupted" in st["status"], st["status"])
    pad.close()
    pad = Pad(d, "xbox")
    log.state("launcher", touch="false", timeout=30)

    # The title is one button down; the interrupted game is set aside for it.
    pad.hat(0, 1)
    st = log.state("launcher", timeout=30)
    check("Title screen is beside Resume game", st["focus"] == "Title", st["focus"])
    d.screenshot("resume-or-title")
    pad.tap("south")
    st = log.state("window", timeout=300, screen="title")
    check("Title screen opens the title past an interrupted game", st["screen"] == "title", st)
    saved = d.sh(f"run-as {PACKAGE} ls files", check=False)
    check("the interrupted game is kept", "interrupted-1.lgsf" in saved)
    d.sh("input keyevent KEYCODE_HOME")
    log.state("window", away="true", timeout=60)
    run.stop()
    run.start()
    log.wait("first frame drawn", 300)
    st = log.state("launcher", timeout=60)
    check("a title left behind is no interrupted game", "interrupted" not in st["status"], st["status"])

    # Back to it through the Continue page: its first row.
    pad.close()
    pad = Pad(d, "xbox")
    for _ in range(12):
        st = log.state("launcher", timeout=30)
        if st["focus"] == "Recent":
            break
        pad.hat(0, 1)
    pad.tap("south")
    pad.hat(1, 0)
    st = log.state("launcher", timeout=30)
    for _ in range(12):
        if st["focus"].startswith("RecentRow"):
            break
        pad.hat(0, 1)
        st = log.state("launcher", timeout=30)
    d.screenshot("continue-page")
    pad.tap("south")
    st = log.state("window", timeout=300, screen="game")
    for _ in range(30):
        # The first 3D frame compiles the CPU renderer's draw code while the
        # warm-up still builds pipelines: about a minute with no state line.
        st = log.state("window", timeout=300)
        if int(st["frames"]) > 30:
            break
    check("the game continues where it was", st["scene"] == "town01" and distance(st["player"], where) < 256,
          f"{where} -> {st['player']}")

    # --- Suspend and resume, sleep and wake, unplug and replug -----------------------
    d.sh("input keyevent KEYCODE_HOME")
    log.state("window", away="true", timeout=60)
    time.sleep(5)
    d.sh(f"am start -n {ACTIVITY}")
    st = log.state("window", away="false", timeout=120)
    f0 = int(st["frames"])
    st = log.state("window", timeout=30)
    time.sleep(4)
    st = log.state("window", timeout=30)
    check("back from the home screen the game runs on", int(st["frames"]) > f0 and st["silenced"] == "false",
          f"frames {f0} -> {st['frames']}")
    pid = d.pid()
    d.sh("input keyevent KEYCODE_SLEEP")
    time.sleep(6)
    d.sh("input keyevent KEYCODE_WAKEUP")
    d.sh("wm dismiss-keyguard", check=False)
    st = log.state("window", away="false", timeout=120)
    f0 = int(st["frames"])
    time.sleep(4)
    st = log.state("window", timeout=30)
    check("sleep and wake: the same process, still running", d.pid() == pid and int(st["frames"]) > f0,
          f"pid {pid}, frames {f0} -> {st['frames']}")
    pad.close()
    st = log.state("window", touch="true", timeout=30)
    check("the controller unplugged in the game brings the touch controls", st["controllers"] == "0", st["controllers"])
    pad = Pad(d, "xbox")
    pad.tap("south")
    st = log.state("window", touch="false", timeout=30)
    check("plugged back in, its buttons hide them", st["controllers"] == "1", st["controllers"])
    pad.close()
