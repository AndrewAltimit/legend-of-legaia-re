#!/usr/bin/env python3
"""Shared guards for the measurement tools: rules a tool can enforce, so a
run that breaks one stops with the reason instead of measuring the wrong
thing.

Imported by the film and comparison drivers (`retail-compare.py`,
`walk-film.py`, `minigame-film.py`, `cutscene-films.py`, `field-cost-films.py`,
`walk-film-rand.py`):

- `retail_only_filter(spec, by_label)` - `retail-compare.py --filter` leaves
  the patched-disc states out of a lane's run.
- `patched_state_problem(label, allow)` - a save state made on a patched
  disc keeps that build's executable in RAM, so measuring it measures the mod.
  A scenario in `scripts/scenarios.toml` that names a `resident_patch` is
  refused unless the caller passes `--allow-patched`, or a committed film set
  (`scripts/ci/film-sets/*.txt`) names it, since those patched states are part
  of a gate on purpose.
- `require_oracles(exe, tool)` - the film and comparison subcommands exist only
  in a `--features oracles` build of `legaia-engine`. A plain build (a ladder
  `cargo test` rebuilds one) fails each film with an unhelpful clap error, or
  leaves a stale binary behind. The guard asks the binary for
  `retail-compare --help` and stops with the build command when it is missing.
- `recorded_core(folder)` / `frame_price_env(folder, tool, core)` - PCSX-Redux runs
  its interpreter under a breakpoint and its recompiler under `--fast`, and
  the two charge a frame differently, so a film's frames are priced on the
  core its recording ran on. The recorder's `pcsx.log` names it, unless the
  caller knows a film copied in from another run; a folder with no such line
  is refused.
- `foreign_target_dir()` - a `CARGO_TARGET_DIR` inside another worktree
  reuses that tree's artefacts, because workspace members are keyed by
  relative path. The guard names the other worktree.

    python3 scripts/ci/lane_guards.py --selftest
"""

from __future__ import annotations

import functools
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MANIFEST = REPO / "scripts" / "scenarios.toml"
FILM_SETS = REPO / "scripts" / "ci" / "film-sets"
ORACLES_BUILD = "cargo build -p legaia-engine-shell --profile release-test --features oracles --bin legaia-engine"
# Mod state families whose labels mark them even before a manifest row exists.
PATCHED_PREFIXES = ("delilas_", "shiny_refactor_")


@functools.cache
def scenarios(manifest: Path = MANIFEST) -> dict[str, dict]:
    """The manifest's scenarios by label."""
    data = tomllib.loads(manifest.read_text())
    return {s["label"]: s for s in data.get("scenarios", []) if "label" in s}


@functools.cache
def film_set_labels(sets: Path = FILM_SETS) -> frozenset[str]:
    """Every whitespace-separated word of the committed film sets' lines
    (comments dropped). A set line names its state among its words, so a
    state any set names is in here."""
    words: set[str] = set()
    for f in sorted(sets.glob("*.txt")):
        for line in f.read_text().splitlines():
            line = line.split("#", 1)[0]
            words.update(line.split())
    return frozenset(words)


def patched_reason(label: str, by_label: dict[str, dict]) -> str | None:
    """Why `label` is a patched-disc state, or None for a retail one."""
    sc = by_label.get(label)
    if sc is not None and sc.get("resident_patch"):
        return str(sc["resident_patch"])
    if label.startswith(PATCHED_PREFIXES):
        return "a mod state family (" + label.split("_", 1)[0] + "_)"
    return None


def patched_state_problem(label: str, allow: bool = False, by_label: dict[str, dict] | None = None,
                          committed: frozenset[str] | None = None) -> str | None:
    """The refusal for measuring `label`, or None when it may run."""
    if allow:
        return None
    by_label = scenarios() if by_label is None else by_label
    reason = patched_reason(label, by_label)
    if reason is None:
        return None
    committed = film_set_labels() if committed is None else committed
    if label in committed:
        return None
    return (f"{label} was saved on a patched disc ({reason}): its RAM holds the mod's executable, "
            "so it measures the mod, not retail. Retail states only; pass --allow-patched to "
            "measure it anyway.")


def refuse_patched_state(label: str, allow: bool, tool: str) -> None:
    """Exit 2 with the refusal when `label` may not run."""
    problem = patched_state_problem(label, allow)
    if problem:
        print(f"[{tool}] refuse: {problem}", file=sys.stderr)
        sys.exit(2)


def filter_labels(spec: str, labels: list[str]) -> list[str]:
    """The labels a `retail-compare --filter` selects: comma-separated parts,
    each a substring, or an exact label after `=`."""
    parts = [p.strip() for p in spec.split(",") if p.strip()]
    out = []
    for label in labels:
        for p in parts:
            if (p.startswith("=") and label == p[1:]) or (not p.startswith("=") and p in label):
                out.append(label)
                break
    return out


def retail_only_filter(spec: str, by_label: dict[str, dict]) -> tuple[str | None, list[str]]:
    """`(filter, patched)`: a `retail-compare --filter` with the patched-disc
    states it selects left out, and those states. The filter is `spec` itself
    when it selects none, an exact-label list when it selects some, and None
    when it selects nothing else."""
    chosen = filter_labels(spec, list(by_label))
    patched = [lab for lab in chosen if patched_reason(lab, by_label)]
    if not patched:
        return spec, []
    kept = [lab for lab in chosen if lab not in patched]
    return (",".join("=" + lab for lab in kept) if kept else None), patched


@functools.cache
def _oracles_probe(exe: str, mtime: float, size: int) -> bool:
    try:
        r = subprocess.run([exe, "retail-compare", "--help"], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return False
    return r.returncode == 0


def engine_has_oracles(exe: str | Path) -> bool | None:
    """Whether the binary carries the `oracles` subcommands; None when it is
    not there at all."""
    p = Path(exe)
    if not p.is_file():
        return None
    st = p.stat()
    return _oracles_probe(str(p), st.st_mtime, st.st_size)


def require_oracles(exe: str | Path, tool: str) -> None:
    """Exit 2 unless `exe` is an `oracles` build of the engine."""
    has = engine_has_oracles(exe)
    if has:
        return
    what = "no engine binary" if has is None else "the engine binary has no oracles subcommands"
    print(f"[{tool}] refuse: {what} at {exe}. Build it with: {ORACLES_BUILD} "
          "(a ladder `cargo test` rebuilds it without the feature)", file=sys.stderr)
    sys.exit(2)


def recorded_core(folder: Path) -> str | None:
    """The PCSX-Redux core a recording ran on, `interpreter` or `recompiler`,
    off the last `CPU type:` line of the folder's `pcsx.log`."""
    log = Path(folder) / "pcsx.log"
    named = re.findall(rb"CPU type: (\w+)", log.read_bytes()) if log.is_file() else []
    return {b"Interpreted": "interpreter", b"Dynarec": "recompiler"}.get(named[-1]) if named else None


def frame_price_env(folder: Path, tool: str, core: str | None = None) -> dict[str, str]:
    """The engine's variables that price a film's field frames as its recorder
    did: on that core's clock, and on no offset from the state's ring, which
    the core that saved the state filled."""
    core = core or recorded_core(folder)
    if core is None:
        raise SystemExit(f"[{tool}] {folder}: pcsx.log names no CPU type, so its frames cannot be priced; record it again")
    return {"LEGAIA_FIELD_COST_RECOMPILER_CORE": str(int(core == "recompiler")), "LEGAIA_RC_NO_COST_ANCHOR": "1"}


def worktrees(repo: Path = REPO) -> list[Path]:
    """Every worktree of the repository, the main checkout included."""
    try:
        out = subprocess.run(["git", "-C", str(repo), "worktree", "list", "--porcelain"],
                             capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return []
    return [Path(line[len("worktree "):]).resolve() for line in out.splitlines() if line.startswith("worktree ")]


def foreign_target_dir(target: str | None = None, here: Path = REPO,
                       trees: list[Path] | None = None) -> Path | None:
    """The other worktree `CARGO_TARGET_DIR` points into, or None."""
    target = os.environ.get("CARGO_TARGET_DIR") if target is None else target
    if not target:
        return None
    t = Path(target).resolve()
    here = here.resolve()
    if t == here or here in t.parents:
        return None
    for w in (worktrees(here) if trees is None else trees):
        if w == here:
            continue
        if t == w or w in t.parents:
            return w
    return None


def warn_foreign_target_dir(tool: str) -> None:
    """Print a warning when `CARGO_TARGET_DIR` is inside another worktree."""
    other = foreign_target_dir()
    if other:
        print(f"[{tool}] warning: CARGO_TARGET_DIR={os.environ['CARGO_TARGET_DIR']} is inside another "
              f"worktree ({other}). Workspace members are keyed by relative path, so this checkout's "
              f"build reuses that tree's artefacts. Unset it or point it at {REPO / 'target'}.",
              file=sys.stderr)


def selftest() -> int:
    import tempfile

    fails: list[str] = []

    def check(cond: bool, what: str) -> None:
        if not cond:
            fails.append(what)

    by_label = {
        "town01_walk": {"label": "town01_walk"},
        "seed_bag": {"label": "seed_bag", "resident_patch": "starting bag"},
        "delilas_gi_x": {"label": "delilas_gi_x", "resident_patch": "delilas party swap"},
    }
    none: frozenset[str] = frozenset()
    check(patched_state_problem("town01_walk", by_label=by_label, committed=none) is None, "retail state passes")
    check(patched_state_problem("seed_bag", by_label=by_label, committed=none) is not None, "resident_patch refused")
    check(patched_state_problem("seed_bag", allow=True, by_label=by_label, committed=none) is None,
          "--allow-patched passes")
    check(patched_state_problem("seed_bag", by_label=by_label, committed=frozenset({"seed_bag"})) is None,
          "a committed set's patched state passes")
    check(patched_state_problem("shiny_refactor_new", by_label=by_label, committed=none) is not None,
          "an unlisted mod-family label is refused")
    check(filter_labels("=a,bc", ["a", "ab", "xbcx", "b"]) == ["a", "xbcx"], "filter semantics")
    check(retail_only_filter("town", by_label) == ("town", []), "a retail-only filter is unchanged")
    check(retail_only_filter("_", by_label) == ("=town01_walk", ["seed_bag", "delilas_gi_x"]),
          "patched states leave a mixed filter")
    check(retail_only_filter("=seed_bag", by_label) == (None, ["seed_bag"]), "a patched-only filter is refused")

    with tempfile.TemporaryDirectory() as tmp:
        log = Path(tmp) / "pcsx.log"
        check(recorded_core(Path(tmp)) is None, "no log names no core")
        log.write_bytes(b"CPU type: Interpreted\n")
        check(frame_price_env(Path(tmp), "t")["LEGAIA_FIELD_COST_RECOMPILER_CORE"] == "0", "an interpreter's film")
        log.write_bytes(b"CPU type: Interpreted\nCPU type: Dynarec (arm64)\n")
        check(frame_price_env(Path(tmp), "t")["LEGAIA_FIELD_COST_RECOMPILER_CORE"] == "1", "the last run's core counts")
        check(frame_price_env(Path(tmp), "t", "interpreter")["LEGAIA_FIELD_COST_RECOMPILER_CORE"] == "0", "a named core wins")

    # The real manifest: every mod-family label carries a resident_patch.
    real = scenarios()
    for label in real:
        if label.startswith(PATCHED_PREFIXES):
            check(patched_reason(label, real) is not None, f"{label}: mod family without resident_patch")

    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        a, b = root / "a", root / "b"
        check(foreign_target_dir(str(b / "target"), here=a, trees=[a, b]) == b.resolve(),
              "target in another worktree is foreign")
        check(foreign_target_dir(str(a / "target"), here=a, trees=[a, b]) is None, "own target is fine")
        check(foreign_target_dir("", here=a, trees=[a, b]) is None, "unset is fine")
        check(foreign_target_dir(str(root / "shared"), here=a, trees=[a, b]) is None,
              "a target outside every worktree is fine")
        nested = a / ".claude" / "wt"
        check(foreign_target_dir(str(nested / "target"), here=nested, trees=[a, nested]) is None,
              "a worktree nested in the main checkout keeps its own target")

        # The oracles probe: a script that knows the subcommand and one that does not.
        good, bad = root / "good", root / "bad"
        good.write_text("#!/bin/sh\n[ \"$1\" = retail-compare ] && exit 0\nexit 2\n")
        bad.write_text("#!/bin/sh\necho \"error: unrecognized subcommand '$1'\" >&2\nexit 2\n")
        for p in (good, bad):
            p.chmod(0o755)
        check(engine_has_oracles(good) is True, "oracles build detected")
        check(engine_has_oracles(bad) is False, "plain build detected")
        check(engine_has_oracles(root / "missing") is None, "missing binary detected")

        # The shell twin, scripts/lib/target-dir.sh, on a real repository with two worktrees.
        repo, other = root / "repo", root / "other"
        git = ["git", "-c", "user.email=t@t", "-c", "user.name=t", "-c", "init.defaultBranch=main"]
        subprocess.run([*git, "init", "-q", str(repo)], check=True)
        subprocess.run([*git, "-C", str(repo), "commit", "-q", "--allow-empty", "-m", "x"], check=True)
        subprocess.run([*git, "-C", str(repo), "worktree", "add", "-q", "-b", "o", str(other)], check=True)
        lib = REPO / "scripts" / "lib" / "target-dir.sh"
        for target, want in ((other / "target", 1), (repo / "target", 0), (root / "shared", 0), ("", 0)):
            env = dict(os.environ, CARGO_TARGET_DIR=str(target))
            r = subprocess.run(["bash", "-c", f'source "{lib}"; legaia_check_target_dir "{repo}"'],
                               env=env, capture_output=True, text=True)
            check(r.returncode == want, f"target-dir.sh: {target or 'unset'} -> {r.returncode}, want {want}")
            check(("another worktree" in r.stderr) == bool(want), f"target-dir.sh: warning text for {target}")

    for f in fails:
        print(f"[lane_guards] FAIL {f}", file=sys.stderr)
    if not fails:
        print("[lane_guards] selftest OK")
    return 1 if fails else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--selftest"]:
        sys.exit(selftest())
    print(__doc__)
    sys.exit(2)
