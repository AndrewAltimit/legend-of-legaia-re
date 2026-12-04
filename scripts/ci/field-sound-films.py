#!/usr/bin/env python3
"""The field sound film set: `walk-film.py --audio` over every film a set names.

    scripts/ci/field-sound-films.py --iso <scratch copy of the disc> --out captures/films/field-sound
    scripts/ci/field-sound-films.py --only korout_to_kor,nivora_intro
    scripts/ci/field-sound-films.py --no-retail            # engine side again, retail cached

Each film's retail side is recorded once into the cache
(`captures/film-retail/field-sound/<name>/`) and linked from the run's folder;
the engine side runs every time. The table is one row a film: the cue pushes
retail made and how many the engine paired, the widest cue offset, then the
music's edges (word, swap, close, attach, first key, side-band request and
acknowledge) the same way, and what either side has alone. `--json` writes the
rows, the shape a baseline proposal takes; nothing here is a gate.
Output is retail-derived: never commit it.
"""
import argparse
import json
import os
import shutil
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/field-sound.txt"
CACHE = REPO / "captures/film-retail/field-sound"
RETAIL_FILES = ("walk_film.csv", "walk_film_actors.csv")


def films(path):
    out = []
    for line in Path(path).read_text().splitlines():
        line = line.split("#")[0].split()
        if len(line) == 4:
            out.append((line[0], line[1], int(line[2]), line[3]))
    return out


def pad_spans(pad, frames):
    """`BTN@FROM+EVERY` to its spans; anything else is spans already."""
    if "@" not in pad:
        return pad
    btn, rest = pad.split("@")
    start, every = (int(v) for v in rest.split("+"))
    return ",".join(f"{v}-{v + 3}:{btn}" for v in range(start, frames, every))


def score(rows, kinds=None):
    """`(retail edges, paired, widest offset, retail-only, engine-only)`."""
    rows = [r for r in rows if kinds is None or r["kind"] in kinds]
    retail = [r for r in rows if r["side"] == "retail"]
    paired = [r for r in retail if r["dt"] is not None]
    widest = max((abs(r["dt"]) for r in paired), default=0)
    return len(retail), len(paired), widest, len(retail) - len(paired), len(rows) - len(retail)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--out", default=str(REPO / "captures/films/field-sound"))
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--cache", default=str(CACHE), help="where the retail films are kept")
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--no-retail", action="store_true", help="never record: a film with no cached retail side is skipped")
    ap.add_argument("--json", help="write every film's rows here")
    a = ap.parse_args()
    only = set(a.only.split(",")) if a.only else None
    out_root = Path(a.out)
    table, doc = [], {}
    for name, state, frames, pad in films(a.set):
        if only and name not in only:
            continue
        out, cache = out_root / name, Path(a.cache) / name
        out.mkdir(parents=True, exist_ok=True)
        cached = (cache / "walk_film.csv").exists()
        if not cached and a.no_retail:
            print(f"[field-sound] {name}: no cached retail film, skipped")
            continue
        if cached:
            for f in RETAIL_FILES:
                if (cache / f).exists():
                    shutil.copyfile(cache / f, out / f)
        report = out / "report.json"
        cmd = ["python3", str(REPO / "scripts/ci/walk-film.py"), state, "--pad", pad_spans(pad, frames),
               "--frames", str(frames), "--audio", "--out", str(out), "--show", "0", "--json", str(report)]
        if a.iso:
            cmd += ["--iso", a.iso]
        if cached:
            cmd.append("--no-retail")
        with open(out / "report.txt", "w") as log:
            subprocess.run(cmd, cwd=REPO, stdout=log, stderr=subprocess.STDOUT, check=False)
        if not cached and (out / "walk_film.csv").exists():
            cache.mkdir(parents=True, exist_ok=True)
            for f in RETAIL_FILES:
                if (out / f).exists():
                    shutil.copyfile(out / f, cache / f)
        if not report.exists():
            print(f"[field-sound] {name}: no report (see {out / 'report.txt'})")
            continue
        rep = json.loads(report.read_text())
        doc[name] = rep
        cues = [dict(r, kind="cue") for r in rep["cues"]]
        heard = ("close", "stop", "attach", "key")
        table.append((name, score(cues), score(rep["music"], heard),
                      score(rep["music"], ("word", "swap", "side", "ack")),
                      score(rep["music"], ("amb_on", "amb_off"))))
    print(f"{'film':16} {'cues R/pair/max/R-only/E-only':32} {'close+stop+attach+key':22} {'word+swap+side+ack':22} {'emitter on+off':16}")
    for name, c, h, w, e in table:
        fmt = lambda s: f"{s[0]}/{s[1]}/{s[2]}/{s[3]}/{s[4]}"
        print(f"{name:16} {fmt(c):32} {fmt(h):22} {fmt(w):22} {fmt(e):16}")
    if a.json:
        Path(a.json).write_text(json.dumps(doc, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
