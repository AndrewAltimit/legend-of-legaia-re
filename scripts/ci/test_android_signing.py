#!/usr/bin/env python3
"""Drives setup-android-signing.sh against a stub `gh` and a temporary backup
folder. It never reaches GitHub: the stub is first on PATH and keeps the
"secrets" as files. Needs keytool (skips without).

With ANDROID_HOME set and LEGAIA_TEST_APK naming an APK, it also signs that APK
with the key the script made and has android-sign-apk.sh verify the signer.

    python3 scripts/ci/test_android_signing.py
"""
import base64
import os
import pathlib
import shutil
import stat
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
KEYSTORE, PASSWORD = "LEGAIA_ANDROID_KEYSTORE_BASE64", "LEGAIA_ANDROID_KEYSTORE_PASSWORD"

# Records argv, stores `secret set` stdin, fails on demand.
STUB = r"""#!/bin/bash
printf '%s\n' "$*" >> "$STUB/argv"
case "$1 $2" in
  "auth status") exit "${STUB_AUTH:-0}" ;;
  "api repos/"*) echo "${STUB_ADMIN:-true}" ;;
  "secret list") for f in "$STUB"/secrets/*; do [ -e "$f" ] && printf '%s\t2026-01-01\n' "$(basename "$f")"; done; exit 0 ;;
  "secret set")
    value="$(cat)"
    [ -n "${STUB_NO_STDIN:-}" ] && exit 1
    case "$*" in *--no-store*) echo encrypted; exit 0 ;; esac
    [ "${STUB_FAIL:-}" = "$3" ] && exit 1
    printf '%s' "$value" > "$STUB/secrets/$3" ;;
  *) echo "unexpected gh $*" >&2; exit 9 ;;
esac
"""


@unittest.skipUnless(shutil.which("keytool"), "keytool not installed")
class Setup(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = pathlib.Path(tmp.name)
        (self.tmp / "bin").mkdir()
        (self.tmp / "t").mkdir()
        (self.tmp / "stub/secrets").mkdir(parents=True)
        gh = self.tmp / "bin/gh"
        gh.write_text(STUB)
        gh.chmod(0o755)
        self.backup = self.tmp / "backup"
        self.pin = self.tmp / "pin.sha256"
        self.outputs = []

    def run_setup(self, *args, answer="yes\n", **env):
        r = subprocess.run(
            [HERE / "setup-android-signing.sh", "--repo", "someone/somewhere", *args],
            input=answer, text=True, capture_output=True,
            env={**os.environ, "PATH": f"{self.tmp}/bin:{os.environ['PATH']}", "STUB": f"{self.tmp}/stub",
                 "LEGAIA_ANDROID_SIGNING_DIR": str(self.backup), "LEGAIA_ANDROID_CERT_PIN": str(self.pin),
                 "TMPDIR": f"{self.tmp}/t", **env})
        self.outputs.append(r.stdout + r.stderr)
        return r

    def secret(self, name):
        p = self.tmp / "stub/secrets" / name
        return p.read_text() if p.exists() else None

    def assert_clean(self):
        """No secret printed or passed as an argument, no temp file left."""
        argv = (self.tmp / "stub/argv").read_text()
        seen = "".join(self.outputs) + argv
        for p in self.backup.rglob("password.txt"):
            self.assertNotIn(p.read_text().strip(), seen)
        for p in self.backup.rglob("*.p12"):
            self.assertNotIn(base64.b64encode(p.read_bytes()).decode()[:40], seen)
        self.assertEqual(list((self.tmp / "t").iterdir()), [])
        self.assertEqual(list(self.backup.glob(".new.*")), [])

    def test_fresh_run_then_rerun_stops(self):
        r = self.run_setup()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("someone/somewhere", r.stdout)
        key, pw = self.backup / "legaia-release.p12", self.backup / "password.txt"
        self.assertEqual(stat.S_IMODE(self.backup.stat().st_mode), 0o700)
        for p in (key, pw):
            self.assertEqual(stat.S_IMODE(p.stat().st_mode), 0o600)
        self.assertEqual(base64.b64decode(self.secret(KEYSTORE)), key.read_bytes())
        self.assertEqual(self.secret(PASSWORD), pw.read_text())
        sha = self.pin.read_text().strip()
        self.assertIn(":".join(sha[i:i + 2] for i in range(0, 64, 2)).upper(), r.stdout)
        listing = subprocess.run(
            ["keytool", "-list", "-v", "-keystore", key, "-storepass:file", pw],
            text=True, capture_output=True, env={**os.environ, "LC_ALL": "C"}).stdout
        self.assertIn("Owner: CN=Legaia Engine\n", listing)
        before = key.read_bytes(), self.secret(KEYSTORE)

        r = self.run_setup()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("Nothing was changed", r.stderr)
        self.assertEqual(before, (key.read_bytes(), self.secret(KEYSTORE)))

        r = self.run_setup("--reupload")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(before, (key.read_bytes(), self.secret(KEYSTORE)))
        self.assert_clean()

    def test_half_finished_run_resumes_with_the_same_key(self):
        for failing in (KEYSTORE, PASSWORD):
            with self.subTest(failing=failing):
                r = self.run_setup(STUB_FAIL=failing)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn("Run this script again", r.stderr)
                self.assertIsNone(self.secret(PASSWORD))
                key = (self.backup / "legaia-release.p12").read_bytes()
        r = self.run_setup()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(base64.b64decode(self.secret(KEYSTORE)), key)
        self.assertIsNotNone(self.secret(PASSWORD))
        self.assert_clean()

    def test_secret_without_backup_is_refused(self):
        (self.tmp / "stub/secrets" / PASSWORD).write_text("theirs")
        r = self.run_setup()
        self.assertNotEqual(r.returncode, 0)
        self.assertFalse(self.backup.exists())
        self.assertEqual(self.secret(PASSWORD), "theirs")

    def test_partial_secrets_of_another_run_are_refused(self):
        self.assertEqual(self.run_setup().returncode, 0)
        (self.tmp / "stub/secrets" / KEYSTORE).unlink()
        self.assertNotEqual(self.run_setup().returncode, 0)
        self.assertIsNone(self.secret(KEYSTORE))

    def test_replace_needs_the_flag_and_the_word(self):
        self.assertEqual(self.run_setup().returncode, 0)
        old = self.secret(KEYSTORE)
        r = self.run_setup("--replace-key", answer="yes\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("WARNING", r.stdout)
        self.assertEqual(self.secret(KEYSTORE), old)
        r = self.run_setup("--replace-key", answer="replace\n")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotEqual(self.secret(KEYSTORE), old)
        kept = list(self.backup.glob("replaced-*/legaia-release.p12"))
        self.assertEqual(base64.b64decode(old), kept[0].read_bytes())
        self.assert_clean()

    def test_dry_run_and_refusals_write_nothing(self):
        r = self.run_setup("--dry-run", answer="")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("SHA-256", r.stdout)
        for kw in ({"answer": "no\n"}, {"answer": ""}, {"STUB_AUTH": "1"}, {"STUB_ADMIN": "false"},
                   {"STUB_NO_STDIN": "1"}):
            with self.subTest(kw=kw):
                self.assertNotEqual(self.run_setup(**kw).returncode, 0)
        self.assertNotEqual(self.run_setup("--backup-dir", str(HERE / "x")).returncode, 0)
        self.assertFalse(self.backup.exists())
        self.assertFalse(self.pin.exists())
        self.assertEqual(list((self.tmp / "stub/secrets").iterdir()), [])
        self.assertEqual(list((self.tmp / "t").iterdir()), [])

    @unittest.skipUnless(os.environ.get("LEGAIA_TEST_APK") and os.environ.get("ANDROID_HOME"),
                         "needs ANDROID_HOME and LEGAIA_TEST_APK")
    def test_signs_an_apk_with_the_key(self):
        self.assertEqual(self.run_setup().returncode, 0)
        out = self.tmp / "signed.apk"

        def sign(pin=None, **env):
            base = {k: v for k, v in os.environ.items() if k not in (KEYSTORE, PASSWORD)}
            return subprocess.run(
                [HERE / "android-sign-apk.sh", "release", os.environ["LEGAIA_TEST_APK"], out],
                text=True, capture_output=True,
                env={**base, "LEGAIA_ANDROID_CERT_PIN": str(pin or self.pin), "TMPDIR": f"{self.tmp}/t", **env})

        keys = {KEYSTORE: self.secret(KEYSTORE), PASSWORD: self.secret(PASSWORD)}
        r = sign(**keys)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn(self.pin.read_text().strip(), r.stdout)
        self.assertNotIn(keys[PASSWORD], r.stdout + r.stderr)
        r = sign()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("setup-android-signing.sh", r.stderr)
        other = self.tmp / "other"
        other.write_text("0" * 64)
        self.assertNotEqual(sign(pin=other, **keys).returncode, 0)
        self.assert_clean()


if __name__ == "__main__":
    unittest.main()
