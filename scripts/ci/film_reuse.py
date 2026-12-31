"""What a gate film's result is a function of, and the test that lets an earlier one stand in.

`film-strict.py --gate` writes `film-key.json` beside each film's report: a digest for every
input the film was made from, under the input's name. `--reuse DIR` looks in an earlier run's
`--out` directory and takes a film over when every digest is the one it would be filmed on
now; otherwise the film runs, and the run says which input changed.

An input is digested by its bytes, but for the frames of a recording and the disc's extracted
tree, which are digested by each file's path, size, inode, mtime and ctime: a write moves the
ctime whatever is done to the mtime. The engine counts as its binary, so a source change that
leaves the binary alone leaves the films alone, and one that moves any byte refuses them all.

The full gate passes no `--reuse`, and neither a baseline nor a candidate is written from a
reused film (`docs/tooling/cast-sequence-oracle.md`).
"""

from __future__ import annotations

import ast
import functools
import hashlib
import json
import os
import re
import shutil
import sys
from pathlib import Path

CI = Path(__file__).resolve().parent
KEY = "film-key.json"
# Bumped when a film's files or the meaning of an input change.
FORMAT = 1
# The settings that reach a driver, a shader compiler or the engine.
ENV = ("LEGAIA_", "WGPU_", "VK_", "MESA_", "__GL", "NVIDIA_", "LIBGL_", "LD_PRELOAD", "LD_LIBRARY_PATH")
# Of a film's own files, what a later step of a gate reads or a person looks at; the frames are gone.
FRAMES = re.compile(r"^e_.*\.png$")


def _sha(*parts: str | bytes) -> str:
    h = hashlib.sha256()
    for p in parts:
        b = p.encode() if isinstance(p, str) else p
        h.update(len(b).to_bytes(8, "little") + b)
    return h.hexdigest()


def _stat(path: Path) -> str:
    s = path.stat()
    return f"{s.st_size} {s.st_ino} {s.st_mtime_ns} {s.st_ctime_ns}"


@functools.lru_cache(maxsize=None)
def _content(path: str, stat: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def content(path: Path) -> str:
    """A file's digest, read once while its stat stands; `absent` for no file."""
    return _content(str(path), _stat(path)) if path.is_file() else "absent"


def tree(root: Path, by_stat=lambda p: True) -> str:
    """Every file under `root` by relative path, and by its stat or its bytes."""
    if not root.is_dir():
        return "absent"
    rows = []
    for d, _, names in os.walk(root, followlinks=True):
        here = os.path.relpath(d, root)
        for n in names:
            p = Path(d) / n
            # A link to nothing is part of the tree too.
            rows.append(f"{here}/{n} "
                        f"{(_stat(p) if by_stat(p) else content(p)) if p.exists() else 'dangling'}")
    return _sha(*sorted(rows))


@functools.lru_cache(maxsize=None)
def _imports(path: str, stat: str) -> tuple[str, ...]:
    """The modules a script imports, wherever in it the statement stands."""
    names: dict[str, None] = {}
    for node in ast.walk(ast.parse(Path(path).read_text())):
        if isinstance(node, ast.Import):
            names.update((a.name.split(".")[0], None) for a in node.names)
        elif isinstance(node, ast.ImportFrom):
            names[(node.module or "").split(".")[0]] = None
    return tuple(names)


def scripts(first: list[Path], dirs: list[Path]) -> list[Path]:
    """`first` and every script of ours they import, at any depth."""
    seen: dict[Path, None] = {}
    todo = list(first)
    while todo:
        p = todo.pop()
        if p in seen:
            continue
        seen[p] = None
        todo += [f for n in _imports(str(p), _stat(p)) for d in dirs if (f := d / f"{n}.py").is_file()]
    return sorted(seen)


def state_files(repo: Path, library: Path, args: list[str], rec: Path) -> list[Path]:
    """The save states a film reads: those its scenario row names by fingerprint, and the one its
    recording says it played on from."""
    label = args[args.index("--state") + 1] if "--state" in args else ""
    text = (repo / "scripts" / "scenarios.toml").read_text()
    row = next((b for b in text.split("[[scenarios]]") if f'label = "{label}"' in b), "")
    names = set(re.findall(r"\b[0-9a-f]{64}\b", row))
    manifest = rec / "manifest.txt"
    if manifest.is_file():
        names |= {Path(ln.split("=", 1)[1].strip()).stem for ln in manifest.read_text().splitlines()
                  if ln.split("=", 1)[0].strip() == "sstate" and "=" in ln}
    return sorted(f for n in names if n for d in library.iterdir() if d.is_dir() for f in d.glob(f"{n}*") if f.is_file())


def inputs(repo: Path, exe: Path, reader: Path, driver: Path, args: list[str], rec: Path, env: dict,
           extracted: list[Path], library: Path) -> dict[str, str] | None:
    """A digest for each thing the film of `args` over the recording `rec` is a function of, or
    `None` when one cannot be read: such a film is never taken over."""
    try:
        states = state_files(repo, library, args, rec)
        if not states or not exe.is_file() or not reader.is_file():
            return None
        ram = [repo / args[i + 1] for i, a in enumerate(args) if a == "--cast-ram"]
        frames = lambda p: p.suffix == ".raw" or p.stat().st_size > 1 << 24  # noqa: E731
        gpu = Path("/proc/driver/nvidia/version")
        disc = Path(env.get("LEGAIA_DISC_BIN", ""))
        return {
            "format": str(FORMAT),
            "engine": content(exe),
            "state reader": content(reader),
            "scripts": _sha(sys.version, *(f"{p.name} {content(p)}" for p in scripts(
                [driver, CI / "film-strict.py", Path(__file__).resolve()], [CI, repo / "scripts" / "pcsx-redux"]))),
            "film line": _sha(*args),
            "environment": _sha(*(f"{k}={v}" for k, v in sorted(env.items())
                                  if k.startswith(ENV) and k != "LEGAIA_CAST_SEQ_EXE")),
            "scenario manifest": content(repo / "scripts" / "scenarios.toml"),
            "save state": _sha(*(f"{p.name} {content(p)}" for p in states)),
            "recording": _sha(str(rec), tree(rec, frames)),
            "cast RAM": _sha(*(tree(d, frames) for d in ram)),
            "disc": _sha(_stat(disc) if disc.is_file() else "absent", *(extracted_tree(d) for d in extracted)),
            "graphics driver": _sha(gpu.read_text() if gpu.is_file() else "none", os.uname().release, os.uname().machine),
        }
    except (OSError, ValueError, SyntaxError):
        return None


@functools.lru_cache(maxsize=None)
def extracted_tree(root: Path) -> str:
    """The extracted disc: its executable, archive and name table by their bytes, the rest by stat.
    Read once a run, for its thousands of files."""
    return tree(root, lambda p: p.name not in ("PROT.DAT", "SCUS_942.54", "CDNAME.TXT"))


def note(d: Path, key: dict[str, str] | None) -> None:
    """Leave the key beside a finished film, with the report's own digest."""
    if key is not None:
        (d / KEY).write_text(json.dumps({"inputs": key, "report": content(d / "report.json")}, indent=1) + "\n")


def refusal(old: Path, key: dict[str, str] | None) -> str | None:
    """Why the film in `old` cannot stand for one made on `key`; `None` when it can."""
    if key is None:
        return "an input of the film cannot be read"
    try:
        kept = json.loads((old / KEY).read_text())
        was, report = kept["inputs"], kept["report"]
    except (OSError, ValueError, KeyError, TypeError):
        return "no film with a key there"
    if changed := sorted(k for k in key.keys() | was.keys() if key.get(k) != was.get(k)):
        return f"changed: {', '.join(changed)}"
    return None if content(old / "report.json") == report != "absent" else "its report is not the one it was kept with"


def take(old: Path, d: Path) -> None:
    """Copy a kept film to `d`, its recording's link and key included."""
    if old.resolve() != d.resolve():
        shutil.copytree(old, d, symlinks=True, dirs_exist_ok=True,
                        ignore=lambda _, names: [n for n in names if FRAMES.match(n)])


def self_test() -> bool:
    """A film stands in for itself, and each input changed on its own refuses it."""
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        repo = Path(t)
        fp = "ab" * 32

        def put(rel: str, text: str = "x") -> Path:
            p = repo / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
            return p

        exe, reader = put("engine"), put("pcsxr-state")
        put("scripts/pcsx-redux/helper.py", "A = 1\n")
        driver = put("driver.py", "def f():\n    import helper\n")
        put("scripts/scenarios.toml", f'[[scenarios]]\nlabel = "s"\nbackup_fingerprint = "{fp}"\n')
        put("rec/manifest.txt", f"sstate = /x/{'cd' * 32}.sstate\n")
        put("rec/meta.csv")
        put("rec/r_00001.raw")
        put(f"lib/pcsx-redux/{fp}.sstate")
        put(f"lib/pcsx-redux/{'cd' * 32}.sstate")
        put("ram/ram_00000.bin")
        put("extracted/PROT.DAT")
        put("extracted/font/atlas.png")
        disc = put("disc.bin")
        env = {"LEGAIA_DISC_BIN": str(disc), "PATH": "/a"}
        args = ["--state", "s", "--cast-ram", "ram"]

        def key(args=args, env=env) -> dict | None:
            extracted_tree.cache_clear()
            return inputs(repo, exe, reader, driver, args, repo / "rec", env, [repo / "extracted"], repo / "lib")

        old = repo / "old"
        put("old/report.json", "{}")
        put("old/engine/e_00001.png")
        put("old/engine/sfx.csv")
        note(old, key())
        ok = [refusal(old, key()) is None, refusal(old, key(env={**env, "PATH": "/b"})) is None]
        take(old, repo / "new")
        ok += [refusal(repo / "new", key()) is None, (repo / "new/engine/sfx.csv").is_file(),
               not (repo / "new/engine/e_00001.png").exists()]

        def refused(why: str, k: dict | None) -> None:
            got = refusal(old, k)
            if got != f"changed: {why}":
                print(f"film_reuse: a changed {why} gave {got!r}")
            ok.append(got == f"changed: {why}")

        refused("film line", key(args=[*args, "--strike-deal"]))
        refused("environment", key(env={**env, "WGPU_BACKEND": "gl"}))
        # Each file, rewritten at its own size with its mtime put back: a stat that trusted the mtime would miss it.
        for rel, why in (("engine", "engine"), ("pcsxr-state", "state reader"), ("driver.py", "scripts"),
                         ("scripts/pcsx-redux/helper.py", "scripts"), ("scripts/scenarios.toml", "scenario manifest"),
                         ("rec/meta.csv", "recording"), ("rec/r_00001.raw", "recording"),
                         (f"lib/pcsx-redux/{fp}.sstate", "save state"),
                         (f"lib/pcsx-redux/{'cd' * 32}.sstate", "save state"), ("ram/ram_00000.bin", "cast RAM"),
                         ("extracted/PROT.DAT", "disc"), ("extracted/font/atlas.png", "disc"), ("disc.bin", "disc")):
            p = repo / rel
            st, was = p.stat(), p.read_text()
            p.write_text(was.replace("x", "y") if "x" in was else was.replace("A = 1", "A = 2").replace("[[scen", "\n[[scen")
                         .replace("def f", "def g"))
            os.utime(p, ns=(st.st_atime_ns, st.st_mtime_ns))
            refused(why, key())
            p.write_text(was)
            os.utime(p, ns=(st.st_atime_ns, st.st_mtime_ns))
            note(old, key())
        (repo / "rec/late.csv").write_text("x")
        refused("recording", key())
        (repo / "rec/late.csv").unlink()
        for f in (repo / "lib/pcsx-redux").iterdir():
            f.unlink()
        ok.append(key() is None and refusal(old, None) is not None)
        put(f"lib/pcsx-redux/{fp}.sstate")
        put(f"lib/pcsx-redux/{'cd' * 32}.sstate")
        note(old, key())
        ok.append(refusal(old, key()) is None)
        put("old/report.json", '{"strict": 1}')
        ok += [refusal(old, key()) is not None, refusal(repo / "none", key()) is not None]
    # What the real driver imports is in the key, and the full gate asks for no reuse.
    names = {p.name for p in scripts([CI / "cast-sequence.py"], [CI, CI.parent / "pcsx-redux"])}
    ok.append({"cast-sequence.py", "lane_guards.py", "sstate_vram.py"} <= names)
    ok.append(not re.search(r"(film-strict|retail-compare)\.py[^\]\n]*--reuse", (CI / "full-gate.py").read_text()))
    return all(ok)
