#!/usr/bin/env python3
"""Read page-sound-web.mjs's recordings: what the page played against what it was handed, and
against the native window's mix of the same scene.

    scripts/ci/page-sound-compare.py DIR                       # played against posted
    scripts/ci/page-sound-compare.py DIR --engine BIN          # and against the native window
    scripts/ci/page-sound-compare.py --self-test

Played against posted is sample by sample. The page's output is its engine's blocks times one
gain, so at a fixed distance between the two streams every sample is equal; each place where the
distance changes, or nothing fits, is printed with its time and length:

  gap    the output ran dry: frames of silence (or of the worklet's fade) with nothing skipped
  skip   frames handed over that never sounded (the loading window cuts its queue)
  silent the gain is zero (the sound switch)

Played against native is `played-sound-films.py`'s: band envelopes, second by second, at the lag
that fits best (`within`, `level`, `missing`, `extra`), and `steady` at one lag for the whole
scene. The page runs on its own display and output clocks, so the two are never equal to the
sample here; host-pair.mjs --audio is the comparison that is.

The window runs from the same scene with the same presses, and its default master volume. A scene
with a step the window has no switch for (`second`, `switch`, `settings`, `hidden`, `title`) is
read against the posted stream alone. The files are Sony-derived: scratch only.
See docs/tooling/host-drift/page-sound.md.
"""
import argparse
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
CHUNK = 256
NEEDLE = 1024  # frames that have to fit for the two streams to be put on a new distance
DISTINCT = 64  # and the sample values they need between them
TOL = 2.5 / 32768  # the gain node works in f32; the mix is 16-bit


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def played_stream(d, page):
    """The destination's frames from the first one the tap saw, holes in the tap's own numbering
    counted (`lost`) and left silent."""
    raw = np.fromfile(d / "played.f32", dtype="<f4").reshape(-1, 2)
    if not page["playedAt"]:
        return raw, 0, 0
    first = page["playedAt"][0][0]
    out = np.zeros((page["playedAt"][-1][0] + page["playedAt"][-1][1] - first, 2), np.float32)
    at = lost = 0
    want = first
    for frame, n in page["playedAt"]:
        lost += frame - want
        out[frame - first : frame - first + n] = raw[at : at + n]
        at += n
        want = frame + n
    return out, first, lost


def find(needle, hay, about, reach):
    """The offset in `hay` nearest `about` whose samples are `needle`'s, or None."""
    lo, hi = max(0, about - reach), min(len(hay) - len(needle), about + reach)
    # A quiet or flat stretch fits in many places.
    if hi < lo or np.abs(needle).max() < 8 * TOL or len(np.unique(needle)) < DISTINCT:
        return None
    # The needle's loudest sample screens the offsets.
    k = int(np.abs(needle[:, 0]).argmax()) if np.abs(needle[:, 0]).max() > TOL else int(np.abs(needle[:, 1]).argmax())
    hits = np.flatnonzero((np.abs(hay[lo + k : hi + k + 1] - needle[k]) <= TOL).all(axis=1)) + lo
    fits = [int(h) for h in hits if (np.abs(hay[h : h + len(needle)] - needle) <= TOL).all()]
    return min(fits, key=lambda h: abs(h - about)) if fits else None


def transport(played, posted, gain, rate):
    """`(events, exact)`: where the output left the posted stream, and the share of its frames that
    are the posted ones."""
    want = posted * gain
    events, exact = [], 0
    pos = None  # posted index of played index t is pos + t
    t, bad = 0, None
    while t + CHUNK <= len(played):
        c = played[t : t + CHUNK]
        ok = pos is not None and 0 <= pos + t and pos + t + CHUNK <= len(want) and \
            bool((np.abs(want[pos + t : pos + t + CHUNK] - c) <= TOL).all())
        if not ok:
            about = (pos + t) if pos is not None else 0
            hit = find(played[t : t + NEEDLE], want, about, len(want))
            if hit is not None:
                was, pos = pos, hit - t
                if was is not None:
                    start = bad if bad is not None else t
                    moved = pos - was  # < 0: the output waited; > 0: it skipped
                    quiet = np.abs(played[start:t]).max(initial=0) if t > start else 0
                    if moved < 0:
                        events.append(("gap", start / rate, -moved / rate, float(quiet)))
                    elif moved > 0:
                        events.append(("skip", start / rate, moved / rate, float(quiet)))
                    bad = start if moved == 0 else None
                ok = True
        if ok:
            exact += CHUNK
            if bad is not None and pos is not None and t > bad:
                # The chunks at the two edges are half sound.
                inner = played[bad + CHUNK : t - CHUNK]
                quiet = np.abs(inner if len(inner) else played[bad:t]).max()
                events.append(("silent" if quiet <= TOL else "differs", bad / rate, (t - bad) / rate, float(quiet)))
            bad = None
        elif bad is None and pos is not None:
            bad = t
        t += CHUNK
    if bad is not None and pos is not None:
        tail = np.abs(played[bad:t]).max(initial=0)
        # The posted stream was cut off where the log was taken.
        if pos + bad + CHUNK <= len(want):
            events.append(("silent" if tail <= TOL else "differs", bad / rate, (t - bad) / rate, float(tail)))
    return events, exact / max(1, t)


def native_mix(engine, page, work):
    sc = page["scene"]
    steps = sc.get("at", [])
    if sc.get("boot") or any(s[1] not in ("battle", "warp") for s in steps):
        return None
    ticks = int(page["seconds"] * 60)
    args = [engine, "play-window", "--disc", os.environ["LEGAIA_DISC_BIN"], "--scene", sc["scene"],
            "--screenshot-every", str(ticks), "--screenshot-dir", str(work), "--screenshot-last-tick", str(ticks)]
    if sc.get("pad"):
        args += ["--pad-script", ",".join(f"{a}-{b}:{k}" for a, b, k in sc["pad"])]
    if sc.get("coins"):
        args += ["--cheat-coins", str(sc["coins"])]
    wav = (work / "native.wav").resolve()
    env = dict(os.environ, LEGAIA_CAPTURE_AUDIO_WAV=str(wav), LEGAIA_CAPTURE_NO_PRESENT="1",
               LEGAIA_AUDIO_DETACHED="1", LEGAIA_DIAG_CAST_PACE="1", XMODIFIERS="@im=none")
    for s in steps:
        if s[1] == "battle":
            env["LEGAIA_CAPTURE_BATTLE"] = ",".join(str(x) for x in [s[0], *s[2:]])
        else:
            args += ["--key-script", f"{s[0]}:Ctrl+{s[3]}"]
    with tempfile.TemporaryDirectory(dir=work) as cwd:
        r = subprocess.run(args, env=env, cwd=cwd, capture_output=True, text=True, timeout=900)
    if not wav.is_file():
        print(f"    native: exit {r.returncode} {r.stderr[-400:]}")
        return None
    with wave.open(str(wav)) as w:
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").reshape(-1, 2).astype(np.float64)


def resampled(x, rate):
    """`x` at 44.1 kHz, its spectrum cut or padded."""
    n = round(len(x) * 44100 / rate)
    f = np.fft.rfft(x, axis=0)
    out = np.zeros((n // 2 + 1, 2), complex)
    k = min(len(f), len(out))
    out[:k] = f[:k]
    return np.fft.irfft(out, n, axis=0) * n / len(x)


def against_native(ps, pcm, native, played, page, first, verbose):
    rate = page["rate"]
    ours = resampled(played.astype(np.float64) * 32768, rate)
    entry = next(m[0] for m in page["marks"] if m[1] == "entry")
    ours = ours[max(0, int((entry - first / rate) * 44100)) :]
    # No mixer floor under the page: its 25% volume stands on both sides.
    n = ps.envelopes(native, 60, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB)
    e = ps.envelopes(ours, 60, pcm.MIX_BANDS, pcm.MIX_FLOOR_DB)
    row, table = ps.score(n, e)
    # The entry's own lag: one shift for the scene.
    lag = int(np.median([round(x[2] * ps.ROWS) for x in table])) if table else 0
    one = n[max(0, -lag) :], e[max(0, lag) :]
    row["steady"] = ps.steady(*one)
    row["lag"] = lag / ps.ROWS
    if verbose:
        for at, mad, s, rl, el, diff in table:
            print(f"    {at:3d} s  {mad:4.1f} dB at {s:+.2f} s  level {rl:4.1f} -> {el:4.1f}  " + " ".join(f"{v:+5.1f}" for v in diff))
    return row


def self_test():
    rng = np.random.default_rng(3)
    posted = (rng.integers(-8000, 8000, (48000, 2)) / 32767).astype(np.float32)
    quarter = posted * np.float32(0.25)
    zero = lambda n: np.zeros((n, 2), np.float32)
    ok = True
    for played, want in (
        (np.vstack([zero(500), quarter]), []),
        (np.vstack([quarter[:12000], zero(960), quarter[12000:]]), [("gap", 0.02)]),
        (np.vstack([quarter[:12000], quarter[16800:]]), [("skip", 0.1)]),
        (np.vstack([quarter[:12000], zero(9600), quarter[21600:]]), [("silent", 0.2)]),
    ):
        ev, exact = transport(played, posted, 0.25, 48000)
        got = [(k, round(n, 2)) for k, _, n, _ in ev]
        near = len(got) == len(want) and all(g[0] == w[0] and abs(g[1] - w[1]) < 0.02 for g, w in zip(got, want))
        if not near or exact < 0.75:
            print(f"self-test: {got} for {want}, exact {exact:.2f}")
            ok = False
    print("self-test ok" if ok else "self-test failed")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dir", nargs="?")
    ap.add_argument("--engine", help="legaia-engine, for the native window's mix")
    ap.add_argument("--gain", type=float, default=0.25, help="the output node's gain (the default master volume)")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if not a.dir:
        ap.error("a page-sound-web.mjs folder is needed")
    ps = load("played_sound", REPO / "scripts/ci/played-sound-films.py")
    pcm = ps.audio_pcm()
    for d in sorted(p.parent for p in Path(a.dir).glob("*/page.json")):
        page = json.loads((d / "page.json").read_text())
        played, first, lost = played_stream(d, page)
        posted = np.fromfile(d / "posted.f32", dtype="<f4").reshape(-1, 2)
        rate = page["rate"]
        ev, exact = transport(played, posted, a.gain, rate)
        gaps = [e for e in ev if e[0] == "gap"]
        print(f"{d.name}: {len(played) / rate:.1f} s at {rate} Hz, {exact:.1%} of it the posted samples; "
              f"{len(gaps)} gaps, {sum(e[2] for e in gaps) * 1e3:.0f} ms; tap lost {lost}")
        for k, at, n, peak in ev:
            print(f"    {k:7} at {at + first / rate:7.3f} s, {n * 1e3:7.1f} ms, peak {peak:.4f}")
        for at, what, *_ in page["marks"]:
            print(f"    mark    at {at:7.3f} s  {what}")
        if a.engine:
            mix = native_mix(a.engine, page, d)
            if mix is not None:
                row = against_native(ps, pcm, mix, played, page, first, a.verbose)
                print("    native: " + ", ".join(f"{k} {v}" for k, v in row.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
