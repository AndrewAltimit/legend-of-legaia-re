#!/usr/bin/env python3
"""Log the music, voice and frame-pacing words while a mednafen library state plays.

    scripts/mednafen/play-words.py new_game_cutscene_intro_a --seconds 150 --out opening.csv
    scripts/mednafen/play-words.py garmel_zeto_threshold --pad 40-80:DOWN,CROSS@120+20 \
        --seconds 60 --out zeto.csv

`play-record.py` keeps what a played stretch sounds like; this keeps what the game was doing. The
emulator runs at its own speed on the same state and pad script (a movie, see `play-record.py`) and
saves its state as fast as it can, seven to twelve times a second, so a row stands within about six
vsyncs of an event: use `drive-timeline.py` from a state kept with `--keep` where that is too coarse.
A row holds:

  at           vsyncs from the state
  scene, mode  the scene name, the game mode
  word, req, loaded, stage   the track word, the poller's requested and loaded index and its stage
  flags, off, vol            the field-BGM sequence's play flags, read offset and volume
  clip         the CD one-shot's word: 0 idle, 1 seeked, 2 a clip on the drive
  pager        the field pager's state word
  frame, step  the main loop's frame counter and the frame step
  cpu, sync    the last frame's hblanks to the end of the CPU's work, and past its wait on the GPU
  rand         the BIOS `rand()` seed word

`--words NAME=ADDR:KIND,...` adds columns of a scene's own words. `--keep VSYNC:PATH,...` also writes the first state at or past each vsync. Numbers only, but a kept
state is Sony-derived: a scratch or `captures/` folder. It changes nothing and gates nothing.
See docs/subsystems/audio/pcm.md, "Played sound".
"""
import argparse
import gzip
import importlib.util
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("play_record", HERE / "play-record.py")
rec = importlib.util.module_from_spec(spec)
sys.modules["play_record"] = rec
spec.loader.exec_module(rec)

COLUMNS = ("at", "scene", "mode", "word", "req", "loaded", "stage", "flags", "off", "vol",
           "clip", "pager", "frame", "step", "cpu", "sync", "rand")
VCOUNT = 0x8007A894


KINDS = {"u8": "<B", "s8": "<b", "u16": "<H", "s16": "<h", "u32": "<I", "s32": "<i"}


def extra_words(text: str) -> list[tuple[str, int, str]]:
    """`--words`: `name=ADDR:KIND,...`, an address in RAM or the scratchpad."""
    out = []
    for item in filter(None, text.split(",")):
        name, _, at = item.partition("=")
        at, _, kind = at.partition(":")
        out.append((name, int(at, 0), KINDS[kind or "u32"]))
    return out


def words(raw: bytes, extra=()) -> list | None:
    """One image's row, its first column the game's own vsync count."""
    try:
        b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    except (EOFError, OSError):
        return None
    main, pad = b.find(b"\x0dMainRAM.data8"), b.find(b"ScratchRAM.data8")
    ram = b[main + 18:][:0x200000]
    if main < 0 or pad < 0 or len(ram) != 0x200000:
        return None
    get = lambda f, at: struct.unpack_from(f, ram, at & 0x1FFFFF)[0]
    seq = get("<I", 0x801CD2C0 + get("<H", 0x80070536) % 32 * 4)
    flags = off = vol = -1
    if 0x80000000 <= seq < 0x80200000:
        flags, vol = get("<I", seq + 0x98), get("<H", seq + 0x58)
        off = get("<I", seq) - get("<I", seq + 4)
    scene = ram[0x7050C:0x70514].split(b"\0")[0].decode("ascii", "replace")
    return [get("<I", VCOUNT), scene, get("<H", 0x8007B83C), get("<i", 0x8007BAC8),
            get("<i", 0x8007BAB8), get("<i", 0x8007BA9C), get("<I", 0x8007BA5C), flags, off, vol,
            get("<I", 0x8007BC20), get("<I", 0x801F2734), get("<I", 0x8007B798),
            b[pad + 20 + 0x393], get("<i", 0x8007B6C0), get("<i", 0x8007B6C4),
            f"{get('<I', 0x80009010):08x}",
            *(struct.unpack_from(f, b, pad + 20 + (at & 0x3FF))[0] if at >> 16 == 0x1F80 else get(f, at)
              for _, at, f in extra)]


def play(state: Path, pad: str, seconds: int, display: int, keep: list[tuple[int, str]], extra=()) -> list:
    raw = state.read_bytes()
    raw = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    start, end = words(raw)[0], int(seconds * rec.VSYNC_HZ)
    disc = Path(os.environ["LEGAIA_DISC_BIN"])
    rows = []
    with tempfile.TemporaryDirectory(prefix="play-words-") as t:
        stage, home = Path(t) / "disc", Path(t) / "home"
        for d in (stage, home / "mcs", home / "mcm", home / "firmware"):
            d.mkdir(parents=True)
        # A private stage: nothing beside the image can patch it.
        (stage / disc.name).symlink_to(disc)
        cue = stage / disc.with_suffix(".cue").name
        shutil.copy(disc.with_suffix(".cue"), cue)
        shutil.copy(Path.home() / ".mednafen" / "firmware" / "scph5501.bin", home / "firmware")
        (home / "mcs" / "state.mca").write_bytes(raw)
        (home / "mcm" / "play.mcm").write_bytes(rec.movie(raw, rec.pad_words(pad, end + 60)))
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy",
                   MEDNAFEN_ALLOWMULTI="1", DISPLAY=f":{display}")
        server = subprocess.Popen(["Xvfb", f":{display}", "-screen", "0", "800x600x24"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
        emu = subprocess.Popen(
            ["mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X",
             "-filesys.fname_movie", "play.%x", "-command.load_movie", "keyboard 0x0 68",
             "-filesys.state_comp_level", "0", "-sound.driver", "sdl", "-video.driver", "softfb",
             "-video.fs", "0", "-psx.input.port1", "gamepad", str(cue)],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        key = lambda k: subprocess.run(["xdotool", "key", k], env=env, capture_output=True)
        saved, seen, movie_on = home / "mcs" / "state.mc0", None, not pad
        until = time.time() + seconds * 90 + 60  # a busy machine runs a sixth of real time
        try:
            time.sleep(2)
            if pad:
                key("F11")  # the movie loads the state again: vsync 0 is behind this press
                time.sleep(0.3)
            while time.time() < until and emu.poll() is None:
                key("F5")
                time.sleep(0.06)
                if not saved.exists() or saved.stat().st_mtime_ns == seen:
                    continue
                seen, image = saved.stat().st_mtime_ns, saved.read_bytes()
                row = words(image, extra)
                if row is None:
                    continue
                at = row[0] - start
                movie_on = movie_on or at < 90
                if not movie_on or at < 0 or (rows and at <= rows[-1][0]):
                    continue
                rows.append([at, *row[1:]])
                while keep and at >= keep[0][0]:
                    Path(keep.pop(0)[1]).write_bytes(image)
                if at >= end:
                    break
        finally:
            emu.terminate()
            time.sleep(0.5)
            emu.kill()
            server.terminate()
            server.wait()
    return rows


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("state", help="scenarios.toml label of a mednafen library state, or a .mcr file")
    ap.add_argument("--pad", default="", help="play-record.py's grammar")
    ap.add_argument("--seconds", type=int, default=30)
    ap.add_argument("--out", required=True)
    ap.add_argument("--keep", default="", metavar="VSYNC:PATH,...")
    ap.add_argument("--words", default="", metavar="NAME=ADDR:KIND,...",
                    help="further RAM words to log, a column each (kinds u8 s8 u16 s16 u32 s32)")
    ap.add_argument("--display", type=int, default=321)
    a = ap.parse_args()
    manifest = tomllib.loads((rec.REPO / "scripts" / "scenarios.toml").read_text())
    state = Path(a.state) if a.state.endswith(".mcr") else \
        rec.audio_pcm.state_file(a.state, rec.REPO / "saves" / "library", manifest)
    if state is None:
        print(f"no mednafen library state {a.state}")
        return 1
    keep = sorted((int(v), p) for v, _, p in (k.partition(":") for k in a.keep.split(",") if k))
    extra = extra_words(a.words)
    rows = play(state, a.pad, a.seconds, a.display, keep, extra)
    if not rows:
        print(f"{a.state}: no image read")
        return 1
    Path(a.out).write_text("\n".join(",".join(map(str, r)) for r in [(*COLUMNS, *(n for n, _, _ in extra)), *rows]) + "\n")
    print(f"{a.state}: {len(rows)} rows to vsync {rows[-1][0]} -> {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
