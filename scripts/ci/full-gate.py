#!/usr/bin/env python3
"""The end-of-work gate as one command: everything a change owes before it merges.

    scripts/ci/full-gate.py                  # the whole gate, every failure reported
    scripts/ci/full-gate.py --list           # what would run, and how
    scripts/ci/full-gate.py --only repo,fmt  # a subset: gate names, globs or groups
    scripts/ci/full-gate.py --skip 'ladder-seed-*'
    scripts/ci/full-gate.py --ladder-round 1 # a quarter of the playthroughs; 1 to 4 are all of them
    scripts/ci/full-gate.py --resume         # rerun what did not pass on this tree
    scripts/ci/full-gate.py --selftest       # the parser and the scheduler, on fakes

What it runs, in groups:

    repo     every `run:` step of main-ci.yml's Repo Gates job, in a clean
             `git worktree add HEAD` with no disc in the environment and no
             gitignored data, as the runner sees them
    tree     fmt, clippy and the wasm type-check (read from the PR Lint job),
             the same job's ratchet steps again where the data is, the baseline
             loosening gate against --base, tracked-but-ignored site files,
             revert-scan
    tests    the workspace tests with the disc (read from the Disc-Gated Tests job)
    ladder   part B, part C default, and every seed `[continuous_seeds]` names
    retail   retail-compare --images --check and its clean / enhanced smoke tiers,
             audio sweep, PCM check, the film cue gate, the strict films, the
             pixel reasons check, the walk films' rand ratchet, the battle-end,
             field sound and cutscene film sets, capture coverage
    wasm     the bundle build, its freshness, the disc play check, headless page
             checks, the quality step-down, the cost ratchet
    android  the Android End-to-End job's test APK and its no-disc tier, on a
             Cuttlefish device booted for the run

Run lines come out of the workflow file each time, so a step added there is a
gate here with no edit. A step's name becomes its gate's name: `ci-<slug>`.

It reports, it does not decide: no gate blesses, proposes or pushes, a command
carrying such a flag is refused before anything runs, and the `tree-unchanged`
gate fails if a tracked file moved during the run. Ratchet modes always measure
fresh (`--check` reads no result cache).

A skip is not a pass. A gate whose driver printed `[skip]` is reported as SKIP
and the verdict line says so, except in the `repo` group, where a ratchet that
skips for want of the disc is the runner's own behaviour.

Output lands under --out (default target/full-gate): one log per gate in `logs/`,
`timing.md`, and `state.json` for --resume. Exit 0 only if nothing failed.

Parallelism: the box is shared (it is also the CI runner), so the default budgets
come from its core count. --max-cpu (nine tenths) is what each gate is weighed
against; the ladder's one-core runs have their own, --ladder-cpu (four fifths), and
run at nice 10, so they take only what the rest leaves. --jobs is what
the audio gates and libtest get, and what retail-compare's count is derived from;
--cargo-jobs is CARGO_BUILD_JOBS. --memory-max caps the
engine-looping gates through `systemd-run --user --scope`. See
docs/tooling/build-and-test-speed.md#the-full-gate.
"""

from __future__ import annotations

import argparse
import dataclasses
import fnmatch
import hashlib
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path
from typing import Callable

REPO = Path(__file__).resolve().parents[2]
WORKFLOW = Path(".github/workflows/main-ci.yml")
SPINE_BASELINE = Path("scripts/replays/full_game_baseline.toml")
PROFILE = "release-test"
# The module of engine-shell's tests that `ladder-b` and `ladder-c` run between them.
LADDER_TESTS = "full_game_ladder::"
# The two CPU budgets a gate can draw on.
MAIN, LADDER = "main", "ladder"
# How many `--ladder-round`s run every playthrough once.
LADDER_ROUNDS = 4
# Where a gate's windows open. OWN: an Xvfb started for that gate alone, so gates that
# draw pictures run side by side, none opens on the desk's screen, and no window manager
# shrinks the smoke tier's 960x720 window. REAL: the machine's own display, for the
# browser steps, whose frames an Xvfb paces several times slower.
OWN, REAL = "own", "real"
XVFB_SCREEN = "1920x1440x24"

# A gate here never writes a baseline and never publishes anything.
FORBIDDEN = re.compile(
    r"--bless\b|--update-baseline\b|--write-baseline\b|--propose\b|\bgit\s+push\b"
    r"|\bgit\s+commit\b|\bgh\s+(pr|release)\b"
)
# The data a tree needs for its gates to measure anything.
DATA_PATHS = ("extracted/PROT.DAT", "saves/library", "captures", "ghidra/scripts/funcs")
# The line of a failed gate's log worth putting in the table.
FAILURE_LINE = re.compile(r"\b(?:FAILED|problem\(s\)|error(?:\[|:)|panicked|failure|regress\w*|drops?|Diff in)\b", re.I)
ANSI = re.compile(r"\x1b(?:\[[0-9;]*[A-Za-z]|\([A-Z0-9])")
SKIP_LINE = re.compile(r"^\s*\[skip\]|\bSKIPPED\b|^\[no baseline\]", re.M)

# The order gates are offered to the budget, ahead of plan order. The ladder's runs are the
# longest part of a run and one of them is its shortest possible wall clock, so their binary
# is built first. Then the main budget's long gates, longest first: a gate as wide as these
# has to start while there is room, and the short ones fill what is left at the end. The
# lints go among them, because a lint failure is worth hearing about in the first minutes.
START_FIRST = (
    "preflight", "ladder-bin", "engine-bin", "graphics",
    "film-strict", "retail-compare", "lint-clippy", "lint-clippy-engine-shell-oracles",
    "tests-build", "tests-disc", "lint-wasm32-type-check", "wasm-build", "wasm-freshness", "audio-pcm",
    "played-battle-films", "npc-talks", "motion-films", "battle-end-films",
)

# What `--only` takes besides gate names and groups.
PRESETS = {
    # Is the merged tree sound? Between the pieces of a longer job, not at its end.
    "checkpoint": (
        "repo", "lint-*", "data-*", "byte-sweep", "loosening-base",
        "stills-sample", "smoke-sample-*", "film-cues", "audio-sweep", "npc-idle", "npc-casts",
        "minigame-sound-films", "cue-differential",
        "wasm-build", "wasm-freshness", "site-flows", "cost-ratchet",
    ),
}

PASS, FAIL, WARN, SKIP, BLOCKED, UNRUN = "PASS", "FAIL", "WARN", "SKIP", "BLOCKED", "NOT RUN"
OK_STATUSES = (PASS, WARN, SKIP)


# -- The workflow file --------------------------------------------------------


@dataclasses.dataclass
class Step:
    name: str
    run: str
    env: dict[str, str]


def _indent(line: str) -> int:
    return len(line) - len(line.lstrip(" "))


def _scalar(text: str) -> str:
    text = text.strip()
    if len(text) >= 2 and text[0] == text[-1] and text[0] in "\"'":
        return text[1:-1]
    return re.sub(r"\s+#.*$", "", text)


def workflow_env(text: str) -> dict[str, str]:
    """The top-level `env:` block."""
    out: dict[str, str] = {}
    lines = text.splitlines()
    for i, line in enumerate(lines):
        if line.rstrip() == "env:":
            for sub in lines[i + 1 :]:
                if not sub.strip() or sub.lstrip().startswith("#"):
                    continue
                if _indent(sub) == 0:
                    break
                key, _, value = sub.strip().partition(":")
                out[key] = _scalar(value)
            break
    return out


def workflow_steps(text: str, job: str) -> list[Step]:
    """A job's steps with a `run:`, read by indentation.

    GitHub's own subset of YAML, the shape this one file is written in: `jobs:` at
    column 0, a job at 2, `steps:` at 4, `- ` at 6, a step's keys at 8. Standard
    library only, as every gate here is; `--selftest` holds it against PyYAML where
    that is installed.
    """
    lines = text.splitlines()
    i = lines.index("jobs:") + 1
    while i < len(lines) and lines[i].rstrip() != f"  {job}:":
        i += 1
    if i == len(lines):
        raise SystemExit(f"{WORKFLOW}: no job {job!r}")
    i += 1
    while i < len(lines) and lines[i].rstrip() != "    steps:":
        if lines[i].strip() and _indent(lines[i]) <= 2:
            raise SystemExit(f"{WORKFLOW}: job {job!r} has no steps")
        i += 1
    i += 1
    steps: list[Step] = []
    cur: dict | None = None

    def flush() -> None:
        if cur and cur.get("run") is not None:
            steps.append(Step(cur.get("name") or cur["run"].split("\n")[0], cur["run"], cur.get("env", {})))

    while i < len(lines):
        line = lines[i]
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            i += 1
            continue
        ind = _indent(line)
        if ind <= 4:
            break
        if ind == 6 and stripped.startswith("- "):
            flush()
            cur = {}
            line = " " * 8 + stripped[2:]
            stripped = line.strip()
            ind = 8
        if ind == 8 and cur is not None:
            key, _, value = stripped.partition(":")
            value = value.strip()
            if key == "run" and value[:1] in ("|", ">"):
                i += 1
                body = []
                while i < len(lines) and (not lines[i].strip() or _indent(lines[i]) > 8):
                    body.append(lines[i][10:] if lines[i].strip() else "")
                    i += 1
                cur["run"] = "\n".join(body).strip("\n") + "\n"
                continue
            if key == "run":
                cur["run"] = _scalar(value)
            elif key == "name":
                cur["name"] = _scalar(value)
            elif key == "env":
                env = {}
                i += 1
                while i < len(lines) and (not lines[i].strip() or _indent(lines[i]) > 8):
                    if lines[i].strip() and not lines[i].lstrip().startswith("#"):
                        k, _, v = lines[i].strip().partition(":")
                        env[k] = _scalar(v)
                    i += 1
                cur["env"] = env
                continue
        i += 1
    flush()
    return steps


def slug(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")


# -- Gates --------------------------------------------------------------------


@dataclasses.dataclass
class Gate:
    name: str
    group: str
    # A shell string, run by `bash -e` as Actions runs a step, or a Python function
    # taking the open log and returning an exit code.
    cmd: str | Callable | None
    cwd: Path | None = None
    env: dict[str, str] = dataclasses.field(default_factory=dict)
    unset: tuple[str, ...] = ()
    cpu: int = 1
    # The budget `cpu` is weighed against: MAIN, or LADDER, which also runs niced.
    pool: str = MAIN
    locks: tuple[str, ...] = ()
    # OWN or REAL; None opens no window.
    display: str | None = None
    # Times frames: runs after everything else on the main budget, alone, with the ladder
    # stopped for as long.
    quiet: bool = False
    needs: tuple[str, ...] = ()
    # Waited for like `needs`, but run whatever their verdict: a gate that reads another's
    # output, which a score below its baseline does not take away.
    reads: tuple[str, ...] = ()
    scope: bool = False
    default: bool = True
    timeout: int = 4 * 3600
    # A `[skip]` line in the log means SKIP rather than PASS.
    honest_skip: bool = True
    # log text -> (status override or None, detail for the table)
    read_log: Callable[[str], tuple[str | None, str]] | None = None
    # Answers without running (status, detail), or None to run.
    reuse: Callable[[], tuple[str, str] | None] | None = None
    # Always run again on --resume: the step leaves nothing --resume can rely on.
    always: bool = False
    # A shell line run once the gate is over, however it ended: finished, timed out or
    # stopped with the run. For what outlives the gate's own processes.
    teardown: str | None = None
    # Called with the log path after a successful run.
    after: Callable[[Path], None] | None = None
    # Tests this gate leaves to others in the same run (libtest `--skip` filters).
    omits: tuple[str, ...] = ()


class Plan:
    def __init__(self, a: argparse.Namespace, root: Path):
        self.a = a
        self.root = root
        self.out = a.out
        self.logs = self.out / "logs"
        self.bin = self.out / "bin"
        self.clean = self.out / "clean-tree"
        self.ci_root = self.out / "ci-target" / "legaia-ci-target"
        self.ci_env: dict[str, str] = {}
        self.gates: dict[str, Gate] = {}
        # The gates of this run (`run_all`).
        self.order: list[str] = []

    def add(self, gate: Gate) -> None:
        if gate.name in self.gates:
            raise SystemExit(f"two gates named {gate.name}")
        if isinstance(gate.cmd, str) and FORBIDDEN.search(gate.cmd):
            raise SystemExit(f"refusing {gate.name}: a gate may not bless, propose or push:\n{gate.cmd}")
        self.gates[gate.name] = gate


def git(root: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout


def tree_key(root: Path) -> str:
    """What `--resume` and `tree-unchanged` compare: HEAD plus any local edit."""
    h = hashlib.sha256()
    h.update(git(root, "rev-parse", "HEAD").encode())
    h.update(git(root, "status", "--porcelain").encode())
    h.update(git(root, "diff", "HEAD").encode())
    return h.hexdigest()


def reach_detail(text: str) -> tuple[str | None, str]:
    found = re.findall(r"reaches (\d+/\d+) milestones[^;\n]*?(\d+) reload", text)
    if found:
        return None, f"reaches {found[-1][0]}, {found[-1][1]} reload(s)"
    found = re.findall(r"reaches (\d+/\d+)", text)
    return None, f"reaches {found[-1]}" if found else ""


def libtest_detail(text: str) -> tuple[str | None, str]:
    tally = re.findall(r"^test result: \w+\. (\d+) passed; (\d+) failed", text, re.M)
    if not tally:
        return None, ""
    passed = sum(int(p) for p, _ in tally)
    failed = sum(int(f) for _, f in tally)
    names = re.findall(r"^test (\S+) .*\.\.\. FAILED$", text, re.M)
    shown = ", ".join(sorted(set(names))[:6])
    return None, f"{passed} passed, {failed} failed" + (f": {shown}" if shown else "")


def regressions(text: str) -> tuple[str | None, str]:
    """Retail-compare's own list of what dropped, by label and channel."""
    rows = re.findall(r"^\[regression\] (\S+): ([\d.]+) < baseline ([\d.]+)", text, re.M)
    return None, ", ".join(f"{label} {now}<{base}" for label, now, base in rows)


def tail_detail(pattern: str) -> Callable[[str], tuple[str | None, str]]:
    def read(text: str) -> tuple[str | None, str]:
        found = re.findall(pattern, text, re.M)
        return None, found[-1].strip()[:110] if found else ""

    return read


def build_plan(a: argparse.Namespace, root: Path) -> Plan:
    p = Plan(a, root)
    text = (root / WORKFLOW).read_text()
    top_env = workflow_env(text)

    # Whatever the workflow's env says, the runner's own cache is not this script's.
    top_env.pop("CARGO_TARGET_DIR", None)
    no_data = ("LEGAIA_DISC_BIN", "LEGAIA_SAVES_LIBRARY", "LEGAIA_EXTRACTED_DIR", "LEGAIA_SCUS")

    def step_env(step: Step) -> dict[str, str]:
        # An Actions expression has no value here. The one in use is BASE_SHA, whose
        # step then takes its self-test branch; `loosening-base` below does the rest.
        return {**top_env, **{k: "" if "${{" in v else v for k, v in step.env.items()}}

    # -- repo: the Repo Gates job, on a clean checkout of HEAD ----------------
    p.add(Gate("clean-tree", "repo", lambda log: make_clean_tree(p, log), always=True))
    after_select: list[str] = []
    ratchets: list[Step] = []
    # What the clean tree holds: HEAD's job, not an uncommitted edit to it.
    head_text = subprocess.run(
        ["git", "show", f"HEAD:{WORKFLOW}"], cwd=root, capture_output=True, text=True
    ).stdout or text
    for step in workflow_steps(head_text, "gates"):
        name = "ci-" + slug(step.name)
        compiles = "cargo " in step.run or "check-expansion-packs" in step.run
        p.add(
            Gate(
                name,
                "repo",
                step.run,
                cwd=p.clean,
                env={**step_env(step), "CARGO_TARGET_DIR": str(p.ci_root)},
                unset=no_data,
                needs=("clean-tree", *after_select),
                locks=("cargo-clean",) if compiles else (),
                cpu=a.cargo_jobs if "check-expansion-packs" in step.run else 1,
                honest_skip=False,
                always="select-ci-target-dir" in step.run,
            )
        )
        if "select-ci-target-dir" in step.run:
            after_select = [name]
        if "ratchet" in step.name.lower():
            ratchets.append(step)

    p.add(Gate("site-tracked-not-ignored", "repo", lambda log: tracked_not_ignored(p, log), needs=("clean-tree",)))

    # -- tree: the PR Lint job's own lines, then what needs the data ---------
    p.add(Gate("preflight", "tree", lambda log: preflight(p, log), always=True))
    test_step = None
    for step in workflow_steps(text, "pr-lint"):
        if "select-ci-target-dir" in step.run:
            continue
        if step.run.startswith("cargo test"):
            test_step = step
            continue
        is_wasm = "wasm" in step.run
        p.add(
            Gate(
                "lint-" + slug(step.name),
                "tree",
                step.run,
                env=step_env(step),
                cpu=a.cargo_jobs if "cargo fmt" not in step.run else 1,
                locks=("cargo-wasm",) if is_wasm else ("cargo-dev",) if "cargo fmt" not in step.run else (),
                scope="cargo fmt" not in step.run,
            )
        )
    # The byte-accounting ratchet reads a sweep nothing else produces.
    p.add(
        Gate(
            "byte-sweep",
            "tree",
            f"cargo build -p legaia-asset --profile {PROFILE} --bin asset\n"
            f"python3 scripts/asset-investigation/byte-account-sweep.py --asset target/{PROFILE}/asset --jobs {a.jobs}\n",
            cpu=a.jobs,
            locks=("cargo-rt",),
            scope=True,
            needs=("preflight",),
        )
    )
    for step in ratchets:
        byte = "byte-account" in step.run
        p.add(
            Gate(
                "data-" + slug(step.name),
                "tree",
                step.run,
                env=step_env(step),
                needs=("preflight", "byte-sweep") if byte else ("preflight",),
            )
        )
    p.add(
        Gate(
            "loosening-base",
            "tree",
            f"python3 scripts/ci/check-baseline-loosening.py --base {a.base}",
        )
    )
    p.add(
        Gate(
            "revert-scan",
            "tree",
            f"python3 scripts/ci/revert-scan.py --base {a.base}",
            read_log=lambda t: (
                (WARN, f"{t.count(chr(10) + '    ')} line runs to read")
                if "revert-scan: nothing" not in t
                else (None, "")
            ),
        )
    )

    # -- what the rest shares: one build of each binary ----------------------
    build = (
        # pcsxr-state beside it: the film gate's runner reads each state's RAM with it.
        f"cargo build -p legaia-engine-shell -p psx-pcsx-redux --profile {PROFILE} "
        "--features legaia-engine-shell/oracles --bin legaia-engine --bin pcsxr-state\n"
        f'mkdir -p "{p.bin}"\ncp -f target/{PROFILE}/legaia-engine "{p.bin}/legaia-engine"\n'
    )
    p.add(
        Gate(
            "engine-bin",
            "build",
            build,
            cpu=a.cargo_jobs,
            locks=("cargo-rt",),
            scope=True,
            needs=("preflight",),
            always=True,
        )
    )
    p.add(
        Gate(
            "graphics",
            "build",
            # A cold pipeline cache is a minute of shader compiling, once; the hundreds of
            # processes below would each do the part they draw with.
            f'"{p.bin}/legaia-engine" prepare-graphics',
            cpu=2,
            needs=("engine-bin",),
            read_log=tail_detail(r"^prepared \d+ pipelines$"),
            always=True,
        )
    )
    p.add(
        Gate(
            "ladder-bin",
            "build",
            build_ladder_cmd(p),
            cpu=a.cargo_jobs,
            locks=("cargo-rt",),
            scope=True,
            needs=("preflight",),
            always=True,
        )
    )

    # -- tests ---------------------------------------------------------------
    disc_log = p.out / "disc-test.log"
    p.add(
        Gate(
            "tests-build",
            "tests",
            f"cargo test --workspace --profile {PROFILE} --no-fail-fast --no-run",
            cpu=a.cargo_jobs,
            locks=("cargo-rt",),
            scope=True,
            needs=("preflight",),
            always=True,
        )
    )
    disc_step = [s for s in workflow_steps(text, "disc-test") if "run-disc-tests" in s.run]
    if len(disc_step) != 1:
        raise SystemExit(f"{WORKFLOW}: disc-test job should have one run-disc-tests step")
    p.add(
        Gate(
            "tests-disc",
            "tests",
            disc_step[0].run,
            env={
                "LEGAIA_DISC_TEST_LOG": str(disc_log),
                "RUST_TEST_THREADS": str(a.jobs),
                # Over all the programs it runs side by side. Twice as many save three
                # minutes of its own, but a gate that wide waits half the run for room.
                "LEGAIA_DISC_TEST_JOBS": str(a.jobs),
                # The retail comparison is one test, so its states need threads of their own.
                "LEGAIA_RC_JOBS": str(max(1, a.jobs // 2)),
            },
            cpu=a.jobs,
            locks=("cargo-rt",),
            # Some of the suite opens a window.
            display=OWN,
            scope=True,
            needs=("tests-build",),
            read_log=lambda _: libtest_detail(disc_log.read_text(errors="replace")) if disc_log.exists() else (None, ""),
        )
    )
    if test_step is not None:
        p.add(
            Gate(
                "tests-no-disc",
                "tests",
                test_step.run,
                cwd=p.clean,
                env={"CARGO_TARGET_DIR": str(p.ci_root)},
                unset=no_data,
                cpu=a.cargo_jobs,
                scope=True,
                default=False,
                needs=tuple(after_select) or ("clean-tree",),
                read_log=libtest_detail,
                honest_skip=False,
            )
        )

    # -- ladder --------------------------------------------------------------
    ladder = p.bin / "ladder"
    shell_dir = root / "crates" / "engine-shell"
    # Part C's module has a second, short test, so it takes a second thread for it.
    for name, args, threads in (
        ("ladder-b", f"{LADDER_TESTS} --skip {LADDER_TESTS}continuous::", 1),
        ("ladder-c", f"{LADDER_TESTS}continuous::", 2),
    ):
        p.add(
            Gate(
                name,
                "ladder",
                f'"{ladder}" {args} --nocapture --test-threads {threads}',
                cwd=shell_dir,
                pool=LADDER,
                needs=("ladder-bin",),
                scope=True,
                read_log=reach_detail,
            )
        )
    try:
        seeds = tomllib.loads((root / SPINE_BASELINE).read_text()).get("continuous_seeds", {})
    except (OSError, tomllib.TOMLDecodeError) as e:
        raise SystemExit(f"{SPINE_BASELINE}: {e}")
    for key in seeds:
        n = key.removeprefix("seed_")
        p.add(
            Gate(
                f"ladder-seed-{n}",
                "ladder",
                f'"{ladder}" full_game_ladder::continuous::part_c_continuous_run --exact --nocapture --test-threads 1',
                cwd=shell_dir,
                env={"LEGAIA_FGL_RNG_SEED": n},
                pool=LADDER,
                needs=("ladder-bin",),
                scope=True,
                read_log=reach_detail,
            )
        )

    # -- retail --------------------------------------------------------------
    engine_env = {"LEGAIA_ENGINE_BIN": str(p.bin / "legaia-engine")}
    drop = lambda name: p.out / "reports" / name  # noqa: E731
    # The smoke tier's frames are drawn by the accuracy run's own children, so its two
    # gates only read them. `stills-sample` is the same three over every sixteenth state.
    for stills, smoke, states, default in (
        ("retail-compare", "smoke", "--all", True),
        ("stills-sample", "smoke-sample", "--sample 16", False),
    ):
        p.add(
            Gate(
                stills,
                "retail",
                f"python3 scripts/ci/retail-compare.py {states} --images --check --looks --no-build "
                f"--jobs {image_jobs(a.jobs)} --out \"{drop(stills)}\"",
                env=engine_env,
                cpu=a.jobs,
                display=OWN,
                scope=True,
                needs=("engine-bin", "graphics"),
                read_log=regressions,
                default=default,
            )
        )
        for mode in ("clean", "enhanced"):
            p.add(
                Gate(
                    f"{smoke}-{mode}",
                    "retail",
                    f"python3 scripts/ci/retail-compare.py --all --smoke {mode} --drawn --no-build "
                    f"--smoke-reference \"{drop(stills)}\"",
                    env=engine_env,
                    # The check refuses a run that did not finish or that another engine drew.
                    reads=(stills,),
                    needs=("engine-bin",),
                    read_log=tail_detail(r"^smoke tier .* holds"),
                    default=default,
                )
            )
    # A look has to be the picture a process in that mode draws. A sample of them is drawn
    # that way and compared file by file. The folder outlives a run, and the comparison takes
    # every picture in it: an earlier run's go first, or a state the sample has since left
    # would be judged on another engine's picture.
    looks_out = drop("looks-agree")
    p.add(
        Gate(
            "looks-agree",
            "retail",
            "\n".join(
                f"mkdir -p \"{looks_out}/{mode}\"\n"
                f"find \"{looks_out}/{mode}\" -maxdepth 1 -name '*.png' -delete\n"
                f"python3 scripts/ci/retail-compare.py --sample 40 --smoke {mode} --no-build --jobs {image_jobs(a.jobs)} "
                f"--smoke-reference \"{drop('retail-compare')}\" --out \"{looks_out}/{mode}\"\n"
                f"python3 scripts/ci/retail-compare.py --same-pictures \"{looks_out}/{mode}\" \"{drop('retail-compare')}/{mode}\""
                for mode in ("clean", "enhanced")
            ),
            env=engine_env,
            cpu=a.jobs,
            display=OWN,
            scope=True,
            reads=("retail-compare",),
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[same-pictures\].*$"),
        )
    )
    p.add(
        Gate(
            "audio-sweep",
            "retail",
            f"python3 scripts/ci/audio-sweep.py --check --no-build --jobs {a.jobs} "
            f"--out \"{drop('audio-sweep')}/report.json\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            needs=("engine-bin",),
        )
    )
    p.add(
        Gate(
            "cue-differential",
            "retail",
            # Retail's own drainer and sequencer run beside the port's: every cue of
            # every scene and formation, then every track's score.
            f"python3 scripts/ci/cue-differential.py --check --no-build --jobs {a.jobs}",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            needs=("engine-bin",),
        )
    )
    p.add(
        Gate(
            "audio-pcm",
            "retail",
            audio_pcm_cmd(p),
            env=engine_env,
            cpu=a.jobs,
            display=OWN,
            needs=("engine-bin", "graphics"),
            scope=True,
            read_log=tail_detail(r"^\[(?:skip|no baseline)\].*$"),
        )
    )
    p.add(
        Gate(
            "film-cues",
            "retail",
            f"python3 scripts/ci/film-cues.py --jobs {film_jobs(a.jobs)} --gate scripts/ci/film-sets/gate.txt --out \"{drop('film-cues')}\"",
            # The runner takes the engine from this variable and opens a window per film.
            env={"LEGAIA_CAST_SEQ_EXE": str(p.bin / "legaia-engine")},
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:film-cues|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "film-strict",
            "retail",
            f"python3 scripts/ci/film-strict.py --gate --jobs {a.jobs} --out \"{drop('film-strict')}\"",
            env={"LEGAIA_CAST_SEQ_EXE": str(p.bin / "legaia-engine")},
            cpu=a.jobs,
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^(?:\[film-strict\]|\[skip\]|  \[fall\]).*$"),
        )
    )
    p.add(
        Gate(
            "pixel-reasons",
            "retail",
            f"python3 scripts/ci/pixel-reasons.py --check --run \"{drop('retail-compare')}\" "
            + " ".join(f"--films \"{drop('film-strict')}/{s}\"" for s in ("seru", "enemy", "arts", "strike", "item", "reaction")),
            # Reads the two runs' reports and pictures: nothing is drawn again.
            reads=("retail-compare", "film-strict"),
            read_log=tail_detail(r"^(?:\[reasons\]|\[skip\]|  \[(?:fall|resolved)\]).*$"),
        )
    )
    p.add(
        Gate(
            "walk-film-rand",
            "retail",
            f"python3 scripts/ci/walk-film-rand.py --check --no-build --jobs {a.jobs} --out \"{drop('walk-film-rand')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:walk-film-rand|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "npc-talks",
            "retail",
            f"python3 scripts/ci/npc-talks.py --check --jobs {a.jobs} --out \"{drop('npc-talks')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:npc-talks|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "npc-idle",
            "retail",
            f"python3 scripts/ci/npc-idle.py --check --jobs {a.jobs} --out \"{drop('npc-idle')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:npc-idle|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "npc-casts",
            "retail",
            f"python3 scripts/ci/npc-casts.py --check --jobs {a.jobs} --out \"{drop('npc-casts')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:npc-casts|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "npc-blocks",
            "retail",
            f"python3 scripts/ci/npc-blocks.py --check --jobs {a.jobs} --out \"{drop('npc-blocks')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:npc-blocks|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "battle-end-films",
            "retail",
            f"python3 scripts/ci/battle-end-films.py --engine-jobs {film_jobs(a.jobs)} --gate --out \"{drop('battle-end-films')}\"",
            # The runner takes the engine from this variable and opens a window per film.
            env={"LEGAIA_CAST_SEQ_EXE": str(p.bin / "legaia-engine")},
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:battle-end-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "field-sound-films",
            "retail",
            f"python3 scripts/ci/field-sound-films.py --check --no-build --jobs {a.jobs} --out \"{drop('field-sound-films')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:field-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "door-sound-films",
            "retail",
            "python3 scripts/ci/field-sound-films.py --set scripts/ci/film-sets/door-sound.txt "
            "--cache captures/film-retail/door-sound --baseline scripts/ci/door-sound-baseline.json "
            f"--check --no-build --jobs {a.jobs} --out \"{drop('door-sound-films')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:door-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "cutscene-sound-films",
            "retail",
            "python3 scripts/ci/field-sound-films.py --set scripts/ci/film-sets/cutscene-sound.txt "
            "--cache captures/film-retail/cutscene --baseline scripts/ci/cutscene-sound-baseline.json "
            # On the frame lengths the port plays at, which is what a player hears.
            f"--play-cost --check --no-build --jobs {a.jobs} --out \"{drop('cutscene-sound-films')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:cutscene-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "motion-films",
            "retail",
            f"python3 scripts/ci/motion-films.py --jobs {film_jobs(a.jobs)} --check --no-build --out \"{drop('motion-films')}\"",
            env=engine_env,
            # The play window draws each film.
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:motion-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "entrance-films",
            "retail",
            f"python3 scripts/ci/motion-films.py --jobs {film_jobs(a.jobs)} --set scripts/ci/film-sets/entrances.txt "
            "--baseline scripts/ci/entrance-films-baseline.json --retail captures/film-retail/uncompared "
            f"--check --no-build --out \"{drop('entrance-films')}\"",
            env=engine_env,
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:motion-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "title-films",
            "retail",
            f"python3 scripts/ci/motion-films.py --jobs {film_jobs(a.jobs)} --set scripts/ci/film-sets/title.txt "
            "--baseline scripts/ci/title-films-baseline.json --retail captures/film-retail/situations "
            f"--check --no-build --out \"{drop('title-films')}\"",
            env=engine_env,
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:motion-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "field-situation-films",
            "retail",
            f"python3 scripts/ci/motion-films.py --jobs {film_jobs(a.jobs)} --set scripts/ci/film-sets/field-situations.txt "
            "--baseline scripts/ci/field-situations-baseline.json --retail captures/film-retail/field-situations "
            f"--check --no-build --out \"{drop('field-situation-films')}\"",
            env=engine_env,
            cpu=film_jobs(a.jobs),
            display=OWN,
            scope=True,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:motion-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "played-sound-films",
            "retail",
            "python3 scripts/ci/played-sound-films.py --set scripts/ci/film-sets/played-sound.txt "
            "--baseline scripts/ci/played-sound-baseline.json "
            f"--check --no-build --jobs {a.jobs} --out \"{drop('played-sound')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:played-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "played-battle-films",
            "retail",
            "python3 scripts/ci/played-sound-films.py --set scripts/ci/film-sets/played-battle.txt "
            "--baseline scripts/ci/played-battle-baseline.json "
            f"--check --no-build --jobs {a.jobs} --out \"{drop('played-battle')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:played-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "minigame-sound-films",
            "retail",
            f"python3 scripts/ci/minigame-sound-films.py --check --no-build --out \"{drop('minigame-sound-films')}\"",
            env=engine_env,
            cpu=1,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:minigame-sound-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "cutscene-films",
            "retail",
            f"python3 scripts/ci/cutscene-films.py --check --no-build --jobs {a.jobs} --out \"{drop('cutscene-films')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:cutscene-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "cutscene-story-films",
            "retail",
            "python3 scripts/ci/cutscene-films.py --set scripts/ci/film-sets/cutscene-story.txt "
            "--cache captures/film-retail/cutscene-story --baseline scripts/ci/cutscene-story-baseline.json "
            f"--check --no-build --jobs {a.jobs} --out \"{drop('cutscene-story-films')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            display=OWN,
            needs=("engine-bin", "graphics"),
            read_log=tail_detail(r"^\[(?:cutscene-films|skip)\].*$"),
        )
    )
    p.add(
        Gate(
            "capture-coverage",
            "retail",
            f"python3 scripts/ci/capture-coverage.py --no-build --summary --jobs {a.jobs} --out \"{drop('capture-coverage')}\"",
            env=engine_env,
            cpu=a.jobs,
            scope=True,
            needs=("engine-bin",),
        )
    )

    # -- wasm ----------------------------------------------------------------
    p.add(
        Gate(
            "wasm-build",
            "wasm",
            "scripts/ci/build-wasm.sh",
            cpu=a.cargo_jobs,
            locks=("cargo-wasm",),
            scope=True,
            reuse=lambda: wasm_fresh(root),
        )
    )
    p.add(
        Gate(
            "wasm-freshness",
            "wasm",
            # The pages are generated by the bundle's build: a reused bundle leaves the last ones standing.
            "python3 site/_gen.py > /dev/null && python3 scripts/ci/check-wasm-freshness.py --strict",
            needs=("wasm-build",),
            read_log=lambda _: (None, bundle_size(root)),
        )
    )
    p.add(
        Gate(
            "play-disc",
            "wasm",
            "node scripts/ci/play-disc-check.mjs --disc",
            cpu=1,
        )
    )
    p.add(Gate("play-loading", "wasm", "node scripts/ci/play-loading-check.mjs", cpu=1))
    p.add(
        Gate(
            "pages",
            "wasm",
            f'node scripts/ci/check-pages.mjs --out "{drop("pages")}"',
            needs=("wasm-freshness",),
            display=REAL,
            locks=("browser",),
            quiet=True,
            cpu=2,
            scope=True,
            read_log=tail_detail(r"^\[check-pages\] .*$"),
        )
    )
    p.add(
        Gate(
            "quality-ladder",
            "wasm",
            "node scripts/ci/quality-ladder-web.mjs",
            needs=("wasm-freshness",),
            display=REAL,
            locks=("browser",),
            cpu=2,
            scope=True,
            read_log=tail_detail(r"^quality ladder: .*$"),
        )
    )
    p.add(
        Gate(
            "pack-modes",
            "wasm",
            "node scripts/ci/pack-modes-web.mjs",
            needs=("wasm-freshness",),
            display=REAL,
            locks=("browser",),
            cpu=3,
            scope=True,
            read_log=tail_detail(r"^pack modes: .*$"),
        )
    )
    p.add(
        Gate(
            "site-flows",
            "wasm",
            "node scripts/ci/site-flows-web.mjs",
            needs=("wasm-freshness",),
            display=REAL,
            locks=("browser",),
            cpu=3,
            scope=True,
            read_log=tail_detail(r"^site flows: .*$"),
        )
    )
    p.add(
        Gate(
            "workbench-work",
            "wasm",
            "node scripts/ci/workbench-work-web.mjs",
            needs=("wasm-freshness",),
            display=REAL,
            locks=("browser",),
            cpu=3,
            scope=True,
            read_log=tail_detail(r"^(ok|FAIL) .*$"),
        )
    )
    p.add(
        Gate(
            "cost-ratchet",
            "wasm",
            "python3 scripts/ci/cost-ratchet.py --check",
            needs=("wasm-freshness",),
            # Its native half builds a bench-alloc engine and drives the window.
            display=REAL,
            locks=("browser", "cargo-rt"),
            quiet=True,
            cpu=a.cargo_jobs,
            scope=True,
            read_log=tail_detail(r"^\[cost-ratchet\] .*$"),
        )
    )

    # -- android ---------------------------------------------------------------
    # The job's own build and test lines; the device is this run's, so the boot and the
    # teardown are here, and a failed boot keeps its logs in `<out>/android/legaia-cf-logs`.
    e2e = {s.name: s for s in workflow_steps(text, "android-e2e")}
    try:
        apk, nodisc = e2e["Build the test APK"], e2e["End-to-end (no disc)"]
    except KeyError as e:
        raise SystemExit(f"{WORKFLOW}: the android-e2e job has no step {e}")
    # Said in both, since either can be named alone. A skip is not a pass, and `report` lists it.
    ready = (
        "why=$(scripts/android/device-test-ready.sh) || "
        '{ echo "[skip] Android device test NOT RUN: $why"; exit 0; }\n'
    )
    android_env = {
        "RUNNER_TEMP": str(p.out / "android"),
        "ANDROID_HOME": os.environ.get("ANDROID_HOME") or str(Path.home() / ".cache/legaia-android/sdk"),
    }
    device = f'"legaia-gate-cf-{os.getpid()}" "{p.out / "android" / "legaia-cf"}"'
    p.add(
        Gate(
            "android-apk",
            "android",
            ready + apk.run,
            env={**step_env(apk), **android_env},
            unset=no_data,
            cpu=a.cargo_jobs,
            # Build scripts and macros go to the host's target directory.
            locks=("cargo-rt",),
            scope=True,
            always=True,
        )
    )
    p.add(
        Gate(
            "android-e2e",
            "android",
            f"{ready}mkdir -p \"$RUNNER_TEMP\"\nscripts/android/cuttlefish/cuttlefish.sh up {device}\n{nodisc.run}",
            env={**step_env(nodisc), **android_env},
            unset=no_data,
            # The device draws in software on six virtual cores, busy about half the time.
            cpu=3,
            needs=("android-apk",),
            timeout=30 * 60,
            teardown=f"scripts/android/cuttlefish/cuttlefish.sh down {device}",
            read_log=tail_detail(r"^(?:\[skip\].*|\d+/\d+ checks passed)$"),
        )
    )

    # -- last: the run moved nothing tracked ----------------------------------
    p.add(Gate("tree-unchanged", "tree", None, always=True))
    return p


def make_clean_tree(p: Plan, log) -> int:
    remove_clean_tree(p)
    p.clean.parent.mkdir(parents=True, exist_ok=True)
    return subprocess.run(
        ["git", "worktree", "add", "--detach", "--force", str(p.clean), "HEAD"],
        cwd=p.root,
        stdout=log,
        stderr=subprocess.STDOUT,
    ).returncode


def remove_clean_tree(p: Plan) -> None:
    subprocess.run(
        ["git", "worktree", "remove", "--force", str(p.clean)],
        cwd=p.root,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    if p.clean.exists():
        shutil.rmtree(p.clean, ignore_errors=True)
    subprocess.run(["git", "worktree", "prune"], cwd=p.root, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def tracked_not_ignored(p: Plan, log) -> int:
    """A tracked site file a .gitignore rule covers would vanish on the next `git add`."""
    tracked = subprocess.run(["git", "ls-files", "site"], cwd=p.clean, capture_output=True, text=True, check=True).stdout
    r = subprocess.run(
        ["git", "check-ignore", "--no-index", "--stdin"], cwd=p.clean, input=tracked, capture_output=True, text=True
    )
    # check-ignore exits 1 for "nothing matched", which is the pass; 128 is an error.
    if r.returncode not in (0, 1):
        log.write(f"git check-ignore exited {r.returncode}: {r.stderr}\n".encode())
        return r.returncode
    if r.stdout.strip():
        log.write(f"tracked under site/ but ignored:\n{r.stdout}".encode())
        return 1
    log.write(f"{len(tracked.splitlines())} tracked site files, none ignored\n".encode())
    return 0


def preflight(p: Plan, log) -> int:
    """A missing input makes these gates skip and pass, so it is a failure here."""
    bad = [f"{rel}: missing under {p.root}" for rel in DATA_PATHS if not (p.root / rel).exists()]
    disc = os.environ.get("LEGAIA_DISC_BIN")
    if not disc or not Path(disc).is_file():
        bad.append(f"LEGAIA_DISC_BIN: {disc!r} is not a file")
    kinds = {g.display for n, g in p.gates.items() if n in p.order}
    if OWN in kinds:
        if shutil.which("Xvfb"):
            log.write(f"pictures and films: an Xvfb of its own for each gate, {XVFB_SCREEN}\n".encode())
        else:
            bad.append("Xvfb is not installed: the gates that draw have no display")
    if REAL in kinds:
        real = real_display()
        if real:
            log.write(f"browser steps: the display {real}\n".encode())
        else:
            bad.append("no real display for the browser steps: DISPLAY is unset or an Xvfb, and :0 does not answer")
    for line in bad:
        log.write((line + "\n").encode())
    if bad:
        log.write(b"A worktree links the gitignored data from the main checkout: ln -s <main>/extracted extracted, and\n")
        log.write(b"likewise saves, captures and ghidra/scripts/funcs.\n")
    return 1 if bad else 0


def x_server(display: str) -> str | None:
    """The program behind a local display (`Xorg`, `Xvfb`, ..), None with no server there."""
    number = display.partition(":")[2].partition(".")[0]
    try:
        pid = int(Path(f"/tmp/.X{number}-lock").read_text())
        return Path(f"/proc/{pid}/comm").read_text().strip()
    except (OSError, ValueError):
        return None


def real_display() -> str | None:
    """The machine's own display: DISPLAY, unless this run was started under an Xvfb."""
    for d in (os.environ.get("DISPLAY"), ":0"):
        if d and x_server(d) not in (None, "Xvfb"):
            return d
    return None


def start_xvfb() -> tuple[subprocess.Popen, str]:
    """An X server on a number it picks, and the display it serves."""
    r, w = os.pipe()
    proc = subprocess.Popen(
        ["Xvfb", "-displayfd", str(w), "-screen", "0", XVFB_SCREEN, "-nolisten", "tcp", "-noreset"],
        pass_fds=(w,), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    os.close(w)
    with os.fdopen(r) as said:
        number = said.readline().strip()  # empty when the server died
    if not number:
        proc.wait()
        raise OSError(f"Xvfb exited {proc.returncode} before it had a display")
    return proc, f":{number}"


def build_ladder_cmd(p: Plan) -> str:
    """Build the engine-shell test binary once, so the seeds skip cargo's lock. A
    copy, since a later cargo build relinks the original under a running seed."""
    return f"""\
mkdir -p "{p.bin}"
cargo test -p legaia-engine-shell --profile {PROFILE} --test integration --no-run \\
    --message-format=json-render-diagnostics > "{p.bin}/ladder-build.json"
exe=$(python3 -c '
import json, sys
for line in open(sys.argv[1]):
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get("executable") and m.get("target", {{}}).get("name") == "integration":
        print(m["executable"])
' "{p.bin}/ladder-build.json")
test -n "$exe"
cp -f "$exe" "{p.bin}/ladder.tmp"
mv -f "{p.bin}/ladder.tmp" "{p.bin}/ladder"
echo "$exe -> {p.bin}/ladder"
"""


def audio_pcm_cmd(p: Plan) -> str:
    """`captures/` is shared between checkouts, so the scorer reads the retail
    recordings (and a cast state's frame steps, `<label>.steps`, without which
    its `cast_steps` rows are a skip, not a pass) where they are and writes
    nothing beside them: its engine renders, logs and score JSONs go to `--work`,
    this run's report folder."""
    work = p.out / "reports" / "audio-pcm"
    return f"""\
rm -rf "{work}"
mkdir -p "{work}"
python3 scripts/ci/audio-pcm.py --check --no-build --jobs {p.a.jobs} --out captures/audio-pcm --work "{work}"
"""


def wasm_fresh(root: Path) -> tuple[str, str] | None:
    """The stamp is content-addressed: a bundle it vouches for is this tree's build."""
    r = subprocess.run(
        ["python3", "scripts/ci/check-wasm-freshness.py", "--strict"], cwd=root, capture_output=True, text=True
    )
    return (PASS, "bundle already built from this tree") if r.returncode == 0 else None


def bundle_size(root: Path) -> str:
    import gzip

    parts = []
    for key, f in (
        ("play", root / "site" / "wasm" / "play" / "legaia_web_play_bundle_bg.wasm"),
        ("tool", root / "site" / "wasm" / "legaia_web_viewer_bg.wasm"),
    ):
        if f.exists():
            raw = f.read_bytes()
            parts.append(f"{key} {len(raw)} bytes, {len(gzip.compress(raw, 6))} gzip")
    return "; ".join(parts)


# -- Running ------------------------------------------------------------------


def wrap(p: Plan, argv: list[str], scope: bool) -> list[str]:
    if scope and p.a.memory_max != "off" and shutil.which("systemd-run"):
        return ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={p.a.memory_max}", *argv]
    return argv


def gate_env(p: Plan, g: Gate) -> dict[str, str]:
    env = dict(os.environ)
    # The drivers read `target/<profile>/`: another target dir would have them run
    # an older binary with a straight face.
    env.pop("CARGO_TARGET_DIR", None)
    env["CARGO_BUILD_JOBS"] = str(p.a.cargo_jobs)
    # What .cargo/config.toml sets for what cargo spawns; the binaries here are run by hand.
    env.setdefault("GLIBC_TUNABLES", "glibc.malloc.hugetlb=1")
    for k in g.unset:
        env.pop(k, None)
    if g.cwd == p.clean:
        env.update(p.ci_env)
    env.update(g.env)
    if g.display == REAL and (real := real_display()):
        if real != env.get("DISPLAY"):
            env.pop("XAUTHORITY", None)  # the virtual display's
        env["DISPLAY"] = real
    # The selector takes the cache root and names the subdirectory; a resumed
    # run's saved choice must not be handed back to it as the root.
    if g.cwd == p.clean and "CARGO_TARGET_DIR" in p.ci_env and "select-ci-target-dir" not in g.cmd:
        env["CARGO_TARGET_DIR"] = p.ci_env["CARGO_TARGET_DIR"]
    return env


class Running:
    def __init__(self, gate: Gate, proc, log, log_path: Path, gh_env: Path, started: float, xvfb=None, teardown=None):
        self.gate, self.proc, self.log, self.log_path, self.gh_env, self.started, self.xvfb = (
            gate, proc, log, log_path, gh_env, started, xvfb,
        )
        # The line, its directory and its environment; None once it has run.
        self.teardown = teardown

    def signal(self, *signals: int) -> None:
        for s in signals:
            try:
                os.killpg(self.proc.pid, s)
            except ProcessLookupError:
                pass

    def close(self) -> None:
        """What the gate leaves behind: its display, and what its `teardown` takes down."""
        if self.xvfb:
            self.xvfb.terminate()
            self.xvfb.wait()
            self.xvfb = None
        if self.teardown:
            line, self.teardown = self.teardown, None
            with open(self.log_path, "ab") as log:
                subprocess.run(["bash", "-c", line[0]], cwd=line[1], env=line[2], stdout=log,
                               stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)


def start(p: Plan, g: Gate) -> Running:
    log_path = p.logs / f"{g.name}.log"
    log = open(log_path, "wb")
    gh_env = p.logs / f"{g.name}.github_env"
    gh_env.write_text("")
    env = gate_env(p, g)
    env["GITHUB_ENV"] = str(gh_env)
    env["GITHUB_STEP_SUMMARY"] = str(p.logs / f"{g.name}.summary")
    cwd = g.cwd or p.root
    script = p.logs / f"{g.name}.sh"
    script.write_text(g.cmd)
    nice = ["nice", "-n", "10"] if g.pool == LADDER else []
    argv = wrap(p, [*nice, "bash", "-e", str(script)], g.scope)
    log.write(f"$ (cd {cwd}) {g.cmd}\n".encode())
    xvfb = None
    if g.display == OWN:
        try:
            xvfb, env["DISPLAY"] = start_xvfb()
            env.pop("XAUTHORITY", None)
            log.write(f"[full-gate] display {env['DISPLAY']}, an Xvfb for this gate\n".encode())
        except OSError as e:
            # The gate then says itself that it has no display.
            env.pop("DISPLAY", None)
            log.write(f"[full-gate] no display: {e}\n".encode())
    log.flush()
    proc = subprocess.Popen(
        argv, cwd=cwd, env=env, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True
    )
    return Running(g, proc, log, log_path, gh_env, time.time(), xvfb, (g.teardown, cwd, env) if g.teardown else None)


def finish(p: Plan, g: Gate, code: int, log_path: Path, wall: float, gh_env: Path | None) -> dict:
    if gh_env and gh_env.exists():
        for line in gh_env.read_text().splitlines():
            k, _, v = line.partition("=")
            if k:
                p.ci_env[k] = v
    text = log_path.read_text(errors="replace")
    status = PASS if code == 0 else FAIL
    detail = ""
    if code == 0 and g.honest_skip and SKIP_LINE.search(text):
        status = SKIP
        m = SKIP_LINE.search(text)
        detail = text[m.start() : text.find("\n", m.start())].strip()[:110]
    if g.read_log:
        try:
            over, d = g.read_log(text)
        except OSError as e:
            over, d = None, f"read_log: {e}"
        detail = d or detail
        if over and status == PASS:
            status = over
    if code != 0 and not detail:
        lines = [x for x in ANSI.sub("", text).splitlines()[1:] if x.strip()]
        said = [x for x in lines if FAILURE_LINE.search(x)]
        pick = said[-1] if said else lines[-1] if lines else ""
        detail = f"exit {code}: {pick.strip()[:110]}"
    return {"status": status, "code": code, "wall": round(wall, 1), "detail": detail, "log": str(log_path)}


def select(p: Plan) -> tuple[list[str], set[str]]:
    """The gates to run, in plan order; `--only` pulls in what they need."""
    a = p.a

    def hits(patterns: list[str]) -> set[str]:
        out: set[str] = set()
        for pat in [q for pat in patterns for q in PRESETS.get(pat, (pat,))]:
            found = {
                n for n, g in p.gates.items() if fnmatch.fnmatchcase(n, pat) or g.group == pat
            }
            if not found:
                raise SystemExit(f"no gate or group matches {pat!r}; --list shows them")
            out |= found
        return out

    chosen = hits(a.only) if a.only else {n for n, g in p.gates.items() if g.default}
    skipped = hits(a.skip) if a.skip else set()
    if a.ladder_round:
        runs, _ = ladder_round(p, a.ladder_round)
        chosen = {n for n in chosen if p.gates[n].pool != LADDER} | set(runs)
    chosen -= skipped
    queue = list(chosen)
    while queue:
        g = p.gates[queue.pop()]
        for need in (*g.needs, *g.reads):
            if need not in chosen and need not in skipped:
                chosen.add(need)
                queue.append(need)
    if "tree-unchanged" in p.gates and "tree-unchanged" not in skipped:
        chosen.add("tree-unchanged")
    split_ladder(p, chosen)
    return [n for n in p.gates if n in chosen], skipped


def ladder_round(p: Plan, n: int) -> tuple[list[str], list[str]]:
    """The playthroughs of round `n`, and the rest: every fourth in plan order, the two fixed
    routes first, so any four rounds in a row run each once. A round past the fourth starts over."""
    runs = [name for name, g in p.gates.items() if g.pool == LADDER]
    mine = runs[(n - 1) % LADDER_ROUNDS :: LADDER_ROUNDS]
    return mine, [name for name in runs if name not in mine]


def split_ladder(p: Plan, chosen: set[str]) -> None:
    """Take the ladder out of the suite where its own gates run it.

    Cargo runs a workspace's test binaries one at a time, so inside `tests-disc` the
    ladder's one long test holds everything after it. With either ladder gate not
    chosen the suite keeps the whole module, so no selection loses a test. A
    `--ladder-round` asks for a part of the playthroughs, and `report` names the rest.
    """
    if "tests-disc" in chosen and (p.a.ladder_round or {"ladder-b", "ladder-c"} <= chosen):
        g = p.gates["tests-disc"]
        g.omits = (LADDER_TESTS,)
        g.env["LEGAIA_DISC_TEST_SKIP"] = " ".join(g.omits)


def start_order(order: list[str]) -> list[str]:
    """`order` as the scheduler offers it: START_FIRST, the rest, then the seeds and
    `ladder-b`. That one is a fraction of a seed's length, so it fills the last gap."""
    late = lambda n: n.startswith("ladder-seed-") or n == "ladder-b"  # noqa: E731
    first = [n for n in START_FIRST if n in order]
    rest = [n for n in order if n not in first and not late(n)]
    return first + rest + sorted((n for n in order if late(n)), key=lambda n: n == "ladder-b")


def default_budgets(cores: int | None) -> dict[str, int]:
    """A gate as wide as `--jobs` keeps little more than half of that busy, so three go
    side by side on 20 cores; the ladder, at nice 10, has what they leave."""
    n = cores or 1
    return {MAIN: max(1, n * 9 // 10), LADDER: max(1, n * 4 // 5)}


def film_jobs(jobs: int) -> int:
    """How many films of a small set go at once. Few: these sets run beside the strict films,
    and all of them share the graphics card's memory."""
    return max(1, min(3, jobs))


def image_jobs(jobs: int) -> int:
    """Retail-compare's `--jobs` for a gate weighing `jobs`: an image child spends
    about half its life waiting on the Vulkan driver, not on a core."""
    return jobs * 5 // 3


def children_cpu() -> float:
    """User + system seconds of every child reaped so far, descendants included."""
    use = resource.getrusage(resource.RUSAGE_CHILDREN)
    return use.ru_utime + use.ru_stime


def run_all(p: Plan, order: list[str], skipped: set[str], prior: dict) -> dict:
    a = p.a
    p.order = order
    results: dict[str, dict] = {}
    pending = start_order(order)
    running: list[Running] = []
    held: set[str] = set()
    limit = {MAIN: a.max_cpu, LADDER: a.ladder_cpu}
    cpu = {MAIN: 0, LADDER: 0}
    p.logs.mkdir(parents=True, exist_ok=True)
    key = tree_key(p.root)
    state_path = p.out / "state.json"
    t0 = time.time()

    def save() -> None:
        merged = {**prior, **results}
        state_path.write_text(json.dumps({"tree": key, "gates": merged, "ci_env": p.ci_env}, indent=1))

    def say(line: str) -> None:
        print(f"[{(time.time() - t0) / 60:6.1f}m] {line}", flush=True)

    def stop_all(*_):
        for r in running:
            r.signal(signal.SIGTERM, signal.SIGCONT)
            r.close()
        remove_clean_tree(p)
        save()
        raise SystemExit(130)

    signal.signal(signal.SIGINT, stop_all)
    signal.signal(signal.SIGTERM, stop_all)

    if a.resume:
        for n in list(pending):
            r = prior.get(n)
            # A suite that left tests to gates this run does not hold has to run again.
            left_out = set((r or {}).get("omits", ())) - set(p.gates[n].omits)
            if r and r["status"] in OK_STATUSES and not p.gates[n].always and not left_out:
                pending.remove(n)
                results[n] = {**r, "resumed": True}
                results[n].pop("start", None)  # seconds into an earlier run
                say(f"keep   {n}: {r['status']} from the run being resumed")

    def ready(n: str) -> bool:
        g = p.gates[n]
        for need in g.needs:
            if need in skipped or need not in order:
                continue
            st = results.get(need)
            if st is None or st["status"] in (FAIL, BLOCKED):
                return False
        if any(m in order and m not in results for m in g.reads):
            return False
        if g.quiet and (
            any(r.gate.pool == MAIN for r in running) or any(not later(m) for m in pending if m != n)
        ):
            return False
        if n == "tree-unchanged":
            return not running and len(pending) == 1
        return True

    def later(n: str) -> bool:
        """Whether a quiet gate does not wait for `n`: the ladder is stopped under it, and
        the rest are quiet themselves or come after one."""
        g = p.gates[n]
        return (
            g.pool == LADDER or g.quiet or n == "tree-unchanged"
            or any(m in p.gates and later(m) for m in (*g.needs, *g.reads) if m in pending)
        )

    def pause_ladder() -> None:
        for r in running:
            if r.gate.pool == LADDER:
                r.signal(signal.SIGSTOP if any(q.gate.quiet for q in running) else signal.SIGCONT)

    def blocked(n: str) -> str | None:
        for need in p.gates[n].needs:
            st = results.get(need)
            if st and st["status"] in (FAIL, BLOCKED):
                return need
        return None

    try:
        while pending or running:
            # Anything whose prerequisite failed is reported now, not lost.
            for n in list(pending):
                need = blocked(n)
                if need:
                    pending.remove(n)
                    results[n] = {"status": BLOCKED, "code": None, "wall": 0, "detail": f"needs {need}", "log": ""}
                    say(f"BLOCK  {n}: needs {need}")
            for n in list(pending):
                g = p.gates[n]
                if set(g.locks) & held or not ready(n):
                    continue
                if any(r.gate.quiet for r in running):
                    continue
                # A gate wider than its budget runs once nothing else draws on it.
                if cpu[g.pool] and cpu[g.pool] + g.cpu > limit[g.pool]:
                    continue
                pending.remove(n)
                if g.reuse:
                    answer = g.reuse()
                    if answer:
                        results[n] = {"status": answer[0], "code": 0, "wall": 0, "detail": answer[1], "log": "", "reused": True}
                        say(f"reuse  {n}: {answer[1]}")
                        save()
                        continue
                if g.cmd is None:  # tree-unchanged
                    now = tree_key(p.root)
                    moved = git(p.root, "status", "--porcelain") if now != key else ""
                    results[n] = {
                        "status": PASS if now == key else FAIL,
                        "code": 0 if now == key else 1,
                        "wall": 0,
                        "detail": "" if now == key else "tracked files moved during the run: " + moved[:200],
                        "log": "",
                    }
                    say(f"{results[n]['status']:<6} {n}")
                    save()
                    continue
                if callable(g.cmd):
                    log_path = p.logs / f"{g.name}.log"
                    t = time.time()
                    say(f"start  {n}")
                    with open(log_path, "wb") as log:
                        code = g.cmd(log)
                    results[n] = finish(p, g, code, log_path, time.time() - t, None)
                    results[n]["start"] = round(t - t0, 1)
                    say(f"{results[n]['status']:<6} {n} {results[n]['wall']:.0f}s {results[n]['detail']}")
                    save()
                    continue
                say(f"start  {n}")
                running.append(start(p, g))
                if g.quiet:
                    pause_ladder()
                cpu[g.pool] += g.cpu
                held |= set(g.locks)
            for r in list(running):
                # What a reap adds to the children's total is that gate's CPU, so read
                # it each time round: two gates ending together still come out apart.
                seen_cpu = children_cpu()
                code = r.proc.poll()
                if code is None and time.time() - r.started > r.gate.timeout:
                    r.signal(signal.SIGKILL)
                    r.log.write(f"\n[full-gate] killed after {r.gate.timeout}s\n".encode())
                    code = r.proc.wait()
                if code is None:
                    continue
                r.log.close()
                running.remove(r)
                if r.gate.quiet:
                    pause_ladder()
                cpu[r.gate.pool] -= r.gate.cpu
                held -= set(r.gate.locks)
                results[r.gate.name] = finish(p, r.gate, code, r.log_path, time.time() - r.started, r.gh_env)
                results[r.gate.name]["start"] = round(r.started - t0, 1)
                results[r.gate.name]["cpu"] = round(children_cpu() - seen_cpu, 1)
                r.close()
                if r.gate.omits:
                    results[r.gate.name]["omits"] = list(r.gate.omits)
                res = results[r.gate.name]
                say(f"{res['status']:<6} {r.gate.name} {res['wall']:.0f}s {res['detail']}")
                save()
            if running or pending:
                time.sleep(0.2)
    finally:
        for r in running:
            r.close()
        if not a.keep_clean_tree:
            remove_clean_tree(p)
    results["__wall__"] = {"wall": time.time() - t0}
    save()
    return results


def playthroughs(p: Plan, results: dict) -> list[str]:
    """Which playthroughs a `--ladder-round` ran and which it did not; nothing without one."""
    if not p.a.ladder_round:
        return []
    ran = [n for n, g in p.gates.items() if g.pool == LADDER and (results.get(n) or {}).get("status") in (PASS, WARN, FAIL)]
    rest = [n for n, g in p.gates.items() if g.pool == LADDER and n not in ran]
    turn = (p.a.ladder_round - 1) % LADDER_ROUNDS + 1
    return [
        f"PLAYTHROUGHS: round {turn} of {LADDER_ROUNDS}, {len(ran)} of {len(ran) + len(rest)} ran: {', '.join(ran) or 'none'}",
        f"PLAYTHROUGHS NOT RUN: {', '.join(rest) or 'none'}",
    ]


def report(p: Plan, order: list[str], skipped: set[str], results: dict) -> int:
    wall = results.pop("__wall__", {}).get("wall", 0)
    rows = [(n, results.get(n)) for n in order]
    bad = [(n, r) for n, r in rows if r and r["status"] in (FAIL, BLOCKED)]
    skips = [(n, r) for n, r in rows if r and r["status"] == SKIP]
    warns = [(n, r) for n, r in rows if r and r["status"] == WARN]
    serial = sum((r or {}).get("wall", 0) for _, r in rows)
    cpu_total = sum((r or {}).get("cpu", 0) for _, r in rows)

    def table(rows2) -> list[str]:
        lines = ["| Gate | Group | Status | Start | Seconds | CPU s | Detail |", "|---|---|---|---:|---:|---:|---|"]
        for n, r in rows2:
            r = r or {"status": UNRUN, "wall": 0, "detail": ""}
            detail = str(r.get("detail", "")).replace("|", "\\|")
            # Seconds into this run; a gate this run did not start (blocked, reused) has none.
            start = f"{r['start']:.0f}" if "start" in r else ""
            cpu = f"{r['cpu']:.0f}" if "cpu" in r else ""
            lines.append(f"| {n} | {p.gates[n].group} | {r['status']} | {start} | {r.get('wall', 0):.0f} | {cpu} | {detail} |")
        return lines

    head = git(p.root, "rev-parse", "--short=12", "HEAD").strip()
    verdict = "FAIL" if bad else ("PARTIAL" if skips or p.a.only or p.a.ladder_round or skipped else "PASS")
    out = [
        f"# Full gate at {head}: {verdict}",
        "",
        f"Wall clock {wall / 60:.1f} min; the same gates one after another {serial / 60:.1f} min; "
        f"{cpu_total / 60:.1f} CPU min.",
        "",
        *table(rows),
    ]
    said = playthroughs(p, results)
    if said:
        out += ["", *(x for line in said for x in (line, ""))][:-1]
    if skipped:
        out += ["", "Left out by --only/--skip: " + ", ".join(sorted(skipped))]
    (p.out / "timing.md").write_text("\n".join(out) + "\n")
    print()
    print("\n".join(out))
    print()
    for label, group in (("FAILED", bad), ("SKIPPED (a skip is not a pass)", skips), ("TO REVIEW", warns)):
        if group:
            print(f"{label}:")
            for n, r in group:
                print(f"  {n}: {r['detail']}" + (f"\n    log: {r['log']}" if r.get("log") else ""))
    print(f"\ntiming table: {p.out / 'timing.md'}")
    return 1 if bad else 0


def list_gates(p: Plan, order: list[str]) -> int:
    for n in p.gates:
        g = p.gates[n]
        cmd = (
            "(in-process)"
            if not isinstance(g.cmd, str)
            else "; ".join(x for x in g.cmd.strip().splitlines() if x.strip())[:110]
        )
        flags = f" display={g.display}" if g.display else ""
        flags += " quiet" if g.quiet else ""
        flags += "" if n in order else " [not selected]"
        where = "clean" if g.cwd == p.clean else "tree"
        print(f"{n:<44} {g.group:<7} {where:<5} cpu={g.cpu:<2}{flags}  {cmd}")
    return 0


# -- Self-test ----------------------------------------------------------------

FIXTURE = """\
name: t
env:
  CARGO_TARGET_DIR: /somewhere
  OTHER: x   # note
jobs:
  gates:
    runs-on: self-hosted
    steps:
      - name: Checkout
        uses: actions/checkout@abc
      # a comment
      - name: One
        run: python3 one.py

      - name: Two lines (advisory)
        env:
          BASE: ${{ github.sha }}
          # a comment
          PLAIN: "v"
        run: |
          a

          # kept
          b || true
      - run: tail
  other:
    steps:
      - name: Not this
        run: nope
"""


def selftest() -> int:
    errors: list[str] = []

    def check(cond, what: str) -> None:
        if not cond:
            errors.append(what)

    steps = workflow_steps(FIXTURE, "gates")
    check([s.name for s in steps] == ["One", "Two lines (advisory)", "tail"], f"step names: {[s.name for s in steps]}")
    check(steps[0].run == "python3 one.py", "one-line run")
    check(steps[1].run == "a\n\n# kept\nb || true\n", f"block run: {steps[1].run!r}")
    check(steps[1].env == {"BASE": "${{ github.sha }}", "PLAIN": "v"}, f"step env: {steps[1].env}")
    check(workflow_env(FIXTURE) == {"CARGO_TARGET_DIR": "/somewhere", "OTHER": "x"}, "top env")
    check(slug("Two lines (advisory)") == "two-lines-advisory", "slug")

    # The real file: this parser against a real YAML reader where there is one.
    real = (REPO / WORKFLOW).read_text()
    gates = workflow_steps(real, "gates")
    check(len(gates) >= 20, f"Repo Gates parsed to {len(gates)} steps")
    check(len({slug(s.name) for s in gates}) == len(gates), "two Repo Gates steps share a slug")
    check(any(s.run.startswith("cargo clippy") for s in workflow_steps(real, "pr-lint")), "no clippy in PR Lint")
    for s in gates:
        check(not FORBIDDEN.search(s.run), f"Repo Gates step {s.name!r} carries a forbidden command")
    try:
        import yaml  # type: ignore
    except ImportError:
        yaml = None
    if yaml:
        doc = yaml.safe_load(real)
        for job in ("gates", "pr-lint", "disc-test"):
            want = [x for x in doc["jobs"][job]["steps"] if "run" in x]
            got = workflow_steps(real, job)
            check([x["name"] for x in want] == [s.name for s in got], f"{job}: names differ from PyYAML")
            for x, s in zip(want, got):
                check(x["run"].strip() == s.run.strip(), f"{job}/{s.name}: run differs from PyYAML")

    # The real plan builds: every name unique, nothing forbidden, the seeds found.
    with tempfile.TemporaryDirectory() as td:
        a = argparse.Namespace(
            out=Path(td), max_cpu=12, ladder_cpu=8, jobs=6, cargo_jobs=6, memory_max="off", only=None, skip=None,
            resume=False, keep_clean_tree=False, base="main", ladder_round=None,
        )
        plan = build_plan(a, REPO)
        for must in ("tests-disc", "ladder-b", "ladder-c", "ladder-seed-3", "retail-compare", "pages", "lint-clippy"):
            check(must in plan.gates, f"the plan has no {must}")
        check(f"--jobs {a.jobs} " in plan.gates["audio-pcm"].cmd, "audio-pcm is not given --jobs")
        for name, g in plan.gates.items():
            check(g.cpu <= (a.ladder_cpu if g.pool == LADDER else a.max_cpu), f"{name} weighs {g.cpu}, over its budget")
            check((g.pool == LADDER) == (g.group == "ladder"), f"{name} draws on the {g.pool} budget")
            if name.startswith("ladder-") or name in ("tests-disc", "retail-compare", "audio-pcm"):
                check(g.scope, f"{name} loops the engine outside a memory scope")

        # A window goes to a display of its own, a browser to the real one, and only one
        # browser at a time.
        for name, g in plan.gates.items():
            browser = "check-pages" in str(g.cmd) or "-web.mjs" in str(g.cmd) or "cost-ratchet.py" in str(g.cmd)
            if g.group == "wasm":
                check((g.display == REAL, "browser" in g.locks) == (browser, browser), f"{name}: display {g.display}")
            if g.group == "retail" and ("--images" in str(g.cmd) or name == "looks-agree" or "film" in name):
                check(g.display == OWN, f"{name} draws on display {g.display}")
            for n in (*g.needs, *g.reads):
                check(n in plan.gates, f"{name} waits for {n}, which is no gate")
            check(not g.quiet or g.pool == MAIN, f"{name} is quiet on the ladder's budget")
        check({n for n, g in plan.gates.items() if g.quiet} == {"pages", "cost-ratchet"}, "the quiet gates")
        looks = str(plan.gates["looks-agree"].cmd).split("\n")
        for mode in ("clean", "enhanced"):
            folder = plan.out / "reports" / "looks-agree" / mode
            folder.mkdir(parents=True, exist_ok=True)
            (folder / "of_an_earlier_run.png").write_bytes(b"")
            clears = [c for c in looks if c.startswith("find ") and str(folder) in c]
            subprocess.run(["bash", "-c", "\n".join(clears)], check=True)
            check(not any(folder.iterdir()), f"looks-agree leaves an earlier run's {mode} pictures")
        for n in START_FIRST:
            check(n in plan.gates, f"START_FIRST names {n}, which is no gate")
        for preset in PRESETS:
            a.only = [preset]
            chosen, _ = select(plan)
            check({"stills-sample", "smoke-sample-clean", "lint-clippy"} <= set(chosen), f"{preset}: {chosen}")
            check(not any(plan.gates[n].pool == LADDER for n in chosen), f"{preset} runs a long gate")
            check({"minigame-sound-films", "cost-ratchet", "cue-differential"} <= set(chosen), f"{preset}: {chosen}")
            check("retail-compare" not in chosen, f"{preset} runs the whole corpus")
        a.only = None

        # Four rounds in a row run every playthrough once, whatever they are run with, and
        # each says which it leaves out. The suite leaves the ladder to the round.
        runs = [n for n, g in plan.gates.items() if g.pool == LADDER]
        check(len(runs) == 16 and runs[:2] == ["ladder-b", "ladder-c"], f"the playthroughs: {runs}")
        for only in (None, ["checkpoint", "tests-disc"], ["ladder"]):
            seen = []
            for n in range(3, 3 + LADDER_ROUNDS):
                a.only, a.ladder_round = only, n
                plan = build_plan(a, REPO)
                chosen, _ = select(plan)
                mine = [g for g in chosen if plan.gates[g].pool == LADDER]
                check((mine, "ladder-bin" in chosen) == (ladder_round(plan, n)[0], True), f"round {n}: {mine}")
                check(4 <= len(mine) <= 5, f"round {n} runs {len(mine)} playthroughs")
                if "tests-disc" in chosen:
                    check(plan.gates["tests-disc"].omits == (LADDER_TESTS,), f"round {n}: the suite runs the ladder too")
                said = playthroughs(plan, {g: {"status": PASS} for g in mine})
                check(all(g in said[0].split(": ")[-1].split(", ") for g in mine), f"round {n}: {said[0]}")
                check(set(said[1].split(": ")[1].split(", ")) == set(runs) - set(mine), f"round {n}: {said[1]}")
                seen += mine
            check(sorted(seen) == sorted(runs), f"four rounds ran {sorted(seen)}")
        a.only = a.ladder_round = None

        # The device test's own lines come from the workflow, and what it needs is asked first.
        for name in ("android-apk", "android-e2e"):
            g = plan.gates[name]
            check(g.cmd.startswith("why=$(scripts/android/device-test-ready.sh)"), f"{name} runs on any machine")
            check(g.default and "LEGAIA_DISC_BIN" in g.unset, f"{name}: default {g.default}, unset {g.unset}")
        check("cuttlefish.sh down" in (plan.gates["android-e2e"].teardown or ""), "the device is not taken down")

        # The ladder leaves the suite only for both gates that run it, and those two
        # divide the module between them: one takes what the other skips.
        check(plan.gates["ladder-b"].cmd.split()[1:4] == [LADDER_TESTS, "--skip", f"{LADDER_TESTS}continuous::"], "ladder-b's filter")
        check(plan.gates["ladder-c"].cmd.split()[1] == f"{LADDER_TESTS}continuous::", "ladder-c's filter")
        for only, skip, out in (
            (None, None, True), (None, ["ladder-seed-*"], True), (["tests", "ladder"], None, True),
            (["tests-disc"], None, False), (None, ["ladder-c"], False), (None, ["ladder"], False),
            (["tests-disc", "ladder-b"], None, False),
        ):
            a.only, a.skip = only, skip
            plan = build_plan(a, REPO)
            select(plan)
            g = plan.gates["tests-disc"]
            check(("LEGAIA_DISC_TEST_SKIP" in g.env, g.omits) == (out, (LADDER_TESTS,) if out else ()),
                  f"--only {only} --skip {skip}: the suite omits {g.omits}")
    check("LEGAIA_DISC_TEST_SKIP" in (REPO / "scripts/ci/run-disc-tests.sh").read_text(), "run-disc-tests.sh reads no skip list")
    for wf in (REPO / ".github/workflows").glob("*.yml"):
        check("LEGAIA_DISC_TEST_SKIP" not in wf.read_text(), f"{wf.name} leaves tests out of the disc suite")

    for cores in (20, 8, 4):
        check(max(default_budgets(cores).values()) <= cores, f"a default budget is wider than {cores} cores")
    check(default_budgets(20) == {MAIN: 18, LADDER: 16}, "default budgets")

    # Start order: the same gates, the chains first, the seeds and the short part B last.
    names = ["lint-clippy", "ladder-b", "ladder-c", "ladder-seed-3", "other", "retail-compare", "engine-bin"]
    got = start_order(names)
    check(sorted(got) == sorted(names), f"start order lost a gate: {got}")
    check(got == ["engine-bin", "retail-compare", "lint-clippy", "ladder-c", "other", "ladder-seed-3", "ladder-b"], f"start order {got}")

    # The scheduler on fakes: every failure reported, nothing after a failed need,
    # a skip marked, a forbidden command refused, locks and budget respected.
    with tempfile.TemporaryDirectory() as td:
        root = Path(td) / "r"
        root.mkdir()
        for cmd in (["init", "-q"], ["config", "user.email", "t@t"], ["config", "user.name", "t"]):
            subprocess.run(["git", *cmd], cwd=root, check=True)
        (root / "f").write_text("x\n")
        subprocess.run(["git", "add", "f"], cwd=root, check=True)
        subprocess.run(["git", "commit", "-qm", "f"], cwd=root, check=True)
        a = argparse.Namespace(
            out=Path(td) / "o", max_cpu=2, ladder_cpu=1, jobs=1, cargo_jobs=1, memory_max="off", only=None, skip=None,
            resume=False, keep_clean_tree=False, base="main", ladder_round=None,
        )
        p = Plan(a, root)
        stamp = Path(td) / "stamp"
        p.add(Gate("ok", "g", "echo fine"))
        p.add(Gate("bad-one", "g", "echo oops; exit 3"))
        p.add(Gate("bad-two", "g", "false; echo unreachable"))
        p.add(Gate("after-bad", "g", "echo no", needs=("bad-one",)))
        p.add(Gate("skips", "g", "echo '[skip] no data'"))
        p.add(Gate("skip-ok", "g", "echo '[skip] no data'", honest_skip=False))
        p.add(Gate("warns", "g", "echo x", read_log=lambda t: (WARN, "look")))
        p.add(Gate("lock-a", "g", f"test ! -e {stamp}; touch {stamp}; sleep 0.3; rm {stamp}", locks=("l",)))
        p.add(Gate("lock-b", "g", f"test ! -e {stamp}; touch {stamp}; sleep 0.3; rm {stamp}", locks=("l",)))
        # The ladder's budget: one at a time here, niced, and beside a full main budget.
        # `wide` holds the whole of that one until a ladder gate has run.
        lad, ran = Path(td) / "lad", Path(td) / "ran"
        # Ten above this run's own, which may have been started niced.
        niced = min(19, os.nice(0) + 10)
        ladder = f'test "$(nice)" = {niced}; test ! -e {lad}; touch {lad} {ran}; sleep 0.3; rm {lad}'
        p.add(Gate("wide", "g", f"for i in $(seq 100); do test -e {ran} && exit 0; sleep 0.1; done; exit 1", cpu=2))
        p.add(Gate("rung-a", "g", ladder, pool=LADDER))
        p.add(Gate("rung-b", "g", ladder, pool=LADDER))
        p.add(Gate("reused", "g", "exit 9", reuse=lambda: (PASS, "already")))
        p.add(Gate("reads-bad", "g", "echo ran", reads=("bad-one",)))
        # A quiet gate comes after the rest of the main budget, and a ladder run is stopped
        # under it: `ticking` writes a line every 50 ms, and none lands while it runs.
        tick, done = Path(td) / "tick", Path(td) / "done"
        p.add(Gate("ticking", "g", f"until test -e {done}; do echo x >> {tick}; sleep 0.05; done", pool=LADDER, cpu=0, timeout=60))
        p.add(Gate(
            "calm", "g",
            f"sleep 0.4; a=$(wc -c < {tick}); sleep 0.5; b=$(wc -c < {tick}); touch {done}; test $a = $b; test ! -e {stamp}",
            quiet=True,
        ))
        xvfb = shutil.which("Xvfb") is not None
        if xvfb:
            seen = Path(td) / "seen"
            p.add(Gate("draws-a", "g", f'test "$DISPLAY" != "{os.environ.get("DISPLAY", "")}"; echo "$DISPLAY" >> {seen}', display=OWN))
            p.add(Gate("draws-b", "g", f'echo "$DISPLAY" >> {seen}', display=OWN))
        # A teardown runs after a pass, a failure and a gate killed at its time limit.
        gone = Path(td) / "gone"
        for name, cmd, limit in (("down-ok", "true", 60), ("down-bad", "exit 4", 60), ("down-late", "sleep 60", 1)):
            p.add(Gate(name, "g", cmd, timeout=limit, teardown=f"echo {name} >> {gone}"))
        p.add(Gate("dirties", "g", "echo y >> f"))
        p.add(Gate("tree-unchanged", "g", None, always=True))
        order, skipped = select(p)
        real_stdout = sys.stdout
        try:
            sys.stdout = open(os.devnull, "w")
            res = run_all(p, order, skipped, {})
            code = report(p, order, skipped, dict(res))
        finally:
            sys.stdout.close()
            sys.stdout = real_stdout
        got = {n: res[n]["status"] for n in order}
        want = {
            "ok": PASS, "bad-one": FAIL, "bad-two": FAIL, "after-bad": BLOCKED, "skips": SKIP, "skip-ok": PASS,
            "warns": WARN, "lock-a": PASS, "lock-b": PASS, "wide": PASS,
            "rung-a": PASS, "rung-b": PASS, "reused": PASS, "dirties": PASS, "tree-unchanged": FAIL,
            "reads-bad": PASS, "ticking": PASS, "calm": PASS,
            "down-ok": PASS, "down-bad": FAIL, "down-late": FAIL,
        }
        if xvfb:
            want |= {"draws-a": PASS, "draws-b": PASS}
            for d in seen.read_text().split():
                check(x_server(d) is None, f"the Xvfb on {d} outlived its gate")
        ended = lambda n: res[n].get("start", 0) + res[n]["wall"]  # noqa: E731
        check(res["calm"]["start"] >= max(ended(n) for n in ("wide", "lock-a", "lock-b", "dirties")) - 0.2, "a quiet gate ran early")
        check(got == want, f"scheduler outcome {got}")
        check(sorted(gone.read_text().split()) == ["down-bad", "down-late", "down-ok"], f"torn down: {gone.read_text().split()}")
        check(code == 1, "a failed gate must exit 1")
        table = (a.out / "timing.md").read_text()
        check("bad-one" in table and "bad-two" in table and "after-bad" in table, "timing table lost a failure")
        check(re.search(r"^\| bad-one \| g \| FAIL \| \d+ \| \d+ \| \d+ \|", table, re.M), "timing table lost a gate's start")
        check(re.search(r"^\| reused \| g \| PASS \|  \| 0 \|  \|", table, re.M), "a reused gate has no start in this run")

        # --resume keeps a pass, but not a suite whose left-out tests this run does not hold.
        def resumed(omits: tuple[str, ...]) -> bool:
            q = Plan(a, root)
            q.add(Gate("suite", "g", "echo again", omits=omits))
            prior = {"suite": {"status": PASS, "code": 0, "wall": 1, "detail": "", "log": "", "omits": ["m::"]}}
            real = sys.stdout
            try:
                sys.stdout = open(os.devnull, "w")
                return run_all(q, ["suite"], set(), prior)["suite"].get("resumed", False)
            finally:
                sys.stdout.close()
                sys.stdout = real

        a.resume = True
        check(resumed(("m::",)), "--resume reran a suite whose left-out tests are in the run")
        check(not resumed(()), "--resume kept a suite whose left-out tests nobody runs")

        for line in ("--bless", "python3 x.py --update-baseline", "git push origin", "x --propose p"):
            try:
                p.add(Gate("nope-" + line, "g", line))
                errors.append(f"{line!r} was not refused")
            except SystemExit:
                pass

    for e in errors:
        print(f"full-gate selftest: {e}", file=sys.stderr)
    print("full-gate selftest:", "FAILED" if errors else "ok")
    return 1 if errors else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--list", action="store_true", help="print the gates and exit")
    ap.add_argument("--selftest", action="store_true", help="the parser and scheduler on fakes, plus the real workflow file")
    ap.add_argument("--only", type=lambda s: s.split(","), help="comma list: gate names, globs, groups or the preset `checkpoint` (their needs come along)")
    ap.add_argument("--skip", type=lambda s: s.split(","), help="comma list: gate names, globs or groups")
    ap.add_argument("--ladder-round", type=int, metavar="N",
                    help=f"of the playthroughs run every {LADDER_ROUNDS}th, from the Nth on; rounds 1 to {LADDER_ROUNDS} run each "
                         "once, and 5 is 1 again. With --only it adds them to the selection. Default: all of them")
    ap.add_argument("--resume", action="store_true", help="keep what passed in --out's last run, if the tree is the same")
    ap.add_argument("--out", type=Path, default=REPO / "target" / "full-gate")
    ap.add_argument("--base", default="main", help="the revision baselines and revert-scan compare against (default %(default)s)")
    budget = default_budgets(os.cpu_count())
    ap.add_argument("--max-cpu", type=int, default=budget[MAIN],
                    help="the budget gates are weighed against (default: nine tenths of the cores, here %(default)s)")
    ap.add_argument("--ladder-cpu", type=int, default=budget[LADDER],
                    help="ladder runs at once, at nice 10, beside --max-cpu (default: four fifths of the cores, here %(default)s)")
    ap.add_argument("--jobs", type=int, default=6, help="audio gates, libtest threads; retail-compare gets five thirds of it (default %(default)s)")
    ap.add_argument("--cargo-jobs", type=int, default=6, help="CARGO_BUILD_JOBS (default %(default)s)")
    ap.add_argument("--memory-max", default="24G", help="systemd scope cap per engine-looping gate, or 'off' (default %(default)s)")
    ap.add_argument("--keep-clean-tree", action="store_true", help="leave the clean worktree to inspect a repo gate")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.ladder_round is not None and a.ladder_round < 1:
        ap.error("--ladder-round counts from 1")
    a.out = a.out.resolve()
    p = build_plan(a, REPO)
    order, skipped = select(p)
    if a.list:
        return list_gates(p, order)
    prior: dict = {}
    if a.resume:
        state = p.out / "state.json"
        if not state.exists():
            raise SystemExit(f"--resume: nothing to resume at {state}")
        saved = json.loads(state.read_text())
        if saved.get("tree") != tree_key(REPO):
            raise SystemExit("--resume: the tree changed since that run; start a new one")
        prior = {k: v for k, v in saved["gates"].items() if k != "__wall__"}
        p.ci_env.update(saved.get("ci_env", {}))
    p.out.mkdir(parents=True, exist_ok=True)
    if git(REPO, "status", "--porcelain").strip():
        print("note: uncommitted changes. The repo group measures HEAD; the rest measures the tree.", flush=True)
    if a.ladder_round:
        mine, rest = ladder_round(p, a.ladder_round)
        print(f"playthroughs of this run: {', '.join(n for n in mine if n in order)}; NOT RUN: "
              f"{', '.join(rest + [n for n in mine if n not in order])}", flush=True)
    results = run_all(p, order, skipped, prior)
    return report(p, order, skipped, results)


if __name__ == "__main__":
    sys.exit(main())
