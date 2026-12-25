#!/usr/bin/env python3
"""The played sound film set: the port's whole mix against retail's, with a pad script on.

    scripts/ci/played-sound-films.py --out target/played-sound            # the table
    scripts/ci/played-sound-films.py --check --out target/played-sound    # hold it to the baseline
    scripts/ci/played-sound-films.py --propose /tmp/ps.json               # a candidate baseline
    scripts/ci/played-sound-films.py --only town_to_map --verbose         # second by second
    scripts/ci/played-sound-films.py --self-test

The retail side is `scripts/mednafen/play-record.py`'s recording of a library state
(`captures/film-retail/played-sound/<name>/retail.wav`). The engine side plays the same state under
the same pad and is recorded off the hosts' audio director. Each second of the two is compared as
band envelopes (four bands and both sides, twenty rows a second) at the lag that fits it best:

  within   the share of seconds whose mean band difference is at most 2.5 dB
  level    the mean level over the film, engine less retail, in dB
  missing  seconds in which retail sounds and the engine, at every lag, is 20 dB under it
  extra    the reverse
  clipped  samples at the 16-bit limit, retail's and the engine's: the SPU's own clamp on a loud
           fight, shown and not held (it follows the blows a fight rolls)

A film whose line ends in `follow` plays through scene loads: retail reads the disc for seconds there
and the engine does not, so each second is searched about the lag of the last one that fitted. Its
`within` says what plays after each load, and the lag column (`--verbose`) how long the load was.

The recordings are Mednafen's, so the engine's field reads and voice lines run on its drive's timing
(`LEGAIA_FIELD_CD_TIMING`, default `mednafen` here).

Retail runs at 59.826 vsyncs a second and the engine's film at 60, so both are put on vsyncs first.
A fight whose rolls or prompts part from retail's plays its cues at other times and lowers `within`
without a fault in the sound: read `level`, `missing` and `extra` there.

This never builds: `LEGAIA_ENGINE_BIN`, or target/release-test/legaia-engine, built with
`--features oracles`. Prints `[skip]` with no recording on this machine. Output is retail-derived:
never commit it. See docs/subsystems/audio/pcm.md, "Played sound".
"""
import argparse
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
CLIPS_AT = 32760  # the recording gain rounds the clamp to 32765
RETAIL_VSYNC, ENGINE_VSYNC, RATE = 59.826, 60.0, 44100
ROWS, SPAN = 20, 40  # envelope rows a second; rows a compared second spans
REACH_SECONDS = 3
WITHIN_DB, GONE_DB, SOUNDS_DB = 2.5, 20.0, 35.0
# (key, higher is better, slack): what a run may lose before the gate fails.
KEYS = (("within", True, 0.03), ("missing", False, 0), ("extra", False, 0))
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
            name, state, seconds, kind, pad, *follow = f
            out.append((name, state, int(seconds), kind, pad, bool(follow)))
    return out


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


def run_film(pcm, a, exe, film):
    name, state, seconds, kind, pad, follow = film
    retail = Path(a.cache) / name / "retail.wav"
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
        wav = pcm.engine_cast_wav(exe, state, work, library, Path(disc), mix_seconds=seconds, pad=pad)
    if wav is None:
        return None, "; ".join(pcm._task.lines) or "the engine wrote no recording"
    theirs, ours = samples(retail, pcm.MEDNAFEN_RECORD_GAIN), samples(wav, 1.0)
    if len(ours) < 0.95 * seconds * RATE:
        return None, f"the engine recording stops at {len(ours) / RATE:.0f} of {seconds} s"
    row, table = score(envelopes(theirs, RETAIL_VSYNC, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB),
                       envelopes(ours, ENGINE_VSYNC, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB), follow)
    row["clipped"] = [int((abs(x) >= CLIPS_AT).sum()) for x in (theirs, ours)]
    row["recording"] = hashlib.sha1(retail.read_bytes()).hexdigest()[:12]
    if a.verbose:
        for at, mad, lag, rl, el, diff in table:
            print(f"    {at:3d} s  {mad:4.1f} dB at {lag:+.2f} s  level {rl:4.1f} -> {el:4.1f}  "
                  + " ".join(f"{v:+5.1f}" for v in diff) + ("  <" if mad > WITHIN_DB else ""))
    if not a.keep:
        wav.unlink()
    return row, ""


def compare(base, got, errors, names):
    failures, rises = [], []
    for name in names:
        g, w = got.get(name), base.get(name)
        if g is None or w is None or g["recording"] != w["recording"]:
            failures.append(f"{name}: " + (errors.get(name, "not measured") if g is None else "no baseline row"
                            if w is None else f"recording {g['recording']}, the baseline holds {w['recording']}"))
            continue
        for k, up, slack in KEYS:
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
    row = lambda **k: {"recording": "r", "within": 0.9, "level": 0.0, "missing": 0, "extra": 0, **k}
    base = {n: row() for n in "abcde"}
    got = {"a": row(within=0.88), "b": row(within=0.8), "c": row(missing=1), "d": row(level=-0.5), "e": row(within=1.0)}
    failures, rises = compare(base, got, {}, list("abcdef"))
    ok &= [f[0] for f in failures] == list("bcdf") and [f[0] for f in rises] == ["e"]
    ok &= pad_spans("1-4:A,B@10+20", 40) == "1-4:A,10-13:B,30-33:B"
    print("self-test ok" if ok else f"self-test failed: {same} {quiet} {loud} {failures} {rises}")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--set", default=str(SET))
    ap.add_argument("--out", default=str(REPO / "target/played-sound"))
    ap.add_argument("--cache", default=str(CACHE))
    ap.add_argument("--only", help="comma list of film names")
    ap.add_argument("--verbose", action="store_true", help="print every second")
    ap.add_argument("--keep", action="store_true", help="keep the engine's recordings")
    ap.add_argument("--check", action="store_true", help="fail below the baseline or on an owed film")
    ap.add_argument("--propose", metavar="PATH", help="write a candidate baseline (never the committed one)")
    ap.add_argument("--no-build", action="store_true", help="accepted for the gate's command shape; this never builds")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.propose and Path(a.propose).resolve() == BASELINE.resolve():
        sys.exit("--propose writes a candidate, never the committed baseline")
    if a.check and not BASELINE.exists():
        print(f"[skip] {BASELINE.name} is not committed; --propose writes a candidate")
        return 0
    only = set(a.only.split(",")) if a.only else None
    todo = [f for f in films(a.set) if not only or f[0] in only]
    if only and (unknown := only - {f[0] for f in todo}):
        sys.exit(f"--only names no film of {Path(a.set).name}: {', '.join(sorted(unknown))}")
    if not any((Path(a.cache) / f[0] / "retail.wav").is_file() for f in todo):
        print(f"[skip] none of {Path(a.set).name}'s {len(todo)} recordings is on this machine ({a.cache})")
        return 0
    exe = Path(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target/release-test/legaia-engine").resolve()
    if not exe.is_file():
        sys.exit(f"no engine binary at {exe}: build legaia-engine with --features oracles")
    # Both engine sides stand the sounding score on the state's own bar.
    os.environ.setdefault("LEGAIA_SEAT_SCORE_FILM", "1")
    # The recordings are Mednafen's, so the field's reads and voice lines run on its drive.
    os.environ.setdefault("LEGAIA_FIELD_CD_TIMING", "mednafen")
    pcm, rows, errors = audio_pcm(), {}, {}
    print(f"{'film':16} within  level  missing  extra  clipped")
    for film in todo:
        row, why = run_film(pcm, a, exe, film)
        if row is None:
            errors[film[0]] = why
            print(f"{film[0]:16} {why}", flush=True)
            continue
        rows[film[0]] = row
        print(f"{film[0]:16} {row['within']:6.3f} {row['level']:+6.2f} {row['missing']:8d} {row['extra']:6d} "
              f"{row['clipped'][0]:5d} -> {row['clipped'][1]}", flush=True)
    if not (a.check or a.propose):
        return 0
    base = json.loads(BASELINE.read_text())["films"] if BASELINE.exists() else {}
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
