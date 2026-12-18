#!/usr/bin/env python3
"""Run the cue differential and check it against its ratchet.

Thin driver over `legaia-engine cue-differential`
(`crates/parity/src/cue_differential.rs`): every static cue and every runtime
row keyed both ways in one library state per scene (retail's drainer
`FUN_80016B6C` off the state's RAM, the port's director seeded into the
state), then once more over one battle state per formation (`--battle`). A
row that differs is a cue that sounds different: another bank open, another
tone, another level or pan. See `docs/subsystems/audio/differentials.md`,
"Cue differential".

    scripts/ci/cue-differential.py                   # run both passes, print the summary
    scripts/ci/cue-differential.py --check           # fail where a state's differing rows rise
    scripts/ci/cue-differential.py --propose PATH    # write a candidate baseline (never the committed one)
    scripts/ci/cue-differential.py --only field      # one pass
    scripts/ci/cue-differential.py --self-test

The baseline is `scripts/ci/cue-differential-baseline.json`: per pass, per
state, the rows compared (`total`) and the rows that read alike (`alike`).
`--check` fails when a baselined state's differing rows (`total - alike`)
rise, when a baselined state no longer seeds, or when a pass reads no state
at all. A state the baseline does not name is reported, not failed. Exit 0
and a `[skip]` line when the library or the extracted disc is missing,
matching the repo's disc-gated convention.
"""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "scripts" / "ci" / "cue-differential-baseline.json"
PROFILE = "release-test"
PASSES = {"field": [], "battle": ["--battle"]}
ROW = re.compile(r"^(\S+) \((.*?)\): (\d+)/(\d+) cues alike")
FAILED = re.compile(r"^(\S+) \((.*?)\): \[seed failed\]")


def main_checkout() -> Path:
    """The main checkout of this repo (the worktree's own root otherwise)."""
    try:
        common = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--git-common-dir"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
        return (REPO / common).resolve().parent
    except (subprocess.CalledProcessError, FileNotFoundError):
        return REPO


def present(rel: str, probe) -> bool:
    return any(probe(root / rel) for root in (REPO, main_checkout()))


def parse(text: str) -> tuple[dict, list[str], dict]:
    """`({label: {alike, total}}, labels whose seed failed, {label: differing lines})`."""
    rows, failed, detail, last = {}, [], {}, None
    for line in text.splitlines():
        if m := ROW.match(line):
            last = m.group(1)
            rows[last] = {"alike": int(m.group(3)), "total": int(m.group(4))}
        elif m := FAILED.match(line):
            failed.append(m.group(1))
            last = None
        elif last and line.startswith("    0x"):
            detail.setdefault(last, []).append(line.strip()[:160])
    return rows, failed, detail


def compare(base: dict, rows: dict, failed: list[str], detail: dict) -> tuple[list[str], list[str], list[str]]:
    """`(drops, rises, unbaselined)` of one pass."""
    drops, rises, new = [], [], []
    for label, got in rows.items():
        want = base.get(label)
        if want is None:
            new.append(f"{label}: {got['alike']}/{got['total']}")
            continue
        off, was = got["total"] - got["alike"], want["total"] - want["alike"]
        if off > was:
            drops.append(f"{label}: differing rows {was} -> {off} of {got['total']}")
            drops.extend(f"    {d}" for d in detail.get(label, [])[:6])
        elif off < was:
            rises.append(f"{label}: differing rows {was} -> {off} of {got['total']}")
    for label in failed:
        if label in base:
            drops.append(f"{label}: baselined, and its seed failed")
    return drops, rises, new


def propose(base: dict, rows: dict) -> dict:
    """The measured states, each at the better of its baseline and its measurement."""
    out = dict(base)
    for label, got in rows.items():
        want = base.get(label)
        if want is None or got["total"] - got["alike"] <= want["total"] - want["alike"]:
            out[label] = got
    return dict(sorted(out.items()))


def self_test() -> int:
    text = "\n".join([
        "  categories x [1b, 00]: [(1b, 07)] others []",
        "a_state (town01): 99/100 cues alike",
        "    0x206: retail [((570, 2ba5), 653, (80ff, 5fcf))] port [((0, 2ba5), 653, (80ff, 5fcf))]",
        "b_state (jou): 116/116 cues alike [forced channel latch up]",
        "c_state (koin1): [seed failed] past the title card",
        "cue-differential: 215/216",
    ])
    rows, failed, detail = parse(text)
    bad = 0
    if rows != {"a_state": {"alike": 99, "total": 100}, "b_state": {"alike": 116, "total": 116}}:
        print(f"self-test: rows {rows}")
        bad += 1
    if failed != ["c_state"] or list(detail) != ["a_state"]:
        print(f"self-test: failed {failed} detail {detail}")
        bad += 1
    base = {"a_state": {"alike": 100, "total": 100}, "b_state": {"alike": 110, "total": 116},
            "c_state": {"alike": 5, "total": 5}}
    drops, rises, new = compare(base, rows | {"d_state": {"alike": 1, "total": 1}}, failed, detail)
    if [d.split(":")[0] for d in drops if not d.startswith("    ")] != ["a_state", "c_state"]:
        print(f"self-test: drops {drops}")
        bad += 1
    if [r.split(":")[0] for r in rises] != ["b_state"] or [n.split(":")[0] for n in new] != ["d_state"]:
        print(f"self-test: rises {rises} new {new}")
        bad += 1
    p = propose(base, rows)
    if p["a_state"]["alike"] != 100 or p["b_state"]["alike"] != 116 or "c_state" not in p:
        print(f"self-test: propose {p}")
        bad += 1
    print("self-test ok" if not bad else f"self-test: {bad} failures")
    return 1 if bad else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="assert the baseline")
    ap.add_argument("--propose", help="write a candidate baseline to this path")
    ap.add_argument("--only", choices=sorted(PASSES), help="one pass instead of both")
    ap.add_argument("--filter", help="only labels containing this (comma = any of several)")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.propose and Path(a.propose).resolve() == BASELINE.resolve():
        ap.error("--propose never writes the committed baseline")
    if not (present("saves/library", Path.is_dir) or os.environ.get("LEGAIA_SAVES_LIBRARY")) or not (
        present("extracted", lambda p: (p / "PROT.DAT").exists() and (p / "CDNAME.TXT").exists())
        or os.environ.get("LEGAIA_EXTRACTED_DIR")
    ):
        print("[skip] save library or extracted disc not found")
        return 0
    if not a.no_build:
        subprocess.run(
            ["cargo", "build", "-p", "legaia-engine-shell", "--profile", PROFILE,
             "--features", "oracles", "--bin", "legaia-engine"],
            cwd=REPO, check=True,
        )
    exe = Path(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target" / PROFILE / "legaia-engine")
    env = dict(os.environ)
    env.setdefault("RUST_LOG", "error")
    baseline = json.loads(BASELINE.read_text()) if BASELINE.exists() else None
    got, bad = {}, 0
    for name in [a.only] if a.only else list(PASSES):
        cmd = [str(exe), "cue-differential", "--keep", "6", *PASSES[name]]
        if a.filter:
            cmd += ["--filter", a.filter]
        run = subprocess.run(cmd, cwd=REPO, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        if run.returncode != 0:
            print(f"[cue-differential] the {name} pass exited {run.returncode}")
            return run.returncode
        rows, failed, detail = parse(run.stdout)
        got[name] = rows
        alike, total = sum(r["alike"] for r in rows.values()), sum(r["total"] for r in rows.values())
        off = sum(1 for r in rows.values() if r["alike"] != r["total"])
        print(f"cue-differential {name}: {alike}/{total} rows alike over {len(rows)} states, "
              f"{off} with a differing row, {len(failed)} not seeded")
        if not a.check:
            continue
        if not rows and not a.filter:
            print(f"[drop] the {name} pass read no state")
            bad += 1
        if baseline is None:
            continue
        drops, rises, new = compare(baseline.get(name, {}), rows, failed, detail)
        for line in drops:
            print(line if line.startswith("    ") else f"[drop] {name} {line}")
        for line in rises:
            print(f"[rise] {name} {line}")
        for line in new:
            print(f"[new] {name} {line}")
        bad += sum(1 for d in drops if not d.startswith("    "))
    if a.propose:
        base = baseline or {}
        out = {name: propose(base.get(name, {}), rows) for name, rows in got.items()}
        for name in base:
            out.setdefault(name, base[name])
        Path(a.propose).write_text(json.dumps(out, indent=2, sort_keys=True) + "\n")
        print(f"[propose] wrote {a.propose}")
    if a.check:
        if baseline is None:
            print(f"[no baseline] {BASELINE.relative_to(REPO)} is not committed yet")
        print(f"cue-differential check: {bad} drop(s)")
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
