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

The films are also a ratchet, held to `scripts/ci/battle-end-baseline.json`:

    scripts/ci/battle-end-films.py --out DIR --check             # the cached reports against the baseline
    scripts/ci/battle-end-films.py --gate --out target/battle-end # the full gate's step: engine side, then the check
    scripts/ci/battle-end-films.py --out DIR --propose /tmp/be.json
    scripts/ci/battle-end-films.py --out DIR --bless              # write the committed baseline
    scripts/ci/battle-end-films.py --self-test

A film's row holds its image mean, cue score and matched cues, and each
battle-end state's row (a state counts from the Done band, where both sides'
`end.csv` starts: an end gate the retail recording passes in a round it plays
out before the film's action opens is not one) whether the engine reached the state, the gap between
its length on the two sides (`|engine ticks - retail vsyncs|`), whether the two
`rand()` words agree where it opens, and its image mean. A cue, match, reach or
rand that falls fails `--check`, as does a gap that grows; an image mean fails
only when it falls more than `IMAGE_TOLERANCE` (the picture moves a little with
any engine change, the rest does not). Every film of the set is owed: a film
with no report, a baselined state the film never reaches, or a report scored
against another recording than the baseline's (a digest of the retail
`end.csv`) fails. `--gate` films the set engine side only against the cached
recordings (`--cache`, default `captures/film-retail/_w69-battle-end/<film>/retail`)
and prints `[skip]` when none is on this machine. `--propose` writes a
candidate, each row at the better of baseline and measurement; `--bless`
writes the same to the committed file. A lower value needs a
`scripts/ci/baseline-loosenings.toml` entry, which `check-baseline-loosening.py`
enforces.
See `docs/tooling/cast-sequence-oracle.md`, "The battle-end films".
"""

import argparse
import csv
import hashlib
import json
import os
import shlex
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts" / "ci" / "film-sets" / "battle-end.txt"
BATCH = REPO / "scripts" / "ci" / "cast-sequence-batch.py"
BASELINE = REPO / "scripts" / "ci" / "battle-end-baseline.json"
CACHE = REPO / "captures" / "film-retail" / "_w69-battle-end"
PROFILE = "release-test"
# How far a state's or a film's image mean may fall before `--check` fails.
IMAGE_TOLERANCE = 0.002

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


def entries(rows: list[dict], state: int) -> int:
    """How many times an `end.csv` enters `state` (its runs)."""
    n, prev = 0, None
    for r in rows:
        st = int(r["state"])
        n += st == state and prev != state
        prev = st
    return n


def lead_in(segments: list[dict], rend: list[dict], eend: list[dict]) -> set[int]:
    """The indices of the report's battle-end-state segments that fall ahead of
    the end log: a round-loop end gate `0x5A` the retail recording passes
    through before the film's own action opens (a capture that plays its
    saved round out first) is not a battle end, and the engine side, which
    records from the action's begin, never reaches it. `end.csv` on both
    sides starts at the Done band, so a state keeps as many segments as the
    longer of the two logs enters it, counted from the film's end."""
    keep = {st: max(entries(rend, st), entries(eend, st)) for st in STATES}
    skip, seen = set(), {}
    for i in reversed(range(len(segments))):
        st = segments[i]["key"].get("State")
        if st not in STATES:
            continue
        seen[st] = seen.get(st, 0) + 1
        if seen[st] > keep[st] and (rend or eend):
            skip.add(i)
    return skip


def camera_gaps(cam: list[dict], name: tuple[str, ...]) -> tuple[int, int] | None:
    """Mean |yaw| and |TR| distance between the paired cameras of one state's
    rows, rounded: the battle camera in the fight, the field camera past it
    (both sides write the same globals, pitch / yaw `0x8007B790/92` and the
    eye trio `0x800840B8..C0`)."""
    rows = [r for r in cam if r["key"] in name]
    if not rows:
        return None
    def wrap(d: int) -> int:
        d %= 4096
        return min(d, 4096 - d)
    yaw = sum(wrap(int(r["r_yaw"]) - int(r["e_yaw"])) for r in rows) / len(rows)
    tr = sum(abs(int(r["r_trx"]) - int(r["e_trx"])) + abs(int(r["r_try"]) - int(r["e_try"]))
             + abs(int(r["r_trz"]) - int(r["e_trz"])) for r in rows) / len(rows)
    return round(yaw), round(tr)


def camera_names(st: int) -> tuple[str, str]:
    """The keys of `camera.csv` rows that belong to battle-end state `st`."""
    return f"state_0x{st:02X}", f"end:_{STATES[st]}".replace(" ", "_")


def camera_gap(cam: list[dict], name: tuple[str, ...]) -> str:
    """[`camera_gaps`] as the table prints it."""
    g = camera_gaps(cam, name)
    return "-" if g is None else f"{g[0]} / {g[1]}"


# The states whose camera rows are not held: the return load draws black
# while retail's field init walks the globals through its reset values.
UNHELD_CAMERA = {0xE8}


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
    skip = lead_in(r["segments"], rend, eend)
    for i, seg in enumerate(r["segments"]):
        st = seg["key"].get("State")
        if st not in STATES or i in skip:
            continue
        rr, er = first_rand(rend, st, "vsync"), first_rand(eend, st, "tick")
        rand = "-" if rr is None or er is None else ("same" if rr[1] == er[1] else "differs")
        mean = seg["mean_within"]
        out.append([name, STATES[st], str(seg["retail_len"] or 0), str(seg["engine_len"] or 0),
                    "-" if mean is None else f"{mean:.3f}", camera_gap(cam, camera_names(st)), rand,
                    (f"pose {pose_of(rend)}/{pose_of(eend)}; cues {end_cues(d, rend, eend) or 'none'}") if st == 0xE2 else ""])
    return out


def state_key(st: int) -> str:
    """A battle-end state's baseline key: its table name, spaces as underscores."""
    return STATES[st].replace(" ", "_")


def recording_digest(d: Path) -> str:
    """A short digest of the retail side's battle-end log: which recording a
    film was scored against, without carrying it."""
    log = d / "retail" / "end.csv"
    return hashlib.sha1(log.read_bytes()).hexdigest()[:12] if log.is_file() else ""


def uncued_films(set_path: Path) -> set[str]:
    """The films whose cue row is not held: a granted flee (`--run-away`).
    Its film opens on the grant, so it has no strike to pair a cue on, and
    no cue rings between the grant and the field on either side: retail's
    cues are the round its recording plays out ahead of the grant, which the
    engine side does not record, and both sides' field steps after the
    return, which are the child's own walk (`rugi_flee` reads `0/13`)."""
    out = set()
    for line in set_path.read_text().splitlines():
        body = shlex.split(line.split("#", 1)[0])
        if body and "--run-away" in body[1:]:
            out.add(body[0])
    return out


def measure(d: Path, cued: bool = True) -> tuple[dict | None, str]:
    """One film's ratcheted figures off its report, or `(None, why not)`;
    with `cued` off, no cue row ([`uncued_films`])."""
    rep = d / "report.json"
    if not rep.is_file():
        return None, "no report (the film did not record or did not score)"
    r = json.loads(rep.read_text())
    if not r.get("retail_frames") or not r.get("engine_frames"):
        return None, f"an empty side (retail {r.get('retail_frames')} frames, engine {r.get('engine_frames')})"
    rend, eend = read_csv(d / "retail" / "end.csv"), read_csv(d / "engine" / "end.csv")
    cam = read_csv(d / "camera.csv")
    states: dict[str, dict] = {}
    skip = lead_in(r["segments"], rend, eend)
    for i, seg in enumerate(r["segments"]):
        st = seg["key"].get("State")
        if st not in STATES or i in skip:
            continue
        rl, el = seg["retail_len"] or 0, seg["engine_len"] or 0
        row = {"retail": rl, "reached": 1 if el > 0 else 0, "gap": abs(el - rl)}
        rr, er = first_rand(rend, st, "vsync"), first_rand(eend, st, "tick")
        if rr is not None and er is not None:
            row["rand"] = 1 if rr[1] == er[1] else 0
        if seg["mean_within"] is not None:
            row["image"] = round(float(seg["mean_within"]), 4)
        if st not in UNHELD_CAMERA and (gaps := camera_gaps(cam, camera_names(st))) is not None:
            row["cam_yaw"], row["cam_tr"] = gaps
        # A state a film enters twice (an end gate on each side of a wipe's
        # loss window) keeps a row an entry, in segment order.
        key, n = state_key(st), 2
        while key in states:
            key, n = f"{state_key(st)}_{n}", n + 1
        states[key] = row
    if not states:
        return None, "no battle-end state on either side (the film never reached the fight's end)"
    got = {"recording": recording_digest(d), "image": round(float(r["mean_within"]), 4), "states": states}
    snd = r.get("sound") or {}
    if cued and snd.get("score") is not None:
        got |= {"cue": round(float(snd["score"]), 4), "matched": len(snd.get("matched") or []),
                "retail_cues": int(snd.get("retail_cues") or 0)}
    return got, ""


def compare(base: dict[str, dict], films: dict[str, dict], errors: dict[str, str],
            names: list[str], uncued: set[str] = frozenset()) -> tuple[list[str], list[str]]:
    """`(failures, rises)` of the measured films against the baseline. Every
    film of the set is owed: no report, no baseline row or another recording
    than the baseline's is a failure."""
    failures, rises = [], []
    for name in names:
        got, want = films.get(name), base.get(name)
        if got is None:
            failures.append(f"{name}: {errors.get(name, 'not measured')}")
            continue
        if want is None:
            failures.append(f"{name}: no baseline row")
            continue
        if want.get("recording") and got["recording"] != want["recording"]:
            failures.append(f"{name}: scored against recording {got['recording'] or '?'}, the baseline holds {want['recording']}")
            continue
        for key in ("cue", "matched"):
            if name in uncued:
                continue
            if key in want and got.get(key, -1) < want[key]:
                failures.append(f"{name}: {key} {want[key]} -> {got.get(key, 'none')}")
            elif key in want and got[key] > want[key]:
                rises.append(f"{name}: {key} {want[key]} -> {got[key]}")
        if got["image"] < want["image"] - IMAGE_TOLERANCE:
            failures.append(f"{name}: image {want['image']:.4f} -> {got['image']:.4f}")
        for st, w in want["states"].items():
            g = got["states"].get(st)
            if g is None:
                failures.append(f"{name}/{st}: the film never reaches the state")
                continue
            for key in ("reached", "rand"):
                if key in w and g.get(key, -1) < w[key]:
                    failures.append(f"{name}/{st}: {key} {w[key]} -> {g.get(key, 'none')}")
                elif key in w and g[key] > w[key]:
                    rises.append(f"{name}/{st}: {key} {w[key]} -> {g[key]}")
            if g["gap"] > w["gap"]:
                failures.append(f"{name}/{st}: length gap {w['gap']} -> {g['gap']} (retail {g['retail']})")
            elif g["gap"] < w["gap"]:
                rises.append(f"{name}/{st}: length gap {w['gap']} -> {g['gap']}")
            if "image" in w and g.get("image", -1.0) < w["image"] - IMAGE_TOLERANCE:
                failures.append(f"{name}/{st}: image {w['image']:.4f} -> {g.get('image', float('nan')):.4f}")
            # The paired cameras' distance, where the baseline holds it.
            for key, what in (("cam_yaw", "camera yaw gap"), ("cam_tr", "camera TR gap")):
                if key not in w:
                    continue
                if g.get(key, 1 << 30) > w[key]:
                    failures.append(f"{name}/{st}: {what} {w[key]} -> {g.get(key, 'none')}")
                elif g[key] < w[key]:
                    rises.append(f"{name}/{st}: {what} {w[key]} -> {g[key]}")
    return failures, rises


def propose(base: dict[str, dict], films: dict[str, dict]) -> dict[str, dict]:
    """Each measured film at the better of baseline and measurement; a film on
    another recording takes its measurement whole. A film measured with no
    cue row (an uncued film) drops the baseline's."""
    out = json.loads(json.dumps(base))
    for name, got in films.items():
        want = out.get(name)
        if want is not None and "cue" not in got:
            for key in ("cue", "matched", "retail_cues"):
                want.pop(key, None)
        if want is None or want.get("recording") != got["recording"]:
            out[name] = json.loads(json.dumps(got))
            continue
        for key in ("cue", "matched", "image"):
            if key in got:
                want[key] = max(want.get(key, got[key]), got[key])
        if "retail_cues" in got:
            want["retail_cues"] = got["retail_cues"]
        for st, g in got["states"].items():
            w = want["states"].setdefault(st, dict(g))
            w["retail"] = g["retail"]
            w["gap"] = min(w["gap"], g["gap"])
            for key in ("reached", "rand", "image"):
                if key in g:
                    w[key] = max(w.get(key, g[key]), g[key])
            for key in ("cam_yaw", "cam_tr"):
                if key in g:
                    w[key] = min(w.get(key, g[key]), g[key])
    return dict(sorted(out.items()))


def gate_set(set_path: Path, cache: Path, out: Path) -> tuple[Path | None, int]:
    """The set with each film's cached recording named (`--retail-from`), written
    under `out`. `(None, 0)` when no recording of the set is on this machine (a
    skip), `(None, 1)` when only some are or the state reader is missing."""
    lines, missing = [], []
    for line in set_path.read_text().splitlines():
        body = line.split("#", 1)[0].strip()
        if not body:
            continue
        name = shlex.split(body)[0]
        src = cache / name / "retail"
        if not (src / "done.txt").is_file():
            missing.append(f"{name}: {src}")
        lines.append(f"{body} --retail-from {shlex.quote(str(src))}")
    if len(missing) == len(lines):
        print(f"[skip] none of {set_path.name}'s {len(lines)} recordings is on this machine ({cache})")
        return None, 0
    for m in missing:
        print(f"  [missing recording] {m}")
    reader = REPO / "target" / PROFILE / "pcsxr-state"
    if not reader.is_file():
        print(f"  [missing] {reader} (cargo build -p psx-pcsx-redux --profile {PROFILE} --bin pcsxr-state)")
        return None, 1
    if missing:
        return None, 1
    out.mkdir(parents=True, exist_ok=True)
    gate = out / "gate-set.txt"
    gate.write_text("\n".join(lines) + "\n")
    return gate, 0


def self_test() -> int:
    st = lambda rl, reached, gap, rand=1, image=1.0: {"retail": rl, "reached": reached, "gap": gap, "rand": rand, "image": image}
    base = {
        "a": {"recording": "r", "image": 0.97, "cue": 1.0, "matched": 4, "retail_cues": 4,
              "states": {"results_hold": st(256, 1, 0), "field": st(181, 1, 0, 0, 0.9)}},
        "b": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 2)}},
        "c": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 0)}},
        "d": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 0)}},
        "e": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 0), "field": st(181, 1, 0)}},
    }
    films = {
        # a: within the image tolerance, the field's rand now agrees.
        "a": {"recording": "r", "image": 0.969, "cue": 1.0, "matched": 4, "retail_cues": 4,
              "states": {"results_hold": st(256, 1, 0, 1, 0.999), "field": st(181, 1, 0, 1, 0.9)}},
        # b: the gap grows.
        "b": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 3)}},
        # c: another recording.
        "c": {"recording": "q", "image": 0.97, "states": {"results_hold": st(256, 1, 0)}},
        # e: never reaches the field.
        "e": {"recording": "r", "image": 0.97, "states": {"results_hold": st(256, 1, 0)}},
        "f": {"recording": "r", "image": 0.5, "states": {"results_hold": st(256, 0, 256)}},
    }
    # g: the field camera parts; h: it closes; an unheld baseline row checks nothing.
    cam = lambda yaw, tr: st(181, 1, 0) | {"cam_yaw": yaw, "cam_tr": tr}
    base |= {"g": {"recording": "r", "image": 0.97, "states": {"field": cam(0, 4)}},
             "h": {"recording": "r", "image": 0.97, "states": {"field": cam(3, 40), "exit_fade": st(66, 1, 0)}}}
    films |= {"g": {"recording": "r", "image": 0.97, "states": {"field": cam(0, 9)}},
              "h": {"recording": "r", "image": 0.97, "states": {"field": cam(3, 0), "exit_fade": cam(9, 9)}}}
    failures, rises = compare(base, films, {"d": "no report"}, ["a", "b", "c", "d", "e", "f", "g", "h"])
    bad = 0
    want = ["b/results_hold", "c", "d", "e/field", "f", "g/field"]
    if [x.split(":")[0] for x in failures] != want:
        print(f"self-test: failures {failures}")
        bad += 1
    if [x.split(":")[0] for x in rises] != ["a/field", "h/field"]:
        print(f"self-test: rises {rises}")
        bad += 1
    films["a"]["image"] = 0.9
    if not any(x.startswith("a: image") for x in compare(base, films, {}, ["a"])[0]):
        print("self-test: an image fall past the tolerance passed")
        bad += 1
    p = propose(base, films)
    if (p["a"]["image"] != 0.97 or p["a"]["states"]["field"]["rand"] != 1 or p["b"]["states"]["results_hold"]["gap"] != 2
            or p["c"]["recording"] != "q" or "f" not in p):
        print(f"self-test: propose {p}")
        bad += 1
    # A lead-in round's end gate ahead of the end log is not a battle end; a
    # wipe's second gate, which the engine log enters, is kept.
    seg = lambda st: {"key": {"State": st}}
    log = lambda *sts: [{"state": str(x)} for x in sts]
    if lead_in([seg(0x5A), seg(0x28), seg(0x5A), seg(0xE0)], log(0x50, 0x5A, 0xE0), log(0x50, 0x5A, 0xE0)) != {0}:
        print("self-test: the lead-in gate was kept")
        bad += 1
    if lead_in([seg(0x5A), seg(0xE2), seg(0x5A), seg(0xE8)], log(0x5A, 0xE2, 0xE8), log(0x5A, 0xE2, 0x5A, 0xE8)):
        print("self-test: the wipe's second gate was dropped")
        bad += 1
    # An uncued film's cue row is neither held nor proposed.
    cb = {"g": {"recording": "r", "image": 0.97, "cue": 0.0, "matched": 0, "retail_cues": 13,
                "states": {"escape_exit": st(195, 1, 0)}}}
    cg = {"g": {"recording": "r", "image": 0.97, "states": {"escape_exit": st(195, 1, 0)}}}
    if compare(cb, cg, {}, ["g"], {"g"})[0] or "cue" in propose(cb, cg)["g"]:
        print("self-test: an uncued film's cue row was held")
        bad += 1
    print("self-test ok" if not bad else f"self-test: {bad} failures")
    return 1 if bad else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--set", type=Path, default=SET, help="film set file (default the committed battle-end set)")
    ap.add_argument("--out", type=Path, help="one directory a film under here")
    ap.add_argument("--jobs", type=int, default=4, help="retail recordings at once")
    ap.add_argument("--engine-jobs", type=int, default=1, help="engine films at once")
    ap.add_argument("--table-only", action="store_true", help="no recording: the table off the cached reports")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--tsv", type=Path, help="also write the rows as TSV here")
    ap.add_argument("--check", action="store_true", help="no recording: fail below the baseline")
    ap.add_argument("--gate", action="store_true",
                    help="film the set engine side only against --cache's recordings into --out, then --check")
    ap.add_argument("--cache", type=Path, default=CACHE, help="the retail recordings --gate films against (<film>/retail)")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--bless", action="store_true", help="write the committed baseline (the better of it and the measurement)")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if not a.out:
        ap.error("--out is required")
    if a.propose and Path(a.propose).resolve() == BASELINE.resolve():
        sys.exit("--propose writes a candidate; --bless writes the committed baseline")
    uncued = uncued_films(a.set)
    names = [shlex.split(line.split("#", 1)[0])[0] for line in a.set.read_text().splitlines()
             if line.split("#", 1)[0].strip()]
    rc = 0
    ratchet = a.check or a.gate or a.propose or a.bless
    if a.gate:
        gate, rc = gate_set(a.set, a.cache, a.out)
        if gate is None:
            return rc
        # A report left by an earlier run would answer for a film that no longer records.
        for n in names:
            (a.out / n / "report.json").unlink(missing_ok=True)
        env = dict(os.environ)
        env.setdefault("XMODIFIERS", "@im=none")
        rc = subprocess.run([sys.executable, str(BATCH), str(gate), "--out", str(a.out), "--jobs", str(a.jobs),
                             "--engine-jobs", str(a.engine_jobs), "--no-build"], cwd=REPO, env=env).returncode
        if rc != 0:
            print(f"  [batch] cast-sequence-batch.py exited {rc}")
    elif not a.table_only and not ratchet:
        cmd = [sys.executable, str(BATCH), str(a.set), "--out", str(a.out), "--jobs", str(a.jobs), "--engine-jobs", str(a.engine_jobs)]
        if a.no_build:
            cmd.append("--no-build")
        rc = subprocess.run(cmd, cwd=REPO).returncode
    head = ["film", "state", "retail vsyncs", "engine ticks", "image", "camera yaw / TR gap", "rand at open", "sound, pose (retail/engine)"]
    rows = [row for n in names for row in film_rows(n, a.out / n)]
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for row in rows:
        print("| " + " | ".join(row) + " |")
    if a.tsv:
        a.tsv.write_text("\n".join("\t".join(r) for r in [head] + rows) + "\n")
    if not ratchet:
        return rc
    films, errors = {}, {}
    for n in names:
        got, why = measure(a.out / n, n not in uncued)
        if got is None:
            errors[n] = why
        else:
            films[n] = got
    if not films and not a.gate:
        print(f"[skip] no battle-end film reports under {a.out}")
        return 0
    base = json.loads(BASELINE.read_text())["films"] if BASELINE.exists() else {}
    failures, rises = compare(base, films, errors, names, uncued)
    gated = sum(len(v["states"]) for k, v in base.items() if k in names)
    print(f"[battle-end-films] {len(films)} of {len(names)} films measured, {len(base)} baselined "
          f"({gated} state rows); {len(failures)} below baseline or owed, {len(rises)} above")
    for line in failures:
        print(f"  [below] {line}")
    for line in rises:
        print(f"  [above] {line}")
    if a.propose or a.bless:
        doc = json.dumps({"films": propose(base, films)}, indent=2) + "\n"
        target = BASELINE if a.bless else Path(a.propose)
        target.write_text(doc)
        print(f"[{'bless' if a.bless else 'propose'}] {target}")
    return 1 if ((a.check or a.gate) and failures) else 0


if __name__ == "__main__":
    sys.exit(main())
