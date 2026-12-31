#!/usr/bin/env python3
"""The played sound film set: the port's whole mix against retail's, with a pad script on.

    scripts/ci/played-sound-films.py --out target/played-sound            # the table
    scripts/ci/played-sound-films.py --check --out target/played-sound    # hold it to the baseline
    scripts/ci/played-sound-films.py --propose /tmp/ps.json               # a candidate baseline
    scripts/ci/played-sound-films.py --only town_to_map --verbose         # second by second
    scripts/ci/played-sound-films.py --set scripts/ci/film-sets/played-battle.txt \
        --baseline scripts/ci/played-battle-baseline.json --check   # an action's sound at the port's own pace
    scripts/ci/played-sound-films.py --self-test

The retail side is `scripts/mednafen/play-record.py`'s recording of a library state
(`captures/film-retail/played-sound/<name>/retail.wav`). The engine side plays the same state under
the same pad and is recorded off the hosts' audio director. Each second of the two is compared as
band envelopes (four bands and both sides, twenty rows a second) at the lag that fits it best:

  within   the share of seconds whose mean band difference is at most 2.5 dB
  level    the mean level over the film, engine less retail, in dB
  missing  seconds in which retail sounds and the engine, at every lag, is 20 dB under it
  extra    the reverse
  steady   the share of seconds inside the same 2.5 dB with nothing shifted: no lag past 0.1 s
  aligned  the share inside it on one alignment of the whole film, which may move by any number of
           seconds but pays for each move: a fight that ends five seconds later than retail's plays the
           field's track five seconds later, and `within`'s three seconds do not reach it
  clipped  samples at the 16-bit limit, retail's and the engine's: the SPU's own clamp on a loud
           fight, shown and not held (it follows the blows a fight rolls)

A film whose line ends in `follow` plays through scene loads: retail reads the disc for seconds there
and the engine does not, so each second is searched about the lag of the last one that fitted. Its
`within` says what plays after each load, and the lag column (`--verbose`) how long the load was.

The recordings are Mednafen's, so the engine's field reads, voice lines and fights run on its drive's
timing (`LEGAIA_FIELD_CD_TIMING` and `LEGAIA_BATTLE_CD_TIMING`, default `mednafen` here).

`--replay DIR` plays a `child` film on retail's own turns: `DIR/<state>.csv` is what
`scripts/mednafen/frame-cost-film.py <state> --pad <the film's pad>` wrote, and the engine takes each
pass's frame step and `rand()` word from it. What then still differs is not the fight's rolls. A film
whose line says `replay` is played so without the switch, off `captures/film-retail/played-sound-steps`,
and is owed when its log is missing.

A `cast` film is one battle action: the state's own recording (`captures/audio-pcm/<state>.wav`,
`audio-pcm.py --capture`), nobody on the pad, from the state to the action's end on the port. The
port runs its own frame steps on a console's CD timing, as a play session does, its rolls opening on
the state's `rand()` word and its score on the state's bar.

Retail runs at 59.826 vsyncs a second and the engine's film at 60, so both are put on vsyncs first.
A fight whose rolls or prompts part from retail's plays its cues at other times and lowers `within`
without a fault in the sound: read `level`, `missing` and `extra` there.

This never builds: `LEGAIA_ENGINE_BIN`, or target/release-test/legaia-engine, built with
`--features oracles`. Prints `[skip]` with no recording on this machine. Output is retail-derived:
never commit it. See docs/subsystems/audio/pcm.md, "Played sound".
"""
import argparse
import concurrent.futures
import csv
import hashlib
import importlib.util
import json
import os
import shlex
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SET = REPO / "scripts/ci/film-sets/played-sound.txt"
CACHE = REPO / "captures/film-retail/played-sound"
BASELINE = REPO / "scripts/ci/played-sound-baseline.json"
STEPS = REPO / "captures/film-retail/played-sound-steps"
CLIPS_AT = 32760  # the recording gain rounds the clamp to 32765
RETAIL_VSYNC, ENGINE_VSYNC, RATE = 59.826, 60.0, 44100
ROWS, SPAN = 20, 40  # envelope rows a second; rows a compared second spans
REACH_SECONDS = 3
WITHIN_DB, GONE_DB, SOUNDS_DB = 2.5, 20.0, 35.0
# (key, higher is better, slack): what a run may lose before the gate fails.
KEYS = (("within", True, 0.03), ("missing", False, 0), ("extra", False, 0),
        ("steady", True, 0.03), ("aligned", True, 0.03))
STEADY_ROWS = 2  # rows either way: a tenth of a second
MOVE_COST = 1.5  # dB of one second that a move of the film's alignment costs
ALIGN_SECONDS = 25
CASTS = REPO / "captures/audio-pcm"
ACTION_CLOSES = (0x50, 0x51)  # the action SM's closing states: the action is over behind them
LEVEL_SLACK = 0.3


def audio_pcm():
    spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts/ci/audio-pcm.py")
    mod = importlib.util.module_from_spec(spec)
    sys.modules["audio_pcm"] = mod
    spec.loader.exec_module(mod)
    return mod


def films(path):
    out = []
    for line in Path(path).read_text().splitlines():
        if f := shlex.split(line.split("#")[0]):
            name, state, seconds, kind, pad, *flags = f
            if unknown := set(flags) - {"follow", "replay"}:
                sys.exit(f"{Path(path).name}: {name} has unknown flags {sorted(unknown)}")
            out.append((name, state, int(seconds), kind, pad, "follow" in flags))
    return out


def replayed(path):
    """The films of a set whose line asks for retail's own turns."""
    lines = [shlex.split(line.split("#")[0]) for line in Path(path).read_text().splitlines()]
    return {f[0] for f in lines if "replay" in f[5:]}


def recording(a, film):
    """A film's retail side: its own folder's, or for an action the state's `audio-pcm.py` recording."""
    return CASTS / f"{film[1]}.wav" if film[3] == "cast" else Path(a.cache) / film[0] / "retail.wav"


def pad_spans(pad, vsyncs):
    out = []
    for item in pad.split(","):
        if "@" in item:
            button, _, when = item.partition("@")
            first, _, every = when.partition("+")
            out += [f"{v}-{v + 3}:{button}" for v in range(int(first), vsyncs, int(every))]
        else:
            out.append(item)
    return ",".join(out)


def samples(wav, gain):
    import numpy as np

    raw = Path(wav).read_bytes()[44:]
    return np.frombuffer(raw[: len(raw) // 4 * 4], "<i2").reshape(-1, 2) / gain


def envelopes(pcm, vsync_rate, bands, floor):
    """Band and side levels in dB, `ROWS` rows to every sixty vsyncs."""
    import numpy as np

    n = 4096
    hop = RATE * 60 / vsync_rate / ROWS
    window, f = np.hanning(n)[:, None], np.fft.rfftfreq(n, 1 / RATE)
    rows = []
    for k in range(max(0, int((len(pcm) - n) / hop))):
        at = int(k * hop)
        p = np.abs(np.fft.rfft(pcm[at : at + n] * window, axis=0)) ** 2
        rows.append([p[(f >= lo) & (f < hi)].sum() for lo, hi in bands] + [*p.sum(axis=0)])
    return np.maximum(10 * np.log10(np.array(rows) * 8 / 3 / (n * n) + 1e-3), floor)


def score(r, e, follow=False):
    """`(row, seconds)` of two envelope arrays (bands, then left and right). With `follow` the lags searched
    lie about the last second that fitted, not about zero."""
    import numpy as np

    n, reach = min(len(r), len(e)), REACH_SECONDS * ROWS
    seconds, inside, missing, extra, level, about = [], 0, 0, 0, [], 0
    for s in range(0, n - SPAN + 1, ROWS):
        lags = [d for d in range(max(about - reach, -s), about + reach + 1) if s + d + SPAN <= len(e)]
        if not lags:
            break
        mine, theirs = r[s : s + SPAN], {d: e[s + d : s + d + SPAN] for d in lags}
        mad, _, lag = min((np.abs(mine - t).mean(), abs(d), d) for d, t in theirs.items()) if not follow else \
            min((np.abs(mine - t).mean(), abs(d - about), d) for d, t in theirs.items())
        rl, el = mine[:, -2:].mean(), theirs[lag][:, -2:].mean()
        loudest = max(t[:, -2:].mean() for t in theirs.values())
        quietest = min(t[:, -2:].mean() for t in theirs.values())
        inside += mad <= WITHIN_DB
        if follow and mad <= WITHIN_DB and rl > SOUNDS_DB:
            about = lag
        missing += bool(rl > SOUNDS_DB and loudest < rl - GONE_DB)
        extra += bool(quietest > SOUNDS_DB and quietest > rl + GONE_DB)
        level.append(el - rl)
        seconds.append((s // ROWS, mad, lag / ROWS, rl, el, (theirs[lag] - mine).mean(axis=0)))
    row = {"within": round(inside / max(1, len(seconds)), 3),
           "level": round(float(np.mean(level)), 2) if level else 0.0,
           "missing": missing, "extra": extra}
    return row, seconds


def steady(r, e):
    """The share of the seconds `score` reads that fit where they stand."""
    import numpy as np

    n, inside, total = min(len(r), len(e)), 0, 0
    for s in range(0, n - SPAN + 1, ROWS):
        lags = [d for d in range(-min(s, STEADY_ROWS), STEADY_ROWS + 1) if s + d + SPAN <= len(e)]
        inside += min(np.abs(r[s : s + SPAN] - e[s + d : s + d + SPAN]).mean() for d in lags) <= WITHIN_DB
        total += 1
    return round(inside / max(1, total), 3)


def aligned(r, e):
    """`(share, moves)` on the cheapest path of lags through the film: `moves` lists `(second, lag)`
    where the path moves. A row either way is drift and nearly free, any other move costs `MOVE_COST`."""
    import numpy as np

    n, reach = min(len(r), len(e)), ALIGN_SECONDS * ROWS
    starts, lags = range(0, n - SPAN + 1, ROWS), np.arange(-reach, reach + 1)
    if not len(starts):
        return 0.0, []
    # Each second's difference at every lag, off running sums of the row differences.
    cost = np.full((len(starts), len(lags)), 99.0)
    for j, d in enumerate(lags):
        lo, hi = max(0, -d), min(n, len(e) - d)
        if hi - lo < SPAN:
            continue
        sums = np.concatenate([[0], np.cumsum(np.abs(r[lo:hi] - e[lo + d : hi + d]).mean(axis=1))])
        for i, s in enumerate(starts):
            if s >= lo and s + SPAN <= hi:
                cost[i, j] = (sums[s + SPAN - lo] - sums[s - lo]) / SPAN
    here, back, index = cost[0] + np.abs(lags) * 0.01, [], np.arange(len(lags))
    for row in cost[1:]:
        best, came = here.copy(), index.copy()
        for k in (-1, 1):
            near = np.full(len(lags), np.inf)
            near[max(0, -k) : len(lags) - max(0, k)] = here[max(0, k) : len(lags) - max(0, -k)] + 0.05
            came = np.where(near < best, index + k, came)
            best = np.minimum(best, near)
        cheapest = int(here.argmin())
        came = np.where(here[cheapest] + MOVE_COST < best, cheapest, came)
        best = np.minimum(best, here[cheapest] + MOVE_COST)
        back.append(came)
        here = best + row
    path = [int(here.argmin())]
    for came in reversed(back):
        path.append(int(came[path[-1]]))
    path.reverse()
    share = np.mean([cost[i, j] <= WITHIN_DB for i, j in enumerate(path)])
    moves = [(i, lags[j] / ROWS) for i, j in enumerate(path) if i == 0 or abs(j - path[i - 1]) > 1]
    return round(float(share), 3), moves


def action_end(band):
    """The tick the first action is over on, off the recorder's `.band` lines (their first field is the
    action state), or the recording's length."""
    states = [int(line.split()[0]) for line in Path(band).read_text().splitlines()]
    closing = False
    for t, s in enumerate(states):
        if closing and s not in ACTION_CLOSES:
            return t
        closing = s in ACTION_CLOSES
    return len(states)


def replay_tracks(rows: list[dict]) -> tuple[str, str]:
    """The step track and the `rand()` track (`LEGAIA_CAST_STEP_TRACK`, `LEGAIA_CAST_RAND_TRACK`) of
    a recorded fight, one line a battle pass, up to the pass that leaves the fight."""
    passes: list[list[dict]] = []
    for r in rows:
        if not passes or passes[-1][0]["frame"] != r["frame"]:
            passes.append([dict(r), r])
        passes[-1][1] = r
    band = [int(p[0]["st7"]) for p in passes]
    # Past the action machine's last state the word is another mode's.
    end = next((i for i, b in enumerate(band) if 0x90 < b < 0xFE), len(band))
    passes = passes[:end]
    # Between two turns of a round the port's byte reads 0 where retail's reads 0x5A, on the pass that
    # deals the next fighter's action, and behind the first round it rests on 0x5A through the command
    # menu where retail's reads 0xFF.
    turns = {id(p) for i, p in enumerate(passes)
             if band[i] == 0x5A and i + 1 < len(passes) and band[i + 1] not in (0x5A, 0xFF)}
    for p in passes:
        if p[0]["st7"] in ("254", "255"):
            p[0]["st7"] = "90"
    if not passes:
        return "", ""

    def key(r):
        return f"{r['st7']} {r['phase'] if int(r['st7']) in (0x35, 0x36, 0x70) else 0}"

    steps = [f"{key(p[0])} {p[0]['step']} {q[0]['newest']}" for p, q in zip(passes, passes[1:])
             if id(p) not in turns]
    first = passes[0][0]["rand"]
    skip = 1 + (len(passes) > 1 and passes[1][0]["rand"] == first)
    words = [f"{'turn' if id(p) in turns else key(p[0])} {p[0]['rand']}" for p in passes[skip:]]
    # The port's menu runs another number of passes: hold the word the round's start opened on.
    if menu := [i for i, w in enumerate(words) if w.startswith("0 0 ")]:
        words[menu[-1] + 1:menu[-1] + 1] = [words[menu[-1]]] * 120
    return "\n".join(steps) + "\n", "\n".join(["every-pass", f"opening {first}"] + words) + "\n"


def replay_env(a, name: str, state: str, work: Path) -> dict[str, str]:
    """The child's variables that play `state`'s fight on its recording: every fight that has one under
    `--replay`, and always a film whose line says `replay`, which is not scored without its log."""
    asked = name in a.replayed
    folder = a.replay or (STEPS if asked else None)
    log = Path(folder) / f"{state}.csv" if folder else None
    if log is None or not log.is_file():
        if asked:
            raise FileNotFoundError(f"no steps recorded for {state} ({log})")
        return {}
    with log.open() as f:
        steps, words = replay_tracks(list(csv.DictReader(f)))
    (work / "replay.step").write_text(steps)
    (work / "replay.rand").write_text(words)
    return {"LEGAIA_CAST_STEP_TRACK": str(work / "replay.step"),
            "LEGAIA_CAST_RAND_TRACK": str(work / "replay.rand"), "LEGAIA_DIAG_AUDIO_WAV_LAG": "0"}


def run_film(pcm, a, exe, film):
    name, state, seconds, kind, pad, follow = film
    retail = recording(a, film)
    if not retail.is_file():
        return None, "no recording"
    work = Path(a.out).resolve() / name
    work.mkdir(parents=True, exist_ok=True)
    pad, library = pad_spans(pad, seconds * 60), REPO / "saves/library"
    pcm._task.lines = []
    if kind == "film":
        wav = pcm.engine_film_wav(exe, state, work, library, seconds, pad)
    else:
        disc = os.environ.get("LEGAIA_DISC_BIN")
        if not disc:
            return None, "LEGAIA_DISC_BIN is unset"
        own = {}
        if kind == "cast":
            # As a play session prices it, off its own frames; a pad script lets go of the drive.
            own, pad = {"own_step": True}, "1-2:L2"
        try:
            extra = replay_env(a, name, state, work)
        except FileNotFoundError as missing:
            return None, str(missing)
        if kind != "cast" and not extra:
            # A still's pin on the frame step is no play session's.
            own = {"own_step": True}
        wav = pcm.engine_cast_wav(exe, state, work, library, Path(disc), mix_seconds=seconds, pad=pad,
                                  extra=extra, **own)
    if wav is None:
        return None, "; ".join(pcm._task.lines) or "the engine wrote no recording"
    theirs, ours = samples(retail, pcm.MEDNAFEN_RECORD_GAIN), samples(wav, 1.0)
    if len(ours) < 0.95 * seconds * RATE:
        return None, f"the engine recording stops at {len(ours) / RATE:.0f} of {seconds} s"
    if kind == "cast":
        end = min(seconds, max(3, action_end(wav.with_suffix(".band")) / 60))
        theirs = theirs[: int(end * 60 / RETAIL_VSYNC * RATE)]
        ours = ours[: int((end + REACH_SECONDS) * RATE)]
    r, e = (envelopes(theirs, RETAIL_VSYNC, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB),
            envelopes(ours, ENGINE_VSYNC, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB))
    row, table = score(r, e, follow)
    row["steady"] = steady(r, e)
    row["aligned"], moves = aligned(r, e)
    row["clipped"] = [int((abs(x) >= CLIPS_AT).sum()) for x in (theirs, ours)]
    row["recording"] = hashlib.sha1(retail.read_bytes()).hexdigest()[:12]
    # The seconds behind the row, for the site's timelines (`film-timelines.py`).
    (work / "seconds.json").write_text(json.dumps([[at, round(float(mad), 2)] for at, mad, *_ in table]) + "\n")
    lines = []
    if a.verbose:
        lines.append("    aligned: " + ", ".join(f"{at} s at {lag:+.2f} s" for at, lag in moves))
        for at, mad, lag, rl, el, diff in table:
            lines.append(f"    {at:3d} s  {mad:4.1f} dB at {lag:+.2f} s  level {rl:4.1f} -> {el:4.1f}  "
                  + " ".join(f"{v:+5.1f}" for v in diff) + ("  <" if mad > WITHIN_DB else ""))
    if not a.keep:
        wav.unlink()
    return row, "\n".join(lines)


def compare(base, got, errors, names):
    failures, rises = [], []
    for name in names:
        g, w = got.get(name), base.get(name)
        if g is None or w is None or g["recording"] != w["recording"]:
            failures.append(f"{name}: " + (errors.get(name, "not measured") if g is None else "no baseline row"
                            if w is None else f"recording {g['recording']}, the baseline holds {w['recording']}"))
            continue
        for k, up, slack in KEYS:
            if k not in w:
                continue
            gain = (g[k] - w[k]) * (1 if up else -1)
            if gain < -slack:
                failures.append(f"{name}: {k} {w[k]} -> {g[k]}")
            elif gain > slack:
                rises.append(f"{name}: {k} {w[k]} -> {g[k]}")
        if abs(g["level"]) > abs(w["level"]) + LEVEL_SLACK:
            failures.append(f"{name}: level {w['level']} -> {g['level']} dB")
    return failures, rises


def self_test():
    import numpy as np

    rng = np.random.default_rng(1)
    r = 50 + 10 * rng.random((400, 6)).repeat(1, axis=0)
    same, _ = score(r, np.vstack([r[:1]] * 4 + [r]))
    quiet, _ = score(r, np.full_like(r, 5.0))
    loud, _ = score(np.full_like(r, 5.0), r)
    ok = same["within"] == 1.0 and not same["missing"] and not same["extra"]
    ok &= quiet["missing"] == 19 and quiet["within"] == 0 and loud["extra"] == 19
    # Two loads of two seconds each: the second is out of reach without following.
    tune = 50 + 10 * rng.random((1200, 6))
    late = np.vstack([tune[:400], np.full((40, 6), 5.0), tune[400:800], np.full((40, 6), 5.0), tune[800:]])
    ok &= score(late, tune, True)[0]["within"] > 0.85 > score(late, tune)[0]["within"]
    # A film that ends its fight eight seconds late, and one whose sound stands half a second off.
    gone = np.vstack([tune[:400], 50 + 10 * rng.random((160, 6)), tune[400:]])
    share, moves = aligned(tune, gone)
    ok &= share > 0.9 > score(tune, gone)[0]["within"] and [m[1] for m in moves] == [0.0, 8.0]
    ok &= steady(tune, tune) == 1.0 and steady(tune[10:], tune) == 0.0 and aligned(tune[10:], tune)[0] == 1.0
    row = lambda **k: {"recording": "r", "within": 0.9, "level": 0.0, "missing": 0, "extra": 0, **k}
    base = {n: row() for n in "abcde"}
    got = {"a": row(within=0.88), "b": row(within=0.8), "c": row(missing=1), "d": row(level=-0.5), "e": row(within=1.0)}
    failures, rises = compare(base, got, {}, list("abcdef"))
    ok &= [f[0] for f in failures] == list("bcdf") and [f[0] for f in rises] == ["e"]
    # The menu byte, a turn change's lone 0x5A pass and the mode behind the fight.
    fight = [{"frame": i, "st7": b, "phase": 0, "step": 2, "newest": 9, "rand": i}
             for i, b in enumerate(["0", "12", "90", "10", "90", "255", "10", "200"])]
    ok &= [w[:-2] for w in replay_tracks(fight)[1].split("\n")[2:-1]] == ["12 0", "turn", "10 0", "90 0", "90 0", "10 0"]
    ok &= replayed(SET) == {"map_fight", "dome"} and not any(f[5] for f in films(SET) if f[0] in replayed(SET))
    ok &= pad_spans("1-4:A,B@10+20", 40) == "1-4:A,10-13:B,30-33:B"
    print("self-test ok" if ok else f"self-test failed: {same} {quiet} {loud} {failures} {rises}")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--out", default=str(REPO / "target/played-sound"))
    ap.add_argument("--cache", default=str(CACHE))
    ap.add_argument("--baseline", default=str(BASELINE))
    ap.add_argument("--jobs", type=int, default=1, help="films played side by side, the same report")
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--verbose", action="store_true", help="print every second")
    ap.add_argument("--keep", action="store_true", help="keep the engine's recordings")
    ap.add_argument("--check", action="store_true", help="fail below the baseline or on an owed film")
    ap.add_argument("--replay", metavar="DIR", help="play the fights on the steps and words recorded in DIR")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    a.replayed = replayed(a.set)
    baseline = Path(a.baseline)
    if a.propose and Path(a.propose).resolve() in (BASELINE.resolve(), baseline.resolve()):
        sys.exit("--propose writes a candidate, never the committed baseline")
    if a.check and not baseline.exists():
        print(f"[skip] {baseline.name} is not committed; --propose writes a candidate")
        return 0
    only = set(a.only.split(",")) if a.only else None
    todo = [f for f in films(a.set) if not only or f[0] in only]
    if only and (unknown := only - {f[0] for f in todo}):
        sys.exit(f"--only names no film of {Path(a.set).name}: {', '.join(sorted(unknown))}")
    if not any(recording(a, f).is_file() for f in todo):
        print(f"[skip] none of {Path(a.set).name}'s {len(todo)} recordings is on this machine")
        return 0
    exe = Path(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine").resolve()
    if not exe.is_file():
        sys.exit(f"no engine binary at {exe}: build legaia-engine with --features oracles")
    # Both engine sides stand the sounding score on the state's own bar.
    os.environ.setdefault("LEGAIA_SEAT_SCORE_FILM", "1")
    # The recordings are Mednafen's, so the field's reads and voice lines run on its drive.
    os.environ.setdefault("LEGAIA_FIELD_CD_TIMING", "mednafen")
    if any(f[3] == "cast" for f in todo):
        # An action is heard as it is played, on a console's drive.
        os.environ.setdefault("LEGAIA_BATTLE_CD_TIMING", "console")
    else:
        # A fight's too: its entry, voice waits and side-band reads otherwise run on PCSX-Redux's,
        # and the first prompt opens a button press early.
        os.environ.setdefault("LEGAIA_BATTLE_CD_TIMING", "mednafen")
    pcm, rows, errors = audio_pcm(), {}, {}
    wide = max(len(f[0]) for f in todo)
    print(f"{'film':{wide}} within steady aligned  level  missing  extra  clipped")
    with concurrent.futures.ThreadPoolExecutor(max(1, a.jobs)) as pool:
        for film, (row, note) in zip(todo, pool.map(lambda f: run_film(pcm, a, exe, f), todo)):
            if row is None:
                errors[film[0]] = note
                print(f"{film[0]:{wide}} {note}", flush=True)
                continue
            rows[film[0]] = row
            if note:
                print(note)
            print(f"{film[0]:{wide}} {row['within']:6.3f} {row['steady']:6.3f} {row['aligned']:7.3f} "
                  f"{row['level']:+6.2f} {row['missing']:8d} {row['extra']:6d} "
                  f"{row['clipped'][0]:5d} -> {row['clipped'][1]}", flush=True)
    if not (a.check or a.propose):
        return 0
    base = json.loads(baseline.read_text())["films"] if baseline.exists() else {}
    names = [f[0] for f in todo]
    failures, rises = compare(base, rows, errors, names)
    print(f"[played-sound-films] {len(rows)} of {len(names)} films measured; {len(failures)} below baseline or "
          f"owed, {len(rises)} above")
    for tag, lines in (("below", failures), ("above", rises)):
        for line in lines:
            print(f"  [{tag}] {line}")
    if a.propose:
        Path(a.propose).write_text(json.dumps({"films": dict(sorted({**base, **rows}.items()))}, indent=2) + "\n")
        print(f"[propose] {a.propose}")
    return 1 if (a.check and failures) else 0


if __name__ == "__main__":
    raise SystemExit(main())
