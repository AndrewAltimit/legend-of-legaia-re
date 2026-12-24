#!/usr/bin/env python3
"""Record mednafen's sound from a library state while a pad script plays.

The pad goes in as a mednafen movie (`.mcm`): the state itself, then one
17-byte record a vsync (a zero command byte, port 1's button word, 14 zero
bytes for the other ports). The emulator plays it at its own speed, so a
minute of play takes about a minute, and the same script gives the same run.

    scripts/mednafen/play-record.py door_warp_rim_elm_to_mei_house \
        --pad 5-120:UP --seconds 20 --out captures/film-retail/<set>/<name>

`--pad` takes the walk films' grammar: `A-B:BTN` spans in vsyncs from the
state, or `BTN@FROM+EVERY` (three vsyncs of the button every EVERY). `--out`
receives `retail.wav` (44.1 kHz stereo, sample 0 the state), `end.mcr` (the
emulator's state where the recording stops: which scene and mode it reached)
and `manifest.json`. The files are Sony-derived: a `captures/` folder.

The recording opens at launch, on the autosaved state, and the movie loads
the state again a moment later. The second start is found in the WAV itself,
as the one place its opening (up to the first press) sounds a second time, so nothing
rests on when the key press landed. A state that opens silent or on a steady
loop has no such place, and the tool says so.
"""

import argparse
import gzip
import importlib.util
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
RATE = 44100
VSYNC_HZ = 59.826
# The digital pad's word as mednafen stores it, one bit a button.
BUTTONS = {n: 1 << i for i, n in enumerate(
    ["SELECT", "L3", "R3", "START", "UP", "RIGHT", "DOWN", "LEFT",
     "L2", "R2", "L1", "R1", "TRIANGLE", "CIRCLE", "CROSS", "SQUARE"])}
FRAME_BYTES = 17
# What the opening must match at to be the movie's start.
START_CORR = 0.98

spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(spec)
sys.modules["audio_pcm"] = audio_pcm
spec.loader.exec_module(audio_pcm)


def pad_words(script: str, frames: int) -> list[int]:
    """The pad word of each vsync."""
    words = [0] * frames
    for item in filter(None, (s.strip() for s in script.split(","))):
        if "@" in item:
            name, _, when = item.partition("@")
            start, _, every = when.partition("+")
            spans = [(v, v + 3) for v in range(int(start), frames, int(every))]
        else:
            span, _, name = item.partition(":")
            a, _, b = span.partition("-")
            spans = [(int(a), int(b))]
        for a, b in spans:
            for v in range(a, min(b, frames)):
                words[v] |= BUTTONS[name]
    return words


def movie(state: bytes, words: list[int]) -> bytes:
    """The state, then a record a vsync."""
    size = struct.unpack_from("<I", state, 20)[0]
    head = state[:size].ljust(size, b"\0")
    return head + b"".join(b"\0" + struct.pack("<H", w) + bytes(FRAME_BYTES - 3) for w in words)


def second_start(pcm: np.ndarray, reach: int, n: int) -> tuple[int, float]:
    """Where the WAV's first `n` samples sound again, and how well they fit."""
    x = pcm[: n + reach].astype(np.float64).sum(axis=1)
    ref = x[:n]
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    dot = np.fft.irfft(np.fft.rfft(x, size) * np.conj(np.fft.rfft(ref, size)), size)[: len(x) - n]
    power = np.concatenate([[0], np.cumsum(x * x)])
    norm = np.sqrt((power[n:-1] - power[:-n - 1]) * (ref @ ref)) + 1e-9
    corr = dot[: len(norm)] / norm[: len(dot)]
    skip = RATE // 4
    at = skip + int(np.argmax(corr[skip:]))
    return at, float(corr[at])


def record(state: Path, pad: str, seconds: int, out: Path, display: int) -> bool:
    disc = Path(os.environ["LEGAIA_DISC_BIN"])
    raw = state.read_bytes()
    raw = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    frames = int(seconds * VSYNC_HZ) + 60
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="play-record-") as t:
        tmp = Path(t)
        stage, home, wav = tmp / "disc", tmp / "home", tmp / "run.wav"
        for d in (stage, home / "mcs", home / "mcm", home / "firmware"):
            d.mkdir(parents=True)
        # A private stage: nothing beside the image can patch it.
        (stage / disc.name).symlink_to(disc)
        cue = stage / disc.with_suffix(".cue").name
        shutil.copy(disc.with_suffix(".cue"), cue)
        shutil.copy(Path.home() / ".mednafen" / "firmware" / "scph5501.bin", home / "firmware")
        (home / "mcs" / "state.mca").write_bytes(raw)
        (home / "mcm" / "play.mcm").write_bytes(movie(raw, pad_words(pad, frames)))
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy",
                   MEDNAFEN_ALLOWMULTI="1", DISPLAY=f":{display}")
        server = subprocess.Popen(["Xvfb", f":{display}", "-screen", "0", "800x600x24"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
        emu = subprocess.Popen(
            ["mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X",
             "-filesys.fname_movie", "play.%x",
             # Load the movie on a key of its own (F11's scancode): with the
             # default Shift+F7 a lost Shift is F7, which loads a state.
             "-command.load_movie", "keyboard 0x0 68",
             "-sound.driver", "sdl", "-video.driver", "softfb", "-video.fs", "0", "-psx.input.port1", "gamepad", "-sound.rate", str(RATE),
             "-soundrecord", str(wav), str(cue)],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        key = lambda k: subprocess.run(["xdotool", "key", k], env=env, capture_output=True)
        samples = lambda: (wav.stat().st_size - 44) // 4 if wav.exists() else 0
        try:
            until = time.time() + 60
            while samples() < RATE and time.time() < until:
                time.sleep(0.1)
            key("F11")
            lead, until = samples(), time.time() + seconds * 12 + 60
            while samples() < lead + (seconds + 2) * RATE and time.time() < until:
                time.sleep(0.2)
            key("F5")
            time.sleep(2)
        finally:
            emu.terminate()
            time.sleep(0.5)
            emu.kill()
            server.terminate()
            server.wait()
        pcm = np.frombuffer(wav.read_bytes()[44:], "<i2")
        pcm = pcm[: len(pcm) // 2 * 2].reshape(-1, 2)
        # The first run has no pad: the two agree up to the script's first press.
        first = next((v for v, w in enumerate(pad_words(pad, frames)) if w), frames)
        ref = int(min(first / VSYNC_HZ, 0.9) * RATE)
        if ref < RATE // 4:
            print("the pad's first press is too early to find the movie's start by: press at 16 or later")
            return False
        at, corr = second_start(pcm, lead + 2 * RATE, ref)
        ok = corr >= START_CORR and len(pcm) >= at + seconds * RATE
        print(f"{state.name[:16]}: movie starts at sample {at} (fit {corr:.4f}), {len(pcm)} recorded")
        if not ok:
            return False
        body = pcm[at : at + seconds * RATE].tobytes()
        head = b"RIFF" + struct.pack("<I", 36 + len(body)) + b"WAVEfmt " + \
            struct.pack("<IHHIIHH", 16, 1, 2, RATE, RATE * 4, 4, 16) + b"data" + struct.pack("<I", len(body))
        (out / "retail.wav").write_bytes(head + body)
        if (saved := home / "mcs" / "state.mc0").exists():
            shutil.copy(saved, out / "end.mcr")
    return True


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("state", help="scenarios.toml label of a mednafen library state, or a .mcr file")
    ap.add_argument("--pad", default="")
    ap.add_argument("--seconds", type=int, default=30)
    ap.add_argument("--out", required=True)
    ap.add_argument("--display", type=int, default=320)
    a = ap.parse_args()
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    state = Path(a.state) if a.state.endswith(".mcr") else \
        audio_pcm.state_file(a.state, REPO / "saves" / "library", manifest)
    if state is None:
        print(f"no mednafen library state {a.state}")
        return 1
    out = Path(a.out)
    if not record(state, a.pad, a.seconds, out, a.display):
        print(f"{a.state}: no recording kept")
        return 1
    (out / "manifest.json").write_text(json.dumps(
        {"state": a.state, "pad": a.pad, "seconds": a.seconds}, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
