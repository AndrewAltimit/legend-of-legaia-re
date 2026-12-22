#!/usr/bin/env python3
"""The minigame sound film set: `minigame-film.py --voices` over every film a set names.

    scripts/ci/minigame-sound-films.py --iso <scratch copy of the disc> --out captures/films/minigame-sound
    scripts/ci/minigame-sound-films.py --only baka,hub --no-retail   # engine side again, retail cached

A minigame makes its sounds through three doors, and a film pairs each in order: the cue ring's
stores (`cues`), the overlay's own voice keys and releases (`voices`) and the CD-XA clip starts
(`clips`, the announcers). The engine side runs behind the hosts' audio director, so a cue that
came due and started no voice is counted too (`silent`).

Each film's retail side is recorded once into the cache
(`captures/film-retail/minigame-sound/<name>/`); the engine side runs every time. The table is one
row a film: per channel the calls retail made, how many the engine paired in order, how far the
pairs' vsync offsets spread about the film's own, and the calls the engine has alone.

The set is also a ratchet, held to `scripts/ci/minigame-sound-baseline.json`:

    scripts/ci/minigame-sound-films.py --check --out target/minigame-sound   # engine side, then the baseline
    scripts/ci/minigame-sound-films.py --propose /tmp/ms.json                # a candidate baseline
    scripts/ci/minigame-sound-films.py --self-test

`paired` may not fall; `spread`, `engine_only` and `silent` may not rise. Every film is owed under
`--check`: one with no cached recording, no engine film or another recording than the baseline's
fails. A film whose recording logs the music carries a fourth channel, `track`: the field track's
starts and stops, whose `spread` is the widest offset on the film's own clock (its cues'), so the
way back to the field is held to retail's load. Prints `[skip]` when no recording of the set is on this machine. Output is retail-derived:
never commit it. See docs/tooling/minigame-film.md, "The sound set".
"""
import argparse
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/minigame-sound.txt"
CACHE = REPO / "captures/film-retail/minigame-sound"
BASELINE = REPO / "scripts/ci/minigame-sound-baseline.json"
RETAIL = "minigame_film.csv"
CHANNELS = ("cues", "voices", "clips")
TRACK = "track"
KEYS = (("paired", True), ("spread", False), ("engine_only", False))


def films(path):
    out = []
    for line in Path(path).read_text().splitlines():
        f = shlex.split(line.split("#")[0])
        if f:
            name, state, kind, frames, pad, *extra = f
            out.append((name, state, kind, int(frames), pad, extra))
    return out


def pad_spans(pad, frames):
    """A pad column's spans: `-` is none, and each comma item is a `A-B:BTN`
    span or a `B1/B2/..@FROM+EVERY` train."""
    out = []
    for item in pad.split(",") if pad != "-" else []:
        if "@" not in item:
            out.append(item)
            continue
        btns, rest = item.split("@")
        btns = btns.split("/")
        start, every = (int(v) for v in rest.split("+"))
        out += [f"{v}-{v + 3}:{btns[i % len(btns)]}" for i, v in enumerate(range(start, frames, every))]
    return ",".join(out)


def run_film(a, film, out_root):
    name, state, kind, frames, pad, extra = film
    out, cache = out_root / name, Path(a.cache) / name
    out.mkdir(parents=True, exist_ok=True)
    cached = (cache / RETAIL).is_file()
    if not cached and a.no_retail:
        return None, "no cached retail film"
    if cached:
        shutil.copyfile(cache / RETAIL, out / RETAIL)
    for stale in ("engine.csv", "film-sound.json"):
        (out / stale).unlink(missing_ok=True)
    cmd = [sys.executable, str(REPO / "scripts/ci/minigame-film.py"), state, "--set", kind, "--frames", str(frames),
           "--voices", "--show", "0", "--out", str(out), f"--pad={pad_spans(pad, frames)}", *extra]
    if a.iso:
        cmd += ["--iso", a.iso]
    if cached:
        cmd.append("--no-retail")
    if a.retail_only:
        cmd.append("--no-engine")
    with open(out / "report.txt", "w") as log:
        subprocess.run(cmd, cwd=REPO, stdout=log, stderr=subprocess.STDOUT, check=False)
    if not cached and (out / RETAIL).is_file():
        cache.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(out / RETAIL, cache / RETAIL)
    if a.retail_only:
        return None, "recorded" if (cache / RETAIL).is_file() else "the recording failed"
    rep = out / "film-sound.json"
    if not rep.is_file():
        return None, f"no report (see {out / 'report.txt'})"
    # A replay writes a row a game frame, labelled with the retail vsync it ends on.
    last = int(open(out / "engine.csv").read().rsplit("\n", 2)[-2].split(",")[0])
    if last < frames - 12:
        return None, f"the engine film stops at vsync {last} of {frames}"
    sound = json.loads(rep.read_text())
    # A recording or an engine binary without a channel's column is not a channel of no calls.
    if missing := [c for c in CHANNELS if c not in sound]:
        return None, f"no {' / '.join(missing)} on one side (see {out / 'report.txt'})"
    row = {"recording": hashlib.sha1((out / RETAIL).read_bytes()).hexdigest()[:12]}
    for c in CHANNELS:
        s = sound[c]
        row[c] = {"retail": s["retail"], "paired": s["paired"], "spread": s["spread"],
                  "engine_only": s["engine"] - s["paired"]}
    if TRACK in sound:
        s = sound[TRACK]
        row[TRACK] = {"retail": s["retail"], "paired": s["paired"], "spread": s["spread"],
                      "engine_only": s["engine"] - s["paired"]}
    row["silent"] = sound["silent"]
    return row, ""


def compare(base, got, errors, names):
    """`(failures, rises)` against the baseline; every film of the set is owed."""
    failures, rises = [], []
    for name in names:
        g, w = got.get(name), base.get(name)
        if g is None or w is None or g["recording"] != w["recording"]:
            failures.append(f"{name}: " + (errors.get(name, "not measured") if g is None else "no baseline row"
                            if w is None else f"recording {g['recording']}, the baseline holds {w['recording']}"))
            continue
        if TRACK in w and TRACK not in g:
            failures.append(f"{name}/{TRACK}: not measured")
        held = (*CHANNELS, *(c for c in (TRACK,) if c in w and c in g))
        moved = [(f"{name}/{c}: {k}", w[c][k], g[c][k], up) for c in held for k, up in KEYS]
        moved.append((f"{name}: silent", w["silent"], g["silent"], False))
        for what, was, now, up in moved:
            if now != was:
                (rises if (now > was) == up else failures).append(f"{what} {was} -> {now}")
    return failures, rises


def propose(base, got):
    """Each measured film at the better of its baseline and its measurement."""
    out = json.loads(json.dumps(base))
    for name, g in got.items():
        w = out.get(name)
        if w is not None and w["recording"] == g["recording"]:
            for c in (*CHANNELS, *(c for c in (TRACK,) if c in w and c in g)):
                for k, up in KEYS:
                    g[c][k] = (max if up else min)(g[c][k], w[c][k])
            g["silent"] = min(g["silent"], w["silent"])
        out[name] = g
    return dict(sorted(out.items()))


def self_test():
    def row(rec="r", silent=0, **c):
        blank = dict(retail=3, paired=3, spread=0, engine_only=0)
        return {"recording": rec, "silent": silent, **{k: {**blank, **c.get(k, {})} for k in CHANNELS}}
    base = {"a": row(), "b": row(), "c": row(), "d": row(), "e": row(cues={"paired": 2, "spread": 4})}
    left = dict(row(), track=dict(retail=1, paired=1, spread=2, engine_only=0))
    early = dict(left, track=dict(left["track"], spread=308))
    gone = [compare({"g": left}, {"g": g}, {}, ["g"])[0] for g in (left, early, row())]
    got = {"a": row(cues={"paired": 2}), "b": row(silent=1), "c": row("q"), "e": row(cues={"spread": 5})}
    failures, rises = compare(base, got, {}, list("abcdef"))
    ok = [f.split(":")[0] for f in failures] == ["a/cues", "b", "c", "d", "e/cues", "f"]
    ok &= [r.split(":")[0] for r in rises] == ["e/cues"]
    ok &= gone == [[], ["g/track: spread 2 -> 308"], ["g/track: not measured"]]
    p = propose(base, json.loads(json.dumps(got)))
    ok &= p["a"]["cues"]["paired"] == 3 and p["e"]["cues"]["spread"] == 4 and p["c"]["recording"] == "q"
    ok &= pad_spans("1-4:C,A/B@10+5", 25) == "1-4:C,10-13:A,15-18:B,20-23:A" and pad_spans("-", 9) == ""
    print("self-test ok" if ok else f"self-test failed: {failures} {rises} {p}")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--out", default=str(REPO / "captures/films/minigame-sound"))
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--cache", default=str(CACHE), help="where the retail films are kept")
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--no-retail", action="store_true", help="never record")
    ap.add_argument("--retail-only", action="store_true", help="record what is missing, run no engine")
    ap.add_argument("--check", action="store_true", help="never record; fail below the baseline or on an owed film")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.propose and Path(a.propose).resolve() == BASELINE.resolve():
        sys.exit("--propose writes a candidate, never the committed baseline")
    a.no_retail |= bool(a.check or a.propose)
    if a.check and not BASELINE.exists():
        print(f"[skip] {BASELINE.name} is not committed; --propose writes a candidate")
        return 0
    only = set(a.only.split(",")) if a.only else None
    todo = [f for f in films(a.set) if not only or f[0] in only]
    if only and (unknown := only - {f[0] for f in todo}):
        sys.exit(f"--only names no film of {Path(a.set).name}: {', '.join(sorted(unknown))}")
    if a.no_retail and not any((Path(a.cache) / f[0] / RETAIL).is_file() for f in todo):
        print(f"[skip] none of {Path(a.set).name}'s {len(todo)} recordings is on this machine ({a.cache})")
        return 0
    rows, errors = {}, {}
    print(f"{'film':14} " + " ".join(f"{c + ' R/pair/spread/E-only':28}" for c in (*CHANNELS, TRACK)) + " silent")
    for film in todo:
        row, why = run_film(a, film, Path(a.out).resolve())
        if row is None:
            errors[film[0]] = why
            print(f"{film[0]:14} {why}", flush=True)
            continue
        rows[film[0]] = row
        cell = lambda s: f"{s['retail']}/{s['paired']}/{s['spread']}/{s['engine_only']}"
        print(f"{film[0]:14} " + " ".join(f"{cell(row[c]) if c in row else '-':28}" for c in (*CHANNELS, TRACK)) + f" {row['silent']}", flush=True)
    if not (a.check or a.propose):
        return 0
    full = json.loads(BASELINE.read_text())["films"] if BASELINE.exists() else {}
    names = [f[0] for f in todo]
    failures, rises = compare({k: v for k, v in full.items() if k in names}, rows, errors, names)
    print(f"[minigame-sound-films] {len(rows)} of {len(names)} films measured; {len(failures)} below baseline or "
          f"owed, {len(rises)} above")
    for tag, lines in (("below", failures), ("above", rises)):
        for line in lines:
            print(f"  [{tag}] {line}")
    if a.propose:
        Path(a.propose).write_text(json.dumps({"films": propose(full, rows)}, indent=2) + "\n")
        print(f"[propose] {a.propose}")
    return 1 if (a.check and failures) else 0


if __name__ == "__main__":
    raise SystemExit(main())
