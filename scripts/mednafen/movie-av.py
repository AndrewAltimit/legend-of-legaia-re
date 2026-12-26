#!/usr/bin/env python3
"""Time a story movie's picture against its own soundtrack in mednafen.

Any library state plays any movie: the copy it boots has the FMV index
`_DAT_8007BA78` and the next game mode `_DAT_8007B83C = 0x1A` stored, which is
all the field op does. The run records sound and picture together. The movie's
XA track, decoded off the disc, is found in the sound by correlation, and each
decoded frame in the picture by its least difference, so both times count from
the state.

    scripts/mednafen/movie-av.py 2            # fmv id, from the default state
    scripts/mednafen/movie-av.py 0 1 2 3 4 5 6 7 8

One row a movie:

  sound    where sample 0 of the file's track sounds, in seconds from the state
  lag      picture minus sound: how long after sample `n / 15 s` frame `n` first
           shows (median, and the 10th and 90th percentile)
  gain     recorded over decoded level, on the recorder's own scale (0.75 of full)
  last     the last frame number shown, against the table's end frame

Numbers only: it changes nothing and gates nothing. The recording runs to a few
GB while it lasts and is deleted. See
`docs/subsystems/cutscene/decoders.md`, "Playback clock".
"""

import argparse
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

from state_run import RATE, REPO, library_state, pcm, poked, record

FMV_ID, NEXT_MODE, STR_INIT = 0x8007BA78, 0x8007B83C, 0x1A
FPS, W, H = 15, 40, 28
TABLE, OVERLAY_BASE = 0x801D0A6C, 0x801CE818


def dispatch(fmv: int) -> tuple[str, int, int]:
    """The movie file and the `[start, end)` frame numbers of one FMV id."""
    b = next((REPO / "extracted" / "PROT").glob("0970*")).read_bytes()
    path, _, start, end = struct.unpack_from("<4I", b, TABLE - OVERLAY_BASE + 32 * fmv)
    name = b[path - OVERLAY_BASE:].split(b"\0", 1)[0].decode()
    return name.rsplit("\\", 1)[-1].split(";")[0], start, end


def pictures(args: list[str], chain: str) -> np.ndarray:
    raw = subprocess.run(["ffmpeg", "-v", "error", *args, "-vf", f"{chain}scale={W}:{H}:flags=area,format=gray",
                          "-fps_mode", "passthrough", "-f", "rawvideo", "-"], capture_output=True, check=True)
    return np.frombuffer(raw.stdout, np.uint8).reshape(-1, W * H).astype(np.float32)


def raw_sectors(name: str) -> bytes:
    """`MOV/<name>` off the disc image, 2352 bytes a sector: the XA half is not in the extracted file."""
    with open(os.environ["LEGAIA_DISC_BIN"], "rb") as f:
        def data(lba: int, size: int) -> bytes:
            out = b""
            for n in range((size + 2047) // 2048):
                f.seek((lba + n) * 2352)
                out += f.read(2352)[24:24 + 2048]
            return out

        def entry(directory: bytes, want: str) -> tuple[int, int]:
            at = 0
            while at < len(directory):
                size = directory[at]
                if size == 0:
                    at = (at // 2048 + 1) * 2048
                    continue
                if directory[at + 33:at + 33 + directory[at + 32]].decode("latin1").split(";")[0] == want:
                    return struct.unpack_from("<I", directory, at + 2)[0], struct.unpack_from("<I", directory, at + 10)[0]
                at += size
            raise SystemExit(f"{want}: not on the disc")

        root = data(16, 2048)[156:]
        folder = entry(data(*struct.unpack_from("<I4xI", root, 2)), "MOV")
        lba, size = entry(data(*folder), name)
        f.seek(lba * 2352)
        return f.read((size + 2047) // 2048 * 2352)


def decoded(name: str, tmp: Path) -> tuple[np.ndarray, np.ndarray]:
    """The movie's track at 44.1 kHz and its frames."""
    # The demuxer complains of every video packet; the track is all that is wanted of it.
    (tmp / "movie.raw").write_bytes(raw_sectors(name))
    subprocess.run(["ffmpeg", "-v", "fatal", "-y", "-f", "psxstr", "-i", str(tmp / "movie.raw"), "-vn",
                    "-ar", str(RATE), "-ac", "2", str(tmp / "movie.wav")], check=True)
    mdec = next((p for p in (REPO / "target").glob("*/mdec") if os.access(p, os.X_OK)), None) \
        or shutil.which("mdec")
    if mdec is None:
        raise SystemExit("build the decoder first: cargo build --release -p legaia-mdec")
    subprocess.run([str(mdec), "decode-str", str(REPO / "extracted" / "MOV" / name), "-o", str(tmp / "ppm"),
                    "--format", "ppm"], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return pcm(tmp / "movie.wav"), pictures(["-framerate", str(FPS), "-pattern_type", "glob", "-i",
                                             str(tmp / "ppm" / "*.ppm")], "")


def sound_start(run: np.ndarray, movie: np.ndarray, start: int, end: int) -> tuple[float, float]:
    """Where the file's sample 0 sounds in `run`, and the level, off the segment's best two-second pieces."""
    x, found = run.sum(axis=1), []
    power = np.concatenate([[0], np.cumsum(x * x)])
    for t in range((start - 1) // FPS + 1, (end - 1) // FPS - 2, 2):
        ref = movie[t * RATE:(t + 2) * RATE].sum(axis=1)
        n = len(ref)
        if ref @ ref < 60.0 ** 2 * n:
            continue
        size = 1 << int(np.ceil(np.log2(len(x) + n)))
        dot = np.fft.irfft(np.fft.rfft(x, size) * np.conj(np.fft.rfft(ref, size)), size)[:len(x) - n]
        corr = dot / (np.sqrt((power[n:-1] - power[:-n - 1])[:len(dot)] * (ref @ ref)) + 1e-9)
        at = int(corr.argmax())
        found.append((float(corr[at]), at / RATE - t, float(dot[at] / (ref @ ref))))
    best = sorted(found, reverse=True)[:5]
    if not best or best[0][0] < 0.6:
        raise SystemExit("the movie's track is not in the recording")
    return float(np.median([b[1] for b in best])), float(np.median([b[2] for b in best]))


def shown(run: np.ndarray, movie: np.ndarray, start: int, end: int) -> dict[int, int]:
    """The recorded picture each frame number first shows on. Near-black pictures say nothing."""
    first = {}
    for i, q in enumerate(run):
        if q.mean() <= 4:
            continue
        diff = np.abs(movie[start - 1:end + 5] - q).mean(axis=1)
        if diff.min() < 2:
            first.setdefault(start + int(diff.argmin()), i)
    return first


def measure(fmv: int, state: Path, display: int) -> str:
    name, start, end = dispatch(fmv)
    with tempfile.TemporaryDirectory(prefix="movie-av-") as t:
        tmp = Path(t)
        pokes = {FMV_ID: struct.pack("<H", fmv), NEXT_MODE: struct.pack("<H", STR_INIT)}
        wav, mov = record(poked(state, pokes), (end - start) / FPS + 8, tmp, display, picture=True)
        run = pcm(wav)
        # The recorder's picture carries its overscan: 147 x 112 of 160 x 120 is the movie's frame.
        seen = pictures(["-i", str(mov)], "crop=iw*147/160:ih*112/120:iw*8/160:ih*4/120,")
        mov.unlink()
        track, frames = decoded(name, tmp)
    sound, gain = sound_start(run, track, start, end)
    hz = len(seen) / (len(run) / RATE)
    lags = {n: i / hz - (n - 1) / FPS - sound for n, i in shown(seen, frames, start, end).items()}
    lags = {n: v for n, v in lags.items() if abs(v) < 0.5}
    lo, mid, hi = np.percentile(list(lags.values()), [10, 50, 90])
    return (f"fmv {fmv} {name} [{start}, {end})  sound {sound:8.4f}  lag {mid:.3f} ({lo:.3f}..{hi:.3f}, "
            f"{len(lags)} frames)  gain {gain:.3f}  last {max(lags)}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("fmv", type=int, nargs="+", choices=range(9))
    ap.add_argument("--state", default="rimelm_npc_press_tetsu", help="scenarios.toml label of a mednafen state")
    ap.add_argument("--display", type=int, default=340)
    a = ap.parse_args()
    state = library_state(a.state)
    for fmv in a.fmv:
        print(measure(fmv, state, a.display), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
