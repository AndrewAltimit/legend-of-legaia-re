#!/usr/bin/env python3
"""Does a battle still's loss come from its camera? Move the drawn pose and see.

    LEGAIA_RC_CHILD_LOG=1 scripts/ci/retail-compare.py --images --fresh --filter =LABEL --out RUN
    scripts/ci/still-camera-fit.py RUN LABEL [LABEL ...] [--jobs 8] [--exe BIN] [--rounds 8]

Each label's image child is run again from the command RUN kept beside its frame
(`engine/LABEL.cmd.sh`), under `LEGAIA_DIAG_BATTLE_CAM_NUDGE`, which moves the pose the
captured frame draws by whole units (pitch, yaw, TR x/y/z, focus x/y/z). The search walks
one unit at a time down the summed colour error and prints, per label, the differing
pixels seated, the best nudge found and the differing pixels there.

A still whose count falls to a handful at one nudge has a camera cause, and the nudge names
the pose the display showed. One whose count barely moves has another. It is a probe: it
says where to look, never what to seat, since no word of the state backs a fitted pose.

Reads the retail half of RUN's side-by-side PNGs; keep RUN out of the repository.
"""
import argparse
import concurrent.futures as cf
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

NAMES = ("pitch", "yaw", "tx", "ty", "tz", "fx", "fy", "fz")
ROWS = 224


class Child:
    """One state's image child, run again under a nudge."""

    def __init__(self, run: Path, label: str, exe: str | None, scratch: Path):
        self.label, self.scratch, self.seen = label, scratch, {}
        work = (run / "engine").resolve()
        self.cmd = (work / f"{label}.cmd.sh").read_text().strip()
        self.cmd = re.sub(r"LEGAIA_DIAG_BATTLE_PRIMS='[^']*' ", "", self.cmd)
        if exe:
            self.cmd = re.sub(r"(' )(\S+)( 'play-window')", lambda m: m[1] + exe + m[3], self.cmd)
        self.shot = str(work / f"{label}.png")
        if f"'{self.shot}'" not in self.cmd:
            sys.exit(f"{label}: the kept command takes no screenshot at {self.shot}")
        side = np.asarray(Image.open(run / f"{label}.png").convert("RGB")) >> 3
        self.retail = side[:, : side.shape[1] // 3].astype(int)

    def score(self, nudge: tuple[int, ...]) -> tuple[int, int, str]:
        """`(summed clipped error, differing pixels, the pose printed)`."""
        if nudge in self.seen:
            return self.seen[nudge]
        name = "_".join(str(n) for n in nudge)
        shot = self.scratch / f"{self.label}.{name}.png"
        cmd = self.cmd.replace(f"'{self.shot}'", f"'{shot}'")
        env = dict(os.environ, LEGAIA_DIAG_BATTLE_CAM_NUDGE=",".join(str(n) for n in nudge))
        pose = ""
        for _ in range(4):  # a child can die of libXi's start-up race
            out = subprocess.run(["bash", "-c", cmd], env=env, capture_output=True, text=True)
            pose = next((l for l in reversed(out.stderr.splitlines()) if l.startswith("battle cam:")), "")
            if shot.exists():
                break
        else:
            sys.exit(f"{self.label}: no frame at {nudge}: {out.stderr[-400:]}")
        eng = np.asarray(Image.open(shot).convert("RGB"))[:ROWS] >> 3
        shot.unlink()
        off = np.abs(eng.astype(int) - self.retail[:ROWS]).max(-1)
        self.seen[nudge] = (int(np.minimum(off, 6).sum()), int((off > 0).sum()), pose)
        return self.seen[nudge]


def fit(child: Child, pool: cf.Executor, rounds: int) -> dict:
    at = (0,) * 8
    best = child.score(at)
    start = best
    for _ in range(rounds):
        steps = [at[:k] + (at[k] + s,) + at[k + 1:] for k in range(8) for s in (-1, 1)]
        got = dict(zip(steps, pool.map(child.score, steps)))
        down = sorted((v, n) for n, v in got.items() if v[0] < best[0])
        if not down:
            break
        # The best single step, and the first few good ones taken together.
        tries, sofar, used = [], list(at), set()
        for _, n in down[:5]:
            k = next(i for i in range(8) if n[i] != at[i])
            if k not in used:
                used.add(k)
                sofar[k] = n[k]
                tries.append(tuple(sofar))
        got.update(zip(tries, pool.map(child.score, tries)))
        at, best = min(got.items(), key=lambda t: t[1])
    return {"label": child.label, "seated": start[1], "best": best[1], "nudge": dict(zip(NAMES, at)),
            "pose": start[2], "evals": len(child.seen),
            "near": sorted((v[1], k) for k, v in child.seen.items())[:4]}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("run", type=Path)
    ap.add_argument("labels", nargs="+")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--stills", type=int, default=3, help="stills searched at once")
    ap.add_argument("--rounds", type=int, default=8)
    ap.add_argument("--exe", help="a play-window binary other than the kept command's")
    ap.add_argument("--out", type=Path, help="append one JSON line a still")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory(prefix="still-fit-") as tmp, \
            cf.ThreadPoolExecutor(a.jobs) as pool, cf.ThreadPoolExecutor(a.stills) as outer:
        jobs = [outer.submit(lambda l: fit(Child(a.run, l, a.exe, Path(tmp)), pool, a.rounds), l) for l in a.labels]
        for j in cf.as_completed(jobs):
            r = j.result()
            moved = " ".join(f"{k}{v:+d}" for k, v in r["nudge"].items() if v) or "none"
            print(f"{r['label']}: {r['seated']} -> {r['best']} differing at {moved} ({r['evals']} frames)", flush=True)
            if a.out:
                with open(a.out, "a") as f:
                    f.write(json.dumps(r) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
