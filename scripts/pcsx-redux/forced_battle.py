#!/usr/bin/env python3
"""Forced-formation battle probe driver.

Runs ``autorun_forced_battle.lua`` headless under PCSX-Redux from a catalogued
retail battle (or battle-entry) save state: optionally rewrites the formation
row as the battle loads, pokes RAM once or every vsync, rewrites queued party
or monster actions, forces a register at an instruction, drives the battle
menus, and records RAM samples and breakpoint hits through the outcome.

Documented in docs/tooling/pcsx-redux-automation.md
(#the-forced-formation-battle-probe). Everything it writes is retail RAM:
keep the output under a scratch directory, never commit it.

Example (a level-9 Aluru on a lone Evil Fly in an unscripted fight)::

    scripts/pcsx-redux/forced_battle.py --state rim_elm_queen_bee_battle \\
        --iso /path/to/scratch/legaia.bin --out-dir /path/to/scratch/evilfly \\
        --row 00,00,00,01,01 --inject 0:2:0x8E:3 --learn 0:0x8E:9 \\
        --tough --sample hp3=s3+0x14C/2 \\
        --exec 0x801F6D44@gate --exec 0x801F6D70@record
"""
from __future__ import annotations

import argparse
import csv
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LUA = "scripts/pcsx-redux/autorun_forced_battle.lua"
# The persistent roster record of party member N: 0x80084708 + N * 0x414, its
# spell list at +0x13D and the matching levels at +0x161 (cast-sequence.py's
# --learned writes the same two bytes).
ROSTER, ROSTER_STRIDE = 0x80084708, 0x414


def learn_pokes(spec: str) -> list[str]:
    """`seat:spell:level` -> the two roster pokes that put the spell on the
    seat's list at that level (first list slot)."""
    seat, spell, level = (int(x, 0) for x in spec.split(":"))
    rec = ROSTER + seat * ROSTER_STRIDE
    return [f"0x{rec + 0x13D:08X}={spell}", f"0x{rec + 0x161:08X}={level}"]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--state", required=True, help="scenarios.toml label of a retail PCSX-Redux state")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"),
                    help="disc image; point it at a copy or link in a directory you control (a .ppf "
                         "beside the image is auto-applied by PCSX-Redux; the runner stages it anyway)")
    ap.add_argument("--out-dir", required=True, type=Path)
    ap.add_argument("--frames", type=int, default=6000, help="vsync cap after the load")
    ap.add_argument("--row", default="", help="comma bytes written over the formation row (0x801DA600)")
    ap.add_argument("--poke", action="append", default=[], help="spec=value, written once in battle")
    ap.add_argument("--poke-at", action="append", default=[],
                    help="vsync:spec=value, written on that vsync from the load in any game mode")
    ap.add_argument("--hold", action="append", default=[], help="spec=value, written every battle vsync")
    ap.add_argument("--inject", action="append", default=[], help="seat:cat:id:target[:times[:round]]")
    ap.add_argument("--inject-poke", action="append", default=[], help="spec=value written at each inject")
    ap.add_argument("--when", default="", help="spec=value: the first battle vsync it holds, apply --when-poke")
    ap.add_argument("--when-poke", action="append", default=[], help="spec=value written once at --when")
    ap.add_argument("--inject-state", default="0x0A", help="action state the party inject waits for")
    ap.add_argument("--arm-round", type=int, default=0,
                    help="injects and --setreg wait for the round counter ctx[+0x28A] to reach this")
    ap.add_argument("--learn", action="append", default=[],
                    help="seat:spell:level - put the spell on the seat's list (a battle-time poke)")
    ap.add_argument("--tough", action="store_true",
                    help="at each round prompt write the party's HP, maximum and readout to 9999 "
                         "(a --hold on HP alone parks action state 0x51 on the readout)")
    ap.add_argument("--sample", action="append", default=[], help="name=spec, sampled every battle vsync")
    ap.add_argument("--exec", action="append", default=[], help="addr[@label] exec breakpoint")
    ap.add_argument("--setreg", action="append", default=[], help="addr:reg=value[:times][@loader]")
    ap.add_argument("--write", action="append", default=[], help="spec write breakpoint")
    ap.add_argument("--ring", default="SPIRIT", choices=["SPIRIT", "ATTACK", "NONE"],
                    help="command-ring answer for seats nobody injects")
    ap.add_argument("--seat-ring", default="", help="comma per-seat override of --ring (SPIRIT,,ATTACK)")
    ap.add_argument("--arts", default="",
                    help="comma per-seat arts-entry tokens (1 Left, 2 Right, 3 Down, 4 Up) for ATTACK seats")
    ap.add_argument("--hold-round", type=int, default=0, help="--hold writes start at this round counter")
    ap.add_argument("--pad", action="append", default=[], help="vsync:BUTTON[:len] (replaces the menu drive)")
    ap.add_argument("--tail", type=int, default=120, help="vsyncs to run after the battle mode is left")
    ap.add_argument("--stop-on", default="", help="stop --tail vsyncs after this exec label first hits")
    ap.add_argument("--ram-at", default="", help="comma vsyncs to dump RAM and the emulator state at")
    ap.add_argument("--shot-at", default="", help="comma vsyncs to save the displayed frame at (raw2png.py)")
    ap.add_argument("--timeout", type=int, default=1800, help="wall-clock seconds before the run is killed")
    ap.add_argument("--window", action="store_true", help="run windowed instead of --headless")
    a = ap.parse_args()

    if not a.iso:
        print("[skip] no --iso and LEGAIA_DISC_BIN unset")
        return 0
    out = a.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    (out / ".tmp").mkdir(exist_ok=True)
    pokes = list(a.poke)
    for spec in a.learn:
        pokes += learn_pokes(spec)
    env = dict(os.environ)
    env.update({
        "LEGAIA_FORCE_ROW": a.row,
        "LEGAIA_POKE": ";".join(pokes),
        "LEGAIA_HOLD": ";".join(a.hold),
        "LEGAIA_POKE_AT": ";".join(a.poke_at),
        "LEGAIA_INJECT": ";".join(a.inject),
        "LEGAIA_INJECT_POKE": ";".join(a.inject_poke),
        "LEGAIA_INJECT_STATE": a.inject_state,
        "LEGAIA_WHEN": a.when,
        "LEGAIA_WHEN_POKE": ";".join(a.when_poke),
        "LEGAIA_ARM_ROUND": str(a.arm_round),
        "LEGAIA_SAMPLE": ";".join(a.sample),
        "LEGAIA_EXEC": ";".join(a.exec),
        "LEGAIA_SETREG": ";".join(a.setreg),
        "LEGAIA_WRITE": ";".join(a.write),
        "LEGAIA_RING": a.ring,
        "LEGAIA_TOUGH": "1" if a.tough else "0",
        "LEGAIA_PAD": ";".join(a.pad),
        "LEGAIA_SEAT_RING": a.seat_ring,
        "LEGAIA_ARTS": a.arts,
        "LEGAIA_HOLD_ROUND": str(a.hold_round),
        "LEGAIA_TAIL": str(a.tail),
        "LEGAIA_STOP_ON_EXEC": a.stop_on,
        "LEGAIA_RAM_AT": a.ram_at,
        "LEGAIA_SHOT_AT": a.shot_at,
        "LEGAIA_PCSX_PROFILE_DIR": str(out / ".pcsx-profile"),
        "TMPDIR": str(out / ".tmp"),
    })
    cmd = ["timeout", "--kill-after=10", str(a.timeout), "bash", "scripts/pcsx-redux/run_probe.sh",
           "--lua", LUA, "--scenario", a.state, "--iso", a.iso, "--out-dir", str(out),
           "--frames", str(a.frames)]
    if not a.window:
        cmd.append("--headless")
    print(f"[forced-battle] {a.state} -> {out}")
    with open(out / "stdout.txt", "w") as log:
        rc = subprocess.run(cmd, cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT).returncode
    summary = out / "summary.txt"
    if not summary.exists():
        print(f"[forced-battle] FAILED (exit {rc}): no summary.txt; see {out}/stdout.txt")
        return 1
    print(summary.read_text().rstrip())
    hits = out / "hits.csv"
    if hits.exists():
        counts: dict[str, int] = {}
        with open(hits) as fh:
            for row in csv.DictReader(fh):
                key = f"{row['kind']}:{row['label']}"
                counts[key] = counts.get(key, 0) + 1
        for key, n in sorted(counts.items()):
            print(f"  {key}: {n}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
