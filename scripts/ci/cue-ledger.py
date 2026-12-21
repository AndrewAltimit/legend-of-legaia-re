#!/usr/bin/env python3
"""Compare a battle recording's cue key-ons with retail's, one by one.

The waveform channels of `audio-pcm.py` give one number for a cast, which a cue
two vsyncs off lowers as far as a cue that is missing. This reads the voices
instead. Retail's side is `scripts/mednafen/drive-timeline.py --voices-out`
(mednafen stepped a vsync at a time, the SPU registers of every save state);
the engine's is the `.voices` file `LEGAIA_DIAG_AUDIO_WAV` writes beside its
recording. A cue is named by its sample's bytes, so the two sides pair wherever
their banks stand in sound RAM. Per recording it reports:

    missing / extra   a cue only retail, or only the engine, keyed
    regs              a pair whose pitch, volumes, ADSR words or reverb send differ
    level             a pair whose envelope differs at the same age, or whose
                      registers are written again on one side only
    voice             a pair on another hardware voice (it cuts another held cue)
    time              the pairs' key-on times, engine less retail, in vsyncs

    scripts/ci/cue-ledger.py RETAIL.voices ENGINE.voices [--list]
    scripts/ci/cue-ledger.py --retail DIR --engine DIR [--suffix .steps]

With `--suffix .steps` the engine side is the run on the recording's own frame
steps, which leaves the two machines' frame costs out. Numbers only; it gates
nothing, and a CD-XA voice is no cue: the waveform channels hold those. See `docs/subsystems/audio/pcm-cast-core.md`, "Cue ledger".
"""

import argparse
import statistics
import sys
from pathlib import Path

REACH = 40  # vsyncs two key-ons of one sample may stand apart and still pair
LEVEL_WITHIN = 0.06  # of full scale: an envelope a vsync on is inside this


def read(path: Path) -> tuple[list[dict], dict, set[int]]:
    """`(keys, live, seen)`: the key-ons in order, `live[(tick, voice)]` the
    sounding voice's registers and envelope, and the
    ticks retail's images show (empty for a recording that shows them all)."""
    keys, live, seen = [], {}, set()
    for line in path.read_text().splitlines():
        f = line.split()
        if not f:
            continue
        if f[0] == "K":
            t, v, pitch, left, right = map(int, f[1:6])
            keys.append(dict(t=t, v=v, pitch=pitch, l=left, r=right, adsr=f[6] + f[7], rev=f[8], crc=f[9],
                             blocks=int(f[10])))
        elif f[0] == "V":
            t, v, pitch, left, right, level = map(int, f[1:7])
            live[t, v] = (pitch, left, right, level)
        elif f[0] == "T":
            seen.add(int(f[1]))
    return keys, live, seen


def pair(retail: list[dict], engine: list[dict]) -> tuple[list, list, list]:
    """Pair the key-ons in order, sample by sample: the longest common
    subsequence with the least distance between partners inside `REACH`."""
    n, m = len(retail), len(engine)
    best = [[(0, 0.0)] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        for j in range(m - 1, -1, -1):
            r, e = retail[i], engine[j]
            c = max(best[i + 1][j], best[i][j + 1])
            gap = abs(r["t"] - e["t"])
            if r["crc"] == e["crc"] and gap <= REACH:
                k, d = best[i + 1][j + 1]
                # Same registers pair ahead of the same sample at another pitch.
                odd = 0.0 if r["pitch"] == e["pitch"] and r["l"] == e["l"] else 5.0
                c = max(c, (k + 1, d - gap - odd))
            best[i][j] = c
    pairs, missing, extra, i, j = [], [], [], 0, 0
    while i < n and j < m:
        if best[i][j] == best[i + 1][j]:
            missing.append(retail[i])
            i += 1
        elif best[i][j] == best[i][j + 1]:
            extra.append(engine[j])
            j += 1
        else:
            pairs.append((retail[i], engine[j]))
            i, j = i + 1, j + 1
    return pairs, missing + retail[i:], extra + engine[j:]


def life(key: dict, keys: list[dict], live: dict, seen: set[int]) -> tuple[list[tuple], bool]:
    """The voice's registers and envelope per vsync from its key-on to its end or
    the next key-on of the voice, and whether a key-on ended it."""
    stop = min((k["t"] for k in keys if k["v"] == key["v"] and k["t"] > key["t"]), default=1 << 30)
    out, t = [], key["t"] + 1
    while t < stop and ((t, key["v"]) in live or seen and t not in seen and t < max(seen)):
        # A vsync with no image of its own reads as the one before it.
        out.append(live.get((t, key["v"])) or (out[-1] if out else (key["pitch"], key["l"], key["r"], None)))
        t += 1
    return out, t >= stop


def compare(retail: Path, engine: Path, listing: bool) -> dict:
    rk, rl, seen = read(retail)
    ek, el, _ = read(engine)
    end = min(max([k["t"] for k in rk] + [t for t, _ in rl] + [*seen], default=0),
              max([k["t"] for k in ek] + [t for t, _ in el], default=0)) if rk or ek else 0
    pairs, missing, extra = pair(rk, ek)
    # Past where either recording stops there is nothing to pair with.
    edge = end - 4
    missing, extra = [k for k in missing if k["t"] < edge], [k for k in extra if k["t"] < edge]
    # A cue retail keyed on a vsync no image shows is not missing from it.
    extra = [k for k in extra if not seen or all(k["t"] + d in seen for d in (-1, 0, 1, 2))]
    regs, level, voice = [], [], []
    for r, e in pairs:
        if any(r[k] != e[k] for k in ("pitch", "l", "r", "adsr", "rev")):
            regs.append((r, e))
        if r["v"] != e["v"]:
            voice.append((r, e))
        (a, a_taken), (b, b_taken) = life(r, rk, rl, seen), life(e, ek, el, set())
        n = min(len(a), len(b), edge - max(r["t"], e["t"]))
        off = [i for i in range(max(n, 0))
               if a[i][3] is not None and (r["t"] + 1 + i in seen or not seen) and min(abs(a[i][3] - b[k][3]) for k in range(max(i - 1, 0), min(i + 2, len(b)))) > LEVEL_WITHIN * 0x8000
               or a[i][:3] != b[i][:3] and a[i][:3] not in (b[max(i - 1, 0)][:3], b[min(i + 1, len(b) - 1)][:3])]
        # Two voices a later cue took over end where that cue keys: its time, not theirs.
        cut = not (a_taken and b_taken) and abs(len(a) - len(b)) > 2 and min(r["t"] + len(a), e["t"] + len(b)) < edge
        if off or cut:
            level.append((r, e, len(off), len(a), len(b)))
    dts = [e["t"] - r["t"] for r, e in pairs]
    name = engine.name.removesuffix(".voices")
    if listing:
        show = lambda k: f"t{k['t']:5} v{k['v']:2} {k['crc']} x{k['blocks']:4} pitch {k['pitch']:5} vol {k['l']:6}/{k['r']:6} adsr {k['adsr']} rev {k['rev']}"
        for k in missing:
            print(f"  missing  {show(k)}")
        for k in extra:
            print(f"  extra    {show(k)}")
        for r, e in regs:
            print(f"  regs     {show(r)}\n     engine  {show(e)}")
        for r, e, off, la, lb in level:
            print(f"  level    {show(r)}: {off} vsyncs off, sounds {la} vsyncs against {lb}")
        for r, e in voice:
            print(f"  voice    {show(r)}: engine v{e['v']}")
        print("  time     " + " ".join(f"{r['t']}{e['t'] - r['t']:+}" for r, e in pairs))
    mid = statistics.median(dts) if dts else 0
    spread = max((abs(d - mid) for d in dts), default=0)
    print(f"{name:52} cues {len(rk):3}/{len(ek):3} missing {len(missing):2} extra {len(extra):2} regs {len(regs):2} "
          f"level {len(level):2} voice {len(voice):2} time {mid:+.0f} +-{spread:.0f}")
    return dict(missing=len(missing), extra=len(extra), regs=len(regs), level=len(level), spread=spread)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("files", nargs="*", type=Path, help="one retail and one engine `.voices` file")
    ap.add_argument("--retail", type=Path, help="folder of `<label>.voices`")
    ap.add_argument("--engine", type=Path, help="folder of `<label>[SUFFIX].cast.voices` (audio-pcm.py --work)")
    ap.add_argument("--suffix", default="", help="`.steps` for the runs on the recording's own frame steps")
    ap.add_argument("--filter", default="")
    ap.add_argument("--list", action="store_true", help="print every cue that differs")
    a = ap.parse_args()
    if len(a.files) == 2:
        compare(*a.files, a.list)
        return 0
    if not (a.retail and a.engine):
        ap.error("two files, or --retail and --engine")
    for r in sorted(a.retail.glob("*.voices")):
        label = r.name.removesuffix(".voices")
        e = a.engine / f"{label}{a.suffix}.cast.voices"
        if a.filter in label and e.exists():
            compare(r, e, a.list)
    return 0


if __name__ == "__main__":
    sys.exit(main())
