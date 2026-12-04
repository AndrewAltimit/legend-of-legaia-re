#!/usr/bin/env python3
"""The battle-end films: a set of `cast-sequence.py --battle-end` films, and one table of them.

    scripts/ci/battle-end-films.py --out captures/battle-end              # record what is missing, score, table
    scripts/ci/battle-end-films.py --out captures/battle-end --table-only # the table off the cached reports
    scripts/ci/battle-end-films.py --out captures/battle-end --tsv rows.tsv

Each film of `scripts/ci/film-sets/battle-end.txt` runs a battle from one action before
its end through the results sequencer and back to the field (or the game over), on both
sides. The table has a row a film and a battle-end state: the state's length on retail
(vsyncs) and on the engine (ticks), its image mean, how far the cameras stand apart in
it, and whether the two `rand()` streams agree where it opens. The film's own row has
the whole film's image mean and its sound-cue score.
See `docs/tooling/cast-sequence-oracle.md`, "The battle-end films".
"""

import argparse
import csv
import json
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts" / "ci" / "film-sets" / "battle-end.txt"
BATCH = REPO / "scripts" / "ci" / "cast-sequence-batch.py"

# The battle-end states of an end film's st7 column (`cast_sequence::end_film_state_name`).
STATES = {
    0x5A: "end gate", 0xE0: "stream hold", 0xE1: "load hold", 0xE2: "results hold", 0xE3: "exit fade",
    0xE4: "escape exit", 0xE8: "return load", 0xE9: "field", 0xEA: "title",
}


def read_csv(path: Path) -> list[dict]:
    if not path.exists():
        return []
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def first_rand(rows: list[dict], state: int, clock: str) -> tuple[int, int] | None:
    """The `(time, rand word)` of the first `end.csv` row in `state`."""
    for r in rows:
        if int(r["state"]) == state:
            return int(r[clock]), int(r["rand"])
    return None


def camera_gap(cam: list[dict], name: str) -> str:
    """Mean |yaw| and |TR| distance between the paired cameras of one state's rows."""
    rows = [r for r in cam if r["key"] in name]
    if not rows:
        return "-"
    def wrap(d: int) -> int:
        d %= 4096
        return min(d, 4096 - d)
    yaw = sum(wrap(int(r["r_yaw"]) - int(r["e_yaw"])) for r in rows) / len(rows)
    tr = sum(abs(int(r["r_trx"]) - int(r["e_trx"])) + abs(int(r["r_try"]) - int(r["e_try"]))
             + abs(int(r["r_trz"]) - int(r["e_trz"])) for r in rows) / len(rows)
    return f"{yaw:.0f} / {tr:.0f}"


def end_cues(d: Path, rend: list[dict], eend: list[dict]) -> str:
    """The cues each side rang from its end signal on, each as its vsyncs past
    the results frame (the signal, where no results frame came): `80 +0/+0`
    is the level-up jingle on the results frame on both sides."""
    def anchor(rows: list[dict], clock: str) -> int | None:
        for want in (0xE2, 0xE0, 0xE1, 0xE4):
            for r in rows:
                if int(r["state"]) == want:
                    return int(r[clock])
        return None
    ra, ea = anchor(rend, "vsync"), anchor(eend, "tick")
    if ra is None or ea is None:
        return ""
    rc = [(int(r["id"]), int(r["vsync"]) - ra) for r in read_csv(d / "retail" / "sfx.csv") if int(r["st7"]) >= 0xE0]
    ec = [(int(r["id"]), int(r["tick"]) - ea) for r in read_csv(d / "engine" / "sfx.csv") if int(r["st7"]) >= 0xE0]
    out = []
    for cid, t in rc:
        hit = next((c for c in ec if c[0] == cid), None)
        if hit:
            ec.remove(hit)
        out.append(f"{cid} {t:+d}/{hit[1]:+d}" if hit else f"{cid} {t:+d}/missing")
    out += [f"{cid} extra/{t:+d}" for cid, t in ec]
    return ", ".join(out)


def pose_of(rows: list[dict]) -> str:
    """The win pose a side staged, off its results rows."""
    for r in rows:
        if int(r["state"]) == 0xE2 and int(r["pose"]) > 0:
            return f"0x{int(r['pose']):02X}"
    return "-"


def film_rows(name: str, d: Path) -> list[list[str]]:
    rep = d / "report.json"
    if not rep.exists():
        return [[name, "(no report)", "", "", "", "", "", ""]]
    r = json.loads(rep.read_text())
    snd = r.get("sound") or {}
    out = [[name, "film", str(r["retail_frames"]), str(r["engine_frames"]), f"{r['mean_within']:.3f}",
            "", "", (f"cues {snd['score']:.3f} ({len(snd['matched'])}/{snd['retail_cues']} matched, "
                     f"{len(snd['timing'])} late, {len(snd['missing'])} missing, {len(snd['extra'])} extra)") if snd else ""]]
    rend, eend = read_csv(d / "retail" / "end.csv"), read_csv(d / "engine" / "end.csv")
    cam = read_csv(d / "camera.csv")
    for seg in r["segments"]:
        st = seg["key"].get("State")
        if st not in STATES:
            continue
        rr, er = first_rand(rend, st, "vsync"), first_rand(eend, st, "tick")
        rand = "-" if rr is None or er is None else ("same" if rr[1] == er[1] else "differs")
        mean = seg["mean_within"]
        out.append([name, STATES[st], str(seg["retail_len"] or 0), str(seg["engine_len"] or 0),
                    "-" if mean is None else f"{mean:.3f}", camera_gap(cam, (f"state_0x{st:02X}", f"end:_{STATES[st]}".replace(" ", "_"))), rand,
                    (f"pose {pose_of(rend)}/{pose_of(eend)}; cues {end_cues(d, rend, eend) or 'none'}") if st == 0xE2 else ""])
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--set", type=Path, default=SET, help="film set file (default the committed battle-end set)")
    ap.add_argument("--out", type=Path, required=True, help="one directory a film under here")
    ap.add_argument("--jobs", type=int, default=4, help="retail recordings at once")
    ap.add_argument("--table-only", action="store_true", help="no recording: the table off the cached reports")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--tsv", type=Path, help="also write the rows as TSV here")
    a = ap.parse_args()
    rc = 0
    if not a.table_only:
        cmd = [sys.executable, str(BATCH), str(a.set), "--out", str(a.out), "--jobs", str(a.jobs)]
        if a.no_build:
            cmd.append("--no-build")
        rc = subprocess.run(cmd, cwd=REPO).returncode
    names = [line.split()[0] for line in a.set.read_text().splitlines()
             if line.strip() and not line.lstrip().startswith("#")]
    head = ["film", "state", "retail vsyncs", "engine ticks", "image", "camera yaw / TR gap", "rand at open", "sound, pose (retail/engine)"]
    rows = [row for n in names for row in film_rows(n, a.out / n)]
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(row) + " |")
    if a.tsv:
        a.tsv.write_text("\n".join("\t".join(r) for r in [head] + rows) + "\n")
    return rc


if __name__ == "__main__":
    sys.exit(main())
