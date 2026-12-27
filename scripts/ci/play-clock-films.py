#!/usr/bin/env python3
"""The port's battles on the timing a player gets, against Mednafen recordings.

    scripts/mednafen/frame-cost-film.py zora_glare_petrify_pre --frames 560 --out DIR/zora_glare_petrify_pre.csv
    scripts/ci/play-clock-films.py --retail DIR --out WORK                 # every recording in DIR
    scripts/ci/play-clock-films.py --retail DIR --out WORK --timing mednafen --filter zora_glare_petrify_pre
    scripts/ci/play-clock-films.py --retail DIR --out WORK --score-only    # the table off the films WORK holds
    scripts/ci/play-clock-films.py --retail DIR --arm-costs                # a module arm's cost on a console
    scripts/ci/play-clock-films.py --retail DIR --arm-rows                 # the arms as cost-tail rows

A play session, native and page, prices a battle on a console's timing
(`WorldToggles::battle_cd_timing`, `Console`). The cast-sequence films pair
PCSX-Redux recordings and the port on PCSX-Redux's timing, so they say nothing
of it. This holds the port on `--timing` (default `console`) to the nearest
recorded machine: a library state played on Mednafen a vsync at a time.

The engine side is `audio-pcm.py`'s cast child (the state seeded by
`retail-compare`, played on from its gate on its own steps) with the film
recorder on (`LEGAIA_DIAG_CAST_SEQ`). Both sides are put on the vsync the state
leaves the one it opens on. A row:

    step     the share of vsyncs, paired by state, on the recording's frame step
    passes   passes run, recording / port, over the states both run
    length   vsyncs in those states, recording / port, and the summed gap a state
    cues     ring cues matched by id in order, and their offsets' median and widest (vsyncs, port less recording)
    camera   median and ninetieth percentile of |yaw| (4096ths) and |TR z|, state-paired

Mednafen is a model of a console and not one: it takes `.22` of a polled frame
where a console takes a ninth, and waits on its GPU, which the play hosts
do not price. A gap under a voice line is therefore read beside `--timing
mednafen`. Report only: nothing here is a gate. See
docs/tooling/cast-sequence-oracle/play-clock.md.
"""

import argparse
import collections
import csv
import gzip
import importlib.util
import itertools
import os
import re
import statistics
import subprocess
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(spec)
sys.modules["audio_pcm"] = audio_pcm
spec.loader.exec_module(audio_pcm)


def state_step(st: Path) -> int | None:
    """The frame step `0x1F800393` a Mednafen state stands on."""
    raw = st.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    i = b.find(b"ScratchRAM.data8")
    return b[i + 16 + 4 + audio_pcm.FRAME_STEP] or None if i >= 0 else None


def film(exe: Path, label: str, timing: str, out: Path, extra: dict, steps: Path | None = None) -> bool:
    """The engine side of one state, `out/engine/*.csv`; on the step track `steps` when given."""
    (out / "engine").mkdir(parents=True, exist_ok=True)
    for f in (out / "engine").glob("*.csv"):
        f.unlink()
    keep = dict(os.environ)
    os.environ.update(extra)
    os.environ.update({
        "LEGAIA_BATTLE_CD_TIMING": timing,
        "LEGAIA_DIAG_CAST_SEQ": str((out / "engine").resolve()),
        "LEGAIA_DIAG_CAST_SEQ_BEGIN": "gate",
        # Counts, not pictures.
        "LEGAIA_DIAG_CAST_SEQ_EVERY": "1000000",
        "LEGAIA_DIAG_CAST_SEQ_TAIL": "400",
    })
    # The recording's length, not the cast's: the child plays on past the Done band.
    audio_pcm.CAST_DONE_TAIL = audio_pcm.CAST_RECORD_SECONDS * 60
    # The notes each blank keys are the recording's only where the score stands on its bar.
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    if st := audio_pcm.state_file(label, REPO / "saves" / "library", manifest):
        os.environ["LEGAIA_DIAG_FILM_SCORE_STATE"] = str(st)
        # The passes between the state and the next decide where the stream's rolls fall.
        if step := state_step(st):
            os.environ["LEGAIA_DIAG_GATE_FRAME_STEP"] = str(step)
    audio_pcm._task.lines = []
    library = Path(os.environ.get("LEGAIA_SAVES_LIBRARY", REPO / "saves" / "library"))
    try:
        # The still's pins on the frame step off; a replay that then misses its gate takes them back.
        for own_step in (True, False):
            audio_pcm.engine_cast_wav(exe, label, (out / "child").resolve(), library,
                                      Path(os.environ["LEGAIA_DISC_BIN"]), steps, own_step=own_step)
            if filmed(out):
                if not own_step:
                    print(f"[pinned] {label}: the gate is met on the still's frame step alone")
                break
    finally:
        os.environ.clear()
        os.environ.update(keep)
    # The child is ended by the film's own tail, so it writes no sound; anything else is worth a line.
    for line in audio_pcm._task.lines:
        if "wrote no recording" not in line:
            print(line)
    for f in (out / "child").glob("*.wav"):
        f.unlink()
    return filmed(out)


def filmed(out: Path) -> bool:
    meta = out / "engine" / "meta.csv"
    return meta.exists() and len(meta.read_text().splitlines()) > 2


def read(path: Path) -> list[dict]:
    with open(path) as f:
        return list(csv.DictReader(f))


def retail_rows(path: Path) -> list[dict]:
    """One row a vsync: state, pass, step, ring entry, camera, and the cues that came due."""
    out, ready, prev = [], [False] * 4, [-1] * 4
    last = None
    for r in read(path):
        v = int(r["vsync"])
        if v == last:
            continue
        cues = []
        if "cue0" in r:
            for i in range(4):
                cid = int(r[f"cue{i}"])
                now = cid >= 0 and int(r[f"cue_left{i}"]) == 0
                if now and (not ready[i] or prev[i] != cid):
                    cues.append(cid)
                ready[i], prev[i] = now, cid
        row = dict(t=v, st=int(r["st7"]), phase=int(r["phase"]), run=int(r["frame"]), step=int(r["step"]),
                   cost=int(r["newest"]), cpu=int(r["cpu"]), cues=cues)
        if "yaw" in r:
            row.update(yaw=int(r["yaw"]) % 4096, trz=int(r["trz"]))
        # The recorder pauses a moment behind the state, so the run it resumes in has lost its front.
        if out and row["run"] - out[-1]["run"] > RESUMED_FRAMES:
            row["resumed"] = True
        # A vsync the stepping skipped holds the row before it.
        while last is not None and v > last + 1:
            last += 1
            out.append(dict(out[-1], t=last, cues=[]))
        out.append(row)
        last = v
    return out


RESUMED_FRAMES = 8  # more frames missed than a slow step's


def step_track(rows: list[dict]) -> str:
    """The recording's frames as a `LEGAIA_CAST_STEP_TRACK`: `state phase step cost`, one a game frame."""
    frames: list[dict] = []
    for r in rows:
        if not frames or frames[-1]["run"] != r["run"]:
            frames.append(r)
    # The ring's newest entry on a frame is the one before's: the next frame shows its own.
    return "".join(f"{f['st']} {f['phase']} {f['step']} {g['cost']}\n" for f, g in zip(frames, frames[1:]))


def engine_rows(d: Path) -> list[dict]:
    cam = {int(r["tick"]): r for r in read(d / "cam.csv")}
    cues = collections.defaultdict(list)
    for r in read(d / "sfx.csv"):
        if r["kind"] == "ring":
            cues[int(r["tick"])].append(int(r["id"]))
    out = []
    for r in read(d / "meta.csv"):
        t = int(r["tick"])
        c = cam.get(t)
        row = dict(t=t, st=int(r["st7"]), phase=int(r["phase"]), run=int(r["pushes"]),
                   step=int(c["step"]) if c else 0, cost=int(r["cost"]), cues=cues.get(t, []))
        if c:
            row.update(yaw=int(c["yaw"]) % 4096, trz=int(c["trz"]))
        out.append(row)
    return out


MODULE_BANDS = (0x35, 0x36, 0x70)  # states a cast module runs its own arms in


def runs(rows: list[dict]) -> list[tuple[tuple[int, int], list[dict]]]:
    """The state runs, a module's band split by its arms: `((state, arm), rows)`."""
    out: list[tuple[tuple[int, int], list[dict]]] = []
    for r in rows:
        key = (r["st"], r["phase"] if r["st"] in MODULE_BANDS else 0)
        if not out or out[-1][0] != key:
            out.append((key, []))
        out[-1][1].append(r)
    return out


def pair_states(a, b):
    """The two sides' state runs, in order: the longest common run of states."""
    n, m = len(a), len(b)
    best = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        for j in range(m - 1, -1, -1):
            best[i][j] = best[i + 1][j + 1] + 1 if a[i][0] == b[j][0] else max(best[i + 1][j], best[i][j + 1])
    i = j = 0
    out = []
    while i < n and j < m:
        if a[i][0] == b[j][0]:
            out.append((a[i], b[j]))
            i, j = i + 1, j + 1
        elif best[i + 1][j] >= best[i][j + 1]:
            i += 1
        else:
            j += 1
    return out


def passes(rows: list[dict]) -> int:
    return len({r["run"] for r in rows})


def gap(a: int, b: int) -> int:
    d = (a - b) % 4096
    return min(d, 4096 - d)


def score(retail: list[dict], engine: list[dict]) -> dict | None:
    a, b = runs(retail), runs(engine)
    while b and b[0][0] != a[0][0]:
        b.pop(0)
    if not b:
        return None
    pairs = pair_states(a, b)
    # The opening state is entered part way on both sides, as is one a recording resumes in, and a
    # film ends inside its last:
    # there the two are held over the shorter's length.
    inner = []
    for p, q in pairs:
        if p is a[0] or p[1][0].get("resumed"):
            continue
        if p is a[-1] or q is b[-1]:
            n = min(len(p[1]), len(q[1]))
            p, q = (p[0], p[1][:n]), (q[0], q[1][:n])
        inner.append((p, q))
    if not inner:
        return None
    r0, e0 = inner[0][0][1][0]["t"], inner[0][1][1][0]["t"]
    step = same = 0
    yaw, trz, states = [], [], []
    for (st, p), (_, q) in inner:
        states.append((st, p[0]["t"] - r0, len(p), len(q), passes(p), passes(q),
                       statistics.median(r["cost"] for r in p), statistics.median(r["cost"] for r in q),
                       round(sum(r["step"] for r in p) / len(p), 2), round(sum(r["step"] for r in q) / len(q), 2)))
        step += max(len(p), len(q))
        for x, y in zip(p, q):
            same += x["step"] == y["step"]
            if "yaw" in x and "yaw" in y:
                yaw.append(gap(x["yaw"], y["yaw"]))
                trz.append(abs(x["trz"] - y["trz"]))
    end_r, end_e = inner[-1][0][1][-1]["t"], inner[-1][1][1][-1]["t"]
    rc = [(r["t"] - r0, c) for r in retail if r0 <= r["t"] <= end_r for c in r["cues"]]
    ec = [(r["t"] - e0, c) for r in engine if e0 <= r["t"] <= end_e for c in r["cues"]]
    left, cues = list(ec), []
    for t, c in rc:
        near = [x for x in left if x[1] == c]
        if near:
            m = min(near, key=lambda x: abs(x[0] - t))
            left.remove(m)
            cues.append((t, c, m[0] - t))
    return dict(step=same / step, states=states, passes=(sum(s[4] for s in states), sum(s[5] for s in states)),
                length=(sum(s[2] for s in states), sum(s[3] for s in states)),
                gap=sum(abs(s[2] - s[3]) for s in states), cues=cues, retail_cues=len(rc), extra_cues=len(left),
                yaw=yaw, trz=trz)


# Hblanks, `crates/engine-battle-loop/src/console_cost.rs`: a quiet blank's handler, a frame's first
# blank and the field behind it, what a frame's word reads under its work, and the stop watch's share
# of Mednafen's CPU and of a console's.
BLANK, FIRST_BLANK, FIELD, FRAME_IRQ = 17.7, 245.3, 263, -1.0
MEDNAFEN_POLLS, CONSOLE_POLLS = .214, .108
RUNGS = (241, 511, 721)
SUMMON_BAND = (0x35, 0x36)


def console_cost(cpu: int, tot: int, polled: bool) -> float:
    """A Mednafen pass's words on a console's drive: the work between its blanks, the polls at the
    console's share, or the GPU's wait where the recording's entry stands on it."""
    met = sum(cpu >= FIRST_BLANK + FIELD * n for n in range(4))
    work = cpu - BLANK * met - FRAME_IRQ
    if polled:
        work *= (1 - MEDNAFEN_POLLS) / (1 - CONSOLE_POLLS)
    work += FRAME_IRQ
    blank = FIRST_BLANK
    while work >= blank:
        work += BLANK
        blank += FIELD
    return max(work, tot if tot - cpu > 2 else 0)


def console_step(cost: float) -> int:
    return 1 + sum(cost >= r for r in RUNGS)


def closed(steps: list[int], width: int = 16) -> list[int]:
    """`steps` with each cheap stretch the cost ring cannot show filled in: a frame's step is the
    dearest of the last sixteen entries, so the least entry that leaves every such maximum as it is.
    A clamped frame (`4`) reads `3` behind its own, so it stands where it is."""
    low = [min(s, 3) for s in steps]
    tops = [max(low[i:i + width]) for i in range(max(1, len(low) - width + 1))]
    return [4 if s == 4 else min(tops[max(0, i - width + 1):i + 1] or tops[-1:]) for i, s in enumerate(steps)]


def folded(steps: list[int], least: int = 3) -> list[list[int]]:
    """Run-length `[pass, step]`, a run shorter than `least` passes on the clamp's edge (`3` / `4`) in
    the run before it."""
    out: list[list[int]] = []
    runs_ = [(k, len(list(g))) for k, g in itertools.groupby(steps)]
    at = 0
    for i, (k, n) in enumerate(runs_):
        edge = out and {k, out[-1][1]} == {3, 4} and n < least
        if not (edge or out and out[-1][1] == k):
            out.append([at, k])
        at += n
    return out


def arm_rows(path: Path, timing: str) -> None:
    """A recording's arms as rows of the console's or Mednafen's cost tails
    (`cast_module_frame_step.rs`): `(module, arm, pass, step)` wherever the step differs from the table's.

    A frame's last row holds its own pass's words. On its first the frame's CPU word is already its
    own while the total and the ring entry can still be the frame's before. The arm a recording opens in, or resumes in behind frames it missed, has no first pass to
    count from, so it takes a row only where all its passes read one step."""
    rows: list[dict] = []
    for r in read(path):
        if rows and rows[-1]["frame"] == r["frame"]:
            rows[-1] = dict(r, phase=rows[-1]["phase"], st7=rows[-1]["st7"])
        else:
            rows.append(r)
    name = path.stem.removesuffix("_mid_cast").removesuffix("_pre").removesuffix("_summon")
    capture = not path.stem.endswith("_summon_mid_cast")
    text = (REPO / "crates/engine-cast/src/cast_module_frame_step.rs").read_text()
    body = text[text.index("const CONSOLE_CAPTURE_ARM_STEPS" if capture else "const CONSOLE_ARM_STEPS"):]
    body = body[:body.index("\n];")]
    hits = [(n, int(e, 0), b) for n, e, b in
            re.findall(r"// ([a-z_]+)[^\n]*\n\s*\(\s*(0x[0-9A-Fa-f]+|\d+),\s*&\[(.*?)\],?\s*\)(?=,)", body, re.S) if n in name]
    if not hits:
        print(f"    // {path.stem}: no module of that name in the table")
        return
    _, module, table = max(hits, key=lambda h: len(h[0]))
    if module in [int(x, 0) for x in re.search(r"OWN_COST_CAPTURES: &\[u8\] = &\[(.*?)\]", text)[1].split(",") if x.strip()]:
        print(f"    // {path.stem}: runs on its own cost")
        return
    if capture:
        base = {int(a): int(b) for a, b in re.findall(r"\((\d+),\s*(\d+)\)", table)}
    else:
        # Mednafen reads its own table where it holds the module.
        own = text[text.index("const MEDNAFEN_ARM_STEPS"):]
        own = re.search(rf"\({module}, &\[(.*?)\]", own[:own.index("\n];")], re.S) if timing == "mednafen" else None
        table = own[1] if own else table
        base = {i: int(v) for i, v in enumerate(x for x in table.split(",") if x.strip()) if int(v)}
    band = [(int(a["phase"]), a, b) for a, b in zip(rows, rows[1:]) if int(b["st7"]) in ((0x70,) if capture else SUMMON_BAND)]
    arms, steps, resumed = [], [], set()
    for _, a, b in band:
        if int(b["frame"]) - int(a["frame"]) > 1:
            resumed.add(len(arms))
        cpu, tot = int(b["cpu"]), int(b["tot"])
        polled = int(a["xa"]) >= 6 and int(b["xa"]) >= 6
        cost = console_cost(cpu, tot, polled) if timing == "console" else max(cpu, tot)
        arms.append(int(b["phase"]))
        # A seek's wait is the drive's and no cost of the arm.
        steps.append(console_step(cost) if cpu < 2000 else steps[-1] if steps else 1)
    steps = closed(steps)
    print(f"    // {path.stem}")
    key_ = f"{module:#04X}".replace("0X", "0x") if capture else str(module)
    at_ = 0
    resumed.add(0)
    for arm, g in itertools.groupby(zip(arms, steps), key=lambda x: x[0]):
        read_ = folded(taken := [k for _, k in g])
        first = any(i in resumed for i in range(at_, at_ + len(taken)))
        at_ += len(taken)
        if first and len(read_) > 1 or arm == 0xFF or not capture and arm not in base:
            continue
        if read_[0][1] == base.get(arm):
            read_ = read_[1:]
        for at, k in read_:
            print(f"    ({key_}, {arm}, {at}, {k}),")


def arm_costs(path: Path) -> None:
    """Each summon arm's cost on a console, off the recording's own passes: tenth, median and
    ninetieth percentile and the frame steps those read."""
    rows: list[dict] = []
    for r in read(path):
        if not rows or rows[-1]["frame"] != r["frame"]:
            rows.append(r)
    arms = collections.defaultdict(list)
    for a, b in zip(rows, rows[1:]):
        # The next frame's words are this pass's; a seek's wait is no cost of the arm.
        if int(a["st7"]) in MODULE_BANDS and int(b["cpu"]) < 2000:
            polled = int(a["xa"]) >= 6 and int(b["xa"]) >= 6
            arms[int(a["phase"])].append(console_cost(int(b["cpu"]), int(b["tot"]), polled))
    for arm, v in sorted(arms.items()):
        if len(v) >= 8:
            c = [pct(v, q) for q in (.1, .5, .9)]
            steps = [1 + sum(x >= r for r in RUNGS) for x in c]
            print(f"    arm {arm:2}: {len(v):3} passes, {c[0]:.0f} / {c[1]:.0f} / {c[2]:.0f} hblanks, "
                  f"step {steps[0] if len(set(steps)) == 1 else '-'.join(map(str, sorted(set(steps))))}")


def pct(v: list, q: float):
    return sorted(v)[int(q * (len(v) - 1))] if v else None


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--retail", type=Path, required=True, help="directory of `frame-cost-film.py` rows, <label>.csv")
    ap.add_argument("--out", type=Path, help="the engine's films (not with --arm-costs)")
    ap.add_argument("--timing", default="console", choices=["console", "mednafen", "pcsx-redux"])
    ap.add_argument("--filter", default="", help="comma-separated labels")
    ap.add_argument("--exe", type=Path, default=REPO / "target" / "release-test" / "legaia-engine")
    ap.add_argument("--env", action="append", default=[], metavar="KEY=VALUE", help="for the engine child")
    ap.add_argument("--on-steps", action="store_true",
                    help="run the port on the recording's own steps: each pass then holds retail's pose, and "
                         "its price stands against the recording's entry")
    ap.add_argument("--score-only", action="store_true")
    ap.add_argument("--states", action="store_true", help="also print each state's row")
    ap.add_argument("--arm-costs", action="store_true",
                    help="only print what each module arm of the recordings costs on a console")
    ap.add_argument("--arm-rows", action="store_true",
                    help="only print the recordings' arms as rows of --timing's cost tails")
    a = ap.parse_args()
    if a.out is None and not (a.arm_costs or a.arm_rows):
        ap.error("--out is required")
    want = [f for f in a.filter.split(",") if f]
    labels = [p.stem for p in sorted(a.retail.glob("*.csv")) if not want or p.stem in want]
    if a.arm_rows:
        for label in labels:
            arm_rows(a.retail / f"{label}.csv", a.timing)
        return 0
    if a.arm_costs:
        for label in labels:
            print(label)
            arm_costs(a.retail / f"{label}.csv")
        return 0
    if not a.score_only and not os.environ.get("LEGAIA_DISC_BIN"):
        print("[skip] LEGAIA_DISC_BIN is unset")
        return 0
    if not labels:
        print(f"[skip] no recordings under {a.retail}")
        return 0
    print(f"timing {a.timing}")
    print("| Film | Step | Passes | Vsyncs | Summed gap | Cues | Offset median / widest | Yaw | TR z |")
    print("|---|---:|---|---|---:|---|---|---|---|")
    for label in labels:
        out = a.out / label
        retail = retail_rows(a.retail / f"{label}.csv")
        track = None
        if a.on_steps and not a.score_only:
            track = out / "recording.steps"
            track.parent.mkdir(parents=True, exist_ok=True)
            track.write_text(step_track(retail))
        if not a.score_only and not film(a.exe.resolve(), label, a.timing, out,
                                         dict(e.split("=", 1) for e in a.env), track):
            print(f"| {label} | no engine film (see {out / 'child'}) |")
            continue
        s = score(retail, engine_rows(out / "engine"))
        if s is None:
            print(f"| {label} | the two sides share no whole state |")
            continue
        dt = [d for _, _, d in s["cues"]]
        print(f"| {label} | {s['step']:.3f} | {s['passes'][0]} / {s['passes'][1]} | {s['length'][0]} / {s['length'][1]}"
              f" | {s['gap']} | {len(dt)} of {s['retail_cues']}, {s['extra_cues']} extra | "
              + (f"{statistics.median(dt):+g} / {max(dt, key=abs):+d}" if dt else "-")
              + f" | {pct(s['yaw'], .5)} / {pct(s['yaw'], .9)} | {pct(s['trz'], .5)} / {pct(s['trz'], .9)} |", flush=True)
        if a.states:
            for st in s["states"]:
                print(f"    {st[0][0]:#04x}/{st[0][1]:<3} at {st[1]:4}: vsyncs {st[2]:3} / {st[3]:3}, passes {st[4]:3} / {st[5]:3}, "
                      f"cost {st[6]:g} / {st[7]:g}, step {st[8]} / {st[9]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
