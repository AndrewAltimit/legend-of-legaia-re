#!/usr/bin/env python3
"""Step a mednafen library state frame by frame and log the CD drive beside a cast's phase.

One CSV row per emulated frame: libetc's VSync counter, the battle context's module phase
`ctx[+0x279]` and side-band stage `ctx[+0x276]`, the XA drive-state word `0x8007BC20`, the
action state `ctx[+0x07]`, the audio level `_DAT_8007B910`, and
mednafen's own CD controller state (`DriveStatus`, `CurSector`, `SeekTarget`, `PSRCounter`,
`PendingCommand`), the frame step, the main loop's frame counter and the cue ring's ids and
countdowns, and the frame pacer's ring cursor `gp+0x440` with the newest frame time it stored
(`DAT_80084098`, hblanks). It is how long a summon module's seek-then-wait arms hold in retail, and
where the head stood before the seek. Numbers only: it changes nothing and gates nothing.
Steps the emulator with mednafen's advance-frame and save-state keys through xdotool, as
`scripts/mednafen/xa-start.py` does. See `docs/subsystems/audio/pcm-cast.md`, "The cast channel".

    scripts/mednafen/drive-timeline.py orb_summon_mid_cast --frames 120 --out orb.csv
    scripts/mednafen/drive-timeline.py zenoir_summon_mid_cast --frames 1650 --settle 0.15 \
        --out zenoir.csv --steps-out captures/audio-pcm/zenoir_summon_mid_cast.steps

`--steps-out` also writes the recording's own frame steps as a `LEGAIA_CAST_STEP_TRACK`
(`state phase step cost`, one line per game frame, keyed off the frame counter `gp+0x480`;
`cost` is the frame's measured time, the pacer's sample the next frame shows): the `cast_steps` channel of `scripts/ci/audio-pcm.py` runs the engine's cast on them.
`--wav-out` records the emulator's sound from the state's instant in the same session
(`-soundrecord`), so a re-recorded step track and the WAV it is scored against share one run of
the emulator: mednafen's CD timing carries a random term, and two sessions of a summon whose
module reads the disc part after its first reads. `--keys-out` writes the cue key-ons
(`vsync sample voice` from the state) off the key-on accumulator `0x801CDB48` each image holds.
`--seats-out` writes, per row, the drainer's sustained-cue latch `gp+0x40C` and held count
`gp+0x5D0` beside every seat's anim bytes `+0x1D9..+0x1DC`: which commit released a sustained run;
then the BIOS `rand()` seed word `0x80009010` and every seat's HP `+0x14C`, which place a hit's rolls.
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
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
VCOUNT = 0x7A894  # libetc's VSync(-1) counter, main-RAM offset
VSYNC_RETURN = 0x797D4  # 0x800797D4, the count the last VSync(n) returned on (0x8005FCA0)
DRIVE_STATE = 0x7BC20  # _DAT_8007BC20
CTX_PTR = 0x7BD24  # gp+0xA0C, the battle context pointer
ACTOR_TABLE = 0x1C9370  # 0x801C9370, the battle actor pointers by seat
DUCK_CELL = 0x7B910  # _DAT_8007B910, the audio level the action SM steps
RING_IDS = 0x7B6D8  # DAT_8007B6D8[4], the cue ring's ids (i16)
RING_TIMERS = 0x7C338  # DAT_8007C338[4], their countdowns (u32)
FRAME_STEP = 0x393  # 0x1F800393 in the scratchpad, the frame step
FRAME_COUNT = 0x7B798  # gp+0x480, the main loop's frame counter
KEY_ON = 0x1CDB48  # _DAT_801CDB48/4A, the 24-voice key-on accumulator the vblank's flush clears
SILENT_INDEX = 0x1CE204  # _DAT_801CE204, the libsnd flush's history index: +1 a calc
COST_RING = 0x84098  # DAT_80084098[16], each frame's time in hblanks (clamped to 0x2BC)
COST_CURSOR = 0x7B758  # gp+0x440, the slot the next frame stores to
SUSTAINED_CUE = 0x7B724  # gp+0x40C, the sustained cue the drainer last keyed (-1 after the teardown)
SUSTAINED_HELD = 0x7B8E8  # gp+0x5D0, the voices the held sustained run keeps
SEATS = 8
RAND_SEED = 0x9010  # 0x80009010, the BIOS rand() seed word
CDC_VARS = ["DriveStatus", "CurSector", "SeekTarget", "PSRCounter", "PendingCommand",
            "PendingCommandCounter", "StatusAfterSeek"]

spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(spec)
sys.modules["audio_pcm"] = audio_pcm
spec.loader.exec_module(audio_pcm)
spec = importlib.util.spec_from_file_location("vsync_steps", Path(__file__).with_name("vsync-step-track.py"))
vsync_steps = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vsync_steps)


def var(b: bytes, name: str, after: int = 0) -> int | None:
    """A mednafen state variable's value: `[len][name][u32 size][bytes]`, little-endian."""
    key = bytes([len(name)]) + name.encode()
    i = b.find(key, after)
    if i < 0:
        return None
    at = i + len(key)
    size = struct.unpack_from("<I", b, at)[0]
    data = b[at + 4 : at + 4 + min(size, 4)]
    return int.from_bytes(data, "little", signed=size == 4 and name in ("PSRCounter", "PendingCommandCounter"))


DONE_BAND = (0x50, 0x51, 0x5A, 0x65)  # the action SM's closing states
_last_ram = [None]
_seat_rows: list[list] = []
_end_rows: list[list] = []
_returns: list[int] = []
_key_rows: list[list] = []
_vsync_rows: list[dict] = []
_voice_rows: list[tuple] = []
_watch: list[tuple[str, int, str]] = []  # `--watch`: name, main-RAM offset, struct format
_watch_rows: list[list] = []
_log_voices = [False]
VOICE_RECORDS = 0x1CDB50  # libsnd's per-voice records, 0x36 bytes each
CUE_OWNER = 0x21  # a record's `+0x10` owner for the cue slot


def voice_row(b: bytes, ram: bytes, cdc: int) -> None:
    """`--voices-out`: the voices staged for the next blank that the cue slot
    owns, every voice's registers and live envelope, and the CD clip's head."""
    spu = b.find(b"\nSPUControl")
    # The register file and sound RAM stand behind the control word.
    regs = b.find(b"\x04Regs", spu) + 9
    sram = b.find(b"\x06SPURAM", spu) + 11
    words = struct.unpack_from("<256H", b, regs)
    cue = {v for v in range(24) if ram[VOICE_RECORDS + v * 0x36 + 0x10] == CUE_OWNER}
    mask = struct.unpack_from("<I", ram, KEY_ON)[0] & 0xFFFFFF
    level = [var(b, f"Voices[{v}].ADSR.EnvLevel") for v in range(24)]
    clip = None
    if struct.unpack_from("<I", ram, DRIVE_STATE)[0] and var(b, "DriveStatus", cdc) == 5:
        clip = (var(b, "CurSector", cdc), var(b, "SeekTarget", cdc), var(b, "FilterChan", cdc))
    # Sound RAM is read for the image behind a key-on alone: a long film would hold gigabytes.
    if len(_voice_rows) > 1 and not _voice_rows[-2][1]:
        _voice_rows[-1] = (*_voice_rows[-1][:5], b"", *_voice_rows[-1][6:])
    _voice_rows.append((struct.unpack_from("<I", ram, VCOUNT)[0], mask, cue, words, level,
                        b[sram : sram + 0x80000], clip,
                        struct.unpack_from("<I", ram, VSYNC_RETURN)[0], cost_cols(ram)[1]))


def sample_crc(sram: bytes, start: int) -> tuple[int, int]:
    """CRC-32 of a sample's ADPCM blocks through its end flag, and their count."""
    at = start
    while at + 16 <= len(sram) and (at - start) // 16 < 0x2000:
        at += 16
        if sram[at - 15] & 1:
            break
    return zlib.crc32(sram[start:at]), (at - start) // 16


def voice_lines(rows: list[tuple]) -> str:
    """The `--voices-out` text, in the layout of the engine's `<cast>.voices`:
    `K tick voice pitch left right adsr1 adsr2 reverb crc blocks` per cue key-on
    and `V tick voice pitch left right level` per sounding cue voice, ticks in
    vsyncs from the state, `X tick sectors target channel` while a clip is read,
    and `T tick start cost` for each vsync an image shows (a dropped key leaves
    one out): the vsync its game frame opened on, `VSync`'s return, and the last
    frame time the pacer stored. A staged voice's registers are the next image's, which the flush
    between the two wrote."""
    out, seen = [], set()
    v0 = rows[0][0] if rows else 0
    rows = [r for r in rows if not (r[0] in seen or seen.add(r[0]))]
    for n, (vsync, mask, cue, words, level, sram, clip, start, cost) in enumerate(rows):
        t = vsync - v0
        out.append(f"T {t} {start - v0} {cost}")
        if n + 1 < len(rows):
            nxt = rows[n + 1]
            for v in sorted(cue):
                if mask >> v & 1:
                    left, right, pitch, addr, a1, a2 = nxt[3][v * 8 : v * 8 + 6]
                    crc, blocks = sample_crc(nxt[5], addr * 8)
                    rev = (nxt[3][0xCC] | nxt[3][0xCD] << 16) >> v & 1
                    out.append(f"K {t} {v} {pitch} {left} {right} {a1:04x} {a2:04x} {rev} {crc:08x} {blocks}")
        for v in sorted(cue):
            if level[v]:
                left, right, pitch = words[v * 8 : v * 8 + 3]
                out.append(f"V {t} {v} {pitch} {left} {right} {level[v]}")
        if clip:
            out.append(f"X {t} {clip[0]} {clip[1]} {clip[2]}")
    return "\n".join(out) + "\n"


def seat_row(ram: bytes) -> list:
    """`--seats-out`: the drainer's sustained latch and held count, and every
    seat's anim bytes `+0x1D9` current, `+0x1DA` staged, `+0x1DB` latched,
    `+0x1DC` flags: which commit tore a sustained run down (`FUN_8004AD80`
    compares `+0x1DB` with `+0x1DA` ahead of `FUN_80017910`)."""
    out = [struct.unpack_from("<I", ram, VCOUNT)[0], struct.unpack_from("<i", ram, SUSTAINED_CUE)[0],
           struct.unpack_from("<I", ram, SUSTAINED_HELD)[0] & 0xFF]
    for seat in range(SEATS):
        actor = struct.unpack_from("<I", ram, ACTOR_TABLE + 4 * seat)[0] & 0x1FFFFF
        out += [ram[actor + o] if actor else -1 for o in (0x1D9, 0x1DA, 0x1DB, 0x1DC)]
    # The BIOS `rand()` seed word and every seat's HP `+0x14C`: which draw a
    # hit resolved on and what it took, beside the cue it rang.
    out.append(struct.unpack_from("<I", ram, RAND_SEED)[0])
    for seat in range(SEATS):
        actor = struct.unpack_from("<I", ram, ACTOR_TABLE + 4 * seat)[0] & 0x1FFFFF
        out.append(struct.unpack_from("<H", ram, actor + 0x14C)[0] if actor else -1)
    return out


def row(path: Path) -> list | None:
    raw = path.read_bytes()
    try:
        b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    except (EOFError, OSError):
        return None
    name = b"MainRAM.data8"
    i = b.find(bytes([len(name)]) + name)
    if i < 0:
        return None
    ram = b[i + 1 + len(name) + 4 :][: 0x200000]
    if len(ram) != 0x200000:
        return None
    ctx = struct.unpack_from("<I", ram, CTX_PTR)[0] & 0x1FFFFF
    cdc = b.find(b"CDC")
    # Bytes of main RAM that moved since the last frame: a game loop held inside a
    # blocking CD call moves only what the interrupt handlers write.
    prev, _last_ram[0] = _last_ram[0], ram
    # Left out of a `--voices-out` run, where it is most of a row's time.
    moved = -1 if prev is None or _log_voices[0] else sum(1 for x, y in zip(prev[0x10000:0x1F0000:4], ram[0x10000:0x1F0000:4]) if x != y)
    ring = [struct.unpack_from("<h", ram, RING_IDS + 2 * n)[0] for n in range(4)] + \
        [struct.unpack_from("<I", ram, RING_TIMERS + 4 * n)[0] for n in range(4)]
    sp = b.find(b"ScratchRAM.data8")
    step = b[sp + 16 + 4 + FRAME_STEP] if sp >= 0 else -1
    # The acting seat's anim bytes `+0x1D9` current, `+0x1DA` queued, `+0x1DC`
    # flags, and the strike cursor `ctx[+0x15]`: a strike loop's pacing.
    seat = ram[ctx + 0x13] & 7
    actor = struct.unpack_from("<I", ram, ACTOR_TABLE + 4 * seat)[0] & 0x1FFFFF
    anims = [seat] + [ram[actor + o] if actor else -1 for o in (0x1D9, 0x1DA, 0x1DC)] + [ram[ctx + 0x15]]
    _seat_rows.append(seat_row(ram))
    if _log_voices[0]:
        voice_row(b, ram, max(cdc, 0))
    if _watch:
        _watch_rows.append([struct.unpack_from("<I", ram, VCOUNT)[0]]
                           + [struct.unpack_from("<" + f, ram, at)[0] for _, at, f in _watch])
    _returns.append(struct.unpack_from("<I", ram, VSYNC_RETURN)[0])
    # `--vsync-steps-out`: the row as `vsync-step-track.py` reads an image.
    if sp >= 0:
        _vsync_rows.append(dict(
            vsync=struct.unpack_from("<I", ram, VCOUNT)[0],
            start=struct.unpack_from("<I", ram, VSYNC_RETURN)[0],
            state=ram[ctx + 7],
            phase=ram[ctx + 0x279] if ram[ctx + 7] in ACTION_BANDS else 0,
            step=b[sp + 16 + 4 + vsync_steps.WAIT_STEP],
            cost=struct.unpack_from("<I", ram, vsync_steps.FRAME_TIME)[0]))
    # `--keys-out`: the voices staged for the next blank's flush. The cue
    # key-on `FUN_80065034` ORs a voice's bit into the accumulator and the
    # sound tick's head flushes and clears it once a vertical blank, so an
    # image a vsync in holds the voices that blank keys.
    _key_rows.append([struct.unpack_from("<I", ram, VCOUNT)[0],
                      struct.unpack_from("<I", ram, KEY_ON)[0] & 0xFFFFFF]
                     + [struct.unpack_from("<h", ram, RING_IDS + 2 * n)[0] for n in range(4)])
    # `--end-out`: the results sequencer's words (`FUN_8004E568`) beside the
    # drive: the end signal, its cause / load-phase word, the phase halfword
    # `ctx[+0x6CE]`, the results hold, the side-band request `ctx[+0x26B]`.
    _end_rows.append([struct.unpack_from("<I", ram, VCOUNT)[0], ram[0x7BD71],
                      struct.unpack_from("<I", ram, 0x7BD2C)[0], struct.unpack_from("<H", ram, ctx + 0x6CE)[0],
                      struct.unpack_from("<I", ram, 0x7BD6C)[0], ram[ctx + 0x26B], ram[ctx + 7],
                      struct.unpack_from("<H", ram, 0x7B83C)[0], var(b, "DriveStatus", max(cdc, 0)),
                      var(b, "CurSector", max(cdc, 0)), struct.unpack_from("<I", ram, 0x7BD64)[0]])
    return [struct.unpack_from("<I", ram, VCOUNT)[0], ram[ctx + 0x279], ram[ctx + 0x276],
            struct.unpack_from("<I", ram, DRIVE_STATE)[0], ram[ctx + 7],
            struct.unpack_from("<i", ram, DUCK_CELL)[0]] + anims + [var(b, v, max(cdc, 0)) for v in CDC_VARS] + \
        [moved, step, struct.unpack_from("<I", ram, FRAME_COUNT)[0]] + ring + \
        [struct.unpack_from("<I", ram, SILENT_INDEX)[0]] + cost_cols(ram)


def cost_cols(ram: bytes) -> list:
    """The pacer's cursor and the newest frame time it stored (`FUN_80016B6C`):
    how long the frame that just ended ran, in hblanks, which is where its
    drain keyed the ring's cues."""
    cur = struct.unpack_from("<I", ram, COST_CURSOR)[0] & 0xF
    return [cur, struct.unpack_from("<h", ram, COST_RING + 2 * ((cur - 1) & 0xF))[0]]


ACTION_BANDS = (0x35, 0x36, 0x70)  # the module bands, where a step track keys the phase


def overruns(starts: list[int], returns: list[int], steps: list[int]) -> list[int]:
    """Vsyncs each frame ran past its step, timed off `VSync(n)`'s return
    word (`FUN_8005FB84` stores the count it returned on at `0x8005FCA0`):
    a frame opens on the vsync the word changes to and lasts to the next
    change. `starts` is each track line's frame's opening count, `None` for
    a line no row saw."""
    edges = sorted(set(returns))
    out = []
    for start, step in zip(starts, steps):
        later = [e for e in edges if start is not None and e > start]
        out.append(max(0, later[0] - start - max(step, 1)) if later else 0)
    return out


def step_track(rows: list[list], returns: list[int] | None = None) -> str:
    """`state phase step` per game frame, in order: the state on the frame's
    first row (the state its pass opens on) and the step on its last, as
    `scripts/ci/cast-sequence.py`'s `retail_step_track` writes it. A row that
    repeats a vsync is a frame-advance key the emulator dropped, and is
    skipped. Frames that ran between the state and the first stepped row (the
    emulator plays while it is being paused) have no row of their own and take
    the one before them's: left out, the track is that many passes short."""
    seen, frames = set(), []
    returns = returns if returns is not None else [None] * len(rows)
    for r, ret in zip(rows, returns):
        vsync, frame = r[0], r[-12]
        if vsync in seen:
            continue
        seen.add(vsync)
        if frames and frames[-1][0] == frame:
            frames[-1][2] = r
            frames[-1][3] = ret
        else:
            missed = range(frames[-1][0] + 1, frame) if frames else ()
            frames.extend([m, frames[-1][2], frames[-1][2], None] for m in missed)
            frames.append([frame, r, r, ret])
    # A line's frame is the one its last row stands in: the counter bumps at
    # the head of `FUN_80016B6C`, after the frame's logic, so its last row is
    # in the next real frame, ahead of that frame's own bump.
    over = overruns([f[3] for f in frames], [x for x in returns if x is not None],
                    [f[2][-13] for f in frames])
    out = []
    for n, (_, first, last, _ret) in enumerate(frames):
        state, step = first[4], last[-13]
        phase = first[1] if state in ACTION_BANDS else 0
        # The frame's own time is the pacer's newest sample once the next
        # frame has opened: the drain that keys its cues runs where it ends.
        cost = f" {frames[n + 1][1][-1]}" if n + 1 < len(frames) else ""
        # A line ahead of frames no row saw spans those too: no reading.
        seen_next = n + 1 < len(frames) and frames[n + 1][3] is not None
        late = f" over={over[n]}" if over[n] and seen_next else ""
        out.append(f"{state} {phase} {step}{cost}{late}\n")
    return "".join(out)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("state", help="scenarios.toml label of a mednafen library state, or a .mcr file "
                                  "(a state --states-out kept, to play on from)")
    ap.add_argument("--frames", type=int, default=120)
    ap.add_argument("--out", required=True)
    ap.add_argument("--steps-out", help="also write the recording's frame steps here")
    ap.add_argument("--seats-out", help="also write the sustained-cue latch and every seat's anim bytes here")
    ap.add_argument("--end-out", help="also write the results sequencer's words per frame here: the end "
                                      "signal, its cause word, the phase halfword, the hold, the side-band request")
    ap.add_argument("--vsync-steps-out", help="also write the step track cut on `VSync`'s return word, as "
                                              "`vsync-step-track.py` writes it off a RAM film: the track to score "
                                              "beside --wav-out (the counter-keyed --steps-out splits an overrunning frame)")
    ap.add_argument("--keys-out", help="also write each vsync's key-on accumulator `0x801CDB48` here, "
                                       "one line per voice keyed: `vsync sample voice` from the state")
    ap.add_argument("--voices-out", help="also write what every cue voice was keyed with and how it sounded, per "
                                         "vsync, for `scripts/ci/cue-ledger.py`")
    ap.add_argument("--wav-out", help="also record the emulator's sound from the state's instant here "
                                      "(`-soundrecord`), in the same session as the stepped rows, so the WAV "
                                      "and the step track share one clock; after the last stepped frame the "
                                      "emulator runs on until the WAV holds --wav-seconds")
    ap.add_argument("--wav-seconds", type=int, default=40)
    ap.add_argument("--display", type=int, default=278)
    ap.add_argument("--settle", type=float, default=0.6,
                    help="seconds between launch and pausing; the game runs meanwhile, so a "
                         "shorter one logs the frames just after the state")
    ap.add_argument("--states-out", metavar="DIR",
                    help="keep the stepped save state of every frame whose action state `ctx[+0x07]` differs "
                         "from the frame before, as `<vsync>_<action state>.mcr`: with `--tap`, the states a "
                         "played fight passes through (an action's first frame, the results sequencer's), "
                         "for the PCM oracle's cast channel. Sony-derived: a scratch or `captures/` folder")
    ap.add_argument("--stride", type=int, default=1,
                    help="frames advanced per image: a fight played on for its states alone (--states-out) needs no "
                         "image of every vsync. The step tracks, keys and voices do")
    ap.add_argument("--tap", metavar="KEY:PERIOD",
                    help="hold this X key (mednafen's default pad map: KP_2 is Cross) over two frames every "
                         "PERIOD frames until the battle-end signal rises: plays a fight parked on a menu to its end")
    ap.add_argument("--pad", metavar="VSYNC:KEY[:LEN];...",
                    help="hold each X key for LEN (2) vsyncs from VSYNC on, counted from the state: a pad script for the "
                         "menu paths --tap cannot make. i j k l are up, left, down, right (moved off mednafen's "
                         "w a s d, because the frame-advance key is alt+a and presses a pad Left with every frame), "
                         "the rest mednafen's defaults: KP_2 Cross, KP_6 Circle, KP_8 Triangle, KP_4 Square, "
                         "Return Start")
    ap.add_argument("--movie-pad", metavar="SCRIPT",
                    help="play this pad script as a movie, in play-record.py's grammar (`A-B:BTN,...` or "
                         "`BTN@FROM+EVERY`): the pad of a played-sound recording, vsync for vsync")
    ap.add_argument("--watch", metavar="NAME=ADDR:FMT,...", help="main-RAM words to log each vsync (struct formats)")
    ap.add_argument("--watch-out", help="where --watch's columns go, a CSV")
    ap.add_argument("--keep-at", metavar="VSYNC,...",
                    help="with --states-out, also keep the stepped state at these vsyncs from the state, as "
                         "`at<vsync>_<action state>.mcr`")
    ap.add_argument("--done-tail", type=int, metavar="VSYNCS",
                    help="stop this many vsyncs past the action's Done band (0x50 / 0x51 / 0x5A / 0x65), where "
                         "`audio-pcm.py`'s cast recordings stop, --frames staying the most it steps")
    a = ap.parse_args()
    _log_voices[0] = bool(a.voices_out)
    for item in filter(None, (a.watch or "").split(",")):
        name, _, rest = item.partition("=")
        at, _, fmt = rest.partition(":")
        _watch.append((name, int(at, 16) & 0x1FFFFF, fmt or "I"))
    script = []
    for item in filter(None, (a.pad or "").split(";")):
        at, pad_key, *length = item.strip().split(":")
        script.append((int(at), pad_key, int(length[0]) if length else 2))
    keep_at = {int(f) for f in (a.keep_at or "").split(",") if f}
    if keep_at and not a.states_out:
        ap.error("--keep-at needs --states-out")
    tap = None
    if a.tap:
        k, _, per = a.tap.partition(":")
        tap = (k, int(per or 30))
    disc = Path(os.environ["LEGAIA_DISC_BIN"])
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    state = Path(a.state) if a.state.endswith(".mcr") else \
        audio_pcm.state_file(a.state, REPO / "saves" / "library", manifest)
    if state is None:
        print(f"no mednafen library state {a.state}")
        return 1
    rows = [["vsync", "phase", "sideband", "drive_word", "action_state", "duck",
             "seat", "anim_current", "anim_queued", "anim_flags", "strike_cursor"] + CDC_VARS + ["ram_words_moved", "step", "frame"] + \
        [f"id{n}" for n in range(4)] + [f"timer{n}" for n in range(4)] + ["silent_index", "ring_cur", "frame_cost"]]
    with tempfile.TemporaryDirectory(prefix="drive-timeline-") as t:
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
        shutil.copy(state, home / "mcs" / "state.mca")
        if a.movie_pad:
            spec = importlib.util.spec_from_file_location("play_record", REPO / "scripts/mednafen/play-record.py")
            rec = importlib.util.module_from_spec(spec)
            sys.modules["play_record"] = rec
            spec.loader.exec_module(rec)
            raw = state.read_bytes()
            raw = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
            (home / "mcm").mkdir()
            (home / "mcm" / "play.mcm").write_bytes(rec.movie(raw, rec.pad_words(a.movie_pad, a.frames + 60)))
        rows.append(row(state))
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy",
                   MEDNAFEN_ALLOWMULTI="1", DISPLAY=f":{a.display}")
        server = subprocess.Popen(["Xvfb", f":{a.display}", "-screen", "0", "800x600x24"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
        # `-autosave` loads the state before the first frame runs, so the
        # recording's sample 0 is the state, as `audio-pcm.py --capture`'s is.
        partial = Path(a.wav_out).with_suffix(".partial.wav") if a.wav_out else None
        if partial:
            partial.unlink(missing_ok=True)
        record = ["-sound.rate", "44100", "-soundrecord", str(partial)] if partial else []
        # The directions off `a`: SDL scancodes of i, j, k, l.
        moved = [w for d, code in (("up", 12), ("left", 13), ("down", 14), ("right", 15))
                 for w in (f"-psx.input.port1.gamepad.{d}", f"keyboard 0x0 {code}")] if script else []
        emu = subprocess.Popen(
            ["mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X",
             "-filesys.state_comp_level", "1", "-sound.driver",
             "sdl", "-video.driver", "softfb", "-video.fs", "0", "-psx.input.port1", "gamepad",
             *moved, *record, *(["-filesys.fname_movie", "play.%x", "-command.load_movie", "keyboard 0x0 68"]
                                if a.movie_pad else []), str(stage / disc.with_suffix(".cue").name)],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(a.settle)
        key = lambda k: subprocess.run(["xdotool", "key", k], env=env, capture_output=True)
        key("Pause")
        time.sleep(0.2)
        if a.movie_pad:
            key("F11")  # the movie loads the state again: its first record is the next frame's
            time.sleep(0.3)
        saved, seen = home / "mcs" / "state.mc0", None
        try:
            done_at = None
            for n in range(a.frames):
                if a.done_tail is not None:
                    inside = rows[-1][4] in DONE_BAND
                    if done_at is None and inside != (rows[1][4] in DONE_BAND):
                        done_at = rows[-1][0]
                    if done_at is not None and rows[-1][0] >= done_at + a.done_tail:
                        break
                # `--tap`: hold the key over two frame advances every period,
                # until the battle-end signal `DAT_8007BD71` reads `0xFE`.
                now = rows[-1][0] - rows[1][0]
                held = [k for at, k, length in script if at <= now < at + length]
                if tap is not None and n % tap[1] < 2 and not (_end_rows and _end_rows[-1][1] == 0xFE):
                    held.append(tap[0])
                for k in held:
                    subprocess.run(["xdotool", "keydown", k], env=env, capture_output=True)
                for _ in range(a.stride):
                    key("alt+a")
                    time.sleep(0.03)
                if held:
                    time.sleep(0.03)
                    for k in held:
                        subprocess.run(["xdotool", "keyup", k], env=env, capture_output=True)
                key("F5")
                for _ in range(100):
                    time.sleep(0.03)
                    if saved.exists() and saved.stat().st_mtime_ns != seen:
                        time.sleep(0.03)
                        r = row(saved)
                        if r:
                            seen = saved.stat().st_mtime_ns
                            # `action_state` is column 4; the header row is a list of names.
                            if a.states_out and len(rows) > 1 and r[4] != rows[-1][4]:
                                keep = Path(a.states_out)
                                keep.mkdir(parents=True, exist_ok=True)
                                shutil.copy(saved, keep / f"{r[0]}_{int(r[4]):02x}.mcr")
                            at = r[0] - rows[1][0]
                            if at in keep_at:
                                keep = Path(a.states_out)
                                keep.mkdir(parents=True, exist_ok=True)
                                shutil.copy(saved, keep / f"at{at}_{int(r[4]):02x}.mcr")
                            rows.append(r)
                            break
            if partial:
                # Unpause and let the emulator run the WAV out.
                key("Pause")
                want = a.wav_seconds * 44100 * 4 + 44
                for _ in range(a.wav_seconds * 80):
                    time.sleep(0.25)
                    if partial.exists() and partial.stat().st_size >= want:
                        break
        finally:
            emu.terminate()
            time.sleep(0.5)
            emu.kill()
            server.terminate()
    Path(a.out).write_text("\n".join(",".join(str(v) for v in r) for r in rows) + "\n")
    print(f"{a.state}: {len(rows) - 1} frames -> {a.out}")
    if a.seats_out:
        head = ["vsync", "sustained_cue", "sustained_held"] + \
            [f"s{n}_{k}" for n in range(SEATS) for k in ("cur", "staged", "latched", "flags")] + \
            ["rand_seed"] + [f"s{n}_hp" for n in range(SEATS)]
        Path(a.seats_out).write_text("\n".join(",".join(str(v) for v in r)
                                               for r in [head, *_seat_rows]) + "\n")
        print(f"{a.state}: seats -> {a.seats_out}")
    if a.end_out:
        head = ["vsync", "signal", "cause", "phase", "hold", "sideband", "action_state", "mode",
                "drive_status", "cur_sector", "pose"]
        Path(a.end_out).write_text("\n".join(",".join(str(v) for v in r) for r in [head, *_end_rows]) + "\n")
        print(f"{a.state}: end sequencer -> {a.end_out}")
    if partial:
        if not partial.exists() or partial.stat().st_size < a.wav_seconds * 44100 * 4 + 44:
            print(f"{a.state}: mednafen wrote too little sound")
            return 1
        partial.replace(a.wav_out)
        print(f"{a.state}: sound -> {a.wav_out}")
    if a.watch_out:
        Path(a.watch_out).write_text("\n".join(",".join(str(v) for v in r) for r in
                                              [["vsync", *(n for n, _, _ in _watch)], *_watch_rows]) + "\n")
        print(f"{a.state}: watched words -> {a.watch_out}")
    if a.keys_out:
        # The state image's row is vsync 0 of the WAV; a repeated vsync is a
        # dropped frame-advance key.
        v0, seen, lines = _key_rows[0][0], set(), []
        for v, mask, *_ in _key_rows:
            if v in seen:
                continue
            seen.add(v)
            for voice in range(24):
                if mask >> voice & 1:
                    lines.append(f"{v - v0} {round((v - v0) * 44100 / audio_pcm.VSYNC_HZ)} {voice}\n")
        Path(a.keys_out).write_text("".join(lines))
        print(f"{a.state}: key-ons -> {a.keys_out}")
    if a.voices_out:
        Path(a.voices_out).write_text(voice_lines(_voice_rows))
        print(f"{a.state}: cue voices -> {a.voices_out}")
    if a.vsync_steps_out:
        Path(a.vsync_steps_out).write_text(vsync_steps.track(_vsync_rows))
        print(f"{a.state}: VSync-return frame steps -> {a.vsync_steps_out}")
    if a.steps_out:
        Path(a.steps_out).write_text(step_track(rows[1:], _returns))
        print(f"{a.state}: frame steps -> {a.steps_out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
