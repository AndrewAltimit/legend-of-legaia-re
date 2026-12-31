#!/usr/bin/env python3
"""Run the cue and sequencer differentials and check them against their ratchet.

Thin driver over `legaia-engine cue-differential`
(`crates/parity/src/cue_differential.rs`): every static cue and every runtime
row keyed both ways in one library state per scene (retail's drainer
`FUN_80016B6C` off the state's RAM, the port's director seeded into the
state), then once more over one battle state per formation (`--battle`). A
row that differs is a cue that sounds different: another bank open, another
tone, another level or pan. The third pass is `legaia-engine seq-differential
--track all` (`crates/parity/src/seq_differential.rs`): every `music_01`
score through retail's libsnd and the port's sequencer, each voice register
compared every vsync. See `docs/subsystems/audio/differentials.md`.

    scripts/ci/cue-differential.py                   # run the passes, print the summary
    scripts/ci/cue-differential.py --check           # fail where a count rises
    scripts/ci/cue-differential.py --propose PATH    # write a candidate baseline (never the committed one)
    scripts/ci/cue-differential.py --only field      # one pass
    scripts/ci/cue-differential.py --self-test

The baseline is `scripts/ci/cue-differential-baseline.json`. Per cue pass and
state it holds the rows compared (`total`), the rows that read alike (`alike`)
and their difference (`differing`); per track of the `seq` pass, the vsyncs
that differ on each channel (`key`, `voice`, `release`, `sound`) over
`SEQ_VSYNCS` vsyncs. `--check` fails when a baselined count rises, when a
baselined state or track is no longer measured, or when a pass reads nothing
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
SEQ_VSYNCS = 2400
PASSES = {
    "field": ["cue-differential", "--keep", "6"],
    "battle": ["cue-differential", "--keep", "6", "--battle"],
    "seq": ["seq-differential", "--track", "all", "--vsyncs", str(SEQ_VSYNCS)],
}
SEQ_CHANNELS = ("key", "voice", "release", "sound")
ROW = re.compile(r"^(\S+) \((.*?)\): (\d+)/(\d+) cues alike")
SEQ_ROW = re.compile(r"^(\d+) .*?: \d+ vsyncs .*? key (\d+) voice (\d+) release (\d+) sound (\d+)")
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
            alike, total = int(m.group(3)), int(m.group(4))
            rows[last] = {"alike": alike, "total": total, "differing": total - alike}
        elif m := FAILED.match(line):
            failed.append(m.group(1))
            last = None
        elif last and line.startswith("    0x"):
            detail.setdefault(last, []).append(line.strip()[:160])
    return rows, failed, detail


def parse_seq(text: str) -> dict:
    """`{track: {key, voice, release, sound}}` of a `seq-differential` run."""
    rows = {}
    for line in text.splitlines():
        if m := SEQ_ROW.match(line):
            rows[m.group(1)] = dict(zip(SEQ_CHANNELS, (int(v) for v in m.groups()[1:])))
    return rows


def counts(row: dict) -> dict:
    """The fields of a row that may not rise."""
    return {k: v for k, v in row.items() if k not in ("alike", "total")}


def compare(base: dict, rows: dict, failed: list[str], detail: dict) -> tuple[list[str], list[str], list[str]]:
    """`(drops, rises, unbaselined)` of one pass."""
    drops, rises, new = [], [], []
    for label, got in rows.items():
        want = base.get(label)
        if want is None:
            new.append(f"{label}: {counts(got)}")
            continue
        worse = [f"{k} {counts(want).get(k, 0)} -> {v}" for k, v in counts(got).items() if v > counts(want).get(k, 0)]
        better = [f"{k} {counts(want).get(k, 0)} -> {v}" for k, v in counts(got).items() if v < counts(want).get(k, 0)]
        if worse:
            drops.append(f"{label}: {', '.join(worse)}")
            drops.extend(f"    {d}" for d in detail.get(label, [])[:6])
        elif better:
            rises.append(f"{label}: {', '.join(better)}")
    for label in failed:
        if label in base:
            drops.append(f"{label}: baselined, and its seed failed")
    for label in base:
        if label not in rows and label not in failed:
            drops.append(f"{label}: baselined, and no longer measured")
    return drops, rises, new


def propose(base: dict, rows: dict) -> dict:
    """The measured states, each at the better of its baseline and its measurement."""
    out = dict(base)
    for label, got in rows.items():
        want = base.get(label)
        if want is None or all(v <= counts(want).get(k, 0) for k, v in counts(got).items()):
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
    if rows != {"a_state": {"alike": 99, "total": 100, "differing": 1},
                "b_state": {"alike": 116, "total": 116, "differing": 0}}:
        print(f"self-test: rows {rows}")
        bad += 1
    if failed != ["c_state"] or list(detail) != ["a_state"]:
        print(f"self-test: failed {failed} detail {detail}")
        bad += 1
    base = {"a_state": {"alike": 100, "total": 100, "differing": 0},
            "b_state": {"alike": 110, "total": 116, "differing": 6},
            "c_state": {"alike": 5, "total": 5, "differing": 0},
            "e_state": {"alike": 5, "total": 5, "differing": 0}}
    drops, rises, new = compare(base, rows | {"d_state": {"alike": 1, "total": 1, "differing": 0}}, failed, detail)
    if [d.split(":")[0] for d in drops if not d.startswith("    ")] != ["a_state", "c_state", "e_state"]:
        print(f"self-test: drops {drops}")
        bad += 1
    if [r.split(":")[0] for r in rises] != ["b_state"] or [n.split(":")[0] for n in new] != ["d_state"]:
        print(f"self-test: rises {rises} new {new}")
        bad += 1
    p = propose(base, rows)
    if p["a_state"]["alike"] != 100 or p["b_state"]["alike"] != 116 or "c_state" not in p:
        print(f"self-test: propose {p}")
        bad += 1
    seq = parse_seq("2000 seated on mei_house_inside: 2399 vsyncs lag 1 keyons 414/414 key 0 voice 2 release 0 sound 1 level 9\n"
                    "2074: [skip] no bank and score of its own\n")
    if seq != {"2000": {"key": 0, "voice": 2, "release": 0, "sound": 1}}:
        print(f"self-test: seq {seq}")
        bad += 1
    drops, rises, _ = compare({"2000": {"key": 0, "voice": 0, "release": 0, "sound": 3}}, seq, [], {})
    if len(drops) != 1 or "voice 0 -> 2" not in drops[0] or rises:
        print(f"self-test: seq drops {drops} rises {rises}")
        bad += 1
    print("self-test ok" if not bad else f"self-test: {bad} failures")
    return 1 if bad else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="assert the baseline")
    ap.add_argument("--propose", help="write a candidate baseline to this path")
    ap.add_argument("--only", choices=sorted(PASSES), help="one pass instead of both")
    ap.add_argument("--filter", help="only labels containing this (comma = any of several)")
    ap.add_argument("--jobs", type=int, default=1, help="states or tracks compared at once; the output is the same (default %(default)s)")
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
        cmd = [str(exe), *PASSES[name], "--jobs", str(a.jobs)]
        if a.filter and name != "seq":
            cmd += ["--filter", a.filter]
        run = subprocess.run(cmd, cwd=REPO, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        if run.returncode != 0:
            print(f"[cue-differential] the {name} pass exited {run.returncode}")
            return run.returncode
        if name == "seq":
            rows, failed, detail = parse_seq(run.stdout), [], {}
            off = sum(1 for r in rows.values() if any(r.values()))
            print(f"seq-differential: {len(rows)} tracks over {SEQ_VSYNCS} vsyncs, {off} with a differing vsync")
        else:
            rows, failed, detail = parse(run.stdout)
            alike, total = sum(r["alike"] for r in rows.values()), sum(r["total"] for r in rows.values())
            off = sum(1 for r in rows.values() if r["differing"])
            print(f"cue-differential {name}: {alike}/{total} rows alike over {len(rows)} states, "
                  f"{off} with a differing row, {len(failed)} not seeded")
        got[name] = rows
        if not a.check:
            continue
        if not rows and not a.filter:
            print(f"[drop] the {name} pass read no state")
            bad += 1
        if baseline is None:
            continue
        base = baseline.get(name, {})
        if a.filter and name != "seq":
            base = {k: v for k, v in base.items() if k in rows or k in failed}
        drops, rises, new = compare(base, rows, failed, detail)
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
