#!/usr/bin/env python3
r"""The field sound film set: `walk-film.py --audio` over every film a set names.

    scripts/ci/field-sound-films.py --iso <scratch copy of the disc> --out captures/films/field-sound
    scripts/ci/field-sound-films.py --only korout_to_kor,nivora_intro
    scripts/ci/field-sound-films.py --no-retail            # engine side again, retail cached

Each film's retail side is recorded once into the cache
(`captures/film-retail/_w69-field-sound/<name>/`) and linked from the run's folder;
the engine side runs every time. The table is one row a film: the cue pushes
retail made and how many the engine paired, the widest cue offset, then the
music's edges (word, swap, close, attach, first key, side-band request and
acknowledge) the same way, and what either side has alone. `--json` writes the
films' pairings. Output is retail-derived: never commit it.

The set is also a ratchet, held to `scripts/ci/field-sound-baseline.json`:

    scripts/ci/field-sound-films.py --check --out target/field-sound   # engine side, then the baseline
    scripts/ci/field-sound-films.py --propose /tmp/fs.json             # a candidate baseline
    scripts/ci/field-sound-films.py --bless                            # write the committed baseline
    scripts/ci/field-sound-films.py --self-test

`--set`, `--cache` and `--baseline` name another set the same way. The doors'
(`film-sets/door-sound.txt`) is held to `scripts/ci/door-sound-baseline.json`:

    scripts/ci/field-sound-films.py --set scripts/ci/film-sets/door-sound.txt \
        --cache captures/film-retail/door-sound --baseline scripts/ci/door-sound-baseline.json --check

The cutscenes' (`film-sets/cutscene-sound.txt`) reads the cutscene films' own cache the same way
(`--cache captures/film-retail/cutscene --baseline scripts/ci/cutscene-sound-baseline.json`).

A film's row is five groups, and three more where a film has them - `cues` (the cue ring's pushes), `heard` (close,
stop, attach, first key), `word` (track word, swap, side-band request and
acknowledge), `emitter` (a placed emitter's loop on and off) and `cuekey` (the
cue-slot voices keyed, one edge a voice) and `level` (the emitter voices' volume
registers: the vsyncs retail sounds one, those on which the engine's pair is
the same within six vsyncs, and the widest difference in register units;
only on a recording that carries the `av` column) and `score` (the read
position in the score: the vsyncs retail's moves on, those whose event the
engine's reaches, and the widest lag) and `fight` (what is heard from the field's end
through a fight and the return, on a film run with `--fight`) - each with
the edges retail made (`retail`, a property of the recording), how many the
engine paired (`paired`), the widest offset of a pair in vsyncs (`widest`)
and the edges the engine has alone (`engine_only`). `paired` may not fall,
`widest` and `engine_only` may not rise. Every film is owed, and the check
never records: under `--check` a film with no cached recording, no engine
film, an engine film shorter than the set's length, or one that never
reaches a scene the retail film reaches (retail's scene sequence must sit
inside the engine's) fails, and so does a film scored against another
recording than the baseline's (a digest of the retail `walk_film.csv`).
Prints `[skip]` when no recording of the set is on this machine, or the
baseline is not committed. A lower
value needs a `scripts/ci/baseline-loosenings.toml` entry, which
`check-baseline-loosening.py` enforces.
See `docs/tooling/walk-film.md`, "The music's columns".
"""
import argparse
import concurrent.futures
import contextlib
import csv
import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/field-sound.txt"
CACHE = REPO / "captures/film-retail/_w69-field-sound"
BASELINE = REPO / "scripts/ci/field-sound-baseline.json"
RETAIL_FILES = ("walk_film.csv", "walk_film_actors.csv")
# The ratchet's groups: the music edge kinds each scores (`None`: the cue pushes).
GROUPS = {
    "cues": None,
    "heard": ("close", "stop", "attach", "key"),
    "word": ("word", "swap", "side", "ack"),
    "emitter": ("amb_on", "amb_off"),
    "cuekey": ("cuekey",),
}


def films(path):
    out = []
    for line in Path(path).read_text().splitlines():
        line = line.split("#")[0].split()
        if len(line) >= 4:
            out.append((line[0], line[1], int(line[2]), line[3], line[4:]))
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


def scenes(path, clock):
    """`(scene names in the order a film visits them, last clock value)`."""
    seq, last = [], -1
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            if not seq or seq[-1] != r["scene"]:
                seq.append(r["scene"])
            last = int(r[clock])
    return seq, last


def inside(short, long):
    """Whether `short` is a subsequence of `long`."""
    it = iter(long)
    return all(s in it for s in short)


def measure(out, frames, rep):
    """One film's ratcheted row, or `(None, why not)`: the non-vacuity checks
    run here, so a film that never reaches its scene has no row."""
    if not (out / "engine.csv").is_file():
        return None, f"no engine film (see {out / 'report.txt'})"
    rseq, _ = scenes(out / "walk_film.csv", "vsync")
    eseq, last = scenes(out / "engine.csv", "tick")
    if last < frames - 1:
        return None, f"the engine film stops at tick {last} of {frames}"
    if not inside(rseq, eseq):
        return None, f"the engine film never reaches retail's scenes: retail {'>'.join(rseq)}, engine {'>'.join(eseq)}"
    row = {"recording": hashlib.sha1((out / "walk_film.csv").read_bytes()).hexdigest()[:12]}
    for group, kinds in GROUPS.items():
        rows = [dict(r, kind="cue") for r in rep["cues"]] if kinds is None else rep["music"]
        n, paired, widest, _, engine_only = score(rows, kinds)
        row[group] = {"retail": n, "paired": paired, "widest": widest, "engine_only": engine_only}
    lv = rep.get("levels")
    if lv and lv["rows"]:
        row["level"] = {"retail": lv["rows"], "paired": lv["alike"], "widest": lv["widest"], "engine_only": 0}
    if rep.get("fight"):
        n, paired, widest, _, engine_only = score(rep["fight"])
        row["fight"] = {"retail": n, "paired": paired, "widest": widest, "engine_only": engine_only}
    sc = rep.get("score")
    if sc and sc["moves"]:
        row["score"] = {"retail": sc["moves"], "paired": sc["reached"], "widest": sc["widest"], "engine_only": 0}
    return row, ""


def compare(base, got, errors, names):
    """`(failures, rises)` of the measured films against the baseline; every film of the set is owed."""
    failures, rises = [], []
    for name in names:
        g, w = got.get(name), base.get(name)
        if g is None:
            failures.append(f"{name}: {errors.get(name, 'not measured')}")
            continue
        if w is None:
            failures.append(f"{name}: no baseline row")
            continue
        if w.get("recording") and g["recording"] != w["recording"]:
            failures.append(f"{name}: scored against recording {g['recording']}, the baseline holds {w['recording']}")
            continue
        for group in (*GROUPS, "level", "score", "fight"):
            gw, gg = w.get(group), g.get(group)
            if gw is None:
                continue
            if gg is None:
                failures.append(f"{name}/{group}: not measured")
                continue
            for key, up in (("paired", True), ("widest", False), ("engine_only", False)):
                worse = gg[key] < gw[key] if up else gg[key] > gw[key]
                better = gg[key] > gw[key] if up else gg[key] < gw[key]
                line = f"{name}/{group}: {key} {gw[key]} -> {gg[key]} (retail {gg['retail']})"
                if worse:
                    failures.append(line)
                elif better:
                    rises.append(line)
    return failures, rises


def propose(base, got):
    out = json.loads(json.dumps(base))
    for name, g in got.items():
        w = out.get(name)
        if w is None or w.get("recording") != g["recording"]:
            out[name] = json.loads(json.dumps(g))
            continue
        for group in (*GROUPS, "level", "score", "fight"):
            if group not in g:
                continue
            gw, gg = w.setdefault(group, dict(g[group])), g[group]
            gw["retail"] = gg["retail"]
            gw["paired"] = max(gw["paired"], gg["paired"])
            gw["widest"] = min(gw["widest"], gg["widest"])
            gw["engine_only"] = min(gw["engine_only"], gg["engine_only"])
    return dict(sorted(out.items()))


def self_test():
    grp = lambda paired, widest=0, engine_only=0, retail=3: {"retail": retail, "paired": paired, "widest": widest,
                                                             "engine_only": engine_only}
    row = lambda rec="r", **g: {"recording": rec, **{k: g.get(k, grp(3)) for k in GROUPS}}
    base = {"a": row(), "b": row(), "c": row(), "d": row(), "e": row(cues=grp(2, 8, 1))}
    got = {"a": row(cues=grp(2)), "b": row(heard=grp(3, 4)), "c": row("q"), "e": row(cues=grp(3, 5, 0))}
    failures, rises = compare(base, got, {"d": "no engine film"}, ["a", "b", "c", "d", "e", "f"])
    bad = 0
    if [f.split(":")[0] for f in failures] != ["a/cues", "b/heard", "c", "d", "f"]:
        print(f"self-test: failures {failures}")
        bad += 1
    if [r.split(":")[0] for r in rises] != ["e/cues"] * 3:
        print(f"self-test: rises {rises}")
        bad += 1
    p = propose(base, got)
    if p["a"]["cues"]["paired"] != 3 or p["e"]["cues"] != grp(3, 5, 0) or p["c"]["recording"] != "q":
        print(f"self-test: propose {p}")
        bad += 1
    if not inside(["town01"], ["map01", "town01"]) or inside(["map01", "vozz"], ["map01"]):
        print("self-test: scene subsequence")
        bad += 1
    at = lambda extra: recorded(argparse.Namespace(cache="c"), "n", extra)
    if at(["--page", "16"]) != (Path("c/n"), ["--page", "16"]) or \
            at(["--retail", "x/n_1", "--page", "16"]) != (REPO / "captures/film-retail/x/n_1", ["--page", "16"]):
        print("self-test: recorded")
        bad += 1
    bad += self_test_load_edges()
    print("self-test ok" if not bad else f"self-test: {bad} failures")
    return 1 if bad else 0


def self_test_load_edges():
    """walk-film.py's two rules at the end of a load: a cue pushed inside it that the first field
    vsync has cleared is not owed, and a side-band request made on that vsync pairs with the
    engine's a row earlier."""
    spec = importlib.util.spec_from_file_location("walk_film", REPO / "scripts/ci/walk-film.py")
    wf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(wf)
    bad = 0
    head = "mode,word,req,loaded,f_open,f_flags,mv,cv,side_req,side_ack,cues"
    rows = [(3, 7, 7, "-1;-1;-1;-1"), (2, 7, 7, "-1;-1;-1;524"), (2, 7, 7, "-1;-1;9;524"),
            (3, 8, 7, "-1;-1;9;-1"), (3, 8, 8, "-1;-1;-1;-1")]
    with tempfile.TemporaryDirectory() as d, contextlib.redirect_stdout(io.StringIO()):
        out = Path(d)
        (out / "walk_film.csv").write_text(f"vsync,{head}\n" + "".join(
            f"{v},{m},5,1,1,1,1,0x0,0x0,{q},{a},{c}\n" for v, (m, q, a, c) in enumerate(rows, 1)))
        pushes = wf.cue_pushes(out / "walk_film.csv")
        got = {}
        # The engine's request a row early, then one no retail edge asks for.
        for name, asked in (("early", (7, 7, 8, 8)), ("other", (7, 7, 9, 9))):
            (out / "engine.csv").write_text("tick,word,swap,track,playing,mk,ck,mv,cv,fired,side_req,side_ack\n" + "".join(
                f"{t},5,0,5,1,1,0,0x0,0x0,-,{q},7\n" for t, q in enumerate(asked, 1)))
            got[name] = [(r["side"], r["kind"], r["dt"]) for r in wf.report_music(out) if r["kind"] == "side"]
    if pushes != [(3, 9)]:
        print(f"self-test: load pushes {pushes}")
        bad += 1
    if got != {"early": [("retail", "side", -1)], "other": [("retail", "side", None)]}:
        print(f"self-test: load side band {got}")
        bad += 1
    return bad


def recorded(a, name, extra):
    """Where a film's retail side is kept: `--cache`'s folder of its name, or the folder of
    `captures/film-retail` its line names with `--retail`; and the line's other options."""
    if "--retail" not in extra:
        return Path(a.cache) / name, extra
    at = extra.index("--retail")
    return REPO / "captures/film-retail" / extra[at + 1], extra[:at] + extra[at + 2:]


def run_film(a, name, state, frames, pad, extra, out_root):
    """Film one line of the set; `(name, report or None, why not)`."""
    out = out_root / name
    cache, extra = recorded(a, name, extra)
    out.mkdir(parents=True, exist_ok=True)
    cached = (cache / "walk_film.csv").exists()
    if not cached and a.no_retail:
        return name, None, "no cached retail film"
    if cached:
        for f in RETAIL_FILES:
            if (cache / f).exists():
                shutil.copyfile(cache / f, out / f)
    report = out / "report.json"
    # A report left by an earlier run would answer for a film that no longer records.
    report.unlink(missing_ok=True)
    (out / "engine.csv").unlink(missing_ok=True)
    cmd = [sys.executable, str(REPO / "scripts/ci/walk-film.py"), state, "--pad", pad_spans(pad, frames),
           "--frames", str(frames), "--audio", "--out", str(out), "--show", "0", "--json", str(report), *extra]
    if a.iso:
        cmd += ["--iso", a.iso]
    if cached:
        cmd.append("--no-retail")
    env = dict(os.environ)
    if a.play_cost:
        env["LEGAIA_RC_NO_COST_ANCHOR"] = "1"
    with open(out / "report.txt", "w") as log:
        subprocess.run(cmd, cwd=REPO, stdout=log, stderr=subprocess.STDOUT, check=False, env=env)
    if not cached and (out / "walk_film.csv").exists():
        cache.mkdir(parents=True, exist_ok=True)
        for f in RETAIL_FILES:
            if (out / f).exists():
                shutil.copyfile(out / f, cache / f)
    if not report.exists():
        return name, None, f"no report (see {out / 'report.txt'})"
    return name, json.loads(report.read_text()), ""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--out", default=str(REPO / "captures/films/field-sound"))
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--cache", default=str(CACHE), help="where the retail films are kept")
    ap.add_argument("--baseline", default=str(BASELINE), help="the set's committed baseline")
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--no-retail", action="store_true", help="never record: a film with no cached retail side is skipped")
    ap.add_argument("--jobs", type=int, default=4, help="engine films at once (headless)")
    ap.add_argument("--json", help="write every film's pairings here")
    ap.add_argument("--check", action="store_true", help="never record; fail below the baseline or on an owed film")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--bless", action="store_true", help="write the committed baseline (the better of it and the measurement)")
    ap.add_argument("--play-cost", action="store_true",
                    help="run the frame-cost model on its own price, as play does, instead of anchored on the "
                         "state's measured frames; a baseline names the run it holds (`play_cost`) and "
                         "is checked against that one alone")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    baseline = Path(a.baseline)
    label = baseline.stem.removesuffix("-baseline") + "-films"
    if a.propose and Path(a.propose).resolve() == baseline.resolve():
        sys.exit("--propose writes a candidate; --bless writes the committed baseline")
    ratchet = a.check or a.propose or a.bless
    if ratchet:
        a.no_retail = True
    if a.check and not baseline.exists():
        print(f"[skip] {baseline.name} is not committed; --propose writes a candidate")
        return 0
    committed = json.loads(baseline.read_text()) if ratchet and baseline.exists() else {"films": {}}
    # A baseline names the run its rows were taken on; the other run's rows are no better or worse.
    holds_play = bool(committed.get("play_cost"))
    if holds_play != a.play_cost and committed["films"]:
        if a.check:
            ap.error(f"{baseline.name} holds the {'--play-cost' if holds_play else 'anchored'} runs")
        committed = {"films": {}}
    only = set(a.only.split(",")) if a.only else None
    todo = [f for f in films(a.set) if not only or f[0] in only]
    names = [f[0] for f in todo]
    if ratchet:
        cached = [f[0] for f in todo if (recorded(a, f[0], f[4])[0] / "walk_film.csv").is_file()]
        if not cached:
            print(f"[skip] none of {Path(a.set).name}'s {len(names)} recordings is on this machine ({a.cache})")
            return 0
    out_root = Path(a.out)
    doc, rows, errors = {}, {}, {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, a.jobs)) as pool:
        jobs = [pool.submit(run_film, a, name, state, frames, pad, extra, out_root)
                for name, state, frames, pad, extra in todo]
        for f in concurrent.futures.as_completed(jobs):
            name, rep, why = f.result()
            if rep is None:
                print(f"[field-sound] {name}: {why}, skipped")
                errors[name] = why
                continue
            doc[name] = rep
            frames = next(t[2] for t in todo if t[0] == name)
            row, why = measure(out_root / name, frames, rep)
            if row is None:
                errors[name] = why
            else:
                rows[name] = row
    print(f"{'film':16} {'cues R/pair/max/R-only/E-only':32} {'close+stop+attach+key':22} {'word+swap+side+ack':22} {'emitter on+off':16} {'cue voices keyed':16} {'score position':16} {'emitter levels':16}")
    for name in names:
        if name not in doc:
            continue
        rep = doc[name]
        cues = [dict(r, kind="cue") for r in rep["cues"]]
        fmt = lambda s: f"{s[0]}/{s[1]}/{s[2]}/{s[3]}/{s[4]}"
        print(f"{name:16} {fmt(score(cues)):32} {fmt(score(rep['music'], GROUPS['heard'])):22} "
              f"{fmt(score(rep['music'], GROUPS['word'])):22} {fmt(score(rep['music'], GROUPS['emitter'])):16} "
              f"{fmt(score(rep['music'], GROUPS['cuekey'])):16} "
              + (f"{sc['reached']}/{sc['moves']}/{sc['widest']}" if (sc := rep.get("score")) else "-").ljust(17)
              + (f"{lv['alike']}/{lv['rows']} over {lv['levels']}, widest {lv['widest']}"
                 if (lv := rep.get("levels")) and lv["rows"] else "-")
              + (f"  fight {fmt(score(rep['fight']))}" if rep.get("fight") else ""))
    if a.json:
        Path(a.json).write_text(json.dumps(doc, indent=1) + "\n")
    if not ratchet:
        return 0
    full = committed["films"]
    base = {k: v for k, v in full.items() if k in names}
    failures, rises = compare(base, rows, errors, names)
    print(f"[{label}] {len(rows)} of {len(names)} films measured, {len(base)} baselined; "
          f"{len(failures)} below baseline or owed, {len(rises)} above")
    for line in failures:
        print(f"  [below] {line}")
    for line in rises:
        print(f"  [above] {line}")
    if a.propose or a.bless:
        target = baseline if a.bless else Path(a.propose)
        found = ({"play_cost": True} if a.play_cost else {}) | {"films": propose(full, rows)}
        target.write_text(json.dumps(found, indent=2) + "\n")
        print(f"[{'bless' if a.bless else 'propose'}] {target}")
    return 1 if (a.check and failures) else 0


if __name__ == "__main__":
    raise SystemExit(main())
