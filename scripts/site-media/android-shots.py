#!/usr/bin/env python3
"""The Android guide's pictures: install, choose the disc, play, on an emulator.

Drives an Android emulator through adb, from a fresh install of a release APK
to the game, and writes one PNG per step (`adb exec-out screencap -p`) under
`--out` (default `captures/site-media/guides/android/`, gitignored: the game
frames are rendered from the disc). `guide-shots.py` crops and compresses
them into `site/img/guides/` from media.toml's `[[guide]]` rows with
`kind = "android"`.

    scripts/site-media/android-shots.py --apk C:/path/legend-of-legaia-1.52.0-android-arm64.apk \\
        --disc C:/path/disc.bin --ssh winhost --adb C:/sdk/platform-tools/adb.exe

`--ssh HOST` runs adb on another machine (the emulator's host), and the APK
and disc paths are then that machine's; without it adb runs here. The
emulator needs a hardware GPU (`-gpu host`): with SwiftShader the game's
swapchain times out and the frames come out black. The screen is taken as a
1080x2400 phone (1080x2400 portrait, 2400x1080 in the game); the game's taps
are in those pixels.

What it does, in order (each step's PNG is named after it):

  files          the Files app's Download folder holding the APK
  unknown-source Android asks whether Files may install apps
  install        "Do you want to install this app?" (after Allow)
  installed      "App installed."
  first-launch   the launcher's first start: Choose disc
  picker         the system file picker on Downloads, the disc in it
  disc-ready     the launcher with the disc copied in (after a restart:
                 a surface the picker covered comes back black on an
                 emulator)
  title          the title screen under the touch controls
  settings       the in-game settings over it (the menu button)
  new-game       the New Game rules
  field          Rim Elm after the opening, touch controls over the field

The disc is pushed into the emulator's Download folder for the picker and
deleted again at the end; the app (and the copy it made) stays installed.
"""
import argparse
import re
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PACKAGE = "org.legaiaengine.app"
DISC_NAME = "Legend of Legaia (USA).bin"


class Device:
    def __init__(self, ssh, adb, serial, out):
        self.ssh, self.adb_path, self.serial, self.out = ssh, adb, serial, out

    def adb(self, args, binary=False):
        if self.ssh:
            cmd = ["ssh", self.ssh, f'cmd /c {self.adb_path} -s {self.serial} {args}']
        else:
            cmd = f"{self.adb_path} -s {self.serial} {args}"
        r = subprocess.run(cmd, capture_output=True, shell=not self.ssh)
        return r.stdout if binary else r.stdout.decode(errors="replace")

    def shot(self, name):
        data = self.adb("exec-out screencap -p", binary=True)
        (self.out / f"{name}.png").write_bytes(data)
        print(f"android-shots: {name}", file=sys.stderr)

    def ui(self):
        self.adb("shell uiautomator dump /data/local/tmp/ui.xml")
        x = self.adb("shell cat /data/local/tmp/ui.xml")
        rx = r'text="([^"]*)"[^>]*?content-desc="([^"]*)"[^>]*?bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"'
        return [(m[0] or m[1], *map(int, m[2:])) for m in re.findall(rx, x)]

    def tap_text(self, text, tries=10):
        for _ in range(tries):
            for t, x0, y0, x1, y1 in self.ui():
                if t == text:
                    self.tap((x0 + x1) // 2, (y0 + y1) // 2)
                    return
            time.sleep(1)
        sys.exit(f"android-shots: no '{text}' on screen")

    def tap(self, x, y):
        self.adb(f"shell input tap {x} {y}")

    def hold(self, x, y, ms):
        self.adb(f"shell input swipe {x} {y} {x} {y} {ms}")


# The touch controls' centres on a 2400x1080 landscape screen.
CROSS, START, SELECT, UP, MENU, PLAY, CHOOSE = (
    (2163, 977), (1360, 1020), (1167, 1020), (363, 715), (1263, 65), (705, 350), (705, 470))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--apk", required=True, help="the release APK (a path on the adb host)")
    ap.add_argument("--disc", required=True, help="the disc image (a path on the adb host)")
    ap.add_argument("--name", help="the APK's name on the phone (default: the release's name, "
                    "legend-of-legaia-<version>-android-arm64.apk, from --version)")
    ap.add_argument("--version", default="1.52.0")
    ap.add_argument("--ssh", help="run adb on this host")
    ap.add_argument("--adb", default="adb")
    ap.add_argument("--serial", default="emulator-5560")
    ap.add_argument("--out", type=Path, default=REPO / "captures/site-media/guides/android")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    d = Device(a.ssh, a.adb, a.serial, a.out)
    apk_name = a.name or f"legend-of-legaia-{a.version}-android-arm64.apk"
    dl = "/sdcard/Download"

    d.adb(f"uninstall {PACKAGE}")
    d.adb(f"shell rm -f {dl}/Legend*USA*.bin")
    # Single quotes: one argument through both PowerShell and a POSIX shell.
    d.adb(f"push '{a.apk}' {dl}/{apk_name}")
    # Files on the Download folder, as a list (the names in full). The
    # install source starts refused, as on a new phone.
    d.adb("shell appops set com.google.android.documentsui REQUEST_INSTALL_PACKAGES default")
    d.adb("shell input keyevent KEYCODE_HOME")
    d.adb("shell am force-stop com.android.settings")
    d.adb("shell am force-stop com.google.android.documentsui")
    d.adb("shell am start -a android.intent.action.VIEW -t vnd.android.document/root "
          "-d content://com.android.externalstorage.documents/root/primary com.google.android.documentsui")
    time.sleep(3)
    d.tap_text("Download")
    time.sleep(2)
    if any(t == "List view" for t, *_ in d.ui()):
        d.tap_text("List view")
        time.sleep(1)
    d.shot("files")
    d.tap_text(apk_name)
    time.sleep(3)
    d.shot("unknown-source")
    d.tap_text("Settings")
    time.sleep(2)
    d.tap_text("Allow from this source")
    time.sleep(3)
    # Android 16 shows the installer over the setting once it is allowed;
    # an older one goes back to Files for a second tap.
    if not any(t == "Install" for t, *_ in d.ui()):
        d.tap_text("Navigate up")
        time.sleep(2)
        d.tap_text(apk_name)
        time.sleep(3)
    d.shot("install")
    d.tap_text("Install")
    time.sleep(20)
    d.shot("installed")
    d.adb(f"push '{a.disc}' '{dl}/{DISC_NAME}'")
    d.tap_text("Open")
    time.sleep(25)
    d.shot("first-launch")
    d.tap(*CHOOSE)
    time.sleep(6)
    for _ in range(3):  # the drawer can swallow a tap while it slides in
        d.tap_text("Show roots")
        time.sleep(3)
        d.tap_text("Downloads")
        time.sleep(3)
        if any(t == "Files in Downloads" for t, *_ in d.ui()):
            break
    if any(t == "List view" for t, *_ in d.ui()):
        d.tap_text("List view")
        time.sleep(1)
    d.shot("picker")
    d.tap_text(DISC_NAME)
    time.sleep(40)
    d.adb(f"shell am force-stop {PACKAGE}")
    d.adb(f"shell monkey -p {PACKAGE} 1")
    time.sleep(25)
    d.shot("disc-ready")
    d.tap(*PLAY)
    time.sleep(30)
    d.shot("title")
    d.tap(*MENU)
    time.sleep(4)
    d.shot("settings")
    d.tap(2297, 843)  # Circle: close
    time.sleep(2)
    d.tap(*START)
    time.sleep(4)
    d.tap(*CROSS)
    time.sleep(5)
    d.shot("new-game")
    d.tap(*CROSS)  # Begin
    time.sleep(10)
    d.hold(*SELECT, 3500)  # hold Select: skip the opening
    time.sleep(60)  # to the name screen
    d.tap(*START)  # the name: Vahn ("Is this name okay?" opens on No)
    time.sleep(4)
    d.tap(*UP)
    time.sleep(1.5)
    d.tap(*CROSS)
    for _ in range(25):  # the first lines in Rim Elm
        time.sleep(3)
        d.tap(*CROSS)
    time.sleep(4)
    d.shot("field")
    d.adb(f"shell rm {dl}/Legend*USA*.bin")


if __name__ == "__main__":
    main()
