#!/usr/bin/env python3
"""Fail when a build meant for players contains the test control server.

    check-no-test-control.py [--test-build] FILE ..

The server (`crates/engine-shell/src/control.rs`, cargo feature
`test-control`) carries a marker string in every build that has it. Each FILE
is an APK, a zip or tar of a release, or a bare executable or library; every
file inside an archive is read. An APK must further be the release package
and ask for no permission beyond those of `crates/android/AndroidManifest.xml`.

`--test-build` turns the marker test round: the file must contain the server.
CI runs it on the `build-apk.sh --test` APK, which shows that the marker
still survives a build, so its absence from a release means something.
"""

import pathlib
import re
import sys
import tarfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
MARKER = b"legaia-test-control-server"
TEST_PACKAGE = "org.legaiaengine.app.test"
# The system adds its own to a debuggable build; none of ours looks so.
PERMISSION = re.compile(r"(?:[a-z][\w]*\.)+permission\.[A-Z_]+")


def source_marker():
    """The marker as the server's source spells it."""
    text = (ROOT / "crates/engine-shell/src/control.rs").read_text()
    m = re.search(r'pub const MARKER: &str = "([^"]+)";', text)
    return m.group(1).encode() if m else None


def allowed_permissions():
    text = (ROOT / "crates/android/AndroidManifest.xml").read_text()
    return set(re.findall(r'<uses-permission[^>]*android:name="([^"]+)"', text))


def members(path):
    """`(name, bytes)` of the file, or of everything in it."""
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as z:
            for i in z.infolist():
                if not i.is_dir():
                    yield i.filename, z.read(i)
    elif tarfile.is_tarfile(path):
        with tarfile.open(path) as t:
            for i in t:
                if i.isfile():
                    yield i.name, t.extractfile(i).read()
    else:
        yield path.name, path.read_bytes()


def manifest_text(data):
    """A binary manifest's strings, whichever way its pool spells them."""
    return data.decode("utf-16-le", "ignore") + data[1:].decode("utf-16-le", "ignore") \
        + data.decode("latin-1")


def problems(path, test_build=False):
    out, held, code = [], [], 0
    for name, data in members(path):
        # An ELF, PE or Mach-O file: what a server would be in.
        code += data[:4] in (b"\x7fELF", b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe") or data[:2] == b"MZ"
        if MARKER in data:
            held.append(name)
        if name == "AndroidManifest.xml":
            text = manifest_text(data)
            if not test_build and TEST_PACKAGE in text:
                out.append("is the test package")
            extra = set(PERMISSION.findall(text)) - allowed_permissions()
            if extra:
                out.append(f"asks for {', '.join(sorted(extra))}")
    if not code:
        out.append("holds no program: nothing was checked")
    if test_build and not held:
        out.append("has no test control server: the marker no longer shows one")
    if not test_build and held:
        out.append(f"contains the test control server, in {', '.join(held)}")
    return out


def main(argv):
    test_build = "--test-build" in argv
    files = [pathlib.Path(a) for a in argv if a != "--test-build"]
    if not files:
        sys.exit(__doc__)
    if source_marker() != MARKER:
        sys.exit("check-no-test-control: control.rs spells another MARKER than this script")
    bad = False
    for f in files:
        if not f.is_file():
            sys.exit(f"check-no-test-control: no {f}")
        found = problems(f, test_build)
        bad = bad or bool(found)
        for p in found or ["ok"]:
            print(f"{f}: {p}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
