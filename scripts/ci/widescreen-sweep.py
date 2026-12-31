#!/usr/bin/env python3
"""Find defects that exist only in a widened view: the twin-view sweep.

Every retail comparison runs at 4:3, so a defect the widening makes has no
instrument. The port's widescreen is horizontal-plus: a world point lands on the
same pixel at every aspect, so the centred 4:3 column of a wide frame must be the
4:3 frame, and a 16:9 frame must be the middle of a wider one. `play-window
--screenshot-aspects` draws one tick at several aspects in one run, and this
script compares the twins and flags what the widening cannot explain.

    scripts/ci/widescreen-sweep.py --out /scratch/ws --group films
    scripts/ci/widescreen-sweep.py --out /scratch/ws --filter town01 --keep
    scripts/ci/widescreen-sweep.py --out /scratch/ws --report      # rank what ran
    scripts/ci/widescreen-sweep.py --list

One case at a time (each opens a window; needs a display, a disc and a built
`legaia-engine`). A case that ran is skipped on the next call, so a stopped sweep
goes on. Frames are deleted once measured; `--keep` leaves them. Not a gate: a
flagged frame is a suspect for a person to look at. See
docs/tooling/widescreen-sweep.md.
"""

import argparse
import concurrent.futures
import csv
import importlib.util
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

REPO = Path(__file__).resolve().parents[2]
# The shape of a phone's 1592x720 at twice the PlayStation's lines; `--lines 720`
# draws it whole, three times the frame time for the same answers.
LINES = 480
SHAPE = 1592 / 720
# The desktop shrinks a window wider than itself, and the frames with it: `--lines 240` for a wide shape on a
# small display. The report names the shapes that were drawn.
# The clear colour a sweep draws on (`LEGAIA_DIAG_CLEAR_RGB`): no scene holds it,
# so a pixel of this colour is one nothing drew to.
MARK = (255, 0, 255)
# A pixel differs when a channel moves by more than this; the enhanced
# lighting's own differences (a lamp past the 4:3 edge) stay mostly under it.
STEP = 24
# `play-window --screenshot-looks`: a tick drawn without enhanced lighting, ambient occlusion, the occlusion
# fade, or any of the three.
LOOKS = ("nolight", "nossao", "nofade", "plain")
# Screen-space passes (ambient occlusion, halos) read neighbours the narrower
# frame does not have; the band beside its edge is measured on its own.
BAND = 24
# A 4:3 picture with a larger undrawn share than this shows its clear colour on purpose.
EDGE_COLUMN = 0.0005

# Ground ops and partitions are read off the disc; only names are listed here.
OPENING_AND_CREDITS = ("opdeene", "opstati", "opurud", "ed")
MINIGAMES = {
    "dance": ("town01", "40:Ctrl+K"),
    "dance_howto": ("town01", "40:Ctrl+U"),
    "fishing": ("town01", "40:Ctrl+L"),
    "slots": ("town01", "40:Ctrl+O"),
    "muscle_dome": ("town01", "40:Ctrl+M"),
    "baka_fighter": ("town01", "40:Ctrl+B"),
}
ENEMY_CASTS = range(0x25, 0x80)
PARTY_CASTS = range(0x81, 0xA1)


def taps(button: str, first: int, last: int, every: int) -> str:
    return ",".join(f"{t}-{t + 2}:{button}" for t in range(first, last, every))


def case(name, args, last, every=60, env=None, pad=None, keys=None):
    return dict(name=name, args=args, last=last, every=every, env=env or {}, pad=pad, keys=keys)


def engine_lines(exe: Path, *args: str) -> str:
    return subprocess.run([str(exe), *args], cwd=REPO, capture_output=True, text=True).stdout


def scenes_with_scripts(exe: Path) -> list[tuple[str, int]]:
    """Every scene with a script bundle, and its partition-2 record count."""
    out = []
    for line in engine_lines(exe, "list-scenes").splitlines():
        if "PROT [" not in line:
            continue
        scene = line.split()[0]
        m = re.search(r"counts \[\d+, \d+, (\d+)\]", engine_lines(exe, "man-scripts", "--scene", scene))
        if m:
            out.append((scene, int(m.group(1))))
    return out


def camera_records(exe: Path) -> list[tuple[str, int]]:
    """Every partition-2 record that stages the camera or the tile window."""
    out = []
    for scene, count in scenes_with_scripts(exe):
        for rec in range(count):
            text = engine_lines(exe, "man-scripts", "--scene", scene, "--disasm-partition", "2",
                                "--disasm-record", str(rec)).split("--- disasm")[-1]
            if re.search(r"\bCamera op0|ViewWindow", text):
                out.append((scene, rec))
    return out


def film_cases() -> list[dict]:
    out = []
    for line in (REPO / "scripts/ci/film-sets/cutscene.txt").read_text().splitlines():
        f = line.split("#", 1)[0].split()
        if not f:
            continue
        scene, part, rec = re.fullmatch(r"(.+)_p(\d)_(\d+)", f[0]).groups()
        last = min(int(f[2]), 3000)
        out.append(case(f"film_{f[0]}", ["--scene", scene, "--seed-party", "--play-record", f"{part}:{rec}"],
                        last, pad=taps("Cross", 40, last, 40)))
    return out


def state_film_cases(name: str) -> list[dict]:
    """The films of a cutscene set, each on the session its retail state seeds (`LEGAIA_DIAG_FILM_WINDOW`),
    so the shot stands where the story does: the opening, the story scenes and the credits open mid-scene."""
    spec = importlib.util.spec_from_file_location("cutscene_films", REPO / "scripts/ci/cutscene-films.py")
    films = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(films)
    out = []
    for f in films.films(REPO / f"scripts/ci/film-sets/{name}.txt"):
        rows = REPO / "captures/film-retail" / name / f["name"] / "walk_film.csv"
        if not rows.exists():
            continue
        with open(rows) as r:
            scene = next(csv.DictReader(r))["scene"]
        env = {"LEGAIA_DIAG_FILM_WINDOW": f["state"], "LEGAIA_RC_WALK_TICKS": str(f["frames"]),
               "LEGAIA_DIAG_FILM_WINDOW_SCENARIOS": str(REPO / "scripts/scenarios.toml"),
               "LEGAIA_SAVES_LIBRARY": str(REPO / "saves/library"), "LEGAIA_EXTRACTED_DIR": str(REPO / "extracted"),
               "LEGAIA_RC_WALK_FILM": f["pad"] or f"{f['frames'] + 1000}-{f['frames'] + 1001}:L2",
               "LEGAIA_RC_WALK_PAGE": str(films.PAGE_AFTER), "LEGAIA_SEAT_WALK_MOVIE": str(rows)}
        if f["x"] is not None:
            env["LEGAIA_RC_WALK_POKE"] = films.poke(f)
        out.append(case(f"{'story' if 'story' in name else 'beat'}_{f['name']}",
                        ["--scene", scene, "--extracted-root", str(REPO / "extracted")], f["frames"] - 60, env=env))
    return out


def scene_cases(exe: Path) -> list[dict]:
    walk = "130-210:Down,215-295:Left,300-380:Up,385-465:Right,470-590:Up"
    out = []
    for scene, _ in scenes_with_scripts(exe):
        if scene.startswith(OPENING_AND_CREDITS):
            out.append(case(f"staged_{scene}", ["--scene", scene],
                            6000 if scene.startswith("op") else 2400))
        elif scene.startswith("map0"):
            out.append(case(f"world_{scene}", ["--scene", scene, "--world-map", "--seed-party"], 900, 30, pad=walk))
        else:
            out.append(case(f"scene_{scene}", ["--scene", scene, "--seed-party"], 600, 30, pad=walk))
    return out


def record_cases(exe: Path) -> list[dict]:
    filmed = {c["name"].removeprefix("film_") for c in film_cases()}
    return [case(f"rec_{s}_p2_{r}", ["--scene", s, "--seed-party", "--play-record", f"2:{r}"], 600,
                 pad=taps("Cross", 40, 600, 40))
            for s, r in camera_records(exe) if f"{s}_p2_{r}" not in filmed]


def battle_cases() -> list[dict]:
    party = ["--party", "0,1,2"]
    out = []
    for caster, spells, target in ((0, PARTY_CASTS, 3), (3, ENEMY_CASTS, 0)):
        for s in spells:
            out.append(case(f"cast_{s:02X}", ["--scene", "map01", "--battle", "0", *party], 1380, 60,
                            env={"LEGAIA_BATTLE_INFLIGHT": f"{caster},{s},{target}"}))
    for scene in ("map01", "map02", "map03", "rikuroa", "vozz", "garmel", "dohaty", "nilboa", "jou", "uru2",
                  "kor3", "tunnela", "cave01", "keikoku", "retona", "deroa", "chitei2", "noaru"):
        out.append(case(f"battle_{scene}", ["--scene", scene, "--battle", "first", *party], 2400, 30,
                        pad=taps("Cross", 200, 2400, 24)))
    return out


def screen_cases() -> list[dict]:
    out = [case(f"minigame_{n}", ["--scene", s, "--seed-party"], 1500, 30, keys=k,
                pad=taps("Cross", 120, 1500, 45)) for n, (s, k) in MINIGAMES.items()]
    menu = "60-62:Start," + ",".join(
        f"{120 + i * 90}-{122 + i * 90}:Cross,{165 + i * 90}-{167 + i * 90}:Circle,{185 + i * 90}-{187 + i * 90}:Down"
        for i in range(8))
    out.append(case("menu", ["--scene", "town01", "--party", "0,1,2"], 900, 30, pad=menu))
    out.append(case("boot", ["--scene", "town01", "--boot-ui"], 3600, pad=taps("Start", 900, 3600, 120)))
    return out


GROUPS = {
    "films": lambda exe: film_cases(),
    "beats": lambda exe: state_film_cases("cutscene"),
    "story": lambda exe: state_film_cases("cutscene-story"),
    "scenes": scene_cases,
    "battles": lambda exe: battle_cases(),
    "screens": lambda exe: screen_cases(),
    "records": record_cases,
}


def load(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB")).astype(np.int16)


def sharp(diff: np.ndarray) -> np.ndarray:
    """The mask of `diff` eroded by 3x3: lone pixels and one-pixel edges go."""
    m = diff > STEP
    e = m.copy()
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            e &= np.roll(np.roll(m, dy, 0), dx, 1)
    return e


def column(width: int, height: int, ratio: float) -> tuple[int, int]:
    """The columns a view of `ratio` covers, centred."""
    w = round(height * ratio / 2) * 2
    x = (width - w) // 2
    return x, x + w


def twin(inner: np.ndarray, wide: np.ndarray, ratio: float) -> dict:
    h, w, _ = wide.shape
    x0, x1 = column(w, h, ratio)
    mask = sharp(np.abs(inner[:, x0:x1] - wide[:, x0:x1]).max(2))
    core = mask[:, BAND:-BAND]
    edge = mask.sum() - core.sum()
    ys, xs = np.nonzero(core)
    box = [int(xs.min()) + BAND, int(ys.min()), int(xs.max()) + BAND, int(ys.max())] if len(xs) else None
    return dict(core=round(float(core.mean()), 5), edge=round(float(edge) / (2 * BAND * h), 5), box=box)


def marked(a: np.ndarray) -> np.ndarray:
    """The pixels of `a` nothing drew to: the marker colour, or what a fade or a colour wash over the whole
    frame leaves of it. A translucent sheet over the marker carries its own texture's green."""
    r, g, b = (a[..., k].astype(int) for k in range(3))
    return (g <= 4) & (np.minimum(r, b) >= 40) & (abs(r - b) * 3 <= np.maximum(r, b))


def edge_gap(undrawn: np.ndarray, ratio: float) -> float:
    """The larger margin's undrawn share in a view of `ratio`, or 0 where the 4:3 picture beside it has a
    hole of its own: a scene that shows its clear colour there ends its picture in it on purpose."""
    h, w = undrawn.shape
    x0, x1 = column(w, h, 4 / 3)
    a, b = column(w, h, min(ratio, w / h))
    if undrawn[:, x0:x1].mean() > EDGE_COLUMN or a >= x0:
        return 0.0
    return round(float(max(undrawn[:, a:x0].mean(), undrawn[:, x1:b].mean())), 4)


def measure(frames: dict[str, Path]) -> dict:
    wide = load(frames["wide"])
    h, w, _ = wide.shape
    x0, x1 = column(w, h, 4 / 3)
    undrawn = marked(wide)
    gap = [round(float(p.mean()), 4) for p in (undrawn[:, :x0], undrawn[:, x0:x1], undrawn[:, x1:])]
    # The largest share of the frame's 16-pixel blocks that hold one flat
    # colour: a black frame, or a lens buried in one polygon.
    b = wide[: h // 16 * 16, : w // 16 * 16].reshape(h // 16, 16, w // 16, 16, 3)
    flat16 = round(float((np.ptp(b, axis=(1, 3)).max(2) <= 6).mean()), 4)
    dark = round(float((wide.max(2) <= 6).mean()), 4)
    lit = (wide.max(2) > 2) & ~undrawn
    void = [round(float(1 - p.mean()), 4) for p in (lit[:, :x0], lit[:, x0:x1], lit[:, x1:])]
    # A row of one colour across a whole margin that the column beside it does
    # not carry on: a primitive stretched to the widened edge.
    streak = 0.0
    for part, beside in ((slice(0, x0), slice(x0, x0 + 96)), (slice(x1, w), slice(x1 - 96, x1))):
        m, b = wide[:, part], wide[:, beside]
        flat = (np.ptp(m, axis=1).max(1) <= 2) & (m.max((1, 2)) > 2) & (np.ptp(b, axis=1).max(1) > 8)
        streak = max(streak, float(flat.mean()))
    twins = {} if "4x3" not in frames else dict(
        n43=twin(load(frames["4x3"]), wide, 4 / 3), n169=twin(load(frames["16x9"]), wide, 16 / 9),
        again=bool((load(frames["again"]) != wide).any()))
    return dict(**twins, ratio=round(w / h, 2), void=void, gap=gap, flat=flat16, dark=dark, streak=round(streak, 4),
                edge=edge_gap(undrawn, w / h), edge169=edge_gap(undrawn, 16 / 9))


def look_twin(frame: np.ndarray, without: np.ndarray, edge: int = 16) -> dict:
    """What one enhancement does to a frame, over its `edge`-pixel blocks: the share it changes, the
    most a block is lifted and dropped, and the share of the frame it blows out to white."""
    h, w, _ = frame.shape
    h, w = h // edge * edge, w // edge * edge
    blocks = [f[:h, :w].reshape(h // edge, edge, w // edge, edge, 3).mean((1, 3, 4)) for f in (frame, without)]
    d = blocks[0] - blocks[1]
    blown = (frame[:h, :w].min(2) >= 250) & (without[:h, :w].min(2) < 200)
    return dict(area=round(float((np.abs(d) > 4).mean()), 4), up=round(float(d.max()), 1),
                down=round(float(-d.min()), 1), blown=round(float(blown.mean()), 4))


def suspicion(m: dict) -> dict[str, float]:
    """Each test's reading of a frame, `1` and up a suspect."""
    left, mid, right = m["void"]
    twins = {} if "n43" not in m else {
        "column": m["n43"]["core"] / 0.002,
        "cull-edge": max(m["n169"]["core"] / 0.001, m["n169"]["edge"] / 0.05),
    }
    return {
        **twins,
        "edge": m.get("edge", 0.0) / 0.001,
        "void": (max(left, right) - mid) / 0.25 if mid < 0.5 else 0.0,
        "streak": m["streak"] / 0.05,
        "gap": max(m["gap"]) / 0.01,
        "flat": (m["flat"] - m["dark"]) / 0.6,
        "dark": m["dark"] / 0.98,
        **look_suspicion(m.get("looks", {})),
    }


def look_suspicion(looks: dict) -> dict[str, float]:
    """The enhancements' own readings (`--looks`)."""
    out = {}
    if light := looks.get("nolight"):
        out["light"] = max(light["up"] / 90, light["down"] / 90, light["blown"] / 0.01)
    if ssao := looks.get("nossao"):
        out["ssao"] = max(ssao["down"] / 40, ssao["up"] / 4)
    if fade := looks.get("nofade"):
        out["fade"] = fade["area"] / 0.15
    return out


def run_case(exe: Path, c: dict, out: Path, lines: int, shape: float, layout: str,
             looks: list[str], wide_only: bool) -> tuple[object, float]:
    d = out / c["name"]
    d.mkdir(parents=True, exist_ok=True)
    if "LEGAIA_DIAG_FILM_WINDOW" in c["env"]:
        # The film's own frame file is every pass drawn, gigabytes of a wide one; the sweep reads its screenshots.
        c["env"].update(LEGAIA_DIAG_FILM_WINDOW_OUT=str(d), LEGAIA_RC_WALK_OUT=str(d / "engine.csv"))
        if not (d / "frames.raw").exists():
            (d / "frames.raw").symlink_to("/dev/null")
    env = {**os.environ, "XMODIFIERS": "@im=none", "LEGAIA_CAPTURE_NO_PRESENT": "1",
           "LEGAIA_DIAG_CLEAR_RGB": "%02x%02x%02x" % MARK,
           "LEGAIA_SCREENSHOT_WINDOW": f"{round(lines * shape / 2) * 2}x{lines}", **c["env"]}
    cmd = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=24G", str(exe), "play-window", "--no-audio",
           *c["args"], "--aspect", "window", "--ui-layout", layout,
           *([] if wide_only else ["--screenshot-aspects", "4:3,16:9"]),
           *(["--screenshot-looks", ",".join(looks)] if looks else []),
           "--screenshot-dir", str(d), "--screenshot-every", str(c["every"]), "--screenshot-last-tick", str(c["last"])]
    if c["pad"]:
        cmd += ["--pad-script", c["pad"]]
    if c["keys"]:
        cmd += ["--key-script", c["keys"]]
    t0 = time.monotonic()
    with open(d / "log", "w") as log:
        try:
            rc = subprocess.run(cmd, cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT, timeout=600).returncode
        except subprocess.TimeoutExpired:
            rc = "timeout"
    return rc, round(time.monotonic() - t0, 1)


def measure_case(name: str, d: Path, rc: object, secs: float, keep: bool) -> dict:
    rows, thumbs = [], []
    for wide in sorted(d.glob("tick_?????.png")):
        frames = {"wide": wide, **{k: wide.with_name(f"{wide.stem}_{k}.png") for k in ("4x3", "16x9", "again")}}
        if not frames["4x3"].exists():
            frames = {"wide": wide}
        if not all(p.exists() for p in frames.values()):
            continue
        m = measure(frames)
        without = {k: p for k in LOOKS if (p := wide.with_name(f"{wide.stem}_{k}.png")).exists()}
        m["looks"] = {k: look_twin(load(wide), load(p)) for k, p in without.items()}
        m["tick"] = int(wide.stem[5:])
        rows.append(m)
        strip = Image.new("RGB", (530 + 240, 240))
        strip.paste(Image.open(wide).convert("RGB").resize((530, 240)), (0, 0))
        if "4x3" in frames:
            strip.paste(diff_strip(frames).resize((240, 240)), (530, 0))
        ImageDraw.Draw(strip).text((3, 3), f"{m['tick']}", fill=(255, 255, 0))
        thumbs.append(strip)
        if not keep:
            for p in (*frames.values(), *without.values()):
                p.unlink()
    if thumbs:
        cols = 2
        sheet = Image.new("RGB", (772 * cols, 242 * -(-len(thumbs) // cols)))
        for i, t in enumerate(thumbs):
            sheet.paste(t, (772 * (i % cols), 242 * (i // cols)))
        sheet.save(d / "sheet.jpg", quality=80)
    result = dict(name=name, rc=rc, secs=secs, rows=rows)
    (d / "result.json").write_text(json.dumps(result))
    return result


def diff_strip(frames: dict[str, Path]) -> Image.Image:
    wide, narrow = load(frames["wide"]), load(frames["4x3"])
    h, w, _ = wide.shape
    x0, x1 = column(w, h, 4 / 3)
    return Image.fromarray(np.clip(np.abs(wide[:, x0:x1] - narrow[:, x0:x1]) * 4, 0, 255).astype("uint8"))


def worst(result: dict) -> dict[str, tuple[float, int]]:
    top: dict[str, tuple[float, int]] = {}
    for m in result["rows"]:
        for k, v in suspicion(m).items():
            if v > top.get(k, (0.0, 0))[0]:
                top[k] = (v, m["tick"])
    return top


def report(out: Path, pattern: str) -> None:
    results = [json.loads(p.read_text()) for p in sorted(out.glob("*/result.json"))]
    results = [r for r in results if re.search(pattern, r["name"])]
    ticks = sum(len(r["rows"]) for r in results)
    shapes = sorted({m["ratio"] for r in results for m in r["rows"][1:] if "ratio" in m})
    print(f"{len(results)} cases, {ticks} ticks, {sum(r['secs'] for r in results) / 60:.0f} min, "
          f"drawn at {', '.join(map(str, shapes)) or '?'} to 1")
    for r in results:
        if r["rc"] != 0 or not r["rows"]:
            print(f"  no frames or failed: {r['name']} (exit {r['rc']}, {len(r['rows'])} ticks)")
        if any(m.get("again") for m in r["rows"]):
            print(f"  control differs (a second draw of one tick is not the first): {r['name']}")
    for test in ("edge", "column", "cull-edge", "void", "streak", "gap", "flat", "dark", "light", "ssao", "fade"):
        hits = sorted(((worst(r).get(test, (0, 0)), r["name"]) for r in results), reverse=True)
        hits = [h for h in hits if h[0][0] >= 1]
        print(f"\n{test}: {len(hits)} suspects")
        for (v, tick), name in hits:
            print(f"  {v:8.1f}  {name} @ {tick}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--out", type=Path, help="one directory per case under here")
    ap.add_argument("--group", action="append", choices=[*GROUPS], help="default: all; repeatable")
    ap.add_argument("--filter", default="", help="only cases whose name matches this regex")
    ap.add_argument("--shard", metavar="K/N", help="every Nth case from the Kth, to split a sweep over runs")
    ap.add_argument("--exe", type=Path, default=REPO / "target/release-test/legaia-engine")
    ap.add_argument("--lines", type=int, default=LINES, help="the window's height, a multiple of 240")
    ap.add_argument("--shape", type=float, default=SHAPE, help="the window's width over its height")
    ap.add_argument("--ui-layout", default="original",
                    help="the UI layout preset; a preset that spreads the HUD shows it in `column` too")
    ap.add_argument("--looks", type=lambda v: v.split(","), default=[],
                    help=f"also draw each tick without parts of the default look: {','.join(LOOKS)}")
    ap.add_argument("--wide-only", action="store_true",
                    help="draw no 4:3 and 16:9 twins: `edge`, `gap` and `void` alone, in a third of the time")
    ap.add_argument("--jobs", type=int, default=3, help="measuring processes; the window runs one at a time")
    ap.add_argument("--keep", action="store_true", help="leave the full frames on disk")
    ap.add_argument("--again", action="store_true", help="run cases that already have a result")
    ap.add_argument("--list", action="store_true", help="print the cases and stop")
    ap.add_argument("--report", action="store_true", help="rank the results already in --out and stop")
    a = ap.parse_args()
    if not a.out and not a.list:
        ap.error("--out is needed")
    # The engine runs from the repo, so its paths are absolute.
    a.out, a.exe = a.out and a.out.resolve(), a.exe.resolve()
    if a.report:
        report(a.out, a.filter)
        return 0
    if not os.environ.get("LEGAIA_DISC_BIN") or not os.environ.get("DISPLAY"):
        print("[skip] no LEGAIA_DISC_BIN or no display")
        return 0
    cases = [c for g in (a.group or GROUPS) for c in GROUPS[g](a.exe) if re.search(a.filter, c["name"])]
    if a.shard:
        k, n = map(int, a.shard.split("/"))
        cases = cases[k - 1 :: n]
    if a.list:
        for c in cases:
            print(c["name"], *c["args"])
        return 0

    def show(i: int, r: dict) -> None:
        top = " ".join(f"{k}={v:.1f}@{t}" for k, (v, t) in worst(r).items() if v >= 1)
        print(f"[{i}/{len(cases)}] {r['name']}: {len(r['rows'])} ticks, {r['secs']}s {top}", flush=True)

    with concurrent.futures.ProcessPoolExecutor(max_workers=a.jobs) as pool:
        waiting: dict = {}
        for i, c in enumerate(cases, 1):
            if (a.out / c["name"] / "result.json").exists() and not a.again:
                continue
            rc, secs = run_case(a.exe, c, a.out, a.lines, a.shape, a.ui_layout, a.looks, a.wide_only)
            waiting[pool.submit(measure_case, c["name"], a.out / c["name"], rc, secs, a.keep)] = i
            # Frames wait on disk until measured: hold the next run while behind.
            while len(waiting) > 2 * a.jobs or any(f.done() for f in waiting):
                done, _ = concurrent.futures.wait(waiting, return_when=concurrent.futures.FIRST_COMPLETED)
                for f in done:
                    show(waiting.pop(f), f.result())
        for f in concurrent.futures.as_completed(waiting):
            show(waiting[f], f.result())
    report(a.out, a.filter)
    return 0


if __name__ == "__main__":
    sys.exit(main())
