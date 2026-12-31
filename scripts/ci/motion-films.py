#!/usr/bin/env python3
"""Pictures of the walking and minigame films: retail's displayed frames against the port's, pass by pass.

`walk-film.py` and `minigame-film.py` compare the words of a film. This compares what the two draw, at the
native 320x240 in PSX mode, over every pass of a film named in `film-sets/motion.txt`.

Retail: the films' own recorders under LEGAIA_FILM_FRAMES=1 (`lib/probe/film_frames.lua`), which note the
pass each displayed frame was drawn by. Recordings live in `captures/film-retail/motion/<name>/`.
Engine: `legaia-engine play-window` under LEGAIA_DIAG_FILM_WINDOW, the headless film's session drawn by the
play window (`crates/parity/src/retail_compare/film_window.rs`), on retail's recorded frame steps.
A walking film's pass is paired with the one the other side opened on the same vsync, a minigame's with the
one on the same frame of the minigame's own words (`minigame-film.py`'s keys); nothing is searched for.
A `title` film stands on the title screen: its movie's pictures are paired by their number.

    python3 scripts/ci/motion-films.py --record              # film retail's side of the films with no recording
    python3 scripts/ci/motion-films.py --propose out.json    # score every film and write the scores
    python3 scripts/ci/motion-films.py --check               # ... and fail on one below the baseline
    python3 scripts/ci/motion-films.py --only NAME --worst 3 # one film, its three worst passes as pictures
    python3 scripts/ci/motion-films.py --selftest

See docs/tooling/walk-film.md, "Picture films".
"""

import argparse
import concurrent.futures
import csv
import gzip
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

import lane_guards

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/motion.txt"
RETAIL = REPO / "captures/film-retail/motion"
BASELINE = REPO / "scripts/ci/motion-films-baseline.json"
# The compared rows: retail's draw area, as the still images' (`retail_compare_image.rs`).
ROWS = 224
# Retail draws a pass when its wait is over, as the next one opens: pass `n` opened on the vsync pass `n - 1`
# was drawn on. A recorder's row is written at the end of its vsync, so a draw on vsync `v + 1` is noted
# under `v`, and the engine runs that vsync as film tick `v + 1`.
LEAD = 1
# The screenshot of a 24-bit display starts this many rows above the display: a movie's picture stands at row 8
# (`fb_y` of its dispatch slot, which the play loop's display rect opens above) and is read at row 24.
MOVIE_ROWS_LOW = 16
# Game mode 2: the frame that left the scene, on screen while the next one loads.
LOADING = 2
FIELD_RUN = 3
# A load is longer than this many vsyncs, and a frame shorter.
LOAD = 16
# A film's score may fall this far before the gate fails.
MARGIN = 0.002


def pad_spans(pad, frames):
    """The pad column's spans, its `B1/B2@FROM+EVERY` trains written out."""
    out = []
    for item in pad.split(","):
        if "@" not in item:
            out.append(item)
            continue
        names, rest = item.split("@")
        start, every = (int(v) for v in rest.split("+"))
        names = names.split("/")
        out += [f"{v}-{v + 3}:{names[i % len(names)]}" for i, v in enumerate(range(start, frames, every))]
    return ",".join(out)


def film_set(path=SET):
    films = []
    for line in path.read_text().splitlines():
        words = line.split("#")[0].split()
        if not words:
            continue
        name, state, kind, frames, pad, *opts = words
        films.append(dict(name=name, state=state, kind=kind, frames=int(frames),
                          pad="" if pad == "-" else pad_spans(pad, int(frames)), **dict(o.split("=", 1) for o in opts)))
    return films


def table(path):
    with open(path) as f:
        return [{k: (int(v) if v.lstrip("-").isdigit() else v) for k, v in r.items()} for r in csv.DictReader(f)]


def record(film, out, iso):
    out.mkdir(parents=True)
    tmp = out / ".tmp"
    tmp.mkdir()
    env = dict(os.environ, LEGAIA_FILM_FRAMES="1", LEGAIA_PAD_SCRIPT=film["pad"], TMPDIR=str(tmp),
               LEGAIA_PCSX_PROFILE_DIR=str(out / ".pcsx-profile"),
               LEGAIA_POKE=",".join(":".join(p.split(":")[:4]) for p in film.get("poke", "").split(",")),
               LEGAIA_PAGE_AFTER=film.get("page", "0"),
               LEGAIA_RAM_POKE=",".join(f"1:{p}" for p in film.get("ram", "").split(",") if p))
    if film.get("card"):
        # A copy: a film may write a save.
        shutil.copyfile(REPO / "saves/library/cards" / film["card"], tmp / "memcard1.mcd")
        env["LEGAIA_MCD1"] = str(tmp / "memcard1.mcd")
    if film.get("nocard"):
        env["LEGAIA_MCD1_INSERTED"] = "false"
    lua = "autorun_field_walk_film.lua"
    if film["kind"] not in ("walk", "title"):
        spec = minigame().SETS[film["kind"]]
        env["LEGAIA_FILM_WORDS"] = ",".join(f"{n}=0x{a:08X}:{k}" for n, a, k in spec["words"])
        env["LEGAIA_FILM_POLICY"] = film.get("policy", "")
        lua = "autorun_minigame_film.lua"
    # Breakpoints: the interpreter, so no --fast.
    subprocess.run(["timeout", "--kill-after=5", str(max(300, film["frames"])), "bash",
                    str(REPO / "scripts/pcsx-redux/run_probe.sh"), "--headless", "--iso", iso, "--scenario",
                    film["state"], "--lua", str(REPO / "scripts/pcsx-redux" / lua), "--frames",
                    str(film["frames"]), "--out-dir", str(out)],
                   cwd=REPO, env=env, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for d in (tmp, out / ".pcsx-profile"):
        shutil.rmtree(d, ignore_errors=True)
    pixels = out / "frames.raw"
    with open(pixels, "rb") as src, gzip.open(out / "frames.raw.gz", "wb", 6) as dst:
        shutil.copyfileobj(src, dst)
    pixels.unlink()


def minigame():
    """`minigame-film.py`: its sets, its pad shift and its frame keys."""
    sys.path.insert(0, str(REPO / "scripts/ci"))
    return __import__("minigame-film")


def film_rows(retail):
    return next(p for p in (retail / "walk_film.csv", retail / "minigame_film.csv") if p.exists())


def run_engine(film, retail, out, extra):
    if out.exists():
        for f in ("passes.csv", "frames.csv", "frames.raw"):
            (out / f).unlink(missing_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    (out / "legaia-options.toml").write_text("")
    exe = Path(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine").resolve()
    lane_guards.require_oracles(exe, "motion-films")
    env = dict(os.environ, RUST_LOG="error", XMODIFIERS="@im=none", LEGAIA_CAPTURE_NO_PRESENT="1",
               LEGAIA_PSX_CAPTURE_RASTER="pcsx-redux", LEGAIA_BATTLE_CD_TIMING="pcsx-redux",
               LEGAIA_FIELD_CD_TIMING="pcsx-redux", LEGAIA_DIAG_FILM_WINDOW=film["state"],
               LEGAIA_DIAG_FILM_WINDOW_OUT=str(out),
               LEGAIA_DIAG_FILM_WINDOW_SCENARIOS=str(REPO / "scripts/scenarios.toml"),
               LEGAIA_SAVES_LIBRARY=str(REPO / "saves/library"), LEGAIA_EXTRACTED_DIR=str(REPO / "extracted"))
    rows = table(film_rows(retail))
    if film["kind"] == "title":
        scene = "town01"
        env.update(LEGAIA_RC_TITLE_FILM="1", LEGAIA_RC_WALK_FILM=film["pad"] or "99990-99991:L2",
                   LEGAIA_RC_WALK_OUT=str(out / "engine.csv"), LEGAIA_RC_WALK_TICKS=str(film["frames"]))
    elif film["kind"] == "walk":
        scene = rows[0]["scene"]
        # Retail's own frame steps and rand() words: the pictures are judged apart from the pacing, which
        # walk-film.py and field-cost-films.py score.
        # An empty schedule reads as no film: hands off is a span past the end.
        env.update(LEGAIA_RC_WALK_FILM=film["pad"] or "99990-99991:L2", LEGAIA_RC_WALK_OUT=str(out / "engine.csv"),
                   LEGAIA_RC_WALK_TICKS=str(film["frames"]), LEGAIA_RC_WALK_POKE=film.get("poke", ""),
                   LEGAIA_SEAT_WALK_STEP=str(film_rows(retail)), LEGAIA_SEAT_WALK_RAND=str(film_rows(retail)),
                   LEGAIA_SEAT_WALK_OPENS=str(retail / "passes.csv"))
        if film.get("page"):
            env["LEGAIA_RC_WALK_PAGE"] = film["page"] + ":panels"
        if film.get("ram"):
            env["LEGAIA_SEAT_WALK_RAM"] = film["ram"]
    else:
        scene = film.get("scene", "town01")
        mg = minigame()
        lead = mg.SETS[film["kind"]].get("lead", 0)
        env.update(LEGAIA_RC_MINIGAME_FILM=mg.shift_spans(film["pad"], int(film.get("shift", 0)) + lead),
                   LEGAIA_SEAT_MINIGAME_FIELD_PAD=film["pad"],
                   LEGAIA_RC_MINIGAME_FILM_POLICY=film.get("policy", ""), LEGAIA_RC_MINIGAME_FILM_OUT=str(out / "engine.csv"),
                   LEGAIA_RC_MINIGAME_FILM_TICKS=str(film["frames"]))
        if film.get("first"):
            env["LEGAIA_SEAT_MINIGAME_FIELD_STEPS"] = f"{retail / 'passes.csv'}@{film['first']}"
        if film["kind"] == "fishing":
            # The pond on retail's own frames, steps and pad words.
            env["LEGAIA_SEAT_POND_FRAMES"] = str(film_rows(retail))
        if film["kind"] == "baka":
            env["LEGAIA_SEAT_BAKA_FRAMES"] = str(film_rows(retail))
    env.update(extra)
    cmd = [str(exe), "play-window", "--no-audio", "--retail", "--psx-render", "--scene", scene,
           "--extracted-root", str((REPO / "extracted").resolve()), "--screenshot", str(out / "unused.png"),
           "--screenshot-tick", "1000000000"]
    if film.get("card"):
        # The card a Load / Save screen reads: a copy, in the port the state's pill row opens on.
        saves = out / "saves"
        shutil.rmtree(saves, ignore_errors=True)
        saves.mkdir()
        shutil.copyfile(REPO / "saves/library/cards" / film["card"], saves / "memcard1.mcr")
        cmd += ["--save-dir", str(saves)]
    with open(out / "engine.log", "w") as log:
        r = subprocess.run(["timeout", "570", *cmd], cwd=out, env=env, stdout=log, stderr=log)
    if r.returncode:
        raise SystemExit(f"{film['name']}: the play window left with {r.returncode}: "
                         + (out / "engine.log").read_text()[-1500:])


def frame(raw, row, words=False):
    """A kept frame's channels, 0..31, over the compared rows. The engine keeps every frame in 15-bit `words`."""
    w, h = row["width"], row["height"]
    if row["bpp"] == 24 and not words:
        px = np.frombuffer(raw, np.uint8, w * h * 3, row["offset"]).reshape(h, w, 3) >> 3
        return px[MOVIE_ROWS_LOW:][:ROWS].astype(np.int16)
    px = np.frombuffer(raw, "<u2", w * h, row["offset"]).reshape(h, w)[:ROWS]
    return np.stack([px & 31, px >> 5 & 31, px >> 10 & 31], -1).astype(np.int16)


def score(r, e):
    if r.shape != e.shape:
        return dict(exact=0.0, step=0.0)
    d = np.abs(r - e).max(-1)
    return dict(exact=float((d == 0).mean()), step=float((d <= 1).mean()))


def pairs(film, retail, engine):
    """(retail pass, engine pass) rows that opened on one vsync, and how many each side has alone. Retail's
    first pass had opened before the state was saved. A scene load takes each side its own time, so the
    passes behind one are dated from the first frame the new scene steps."""
    by_t = {e["vsync"]: e for e in engine}
    both, late = [], 0
    for before, r in zip(retail, retail[1:]):
        opened = before["vsync"] + LEAD
        if before["mode"] == LOADING:
            # Retail's pass opened inside the wait; the one behind it opens on its draw.
            arrived = [e for b, e in zip(engine, engine[1:]) if e["vsync"] > opened and
                       e["vsync"] - b["vsync"] > LOAD]
            arrived = [e for e in engine if arrived and e["vsync"] >= arrived[0]["vsync"]][:2]
            if len(arrived) == 2:
                late = arrived[1]["vsync"] - r["vsync"] - LEAD
                both.append((r, by_t.pop(arrived[0]["vsync"], None)))
                continue
        both.append((r, by_t.pop(opened + late, None)))
    return [p for p in both if p[1]], sum(p[1] is None for p in both), len(by_t)


def title_pairs(retail, engine, drawn, black=lambda row: False):
    """The frames of a title film, and how many vsyncs later the engine comes out of its movie. A pass's picture
    stands beside the engine's tick of the vsync the pass opened on (`drawn`, vsync by pass: the title draws one a
    vsync), and a clear no pass drew by the vsync it is shown on. A movie's pictures pair by their number, the drive
    timing them on retail's side: the recorder's first is the second, the first standing under a display still in 16
    bits. It reads every other one, those in the movie's second buffer, as `black`: they are left out."""
    films = [[i for i, f in enumerate(rows) if f["bpp"] == 24] for rows in (retail, engine)]
    late = 0
    if all(films):
        behind = [rows[at[-1] + 1:] for rows, at in zip((retail, engine), films)]
        if all(behind):
            # What the movie leaves is a clear, on the display a vsync behind its draw as a pass's picture is.
            late = behind[1][0]["vsync"] - (behind[0][0]["vsync"] - 1)
    both, last = [], None
    for i, r in enumerate(retail):
        if r["bpp"] == 24:
            k = films[0].index(i) + 1
            if not black(r):
                both.append((r, engine[films[1][k]] if k < len(films[1]) else None))
            continue
        v = drawn.get(r["pass"], 0)
        if r["pass"] == last or r["vsync"] - v > LOAD:
            v = r["vsync"]
        last = r["pass"]
        if films[0] and i > films[0][-1]:
            v += late
        at = [e for e in engine if e["vsync"] <= v]
        both.append((r, at[-1] if at else None))
    return [p for p in both if p[1]], sum(p[1] is None for p in both), late


def frame_keys(rows, spec):
    """The film's frame key at each vsync: the game frame the words last moved on."""
    starts = [(r["vsync"], k) for k, r in minigame().frames(rows, spec)]
    out, at = {}, -1
    for r in rows:
        while at + 1 < len(starts) and starts[at + 1][0] <= r["vsync"]:
            at += 1
        out[r["vsync"]] = starts[at][1] if at >= 0 and not spec["skip"](r) else None
    return out


def word_pairs(film, retail, engine, r_rows, e_rows):
    """(retail pass, engine pass) rows on one frame of the minigame's own words. A retail pass drawn on
    vsync `v` was drawn with the words of the film's row `v`; the engine's tick `t` leaves row `t + 1`,
    and its first row stands the set's lead ahead of retail's. A frame's first pass is its picture."""
    spec = minigame().SETS[film["kind"]]
    lead = spec.get("lead", 0)
    if film["kind"] in ("fishing", "baka"):
        # The game runs on retail's own frames (`LEGAIA_SEAT_POND_FRAMES`), so the driver's frame counter
        # pairs them: a pass drawn under count `n` is frame `n - 1`'s, and the engine's tick opens `n`.
        count = {r["vsync"]: r["gframe"] for r in r_rows}
        r_keys = {v: n - 1 for v, n in count.items()}
        e_keys = {v + 1: n for v, n in count.items()}
    else:
        r_keys, e_keys = frame_keys(r_rows, spec), frame_keys(e_rows[lead:], spec)
    first = {}
    for e in engine:
        first.setdefault(e_keys.get(e["vsync"] + 1), e)
    both, seen = [], {None}
    for r in retail:
        k = r_keys.get(r["vsync"])
        if k not in seen:
            seen.add(k)
            both.append((r, first.pop(k, None)))
    first.pop(None, None)
    return [p for p in both if p[1]], sum(p[1] is None for p in both), len(first)


def field_pairs(retail, engine):
    """A film that opens on a minigame's last frame and plays in the field (`pair=field`): each side is dated
    from its own first field pass, and a retail pass takes the engine's tick of the same age, LEAD on (the engine
    draws every tick, retail every third)."""
    r = [p for p in retail if p["mode"] == FIELD_RUN]
    if not r or not engine:
        return [], len(r), len(engine)
    shift = engine[0]["vsync"] - r[0]["vsync"] + LEAD
    by_t = {e["vsync"]: e for e in engine}
    both = [(p, by_t.get(p["vsync"] + shift)) for p in r]
    return [p for p in both if p[1]], sum(p[1] is None for p in both), 0


def picture(path, r, e):
    from PIL import Image
    d = np.abs(r - e).max(-1, keepdims=True).repeat(3, -1) if r.shape == e.shape else r
    img = np.concatenate([r * 8, e * 8, np.minimum(d * 32, 255)], 1).astype(np.uint8)
    Image.fromarray(img).save(path)


WORDS = ("x", "y", "z", "heading", "pitch", "yaw", "h", "eye_x", "eye_y", "eye_z", "focus_x", "focus_z")


def measure(film, retail, out, worst=0):
    rp, ep = table(retail / "passes.csv"), table(out / "passes.csv")
    rf, ef = {}, {}
    # The first frame shown of a pass is the pass's picture.
    for rows, by in ((table(retail / "frames.csv"), rf), (table(out / "frames.csv"), ef)):
        for f in rows:
            by.setdefault(f["pass"], f)
    raw_r = gzip.decompress((retail / "frames.raw.gz").read_bytes())
    raw_e = np.memmap(out / "frames.raw", np.uint8, "r")
    if film["kind"] == "title":
        rows_r, rows_e = table(retail / "frames.csv"), table(out / "frames.csv")
        rf, ef = ({i: f for i, f in enumerate(rows)} for rows in (rows_r, rows_e))
        both, r_only, late = title_pairs(rows_r, rows_e, {p["pass"]: p["vsync"] for p in rp},
                                         lambda f: not frame(raw_r, f).any())
        e_only = 0
        for by in (rf, ef):
            for i, f in by.items():
                f["pass"] = i
    elif film["kind"] == "walk":
        both, r_only, e_only = pairs(film, rp, ep)
    elif film.get("pair") == "field":
        both, r_only, e_only = field_pairs(rp, ep)
    else:
        both, r_only, e_only = word_pairs(film, rp, ep, table(film_rows(retail)), table(out / "engine.csv"))
    rows, words = [], dict.fromkeys(WORDS, 0)
    if film["kind"] == "title":
        words["movie_end"] = late
    for r, e in both:
        for w in WORDS if film["kind"] == "walk" else ():
            words[w] += (r[w] - e[w]) % (4096 if w == "heading" else 1 << 32) != 0
        if r["pass"] in rf and e["pass"] in ef:
            s = score(frame(raw_r, rf[r["pass"]]), frame(raw_e, ef[e["pass"]], True))
            rows.append(dict(s, rp=r["pass"], ep=e["pass"], vsync=r["vsync"]))
    if not rows:
        raise SystemExit(f"{film['name']}: no pass paired ({len(rp)} retail, {len(ep)} engine)")
    low = sorted(rows, key=lambda s: s["step"])
    for s in low[:worst]:
        picture(out / f"pass-{s['rp']:05d}.png", frame(raw_r, rf[s["rp"]]), frame(raw_e, ef[s["ep"]], True))
    with open(out / "scores.csv", "w") as f:
        f.write("retail_pass,engine_pass,vsync,exact,step\n")
        for s in rows:
            f.write(f"{s['rp']},{s['ep']},{s['vsync']},{s['exact']:.6f},{s['step']:.6f}\n")
    n = len(rows)
    return dict(recording=hashlib.sha256((retail / "frames.raw.gz").read_bytes()).hexdigest()[:16],
                passes=n, exact=round(sum(s["exact"] for s in rows) / n, 4),
                step=round(sum(s["step"] for s in rows) / n, 4), worst=round(low[0]["step"], 4),
                worst_pass=low[0]["rp"], worst_vsync=low[0]["vsync"],
                identical=sum(s["exact"] == 1.0 for s in rows), retail_alone=r_only, engine_alone=e_only,
                words_off={k: v for k, v in words.items() if v})


def cue_table(retail, out):
    """The cues each side asks for, in order: retail's pushes into its ring, off a `--audio` recording, beside
    the ones the window's screens fire. A press reaches a retail screen up to two vsyncs after its first."""
    ring = [[int(c) for c in r["cues"].split(";")] for r in csv.DictReader(open(retail / "walk_film.csv"))]
    r = [(v + 1, c) for v, (a, b) in enumerate(zip([[-1]] + ring, ring)) for c in b if c >= 0 and c not in a]
    e = [(t["vsync"], t["cue"]) for t in table(out / "cues.csv")]
    same = [c for _, c in r] == [c for _, c in e]
    apart = [b[0] - a[0] for a, b in zip(r, e)] if same else []
    return dict(retail=r, engine=e, same=same, apart=apart)


def problems(new, base):
    out = []
    for name, b in base.items():
        s = new.get(name)
        if s is None:
            out.append(f"{name}: in the baseline and not measured")
            continue
        if s.get("recording") != b.get("recording"):
            out.append(f"{name}: scored against another recording than the baseline's")
            continue
        for k in ("exact", "step", "worst"):
            if s[k] < b[k] - MARGIN:
                out.append(f"{name}: {k} {s[k]:.4f}, baseline {b[k]:.4f}")
        if s["identical"] < b["identical"]:
            out.append(f"{name}: {s['identical']} identical frames, baseline {b['identical']}")
        if s["passes"] < b["passes"]:
            out.append(f"{name}: {s['passes']} passes paired, baseline {b['passes']}")
    return out


def selftest():
    a = np.zeros((ROWS, 320, 3), np.int16)
    b = a.copy()
    b[0, 0] = 1
    b[1, 1] = 2
    assert pad_spans("1-2:UP,A/B@10+5", 25) == "1-2:UP,10-13:A,15-18:B,20-23:A"
    n = ROWS * 320
    s = score(a, b)
    assert abs(s["exact"] - (n - 2) / n) < 1e-9 and abs(s["step"] - (n - 1) / n) < 1e-9
    r = [dict(vsync=8, mode=LOADING), dict(vsync=10, mode=FIELD_RUN), dict(vsync=13, mode=FIELD_RUN)]
    e = [dict(vsync=v) for v in range(20, 23)]
    both, ra, ea = field_pairs(r, e)
    assert [(p["vsync"], q["vsync"]) for p, q in both] == [(10, 20 + LEAD)] and (ra, ea) == (1, 0)
    # A title film: a pass by its own vsync, a movie's pictures by number, the title behind it by its first frame.
    show = lambda *rows: [dict(zip(("vsync", "pass", "bpp"), x)) for x in rows]
    r = show((3, 1, 16), (20, 1, 24), (24, 1, 24), (28, 1, 16), (60, 9, 16))
    e = show((1, 1, 16), (2, 2, 16), (16, 2, 24), (21, 2, 24), (25, 2, 24), (30, 3, 16), (60, 4, 16))
    both, ra, late = title_pairs(r, e, {1: 1, 9: 58}, lambda f: f["vsync"] == 24)
    assert [(x["vsync"], y["vsync"]) for x, y in both] == [(3, 1), (20, 21), (28, 30), (60, 60)] and (ra, late) == (0, 3)
    film = dict(kind="walk")
    r = [dict(vsync=v, mode=3) for v in (1, 3, 5)]
    e = [dict(vsync=2), dict(vsync=6), dict(vsync=7)]
    both, ra, ea = pairs(film, r, e)
    assert [(x["vsync"], y["vsync"]) for x, y in both] == [(3, 2)] and (ra, ea) == (1, 2)
    # A minigame's words: retail's row `v` is the engine's `v + 1`, one tick behind it.
    r_rows = [dict(vsync=v, arm=1, backdrop=b, intro=0, card=0, scale=0, hold=0, card_hold=0)
              for v, b in ((1, 0), (2, 5), (3, 5), (4, 9))]
    e_rows = [dict(r, vsync=v) for v, r in ((1, r_rows[0]), (2, r_rows[1]), (3, r_rows[3]))]
    both, ra, ea = word_pairs(dict(kind="hub"), [dict(vsync=1), dict(vsync=3), dict(vsync=4)],
                              [dict(vsync=1), dict(vsync=2)], r_rows, e_rows)
    assert [(x["vsync"], y["vsync"]) for x, y in both] == [(3, 1), (4, 2)] and (ra, ea) == (1, 0)
    base = dict(f=dict(exact=.9, step=.95, worst=.9, identical=3, passes=4))
    assert not problems(dict(f=dict(exact=.899, step=.95, worst=.9, identical=3, passes=4)), base)
    assert len(problems(dict(f=dict(exact=.89, step=.95, worst=.9, identical=2, passes=4)), base)) == 2
    assert problems({}, base)
    films = film_set()
    assert len({f["name"] for f in films}) == len(films), "a film named twice"
    print("motion-films selftest: ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--only", default="", help="film names, comma separated")
    ap.add_argument("--record", action="store_true", help="film retail's side where no recording stands, and stop")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--set", type=Path, default=SET, help="another film list; --check needs its --baseline too")
    ap.add_argument("--baseline", type=Path, default=BASELINE, help="the set's committed baseline")
    ap.add_argument("--retail", type=Path, default=RETAIL, help="the recordings' directory")
    ap.add_argument("--out", type=Path, default=REPO / "captures/motion-films")
    ap.add_argument("--no-engine", action="store_true", help="score the engine frames of the last run (--keep)")
    ap.add_argument("--keep", action="store_true", help="keep the engine's frames")
    ap.add_argument("--worst", type=int, default=0, help="write the N worst passes as retail | engine | difference")
    ap.add_argument("--env", action="append", default=[], help="K=V for the engine child")
    ap.add_argument("--jobs", type=int, default=1, help="engine films at once")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--cues", action="store_true", help="compare the sound cues of --audio recordings, no pictures")
    ap.add_argument("--propose", type=Path, help="write the scores as a baseline here")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    # The engine runs in the film's own directory, so a relative path would name no recording there.
    a.retail = a.retail.resolve()
    only = set(filter(None, a.only.split(",")))
    films = [f for f in film_set(a.set) if not only or f["name"] in only]
    if only - {f["name"] for f in films}:
        raise SystemExit(f"no such film: {only - {f['name'] for f in films}}")
    for f in films:
        lane_guards.refuse_patched_state(f["state"], False, "motion-films")
        if a.record and not (a.retail / f["name"]).exists():
            record(f, a.retail / f["name"], a.iso)
            print(f"{f['name']}: {len(table(a.retail / f['name'] / 'passes.csv'))} retail passes", flush=True)
    if a.record:
        return 0
    if a.check and (a.set != SET) != (a.baseline != BASELINE):
        raise SystemExit("--check holds a set to its own baseline: pass --set and --baseline together")
    if a.check and not (a.baseline.exists() and a.retail.exists()):
        print("[skip] motion-films: no committed baseline or no recording on this machine")
        return 0
    def one(f):
        """Film `f` and read it: its score, or `None` on `--cues`, and what to print."""
        out = (a.out / f["name"]).resolve()
        if not a.no_engine:
            run_engine(f, a.retail / f["name"], out, dict(e.split("=", 1) for e in a.env))
        if a.cues:
            c = cue_table(a.retail / f["name"], out)
            show = lambda side: " ".join(f"{v}:{cue:#x}" for v, cue in c[side])
            verdict = f"the same {len(c['retail'])}, engine {min(c['apart'], default=0)}.." \
                      f"{max(c['apart'], default=0)} vsyncs on" if c["same"] else "DIFFER"
            (out / "frames.raw").unlink()
            return None, f"{f['name']:<24} {verdict}\n  retail {show('retail')}\n  engine {show('engine')}"
        s = measure(f, a.retail / f["name"], out, a.worst)
        if not a.keep:
            (out / "frames.raw").unlink()
        return s, (f"{f['name']:<24} {s['passes']:>4} passes  exact {s['exact']:.4f}  step {s['step']:.4f}  "
                   f"worst {s['worst']:.4f} (vsync {s['worst_vsync']})  identical {s['identical']}  "
                   f"alone R{s['retail_alone']} E{s['engine_alone']}  words off {s['words_off']}")

    scores = {}
    with concurrent.futures.ThreadPoolExecutor(max(1, a.jobs)) as pool:
        for f, (s, line) in zip(films, pool.map(one, films)):
            print(line, flush=True)
            if s is not None:
                scores[f["name"]] = s
    if a.propose:
        a.propose.write_text(json.dumps({"films": scores}, indent=1, sort_keys=True) + "\n")
    if a.check:
        base = json.loads(a.baseline.read_text())["films"]
        bad = problems(scores, {k: v for k, v in base.items() if not only or k in only})
        for b in bad:
            print(f"  {b}")
        print(f"[motion-films] {len(scores)} films, {len(bad)} below the baseline")
        return bool(bad)
    return 0


if __name__ == "__main__":
    sys.exit(main())
