#!/usr/bin/env python3
"""Every `music_01` track against real retail PCM: `audio-pcm.py`'s `track` channel, track by track.

The library's mednafen states stand on a dozen tracks. This makes retail play
any of the others from one of them: a scratch copy of a mednafen field state
has its track word `0x8007BAC8` set to the track's id, the one store a field-VM
op `0x35` sub-op `1` makes, so retail's own swap poller (`FUN_800243F0`) reads
the track off the disc, installs it and plays it. mednafen runs on from the
copy until the new track sounds, saves a state there, and that state is
recorded and scored as a library state is (`legaia-engine pcm-retail --state`).

    scripts/ci/audio-pcm-tracks.py --capture --jobs 6      # record what is missing, score every track
    scripts/ci/audio-pcm-tracks.py --only 2013,2040        # these tracks
    scripts/ci/audio-pcm-tracks.py --seconds 120 --only 2013
    scripts/ci/audio-pcm-tracks.py --json target/audio-pcm-tracks/report.json

Report only: one row a track, worst first (`corr`, `p10`, level and residual in
dB, and the first second whose correlation falls under `--floor`). The
recordings and their states are Sony-derived and stay under `--out`
(`captures/audio-pcm-tracks/`); the engine's side goes to `--work`. Prints
`[skip]` when the disc, the library or mednafen is missing. See
`docs/subsystems/audio/pcm.md`, "Every track".
"""

import argparse
import concurrent.futures
import gzip
import importlib.util
import itertools
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PROFILE = "release-test"
TRACK_WORD = 0x7_BAC8  # 0x8007BAC8, the track word op 0x35 sub-op 1 stores
REQUESTED = 0x7_BAB8  # 0x8007BAB8, the bank index the poller derives from it
LOADED = 0x7_BA9C  # 0x8007BA9C, the bank index it last installed
VCOUNT = 0x7_A894  # libetc's VSync(-1) counter
FIELD_SOURCE = 0x7_052C  # the field-BGM sound source: +0x8 open, +0xA its libsnd sequence
SEQ_TABLE = 0x1C_D2C0  # libsnd's sequence record pointers
# Vsyncs the new track has played before the state is saved: past the install,
# so the state's cursor names a place in the score.
PLAYED_VSYNCS = 150

_spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(audio_pcm)

_display = itertools.count(330)


def u32(ram: bytes, at: int) -> int:
    return struct.unpack_from("<I", ram, at)[0]


def playing(ram: bytes) -> bool:
    """The swap has landed and the field source's sequence plays."""
    if u32(ram, REQUESTED) != u32(ram, LOADED) or ram[FIELD_SOURCE + 8] == 0:
        return False
    seq = struct.unpack_from("<H", ram, FIELD_SOURCE + 0xA)[0] % 32
    rec = u32(ram, SEQ_TABLE + seq * 4)
    return 0x8000_0000 <= rec < 0x8020_0000 and u32(ram, (rec & 0x1F_FFFF) + 0x98) & 1 == 1


def poked_copy(host: Path, track: int, out: Path) -> None:
    raw = host.read_bytes()
    b = bytearray(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw)
    base = audio_pcm.main_ram_offset(b)
    struct.pack_into("<I", b, base + TRACK_WORD, track)
    out.write_bytes(gzip.compress(bytes(b), 1))


def play_into(poked: Path, saved_out: Path, disc: Path) -> bool:
    """Run mednafen on from `poked` and save a state once the new track plays."""
    display = next(_display)
    with tempfile.TemporaryDirectory(prefix="audio-pcm-tracks-") as t:
        tmp = Path(t)
        stage, home = tmp / "disc", tmp / "home"
        (home / "mcs").mkdir(parents=True)
        (home / "firmware").mkdir()
        stage.mkdir()
        # A private stage: nothing beside the image can patch it.
        (stage / disc.name).symlink_to(disc)
        shutil.copy(disc.with_suffix(".cue"), stage / disc.with_suffix(".cue").name)
        firmware = Path.home() / ".mednafen" / "firmware" / "scph5501.bin"
        shutil.copy(firmware, home / "firmware" / firmware.name)
        shutil.copy(poked, home / "mcs" / "state.mca")
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy",
                   MEDNAFEN_ALLOWMULTI="1", DISPLAY=f":{display}")
        server = subprocess.Popen(["Xvfb", f":{display}", "-screen", "0", "800x600x24"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
        emu = subprocess.Popen(
            ["mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X", "-sound.driver",
             "sdl", "-video.driver", "softfb", "-video.fs", "0", "-psx.input.port1", "gamepad",
             str(stage / disc.with_suffix(".cue").name)],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        saved, seen, since = home / "mcs" / "state.mc0", None, None
        try:
            for _ in range(60):
                time.sleep(1.5)
                if emu.poll() is not None:
                    return False
                subprocess.run(["xdotool", "key", "F5"], env=env, capture_output=True)
                for _ in range(40):
                    time.sleep(0.05)
                    if saved.exists() and saved.stat().st_mtime_ns != seen:
                        break
                else:
                    continue
                time.sleep(0.1)
                seen = saved.stat().st_mtime_ns
                # One read serves the test and the copy: a late key press can
                # have the emulator writing the file again behind it.
                try:
                    raw = saved.read_bytes()
                    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
                    base = audio_pcm.main_ram_offset(b)
                    ram = b[base : base + 0x20_0000]
                except Exception:
                    continue
                if not playing(ram):
                    since = None
                    continue
                now = u32(ram, VCOUNT)
                since = now if since is None else since
                if now - since >= PLAYED_VSYNCS:
                    saved_out.write_bytes(raw)
                    return True
            return False
        finally:
            for p in (emu, server):
                if p.poll() is None:
                    p.terminate()
                p.wait()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--capture", action="store_true", help="record the tracks that are missing")
    ap.add_argument("--only", help="comma list of track ids")
    ap.add_argument("--tracks", default="2000-2081", help="id range to try (default: every `music_01` entry)")
    ap.add_argument("--host", default="mei_house_inside", help="the mednafen field state retail plays them from")
    ap.add_argument("--seconds", type=int, default=audio_pcm.TRACK_SECONDS)
    ap.add_argument("--floor", type=float, default=0.99, help="a second under this correlation is named")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--out", default=str(REPO / "captures" / "audio-pcm-tracks"))
    ap.add_argument("--work", default=str(REPO / "target" / "audio-pcm-tracks"))
    ap.add_argument("--json", help="write the rows here")
    a = ap.parse_args()

    disc = os.environ.get("LEGAIA_DISC_BIN")
    library = REPO / "saves" / "library"
    exe = REPO / "target" / PROFILE / "legaia-engine"
    if not disc or not Path(disc).exists() or not library.exists() or not exe.exists():
        print("[skip] needs LEGAIA_DISC_BIN, saves/library and the oracles build of legaia-engine")
        return 0
    disc = Path(disc)
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    host = audio_pcm.state_file(a.host, library, manifest)
    if host is None:
        print(f"[skip] no mednafen library state {a.host}")
        return 0
    out, work = Path(a.out), Path(a.work)
    work.mkdir(parents=True, exist_ok=True)
    if a.only:
        ids = [int(x) for x in a.only.split(",")]
    else:
        lo, _, hi = a.tracks.partition("-")
        ids = list(range(int(lo), int(hi or lo) + 1))
    tag = "" if a.seconds == audio_pcm.TRACK_SECONDS else f".{a.seconds}s"

    def capture(track: int) -> str:
        state, wav = out / f"{track}.mcr", out / f"{track}{tag}.wav"
        if not state.exists():
            poked = work / f"{track}.poked.mcr"
            poked_copy(host, track, poked)
            ok = play_into(poked, state, disc)
            poked.unlink(missing_ok=True)
            if not ok:
                return f"{track}: retail never played it from {a.host}"
        if not wav.exists():
            # Two X servers started together can pick one number; a recording
            # that comes up short is run again.
            for attempt in range(3):
                try:
                    audio_pcm.record(state, wav, a.seconds, disc)
                    break
                except RuntimeError as e:
                    if attempt == 2:
                        return f"{track}: {e}"
                    time.sleep(2 + attempt)
        return f"{track}: recorded"

    if a.capture:
        if not shutil.which("mednafen") or not shutil.which("Xvfb") or not shutil.which("xdotool"):
            print("[skip] --capture needs mednafen, Xvfb and xdotool")
            return 0
        out.mkdir(parents=True, exist_ok=True)
        todo = [t for t in ids if not (out / f"{t}{tag}.wav").exists()]
        def staggered(job: tuple[int, int]) -> str:
            time.sleep(1.5 * (job[0] % a.jobs) if job[0] < a.jobs else 0)
            return capture(job[1])

        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
            for line in pool.map(staggered, enumerate(todo)):
                print(line, flush=True)

    def score(track: int) -> dict | None:
        state, wav = out / f"{track}.mcr", out / f"{track}{tag}.wav"
        if not state.exists() or not wav.exists():
            return None
        best = None
        for p in ("0", "1", "2"):
            js = work / f"{track}{tag}.p{p}.json"
            r = subprocess.run(
                [str(exe), "pcm-retail", "--label", str(track), "--state", str(state), "--pass", p,
                 "--retail-wav", str(wav), "--samples", str(a.seconds * 44100), "--json", str(js),
                 "--per-second", "--verbose"],
                capture_output=True, text=True)
            if r.returncode != 0 or not js.exists():
                best = best or {"track": track, "error": (r.stderr.strip().splitlines() or ["?"])[-1][:160]}
                continue
            s = json.loads(js.read_text())
            s["track"], s["pass"], s["log"] = track, p, r.stdout
            m = re.search(r"RetailSeqPosition \{ track: (\d+)", r.stdout)
            s["plays"] = int(m.group(1)) if m else None
            if best is None or "error" in best or s["corr_median"] > best["corr_median"]:
                best = s
        return best

    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        rows = [r for r in pool.map(score, ids) if r]
    # A word whose entry is no `[VAB][SEQ]` pair plays another entry's score
    # over whatever bank is resident (`2074` is the ending's score alone): the
    # row is retail's reading of the word, not a track.
    good = sorted((r for r in rows if "error" not in r and r["plays"] == r["track"]),
                  key=lambda r: r["corr_median"])
    print(f"{'track':<6} {'corr':>7} {'p10':>7} {'level':>7} {'resid':>7} {'pass':>4}  first second under {a.floor}")
    for r in good:
        first = ""
        for line in r["log"].splitlines():
            m = re.search(r"^\s+(\d+)s: corr (-?[\d.]+)", line)
            # The first second holds the release tails of notes keyed before
            # the state, which a render from the score's top does not.
            if m and int(m.group(1)) > 0 and float(m.group(2)) < a.floor and "residual 0.0 dB" not in line:
                first = f"{m.group(1)} ({m.group(2)})"
                break
        print(f"{r['track']:<6} {r['corr_median']:>7.4f} {r.get('corr_p10', 0):>7.4f} "
              f"{r['level_db']:>+7.2f} {r.get('residual_db', 0):>7.1f} {r['pass']:>4}  {first}")
    for r in rows:
        if "error" not in r and r["plays"] != r["track"]:
            print(f"{r['track']:<6} not a track: retail plays {r['plays']}'s score under the word")
    for r in rows:
        if "error" in r:
            print(f"{r['track']:<6} not scored: {r['error']}")
    if a.json:
        Path(a.json).write_text(json.dumps([{k: v for k, v in r.items() if k != "log"} for r in rows], indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
