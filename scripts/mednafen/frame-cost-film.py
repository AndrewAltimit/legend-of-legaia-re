#!/usr/bin/env python3
"""Step a mednafen library state frame by frame and log what each frame cost.

One CSV row per emulated frame: libetc's VSync counter, the main loop's frame counter
`gp+0x480`, the action state `ctx[+0x07]`, the module phase `ctx[+0x279]`, the party
size `ctx[+0x00]`, the frame step `0x1F800393`, the frame-cost words `gp+0x3A8` (the
hblanks to the CPU's end of frame) and `gp+0x3AC` (after `DrawSync`, the ring's entry),
the ring's newest entry, the GPU draw-time model (`gpu_cost.py`) of the table the GPU
was handed last (`*_drawn`) and of the one the CPU builds (`*_cur`), in hblanks (`gpu_*` +
`dma_*` on DuckStation's costs, `med_*` the whole wait on mednafen's own rules), and the
CPU's PC and `ra` at the frame boundary, with the clip sequencer's state word and the CD
controller's counters (`PSRCounter`, the cycles its drive state has left), and `in_irq`, whether
the vblank asserts inside an interrupt's service (the score's calc runs early that vsync), then
the live camera, the cue ring's ids and countdowns, the acting seat and the `rand()` word. Numbers only: it changes nothing and gates
nothing. Steps the emulator as `drive-timeline.py` does (advance-frame and save-state
keys through xdotool on a private Xvfb). `--pad` plays a pad script from the state on, as
`play-record.py` does: the words, steps and cues of one of its recordings, a vsync at a time.

    scripts/mednafen/frame-cost-film.py zenoir_summon_mid_cast --frames 500 --out zenoir.csv

`scripts/ci/frame-cost-agreement.py` reads the CSV. See docs/subsystems/battle-stage-camera/frame-cost-console.md,
"What a real console's frame costs".
"""
import argparse, gzip, os, shutil, struct, subprocess, sys, tempfile, time, tomllib, csv
from pathlib import Path
REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from gpu_cost import ot_cost, HBLANK_CPU, med_ot_cost, MED_HBLANK_CPU  # noqa: E402
import importlib.util  # noqa: E402
spec = importlib.util.spec_from_file_location("audio_pcm", REPO / "scripts" / "ci" / "audio-pcm.py")
audio_pcm = importlib.util.module_from_spec(spec); sys.modules["audio_pcm"] = audio_pcm; spec.loader.exec_module(audio_pcm)
play = importlib.util.spec_from_file_location("play_record", Path(__file__).resolve().parent / "play-record.py")
play_record = importlib.util.module_from_spec(play); sys.modules["play_record"] = play_record; play.loader.exec_module(play_record)
u32 = lambda r, a: struct.unpack_from('<I', r, a & 0x1FFFFF)[0]

def row(path, image=None, gpu=True):
    raw = path.read_bytes()
    try: b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    except Exception: return None
    n = b'MainRAM.data8'; i = b.find(bytes([len(n)]) + n)
    if i < 0: return None
    ram = b[i + 1 + len(n) + 4:][:0x200000]
    if len(ram) != 0x200000: return None
    sp = b.find(b'ScratchRAM.data8'); scr = b[sp + 20: sp + 20 + 0x400]
    if image: image.write_bytes(gzip.compress(ram + scr, 1))
    ctx = u32(ram, 0x8007BD24)
    otlen = struct.unpack_from('<H', scr, 0x3A6)[0]; idx = struct.unpack_from('<h', ram, 0x7B74C)[0] & 1
    g = []
    for r in (idx ^ 1, idx):
        base = u32(ram, 0x8007BF30 + r * 0x74 + 0x70)
        draw, dma, st = ot_cost(ram, base + otlen * 4 - 4, limit=40000) if otlen and gpu else (0, 0, {'poly': 0})
        med = med_ot_cost(ram, base + otlen * 4 - 4)[0] if otlen and gpu else 0
        g += [round(draw / HBLANK_CPU, 1), round(dma / HBLANK_CPU, 1), st['poly'], round(med / MED_HBLANK_CPU, 1)]
    cur = u32(ram, 0x8007B758) & 0xF
    newest = struct.unpack_from('<h', ram, 0x84098 + 2 * ((cur - 1) & 15))[0]
    cx = ctx & 0x1FFFFF
    pi = b.find(bytes([9]) + b'BACKED_PC'); pc = struct.unpack_from('<I', b, pi + 10 + 4)[0] if pi >= 0 else 0
    gi = b.find(bytes([3]) + b'GPR'); ra = struct.unpack_from('<I', b, gi + 4 + 4 + 31 * 4)[0] if gi >= 0 else 0
    cdc = max(b.find(b'CDC'), 0); var = lambda k: audio_pcm.mednafen_var(b, k, cdc)
    s32 = lambda v: v - (1 << 32) if v is not None and v >= 1 << 31 else v
    return dict(vsync=u32(ram, 0x8007A894), frame=u32(ram, 0x8007B798), st7=ram[cx + 7], phase=ram[cx + 0x279],
                party=ram[cx], step=scr[0x393], cpu=u32(ram, 0x8007B6C0), tot=u32(ram, 0x8007B6C4), newest=newest,
                gpu_drawn=g[0], dma_drawn=g[1], polys_drawn=g[2], gpu_cur=g[4], dma_cur=g[5], polys_cur=g[6],
                med_drawn=g[3], med_cur=g[7], pc=hex(pc), ra=hex(ra),
                # The CD: the clip sequencer's state `gp+0x928` and the drive's own counters.
                xa=u32(ram, 0x8007BC40), drive=s32(var('DriveStatus')), psr=s32(var('PSRCounter')),
                cmd=var('PendingCommand'), cmd_phase=var('PendingCommandPhase'), cmd_left=s32(var('PendingCommandCounter')),
                head=var('CurSector'), target=var('SeekTarget'), mode=var('Mode'),
                # In an exception at the boundary (the vblank's assertion): the CPU's status word has
                # its interrupts held (`IEc` clear), so libetc's dispatcher, looping on the CD poll's
                # interrupt, takes the vblank and runs the score's calc early that vsync.
                in_irq=in_irq(b),
                # The live camera's rotation and translation, the cue ring and the `rand()` word,
                # which `scripts/ci/play-clock-films.py` holds the port's battle against.
                **{k: struct.unpack_from('<h', ram, 0x7B790 + 2 * i)[0] for i, k in enumerate(('pitch', 'yaw'))},
                **{k: struct.unpack_from('<i', ram, 0x840B8 + 4 * i)[0] for i, k in enumerate(('trx', 'try', 'trz'))},
                **{f'cue{i}': struct.unpack_from('<h', ram, 0x7B6D8 + 2 * i)[0] for i in range(4)},
                **{f'cue_left{i}': u32(ram, 0x8007C338 + 4 * i) for i in range(4)},
                acting=ram[cx + 0x13], rand=u32(ram, 0x80009010))

def in_irq(b):
    i = b.find(bytes([8]) + b'CP0.Regs')
    if i < 0: return None
    return int(not struct.unpack_from('<I', b, i + 9 + 4 + 12 * 4)[0] & 1)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('state', help='scenarios.toml label of a mednafen library state, or a .mcr file'); ap.add_argument('--frames', type=int, default=120)
    ap.add_argument('--out', required=True); ap.add_argument('--display', type=int, default=389)
    ap.add_argument('--no-gpu-model', action='store_true', help='leave the draw-time columns at 0: they take '
                    'most of a row, and the frame words, the camera and the cues need none of them')
    ap.add_argument('--past-done', type=int, default=0, metavar='N',
                    help="stop N rows into the action's Done band (0x51), whatever --frames has left")
    ap.add_argument('--settle', type=float, default=0.15)
    ap.add_argument('--pad', default='', help="play a pad script (play-record.py's grammar) from the state on")
    ap.add_argument('--ram-from', type=int, default=0, metavar='ROW', help='keep no --ram-out image before this row')
    ap.add_argument('--ram-out', type=Path, help='also keep each frame\'s RAM + scratchpad here, '
                    '<row>.bin.gz (Sony-derived: a gitignored folder); see battle-cost --frame-image')
    a = ap.parse_args()
    disc = Path(os.environ["LEGAIA_DISC_BIN"])
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    state = Path(a.state) if a.state.endswith('.mcr') else audio_pcm.state_file(a.state, REPO / "saves" / "library", manifest)
    if state is None: print('no state', a.state); return 1
    if a.ram_out: a.ram_out.mkdir(parents=True, exist_ok=True)
    image = lambda: a.ram_out / f'{len(rows):05d}.bin.gz' if a.ram_out and len(rows) >= a.ram_from else None
    rows = []
    with tempfile.TemporaryDirectory(prefix="frame-cost-film-") as t:
        tmp = Path(t); stage, home = tmp / "disc", tmp / "home"
        (home / "mcs").mkdir(parents=True); (home / "firmware").mkdir(); stage.mkdir()
        (stage / disc.name).symlink_to(disc)
        shutil.copy(disc.with_suffix(".cue"), stage / disc.with_suffix(".cue").name)
        fw = Path.home() / ".mednafen" / "firmware" / "scph5501.bin"
        shutil.copy(fw, home / "firmware" / fw.name)
        shutil.copy(state, home / "mcs" / "state.mca")
        movie = []
        if a.pad:
            raw = state.read_bytes(); raw = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
            (home / "mcm").mkdir()
            (home / "mcm" / "play.mcm").write_bytes(play_record.movie(raw, play_record.pad_words(a.pad, a.frames + 60)))
            movie = ["-filesys.fname_movie", "play.%x", "-command.load_movie", "keyboard 0x0 68"]
        r0 = row(state, image(), not a.no_gpu_model); r0['src'] = 'state'; rows.append(r0)
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy", MEDNAFEN_ALLOWMULTI="1", DISPLAY=f":{a.display}")
        server = subprocess.Popen(["Xvfb", f":{a.display}", "-screen", "0", "800x600x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
        emu = subprocess.Popen(["mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X", "-sound.driver", "sdl",
                                *movie, "-video.driver", "softfb", "-filesys.state_comp_level", "1", "-video.fs", "0", "-psx.input.port1", "gamepad",
                                str(stage / disc.with_suffix(".cue").name)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        key = lambda k: subprocess.run(["xdotool", "key", k], env=env, capture_output=True)
        # The state runs from the moment it loads, so the pause goes out as soon as the window can
        # take it: what plays before that is missing from the recording.
        for _ in range(int(a.settle / 0.05)):
            if subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "."], env=env, capture_output=True).stdout:
                break
            time.sleep(0.05)
        time.sleep(0.2)
        if a.pad:  # the movie loads the state again, and plays while the pause is on its way
            time.sleep(2)
            subprocess.run(["xdotool", "key", "F11", "key", "Pause"], env=env, capture_output=True)
        else:
            key("Pause")
        time.sleep(0.2)
        saved, seen = home / "mcs" / "state.mc0", None
        try:
            for _ in range(a.frames):
                if a.past_done and sum(r['st7'] == 0x51 for r in rows) >= a.past_done: break
                key("alt+a"); time.sleep(0.03); key("F5")
                for _ in range(100):
                    time.sleep(0.03)
                    if saved.exists() and saved.stat().st_mtime_ns != seen:
                        time.sleep(0.03)
                        r = row(saved, image(), not a.no_gpu_model)
                        if r: seen = saved.stat().st_mtime_ns; r['src'] = 'adv'; rows.append(r); break
        finally:
            emu.terminate(); time.sleep(0.5); emu.kill(); server.terminate()
    with open(a.out, 'w', newline='') as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys())); w.writeheader(); w.writerows(rows)
    print(a.state, len(rows), '->', a.out)

if __name__ == '__main__':
    sys.exit(main())
