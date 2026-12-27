#!/usr/bin/env python3
"""Where in time the films differ from retail: the strips on the site's home page and score page.

The film baselines hold one row of totals a film. This keeps, for each film that differs, a short
strip that says when: the film's length cut into BUCKETS equal parts, one character a part.

    scripts/ci/film-timelines.py --from cutscene=DIR --from cutscene-story=DIR --from motion=DIR \\
        --from battle=DIR --from played-sound=DIR --from pace=DIR      # read finished runs, write the file
    scripts/ci/film-timelines.py --check        # does the committed file still belong to the baselines?
    scripts/ci/film-timelines.py --self-test

`--from SECTION=DIR` reads the output directory of the section's own runner and replaces that
section only, so the full gate's directories can be used with nothing filmed again:

    section          runner                                            one sample     strip shows
    cutscene         cutscene-films.py --out DIR                       a vsync        share of samples whose camera differs
    cutscene-story   cutscene-films.py --set .. --out DIR              a vsync        the same
    motion           motion-films.py --out DIR                         a pass         share of the picture's pixels that differ
    battle           film-strict.py --gate --out DIR (--only the       a frame        the same
                     films below 100%; `--list-battle` prints them)
    played-sound     played-sound-films.py --out DIR                   a second       mean difference in dB
    pace             film-pace.py --out DIR                            a vsync        distance between the two sides in vsyncs

A character is `.` (alike), `1` to `4` (LEVELS below) or `_` (nothing compared yet). A part takes the
worst sample in it, and a part with no sample of its own keeps the one before, as the screen does.

`pace` has no baseline of its own (`film-pace.py` is a report), so its section holds the summary of
every film and is the committed copy the site reads.

`--check` needs no disc. A strip belongs to its baseline row when both are of one recording and their
counts of differing samples are within SLACK. The site leaves out a strip that does not, so an old one
is never shown beside new totals. The check prints each, and fails when a section has more of them
than MISSING allows or the pace section does not cover the battle film sets. It notes when the sources
that price a battle frame changed since the pace section was read.

See docs/tooling/score-distribution.md, "Timelines".
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import importlib.util
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CI = REPO / "scripts" / "ci"
OUT = CI / "film-timelines.json"
BUCKETS = 80
# The upper bound of levels 1, 2 and 3 of each kind of sample; above the last is level 4, and 0 (for
# sound, `SOUND_ALIKE`) is alike. `site/_measures.py` prints these on the page.
LEVELS = {"picture": (0.001, 0.01, 0.05), "camera": (0.25, 0.5, 0.75), "sound": (4.0, 6.0, 10.0), "pace": (3, 9, 30)}
SOUND_ALIKE = 2.5  # `played-sound-films.py`'s WITHIN_DB
KIND = {"cutscene": "camera", "cutscene-story": "camera", "motion": "picture", "battle": "picture",
        "played-sound": "sound", "pace": "pace"}
BASELINES = {"cutscene": "cutscene", "cutscene-story": "cutscene-story", "motion": "motion-films",
             "battle": "film-strict", "played-sound": "played-sound"}
SLACK = (3, 0.05)  # samples, or this share of the baseline's count, whichever is more
MEAN_SLACK = (0.0005, 0.10)  # the same for the mean share of a picture that differs
MISSING = (2, 0.10)  # films of a section whose strip may be left out of the page, or this share of them
PRICE_SOURCES = ("crates/engine-*/src/**/*cost*.rs", "crates/engine-*/src/**/*frame_step*.rs")


def module(name: str):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), CI / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


def level(kind: str, value: float) -> int:
    if value <= (SOUND_ALIKE if kind == "sound" else 0):
        return 0
    return 1 + sum(value > b for b in LEVELS[kind])


def strip(samples: list[tuple[int, float]], kind: str, buckets: int = BUCKETS) -> str:
    """`(time, value)` samples in order as one character a part of the film."""
    if not samples:
        return ""
    first, span = samples[0][0], samples[-1][0] - samples[0][0] + 1
    parts: list[list[float]] = [[] for _ in range(buckets)]
    for t, v in samples:
        parts[min(buckets - 1, (t - first) * buckets // span)].append(v)
    # A film shorter than the strip has samples that cover more than one part.
    out, last = [], None
    for p in parts:
        if p:
            # A camera is off or not on one vsync: its part shows the share of it that is off.
            last = sum(p) / len(p) if kind == "camera" else max(p)
        out.append("_" if last is None else ".1234"[level(kind, last)])
        if p and kind != "camera":
            last = p[-1]
    return "".join(out)


def baseline(section: str) -> dict:
    """A section's baseline rows as `{film: (recording, samples that differ, samples, mean)}`; `mean` is the
    share of the picture that differs, or `None` for the sections without pictures."""
    try:
        doc = json.loads((CI / f"{BASELINES[section]}-baseline.json").read_text())
    except (OSError, ValueError):
        return {}
    films = doc.get("films", doc)
    out = {}
    for name, r in films.items():
        if not isinstance(r, dict):
            continue
        if section.startswith("cutscene"):
            row = r["recording"], r["camera"], r["vsyncs"], None
        elif section == "motion":
            row = r["recording"], r["passes"] - r["identical"], r["passes"], 1 - r["exact"]
        elif section == "battle":
            row = None, r["pairs"] - r["identical"], r["pairs"], 1 - r["exact"]
        else:  # a share of seconds: the film's own length is not in its row
            row = r["recording"], round(1 - r["within"], 3), 1, None
        out[name] = row
    return out


def table(path: Path) -> list[dict]:
    with open(path) as f:
        return list(csv.DictReader(f))


def read_section(section: str, root: Path) -> dict:
    """The strips of every film `root` holds that differs somewhere."""
    if section == "pace":
        return read_pace(root)
    base, out = baseline(section), {}
    cut = module("cutscene-films") if section.startswith("cutscene") else None
    cache = REPO / "captures/film-retail" / section
    for name, (rec, *_) in sorted(base.items()):
        try:
            if cut:
                retail, engine = table(cache / name / "walk_film.csv"), table(root / name / "engine.csv")
                by = {int(r["tick"]): r for r in engine}
                samples = [(int(r["vsync"]), float(any(r[c] != by[int(r["vsync"])][c] for c in cut.CAMERA)))
                           for r in retail if r["mode"] == "3" and int(r["vsync"]) in by]
            elif section == "motion":
                samples = [(int(r["vsync"]), 1 - float(r["exact"])) for r in table(root / name / "scores.csv")]
            elif section == "battle":
                report = next(root.glob(f"*/{name}/report.json"), None)
                if report is None:
                    continue
                pairs = json.loads(report.read_text())["pairs"]
                samples = sorted((p["retail_vsync"], 1 - p["exact"]) for p in pairs
                                 if p["class"] == "Scene" and p.get("exact") is not None)
            else:
                samples = [(at * 60, mad) for at, mad in json.loads((root / name / "seconds.json").read_text())]
        except (OSError, ValueError, KeyError) as e:
            print(f"  [no run] {section} {name}: {e}")
            continue
        kind = KIND[section]
        off = sum(level(kind, v) > 0 for _, v in samples)
        if not off:
            continue
        out[name] = {"recording": rec, "off": off, "of": len(samples),
                     "vsyncs": samples[-1][0] - samples[0][0] + 1, "strip": strip(samples, kind)}
        if kind == "picture":
            out[name]["mean"] = round(sum(v for _, v in samples) / len(samples), 5)
    return out


def pace_sets() -> dict[str, str]:
    """`{film: set}` over the battle film sets `film-pace.py` runs."""
    pace = module("film-pace")
    return {name: s for s in pace.SETS for name, _, _ in pace.film_strict.set_films((s,))}


def price_digest() -> str:
    h = hashlib.sha256()
    for p in sorted({p for g in PRICE_SOURCES for p in REPO.glob(g)}):
        h.update(p.relative_to(REPO).as_posix().encode() + b"\0" + p.read_bytes())
    return h.hexdigest()[:16]


def read_pace(root: Path) -> dict:
    """Every film's summary, and a strip for the ones whose two sides part at all."""
    pace, sets, out = module("film-pace"), pace_sets(), {}
    done = json.loads((root / "pace.json").read_text())
    for name, r in sorted(done.items()):
        if name not in sets:
            continue
        track = pace.drift_track(root / sets[name] / name)
        # `worst` is on the game clock; `wall` counts the waits past a frame's step as well.
        row = {"group": r["group"], "worst": max((d for _, d in track), key=abs, default=0), "wall": r["worst"],
               "length": r["length"], "over": r["over"], "same_turn": r["same_game"]}
        if row["worst"]:
            row["strip"] = strip([(v, abs(d)) for v, d in track], "pace")
        out[name] = row
    return out


def dump(doc: dict) -> str:
    """One line a film, so a refresh reads as the films that moved."""
    lines = ["{", f' "_doc": {json.dumps(doc["_doc"])},', f' "prices": {json.dumps(doc["prices"])},', ' "sections": {']
    secs = sorted(doc["sections"].items())
    for i, (s, films) in enumerate(secs):
        rows = [f"   {json.dumps(f)}: {json.dumps(r, sort_keys=True)}" for f, r in sorted(films.items())]
        lines += [f"  {json.dumps(s)}: {{", ",\n".join(rows), "  }" + ("," if i + 1 < len(secs) else "")]
    return "\n".join(x for x in [*lines, " }", "}"] if x) + "\n"


def strip_problem(section: str, name: str, row: dict | None, want: tuple) -> str | None:
    """Why a film's strip does not belong to its baseline row, or `None`."""
    rec, off, of, mean = want
    if row is None:
        return f"{section} {name}: differs in the baseline and has no timeline" if off else None
    if rec is not None and row["recording"] != rec:
        return f"{section} {name}: the timeline is of another recording"
    have = row["off"] / row["of"] if section == "played-sound" else row["off"]
    room = 0.05 if section == "played-sound" else max(SLACK[0], SLACK[1] * off)
    if abs(have - off) > room or bool(off) != bool(have):
        return f"{section} {name}: the timeline has {round(have, 3)} samples off, the baseline {off}"
    if mean is not None and abs(row["mean"] - mean) > max(MEAN_SLACK[0], MEAN_SLACK[1] * mean):
        return f"{section} {name}: the timeline has {row['mean']:.4f} of the picture off, the baseline {mean:.4f}"
    return None


def load() -> dict:
    try:
        return json.loads(OUT.read_text())
    except (OSError, ValueError):
        return {}


def problems(doc: dict, bases: dict[str, dict], pace_films: set[str]) -> tuple[list[str], list[str]]:
    """`(every strip that does not belong, the findings that fail the check)`."""
    secs, loose, bad = doc.get("sections", {}), [], []
    for s, base in bases.items():
        have = secs.get(s, {})
        mine = [p for n, want in sorted(base.items()) if (p := strip_problem(s, n, have.get(n), want))]
        loose += mine
        differ = sum(off > 0 for _, off, *_ in base.values())
        if len(mine) > max(MISSING[0], MISSING[1] * differ):
            bad.append(f"{s}: {len(mine)} of {differ} films that differ have no timeline of their own")
    have = secs.get("pace", {}).keys()
    bad += [f"pace {n}: in a film set and not measured" for n in sorted(pace_films - have)]
    bad += [f"pace {n}: measured and in no film set" for n in sorted(have - pace_films)]
    return loose, bad


def self_test() -> int:
    assert strip([(0, 0.0), (1, 0.0), (2, 0.5), (3, 0.0)], "picture", 4) == "..4."
    assert strip([(0, 0.0), (4, 0.005)], "picture", 5) == "....2"
    assert strip([(0, 1.0), (1, 0.0), (2, 0.0), (3, 0.0)], "camera", 2) == "2."
    assert strip([(0, 2.5), (60, 2.6), (120, 11.0)], "sound", 3) == ".14"
    assert [level("pace", v) for v in (0, 3, 4, 9, 10, 31)] == [0, 1, 2, 2, 3, 4]
    row = {"recording": "a", "off": 10, "of": 90, "mean": 0.002}
    assert strip_problem("motion", "f", row, ("a", 11, 90, 0.002)) is None
    assert "another recording" in strip_problem("motion", "f", row, ("b", 10, 90, 0.002))
    assert "samples off" in strip_problem("motion", "f", row, ("a", 40, 90, 0.002))
    assert "no timeline" in strip_problem("motion", "f", None, ("a", 1, 90, 0.002))
    assert strip_problem("motion", "f", None, ("a", 0, 90, 0.002)) is None
    assert strip_problem("motion", "f", row, ("a", 0, 90, 0.002)) is not None
    assert "of the picture off" in strip_problem("motion", "f", row, ("a", 10, 90, 0.13))
    doc = {"_doc": "d", "prices": "p", "sections": {"motion": {"f": row}, "pace": {"x": {}}}}
    assert json.loads(dump(doc)) == doc
    assert problems(doc, {"motion": {"f": ("a", 10, 90, 0.002)}}, {"x"}) == ([], [])
    assert len(problems(doc, {"motion": {"f": ("a", 40, 90, 0.002)}}, {"x"})[0]) == 1
    assert problems(doc, {"motion": {"f": ("a", 40, 90, 0.002)}}, {"x"})[1] == []
    many = {f"g{i}": ("a", 40, 90, 0.002) for i in range(5)}
    assert len(problems(doc, {"motion": many}, {"x", "y"})[1]) == 2
    print("[film-timelines] self-test ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--from", dest="sources", action="append", default=[], metavar="SECTION=DIR")
    ap.add_argument("--list-battle", action="store_true", help="the battle films below 100%%, for film-strict.py --only")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.list_battle:
        print(",".join(n for n, (_, off, *_) in sorted(baseline("battle").items()) if off))
        return 0
    doc = load()
    if a.sources:
        doc = {"_doc": "Written by scripts/ci/film-timelines.py from finished film runs; counts and strips only, no retail data.",
               "prices": doc.get("prices", ""), "sections": doc.get("sections", {})}
        for src in a.sources:
            section, _, root = src.partition("=")
            if section not in KIND or not Path(root).is_dir():
                ap.error(f"--from {src}: want one of {', '.join(KIND)} and a directory")
            doc["sections"][section] = read_section(section, Path(root))
            if section == "pace":
                doc["prices"] = price_digest()
            print(f"[film-timelines] {section}: {len(doc['sections'][section])} films")
        OUT.write_text(dump(doc))
    loose, bad = problems(doc, {s: baseline(s) for s in BASELINES}, set(pace_sets()))
    for b in loose[:30] + [f"FAIL {b}" for b in bad[:30]]:
        print(f"  {b}")
    if doc.get("prices") != price_digest():
        print("[film-timelines] note: the sources that price a frame changed since the pace section was read")
    print(f"[film-timelines] {len(loose)} timelines left off the page, {len(bad)} findings that fail"
          + (": film those sets and read the runs with --from (see --help)" if bad else ""))
    return bool(bad) if a.check else 0


if __name__ == "__main__":
    sys.exit(main())
