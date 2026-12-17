#!/usr/bin/env python3
"""Print the gates and tests a change needs, from the paths and lines it touches.

    python3 scripts/ci/affected-gates.py                  # this branch against its merge-base with main
    python3 scripts/ci/affected-gates.py --base HEAD~3    # against another base
    python3 scripts/ci/affected-gates.py --files a.rs b.md  # these paths, whole files as added lines
    python3 scripts/ci/affected-gates.py --selftest

The rules are data, in `scripts/ci/affected-gates.toml`: each names the paths
(and optionally the changed lines) it is about, why, and the commands to run.
The diff is the working tree against the base, staged, unstaged and untracked
files included, so it can run before a commit as well as after.

Two rule kinds are computed rather than matched:

- `browser_hosts = [<crate dirs>]` fires for a change to any crate those hosts
  depend on directly (their `Cargo.toml` `[dependencies]`), or to the hosts.
- `selftest = true` adds `<script> --selftest` (or `--self-test`) for each
  changed script whose source offers one.

The output lists each gate once, in rule order, with the rules that asked for
it. Nothing is run. Exit 0 always (2 on a usage error).
"""

from __future__ import annotations

import argparse
import fnmatch
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RULES = Path(__file__).with_suffix(".toml")


@dataclass
class Change:
    path: str
    lines: list[str] = field(default_factory=list)  # added and removed lines, without the +/- mark


def git(*args: str) -> str:
    return subprocess.run(["git", "-C", str(REPO), *args], capture_output=True, text=True, check=True).stdout


def merge_base() -> str:
    for ref in ("main", "origin/main"):
        try:
            return git("merge-base", "HEAD", ref).strip()
        except subprocess.CalledProcessError:
            continue
    return "HEAD"


def diff_changes(base: str) -> list[Change]:
    """The working tree against `base`: every changed path with its changed lines."""
    changes: dict[str, Change] = {}
    current: Change | None = None
    for line in git("diff", "-U0", "--no-color", "--no-ext-diff", base).splitlines():
        if line.startswith("diff --git "):
            current = None
        elif line.startswith("+++ "):
            name = line[4:]
            if name != "/dev/null":
                current = changes.setdefault(name[2:], Change(name[2:]))
        elif line.startswith("--- "):
            name = line[4:]
            if name != "/dev/null":
                current = changes.setdefault(name[2:], Change(name[2:]))
        elif current is not None and line[:1] in "+-":
            current.lines.append(line)
    for name in git("diff", "--name-only", base).splitlines():
        changes.setdefault(name, Change(name))
    for name in git("ls-files", "--others", "--exclude-standard").splitlines():
        c = changes.setdefault(name, Change(name))
        p = REPO / name
        if p.is_file() and not c.lines:
            try:
                c.lines = ["+" + ln for ln in p.read_text(errors="replace").splitlines()]
            except OSError:
                pass
    return sorted(changes.values(), key=lambda c: c.path)


def file_changes(paths: list[str]) -> list[Change]:
    out = []
    for p in paths:
        rel = str(Path(p).resolve().relative_to(REPO)) if Path(p).is_absolute() or (REPO / p).exists() else p
        full = REPO / rel
        lines = ["+" + ln for ln in full.read_text(errors="replace").splitlines()] if full.is_file() else []
        out.append(Change(rel, lines))
    return out


def crate_name(crate_dir: Path) -> str | None:
    toml = crate_dir / "Cargo.toml"
    if not toml.is_file():
        return None
    return tomllib.loads(toml.read_text()).get("package", {}).get("name")


def crate_of(path: str) -> Path | None:
    parts = Path(path).parts
    if len(parts) >= 2 and parts[0] == "crates":
        d = REPO / "crates" / parts[1]
        if (d / "Cargo.toml").is_file():
            return d
    return None


def direct_deps(crate_dir: Path) -> set[str]:
    data = tomllib.loads((crate_dir / "Cargo.toml").read_text())
    deps = set(data.get("dependencies", {}))
    for target in data.get("target", {}).values():
        deps |= set(target.get("dependencies", {}))
    return deps


def matches(path: str, globs: list[str]) -> bool:
    return any(fnmatch.fnmatchcase(path, g) for g in globs)


def selftest_flag(script: Path) -> str | None:
    try:
        src = script.read_text(errors="replace")
    except OSError:
        return None
    for flag in ("--selftest", "--self-test"):
        if f'"{flag}"' in src or f"'{flag}'" in src or f"== [\"{flag}\"]" in src:
            return flag
    return None


def plan(changes: list[Change], rules: list[dict]) -> list[tuple[str, list[str]]]:
    """`[(gate, [reason, ..])]` in rule order, each gate once."""
    gates: dict[str, list[str]] = {}

    def add(gate: str, reason: str) -> None:
        gates.setdefault(gate, [])
        if reason not in gates[gate]:
            gates[gate].append(reason)

    for rule in rules:
        name, why = rule["name"], rule.get("why", "")
        globs = rule.get("paths")
        rx = re.compile(rule["diff"], re.M) if rule.get("diff") else None
        hit: list[Change] = []
        if "browser_hosts" in rule:
            hosts = [REPO / h for h in rule["browser_hosts"]]
            shared = set()
            for h in hosts:
                shared |= direct_deps(h)
                shared.add(crate_name(h) or "")
            for c in changes:
                d = crate_of(c.path)
                if d is not None and crate_name(d) in shared:
                    hit.append(c)
        else:
            for c in changes:
                if globs is not None and not matches(c.path, globs):
                    continue
                if rx is not None and not any(rx.search(ln[1:]) or rx.search(ln) for ln in c.lines):
                    continue
                if globs is None and rx is None:
                    continue
                hit.append(c)
        if not hit:
            continue
        shown = ", ".join(c.path for c in hit[:3]) + (f" (+{len(hit) - 3} more)" if len(hit) > 3 else "")
        reason = f"{name}: {why} [{shown}]"
        for gate in rule.get("gates", []):
            if "{crate}" in gate:
                names = sorted({n for c in hit if (d := crate_of(c.path)) and (n := crate_name(d))})
                for n in names:
                    add(gate.replace("{crate}", n), reason)
            else:
                add(gate, reason)
        if rule.get("selftest"):
            for c in hit:
                flag = selftest_flag(REPO / c.path)
                if flag:
                    add(f"python3 {c.path} {flag}", reason)
    return list(gates.items())


def selftest() -> int:
    rules = tomllib.loads(RULES.read_text())["rule"]
    fails: list[str] = []

    def gates_for(changes: list[Change]) -> list[str]:
        return [g for g, _ in plan(changes, rules)]

    def want(changes: list[Change], needle: str, present: bool = True) -> None:
        got = gates_for(changes)
        if any(needle in g for g in got) != present:
            fails.append(f"{[c.path for c in changes]}: {'missing' if present else 'unexpected'} {needle!r} in {got}")

    field_vm = [Change("crates/engine-vm/src/field/ops.rs", ["+x"])]
    want(field_vm, "cargo test -p legaia-engine-scene-host")
    want(field_vm, "cargo test -p legaia-engine-session")
    want(field_vm, "retail-compare.py --images --filter")
    want(field_vm, "cargo test -p legaia-engine-vm ")
    shader = [Change("site/js/play-gl.js", ["+  gl_FragColor = vec4(1.0);"])]
    want(shader, "cargo test -p legaia-engine-render")
    want([Change("site/js/menu.js", ["+const a = 1;"])], "legaia-engine-render", present=False)
    want([Change("crates/engine-core/src/world/battle/loop_driver.rs", ["+// PORT: FUN_801D0748"])],
         "port-catalog.py --check --live")
    want([Change("crates/render-kernels/src/lib.rs", ["+x"])], "cargo test -p legaia-web-play")
    want([Change("crates/patcher/src/lib.rs", ["+x"])], "legaia-web-play", present=False)
    want([Change("crates/engine-battle-loop/src/frame_clock.rs", ["+x"])], "audio-pcm.py --check")
    want([Change("crates/engine-core/src/world/world_toggles.rs", ["+x"])], "integration::decided_defaults")
    want([Change("crates/engine-session/src/native.rs", ['+    ("LEGAIA_NEW_KNOB", x),'])],
         "check-ui-host-drift.py")
    want([Change("docs/reference/open-rev-eng-threads.md", ["+x"])], "check-site-doc-mirrors.py")
    want([Change("scripts/ci/film-strict.py", ["+x"])], "film-strict.py --self-test")
    want([Change("scripts/ci/lane_guards.py", ["+x"])], "lane_guards.py --selftest")
    # A gate asked for by two rules is printed once.
    got = gates_for(field_vm + [Change("crates/engine-scene-host/src/lib.rs", ["+x"])])
    if len(got) != len(set(got)):
        fails.append(f"duplicate gates: {got}")
    for f in fails:
        print(f"[affected-gates] FAIL {f}", file=sys.stderr)
    if not fails:
        print("[affected-gates] selftest OK")
    return 1 if fails else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--base", help="diff against this ref (default: the merge-base with main)")
    ap.add_argument("--files", nargs="+", help="take these paths as changed, whole files as added lines")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.files and a.base:
        ap.error("--files and --base exclude each other")
    rules = tomllib.loads(RULES.read_text())["rule"]
    base = a.base or merge_base()
    changes = file_changes(a.files) if a.files else diff_changes(base)
    if not changes:
        print(f"no changes against {base[:12]}")
        return 0
    print(f"{len(changes)} changed path(s) against {'--files' if a.files else base[:12]}; run:")
    for gate, reasons in plan(changes, rules):
        print(f"\n  {gate}")
        for r in reasons:
            print(f"      <- {r}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
