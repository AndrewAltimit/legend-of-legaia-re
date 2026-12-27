#!/usr/bin/env python3
"""The launcher's Update button on Android, end to end, against a fake release.

    python3 scripts/android/e2e_update.py --serial S --old OLD.apk --new NEW.apk [--out DIR]

OLD and NEW are two release-package builds (`build-apk.sh` without
`--test`, so package `org.legaiaengine.app`, whose update check is on) of
two release versions, signed with the same key, named as the release names
them (`legend-of-legaia-<version>-android-arm64.apk`). Local only: it
uninstalls the release package from the device first, and needs `adb root`
(a userdebug image such as the Cuttlefish one) to plant a file in the app's
storage and read it back.

A local HTTP server stands in for GitHub: the app reads it through
`adb reverse` and the `debug.legaia.update_server` property
(`LEGAIA_DIAG_UPDATE_SERVER`), whose `<base>/releases/latest` and
`<base>/releases/download/v<version>/` have GitHub's shapes. The run:

1. OLD installed and opened with no release on offer; a marker file planted
   beside the app's own (the stand-in for the disc copy).
2. NEW served with its SHA256SUMS: the Update button appears; pressed, the
   app opens the "install unknown apps" page, which is allowed; the
   installer's confirm screen is cancelled first (the offer stays), then
   accepted.
3. The app comes back as NEW, every file it had is unchanged, the cached
   APK is gone and nothing newer is offered.
4. A release whose SHA256SUMS does not match its APK: the install is
   refused before the installer, and the app stays NEW.

Screenshots and report.json go to --out.
"""

import argparse
import functools
import hashlib
import http.server
import json
import pathlib
import re
import shutil
import sys
import threading
import time

from e2e import Device, Log
from e2e_disc import ui_nodes

PACKAGE = "org.legaiaengine.app"
ACTIVITY = f"{PACKAGE}/legaia.android.MainActivity"
DATA = f"/data/data/{PACKAGE}"
MARKER = "disc/legaia-update-test-marker.bin"


def version_of(apk):
    m = re.search(r"legend-of-legaia-(\d+\.\d+\.\d+)-android-arm64\.apk$", apk.name)
    if not m:
        sys.exit(f"{apk.name} is not named legend-of-legaia-<version>-android-arm64.apk")
    return m.group(1)


class Release:
    """The fake release server's files."""

    def __init__(self, root):
        self.root = root
        self.base = ""

    def none(self):
        shutil.rmtree(self.root / "releases", ignore_errors=True)

    def offer(self, version, apk, sum_of=None):
        """Serve `apk` as release `version`; its SHA256SUMS line hashes
        `sum_of` (the APK itself by default)."""
        self.none()
        name = f"legend-of-legaia-{version}-android-arm64.apk"
        d = self.root / "releases" / "download" / f"v{version}"
        d.mkdir(parents=True)
        shutil.copyfile(apk, d / name)
        digest = hashlib.sha256((sum_of or apk).read_bytes()).hexdigest()
        (d / "SHA256SUMS").write_text(f"{digest}  {name}\n")
        prefix = f"{self.base}/releases/download/v{version}/"
        latest = {
            "tag_name": f"v{version}",
            "draft": False,
            "prerelease": False,
            "assets": [
                {"name": name, "size": (d / name).stat().st_size,
                 "browser_download_url": prefix + name},
                {"name": "SHA256SUMS", "size": (d / "SHA256SUMS").stat().st_size,
                 "browser_download_url": prefix + "SHA256SUMS"},
            ],
        }
        (self.root / "releases" / "latest").write_text(json.dumps(latest))


class Run:
    def __init__(self, dev, out):
        self.dev, self.out = dev, out
        self.log = Log(dev)
        self.results = []

    def check(self, name, ok, detail=""):
        self.results.append({"check": name, "ok": bool(ok), "detail": str(detail)})
        print(f"[{'ok' if ok else 'FAIL'}] {name}{': ' + str(detail) if detail else ''}", flush=True)
        return ok

    def root_sh(self, cmd, **kw):
        return self.dev.sh(cmd, **kw)

    def version(self):
        m = re.search(r"versionName=(\S+)", self.dev.sh(f"dumpsys package {PACKAGE}", check=False))
        return m.group(1) if m else None

    def start(self):
        self.log.seen = self.log.mark()
        self.dev.sh(f"am start -n {ACTIVITY}")

    def stop(self):
        self.dev.sh(f"am force-stop {PACKAGE}")

    def files(self):
        """sha256 of every file the app keeps, but the ones it rewrites on its
        own (its log, the pipeline cache)."""
        listing = self.dev.sh(f"cd {DATA}/files && find . -type f -exec sha256sum {{}} +", check=False)
        out = {}
        for line in listing.splitlines():
            parts = line.split(None, 1)
            if len(parts) != 2:
                continue
            name = parts[1].strip().removeprefix("./")
            if name.startswith("pipeline-cache/") or name.endswith(".log"):
                continue
            out[name] = parts[0]
        return out

    def tap_item(self, field):
        """Tap a launcher button or row where the launcher says it is: its
        state line's `<field>` (surface pixels). The place moves with the
        screen's shape: a tall phone with the touch controls shown centres
        a 4:3 stage, so no fixed share of the screen hits it on every
        device."""
        end = time.time() + 30
        st = {}
        while time.time() < end:
            st = self.log.state("launcher", timeout=10)
            m = re.fullmatch(r"(\d+),(\d+)", st.get(field, ""))
            if m:
                self.dev.sh(f"input tap {m.group(1)} {m.group(2)}")
                time.sleep(0.8)
                return
        raise RuntimeError(f"the launcher shows no {field}; last state {st}")

    def press_update(self):
        self.tap_item("update_at")

    def wait_text(self, texts, timeout=60):
        """The first of `texts` shown on screen (uiautomator), with its centre."""
        end = time.time() + timeout
        while time.time() < end:
            for t, x, y in ui_nodes(self.dev):
                for want in texts:
                    if t.lower() == want.lower():
                        return t, x, y
            time.sleep(1)
        return None

    def update_state(self, prefix, timeout=180):
        end = time.time() + timeout
        last = None
        while time.time() < end:
            try:
                st = self.log.state("launcher", timeout=5)
            except TimeoutError:
                continue
            last = st.get("update")
            if last and last.startswith(prefix):
                return last
        raise TimeoutError(f"the update state never began {prefix!r}; last {last!r}")

    def run(self, old, new, release):
        d = self.dev
        v_old, v_new = version_of(old), version_of(new)
        d.sh("settings put secure immersive_mode_confirmations confirmed", check=False)
        d.sh("settings put system screen_off_timeout 2147483647", check=False)
        d.sh("svc power stayon true", check=False)
        d.sh("input keyevent KEYCODE_WAKEUP", check=False)
        d.sh("wm dismiss-keyguard", check=False)
        # Nothing of an earlier run in the back stack: a Settings page left
        # under the app is what Android shows when the update replaces it.
        for pkg in ("com.android.settings", "com.google.android.documentsui",
                    "com.google.android.packageinstaller"):
            d.sh(f"am force-stop {pkg}", check=False)
        d.sh("input keyevent KEYCODE_HOME", check=False)
        d.sh("setprop debug.legaia.state 1")
        d.sh(f"setprop debug.legaia.update_server {release.base}")
        d.sh(f"pm uninstall {PACKAGE}", check=False)
        d.adb("install", str(old), timeout=600)
        self.check(f"{v_old} installed", self.version() == v_old, self.version())
        d.sh(f"appops set {PACKAGE} REQUEST_INSTALL_PACKAGES default", check=False)

        # 1. No release on offer: the app opens with no button.
        release.none()
        self.log.clear()
        self.start()
        self.log.wait("launcher: first frame drawn", timeout=300)
        st = self.update_state("-", timeout=60)
        self.check("no release on offer: no Update button", st == "-", st)
        # A setting changed, so the launcher writes its settings file:
        # "Vibrate on touch" (On by default) turned off: the first tap takes
        # the row, the second steps its value.
        self.tap_item("vibrate_at")
        self.tap_item("vibrate_at")
        time.sleep(2)
        d.screenshot("old-no-offer")
        self.stop()
        uid = d.sh(f"stat -c %u {DATA}").strip()
        d.sh(f"mkdir -p {DATA}/files/disc && head -c 65536 /dev/urandom > {DATA}/files/{MARKER}"
             f" && chown -R {uid}:{uid} {DATA}/files/disc")
        before = self.files()
        self.check("the app's files before the update", MARKER in before and len(before) > 1,
                   sorted(before))

        # 2. A newer release: offered, cancelled once, then installed.
        release.offer(v_new, new)
        self.log.clear()
        self.start()
        st = self.update_state("available:", timeout=120)
        self.check(f"{v_new} is offered", st == f"available:{v_new}", st)
        time.sleep(1)
        d.screenshot("update-offered")
        self.press_update()
        # "Allow from this source" until Android 16, "Always allow" on 17.
        allow = self.wait_text(["Allow from this source", "Always allow"], timeout=120)
        if self.check("the app opens the install-unknown-apps page", allow is not None,
                      d.sh("dumpsys window | grep mCurrentFocus", check=False).strip()):
            d.screenshot("allow-unknown-apps")
            d.sh(f"input tap {allow[1]} {allow[2]}")
            time.sleep(1)
            d.screenshot("allowed")
            d.sh("input keyevent KEYCODE_BACK")
        confirm = self.wait_text(["Update", "Install"], timeout=180)
        if not self.check("the system installer asks to confirm", confirm is not None):
            raise RuntimeError("no confirm screen")
        d.screenshot("installer-confirm")
        cancel = self.wait_text(["Cancel"], timeout=10)
        d.sh(f"input tap {cancel[1]} {cancel[2]}")
        st = self.update_state("available:", timeout=60)
        self.check("cancelling keeps the offer", st == f"available:{v_new}", st)
        # The dialog takes a tap while it closes.
        while self.wait_text(["Cancel"], timeout=1):
            time.sleep(0.5)
        time.sleep(1)
        d.screenshot("cancelled")
        self.press_update()
        confirm = self.wait_text(["Update", "Install"], timeout=180)
        if not self.check("asked again, the installer confirms", confirm is not None):
            raise RuntimeError("no second confirm screen")
        d.sh(f"input tap {confirm[1]} {confirm[2]}")
        end = time.time() + 300
        while time.time() < end and self.version() != v_new:
            time.sleep(2)
        self.check(f"{v_new} is installed", self.version() == v_new, self.version())
        time.sleep(5)
        d.screenshot("after-install")
        top = d.sh("dumpsys activity activities | grep -m1 topResumedActivity", check=False).strip()
        # Replacing the package ends the running app. Android 17 starts it
        # again by itself; Android 16 and older leave the home screen, and
        # the app cannot come back on its own there: a start from its
        # MY_PACKAGE_REPLACED receiver is a background activity launch,
        # which the system blocks. The guide tells the player to open it
        # again; what must never be in front is a page of the update's own
        # (the installer, the unknown-apps setting).
        sdk = int(d.sh("getprop ro.build.version.sdk").strip() or 0)
        if sdk >= 37:
            self.check("after the install the app is back in front", PACKAGE in top, top)
        else:
            home = d.sh("cmd package resolve-activity --brief -a android.intent.action.MAIN "
                        "-c android.intent.category.HOME", check=False).strip().splitlines()[-1:]
            home_pkg = home[0].split("/")[0] if home else "?"
            self.check(f"after the install the app or the home screen is in front (API {sdk})",
                       PACKAGE in top or home_pkg in top, top)

        # 3. The new version runs, with every file kept: a cold start.
        self.stop()
        self.log.clear()
        self.start()
        line = self.log.wait("Legend of Legaia .* starting", timeout=120)
        self.check(f"the app starts as {v_new}", f"Legend of Legaia {v_new} starting" in line, line)
        self.log.wait("launcher: first frame drawn", timeout=300)
        st = self.update_state("-", timeout=60)
        self.check("nothing newer is offered", st == "-", st)
        d.screenshot("new-running")
        after = self.files()
        lost = {k for k in before if after.get(k) != before[k]}
        self.check("the app's files survive the update", not lost, sorted(lost) or sorted(after))
        cache = d.sh(f"ls {DATA}/cache/update", check=False).strip()
        self.check("the downloaded APK is cleaned up", ".apk" not in cache, cache or "(empty)")

        # 4. A checksum that does not match: refused, nothing installed.
        bad = ".".join(str(int(x) + (1 if i == 1 else 0)) for i, x in enumerate(v_new.split(".")))
        release.offer(bad, new, sum_of=old)
        self.stop()
        self.log.clear()
        self.start()
        st = self.update_state("available:", timeout=120)
        self.check(f"{bad} is offered", st == f"available:{bad}", st)
        self.press_update()
        st = self.update_state("failed:", timeout=180)
        self.check("an APK not matching SHA256SUMS is refused", "does not match" in st, st)
        time.sleep(1)
        d.screenshot("mismatch-refused")
        self.check("the app stays at its version", self.version() == v_new, self.version())
        cache = d.sh(f"ls {DATA}/cache/update", check=False).strip()
        self.check("the refused APK is removed", ".apk" not in cache, cache or "(empty)")
        self.stop()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--serial", required=True)
    ap.add_argument("--old", required=True, type=pathlib.Path)
    ap.add_argument("--new", required=True, type=pathlib.Path)
    ap.add_argument("--out", type=pathlib.Path, default=pathlib.Path("target/android-e2e-update"))
    a = ap.parse_args()
    if a.out.exists():
        shutil.rmtree(a.out)
    a.out.mkdir(parents=True)
    root = a.out / "server"
    root.mkdir()
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(root))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_address[1]
    release = Release(root)
    release.base = f"http://127.0.0.1:{port}"
    dev = Device(a.serial, a.out)
    dev.adb("root", check=False)
    dev.adb("wait-for-device", timeout=60)
    time.sleep(2)
    dev.adb("reverse", f"tcp:{port}", f"tcp:{port}")
    run = Run(dev, a.out)
    try:
        run.run(a.old, a.new, release)
    except Exception as e:  # a step that cannot go on is a failed check
        run.check("the run reached its end", False, repr(e))
        dev.screenshot("failure")
    (a.out / "logcat.txt").write_text(dev.adb("logcat", "-d", "-s", "legaia:*", check=False))
    dev.adb("reverse", "--remove", f"tcp:{port}", check=False)
    server.shutdown()
    ok = all(r["ok"] for r in run.results)
    (a.out / "report.json").write_text(json.dumps(run.results, indent=1))
    print(f"{sum(r['ok'] for r in run.results)}/{len(run.results)} checks passed")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
