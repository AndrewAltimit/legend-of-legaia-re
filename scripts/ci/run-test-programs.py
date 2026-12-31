#!/usr/bin/env python3
"""Run a workspace's test programs side by side, exactly as cargo would run them.

`cargo test` runs its test programs one after another and only the tests
inside one program in parallel, so a workspace of two hundred programs waits
on the slowest test of each. This has cargo build everything and hand each
program over instead of running it (a `runner` for the target, which is this
file with `--record`), then runs the programs itself, several at a time.

    run-test-programs.py --log RUN.log [--jobs N] [--times FILE] -- \\
        --workspace --profile release-test --no-fail-fast -- --show-output

What follows the first `--` goes to `cargo test` untouched, filters and libtest
arguments included. Each program runs with the arguments, the environment and
the working directory cargo gave it; the one thing added is `--test-threads`,
unless the arguments already set it. Doc tests are not programs cargo hands to
a runner in one piece: cargo runs those as always, beside the programs.

The log reads as cargo's own would: each program's output follows its
`Running` line, whole, in cargo's order.

Jobs is a count of test threads. A program holds as many as it has tests to
fill, up to its cap, and starts when half of that is free, the longest first by
the times of the last run (`--times`) or, with none, by size. libtest takes a
program's tests by name, so a test it called slow last time (over a minute)
could be the last to start: such tests run ahead, as a process of their own, and
the rest as another. The two are held to the program's own `--list` first. The
times decide order and process, never what runs.

The exit status is 0 only if cargo succeeded, every program cargo named was
handed over, started, exited 0 and printed its result line; 101 otherwise, as
cargo's.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, replace
from pathlib import Path

FAILED = 101
# The run's own variables, by digest, beside the notes.
CALLER = "caller"
# Cargo's line ahead of each program: `Running tests/a.rs (target/.../a-<hash>)`.
RUNNING = re.compile(r"^ +Running .*\((.+)\)$", re.M)
DOC_TESTS = re.compile(r"^ +Doc-tests ", re.M)
RESULT = re.compile(r"^test result: ", re.M)
SLOW = re.compile(r"^test (\S+) has been running for over ", re.M)
# The end of a test program's file name; a doc test is called `rust_out`.
HASH = re.compile(r"-[0-9a-f]{16}$")


@dataclass
class Program:
    """One test program as cargo would have started it."""

    argv: list[str]
    cwd: str
    env: dict[str, str]
    log: Path
    tests: int = 0
    part: str = ""
    threads: int = 1
    status: int | None = None
    wall: float = 0.0
    cpu: float = 0.0
    error: str = ""

    @property
    def exe(self) -> str:
        return self.argv[0]

    @property
    def key(self) -> str:
        """What a program is called from one build to the next."""
        return f"{self.env.get('CARGO_PKG_NAME', '?')}/{HASH.sub('', Path(self.exe).name)}{self.part}"


def own_env() -> dict[str, str]:
    """The environment this process was started with: Python adds LC_CTYPE to its own."""
    try:
        block = Path("/proc/self/environ").read_bytes().split(b"\0")
        return dict(e.decode(errors="surrogateescape").split("=", 1) for e in block if b"=" in e)
    except OSError:
        return dict(os.environ)


def record(where: str, argv: list[str]) -> int:
    """Cargo's runner: note a test program down, run anything else (a doc test).

    The note says which variables cargo set or left out, against the run's own
    as `CALLER` holds them, by digest. The caller's values, tokens among them,
    are never written to disk: a run that is killed leaves its notes behind."""
    if not HASH.search(argv[0]):
        os.execvp(argv[0], argv)
    known = json.loads((Path(where) / CALLER).read_text())
    env = own_env()
    note = {
        "argv": argv, "cwd": os.getcwd(),
        "set": {k: v for k, v in env.items() if known.get(k) != digest(known, v)},
        "unset": [k for k in known if k and k not in env],
    }
    at = Path(where) / f"{time.time_ns():020d}-{os.getpid()}.json"
    part = at.with_suffix(".part")
    part.write_text(json.dumps(note))
    part.rename(at)
    return 0


def digest(known: dict[str, str], value: str) -> str:
    """A value's mark under the run's own salt, which `known` holds as `""`."""
    return hashlib.sha256((known[""] + value).encode(errors="surrogateescape")).hexdigest()


def write_caller(where: Path, env: dict[str, str]) -> None:
    known = {"": os.urandom(16).hex()}
    known.update({k: digest(known, v) for k, v in env.items()})
    (where / CALLER).write_text(json.dumps(known))


def read_records(where: Path, logs: Path, caller: dict[str, str]) -> list[Program]:
    out = []
    for i, note in enumerate(sorted(where.glob("*.json"))):
        d = json.loads(note.read_text())
        env = {k: v for k, v in caller.items() if k not in d["unset"]} | d["set"]
        out.append(Program(d["argv"], d["cwd"], env, logs / f"{i:04d}.log"))
    return out


def list_tests(p: Program) -> list[str]:
    """The tests the program's own arguments select; none if it cannot say."""
    try:
        got = subprocess.run(
            [*p.argv, "--list", "--format", "terse"],
            cwd=p.cwd, env=p.env, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
        )
    except OSError:
        return []
    return re.findall(r"^(.*): test$", got.stdout, re.M)


def split_slow(p: Program, slow: list[str]) -> list[Program]:
    """`p`, or its slow tests and the rest of it as two, which together are
    exactly what it selects."""
    names = list_tests(p)
    p.tests = len(names)
    ahead = [n for n in slow if n in names]
    if not ahead or len(ahead) == len(names) or len(set(names)) != len(names):
        return [p]
    first = replace(p, argv=[*p.argv, "--exact", *ahead], part=" (slow)", log=p.log.with_suffix(".slow.log"))
    rest = replace(p, argv=[*p.argv, *(a for n in ahead for a in ("--skip", n))])
    got = [list_tests(first), list_tests(rest)]
    if sorted(got[0]) != sorted(ahead) or sorted(got[0] + got[1]) != sorted(names):
        return [p]
    first.tests, rest.tests = len(got[0]), len(got[1])
    return [first, rest]


def load_slow(path: Path | None) -> dict[str, list[str]]:
    try:
        return {k: list(v) for k, v in json.loads(path.read_text())["slow"].items()} if path else {}
    except (OSError, ValueError, TypeError, AttributeError, KeyError):
        return {}


def load_times(path: Path | None) -> dict[str, float]:
    try:
        known = json.loads(path.read_text()) if path else {}
        return {k: float(v) for k, v in known.items() if k != "slow"}
    except (OSError, ValueError, TypeError, AttributeError):
        return {}


def in_order(programs: list[Program], times: dict[str, float]) -> list[Program]:
    """Longest first. A program the times do not know goes by its size, which
    follows how much of the engine it links, ahead of every known short one."""

    def size(p: Program) -> int:
        try:
            return os.path.getsize(p.exe)
        except OSError:
            return 0

    if not any(p.key in times for p in programs):
        return sorted(programs, key=size, reverse=True)
    return sorted(programs, key=lambda p: (times.get(p.key, 30.0 if p.tests else 0.0), size(p)), reverse=True)


def start(p: Program) -> subprocess.Popen | None:
    argv = list(p.argv)
    if not any(a.split("=")[0] == "--test-threads" for a in argv):
        argv += ["--test-threads", str(p.threads)]
    try:
        with open(p.log, "wb") as log:
            return subprocess.Popen(
                argv, cwd=p.cwd, env=p.env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT
            )
    except OSError as e:
        p.status, p.error = FAILED, f"did not start: {e}"
        return None


def judge(p: Program) -> None:
    if p.status and p.status < 0:
        try:
            name = signal.Signals(-p.status).name
        except ValueError:
            name = "unknown"
        p.error = f"signal: {-p.status}, {name}"
    elif p.status:
        p.error = p.error or f"exit status: {p.status}"
    elif not RESULT.search(p.log.read_text(errors="replace")):
        # `cargo test` lets this pass: a test that calls exit(0) ends its program there.
        p.status, p.error = FAILED, "exited 0 without a result line"


def run_all(programs: list[Program], jobs: int, held: "callable") -> None:
    """Run every program, `jobs` test threads at a time. `held()` is what cargo's
    own doc tests use of them at the moment."""
    waiting, running = list(programs), {}
    try:
        _run_all(waiting, running, jobs, held)
    finally:
        for _, child, _ in running.values():
            child.kill()
    for p in programs:
        judge(p)


def _run_all(waiting: list[Program], running: dict, jobs: int, held: "callable") -> None:
    while waiting or running:
        free = jobs - held() - sum(p.threads for p, _, _ in running.values())
        # In order, never past one that waits: the shorter ones would keep the
        # threads from a long program that wants several. It makes do with half.
        while waiting and (free >= -(-waiting[0].threads // 2) or not running):
            p = waiting.pop(0)
            p.threads = max(1, min(p.threads, free))
            child = start(p)
            if child:
                running[child.pid] = (p, child, time.time())
                free -= p.threads
        done = False
        for pid, (p, child, since) in list(running.items()):
            got, status, use = os.wait4(pid, os.WNOHANG)
            if got:
                child.returncode = p.status = os.waitstatus_to_exitcode(status)
                p.wall, p.cpu = time.time() - since, use.ru_utime + use.ru_stime
                del running[pid]
                done = True
        if running and not done:
            time.sleep(0.05)


def merge(cargo_log: str, programs: list[Program]) -> tuple[str, list[str]]:
    """Cargo's log with each program's output under its `Running` line, and what
    of the two does not match."""
    left: dict[str, list[Program]] = {}
    for p in programs:
        left.setdefault(os.path.realpath(p.exe), []).append(p)
    out, wrong = [], []
    for line in cargo_log.splitlines(keepends=True):
        out.append(line)
        named = RUNNING.match(line.rstrip("\n"))
        if not named:
            continue
        # Cargo names the program from the workspace root, or in full elsewhere.
        parts = left.pop(os.path.realpath(named.group(1)), None)
        if parts is None:
            wrong.append(f"{named.group(1)}: named by cargo, never handed over")
            continue
        for p in parts:
            text = p.log.read_text(errors="replace") if p.log.exists() else ""
            out.append(text if text.endswith("\n") or not text else text + "\n")
            if p.status:
                out.append(f"error: test failed: {p.key} ({p.error})\n")
    wrong += [f"{exe}: handed over, not named by cargo" for exe in left]
    return "".join(out), wrong


def run(a: argparse.Namespace, cargo_args: list[str]) -> int:
    with tempfile.TemporaryDirectory(prefix="test-programs-") as tmp:
        notes, logs = Path(tmp) / "notes", Path(tmp) / "logs"
        notes.mkdir()
        logs.mkdir()
        caller = dict(os.environ)
        write_caller(notes, caller)
        shim = json.dumps([sys.executable, str(Path(__file__).resolve()), "--record", str(notes)])
        cargo_log = Path(tmp) / "cargo.log"
        with open(cargo_log, "wb") as log:
            cargo = subprocess.Popen(
                [a.cargo, "test", "--config", f"target.'cfg(all())'.runner={shim}", *cargo_args], env=caller,
                stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
            )
        # Every program is handed over by the time cargo turns to the doc tests.
        while cargo.poll() is None and not DOC_TESTS.search(cargo_log.read_text(errors="replace")):
            time.sleep(0.2)
        began = time.time()
        programs = read_records(notes, logs, caller)
        times, slow = load_times(a.times), load_slow(a.times)
        with ThreadPoolExecutor(max(1, a.jobs)) as pool:
            split = pool.map(lambda p: split_slow(p, slow.get(p.key, [])), programs)
            programs = [part for parts in split for part in parts]
        for p in programs:
            p.threads = max(1, min(p.tests, a.jobs, a.threads))
            if p.part:
                times.setdefault(p.key, times.get(p.key.removesuffix(p.part), 0.0))
        run_all(in_order(programs, times), a.jobs, lambda: int(cargo.poll() is None))
        cargo_status = cargo.wait()
        wall = time.time() - began

        text, wrong = merge(cargo_log.read_text(errors="replace"), programs)
        bad = [p for p in programs if p.status]
        tail = [f"error: {w}" for w in wrong]
        if not programs:
            tail.append("error: cargo handed over no test program")
        if bad:
            tail.append(f"error: {len(bad)} test program(s) failed:")
            tail += [f"    {p.key}: {p.error}" for p in bad]
        a.log.write_text(text + "".join(f"{t}\n" for t in tail))

        if a.times and programs:
            times.update({p.key: round(p.wall, 2) for p in programs if not p.status})
            for p in programs:
                key = p.key.removesuffix(p.part)
                slow[key] = sorted({*slow.get(key, []), *SLOW.findall(p.log.read_text(errors="replace"))})
            slow = {k: v for k, v in slow.items() if v}
            part = a.times.with_suffix(".part")
            part.write_text(json.dumps({**times, "slow": slow}, indent=1, sort_keys=True) + "\n")
            part.replace(a.times)
        print(
            f"{len(programs)} test programs on {a.jobs} threads: {wall:.0f} s, "
            f"{sum(p.cpu for p in programs):.0f} CPU s"
        )
        for p in sorted(programs, key=lambda p: -p.wall)[:8]:
            print(f"  {p.wall:6.0f} s {p.cpu:6.0f} CPU s  {p.key} ({p.tests} tests, {p.threads} threads)")
        return cargo_status or (FAILED if bad or wrong or not programs else 0)


def self_test() -> int:
    """Drive the whole path with a stand-in for cargo: good, failing, crashing,
    missing and silent programs, in and out of cargo's list."""
    bad = []
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        deps = root / "deps"
        deps.mkdir()

        def program(name: str, body: str) -> Path:
            at = deps / f"{name}-{abs(hash(name)) & 0xFFFFFFFFFFFFFFFF:016x}"
            at.write_text(f'#!/bin/sh\ncase "$*" in *--list*) echo "a: test"; exit;; esac\n{body}\n')
            at.chmod(0o755)
            return at

        secret = "a value only the caller has"
        ok = "echo 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out'"
        good = program("good", f'echo "$MARK $PWD $*"; echo "kept=$KEPT left=$LEFT_OUT."; {ok}')
        cases = {
            "good": ([good], 0, 0),
            "failing": ([good, program("failing", "echo 'test result: FAILED. 0 passed; 1 failed'; exit 101")], 0, FAILED),
            "crash": ([good, program("crash", f"{ok}; kill -SEGV $$")], 0, FAILED),
            "silent": ([good, program("silent", "exit 0")], 0, FAILED),
            "gone": ([good, deps / "gone-0000000000000000"], 0, FAILED),
            "doc": ([good], 101, 101),
            "none": ([], 0, FAILED),
            "unrecorded": ([good, None], 0, FAILED),
        }
        for name, (programs, cargo_exit, want) in cases.items():
            # `cargo test --config target...runner=[...] ARGS`: the runner's words are the list's.
            script = [
                f"#!{sys.executable}", "import json, os, subprocess, sys",
                "runner = json.loads(sys.argv[3].split('=', 1)[1])",
                "env = dict(os.environ, MARK='from-cargo', CARGO_PKG_NAME='demo')", "env.pop('LEFT_OUT')",
            ]
            for at in programs:
                script.append(f"print('     Running x.rs ({at or deps / 'lost-0'})', flush=True)")
                if at:
                    script.append(f"subprocess.run([*runner, {str(at)!r}, '--show-output'], env=env, cwd={td!r}, check=True)")
            script += [
                "from pathlib import Path",
                f"Path({str(root / name)!r} + '.noted').write_text(''.join(p.read_text() for p in Path(runner[-1]).iterdir()))",
            ]
            script += ["print('   Doc-tests demo', flush=True)", f"sys.exit({cargo_exit})"]
            cargo = root / f"cargo-{name}"
            cargo.write_text("\n".join(script) + "\n")
            cargo.chmod(0o755)
            a = argparse.Namespace(
                cargo=str(cargo), log=root / f"{name}.log", jobs=2, threads=2, times=root / f"{name}.json"
            )
            sys.stdout.flush()
            os.environ.update(KEPT=secret, LEFT_OUT="x")
            keep = os.dup(1)
            null = os.open(os.devnull, os.O_WRONLY)
            os.dup2(null, 1)
            try:
                got = run(a, [])
                sys.stdout.flush()
            finally:
                os.dup2(keep, 1)
                os.close(null)
                os.close(keep)
            text = a.log.read_text()
            noted = (root / f"{name}.noted").read_text()
            if got != want:
                bad.append(f"{name}: exit {got}, want {want}")
            if programs and f"from-cargo {td} --show-output --test-threads 1" not in text:
                bad.append(f"{name}: the good program did not get cargo's environment, folder or arguments")
            if programs and f"kept={secret} left=.\n" not in text:
                bad.append(f"{name}: the caller's variables did not reach the good program as cargo passed them")
            if secret in noted:
                bad.append(f"{name}: a note holds a value of the caller's")
            if want and not cargo_exit and "error: " not in text:
                bad.append(f"{name}: the log names no error")
        # A stand-in that selects as libtest does: a name part, or a whole name with --exact.
        picks = deps / "picks-00000000000000aa"
        picks.write_text(f"""#!{sys.executable}
import sys
args, exact = sys.argv[1:], "--exact" in sys.argv
hit = lambda f, n: f == n if exact else f in n
skip = [args[i + 1] for i, a in enumerate(args) if a == "--skip"]
want = [a for i, a in enumerate(args) if a[0] != "-" and args[i - 1] not in ("--skip", "--format")]
for n in ("a::long", "a::short", "b::long", "b::long_too"):
    if not any(hit(f, n) for f in skip) and (not want or any(hit(f, n) for f in want)):
        print(n + ": test")
""")
        picks.chmod(0o755)
        for extra, slow, want in (
            ([], ["a::long", "gone"], [["a::long"], ["a::short", "b::long", "b::long_too"]]),
            (["--skip", "b::"], ["a::long", "b::long"], [["a::long"], ["a::short"]]),
            ([], ["b::long"], [["a::long", "a::short", "b::long", "b::long_too"]]),
            (["a::"], ["a::long"], [["a::long"], ["a::short"]]),
            ([], [], [["a::long", "a::short", "b::long", "b::long_too"]]),
        ):
            p = Program([str(picks), "--show-output", *extra], td, dict(os.environ), root / "picks.log")
            if (got := [list_tests(q) for q in split_slow(p, slow)]) != want:
                bad.append(f"split of {extra} by {slow}: {got}")
    for line in bad:
        print(f"self-test: {line}")
    print("self-test: " + ("FAILED" if bad else "ok"))
    return 1 if bad else 0


def main() -> int:
    if sys.argv[1:2] == ["--record"]:
        return record(sys.argv[2], sys.argv[3:])
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--log", type=Path, help="where the whole run's output goes")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1, help="test threads at once (default: every core)")
    ap.add_argument("--threads", type=int, help="the most one program gets (default: half the jobs, at most 8)")
    ap.add_argument("--times", type=Path, help="keeps each program's wall clock, for the next run's order")
    ap.add_argument("--cargo", default=os.environ.get("CARGO", "cargo"), help=argparse.SUPPRESS)
    ap.add_argument("--self-test", action="store_true")
    argv = sys.argv[1:]
    cut = argv.index("--") if "--" in argv else len(argv)
    a = ap.parse_args(argv[:cut])
    if a.self_test:
        return self_test()
    # A stopped run takes its programs with it, and its notes.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(128 + signal.SIGTERM))
    if a.threads is None:
        # Two at least side by side: a program keeps its threads until its last test ends.
        a.threads = max(1, min(8, -(-a.jobs // 2)))
    if not a.log or a.jobs < 1 or a.threads < 1:
        ap.error("--log is required, and --jobs and --threads are at least 1")
    return run(a, argv[cut + 1 :])


if __name__ == "__main__":
    sys.exit(main())
