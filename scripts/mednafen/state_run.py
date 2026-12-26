"""Run a mednafen library state with bytes of its RAM changed, and keep its sound and picture.

Shared by `movie-av.py` and `field-xa-start.py`. The emulator boots on the state itself, so
sample 0 of the recording is the state.
"""

import gzip
import importlib.util
import os
import shutil
import signal
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
RATE = 44100

spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(spec)
sys.modules["audio_pcm"] = audio_pcm
spec.loader.exec_module(audio_pcm)


def library_state(label: str) -> Path:
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    state = audio_pcm.state_file(label, REPO / "saves" / "library", manifest)
    if state is None:
        raise SystemExit(f"no mednafen library state {label}")
    return state


def poked(state: Path, pokes: dict[int, bytes]) -> bytes:
    """The state with `pokes` written into main RAM."""
    raw = state.read_bytes()
    b = bytearray(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw)
    base = audio_pcm.main_ram_offset(b)
    for at, value in pokes.items():
        at = base + (at & 0x1FFFFF)
        b[at:at + len(value)] = value
    return bytes(b)


def record(state: bytes, seconds: float, tmp: Path, display: int, picture: bool = False) -> tuple[Path, Path]:
    """`(run.wav, run.mov)` under `tmp`. The picture takes 1 to 2 GB a minute."""
    disc = Path(os.environ["LEGAIA_DISC_BIN"])
    stage, home, wav, mov = tmp / "disc", tmp / "home", tmp / "run.wav", tmp / "run.mov"
    for d in (stage, home / "mcs", home / "firmware"):
        d.mkdir(parents=True)
    # A private stage: nothing beside the image can patch it.
    (stage / disc.name).symlink_to(disc)
    cue = stage / disc.with_suffix(".cue").name
    shutil.copy(disc.with_suffix(".cue"), cue)
    shutil.copy(Path.home() / ".mednafen" / "firmware" / "scph5501.bin", home / "firmware")
    (home / "mcs" / "state.mca").write_bytes(state)
    video = ["-qtrecord", str(mov), "-qtrecord.vcodec", "cscd", "-qtrecord.w_double_threshold", "1",
             "-qtrecord.h_double_threshold", "1"] if picture else []
    emu = subprocess.Popen(
        ["xvfb-run", "-a", "-n", str(display), "-s", "-screen 0 800x600x24", "mednafen",
         "-autosave", "1", "-filesys.fname_state", "state.%X", "-sound.rate", str(RATE),
         "-sound.driver", "sdl", "-video.driver", "softfb", "-video.fs", "0", "-psx.input.port1", "gamepad",
         "-soundrecord", str(wav), *video, str(cue)],
        env=dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy", MEDNAFEN_ALLOWMULTI="1"),
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    want, until = int(seconds * RATE) * 4, time.time() + seconds * 8 + 60
    while time.time() < until and emu.poll() is None:
        if wav.exists() and wav.stat().st_size >= want:
            break
        time.sleep(0.25)
    # The emulator closes its files on SIGTERM; the wrapper does not pass it on.
    pids = subprocess.run(["pgrep", "-g", str(emu.pid), "-x", "mednafen"], capture_output=True, text=True)
    for pid in pids.stdout.split():
        os.kill(int(pid), signal.SIGTERM)
    try:
        emu.wait(30)
    except subprocess.TimeoutExpired:
        os.killpg(emu.pid, signal.SIGKILL)
    return wav, mov


def pcm(path: Path) -> np.ndarray:
    b = path.read_bytes()
    at = b.find(b"data") + 8
    return np.frombuffer(b[at:at + (len(b) - at) // 4 * 4], "<i2").reshape(-1, 2).astype(np.float64)
