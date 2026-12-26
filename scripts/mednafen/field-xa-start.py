#!/usr/bin/env python3
"""Time a field CD-XA one-shot from the clip starter's call to its first sample.

No library state stands ahead of a scripted voice line on mednafen, so this one makes the
call itself: a copy of a field state has the frame driver's `jal 0x800267FC` (at `0x800169FC`)
pointed at a few instructions in unused kernel RAM, which do that call and, on game frame 60,
`FUN_8003D53C(file - 1, channel, vsyncs)`, the call op `0x36` makes. `--seek-ahead` runs
`FUN_80019794(file - 1)` from frame 20 on first, as a script that opens with a selector-0 op
`0x36` does. The run is recorded beside one without the call: the two part on the sample of
the call, which also keys a click, and their difference holds the clip alone.

    scripts/mednafen/field-xa-start.py 17:2 8:7 1:0
    scripts/mednafen/field-xa-start.py --seek-ahead 8:7

`delay` is the call to the clip's first sample, `file` the same less the channel's place in
the interleave. Needs `extracted/XA_WAV/`. Numbers only: it changes nothing and gates nothing.
See `docs/subsystems/audio/voice-clips.md`.
"""

import argparse
import struct
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

from state_run import RATE, REPO, library_state, pcm, poked, record

CAVE, WORDS = 0x8000E600, 0x8000E700
HOOK, HOOKED = 0x800169FC, 0x800267FC
STARTER, SEEK_AHEAD = 0x8003D53C, 0x80019794
CALL_FRAME, SECONDS, CHANNEL_MS = 60, 7, 1000 / 150
REG = dict(zero=0, v0=2, a0=4, a1=5, a2=6, t0=8, t1=9, t2=10, sp=29, ra=31)


def op(code: int, rs: str, rt: str, imm: int) -> int:
    return code << 26 | REG[rs] << 21 | REG[rt] << 16 | imm & 0xFFFF


def jal(at: int) -> int:
    return 3 << 26 | at >> 2 & 0x3FFFFFF


def cave(clip: int, channel: int, vsyncs: int, seek_ahead: bool) -> bytes:
    """Do the hooked call, count game frames, and start the clip on its frame."""
    addiu = lambda rt, rs, i: op(9, rs, rt, i)
    lui = lambda rt, i: op(15, "zero", rt, i)
    ori = lambda rt, i: op(13, "zero", rt, i)
    lw = lambda rt, i, b: op(35, b, rt, i)
    sw = lambda rt, i, b: op(43, b, rt, i)
    sh = lambda rt, i, b: op(41, b, rt, i)
    hi, lo = (WORDS >> 16) + 1, (WORDS & 0xFFFF) - 0x10000
    code, labels, branches = [], {}, []

    def branch(kind: int, rs: str, rt: str, label: str) -> None:
        branches.append((len(code), label))
        code.extend([op(kind, rs, rt, 0), 0])

    code += [addiu("sp", "sp", -0x20), sw("ra", 0x18, "sp"), jal(HOOKED), 0,
             lui("t0", hi), lw("t1", lo, "t0"), 0, addiu("t1", "t1", 1), sw("t1", lo, "t0")]
    if seek_ahead:
        code += [addiu("t2", "t1", -20), op(11, "t2", "t2", 30)]  # sltiu
        branch(4, "t2", "zero", "sought")
        code += [lw("t2", lo + 4, "t0"), 0]
        branch(5, "t2", "zero", "sought")
        code += [jal(SEEK_AHEAD), addiu("a0", "zero", clip), lui("t0", hi)]
        branch(5, "v0", "zero", "sought")
        code += [addiu("t2", "zero", 1), sw("t2", lo + 4, "t0")]
    labels["sought"] = len(code)
    code += [lui("t0", hi), lw("t1", lo, "t0"), addiu("t2", "zero", CALL_FRAME)]
    branch(5, "t1", "t2", "out")
    # Voice 23: level, pitch, a sample of the bank, a plain envelope, key on.
    code.append(lui("t0", 0x1F80))
    for at, value in ((0x1D70, 0x3000), (0x1D72, 0x3000), (0x1D74, 0x1000), (0x1D76, 0x202),
                      (0x1D78, 0xFF), (0x1D7A, 0x1FC0), (0x1D8A, 0x80)):
        code += [ori("t1", value), sh("t1", at, "t0")]
    code += [addiu("a0", "zero", clip), addiu("a1", "zero", channel), jal(STARTER), addiu("a2", "zero", vsyncs)]
    labels["out"] = len(code)
    code += [lw("ra", 0x18, "sp"), 0, REG["ra"] << 21 | 8, addiu("sp", "sp", 0x20)]
    for at, label in branches:
        code[at] |= labels[label] - at - 1 & 0xFFFF
    out = struct.pack(f"<{len(code)}I", *code)
    assert len(out) <= WORDS - CAVE
    return out


def run(state: Path, pokes: dict[int, bytes], display: int) -> np.ndarray:
    with tempfile.TemporaryDirectory(prefix="field-xa-") as t:
        wav, _ = record(poked(state, pokes), SECONDS, Path(t), display)
        return pcm(wav)


def clip_samples(file: int, channel: int) -> np.ndarray:
    with wave.open(str(REPO / "extracted" / "XA_WAV" / f"XA{file}_file1_ch{channel}.wav")) as w:
        rate = w.getframerate()
        x = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(float).reshape(-1, w.getnchannels())
    x = x.mean(axis=1)[:2 * rate]
    n = len(x) * RATE // rate
    return np.interp(np.arange(n) * rate / RATE, np.arange(len(x)), x)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("clip", nargs="+", help="FILE:CHANNEL, the file as in XA<n>.XA")
    ap.add_argument("--seek-ahead", action="store_true")
    ap.add_argument("--vsyncs", type=int, default=300, help="the clip's span, op 0x36's selector")
    ap.add_argument("--state", default="rimelm_npc_press_tetsu", help="scenarios.toml label of a mednafen field state")
    ap.add_argument("--display", type=int, default=340)
    a = ap.parse_args()
    state = library_state(a.state)
    quiet = run(state, {}, a.display)
    for item in a.clip:
        file, channel = (int(v) for v in item.split(":"))
        got = run(state, {CAVE: cave(file - 1, channel, a.vsyncs, a.seek_ahead), WORDS: bytes(8),
                          HOOK: struct.pack("<I", jal(CAVE))}, a.display)
        n = min(len(got), len(quiet))
        rest = got[:n] - quiet[:n]
        call = int(np.flatnonzero(np.abs(rest).max(axis=1) > 3)[0])
        rest, ref = rest.mean(axis=1), clip_samples(file, channel)
        size = 1 << int(np.ceil(np.log2(n + len(ref))))
        dot = np.fft.irfft(np.fft.rfft(rest, size) * np.conj(np.fft.rfft(ref, size)), size)[:n - len(ref)]
        at = int(np.abs(dot).argmax())
        heard = rest[at:at + len(ref)]
        fit = dot[at] / np.sqrt((ref @ ref) * (heard @ heard))
        delay = (at - call) * 1000 / RATE
        print(f"XA{file} ch {channel}: called at {call / RATE:.4f} s, delay {delay:6.1f} ms, "
              f"file {delay - channel * CHANNEL_MS:6.1f} ms, fit {fit:.3f}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
