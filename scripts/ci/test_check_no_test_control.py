"""`check-no-test-control.py` fails where it must."""

import importlib.util
import io
import pathlib
import tarfile
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("check", HERE / "check-no-test-control.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

CLEAN = b"\x7fELF" + bytes(64)
SERVED = CLEAN + check.MARKER + bytes(8)


def manifest(package, *permissions):
    return b"\0\0" + "\0".join([package, *permissions, ""]).encode("utf-16-le")


class Check(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.at = pathlib.Path(self.dir.name)

    def apk(self, lib, *permissions, package="org.legaiaengine.app"):
        p = self.at / "a.apk"
        with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
            z.writestr("AndroidManifest.xml", manifest(package, *permissions))
            z.writestr("lib/arm64-v8a/liblegaia_android.so", lib)
        return p

    def test_the_marker_is_the_servers(self):
        self.assertEqual(check.source_marker(), check.MARKER)

    def test_a_clean_apk_passes(self):
        self.assertEqual(check.problems(self.apk(CLEAN, "android.permission.INTERNET")), [])

    def test_a_server_in_an_apk_fails(self):
        self.assertIn("contains the test control server", check.problems(self.apk(SERVED))[0])

    def test_a_new_permission_fails(self):
        for permission in ("android.permission.CAMERA", "com.example.permission.X"):
            self.assertIn(permission, check.problems(self.apk(CLEAN, permission))[0])

    def test_the_test_package_fails(self):
        apk = self.apk(CLEAN, package=check.TEST_PACKAGE)
        self.assertEqual(check.problems(apk), ["is the test package"])

    def test_a_bare_program_and_a_tar_are_read(self):
        exe = self.at / "legaia-engine"
        exe.write_bytes(SERVED)
        self.assertTrue(check.problems(exe))
        exe.write_bytes(CLEAN)
        self.assertEqual(check.problems(exe), [])
        tar = self.at / "r.tar.gz"
        with tarfile.open(tar, "w:gz") as t:
            i = tarfile.TarInfo("bin/legaia-engine")
            i.size = len(SERVED)
            t.addfile(i, io.BytesIO(SERVED))
        self.assertTrue(check.problems(tar))

    def test_a_file_with_no_program_is_no_pass(self):
        p = self.at / "notes.txt"
        p.write_text("nothing here")
        self.assertTrue(check.problems(p))

    def test_a_test_build_must_have_the_server(self):
        self.assertEqual(check.problems(self.apk(SERVED, package=check.TEST_PACKAGE), True), [])
        self.assertTrue(check.problems(self.apk(CLEAN, package=check.TEST_PACKAGE), True))


if __name__ == "__main__":
    unittest.main()
