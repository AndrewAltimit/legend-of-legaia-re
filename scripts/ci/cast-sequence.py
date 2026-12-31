#!/usr/bin/env python3
"""Measure one cast frame by frame against retail (the cast-sequence oracle).

Three stages, each cached under `--out`:

1. retail  - `scripts/pcsx-redux/autorun_cast_sequence.lua` from a library
             PCSX-Redux battle state: inject the action id into the acting
             seat's queue, dump the displayed frame every `--every` vsyncs
             plus per-vsync metadata (`<out>/retail/`). Slow (an emulator
             run); reused until `--recapture`.
2. engine  - the retail-compare image child for the same state
             (`LEGAIA_RC_CHILD_LOG=1`, kept under `<out>/rc/`), re-run with
             the cast seeded as `LEGAIA_BATTLE_INFLIGHT` (party caster) or
             `LEGAIA_BATTLE_MONSTER_CAST` (monster caster) and the
             `LEGAIA_DIAG_CAST_SEQ` recorder (`<out>/engine/`). Seconds.
3. score   - `legaia-engine cast-sequence-score`: pair the frames on the
             action-SM clock, score each pair with the retail-compare block
             metric, match the two sides' sound cues (`sfx.csv`), write
             `report.md` / `report.json` / `strip.png`.

    scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu
    scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu --engine-only

The outputs hold retail pixels and RAM: they live under the gitignored
`captures/` (default) or a scratch directory, never in the repo. See
`docs/tooling/cast-sequence-oracle.md`.
"""

import argparse
import csv
import functools
import hashlib
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import lane_guards  # noqa: E402
PROFILE = "release-test"
# Ticks `gate_film_skip` may drop: a frame step of 4 plus an overrun.
MAX_GATE_FILM_SKIP = 8
# `LEGAIA_CAST_SEQ_EXE` scores another build (a before / after pair) without
# rebuilding over the one in the tree.
# The action states a recording begins on: a cast's 0x28, or the item / heal
# flow's 0x3C (`--spirit` sets the Spirit band's 0x46).
CAST_BEGIN = (0x28, 0x3C)
# The longest walk from a state to its cast begin that a spell film seats the
# state's effect pool across.
POOL_SEAT_VSYNCS = 8
# `--page` runs on `legaia-page-film`, the same program able to lend its frames to the page.
EXE = Path(os.environ.get("LEGAIA_CAST_SEQ_EXE") or REPO / "target" / PROFILE /
           ("legaia-page-film" if "--page" in sys.argv else "legaia-engine"))
# The caller's own environment that names files and steers nothing.
DRIVER_ENV = {"LEGAIA_DISC_BIN", "LEGAIA_CAST_SEQ_EXE", "LEGAIA_FILM_LIBRARY", "LEGAIA_DIAG_PAGE_FILM_INSPECT",
              "LEGAIA_DIAG_PAGE_FILM_GL", "LEGAIA_DIAG_PAGE_FILM_TICKS"}
# What every engine child of a film runs with: no pipeline warm-up. It builds every
# look the engine has, and a film draws a dozen of them, each built on first use.
CHILD_ENV = {"LEGAIA_DIAG_PIPELINE_THREADS": "0"}
# What a child refused a window or a GPU device prints (`window_child::NO_WINDOW`).
NO_WINDOW = "could not open the game window"
PROBE = "scripts/pcsx-redux/autorun_cast_sequence.lua"
# Draws in one frame that mark a melee hit (`retail_hit_words`).
HIT_FRAME_DRAWS = 20
# Env the retail-compare child carries that would steer the fight somewhere
# else than the injected cast: its own capture gate, pad drive and replay.
DROP_ENV = {
    "LEGAIA_BATTLE_DRIVE", "LEGAIA_CAPTURE_GATE", "LEGAIA_CAPTURE_DISPLAY_LAG",
    "LEGAIA_BATTLE_INFLIGHT", "LEGAIA_BATTLE_MONSTER_CAST", "LEGAIA_DIAG_CAPTURE_TICK",
    "LEGAIA_BATTLE_CAM_ALIGN", "LEGAIA_BATTLE_FRAME_STEP", "LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM",
    "LEGAIA_SEAT_HUD_GLIDES",
    # The core a still's state was harvested on; a film's recording names its own.
    "LEGAIA_SEAT_RECOMPILER",
    # One capture instant's cycler state: seated for a whole run it holds the
    # arena's palette still (the Cort fight's flesh). The scroller rects stay,
    # held only until the cast's first action pass
    # (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`).
    "LEGAIA_SEAT_CLUT_FX",
    # A strike capture's re-seat of its own round: left in, the cast's action
    # seed recentres a fight the re-seat stood elsewhere (a caster recorded on
    # (-978, 339) cast from (1977, 2207)).
    "LEGAIA_BATTLE_RESEAT", "LEGAIA_BATTLE_GROUND_SNAP", "LEGAIA_BATTLE_APPROACH_YAW",
    "LEGAIA_BATTLE_DISPLAYED_SEAT", "LEGAIA_SEAT_DISPLAYED_CLIPS",
    # The bystanders a make-way step moved inside the display lag: the
    # displayed frame's ground, which a film running on from the RAM's does not
    # stand on.
    "LEGAIA_BATTLE_DISPLAYED_BYSTANDERS",
    # The latch the displayed frame's tint pass read, down where the frame
    # predates its raise: one frame's, not the run's.
    "LEGAIA_DIAG_DISPLAYED_LATCH_DOWN",
    # The still's pin to the default step, for a replay whose gate counts
    # passes from a prompt the capture's history did not run on: a film plays
    # the whole cast from there, and retail's ring ran the party's step
    # (`chitei2_cort_pre_mystic_circle` opens on `3`, the pin held `2`).
    "LEGAIA_BATTLE_PARTY_STEP",
    # The bystanders' target bytes: the capture's, for its own round. An
    # injected cast acts from another seat than the capture's, whose target
    # the seat would overwrite.
    "LEGAIA_BATTLE_SEAT_TARGETS",
}

# What a `--physical` recording keeps of those: it plays the state's own round,
# so its drive and the re-seat that stands that round on the capture's ground.
PHYSICAL_KEEP_ENV = {
    "LEGAIA_BATTLE_DRIVE", "LEGAIA_BATTLE_RESEAT", "LEGAIA_BATTLE_GROUND_SNAP",
    "LEGAIA_BATTLE_APPROACH_YAW", "LEGAIA_BATTLE_DISPLAYED_SEAT", "LEGAIA_BATTLE_SEAT_TARGETS",
}


def main_checkout() -> Path:
    try:
        common = subprocess.run(
            ["git", "-C", str(REPO), "rev-parse", "--git-common-dir"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
        return (REPO / common).resolve().parent
    except (subprocess.CalledProcessError, FileNotFoundError):
        return REPO


def num(s: str) -> int:
    return int(s, 0)


def read_kv(path: Path) -> dict:
    out = {}
    if path.exists():
        for line in path.read_text().splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                out[k.strip()] = v.strip()
    return out


def engine_ground(retail: str) -> str:
    """Re-key the recorded ground list from retail pool slots to engine slots.

    The probe writes one `x:z:facing` (or `-`) per retail pool slot: the party at
    0..2, the monsters at 3 + m whatever the party size. The engine packs the
    monsters behind the party, so monster m is engine slot party_count + m
    (the re-key `RetailBattle::engine_ground` does for the corpus seeds).
    """
    if not retail:
        return ""
    toks = retail.split(",")
    party = [t for t in toks[:3] if t not in ("", "-")]
    monsters = toks[3:]
    return ",".join(party + monsters)


def retail_cast_hp(out: Path, done: dict) -> dict[int, int]:
    """Each seat's HP on retail's cast begin, keyed by engine slot, for
    `LEGAIA_BATTLE_BARS`. The child's bars are the state's HUD at its own
    instant, but a `--monster-pick` recording plays the party's turns to the
    monster's pick first, so the caster and its victims stand at other HP when
    the cast begins. The capture-class wrappers read the attacker's HP into
    the roll (`hp >> 8` at `0x801DD728`), so Bloody Horns' `595` read `605` on
    the state's bars. A harness seat, like the ground. Party seats re-key as
    `engine_ground` does. A seat the recording holds at `0` is returned as `0`:
    the party's turns killed a monster before the pick
    (`battle_garmel_zenoir_strike`'s harvest rounds left seat 3 dead where the
    state stands it at `279`), which the caller seats dead and faded, or the
    monsters felled a member, who then lies out of the cast's own dim."""
    cast = int(done.get("cast", "-1"))
    if cast < 0:
        return {}
    row = None
    try:
        with open(out / "retail" / "meta.csv") as f:
            for r in csv.DictReader(f):
                if int(r["vsync"]) > cast:
                    break
                row = r
    except (OSError, KeyError, ValueError):
        return {}
    if row is None:
        return {}
    toks = done.get("ground", "").split(",")
    party = [s for s in range(3) if s < len(toks) and toks[s] not in ("", "-")]
    slots = {s: e for e, s in enumerate(party)}
    for m in range(5):
        slots[3 + m] = len(party) + m
    hp = {}
    for seat, slot in slots.items():
        v = row.get(f"hp{seat}")
        if v and v.lstrip("-").isdigit():
            hp[slot] = int(v)
    return hp


def party_mp_seat(ram: bytes, done: dict) -> str:
    """`slot:live:shown` for each member but the caster: MP `+0x150` and the readout
    word `+0x174` at the cast begin. The recorder tops the first up and leaves the
    second, so the HUD keeps the state's figure and the field after the fight shows
    the topped-up one. The caster's own is the inject's (`FILM_INJECT_MP`)."""
    party = [s for s, g in enumerate(done.get("ground", "").split(",")[:3]) if g not in ("", "-")]
    out = []
    for slot, m in enumerate(party):
        seat = ram_u32(ram, 0x801C9370 + 4 * m)
        if m != int(done.get("caster", "-1")) and RAM_BASE <= seat < RAM_TOP - 0x200:
            out.append(f"{slot}:{ram_u32(ram, seat + 0x150) & 0xFFFF}:{ram_u32(ram, seat + 0x174) & 0xFFFF}")
    return ",".join(out)


def seat_retail_from(a, out: Path) -> bool:
    """Point `<out>/retail` at the recording `--retail-from` names: a film set
    line that holds its recording rather than whichever one a films directory
    last captured. A symlink is re-pointed; a real capture directory is left
    alone and refused, never deleted."""
    src = Path(a.retail_from)
    if not src.is_absolute():
        src = REPO / src
    if int(read_kv(src / "done.txt").get("done", "-1")) < 0:
        print(f"[retail] --retail-from {src}: no finished recording there")
        return False
    rdir = out / "retail"
    if rdir.is_symlink():
        if rdir.resolve() == src.resolve():
            return True
        rdir.unlink()
    elif rdir.exists():
        print(f"[retail] {rdir} is a capture of its own; move it aside to use --retail-from")
        return False
    out.mkdir(parents=True, exist_ok=True)
    rdir.symlink_to(src.resolve())
    print(f"[retail] {rdir} -> {src}")
    return True


def run_retail(a, out: Path) -> bool:
    rdir = out / "retail"
    if a.retail_from:
        if a.recapture:
            print("[retail] --recapture ignored: --retail-from names the recording")
        if not seat_retail_from(a, out):
            return False
    done = read_kv(rdir / "done.txt")
    if done and not a.recapture and int(done.get("done", "-1")) >= 0:
        print(f"[retail] cached: {rdir} (cast at vsync {done['cast']}, {done['shots']} frames)")
        return True
    if rdir.exists():
        shutil.rmtree(rdir)
    rdir.mkdir(parents=True)
    disc = os.environ.get("LEGAIA_DISC_BIN")
    if not disc:
        print("[skip] LEGAIA_DISC_BIN unset: no retail capture")
        return False
    env = dict(os.environ)
    env.update({
        "LEGAIA_SPELL": str(a.spell or 0),
        "LEGAIA_CATEGORY": str(a.category),
        "LEGAIA_CASTER_SEAT": str(a.caster),
        "LEGAIA_TARGET_SEAT": str(a.target),
        "LEGAIA_SHOT_EVERY": str(a.every),
        "LEGAIA_TAIL": str(a.tail),
        # A private emulator profile and temp dir: the runner stages the disc
        # in a fresh directory with no sibling .ppf (the auto-apply trap).
        "LEGAIA_PCSX_PROFILE_DIR": str(out / ".pcsx-profile"),
        "TMPDIR": str(out / ".tmp"),
    })
    (out / ".tmp").mkdir(exist_ok=True)
    if a.learned:
        env["LEGAIA_LEARN_LEVEL"] = str(a.learned)
    if a.monster_hp:
        env["LEGAIA_MONSTER_HP"] = str(a.monster_hp)
    if a.party_hp:
        env["LEGAIA_PARTY_HP"] = str(a.party_hp)
    if a.level_up:
        env["LEGAIA_XP_TO_LEVEL"] = a.level_up
    if a.formation:
        env["LEGAIA_FORCE_ROW"] = a.formation
    if a.party_spd:
        env["LEGAIA_PARTY_SPD"] = str(a.party_spd)
    if a.monster_pick:
        env["LEGAIA_MONSTER_PICK"] = "1"
    if a.monster_pick or a.actions > 1 and not a.physical:
        # A pick played rounds on from the state: keep its RAM at the cast
        # begin, which the engine half reads clocks off the state cannot give
        # ([`recording_cast_backdrop_yaw`]). The turns behind a cast are read there too.
        env.setdefault("LEGAIA_RAM_AT", "0")
    if a.monster_pick and a.cast_queue:
        env["LEGAIA_CAST_QUEUE"] = a.cast_queue
    if a.physical:
        env["LEGAIA_PHYSICAL"] = "1"
        # A Miracle Art plays its whole queue inside the strike loop 0x1E,
        # past the probe's default bound for a parked cast.
        env.setdefault("LEGAIA_PARK", "2400")
    if a.run_away:
        env["LEGAIA_RUN_AWAY"] = "1"
    # The probe's own cap of 1500 pictures ends inside a Ra-Seru's cast.
    env.setdefault("LEGAIA_MAX_SHOTS", "4000")
    if a.battle_end:
        env.setdefault("LEGAIA_PRESS_UNTIL", "4000")
        env["LEGAIA_END_FILM"] = str(a.battle_end)
        if a.end_presses:
            env["LEGAIA_END_PRESSES"] = a.end_presses
    if a.save_inject:
        env["LEGAIA_SAVE_INJECT"] = "1"
    if a.retail_parts:
        env["LEGAIA_CAST_PARTS"] = "1"
    if a.prim_calls:
        env["LEGAIA_PRIM_CALLS"] = "1"
    if a.sfx_callers:
        env["LEGAIA_SFX_CALLERS"] = "1"
    if a.voice_log:
        env["LEGAIA_VOICE_LOG"] = "1"
    if a.rand_callers:
        env["LEGAIA_RAND_CALLERS"] = "1"
    if a.fx_spawns:
        env["LEGAIA_FX_SPAWNS"] = "1"
    if a.pose_objects:
        env["LEGAIA_POSE_OBJECTS"] = "1"
    if a.body_decode:
        env["LEGAIA_BODY_DECODE"] = "1"
    if a.watch:
        env["LEGAIA_WATCH_W"] = a.watch
    if a.range_trace:
        env["LEGAIA_RANGE_TRACE"] = "1"
    if a.hit_trace:
        env["LEGAIA_HIT_TRACE"] = "1"
    if a.wrapper_trace:
        env["LEGAIA_WRAPPER_TRACE"] = "1"
    if a.ghost_trace:
        env["LEGAIA_GHOST_TRACE"] = "1"
    if a.gte_at:
        env["LEGAIA_GTE_AT"] = a.gte_at
    if a.ribbon_trace:
        env["LEGAIA_RIBBON_TRACE"] = "1"
    if a.popup_trace:
        env["LEGAIA_POPUP_TRACE"] = "1"
    if a.calc_clock:
        env["LEGAIA_CALC_CLOCK"] = "1"
    if a.cd_trace:
        env["LEGAIA_CD_TRACE"] = "1"
    if a.gpu_cost:
        env["LEGAIA_GPU_COST"] = "1"
    cmd = ["timeout", "--kill-after=10", str(a.retail_timeout), "bash",
           "scripts/pcsx-redux/run_probe.sh", "--lua", PROBE, "--scenario", a.state,
           "--iso", disc, "--out-dir", str(rdir), "--frames", str(a.frames)]
    if not a.window:
        cmd.append("--headless")
    # A forced formation row and the monster-pick rewrite need the breakpoint
    # core; everything else runs on the recompiler (vsync hooks only).
    # An end film runs on the breakpoint core too: the recompiler runs some
    # of the battle-end states vsyncs longer.
    if not (a.battle_end or a.formation or a.monster_pick or a.sfx_callers or a.voice_log or a.rand_callers or a.fx_spawns or a.watch or a.prim_calls or a.pose_objects or a.body_decode
            or a.range_trace or a.hit_trace or a.wrapper_trace or a.ghost_trace or a.gte_at or a.ribbon_trace or a.popup_trace or a.calc_clock or a.cd_trace):
        cmd.insert(5, "--fast")
    print(f"[retail] capturing {a.state} {'strike' if a.physical else {1: 'item', 4: 'Spirit', 5: 'run'}.get(a.category, 'spell') + f' 0x{a.spell:02X}'} (an emulator run, minutes)")
    with open(rdir / "stdout.txt", "w") as log:
        rc = subprocess.run(cmd, cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT).returncode
    done = read_kv(rdir / "done.txt")
    if int(done.get("cast", "-1")) < 0:
        print(f"[retail] FAILED (exit {rc}): no cast begin in {rdir}/pcsx.log")
        return False
    if int(done.get("done", "-1")) < 0:
        st = int(done.get("parked", "-1"))
        where = f"parked on action state 0x{st:02X}" if st >= 0 else "capture cap hit"
        print(f"[retail] FAILED: the cast never reached its Done band ({where}); "
              "the caster may have no clip or record for this action")
        return False
    print(f"[retail] cast begin at vsync {done['cast']}, done band at {done['done']}, {done['shots']} frames")
    return True


def rc_stream(report: Path, label: str) -> str | None:
    """The battle stream retail-compare's seed used for `label` (its report's
    `stream` detail), or None."""
    try:
        states = json.loads(report.read_text())["states"]
    except (OSError, ValueError, KeyError):
        return None
    for s in states:
        if s.get("label") == label:
            return s.get("detail", {}).get("stream")
    return None


def child_cmd(a, out: Path) -> Path | None:
    """The retail-compare image child's command for the state."""
    kept = out / "rc" / "engine" / f"{a.state}.cmd.sh"
    # The battle stream the seed was searched under: a kept command seeded
    # under another pin (or none) names another stream, so it is re-seeded.
    pin_file = out / "rc" / "pin-seed.txt"
    pin = a.pin_seed or ""
    pinned_as = pin_file.read_text().strip() if pin_file.exists() else ""
    if kept.exists() and not a.reseed and pinned_as == pin:
        return kept
    library = REPO / "saves" / "library"
    if not library.is_dir():
        library = main_checkout() / "saves" / "library"
    # A state outside the shared library (a fresh capture, its scenario row
    # naming it by `backup_fingerprint` and `pcsx_redux_sstate`).
    if os.environ.get("LEGAIA_FILM_LIBRARY"):
        library = Path(os.environ["LEGAIA_FILM_LIBRARY"])
    extracted = REPO / "extracted"
    if not (extracted / "PROT.DAT").exists():
        extracted = main_checkout() / "extracted"
    # The scroller rects the child lands on its first pass, which rolls them:
    # taken back to the table the GPU drew from the state, one frame, not to
    # its displayed frame, two (`retail_scroll_rects_lagged`).
    # The rects the state's fight scrolled with parts since retired, which the
    # replay's fresh fight never runs (`retail_retired_scroll_rects`).
    # A `--physical` film lands them on its gate frame instead, which shows
    # the state's own instant: not taken back at all.
    # The still's picture is not read: the command is whole once its child has
    # named the tick it would take it on (`LEGAIA_DIAG_RC_SEED_ONLY`).
    env = dict(os.environ, **CHILD_ENV, LEGAIA_RC_CHILD_LOG="1", LEGAIA_DIAG_RC_SEED_ONLY="1", RUST_LOG="error",
               LEGAIA_RC_SCROLL_LAG="0" if a.physical or pre_cast_lead(out) else "1", LEGAIA_RC_RETIRED_SCROLLS="1")
    if pin:
        # The film's own stream, tried ahead of the search list
        # (`LEGAIA_RC_PIN_SEED`, retail-compare's pin): the first stream that
        # reaches the phase moves with any change to the draws before it.
        env["LEGAIA_RC_PIN_SEED"] = pin
    cmd = [str(EXE), "retail-compare", "--out", str(out / "rc"), "--library", str(library),
           "--extracted-root", str(extracted), "--manifest", str(REPO / "scripts" / "scenarios.toml"),
           "--images", "--filter", f"={a.state}"]
    print(f"[engine] seeding {a.state} through retail-compare")
    subprocess.run(cmd, cwd=REPO, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    (out / "rc").mkdir(parents=True, exist_ok=True)
    pin_file.write_text(pin + "\n")
    if pin:
        stream = rc_stream(out / "rc" / "report.json", a.state)
        if stream is not None and int(stream, 16) != int(pin, 16):
            print(f"[engine] pinned stream {pin} no longer reaches the phase; "
                  f"the search dealt {stream}")
    if not kept.exists():
        print(f"[engine] FAILED: retail-compare kept no child command for {a.state} "
              f"(see {out / 'rc' / 'report.md'})")
        return None
    # A child the driver refused a device wrote no note, and its command lacks what the note
    # adds: the film would run on part of its seat.
    log = kept.with_name(f"{a.state}.stderr.log")
    if log.exists() and NO_WINDOW in log.read_text(errors="replace"):
        print(f"[engine] FAILED: the seed's child got no window or GPU device; see {log}")
        kept.unlink()
        return None
    return kept


def state_camera_pose(out: Path) -> str | None:
    """The state's own live camera, as the retail-compare seed read it from
    the save's RAM (`rc/report.json`'s camera detail): pitch, yaw, eye and
    focus. A `--physical` film's gate tick is the state's instant, so this is
    the pose the engine stands on there. The recording's first row is not:
    the probe writes it after the first vsync has run, which on a capture-band
    state can be the pass that builds a module's shot (Lip Kid's Kiss of Death:
    the state holds TR z `4729` ahead of arm 0, the first row `3943` one step
    into arm 0's twelve-frame shot), and seated on the gate the engine built
    that shot again from the later pose, on a smaller increment and a pass
    longer."""
    try:
        with open(out / "rc" / "report.json") as f:
            states = json.load(f)["states"]
    except (OSError, ValueError, KeyError):
        return None
    detail = next((s.get("detail", {}).get("camera", "") for s in states), "")
    m = re.match(
        r"retail pitch/yaw/H=(-?\d+)/(-?\d+)/\d+ eye=\[(-?\d+), (-?\d+), (-?\d+)\] "
        r"focus=\[(-?\d+), (-?\d+)\]", detail)
    if not m:
        return None
    pitch, yaw, ex, ey, ez, fx, fz = (int(v) for v in m.groups())
    pitch = pitch - 4096 if pitch >= 2048 else pitch
    return ",".join(str(v) for v in (pitch, yaw, ex, ey, ez, fx, 0, fz))


def on_cast_begin(out: Path):
    """The test a recording's CSV row passes on its cast's begin or a later one:
    a [`CAST_BEGIN`] state no earlier than `done.txt`'s `cast` vsync. A
    recording that plays a round first holds other casts' begins ahead of the
    filmed one (`garmel_approach_m064_hit_m064`: a monster's `0x28` at `237`, the
    member's at `1209`)."""
    try:
        cast = int(read_kv(out / "retail" / "done.txt").get("cast", "-1") or -1)
    except ValueError:
        cast = -1
    return lambda r: int(r["st7"]) in CAST_BEGIN and int(r["vsync"]) >= cast


def retail_opening_pose(out: Path, first_row: bool = False) -> str | None:
    """The camera pose on retail's cast begin (`0x28`, or a heal's `0x3C`), as
    `LEGAIA_DIAG_CAST_SEQ_SEAT_POSE`: `cam.csv`'s pitch, yaw and eye with
    `body.csv`'s focus. A harness seat: the child drops the capture's drive and
    runs no earlier actor, so its camera would open elsewhere and the band's
    opening passes would score that, not the framing law. A `--physical` film
    (`first_row`) opens on the state's own instant, mid-glide wherever the
    state sat, so it takes the recording's first row; the child seats it on
    the gate's tick."""
    if first_row and (pose := state_camera_pose(out)):
        return pose
    keep = (lambda r: True) if first_row else on_cast_begin(out)
    if CAST_BEGIN == (0x64, 0x68) and int(read_kv(out / "retail" / "done.txt").get("caster", "0")) < 3:
        # A party run's tween is the action seed's own: the pass ahead of it.
        rows = list(csv.DictReader(open(out / "retail" / "cam.csv")))
        begin = next((i for i, r in enumerate(rows) if keep(r)), 0)
        before = rows[max(begin - 1, 0)]["vsync"]
        keep = lambda r: r["vsync"] == before
    try:
        with open(out / "retail" / "cam.csv") as f:
            cam = next((r for r in csv.DictReader(f) if keep(r)), None)
        with open(out / "retail" / "body.csv") as f:
            body = next((r for r in csv.DictReader(f) if keep(r)), None)
    except OSError:
        return None
    if cam is None or body is None:
        return None
    pitch = int(cam["pitch"])
    pitch = pitch - 4096 if pitch >= 2048 else pitch
    return ",".join(str(v) for v in (
        pitch, cam["yaw"], cam["trx"], cam["try"], cam["trz"], body["fx"], 0, body["fz"]))


def retail_ghost_pose(out: Path) -> str | None:
    """The camera the near-camera ghost pass `FUN_8004DC68` tested on the cast
    begin, for `LEGAIA_DIAG_FILM_GHOST_POSE`: the pose the walker left on the
    pass before (the closing command shot's), the pass sitting ahead of the
    walker in the node list, with its focus moved by the action seed's recentre
    `FUN_801EFE44`, which shifts every body and the focus pair together earlier
    in the same pass. The shift is read off the seat that acted last: its pair on
    the row before against the begin's `ground`. `None` when the recording opens
    on the begin. A harness seat."""
    try:
        with open(out / "retail" / "cam.csv") as f:
            cam = list(csv.DictReader(f))
        with open(out / "retail" / "body.csv") as f:
            body = {r["vsync"]: r for r in csv.DictReader(f)}
    except OSError:
        return None
    begins = on_cast_begin(out)
    n = next((i for i, r in enumerate(cam) if begins(r)), 0)
    if n == 0 or (b := body.get(cam[n - 1]["vsync"])) is None:
        return None
    ground = read_kv(out / "retail" / "done.txt").get("ground", "").split(",")
    seat = int(b["acting"])
    now = ground[seat].split(":") if seat < len(ground) else []
    if len(now) < 2:
        return None
    fx = int(b["fx"]) + int(now[0]) - int(b["lx"])
    fz = int(b["fz"]) + int(now[1]) - int(b["lz"])
    c = cam[n - 1]
    pitch = int(c["pitch"])
    pitch = pitch - 4096 if pitch >= 2048 else pitch
    return ",".join(str(v) for v in (pitch, c["yaw"], c["trx"], c["try"], c["trz"], fx, 0, fz))


def state_file(out: Path) -> str | None:
    """The PCSX-Redux state a film's recording played on from, or `None`
    when the manifest names none this tree can read."""
    sstate = read_kv(out / "retail" / "manifest.txt").get("sstate", "")
    if not sstate:
        return None
    if not Path(sstate).exists():
        sstate = str(REPO / "saves" / "library" / "pcsx-redux" / Path(sstate).name)
    return sstate if Path(sstate).exists() else None


def recording_voice_opening(out: Path) -> str | None:
    """`<vsyncs>,<cursor>,<ring>` for `LEGAIA_DIAG_CAST_SEQ_VOICES`: how far past
    its state a `--voice-log` recording's first frame stands, and the one-shot
    voice cursor and the battle ring's cursor there. `None` for a recording without the log."""
    seq, meta = out / "retail" / "seq.csv", out / "retail" / "meta.csv"
    if not seq.is_file() or not meta.is_file():
        return None
    with open(meta) as f:
        first = next((int(r["vsync"]) for r in csv.DictReader(f) if r["shot"] != ""), None)
    if first is None:
        return None
    cursor = ""
    with open(seq) as f:
        for r in csv.DictReader(f):
            if int(r["vsync"]) > first:
                break
            cursor = f"{r['cursor']},{r['ring']}"
    return f"{first},{cursor}"


# The right halves of the three party texture pages `(x, y, w, h)`: a character's
# atlas covers the left half, so they keep the field the battle intro captured
# to `(320, 256)` (`FUN_801CE8CC`).
CAPTURE_RESIDUE_RECTS = [(x, 256, 32, 228) for x in (352, 416, 480)]


def state_capture_residue(out: Path) -> Path | None:
    """[`CAPTURE_RESIDUE_RECTS`] off the recording's own state, written as a
    `LEGAIA_SEAT_VRAM_RESIDUE` file (`x, y, w, h` then the texels, `u16` LE),
    or `None` when the state cannot be read."""
    if (sstate := state_file(out)) is None:
        return None
    sys.path.insert(0, str(REPO / "scripts" / "pcsx-redux"))
    import sstate_vram
    raw = Path(sstate).read_bytes()
    if raw[:2] == b"\x1f\x8b":
        raw = sstate_vram.gzip.decompress(raw)
    at = sstate_vram.find(raw, 0, len(raw), 0)
    if at is None:
        return None
    blob = bytearray()
    for x, y, w, h in CAPTURE_RESIDUE_RECTS:
        blob += struct.pack("<4H", x, y, w, h)
        for row in range(y, y + h):
            o = at + 2 * (row * 1024 + x)
            blob += raw[o:o + 2 * w]
    path = out / "vram_residue.bin"
    path.write_bytes(blob)
    return path


@functools.lru_cache(maxsize=4)
def state_ram(sstate: str) -> bytes | None:
    """A PCSX-Redux state's main RAM `0x80000000..0x80200000`, or `None` when
    the state cannot be read."""
    exe = REPO / "target" / PROFILE / "pcsxr-state"
    if not exe.exists() or not sstate:
        return None
    if not Path(sstate).exists():
        # A recording made from another worktree names that worktree's
        # library; the states are fingerprint-named, so look up the same file.
        sstate = str(REPO / "saves" / "library" / "pcsx-redux" / Path(sstate).name)
        if not Path(sstate).exists():
            return None
    # One file a process: two batches in one tree read states at once.
    tmp = REPO / "target" / f"cast-sequence-state-ram-{os.getpid()}.bin"
    r = subprocess.run([str(exe), "extract", sstate, "--start", hex(RAM_BASE), "--end", hex(RAM_TOP),
                        "--out", str(tmp)], capture_output=True)
    if r.returncode != 0 or not tmp.exists():
        return None
    ram = tmp.read_bytes()
    tmp.unlink()
    return ram


RAM_BASE, RAM_TOP = 0x80000000, 0x80200000


def ram_u32(ram: bytes, va: int) -> int:
    o = va - RAM_BASE
    return int.from_bytes(ram[o:o + 4], "little") if 0 <= o <= len(ram) - 4 else 0


def state_popup_ring(out: Path, drawn: list[int] | None = None) -> str | None:
    """The state's live damage numerals as `LEGAIA_FILM_POPUPS`
    (`slot:value:timer[:x:y:z]`, oldest first): the ring `ctx[+0x83C]` / `+0x318` /
    `+0x85C` from its write cursor `+0x262`, which is the draw's own order
    (`0x801DF700..0x801DF740`). Slots are the engine's, the monsters packed
    behind the party. Empty for a state with none live, which retires the
    replay's.

    `drawn`, the values the newest pass drew (`popup_law_values`), adds the
    entries that pass retired: the draw that steps a timer past `0x240` zeroes
    the value and still shows the numeral, newest slot first. The trio is the
    struck body's where the state's pass has yet to store the next one over it
    (`pending_target_pair`): the readout `FUN_801DF6B8` ran ahead of that."""
    pending = pending_target_pair(out)
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if not ram:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x900:
        return None
    o = ctx - RAM_BASE
    party = max(1, ram[o])
    order = [(ram[o + 0x262] + i) & 7 for i in range(8)]
    values = {slot: ram_u32(ram, ctx + 0x83C + 4 * slot) for slot in order}
    left = [v for v in drawn or [] if v not in values.values()]
    for slot in reversed(order):
        if left and values[slot] == 0 and ram_u32(ram, ctx + 0x85C + 4 * slot) > 0x240:
            values[slot] = left.pop()
    entries = []
    for slot in order:
        value = values[slot]
        if value == 0:
            continue
        value -= (value >> 31) << 32
        seat = ram[o + 0x318 + 2 * slot]
        seat = seat if seat < 3 else party + seat - 3
        actor = ram_u32(ram, 0x801C9370 + 4 * ram[o + 0x318 + 2 * slot]) - RAM_BASE
        trio = ram_trio(ram, actor) if 0 <= actor < len(ram) - 0x200 else (0, 0, 0)
        anchor = ":%d:%d:%d" % trio if (trio[0], trio[2]) == pending else ""
        entries.append(f"{seat}:{value}:{ram_u32(ram, ctx + 0x85C + 4 * slot)}{anchor}")
    return ",".join(entries)


def ram_trio(ram: bytes, actor: int) -> tuple[int, int, int]:
    """An actor's display trio `+0x3C..+0x40`."""
    return tuple(int.from_bytes(ram[actor + k:actor + k + 2], "little", signed=True) for k in (0x3C, 0x3E, 0x40))


def pending_target_pair(out: Path) -> tuple[int, int] | None:
    """The target's display pair at the state where the pass the state was
    saved in has still to store it: the recording moves it before the next
    pass opens on its `rand()`. That pass's numerals already stand on it."""
    try:
        with open(out / "retail" / "meta.csv") as f:
            rand = {int(r["vsync"]): r["rand"] for r in csv.DictReader(f)}
        with open(out / "retail" / "body.csv") as f:
            rows = [(int(r["vsync"]), (int(r["tbx"]), int(r["tbz"]))) for r in csv.DictReader(f)]
        opened = rand[rows[0][0]]
    except (OSError, KeyError, ValueError, IndexError):
        return None
    for vsync, pair in rows:
        if rand.get(vsync) != opened:
            return None
        if pair != rows[0][1]:
            return rows[0][1]
    return None


def popup_law_values(law: str) -> list[int]:
    """The values of a `LEGAIA_SEAT_POPUP_LAW` seat (`x:y:z:value:age:step,...`),
    oldest numeral first: what the state's newest pass drew."""
    rows = [e.split(":") for e in law.split(",") if e.count(":") == 5]
    return [int(r[3]) for r in sorted(rows, key=lambda r: -int(r[4]))]


def state_guard_seats(sstate: str) -> str | None:
    """The party seats a PCSX-Redux state holds in the Spirit stance
    (`+0x1DE == 4` on actor `(&DAT_801C9370)[seat]`), as a comma list, for a
    recording older than the probe's `guard=` field. `None` when the state
    cannot be read."""
    ram = state_ram(sstate)
    if ram is None:
        return None
    seats = []
    for s in range(3):
        a = ram_u32(ram, 0x801C9370 + 4 * s)
        if not RAM_BASE <= a < RAM_TOP - 0x200:
            continue
        o = a - RAM_BASE
        max_hp = int.from_bytes(ram[o + 0x14E:o + 0x150], "little")
        if max_hp > 0 and ram[o + 0x1DE] == 4:
            seats.append(str(s))
    return ",".join(seats)


def recording_xa_left(out: Path) -> int | None:
    """The vsyncs a voice line's polls still run from the recording's first row,
    when the recording opens inside them (`LEGAIA_SEAT_XA_LEFT`), else `None`.

    The stop watch `FUN_8003D764` keeps its place in the state's RAM: the arm it
    is in at `gp+0x928` (`7` and `8` poll, `1` to `6` send the seek and the
    read's commands), the head's last sector at `gp+0x970`
    (`sw v0,0x970(gp)` at `0x8003D9DC`) and the clip's end sector at `gp+0x974`.
    The sectors between them say when the `Pause` can go out: from their own
    time on, up to the drive's wait for a read's second sector later, which a
    state saved at the head's first sector still has ahead of it. Inside that
    window the recording's frames say which one the polls end in: the first
    whose entry falls under the clamp opens unloaded, and in a fight whose
    unloaded frames clamp too, the last that outran its step was the last
    loaded. A harness seat."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            rows = list(csv.DictReader(f))
    except OSError:
        return None
    ram = state_ram(state_file(out) or "")
    if ram is None or len(rows) < 2:
        return None
    gp = 0x8007B318
    arm, head, end = (ram_u32(ram, gp + k) for k in (0x928, 0x970, 0x974))
    if not 1 <= arm <= 8 or not 0 <= end - head < 20_000:
        return None
    # `frame_clock::ARTS_SHOUT_SECTOR_MILLI_HBLANKS` a sector and
    # `ARTS_SHOUT_SECTOR_TAIL_HBLANKS` at a read's start.
    first = (end - head) * 106.592 / 263
    last = first + 3589 / 263 + (3.24 if arm < 7 else 0)
    starts = [i for i, r in enumerate(rows) if i == 0 or r["frame"] != rows[i - 1]["frame"]]
    zero, left = int(rows[0]["vsync"]), None
    for i, j in zip(starts, starts[1:]):
        at, over = int(rows[i]["vsync"]) - zero, int(rows[j]["vsync"]) - zero
        if at > last:
            break
        cost = rows[j].get("cost", "")
        if at >= first - 1 and cost.isdigit() and int(cost) < 0x2BC:
            return at
        if over - at > int(rows[max(0, i - 1)]["step"]):
            left = over
    return left if left is not None and left >= first - 1 else None


def injected_voice_head(out: Path, seat: int) -> int | None:
    """The voice file the drive stands on as an injected item or Spirit turn
    cues its voice (`LEGAIA_SEAT_VOICE_HEAD`), or `None` where the state does not say.

    The recorder swaps the member's action in at state `0x0A`. The seek-ahead
    selector `FUN_8004DA00` has already sought for the action the state held:
    an Attack's or a Spirit's file is the member's own bank `(char - 1) * 2`
    (`0x8004DAFC`). A harness seat: a turn chosen in the menu parks the drive
    for the action it is."""
    ram = state_ram(state_file(out) or "")
    if ram is None or not 0 <= seat < 3:
        return None
    actor = ram_u32(ram, 0x801C9370 + 4 * seat) - RAM_BASE
    char = ram[0x8007BD10 - RAM_BASE + seat]
    if not 0 <= actor < len(ram) - 0x200 or ram[actor + 0x1DE] not in (3, 4) or not 1 <= char <= 3:
        return None
    return (char - 1) * 2


def state_cost_ring(out: Path) -> str | None:
    """The recording state's frame-cost ring (`0x80084098`, sixteen entries,
    cursor `0x8007B758`) as `e0,..,e15;cursor`, for a film no gate seeds a ring
    on: the lead-in's table entries are not what retail's frames cost before
    the cast (`LEGAIA_FILM_COST_RING`, the engine's
    `World::reprice_opening_pass_on_census`). `None` where the state cannot be
    read, or its step is forced or not measured (`0x8007B8F0`, mode
    `0x8007B7E6`). A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    if ram_u32(ram, 0x8007B8F0) != 0:
        return None
    mode = int.from_bytes(ram[0x7B7E6:0x7B7E8], "little", signed=True)
    if mode != 0x10:
        return None
    entries = []
    for i in range(16):
        v = int.from_bytes(ram[0x84098 + 2 * i:0x84098 + 2 * i + 2], "little", signed=True)
        entries.append(str(max(v, 0)))
    cursor = ram_u32(ram, 0x8007B758) & 0xF
    return ",".join(entries) + f";{cursor}"


def recording_cost_ring(out: Path) -> str | None:
    """The frame-cost ring as the cast began, off the recording's own `cost`
    column: the entries of the sixteen frames up to the one the cast's first
    pass ran in. The state's ring ([`state_cost_ring`]) is the one it was saved
    on, which a cast recorded after an approach or a round played on stands
    well past: `garmel_approach_m064_hit_m064`'s cast begins `1209` vsyncs
    later, on step `3` where the state stands on `2`. `None` for a recording
    with fewer frames ahead of the cast. A harness seat."""
    cast = int(read_kv(out / "retail" / "done.txt").get("cast", "-1") or -1)
    frames: dict[int, int] = {}
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            for r in csv.DictReader(f):
                if int(r["vsync"]) <= cast:
                    # A frame's last row holds its entry: the counter bump and
                    # the ring's store sit apart on the first.
                    frames[int(r["frame"])] = max(int(r["cost"]), 0)
                elif int(r["frame"]) in frames:
                    frames[int(r["frame"])] = max(int(r["cost"]), 0)
    except (OSError, KeyError, ValueError):
        return None
    if len(frames) < 16 or max(frames) - sorted(frames)[-16] != 15:
        return None
    return ",".join(str(frames[f]) for f in sorted(frames)[-16:]) + ";0"


def ring_with_inflight_push(out: Path, seed: str) -> str | None:
    """The gate's cost ring (`LEGAIA_BATTLE_COST_RING`, the still's seat: the
    state's ring) with the push of the frame the state was saved inside.

    A save state stands inside a frame: its pass has run, its frame end has
    not, so the state's ring lacks that pass's push. The recording's first
    frame-counter bump past the state's (`gp+0x480`, `0x8007B798`) is that
    frame end, and its `cost` row the entry it pushed. The engine's gate tick
    is the same pass, but the seed lands after it and overwrote its push, so
    every entry of the film's ring aged out a pass later than retail's:
    Ironhead's step fell from `3` to `2` a pass after retail's, and its clip
    cursors ran `8` short from there. `None` where the state, the recording
    or the seed cannot be read, or the seed is not the state's ring. A harness
    seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    try:
        e, cur = seed.split(";")
        entries = [int(x) for x in e.split(",")]
        cursor = int(cur) & 0xF
    except ValueError:
        return None
    own = [max(int.from_bytes(ram[0x84098 + 2 * i:0x84098 + 2 * i + 2], "little", signed=True), 0)
           for i in range(16)]
    if len(entries) != 16 or entries != own or cursor != ram_u32(ram, 0x8007B758) & 0xF:
        return None
    frame = ram_u32(ram, 0x8007B798)
    try:
        rows = list(csv.DictReader((out / "retail" / "meta.csv").open()))
    except OSError:
        return None
    for r in rows:
        try:
            if int(r["frame"]) != frame:
                pushed = int(r["cost"])
                break
        except (KeyError, ValueError):
            return None
    else:
        return None
    entries[cursor] = pushed
    return ",".join(map(str, entries)) + f";{(cursor + 1) & 0xF}"


def ring_without_gate_pass(ring: str, left: str) -> str | None:
    """The state's cost ring (`LEGAIA_FILM_COST_RING`) with its cursor a push
    back, for a film whose save stands on a frame boundary.

    `left,step` with `left >= step` (`retail_first_pass_left`): the recording's
    camera holds its first row's pose a whole step, so that pose was computed
    behind the save and the save's frame had not run its pass. The engine's
    gate pass is then the frame before it, whose push the state's ring already
    holds as its newest entry, and the engine's own push of that pass
    (`World::reprice_opening_pass_on_census`) put it there a second time: every
    seeded entry aged out a pass early. `battle_garmel_zenoir_fire_claw_mid_cast`
    prices its gate pass `420` beside the ring's newest `422` and its next
    `457` beside the recording's first frame's `458`, and fell from step `3` to
    `2` a pass ahead of retail. With the cursor back the engine's push lands on
    the entry it repeats. `None` where either cannot be read or the save
    stands inside its frame. A harness seat."""
    try:
        e, cur = ring.split(";")
        l, st = (int(x) for x in left.split(","))
        cursor = int(cur) & 0xF
    except ValueError:
        return None
    if l < st:
        return None
    return f"{e};{(cursor - 1) & 0xF}"


def state_creature_restage(out: Path) -> bool:
    """Whether the recording's state holds a stage bump on the bare creature
    seat (`+0x1DC` bit 0 of actor `(&DAT_801C9370)[7]`): an earlier cast of the
    same battle staged the seat's idle with the bump after its node was taken
    off (PROT 0964's `0xFF` arm), and the next creature's first tick commits
    on it. The replay's fresh fight has played no such cast, so the engine is
    told (`LEGAIA_SEAT_CREATURE_RESTAGE`). A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return False
    a = ram_u32(ram, 0x801C9370 + 4 * 7)
    if not RAM_BASE <= a < RAM_TOP - 0x200:
        return False
    return ram[a - RAM_BASE + 0x1DC] & 1 != 0


def state_stage_cyclers(out: Path) -> str:
    """The mode-3 HSV cyclers the recording's state holds armed, as the
    `LEGAIA_SEAT_STAGE_CYCLERS` list
    `x:y:w:h:H:S:V:rH:rS:rV:gate:pc:wait:l88:l8a:c8c:c8e:lead[:texels]`: every
    part on the nine move-VM lists (`0x8007C34C`) whose tick is the part
    tick `FUN_80021DF4`, whose render mode `+0x5A` is `3` and whose gate
    `+0x9C` is up. The replay's fresh fight seats a stage's cyclers at the
    cycle's start (Doomsday's backdrop row 479 hue-walks from `0` where the
    state's stands at `176`), the one piece of their history it cannot
    rebuild. A harness seat (lane A)."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return ""
    try:
        lead = int(read_kv(out / "retail" / "done.txt").get("cast", "-1"))
    except ValueError:
        lead = -1
    # A recording that kept its RAM at the cast begin (`LEGAIA_RAM_AT=0`)
    # names the cyclers as retail's own passes left them there: the seat
    # lands them with no lead to run. Run on the replay's opening instead,
    # the lead goes on its passes, whose step is not retail's (Doomsday's
    # row 479 stood two step-3 passes on at the cast begin).
    at_cast = out / "retail" / f"ram_{lead:05d}.bin"
    if lead > 0 and at_cast.is_file() and at_cast.stat().st_size == RAM_TOP - RAM_BASE:
        ram, lead = at_cast.read_bytes(), 0

    def s16(va: int) -> int:
        v = int.from_bytes(ram[va - RAM_BASE:va - RAM_BASE + 2], "little")
        return v - 0x10000 if v >= 0x8000 else v

    seeds = []
    for k in range(9):
        n, guard = ram_u32(ram, 0x8007C34C + 4 * k), 0
        while RAM_BASE <= n < RAM_TOP - 0x100 and guard < 512:
            guard += 1
            if ram_u32(ram, n + 0xC) == 0x80021DF4 and s16(n + 0x5A) == 3 and s16(n + 0x9C) != 0:
                a0, a4 = ram_u32(ram, n + 0xA0), ram_u32(ram, n + 0xA4)
                rect = (a0 & 0xFFFF, a0 >> 16, a4 & 0xFFFF, a4 >> 16)
                vals = [s16(n + o) for o in (0x90, 0x92, 0x94, 0x96, 0x98, 0x9A, 0x9C)]
                # The part's VM position (PC, wait, the loops' saved PCs and
                # counters): the adds walk a triangle the program's own rate
                # stores keep, and seated without it the walk runs off it
                # (Doomsday's row 479 went black). Then the retail vsyncs to
                # the cast begin, which the engine runs the part on to, and
                # the capture a rect under 0x11 wide keeps inline at +0xAC.
                vals += [s16(n + o) for o in (0x70, 0x54, 0x88, 0x8A, 0x8C, 0x8E)]
                vals.append(lead)
                if rect[2] < 0x11:
                    vals += [int.from_bytes(ram[n - RAM_BASE + 0xAC + 2 * i:n - RAM_BASE + 0xAE + 2 * i], "little")
                             for i in range(rect[2] * rect[3])]
                seeds.append(":".join(str(v) for v in (*rect, *vals)))
            n = ram_u32(ram, n)
    return ",".join(seeds)


def state_live_cursor(ram: bytes, a: int, node: int) -> int:
    """The anim node's cursor as the last anim tick left it: the history ring's
    slot 0 (`+0x17A`, stamped beside the committed record `+0x234` at
    `0x80047E58..0x80048060`) while that slot holds the node's own record,
    else the node word `+0x68`. A state saved inside the draw tick holds a
    ghost's older ring cursor in the node word (the after-image walk swaps it
    in around each ghost draw, `0x8004950C`): `battle_cave01_theeder_thunderbolt_mid_cast`'s
    Theeder reads node `8` over ring `40, 32, 24`. A harness seat."""
    o = node - RAM_BASE
    word = int.from_bytes(ram[o + 0x68:o + 0x6A], "little")
    ao = a - RAM_BASE
    if ram_u32(ram, a + 0x234) == ram_u32(ram, node + 0x4C):
        return int.from_bytes(ram[ao + 0x17A:ao + 0x17C], "little")
    return word


def state_opening_cursor(out: Path) -> str | None:
    """`clip,cursor` of the acting body in the state's own RAM (`+0x1D9`, its
    anim node `+0x22C`'s cursor `+0x68`), for a `--physical` film's
    `LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`. The film's gate tick is the state's
    instant, while the capture's clip seeds stand each body on the displayed
    frame, two passes older: seated so, `battle_geremi_ogre_strike`'s Ogre
    walked two passes longer than retail's before its swing. A harness seat."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    try:
        with open(out / "retail" / "body.csv") as f:
            first = next(csv.DictReader(f), None)
    except OSError:
        return None
    ram = state_ram(manifest.get("sstate", ""))
    if first is None or ram is None:
        return None
    a = ram_u32(ram, 0x801C9370 + 4 * min(int(first["acting"]), 7))
    if not RAM_BASE <= a < RAM_TOP - 0x300:
        return None
    node = ram_u32(ram, a + 0x22C)
    if not RAM_BASE <= node < RAM_TOP - 0x80:
        return None
    # The body's walk cursors over its clip's effect script `+0x1F5` and cue
    # track `+0x1F6` ride along: the replay reached the gate on its own
    # clip cursor, and walked past the state's cursor its walks had fired
    # records the state's had not (`battle_bylon_gimard_v2_tail_fire_mid_cast`'s
    # Gimard stands on record `3` at cursor `40`, the replay's on `4`, and
    # its tail flame's first puff, effect `0xB` at keyframe `4`, spawned two
    # passes after retail's).
    o = a - RAM_BASE
    return f"{ram[o + 0x1D9]},{state_live_cursor(ram, a, node)},{ram[o + 0x1F5]},{ram[o + 0x1F6]}"


def state_body_cursors(out: Path) -> str | None:
    """Every other body's `slot:clip:cursor:rate:effect:cue` in the state's own RAM, on engine
    slots (the party packed ahead of the monsters), for a `--physical` film's
    `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS`. The capture's clip seeds are the
    displayed frame's and land on the still's capture frame, which a film never
    reaches, so its bodies idled on the replay's own phases:
    `battle_rugi_caruban_2_fire_breath_mid_cast`'s party opened the film on
    idle cursors `132`, `72`, `108` where the state holds `96`, `112`, `48`, and
    a close camera shows the near bodies' sway. The engine lands loops only. The
    rate `+0x21D` rides along: Scythe Wind's arm 2 slows the victim to `1` and
    arm 4 restores it, and a film opened on arm 4 idled Vahn on the replay's `4`.
    So do the walk cursors over the clip's effect script and cue track (`+0x1F5` /
    `+0x1F6`), as the acting body's do: seated back on its clip cursor alone,
    `battle_map03_scale_lizard_strike`'s second Lizard shed a puff (effect `6`) on the
    film's first pass that the state's had shed already, three `rand()` words retail
    never draws. A harness seat."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    try:
        with open(out / "retail" / "body.csv") as f:
            first = next(csv.DictReader(f), None)
    except OSError:
        return None
    ram = state_ram(manifest.get("sstate", ""))
    if first is None or ram is None:
        return None
    acting = int(first["acting"])
    bodies = {}
    for seat in range(8):
        a = ram_u32(ram, 0x801C9370 + 4 * seat)
        if not RAM_BASE <= a < RAM_TOP - 0x300:
            continue
        if seat < 3 and int.from_bytes(ram[a - RAM_BASE + 0x14E:a - RAM_BASE + 0x150], "little") == 0:
            continue
        node = ram_u32(ram, a + 0x22C)
        if not RAM_BASE <= node < RAM_TOP - 0x80:
            continue
        o = a - RAM_BASE
        bodies[seat] = (ram[o + 0x1D9], state_live_cursor(ram, a, node), ram[o + 0x21D], ram[o + 0x1F5], ram[o + 0x1F6])
    pc = max(1, sum(1 for s in bodies if s < 3))
    seeds = [f"{s if s < 3 else pc + s - 3}:{c}:{k}:{r}:{e}:{q}" for s, (c, k, r, e, q) in sorted(bodies.items()) if s != acting]
    return ",".join(seeds) or None


def flee_seats(pairs: Path) -> str | None:
    """`seat:x:z,..` of the party seats' live pairs on the first run-band
    (`0x65`) row of a recording's `pairs.csv`, or `None` without one. A
    monster seat the flee halts carries its body pair behind them
    (`seat:x:z:bx:bz`): its colour word stays lit, so the separation pass
    pushes the runners round where it stood."""
    if not pairs.exists():
        return None
    with open(pairs, newline="") as f:
        row = next((r for r in csv.DictReader(f) if int(r["st7"]) == 0x65), None)
    if row is None:
        return None
    seats = [f"{s}:{row[f's{s}lx']}:{row[f's{s}lz']}" for s in range(3) if int(row[f"s{s}drawn"])]
    seats += [":".join([str(s)] + [row[f"s{s}{c}"] for c in ("lx", "lz", "bx", "bz")])
              for s in range(3, 8) if int(row.get(f"s{s}drawn") or 0)]
    return ",".join(seats) or None


def state_body_pairs(out: Path, at_cast: bytes = b"") -> str | None:
    """Every body's pair `+0x3C` / `+0x40` in the state's own RAM, on engine
    slots, for a `--physical` film's `LEGAIA_SEAT_BODY_PAIRS`. The draw
    callback's pose decode stores the pair a pass behind the pose, and the
    replay's decode of its own pose stood elsewhere: a capture module's arm
    frames its shot on the caster's pair as the state holds it
    (`battle_map02_ogre_power_charge_mid_cast`: `(-801, -681)` where the
    replay's read `(-821, -703)`). For a spell film the image is the one its
    recording kept at the cast begin (`at_cast`): a body the camera leaves
    undrawn from before the begin holds the pair it last drew with, and what
    targets it polls that one (`battle_tunnelb_approach_m024_07`'s Mush Mush
    aims at a Noa undrawn since her last turn, `142` units off her seat, and
    slides back out of range of her). A harness seat."""
    ram = at_cast or state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None

    def s16(va: int) -> int:
        v = int.from_bytes(ram[va - RAM_BASE:va - RAM_BASE + 2], "little")
        return v - 0x10000 if v >= 0x8000 else v

    pairs = {}
    for seat in range(8):
        a = ram_u32(ram, 0x801C9370 + 4 * seat)
        if not RAM_BASE <= a < RAM_TOP - 0x300:
            continue
        if seat < 3 and int.from_bytes(ram[a - RAM_BASE + 0x14E:a - RAM_BASE + 0x150], "little") == 0:
            continue
        pairs[seat] = (s16(a + 0x3C), s16(a + 0x40), s16(a + 0x3E))
    pc = max(1, sum(1 for s in pairs if s < 3))
    # A seat no pose has decoded holds a zero pair (an empty monster slot).
    pairs = {s: p for s, p in pairs.items() if p[:2] != (0, 0)}
    # The display height `+0x3E` rides with the pair: the same decode stores
    # it, and a body a module hid before the state holds the trio it last drew
    # with (Water Column's victim, whose arm-2 cut frames on that height).
    return ",".join(f"{s if s < 3 else pc + s - 3}:{x}:{z}:{y}" for s, (x, z, y) in sorted(pairs.items())) or None


def cast_seat_targets(ram: bytes, party: int, caster: int) -> str | None:
    """Every seat's target byte `+0x1DD` but the caster's in the RAM image at a
    spell film's cast begin, as `LEGAIA_BATTLE_SEAT_TARGETS`: the seat a
    monster's own last action aimed at, which the replay's fresh fight never
    set. A struck body whose reaction clip walks steps only while that seat is
    out of its reach (`jal 0x8004E2F0` at `0x80047D50`). A byte that names no
    seat is left alone. A harness seat."""
    def slot(pool: int) -> int | None:
        return pool if pool < party else party + pool - 3 if 3 <= pool < 8 else None

    out = []
    for pool in range(8):
        a = ram_u32(ram, 0x801C9370 + 4 * pool)
        if pool == caster or slot(pool) is None or not RAM_BASE <= a < RAM_TOP - 0x300 \
                or ram[a - RAM_BASE + 0x14C:a - RAM_BASE + 0x14E] == b"\0\0":
            continue
        t = ram[a - RAM_BASE + 0x1DD]
        if (target := 8 if t == 8 else slot(t)) is not None:
            out.append(f"{slot(pool)}:{target}")
    return ",".join(out) or None


def state_rand_word(out: Path) -> int | None:
    """The BIOS `rand()` seed word `0x80009010` in the state's own RAM, for a
    `--physical` film's `LEGAIA_FILM_RAND`. The film's gate tick is the
    state's instant, but the replay reached it on its own draws, so every
    roll past it - a cast's scatter, a strike's block roll - drew another
    stream than the recording's. Seated on the state's word at the gate the
    two streams leave the state's instant together. A harness seat."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    ram = state_ram(manifest.get("sstate", ""))
    if ram is None:
        return None
    return ram_u32(ram, 0x80009010)


def state_yaw_counter(out: Path) -> str | None:
    """The action yaw counter `ctx[+0x6DA]` and the framing depth
    `ctx[+0x6D0]` in the state's own RAM, as `counter:depth`, for a
    `--physical` film's `LEGAIA_FILM_YAW`. Case 6 and the Done band frame
    from `counter - heading`, and the counter drifts `4 * step / 3` a pass
    from whatever rung last stored it, so a replay that reached the gate on
    other passes carries another word: `battle_dohaty_nova_v2_scythe_wind`'s
    replay entered arm 4 on `579` where the state holds `647`, and its Done
    band stood `66` yaw units off retail's. Seated at the gate, the two
    counters leave the state's instant together. The depth is the capture
    band's ramp, `16 * step` off it on every pass of `0x6F`: one pass more put
    `battle_jou_freed_v3_water_crystals_mid_cast` on `3696` for the state's
    `3728`, and arm 1's shot `31` short. A harness seat (lane A)."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    ram = state_ram(manifest.get("sstate", ""))
    if ram is None:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x800:
        return None
    depth = ram_u32(ram, ctx + 0x6D0) & 0xFFFF
    return f"{ram_u32(ram, ctx + 0x6DA) & 0xFFFF}:{depth - 0x10000 if depth >= 0x8000 else depth}"


def state_party_agl(out: Path) -> str:
    """The seated party's live AGL `+0x154` in the state's own RAM, as
    `agl,agl,agl`, for an `--item` / `--spirit` film. A Spirit turn the round
    before leaves a member at the extended gauge (`288` over a base of `280`
    in the jou states), and the AP bar the turn raises is sized on that word:
    a replay on the base ramps it two passes longer than retail. A harness
    seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return ""
    actors = (ram_u32(ram, 0x801C9370 + 4 * s) for s in range(3))
    words = [str(ram_u32(ram, p + 0x154) & 0xFFFF) for p in actors if RAM_BASE <= p < RAM_TOP - 0x200]
    return ",".join(words)


def retail_item_variant(out: Path) -> str:
    """The camera variant an item's or a Spirit turn's action seed rolled,
    `(rand % 2) * 2` (`0x801E2E3C..0x801E2E60`), read off the settled caster
    framing: variant `2` stands at pitch `0x80` and TR y `0x400`, `0` at pitch
    `0` and `0x500`. Empty when the pose is neither. A coin the replay's own
    stream throws on another word. A harness seat."""
    with open(out / "retail" / "cam.csv") as f:
        rows = [r for r in csv.DictReader(f) if r["st7"] in ("62", "71")]
    if not rows:
        return ""
    pitch, try_ = int(rows[-1]["pitch"]), int(rows[-1]["try"])
    return next((v for v, p, y in (("2", 0x80, 0x400), ("0", 0, 0x500))
                 if abs(pitch - p) <= 8 and abs(try_ - y) <= 8), "")


def state_approach_terms(out: Path) -> str | None:
    """The block roll's two approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]` in the
    state's own RAM, as `attack,guard`, for a `--physical` film's
    `LEGAIA_DIAG_FILM_APPROACH`. State `0x14` stores the first from the two
    facings and every walking pass of state `0x19` adds its step to the
    second, so a replay that walked in on other passes carries other words, and
    the first hit's block roll (`FUN_801EC3E4`, `0x801EC5E4..0x801EC64C`) reads
    them: `battle_map01_gobu_gobu_strike` holds `120` / `42` where the replay
    reached the gate on `100` / `44`, and the roll that blocks on retail's
    words (`173` against `208`) lands on the replay's. A harness seat."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    ram = state_ram(manifest.get("sstate", ""))
    if ram is None:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x800:
        return None
    word = ram_u32(ram, ctx + 0x6D0)
    def i16(v: int) -> int:
        return v - 0x10000 if v & 0x8000 else v
    attack = i16((word >> 16) & 0xFFFF)
    guard = i16(ram_u32(ram, ctx + 0x6D4) & 0xFFFF)
    return f"{attack},{guard}"


def state_make_way(out: Path) -> str | None:
    """The make-way step's countdown `ctx[+0x6D6]` and its seven headings
    `ctx[+0x6E6 + slot*2]` in the state's own RAM, as `countdown,a0,..,a6`, for
    a `--physical` film's `LEGAIA_DIAG_FILM_MAKE_WAY`. State `0x14` writes both
    off where the attacker stood then, and the SM tail steps every bystander
    along its heading until the countdown drains (`0x801E6814..0x801E6934`), so
    a replay that armed on another pass carries other words through the gate:
    `battle_cave01_blue_piura_strike` holds one step due along `0x400` where the
    replay had three due a few units of heading off, and the second monster
    stood `29` units from retail's through the strike. A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x800:
        return None
    def u16(a: int) -> int:
        return ram_u32(ram, a) & 0xFFFF
    left = u16(ctx + 0x6D6)
    left = left - 0x10000 if left & 0x8000 else left
    return ",".join(str(v) for v in [left] + [u16(ctx + 0x6E6 + s * 2) for s in range(7)])


def ram_tint_blends(ram: bytes, dim: bool = False) -> list[str]:
    """`slot:blend:lanes` of every pool slot of `ram` whose tint state machine
    sits in the decay arm, for [`state_tint_blends`] and [`cast_tint_blends`]."""
    seats = []
    for slot in range(7):
        p = ram_u32(ram, 0x801C9370 + slot * 4)
        if not RAM_BASE <= p < RAM_TOP - 0x220:
            continue
        blend = ram_u32(ram, p + 0x0C)
        state = ram[p + 0x21C - RAM_BASE]
        if state == 0 and blend <= 0x2000:
            seats.append(f"{slot}:{blend}:{ram_u32(ram, p + 0x04)}")
        # A bystander still dimming (`+0x21C == 1`): its lanes are time since the
        # commit, and the replay's gate pass eases them on its own step.
        elif dim and state == 1:
            seats.append(f"{slot}:{blend}:{ram_u32(ram, p + 0x04)}:1")
    return seats


def state_tint_blends(out: Path, dim: bool = False) -> str | None:
    """Every pool slot's tint blend `+0x0C` and colour lanes `+0x04` in the
    state's own RAM, for the slots whose tint state machine sits in the decay
    arm (`+0x21C == 0`), a flash's blend still draining or drained to `0`, as
    `slot:blend:lanes,..` for a `--physical` film's `LEGAIA_DIAG_FILM_TINT`.
    The decay arm drains the blend `0x20` a vsync and the tint pass skips the
    distance fade while any is left (`0x8004AA04`), so a far body draws at its
    own colour for as long as the state's flash had to run. The still's seat
    (`LEGAIA_SEAT_TINT_BLENDS`) is stood at the settle tick, and the replay's
    walk to the gate drains it: `battle_taiku_terror_face_strike` holds `0xD00`
    on the party, `104` vsyncs of the film, and the replay's party drew under
    the fade from its first pass. A drained blend (`0`) is seated as well: the
    replay can reach the gate inside a flash of its own that the state no longer
    holds (`battle_nilboa_aluru_v2_strike`'s Aluru, `0x8E0` left in the replay,
    `0` in the state). A spell film's wound seat drops it (`cast_tint_blends`
    keeps a positive blend only). A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    return ",".join(ram_tint_blends(ram, dim)) or None


def cast_tint_blends(out: Path, cast: int, beside: str | None = None) -> str | None:
    """[`state_tint_blends`] wound on to the cast begin, for a spell film's
    `LEGAIA_DIAG_FILM_TINT` (stood on the cast film's first tick). The decay
    arm drains `dt * 0x20` a battle pass (`FUN_80050120`, `0x800501C0..0x80050210`),
    so each pass the main loop's frame counter `gp+0x480` counts between the
    state and the cast row takes `0x20` times its step, as
    [`wound_state_backdrop_yaw`] winds the backdrop. `taiku_topaz_pre_hyper_heal`
    holds `0x17C0` in its state and its recording's tint rows read `0x1700` at
    the cast begin, two step-`3` passes on.

    A recording with its RAM at the cast begin (`LEGAIA_RAM_AT=0`, or `beside`
    from `--cast-ram`) is read there instead: one that plays a round first meets the cast on a flash the
    state never held (`taiku_approach_m127_0605_hit_m141`: `0xA00` on the
    monster that struck last and on the member it struck). A harness seat."""
    at_cast = cast_ram_of(out, cast, beside)
    if len(at_cast) >= RAM_TOP - RAM_BASE:
        return ",".join(b for b in ram_tint_blends(at_cast) if int(b.split(":")[1]) > 0) or None
    seats = state_tint_blends(out)
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if seats is None or ram is None:
        return None
    frame = ram_u32(ram, 0x8007B798)
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            rows = [(int(r["vsync"]), int(r["frame"]), int(r["step"])) for r in csv.DictReader(f)]
    except (OSError, KeyError, ValueError):
        return None
    if not rows or rows[0][1] < frame:
        return None
    drain = (rows[0][1] - frame) * rows[0][2] * 0x20
    prev = rows[0][1]
    for vsync, f, step in rows[1:]:
        if vsync > cast:
            break
        if f != prev:
            drain += step * 0x20
            prev = f
    out_seats = []
    for seat in seats.split(","):
        slot, blend, lanes = seat.split(":")
        if (left := int(blend) - drain) > 0:
            out_seats.append(f"{slot}:{left}:{lanes}")
    return ",".join(out_seats) or None


def state_target_ring(out: Path) -> str | None:
    """The monster picker's recent-target ring `0x8007BDBC[0..4]` in the state's
    own RAM, for a `--physical` film's `LEGAIA_DIAG_FILM_TARGET_RING`. Each
    pick pushes its target there and a later pick that finds its own target in
    the ring draws to move off it (`FUN_801E9FD4`, `0x801EBE84..0x801EC054`), so
    the Done band's pick draws `1` to `4` words the replay's empty ring does not.
    Only party seats enter the test, and those number alike on both sides. A
    harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    at = 0x8007BDBC - RAM_BASE
    return ",".join(str(b if b < 3 else 255) for b in ram[at:at + 4])


def state_turn_keys(out: Path, at_cast: bytes = b"") -> str | None:
    """The seven pool seats' initiative keys `+0x16C` in the state's own RAM, for
    a `--physical` film's `LEGAIA_DIAG_FILM_TURN_KEYS`: the Done band's re-pick at
    state `0x50` (`FUN_801DABA4`) takes the highest one left and draws a tie, and
    a monster's pick then draws some `25` words where a member's draws none. A
    spell film reads them off its image at the cast begin (`at_cast`), where they
    also say whether the cast closes the round, which the Done band holds for. A
    harness seat."""
    ram = at_cast or state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    keys = []
    for seat in range(7):
        a = ram_u32(ram, 0x801C9370 + 4 * seat)
        keys.append(str(ram_u32(ram, a + 0x16C) & 0xFFFF) if RAM_BASE <= a < RAM_TOP - 0x300 else "0")
    return ",".join(keys)


def state_turns(out: Path, at_cast: bytes = b"") -> str | None:
    """The rest of the round in the state's own RAM, or a spell film's at the cast
    begin (`at_cast`) where it has one, for a film of several actions (`LEGAIA_DIAG_FILM_TURNS`): the round counter
    `ctx[+0x28A]`, each pool seat's live AGL `+0x154`, and the command of each
    party member still to act (its key `+0x16C` unspent), as category `+0x1DE`,
    target `+0x1DD`, queue `+0x1DF..+0x1EE` and Auto flag `ctx[+0x266 + seat]`,
    and each member's AP `+0x170`. A harness seat."""
    ram = at_cast or state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x400:
        return None
    agl, commands, ap = [], [], []
    for seat in range(7):
        a = ram_u32(ram, 0x801C9370 + 4 * seat)
        live = RAM_BASE <= a < RAM_TOP - 0x300
        agl.append(str(ram_u32(ram, a + 0x154) & 0xFFFF) if live else "0")
        if seat < 3:
            o = a - RAM_BASE
            ap.append(str(ram_u32(ram, a + 0x170) & 0xFFFF) if live else "0")
            auto = ":a" if ram[ctx - RAM_BASE + 0x266 + seat] else ""
            commands.append(f"{ram[o + 0x1DE]}:{ram[o + 0x1DD]}:{ram[o + 0x1DF:o + 0x1EF].hex()}{auto}"
                            if live and ram_u32(ram, a + 0x16C) & 0xFFFF else "-")
    return f"{ram[ctx - RAM_BASE + 0x28A]};{','.join(agl)};{','.join(commands)};{','.join(ap)}"


def state_cue_ring(out: Path) -> str | None:
    """The sound cue ring's four ids `0x8007B6D8` and countdowns `0x8007C338` in
    the state's own RAM, for a `--physical` film's `LEGAIA_DIAG_FILM_CUE_RING`. A
    harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    ids = 0x8007B6D8 - RAM_BASE
    slots = []
    for i in range(4):
        cue = int.from_bytes(ram[ids + 2 * i:ids + 2 * i + 2], "little", signed=True)
        slots.append(f"{cue}:{ram_u32(ram, 0x8007C338 + 4 * i) & 0x7FFF}")
    return ",".join(slots)


def state_monsters(out: Path) -> str | None:
    """Per monster seat, the element of the record copy the battle loader made
    for it (`0x801C9348[m] + 0x1D`, which Rogue's Element Change rewrites) and
    the stolen band's item and took cells (`0x801C8FE0 + m*4`, `+0x20`) in the
    state's own RAM, for a `--physical` film's `LEGAIA_DIAG_FILM_MONSTERS`. A
    harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    seats = []
    for m in range(min(ram[ram_u32(ram, 0x8007BD24) - RAM_BASE + 1], 4)):
        rec = ram_u32(ram, 0x801C9348 + 4 * m)
        if not RAM_BASE <= rec < RAM_TOP - 0x20:
            break
        band = 0x801C8FE0 + 4 * m
        seats.append(f"{ram[rec - RAM_BASE + 0x1D]}:{ram[band - RAM_BASE]}:{ram_u32(ram, band + 0x20)}")
    return ",".join(seats) or None


def state_strike_queue(out: Path) -> str | None:
    """The acting monster's committed queue `+0x1DF..+0x1EE` in the state's
    own RAM, as the drive's `q` field, for a `--physical` film of a monster
    strike. The picker drew those clips (`FUN_801E9FD4`) on a `rand()` stream
    the replay does not share, and the still steers the queue only when no
    stream reaches its gate, so a film whose replay reached the gate on
    another pick plays another swing: `battle_geremi_ogre_strike`'s Ogre
    swung `09` where retail's queue holds `07 07`. A harness seat."""
    manifest = read_kv(out / "retail" / "manifest.txt")
    try:
        with open(out / "retail" / "body.csv") as f:
            first = next(csv.DictReader(f), None)
    except OSError:
        return None
    ram = state_ram(manifest.get("sstate", ""))
    if first is None or ram is None or int(first["acting"]) < 3:
        return None
    a = ram_u32(ram, 0x801C9370 + 4 * min(int(first["acting"]), 7))
    if not RAM_BASE <= a < RAM_TOP - 0x300:
        return None
    return ram[a - RAM_BASE + 0x1DF:a - RAM_BASE + 0x1EF].hex()


def engine_guard(a, out: Path, done: dict) -> str:
    """The party seats the engine child stands in the Spirit stance.

    Both per-move wrappers double the defender roll on `+0x1DE == 4` and the
    finisher halves the hit, so a capture whose victims guarded takes about
    half the engine's unguarded damage. `--guard` wins (`-` = none); else the
    probe's `guard=` (the stance at cast begin); else, for a recording older
    than that field, the injected state's own stance - unless the run picked
    the monster's turn rounds on from the state, whose stance it no longer
    holds."""
    if a.guard:
        return "" if a.guard == "-" else a.guard
    if "guard" in done:
        return done["guard"]
    manifest = read_kv(out / "retail" / "manifest.txt")
    if a.physical or int(manifest.get("monster_pick", "0") or 0):
        return ""
    seats = state_guard_seats(manifest.get("sstate", ""))
    if seats is None:
        # Silently standing no seat here doubles every hit on a guarded party
        # (the Rogue casts' films read so while `pcsxr-state` was unbuilt).
        print("[engine] WARNING: cannot read the state's +0x1DE (pcsxr-state unbuilt or state missing); "
              "the party stands out of the Spirit stance - pass --guard to seat it")
    elif seats:
        print(f"[engine] guard {seats} from the state's +0x1DE (recording predates guard=)")
    return seats or ""


def physical_film_guard(a, out: Path, done: dict) -> str | None:
    """The stance a `--physical` film stands its party in at the gate
    (`LEGAIA_FILM_GUARD`), exactly: a member out of it included. The film
    keeps the state's drive, which commits Spirit for the whole party while a
    monster casts (`BattleDrive::Action`), so without it the cast's victims
    stood guarded whatever retail's party held:
    `battle_chitei2_gilium_thunder_storm_mid_cast` landed `147` / `157` /
    `130` where retail's unguarded party took `583` / `745` / `544`.
    `--guard` wins, then the recording's `guard=` (the stance at cast begin),
    then the state's own `+0x1DE` - the gate is the state's instant. `None`
    when none can be read. A harness seat."""
    if a.guard:
        return "" if a.guard == "-" else a.guard
    if "guard" in done:
        return done["guard"]
    manifest = read_kv(out / "retail" / "manifest.txt")
    return state_guard_seats(manifest.get("sstate", ""))


def retail_cast_already_paid(out: Path) -> bool:
    """Whether the retail recording opens past the cast band's MP debit:
    its first row's action state is above `0x28`, the state whose arm debits
    the caster's MP (`0x801E458C`). `battle_nilboa_rock_lizard_earthquake_mid_cast`
    opens at `0x70` with Rock Lizard's MP at `0` of `150`: left unpaid, the
    engine's monster had nothing to cast with and struck instead."""
    try:
        with open(out / "retail" / "meta.csv") as f:
            row = next(csv.DictReader(f), None)
    except OSError:
        return False
    try:
        return row is not None and int(row["st7"]) > 0x28
    except (KeyError, ValueError):
        return False


def retail_first_pass_left(out: Path) -> str | None:
    """`left,step` for `LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`: the vsyncs from the
    recording's first row to the row its camera first leaves the opening pose
    on, and the frame step of that first row. The save sits inside the state's
    frame, so the next pass shows that many vsyncs on, where the engine's gate
    tick opens a fresh frame and shows its next pass a whole step later; the
    child seats the phase only on the same step (a frame of another length
    has no phase in common). `None` when the first row has already left the
    pose (`gate_film_skip` drops the engine's rows instead) or the camera holds
    past a frame. A harness seat, like the pose."""
    cols = ("pitch", "yaw", "try", "trz")
    try:
        with open(out / "retail" / "cam.csv") as f:
            rows = list(csv.DictReader(f))
    except OSError:
        return None
    if not rows:
        return None
    first = [rows[0][k] for k in cols]
    for r in rows[1:MAX_GATE_FILM_SKIP + 1]:
        if [r[k] for k in cols] != first:
            left = int(r["vsync"]) - int(rows[0]["vsync"])
            return f"{left},{rows[0]['step']}" if left >= 1 else None
    return None


def retail_opening_cursor(out: Path, first_row: bool = False) -> str | None:
    """`clip,cursor` of the caster on retail's cast begin, for
    `LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`. A harness seat, like the pose. A
    `--physical` film (`first_row`) takes the recording's first row, seated on
    the gate: the replay reached the state's instant on its own clip clock,
    and a module that gates on its countdown leaves the caster's clip free to
    run anywhere (Kiss of Death's lips opened `128` cursor units early).
    The first row is a pass past the state's instant, so a physical film
    takes `state_opening_cursor` first and this only when the state's RAM
    cannot be read."""
    keep = (lambda r: True) if first_row else on_cast_begin(out)
    try:
        with open(out / "retail" / "body.csv") as f:
            body = next((r for r in csv.DictReader(f) if keep(r)), None)
    except OSError:
        return None
    return None if body is None else f"{body['clip']},{body['cursor']}"


def sweeps_to_cast(out: Path) -> int | None:
    """The effect walker's sweeps (one a vsync of each pass's step) between the
    state and retail's cast begin, that pass included, for a spell film's
    `LEGAIA_FILM_POOL_SWEEPS`. `None` where the cast begins further on than
    `POOL_SEAT_VSYNCS`: the fight has spawned effects since the state."""
    try:
        with open(out / "retail" / "meta.csv") as f:
            rows = list(csv.DictReader(f))
        begins = on_cast_begin(out)
        begin = next(i for i, r in enumerate(rows) if begins(r))
        if int(rows[begin]["vsync"]) > POOL_SEAT_VSYNCS:
            return None
        return sum(int(b["step"]) for a, b in zip(rows, rows[1:begin + 1]) if a["rand"] != b["rand"])
    except (OSError, KeyError, ValueError, StopIteration):
        return None


def retail_begin_body_cursors(out: Path, party_count: int) -> str | None:
    """Every other body's `slot:clip:cursor` on retail's cast begin (the first
    `rates.csv` / `seats.csv` row under `0x28` / `0x3C`), on engine slots (the
    party packed ahead of the monsters), for a spell film's
    `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS`. The caster's own cursor is
    `retail_opening_cursor`'s; the others idled through the replay's fresh
    fight on its own phases and reached the cast begin elsewhere:
    `teien_berserker_pre_spore_gas`'s party stood on `72`, `36`, `72` where
    retail's stands on `0`, `0`, `96`. A harness seat."""
    begins = on_cast_begin(out)
    try:
        with open(out / "retail" / "meta.csv") as f:
            row = next((r for r in csv.DictReader(f) if begins(r)), None)
        if row is None:
            return None
        v, acting = row["vsync"], int(row["acting"])
        with open(out / "retail" / "rates.csv") as f:
            rates = next((r for r in csv.DictReader(f) if r["vsync"] == v), None)
        with open(out / "retail" / "seats.csv") as f:
            seats = next((r for r in csv.DictReader(f) if r["vsync"] == v), None)
    except (OSError, KeyError, ValueError):
        return None
    if rates is None or seats is None:
        return None
    seeds = []
    for seat in range(8):
        if seat == acting or seat == 7:
            continue
        cursor = int(rates.get(f"s{seat}cur", "-1") or -1)
        if cursor < 0 or (seat < 3 and seat >= party_count):
            continue
        clip = int(seats.get(f"s{seat}clip", "0") or 0)
        slot = seat if seat < 3 else party_count + seat - 3
        seeds.append(f"{slot}:{clip}:{cursor}")
    return ",".join(seeds) or None


def retail_rand_seed(out: Path, key: str) -> str | None:
    """`st7:phase:seed` for `LEGAIA_CAST_RAND_SEED`: the BIOS rand() seed
    word (`rand` in the probe's meta.csv) on retail's last vsync under the
    cast key `st7:phase` (each a number, `0x` allowed). A recording made
    before the probe logged the word has no `rand` column."""
    st7, phase = (int(v, 0) for v in key.split(":"))
    seed = None
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            if r.get("rand") and int(r["st7"]) == st7 and int(r["phase"]) == phase:
                seed = int(r["rand"])
    return None if seed is None else f"{st7}:{phase}:{seed}"


def retail_capture_read_passes(out: Path) -> int | None:
    """The passes the recording's capture band opened on its `0x6E` poll: the
    frames whose first row reads action state `0x6E` (a frame's first row
    holds the state its pass opens on), counted where the recording enters
    the band through the cast begin `0x28`; `None` otherwise."""
    begun, n, frame, begins = False, 0, None, on_cast_begin(out)
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            st7 = int(r["st7"])
            begun = begun or (st7 == 0x28 and begins(r))
            if r["frame"] == frame:
                continue
            frame = r["frame"]
            if st7 == 0x6E and begun:
                n += 1
            elif n:
                break
    return n or None


def retail_summon_read_vsyncs(out: Path) -> int | None:
    """How long the recording's `0x32` waited on the summon module's read, as
    the engine counts it: the state leaves on the first pass whose vsyncs
    reach the hold, so a span of `n` is held by `n - 1` whether its passes are
    two or three vsyncs long and wherever in a pass the first row was taken.
    `None` for a film that skips the state or opens inside it."""
    first = begun = None
    begins = on_cast_begin(out)
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            st7, v = int(r["st7"]), int(r["vsync"])
            if st7 == 0x32 and begun:
                first = v if first is None else first
            elif first is not None:
                return v - first - 1 if st7 == 0x33 else None
            begun = begun or (st7 == 0x28 and begins(r))
    return None


def retail_on_recompiler(out: Path) -> bool:
    """Whether the recording ran on PCSX-Redux's recompiler, by the core its
    own emulator log names. `False` where the log is gone."""
    log = out / "retail/pcsx.log"
    if not log.exists():
        return False
    with open(log, errors="replace") as f:
        return any("CPU type: Dynarec" in line for line in f)


def retail_sideband_stage_vsyncs(out: Path) -> int | None:
    """How long the recording's side-band stage `ctx[+0x276]` stayed up after
    the summon invoke, as the engine's applier counts it: from the first row
    that shows it raised to the first that shows it down, plus one, since the
    walk closes on the next pass's start. Rows, not frame starts: a pass's
    stores land behind its frame's start by more at step `3` than at `2`, and
    the band changes step in between. `None` where the recording holds no
    whole stage."""
    begins, begun, raised = on_cast_begin(out), False, None
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            st7, v = int(r["st7"]), int(r["vsync"])
            up = int(r.get("c276") or 0) != 0
            if raised is None:
                if begun and up:
                    if st7 not in (0x32, 0x33):
                        return None
                    raised = v
            elif not up:
                return v - raised + 1
            begun = begun or (st7 == 0x28 and begins(r))
    return None


def retail_cast_begin_key(out: Path, done: dict) -> str | None:
    """`st7:phase` of the retail row on the cast's begin (`done.txt`'s
    `cast` vsync), the key the engine recording opens on."""
    cast = int(done.get("cast", "-1"))
    if cast < 0:
        return None
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            if int(r["vsync"]) >= cast:
                return f"{int(r['st7'])}:{int(r['phase'])}"
    return None


def record_key(exe: str, env: dict, args: list[str]) -> str:
    """What an engine recording is a function of: the binary's bytes, the
    child's `LEGAIA_*` environment and arguments, the contents of every file
    either names, and the disc's identity. The child is tick-locked, so a
    matching key means the recording it already made."""
    h = hashlib.sha256()
    with open(exe, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    for k, v in sorted(env.items()):
        if k.startswith(("LEGAIA_", "WGPU_")):
            h.update(f"{k}={v}\0".encode())
            # A step, rand or hit track is named by a path that stays the same
            # while the file behind it changes. The disc goes by its stat.
            p = Path(v) if v.startswith("/") else None
            if p is not None and p.is_file():
                st = p.stat()
                h.update(p.read_bytes() if st.st_size < 1 << 24
                         else f"{st.st_size} {st.st_mtime_ns}\0".encode())
    for t in args:
        h.update(f"{t}\0".encode())
        p = Path(t)
        if p.is_file():
            h.update(p.read_bytes())
        elif (p / "PROT.DAT").is_file():
            st = (p / "PROT.DAT").stat()
            h.update(f"{st.st_size} {st.st_mtime_ns}\0".encode())
    return h.hexdigest()


def retail_cast_burn_accum(out: Path) -> int | None:
    """The frame driver's burning-puff accumulator `ctx[+0x328]` after the
    pass that leaves the action SM in the cast's begin (`0x28` / `0x3C`), for
    a spell film's `LEGAIA_BATTLE_BURN_ACCUM`: the state's own word plus
    `step << 3` for every pass the recording runs up to it (`FUN_80046A20`,
    `0x8004713C..0x80047160`, `DAT_1F800393 << 3` a pass). A pass is a draw
    of the frame driver's discarded `rand()` at its head: a row whose word
    moved, and the first row where its word is not the state's. Only the low
    nibble reaches the emitter. A recording that kept its RAM at the cast begin
    gives the word itself: over a played round the count drifts (half the
    recordings that hold one stand `8` off it). A harness seat; `None` without
    the state's RAM or the `rand` column."""
    cast = int(read_kv(out / "retail" / "done.txt").get("cast", "-1") or -1)
    at_cast = cast_ram_of(out, cast, None) if cast > 0 else b""
    if len(at_cast) >= RAM_TOP - RAM_BASE:
        ctx = ram_u32(at_cast, 0x8007BD24)
        if RAM_BASE <= ctx < RAM_TOP - 0x400:
            return ram_u32(at_cast, ctx + 0x328) & 0xFFFF
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None
    ctx = ram_u32(ram, 0x8007BD24)
    if not RAM_BASE <= ctx < RAM_TOP - 0x400:
        return None
    acc = ram_u32(ram, ctx + 0x328) & 0xFFFF
    word = ram_u32(ram, RAND_SEED_VA)
    try:
        with open(out / "retail" / "meta.csv") as f:
            rows = list(csv.DictReader(f))
    except OSError:
        return None
    if not rows or "rand" not in rows[0]:
        return None
    begins = on_cast_begin(out)
    for r in rows:
        w = int(r["rand"]) & 0xFFFFFFFF
        if w != word:
            acc += int(r["step"]) << 3
            word = w
        if begins(r):
            return acc & 0xFFFF
    return None


def retail_step_track(out: Path, from_cast: bool = False) -> str:
    """`state phase step` per retail frame, in film order, for
    `LEGAIA_CAST_STEP_TRACK`: the state a frame's pass opens on and the step
    it drains by, the phase counted only inside the module bands, as the
    pairing's key does.

    A frame is one value of the frame counter (`gp+0x480`, bumped at the
    head of `FUN_80016B6C`). Its pass's logic runs after the frame's first
    row - no state change in a recording lands on a frame's first row - so
    that row holds the state the pass opens on, which is the state the pass
    before it left: the engine's key for the pass whose step it installs
    next. The step is the frame's own (its last row, past the step store):
    a countdown that drains by it ends each arm on the frame retail's does
    (Water Crystals' arm 3 runs `33` frames, one of them at step `3`).
    Keyed by the frame's last row instead, a frame's step went to the pass
    after it.

    The engine counts a key's frames from the pass it arms the track on. With
    `from_cast` that is the cast's begin (`done.txt`'s `cast`), and the frames
    a recording holds ahead of it belong to no pass the film runs: a Seru
    recording opens on the round before the cast, whose own Done band is a
    visit to `0x50` / `0x51` too, and counted from there the cast's `0x51` ran
    on that round's steps (`2` where retail's first frames run `3`). The frame
    just ahead of the begin stays, for the step the opening pass ran on."""
    with open(out / "retail" / "meta.csv") as f:
        rows = list(csv.DictReader(f))
    if from_cast:
        kept = rows_from_cast(rows, int(read_kv(out / "retail" / "done.txt").get("cast", "-1")))
        if len(kept) < len(rows):
            # The opening-frame rules below are the recording's first frame's.
            frames = row_frames(kept)
            late = late_vsyncs(kept, frames)
            return "".join(_step_row(f, l)[:-1] + (f" late={n}" if n else "") + (f" wall={w}" if w else "") + "\n"
                           for (f, l, _), n, w in zip(frames, late, wall_vsyncs(kept, frames)))
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    state_word = ram_u32(ram, RAND_SEED_VA) if ram else None
    return frame_step_rows(rows, state_word, state_key(ram) if ram else None, _retail_poses(out))


def rows_from_cast(rows: list[dict], cast: int) -> list[dict]:
    """`meta.csv` rows from the frame ahead of the one vsync `cast` falls in."""
    at = next((i for i, r in enumerate(rows) if int(r["vsync"]) >= cast), 0)
    if cast < 0 or at == 0:
        return rows
    for _ in range(2):
        frame = rows[at]["frame"]
        while at > 0 and rows[at - 1]["frame"] == frame:
            at -= 1
        if at == 0:
            break
        at -= 1
    else:
        at += 1
    return rows[at:]


def pass_starts(rows: list[dict], frames: list[tuple]) -> list[int | None]:
    """The vsync each frame's pass starts on: the first row past the frame's
    own first where the frame driver's `rand()` moves the seed word."""
    moved = [int(b["vsync"]) for a, b in zip(rows, rows[1:]) if a["rand"] != b["rand"]]
    out, k = [], 0
    for f, _, _ in frames:
        while k < len(moved) and moved[k] <= int(f["vsync"]):
            k += 1
        out.append(moved[k] if k < len(moved) else None)
    return out


def wall_vsyncs(rows: list[dict], frames: list[tuple], over: list[int] | None = None) -> list[int]:
    """Vsyncs each frame's pass ran past its step on the wall clock, which a
    CD-XA clip plays by (`wall=n`, `RetailStepTrack::take_wall_vsyncs`).
    Counted off the running total, so a start read a vsync late is given back
    by the frame after it. The film runs a frame's `over` vsyncs itself, and
    the clip plays through them, so they are not counted here again."""
    if not rows or "rand" not in rows[0]:
        return [0] * len(frames)
    starts = pass_starts(rows, frames)
    out, base, steps, given = [], None, 0, 0
    for (_, l, _), ran, a, b in zip(frames, over or [0] * len(frames), starts, starts[1:] + [None]):
        n = 0
        if a is not None and b is not None:
            base = a if base is None else base
            steps += int(l["step"]) + ran
            n = max(0, b - base - steps - given)
            given += n
        out.append(n)
    return out


def late_vsyncs(rows: list[dict], frames: list[tuple]) -> list[int]:
    """Vsyncs each frame's pass ran past its step while the side-band stage
    (`c276`) was up, where a drive read is timed on them.

    A pass starts on the row the frame driver's `rand()` moves the seed word,
    the first such row past its frame's own first, and lasts to the next
    pass's. Over the Seru set every pass under a read lasts its step but one:
    `0x9C`'s at vsync `445` drains `1` and takes `2`."""
    if not rows or "rand" not in rows[0] or "c276" not in rows[0]:
        return [0] * len(frames)
    starts = pass_starts(rows, frames)
    out = []
    for (f, l, _), a, b in zip(frames, starts, starts[1:] + [None]):
        timed = f["c276"] != "0" and a is not None and b is not None
        out.append(max(0, b - a - int(l["step"])) if timed else 0)
    return out


def over_vsyncs(rows: list[dict], frames: list[tuple]) -> list[int]:
    """Vsyncs each frame's pass ran past its step because its own work did.

    `VSync(n)` waits on the step the frame before stored (`0x8001719C`), so a
    pass still running at that step's last blank ends on the first blank
    behind its work: it spans `max(step, (cost + 6) / 263 + 1)` vsyncs, the
    engine's `frame_clock::frame_span`. The cost is the ring entry the next frame's
    rows hold. The span is read off the frame driver's `rand()` draw, as in
    [`late_vsyncs`]; a row's own frame number cannot time it, because the
    counter moves at the pacer's head, ahead of the wait, and at every step
    change two neighbouring frames read a vsync long and a vsync short.

    A pass is marked where cost and span agree. The ring clamps an entry of
    `0x2D0` or more to `0x2BC`, which hides the cost: such a pass is marked
    where it ran one vsync over a step under `4` (Eye Beam's `814` hblanks at
    step `3`), and a clip's polls, which run a frame several over, are not."""
    if not rows or "rand" not in rows[0] or not rows[0].get("cost"):
        return [0] * len(frames)
    moved = [int(b["vsync"]) for a, b in zip(rows, rows[1:]) if a["rand"] != b["rand"]]
    starts = [next((v for v in moved if int(f["vsync"]) < v <= int(l["vsync"]) + 1), None) for f, l, _ in frames]
    out = [0] * len(frames)
    for i, (_, l, _) in enumerate(frames[:-1]):
        cost, step = int(frames[i + 1][1]["cost"]), max(1, int(l["step"]))
        a, b = starts[i], starts[i + 1]
        if cost <= 0 or a is None or b is None:
            continue
        seen = max(0, b - a - step)
        agrees = seen == 1 and step < 4 if cost == 0x2BC else seen == max(0, (cost + 6) // 263 + 1 - step)
        out[i] = seen if agrees else 0
    return out


# The BIOS `rand()` seed word.
RAND_SEED_VA = 0x80009010


def state_ghost_ring(out: Path) -> str | None:
    """Every body's after-image history in the state's own RAM, as
    `slot:clip:depth:drawn:cursor:x:z` on engine slots, for a `--physical`
    film's `LEGAIA_DIAG_FILM_GHOST_RING`: the ring id `+0x1FB`, cursor
    `+0x17A`, live pair `+0x4C` and clip record `+0x234` the walk
    `FUN_80049348` re-poses a ghost from, slot `0` the state's own pass. The
    still's seat (`LEGAIA_SEAT_GHOST_RING`) holds only the two depths its
    displayed frame drew, so a film opening mid swing drew its first passes'
    ghosts off the replay's lead-in: `battle_nilboa_gi_delilas_strike`'s two
    stood apart from retail's until the film had filled the ring itself. Only
    slots of the clip the body still plays are handed over, which is what the
    engine re-poses. A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if ram is None:
        return None

    def s16(va: int) -> int:
        v = int.from_bytes(ram[va - RAM_BASE:va - RAM_BASE + 2], "little")
        return v - 0x10000 if v >= 0x8000 else v

    bodies = {}
    for seat in range(7):
        a = ram_u32(ram, 0x801C9370 + 4 * seat)
        if not RAM_BASE <= a < RAM_TOP - 0x300:
            continue
        if seat < 3 and int.from_bytes(ram[a - RAM_BASE + 0x14E:a - RAM_BASE + 0x150], "little") == 0:
            continue
        bodies[seat] = a
    pc = max(1, sum(1 for s in bodies if s < 3))
    seeds = []
    for seat, a in sorted(bodies.items()):
        clip = ram[a - RAM_BASE + 0x1D9]
        slot = seat if seat < 3 else pc + seat - 3
        for k in range(32):
            # A party ring id is the clip slot; a monster's names the record.
            same = (ram[a - RAM_BASE + 0x1FB + k] == ram[a - RAM_BASE + 0x1FB] if seat < 3
                    else ram_u32(ram, a + 0x234 + 4 * k) == ram_u32(ram, a + 0x234))
            if ram[a - RAM_BASE + 0x1FB + k] < 0x11:
                seeds.append(f"{slot}:{clip}:{k}:0:0:0:0")
            elif same:
                cursor = int.from_bytes(ram[a - RAM_BASE + 0x17A + 2 * k:][:2], "little")
                seeds.append(f"{slot}:{clip}:{k}:1:{cursor}:{s16(a + 0x4C + 8 * k)}:{s16(a + 0x50 + 8 * k)}")
    return ",".join(seeds) or None


def state_ghosts(out: Path, at_cast: bytes = b"") -> str | None:
    """The bodies the state's RAM (or the image at a spell film's cast begin,
    `at_cast`) holds as near-camera ghosts, for `LEGAIA_FILM_GHOSTS`: the seats
    of `(&DAT_801C9370)` whose `+0x08` carries `FUN_8004DC68`'s bits
    `0x83000000`, as engine slots (the monsters packed behind the party). A
    party seat nobody stands in keeps stale bits, and its number is a
    monster's engine slot. A harness seat."""
    ram = at_cast or state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    ctx = ram_u32(ram, 0x8007BD24) if ram else 0
    if not (RAM_BASE <= ctx < RAM_TOP - 0x400):
        return None
    party = max(1, ram[ctx - RAM_BASE])
    slots = []
    for seat in range(7):
        if party <= seat < 3:
            continue
        p = ram_u32(ram, 0x801C9370 + 4 * seat)
        if RAM_BASE <= p < RAM_TOP - 0x240 and ram_u32(ram, p + 8) & 0x83000000 == 0x83000000:
            slots.append(seat if seat < 3 else party + seat - 3)
    return ",".join(map(str, slots))


def state_backdrop_cue(out: Path) -> int | None:
    """The backdrop pair's depth-cue weight in the state's RAM (`+0x78` of the
    record at `ctx[+0x106C]`), for `LEGAIA_FILM_BACKDROP_CUE`. A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    ctx = ram_u32(ram, 0x8007BD24) if ram else 0
    if not (RAM_BASE <= ctx < RAM_TOP - 0x1080):
        return None
    rec = ram_u32(ram, ctx + 0x106C)
    if not (RAM_BASE <= rec < RAM_TOP - 0x80):
        return None
    return ram_u32(ram, rec + 0x78) & 0xFFFF


def state_ambient_base(out: Path) -> int | None:
    """The ground grid's ambient base word `ctx[+0x890]` in the state's RAM (three
    10-bit lanes, `0x20080200` the ceiling), for a `--physical` film's
    `LEGAIA_FILM_AMBIENT_BASE`: `FUN_80050120` walks it `8` a vsync a channel
    down from the ceiling while a monster's magic holds the latch
    (`0x80050600..0x8005075C`), and the film runs on from the RAM's. The ramp
    steps the word, not the stored colour `0x8007B7B0` it writes: seated on the
    colour alone, `nilboa_aluru_v2_aluru_cannon`'s first pass stepped the
    replay's own word and drew the ground a step bright for three passes. A
    harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    ctx = ram_u32(ram, 0x8007BD24) if ram else 0
    if not (RAM_BASE <= ctx < RAM_TOP - 0x900):
        return None
    word = ram_u32(ram, ctx + 0x890)
    return word if 0x0802_0080 <= word <= 0x2008_0200 else None


def state_step_counter(out: Path) -> int | None:
    """The encounter step counter `_DAT_8007B5FC` in the state's RAM, for a
    film's `LEGAIA_DIAG_RETURN_STEP_COUNTER`: the return to the field tops up a counter
    below 487 with two `rand()` draws (`FUN_8003AB2C`, `0x8003AC78..0x8003ACAC`),
    ahead of the fog emitter's first. A state whose fight a capture script
    forced holds `1`. A harness seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    if not ram:
        return None
    word = ram_u32(ram, 0x8007B5FC)
    return word - (1 << 32) if word >> 31 else word


def state_fog_live(out: Path) -> int | None:
    """The live fog sheet count `_DAT_8007BCA8` in the state's RAM, for a
    film's `LEGAIA_SEAT_RETURN_FOG_LIVE`. Only the field's render walk writes
    the word, so the first pass back in the field compares the count the last
    field pass left with the cap: a state whose fight a capture script forced
    before the mist rose holds `0`, and that pass seats its sheets. A harness
    seat."""
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    return ram_u32(ram, 0x8007BCA8) if ram else None


def state_key(ram: bytes) -> tuple[int, int] | None:
    """The action SM's `(state, module phase)` in a state's RAM: the battle
    context's `ctx[+0x07]` and `ctx[+0x279]`. `None` without a context."""
    ctx = ram_u32(ram, 0x8007BD24)
    if not (RAM_BASE <= ctx < RAM_TOP - 0x400):
        return None
    off = ctx - RAM_BASE
    return ram[off + 0x07], ram[off + 0x279]


def row_frames(rows: list[dict]) -> list[tuple]:
    """`(first row, last row, next frame's first row)` of each frame."""
    frames, first, last = [], None, None
    for r in rows + [None]:
        if last is not None and (r is None or r["frame"] != last["frame"]):
            frames.append((first, last, r))
            first = None
        if r is not None and first is None:
            first = r
        last = r
    return frames


def frame_step_rows(rows: list[dict], state_word: int | None = None,
                    key: tuple[int, int] | None = None,
                    poses: dict[int, tuple] | None = None) -> str:
    """The step track's lines off `meta.csv` rows ([`retail_step_track`]).

    A recording that opens on a state's own instant can open on a frame whose
    pass ran before the first row. Where no `rand()` draw lands between the
    state and the recording (every battle pass makes the frame driver's
    discarded draw, `FUN_80046A20`), that pass is not the engine's: the
    first frame shows the state's own seed word (`state_word`) throughout,
    its step belongs to no pass the engine runs from the gate, and it is
    left out. Lip King's Kiss of Death otherwise ran its first arm-1 pass on
    the leftover frame's step `3` and arm 1 a pass long.

    Where the first frame's word differs from the state's, that frame's pass
    drew between the state and the recording, the engine runs it from the
    gate (its first pass draws onto the first row's word), and the frame
    stays, however many rows it holds. `battle_garmel_zenoir_fire_claw_mid_cast`
    opens on such a one-row frame: dropped, every later pass of the film ran
    the step of the frame after retail's, the projectile flew a step-`3`
    pass where retail's flew a step-`2` one, and its trail stood `29` units
    along (`0x2B` `.883`, `.973` with the frame kept). Grand Claw's two-row
    frame is the same pass: dropped, `0x2B` handed its first step `4` a pass
    early and the film read `.967`, kept `.999`. A strike state's frame is
    the same again: `battle_retona_king_frog_strike`'s state holds the
    walk's cursor `168` and its first row `192`, and dropped, the walk's
    step-`4` passes ran a pass early (`.958`, kept `.982`).

    That pass opened on the state's instant, so it is keyed on the state's
    own key (`key`, off its RAM), not the first row's, which already holds
    the state the pass left: a strike state's first pass leaves `0x1E` for
    `0x1F`, a capture band's leaves phase `0` for `1`, and keyed on the row
    the kept step went to the pass after it (`tunnelb_mush_mush_strike`
    `.960` to `.905`, Kiss of Death `.994` to `.895`).

    The first row can be read inside that pass, between two of its draws, and
    the word then moves on the second row with no pass behind it
    ([`_one_pass`]): Lip Kid's Kiss of Death keyed its kept step on arm `1`
    and ran the close-up's second pass on `3` for retail's `4` (`.890`, `.997`
    rekeyed)."""
    frames = row_frames(rows)
    over = over_vsyncs(rows, frames)
    walls = wall_vsyncs(rows, frames, over)
    marks = [(f" over={n}" if n else "") + (f" wall={w}" if w else "") + "\n" for n, w in zip(over, walls)]
    lines = [_step_row(f, l)[:-1] + m for (f, l, _), m in zip(frames, marks)]
    if frames and frames[0][2] is not None and "rand" in frames[0][0]:
        f0, _, nxt = frames[0]
        run0 = [r for r in rows if r["frame"] == f0["frame"]]
        drew_before = state_word is not None and int(f0["rand"]) & 0xFFFFFFFF != state_word
        if all(r["rand"] == nxt["rand"] for r in run0) or (drew_before and _one_pass(run0, frames[1][1], poses or {})):
            if not drew_before:
                lines = lines[1:]
            elif key is not None:
                st7, phase = key
                lines[0] = _step_row({"st7": st7, "phase": phase}, frames[0][1])[:-1] + marks[0]
    return "".join(lines)


def _one_pass(run: list[dict], after: dict, poses: dict[int, tuple]) -> bool:
    """Whether the rows `run` of a recording's first frame hold one pass
    whose draws the first row caught halfway: the word moves on the second row
    alone, over one state, one phase and one camera pose, while the camera
    does move by `after`, the next frame's last row."""
    pose = poses.get(int(run[0]["vsync"]))
    return (pose is not None
            and len({r["rand"] for r in run[1:]}) == 1
            and all(r[k] == run[0][k] for r in run for k in ("st7", "phase"))
            and all(poses.get(int(r["vsync"])) == pose for r in run)
            and poses.get(int(after["vsync"])) != pose)


def _retail_poses(out: Path) -> dict[int, tuple]:
    """Each row's live camera off the recording's `cam.csv`."""
    try:
        with open(out / "retail" / "cam.csv") as f:
            return {int(r["vsync"]): tuple(r[k] for k in ("pitch", "yaw", "try", "trz"))
                    for r in csv.DictReader(f)}
    except (OSError, KeyError, ValueError):
        return {}


def retail_rand_track(out: Path) -> str:
    """`state phase word` per retail frame inside the module bands, for
    `LEGAIA_CAST_RAND_TRACK`: the BIOS rand() seed word on the frame's last
    row, which the next frame's pass draws from, keyed as the step track keys
    a frame. The key the recording opens on is left out: the capture's
    instant falls inside it, so its first frames are not the band's.

    The summon flash `0x34` ahead of the band is in the track too, keyed on
    phase `0`: the pass that leaves it opens there and runs the module's
    arm 0 in the same pass, and arm 0 is where a verdict module draws its
    roll (Aluru's `rand() % (0x11 - level)`, Nighto's). The flash runs a
    fixed count of passes on both sides, so its ordinals pair."""
    lines, last, first_key = [], None, None
    with open(out / "retail" / "meta.csv") as f:
        rows = list(csv.DictReader(f))
    if not rows or not rows[0].get("rand"):
        return ""
    for r in rows + [None]:
        if last is not None and (r is None or r["frame"] != last["frame"]):
            st7 = int(last["st7"])
            if st7 in (0x34, 0x35, 0x36, 0x70):
                key = (st7, 0 if st7 == 0x34 else int(last["phase"]))
                if first_key is None:
                    first_key = key
                if key != first_key:
                    lines.append(f"{key[0]} {key[1]} {int(last['rand'])}\n")
        if r is not None and first_key is None and int(r["st7"]) not in (0x34, 0x35, 0x36, 0x70):
            first_key = (-1, -1)
        last = r
    return "".join(lines)


def _step_row(first: dict, last: dict) -> str:
    st7 = int(first["st7"])
    phase = int(first["phase"]) if st7 in (0x35, 0x36, 0x70) else 0
    return f"{st7} {phase} {last['step']}\n"


def traced_hit_words(out: Path) -> list[str] | None:
    """The seed word each melee hit of the first action drew from, off a
    `--hit-trace` recording's `hits.csv`, in order and untimed, or `None`
    without one. The probe reads the word at the head of the strike kernel's
    hit body (`0x801EC5A8`), ahead of the block roll, so a blocked or missed
    swing has its word as well as a landed one: the list is every hit the
    kernel resolved, and the n-th word goes to the engine's n-th hit.

    A word carries no vsync. The recording's vsyncs count retail's slow
    frames, which the engine's display clock does not run on its default
    frame law, so a timed word drifts off its hit:
    `battle_jou_party_vahn_chain_open` runs state `0x1E` over ten slow frames
    (`+40` vsyncs) and the engine reached Charging Scorch `34` frames ahead of
    its word's vsync, past the slack, and rolled `906` on its own stream where
    retail's word rolls `958`. Rows stop where the meta's first HP-bar settle
    (`0x51`) begins, as the burst reading does."""
    path = out / "retail" / "hits.csv"
    if not path.exists():
        return None
    settle = None
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            if int(r["st7"]) == 0x51:
                settle = int(r["vsync"])
                break
    words = []
    with open(path) as f:
        for r in csv.DictReader(f):
            v = int(r["vsync"])
            if settle is not None and v >= settle:
                break
            words.append(str(int(r["seed"]) & 0xFFFFFFFF))
    return words


def retail_track_coins(out: Path, cast: int | None = None) -> list[str]:
    """The attack camera's track coin `ctx[+0x26D]` through the recording, as
    `coin@vsync` change points (the first row's value first). Retail draws it
    `rand() % 2` at every commit of a clip whose `+0x87` byte is set
    (`FUN_8004E13C`, `0x8004E2BC..0x8004E2DC`); a re-draw onto the same value
    leaves no change point and needs none. Empty for a recording made before
    the probe wrote the `coin` column.

    A change point's time is the recording's game clock, not its vsync: each
    frame counts the step it drains by however many vsyncs it ran over, as
    the pairing's `retail game` column counts it. The engine's display clock
    runs a frame's step and not retail's slow vsyncs, so on the vsync a Super
    Art's slow frames put the change tens of frames behind the engine's commit:
    `battle_jou_party_gala_super_ironhead_super_open` draws `1` at vsync `320`
    (game clock `264`), the engine's `+0x87` commit read the `0` before it, and
    the finale filmed the other column.

    `cast`: the vsync the cast begins on, for a film whose engine side opens
    there and not on the recording's first row. The value standing then is the
    first point and the later ones are counted from it."""
    pts, prev, base = [], None, 0
    with open(out / "retail" / "meta.csv") as f:
        rows = list(csv.DictReader(f))
    for r, game in zip(rows, game_clock(rows)):
        c = r.get("coin")
        if c is None or c == "":
            return []
        if cast is not None and int(r["vsync"]) < cast:
            base = game
            continue
        c = int(c) & 1
        if c != prev:
            pts.append(f"{c}@{game - base}")
            prev = c
    return pts


def retail_yaw_coins(out: Path) -> list[str]:
    """The swing camera's yaw-seed coins through the recording, in order. The
    value-2 arm of `FUN_8004E13C` (`0x8004E254..0x8004E2B4`) re-seeds the yaw
    counter `ctx[+0x6DA] = (rand() % 2) * 0x800 + 0x280` at a party attacker's
    commit of a clip whose `+0x87` byte is `2`, a Super Art finisher's first.
    The counter climbs by `4` or `5` a pass, so a re-seed reads as a row
    standing within a pass of `0x280` or `0xA80` that the row before it did
    not lead up to. Empty for a recording without the `c6da` column."""
    coins, prev = [], None
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            v = r.get("c6da")
            if v is None or v == "":
                return []
            v = int(v)
            if prev is not None and not 0 <= v - prev <= 8:
                for coin, seed in ((0, 0x280), (1, 0xA80)):
                    if 0 <= v - seed <= 8:
                        coins.append(str(coin))
            prev = v
    return coins


def game_clock(rows: list[dict]) -> list[int]:
    """Each `meta.csv` row's time on the recording's game clock, from `1` on
    the first row: a frame (one value of the `frame` column) advances it by
    its step (the frame's last row) and no further, so a slow frame's extra
    vsyncs hold it. A recording without the columns is its own vsyncs."""
    if not rows or "frame" not in rows[0] or "step" not in rows[0]:
        return [int(r["vsync"]) for r in rows]
    step_of = {}
    for r in rows:
        step_of[r["frame"]] = max(1, int(r["step"] or 1))
    out, base, cur, into = [], 1, None, 0
    for r in rows:
        if r["frame"] != cur:
            if cur is not None:
                base += step_of[cur]
            cur, into = r["frame"], 0
        out.append(base + min(into, step_of[cur] - 1))
        into += 1
    return out


def retail_hit_words(out: Path) -> list[str]:
    """The seed word retail held going into each melee hit of a `--physical`
    recording's first action, as `word@vsync`. A hit's spark burst makes its
    frame draw tens of times where any other frame draws once or twice, so the
    frame is read off the distance between two rows' words on the BIOS
    generator. The word steps on once, for the frame driver's discard
    (`0x80046D2C`) ahead of the hit. A blocked or missed swing draws no burst
    and leaves no word, so each word carries its vsync and the engine hands it
    to the hit nearest that time."""
    traced = traced_hit_words(out)
    if traced is not None:
        return traced
    step = lambda w: (w * 0x41C64E6D + 0x3039) & 0xFFFFFFFF
    words, prev, settled = [], None, False
    with open(out / "retail" / "meta.csv") as f:
        for r in csv.DictReader(f):
            st7 = int(r["st7"])
            if settled and st7 != 0x51:
                break
            settled = settled or st7 == 0x51
            w = int(r["rand"])
            if prev is not None and w != prev:
                s, n = prev, 0
                while s != w and n < 256:
                    s, n = step(s), n + 1
                if HIT_FRAME_DRAWS <= n < 256 and not settled:
                    words.append(f"{step(prev)}@{r['vsync']}")
            prev = w
    return words


# What the engine prints when a recording reached its end: the recorder's own,
# or the deadline's for an action that never settles (a run, a boss's change
# of form).
RECORDED = ("[ok] cast sequence:", "capture at tick ")


def run_engine(a, out: Path) -> bool:
    """Record the engine side. A `--physical` film whose child carries the
    still's pin to the default step (`LEGAIA_BATTLE_PARTY_STEP=0`) drops it,
    and falls back to it when the drop loses the gate: the seed found the
    round on the pin, and on the party's step the replay can draw another
    (`battle_taiku_topaz_strike`'s Topaz picks seat 0 where the drive waits
    for seat 2, and the film ran to its deadline with no frame). Kept for
    every pinned strike film the pin costs image (the 13 that reach their
    gate without it read a mean `.978` without and `.917` with), so it is the
    fallback and not the rule. `engine-pin.txt` remembers a film that needed
    it, so a re-run goes there first."""
    spare = out / "engine-spare.txt"
    a.spare_party = spare.exists()
    ok = record_engine_pinned(a, out)
    if ok and a.physical and not a.spare_party and target_struck_down(out):
        print("[engine] the party art's target fell in the lead-in; replaying with the other members on Spirit")
        a.spare_party = True
        ok = record_engine_pinned(a, out)
        if ok:
            spare.write_text("spare\n")
    return ok


def record_engine_pinned(a, out: Path) -> bool:
    marker = out / "engine-pin.txt"
    order = [True, False] if marker.exists() else [False, True]
    for n, keep_pin in enumerate(order):
        ok, frames, pinned = record_engine(a, out, keep_pin)
        if not ok or frames or not (a.physical and pinned) or n == 1:
            if ok and frames and keep_pin and pinned:
                marker.write_text("LEGAIA_BATTLE_PARTY_STEP=0\n")
            elif ok and frames:
                marker.unlink(missing_ok=True)
            return ok
        print("[engine] no frame: the gate was not met "
              + ("on the still's pin to the default step; replaying on the party's step" if keep_pin
                 else "on the party's step; replaying on the still's pin to the default step"))
    return False


def target_struck_down(out: Path) -> bool:
    """Whether a party film's engine side opened on another target than the
    recording's: the replay's lead-in plays the capture's rounds on plain
    Attacks, and where retail's members sat rounds out on Spirit (a harvest's
    opening rounds) the replay's swings can kill the monster the capture
    holds standing, so the acting seat's art lands on the next one
    (`jou_gala_heavens_drop_strike_h6`: Gala on slot 4, retail's on slot 3).
    Read on the two sides' first body rows: the target's live pair more
    than a body's width apart."""
    try:
        with open(out / "retail" / "body.csv", newline="") as f:
            r = next(csv.DictReader(f), None)
        with open(out / "engine" / "body.csv", newline="") as f:
            e = next(csv.DictReader(f), None)
        if not r or not e or int(r["acting"]) >= 3:
            return False
        dx = int(r["tlx"]) - int(e["tlx"])
        dz = int(r["tlz"]) - int(e["tlz"])
        return dx * dx + dz * dz > 128 * 128
    except (OSError, KeyError, ValueError):
        return False


def recording_first_state(out: Path) -> int | None:
    """The action state `ctx[7]` on the retail recording's first row."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            row = next(csv.DictReader(f), None)
        return int(row["st7"]) if row else None
    except (OSError, KeyError, ValueError):
        return None


def recording_first_vsync(out: Path) -> int | None:
    """The vsync of the retail recording's first row, counted from the state's
    instant (the probe's inject)."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            row = next(csv.DictReader(f), None)
        return int(row["vsync"]) if row else None
    except (OSError, KeyError, ValueError):
        return None


# The action states a fight's own intro and a turn's pick pass through.
PRE_CAST_STATES = frozenset({0x00, 0x0A, 0x0B, 0x0C})
# The states that close an action. A recording that waits for its actor's turn
# opens on them, ahead of the pick.
ACTION_END_STATES = frozenset({0x50, 0x51, 0x5A})


def pre_cast_lead(out: Path) -> tuple[int, int, int] | None:
    """`(state, vsyncs, shortest step)` of the passes a recording runs from its
    state's instant to the pass that opens its first action state, for a state
    saved ahead of the cast; `None` for any other, one whose recording's first
    whole pass is already the action's included.

    The step track's rows are the passes after the state's own instant, each
    under the state it opens on: the last row before the action state is the
    pass that sets it, on which the engine lands the rects ahead of its own
    rolls, and the rows before that one are the lead.

    A recording that waited for its actor's turn opens on the end of the action
    before it. The engine's film reaches that state only after its cast, so the
    seed would hold the page still through the whole cast. Its lead is the
    vsync of the pass that sets the action state, counted from the state."""
    first = recording_first_state(out)
    if first in ACTION_END_STATES:
        return turn_wait_lead(out)
    if first not in PRE_CAST_STATES:
        return None
    rows = [line.split() for line in retail_step_track(out).splitlines()]
    rows = [r for r in rows if len(r) >= 3 and r[0].isdigit()]
    at = next((i for i, r in enumerate(rows) if int(r[0]) not in PRE_CAST_STATES), None)
    if not at:
        return None
    steps = [int(r[2]) for r in rows[: at - 1]]
    return int(rows[at][0]), sum(steps), min(steps, default=2)


def turn_wait_lead(out: Path) -> tuple[int, int, int] | None:
    """[`pre_cast_lead`] of a recording that opens on the end of the action
    before its cast; `None` when no pick follows."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            rows = [(int(r["vsync"]), int(r["st7"]), int(r["step"])) for r in csv.DictReader(f)]
    except (OSError, KeyError, ValueError):
        return None
    lead_in = PRE_CAST_STATES | ACTION_END_STATES
    at = next((i for i, r in enumerate(rows) if r[1] not in lead_in), None)
    if not at or rows[at - 1][1] not in PRE_CAST_STATES:
        return None
    vsync, state, step = rows[at]
    return state, vsync - step, max(step, 1)


def recording_first_step(out: Path) -> int | None:
    """The frame step `0x1F800393` on the recording's first row."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            row = next(csv.DictReader(f), None)
        return int(row["step"]) if row and int(row["step"]) > 0 else None
    except (OSError, KeyError, ValueError):
        return None


def recording_step_at(out: Path, vsync: int) -> int:
    """The frame step `0x1F800393` on the recording's row for `vsync`, or 0."""
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            return next((int(r["step"]) for r in csv.DictReader(f) if int(r["vsync"]) == vsync), 0)
    except (OSError, KeyError, ValueError):
        return 0


def cast_ram_of(out: Path, cast: int, beside: str | None) -> bytes:
    """The recording's RAM image at its cast begin, or `b""`.

    `beside` (`--cast-ram`) names another capture of the same state, taken
    with `LEGAIA_RAM_AT=0`, for a recording that holds no image. It counts only
    while its rows up to the cast begin are the recording's own: taking an image
    can move a later pass by a vsync, but not one ahead of it."""
    name = f"ram_{cast:05d}.bin"
    try:
        return (out / "retail" / name).read_bytes()
    except OSError:
        if not beside:
            return b""

    def opening(d: Path) -> list[tuple[str, ...]]:
        with open(d / "meta.csv", newline="") as f:
            return [(r["vsync"], r["frame"], r["step"], r["rand"]) for r in csv.DictReader(f)
                    if int(r["vsync"]) <= cast]

    d = Path(beside)
    d = d if d.is_absolute() else REPO / d
    try:
        if opening(d) != opening(out / "retail"):
            print(f"[engine] --cast-ram {d}: not this recording's opening, ignored")
            return b""
        return (d / name).read_bytes()
    except (OSError, KeyError, ValueError):
        print(f"[engine] --cast-ram {d}: no image of vsync {cast}, ignored")
        return b""


# The ailments a bar seed carries (`bar_seeds::seedable_status_bits`).
SEEDED_AILMENTS = 0x1C7F
# A monster's Confuse group, which goes with its seat's seed for the film's
# gate (`bar_seeds::reseat_bar_status`); a member's is Rage's, raised each tick.
MONSTER_CONFUSE = 0x0380


def bars_with_status(bars: str, ram: bytes, party: int) -> str:
    """`LEGAIA_BATTLE_BARS` with each living seat's ailments (`+0x16E`) as the
    RAM image at the cast begin holds them.

    The turns a recording plays between its state and the cast can raise or
    cure one: `tunnelb_approach_m024_07_death_m024`'s Mush Mush curse Vahn,
    and a cursed seat's idle advances at half rate (`FUN_80047430`'s
    `andi 0x1000`). A harness seat."""
    def seated(e: str) -> str:
        f = e.split(":")
        slot = int(f[0])
        if slot >= 129 or int(f[1]) <= 0:
            return e
        pool = slot if slot < party else 3 + slot - party
        actor = ram_u32(ram, 0x801C9370 + 4 * pool)
        if not 0x80000000 <= actor < 0x80200000 - 0x170:
            return e
        word = ram_u32(ram, actor + 0x16E) & (SEEDED_AILMENTS | (MONSTER_CONFUSE if slot >= party else 0))
        f = [t for i, t in enumerate(f) if i < 3 or not re.fullmatch(r"s[0-9a-f]+", t)]
        if word:
            at = next((i for i, t in enumerate(f) if i >= 3 and t[:1] in "kmngvpl"), len(f))
            f.insert(at, f"s{word:x}")
        return ":".join(f)
    return ",".join(seated(e) for e in bars.split(","))


# The texture rect the Mystic Shield's scroller rolls (`0x80078720`): x, y, w, h.
MYSTIC_SHIELD_PAGE = (0x180, 0x100, 0x20, 0xFF)


def holds_shield_page_alone(rects: str) -> bool:
    """Whether a `LEGAIA_SEAT_VRAM_RECTS` file is the Mystic Shield's page and nothing else."""
    x, y, w, h = MYSTIC_SHIELD_PAGE
    try:
        b = Path(rects).read_bytes() if rects else b""
    except OSError:
        return False
    return len(b) == 8 + 2 * w * h and struct.unpack_from("<4H", b) == (x, y, w, h)


def raised_shield_seat(out: Path, cast: int, ram: bytes) -> dict[str, str]:
    """Cort's Mystic Shield raised between the state and the recording's cast:
    the seed `retail-compare` gives a state that already holds one, with the
    scroller's page off the VRAM of the emulator state beside the RAM image
    (`LEGAIA_RAM_AT=0`). `{}` with the shield word `_DAT_8007BD84` null, or no
    such state. The image stands past the roll of the pass that opened the
    cast, a row a vsync, and the engine lands the page ahead of its own pass's
    roll, so the page goes in that pass's step back. A harness seat."""
    if not ram or not ram_u32(ram, 0x8007BD84):
        return {}
    sys.path.insert(0, str(REPO / "scripts/pcsx-redux"))
    import sstate_vram
    try:
        image = (out / "retail" / f"state_{cast:05d}.rawsstate").read_bytes()
    except OSError:
        return {}
    lo = sstate_vram.find(image, 0, len(image), 0)
    if lo is None:
        return {}
    x, y, w, h = MYSTIC_SHIELD_PAGE
    rows = [image[lo + 2 * (1024 * (y + r) + x):][:2 * w] for r in range(h)]
    back = recording_step_at(out, cast)
    rows = rows[-back:] + rows[:-back] if back else rows
    path = out / "shield.vrect.bin"
    path.write_bytes(struct.pack("<4H", x, y, w, h) + b"".join(rows))
    return {"LEGAIA_BATTLE_MYSTIC_SHIELD": "1", "LEGAIA_SEAT_VRAM_RECTS": str(path),
            "LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION": "1", "LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE": str(0x28)}


def recording_cast_backdrop_yaw(out: Path, beside: str | None = None, *, image: bool = True) -> int | None:
    """The backdrop's slot-1 angle in retail's RAM at the cast begin.

    `0x800891D2` winds `step >> 1` a battle pass from boot while the stage
    keeps object 1 (`0x8007B64B`; `garmel`'s cave mist, `nilboa`'s horizon
    ribbon), so a `--monster-pick` recording that plays rounds to its pick
    meets the cast on another angle than the state's: Zenoir's Fire Claw from
    `battle_garmel_zenoir_strike` opens on `942` where the state held `403`.
    Read off the recording's RAM image at the cast begin (`LEGAIA_RAM_AT=0`,
    `ram_<cast>.bin`). The film pairs its two sides on their game clocks, so the
    two passes a display lags the RAM by, which a still takes off
    (`displayed_backdrop_slot_1_yaw`), are in the pairing already: taken off here
    as well, every ribbon quad stood that far round. Retail's packets read it: the
    ribbon of a step-`3` film fits `2` units past the seat less the lag, a
    step-`4` film's `4`.

    A `--physical` film (`image=False`) opens on the state's own instant. Its
    image is written later in the same vsync, and can hold the next pass's wind
    already (`battle_taiku_puera_strike`: `6886` under the row's frame counter,
    the state `6885`), so it takes the state's angle, as below.

    A recording with no such image winds the state's own angle on to the
    cast begin ([`wound_state_backdrop_yaw`]). `None` on a stage that drops
    the object, or when neither can be read.
    """
    done = read_kv(out / "retail" / "done.txt")
    try:
        cast = int(done["cast"])
    except (KeyError, ValueError):
        return None
    ram = cast_ram_of(out, cast, beside) if image else b""
    if len(ram) >= 0x0020_0000:
        if ram[0x7B64B] == 0:
            return None
        return int.from_bytes(ram[0x891D2:0x891D4], "little")
    yaw = wound_state_backdrop_yaw(out, cast)
    if yaw is None:
        return None
    return (yaw - opening_pass_wind(out, cast)) & 0xFFFF


def ram_effect_pool(ram: bytes) -> tuple[str, str] | None:
    """The live effect pool of a RAM image, as `LEGAIA_SEAT_EFFECT_CHILDREN` and
    `LEGAIA_SEAT_EFFECT_MASTERS` spell it (`engine-capture`'s `effect_children.rs`).

    The pool head hangs off `0x8007BD30`: the batch table at `+0x08`, the script
    table at `+0x0C`, `0x80` children of `0x20` bytes from `+0x10` and `0x20`
    masters of `0x1C` from `+0x1010`. A child's or a master's id is the place of
    its record in the table its cursor points into."""
    base = ram_u32(ram, 0x8007BD30)

    def inside(p: int) -> bool:
        return RAM_BASE <= p < RAM_BASE + 0x0020_0000 - 0x1390
    tables = [ram_u32(ram, base + k) for k in (0x08, 0x0C)] if inside(base) else [0]
    if not all(map(inside, tables)):
        return None
    batches, scripts = [[ram_u32(ram, t + 4 * i) for i in range(0x100)] for t in tables]
    children, masters = [], []
    for slot in range(0x80):
        c = base - RAM_BASE + 0x10 + 0x20 * slot
        count, mirror, cursor, wait, vx, vy, vz = struct.unpack_from("<4B3h", ram, c)
        x, y, z = struct.unpack_from("<3i", ram, c + 0x0C)
        entry = ram_u32(ram, RAM_BASE + c + 0x1C) - (2 + 6 * cursor)
        if count and entry in batches:
            children.append(":".join(map(str, (batches.index(entry), count, cursor, wait, mirror, x, y, z, vx, vy, vz))))
    for slot in range(0x20):
        m = base - RAM_BASE + 0x1010 + 0x1C * slot
        # `+0x14` is a word no retail code writes; the record pointer is `+0x18`.
        count, flags, cursor, wait, angle, _, x, y, z, _, then = struct.unpack_from("<4B2H4iI", ram, m)
        script = then - (4 + 14 * cursor)
        if not count or script not in scripts:
            continue
        legs = [struct.unpack_from("<hhh", ram, script - RAM_BASE + 6 + 14 * k)[::2] for k in range(count)] if flags & 1 else []
        masters.append(":".join(map(str, (scripts.index(script), count, flags, cursor, wait, angle & 0xFFF, x, y, z)))
                       + "".join(f"/{u},{v}" for u, v in legs))
    return ";".join(children), ";".join(masters)


def cast_effect_pool(out: Path, beside: str | None) -> tuple[str, str] | None:
    """Retail's effect pool at the cast begin, off the RAM image taken there. A
    `--monster-pick` recording plays rounds between its state and the cast, and
    the dust of the last strike still hangs where the cast opens."""
    try:
        cast = int(read_kv(out / "retail" / "done.txt")["cast"])
    except (KeyError, ValueError):
        return None
    ram = cast_ram_of(out, cast, beside)
    return ram_effect_pool(ram) if len(ram) >= 0x0020_0000 else None


def opening_pass_wind(out: Path, cast: int) -> int:
    """The wind the state's RAM holds of a pass the film runs again.

    A film that begins in its recording's first pass replays the pass that row
    stands in. Where the row opens that pass - its frame count lasts the whole
    step - and the RAM has wound the backdrop for it already, so does the engine:
    `map01_frog_strike`'s ribbon packets fit one unit short of the RAM's angle
    from its first frame on, where a film that opens inside a pass fits it.

    The RAM holds that wind when the state was saved before the pass began (its
    frame counter `gp+0x480` one short of the row's, which
    [`wound_state_backdrop_yaw`] winds on), or inside it past the frame driver's
    head-of-pass `rand()` draw, which the wind follows (the state's seed word
    `0x80009010` already the row's). A state saved inside the pass ahead of that
    draw has not wound it: a heavy pass's work runs past its first vsync, and
    `_w75-s3/nova_scythe`'s RAM images read the counter turned at vsync `93` and
    the angle at `95`. Taken off there too, the step-`3` and step-`4` capture
    films stood their horizon mist a pass round (`korb2_aluru_cannon` `.9523`
    against `.9958`).

    A state saved before the pass can also show the turned counter on the recording's
    first row and hold it `step + 1` rows: the row is the vsync the state was taken in,
    ahead of the pass's own `step`. Its RAM holds the frame before (`gp+0x480` one
    short), so the angle is wound on for the pass and the pass taken back off as above:
    `kor_gaza_166_astral_wave` (step `4`, frame `268` in the RAM, `269` on five rows)
    read `.9482` with the pass left on and `.9841` with it off.

    The first row need not hold the counter `step + 1` rows: `uru2_nurga_glare` (step `4`,
    frame `145` in the RAM, `146` on three rows) holds the row's own seed word, so the
    state stands ahead of the pass's head draw and its wind alike. With the pass left on
    its horizon mist stood two units round and the film read `.9666`; taken off, `.9986`.

    A state inside the pass can hold the first row's seed word and still stand ahead of
    the head draw, when the draw lands after that row: `tunnela_mad_bird_strike`'s word
    moves on its second row under the same counter, its RAM has not wound the pass, and
    its mist fits the RAM's angle (`.9998` against `.9892` a unit short).
    """
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            rows = [(int(r["vsync"]), int(r["frame"]), int(r["step"]), int(r["rand"]))
                    for r in csv.DictReader(f)]
    except (OSError, KeyError, ValueError):
        return 0
    # The film replays the pass its begin row stands in, and the row need not be the
    # recording's first: `map01_gomboo_steal` begins on row `3`, the head draw of the
    # pass whose counter turned on row `1`, and its horizon mist fits one unit short of
    # the wound angle (`.9846` -> `.9988`). A begin row in a later pass replays none of
    # the passes the state's RAM holds.
    begin = next((f for v, f, _, _ in rows if v == cast), None)
    if not rows or begin != rows[0][1]:
        return 0
    step = rows[0][2]
    held = sum(1 for _, frame, _, _ in rows[: step + 1] if frame == rows[0][1])
    ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
    # A state saved before the pass: the first row reads the turned counter a vsync ahead
    # of the pass's own `step`, and `wound_state_backdrop_yaw` has wound the pass on.
    if held == step + 1 and ram is not None and ram_u32(ram, 0x8007B798) + 1 == rows[0][1]:
        return step >> 1
    # Saved before the pass and ahead of its head draw too (the RAM's seed word still the
    # row's): whatever the rows hold the counter for, the RAM has not wound the pass.
    if ram is not None and ram_u32(ram, 0x8007B798) + 1 == rows[0][1] \
            and ram_u32(ram, 0x80009010) == rows[0][3]:
        return step >> 1
    if held != step:
        return 0
    if ram is not None and ram_u32(ram, 0x8007B798) == rows[0][1] \
            and ram_u32(ram, 0x80009010) != rows[0][3]:
        return 0
    # Saved inside the pass with the row's seed word: past the head draw, or still ahead
    # of it. The rows tell: a word that moves on under the same counter is the head draw.
    if ram is not None and ram_u32(ram, 0x8007B798) == rows[0][1] \
            and any(f == rows[0][1] and r != rows[0][3] for _, f, _, r in rows[1:held]):
        return 0
    return step >> 1


def wound_state_backdrop_yaw(out: Path, cast: int) -> int | None:
    """The slot-1 angle `0x800891D2` at vsync `cast`, wound on from the
    state's RAM: `step >> 1` for every battle pass the main loop's frame
    counter `gp+0x480` (`0x8007B798`, the recording's `frame` column) counts
    between the state's instant and the cast begin. The passes ahead of the
    recording's first row (the probe's inject) take that row's step.

    The spell films inject `87` vsyncs past their state and begin `6` later,
    so the state's own angle stood some thirty units behind retail's through
    the whole cast: `gaza2_card_pre_neo_star_slash` holds `563` at frame `507`,
    the inject row reads frame `536`, and a RAM image `1146` vsyncs on reads
    `883`, the wound `594` plus the `289` its passes add. A harness seat.
    """
    manifest = read_kv(out / "retail" / "manifest.txt")
    ram = state_ram(manifest.get("sstate", ""))
    if ram is None or ram[0x7B64B] == 0:
        return None
    yaw = int.from_bytes(ram[0x891D2:0x891D4], "little")
    frame = ram_u32(ram, 0x8007B798)
    try:
        with open(out / "retail" / "meta.csv", newline="") as f:
            rows = [(int(r["vsync"]), int(r["frame"]), int(r["step"])) for r in csv.DictReader(f)]
    except (OSError, KeyError, ValueError):
        return None
    if not rows or rows[0][1] < frame:
        return None
    yaw += (rows[0][1] - frame) * (rows[0][2] >> 1)
    prev = rows[0][1]
    for vsync, f, step in rows[1:]:
        if vsync > cast:
            break
        if f != prev:
            yaw += step >> 1
            prev = f
    return yaw & 0xFFFF


def record_engine(a, out: Path, keep_pin: bool) -> tuple[bool, int, bool]:
    """One engine recording: `(ran, frames, the child carried the step pin)`."""
    kept = child_cmd(a, out)
    if kept is None:
        return False, 0, False
    toks = shlex.split(kept.read_text())
    assert toks[0] == "cd" and toks[2] == "&&", f"unexpected child command shape in {kept}"
    work = Path(toks[1])
    rest = toks[3:]
    env = dict(os.environ)
    i = 0
    child_inflight = None
    keep = set(PHYSICAL_KEEP_ENV) if a.physical else set()
    pinned = any(t == "LEGAIA_BATTLE_PARTY_STEP=0" for t in rest)
    if a.physical and keep_pin:
        keep.add("LEGAIA_BATTLE_PARTY_STEP")
    while i < len(rest) and "=" in rest[i] and not rest[i].startswith("/"):
        k, v = rest[i].split("=", 1)
        if k == "LEGAIA_BATTLE_INFLIGHT":
            child_inflight = v
        # A physical recording walks the state's own pad path to the strike.
        if k not in DROP_ENV or k in keep:
            env[k] = v
        i += 1
    args = rest[i + 1:]
    # The lead-in holds: the rounds the replay plays to its gate run the
    # default overrun and the action-state table, and the census and the span
    # law (on by default) take over where the film starts. Under them the
    # lead-in re-deals: Warhalf's replay won its fight before its gate. A
    # harness seat; `--engine-env` overrides any. The battle voice's seek is
    # held the same way: the wait ahead of an action is part of the frame grid
    # the replay's rounds are dealt on.
    env.setdefault("LEGAIA_LEADIN_TABLE_COST", "1")
    env.setdefault("LEGAIA_LEADIN_SPAN_LAW", "1")
    env.setdefault("LEGAIA_LEADIN_SEEK", "1")
    # The still stands a seat on the displayed frame's pair; a film runs on
    # from the gate on the RAM's clip cursors, so a physical recording stands
    # it on the RAM's pair (`LEGAIA_BATTLE_GROUND_SNAP_RAM`, which the child
    # carries only where the two part). A harness seat.
    ram_ground = env.pop("LEGAIA_BATTLE_GROUND_SNAP_RAM", None)
    if a.physical and ram_ground is not None:
        env["LEGAIA_BATTLE_GROUND_SNAP"] = ram_ground
    # The HUD's glides the same way: the still seats each on the elapsed the
    # displayed frame shows, and a film's gate stands on the RAM's, the
    # records as the state holds them (`LEGAIA_SEAT_HUD_GLIDES_RAM`). The
    # engine seats them at the film's gate. A harness seat.
    ram_glides = env.pop("LEGAIA_SEAT_HUD_GLIDES_RAM", None)
    if a.physical and ram_glides is not None:
        env["LEGAIA_SEAT_HUD_GLIDES"] = ram_glides
    # The effect pool the same way: the still seats the displayed frame's
    # children, whose rewind drops every child born inside the display lag,
    # and a film's walker runs on from the RAM's pool
    # (`LEGAIA_SEAT_EFFECT_CHILDREN_RAM`). A harness seat.
    ram_children = env.pop("LEGAIA_SEAT_EFFECT_CHILDREN_RAM", None)
    if a.physical and ram_children is not None:
        env["LEGAIA_SEAT_EFFECT_CHILDREN"] = ram_children
    # ... and the masters the state caught mid-release, whose children the
    # walker seeds after the state with no spawn call
    # (`LEGAIA_SEAT_EFFECT_MASTERS_RAM`). The engine seats the two at the
    # film's gate when the masters' list is set, an empty one (no master
    # live) included, which retires the replay's own. A harness seat.
    ram_masters = env.pop("LEGAIA_SEAT_EFFECT_MASTERS_RAM", "")
    if a.physical and "LEGAIA_SEAT_EFFECT_CHILDREN" in env:
        env["LEGAIA_SEAT_EFFECT_MASTERS"] = ram_masters
    # A spell film begins on the cast, a few passes past the state: its pool is
    # the one of the image at the cast begin, or without one the state's, walked
    # the sweeps retail ran up to there. The walk spawns nothing, where a clip
    # that loops on the way sheds its puff (`deene_garnet_white_shield`). A
    # harness seat.
    if not a.physical and (pool := cast_effect_pool(out, a.cast_ram)) is not None:
        env["LEGAIA_SEAT_EFFECT_CHILDREN"], env["LEGAIA_SEAT_EFFECT_MASTERS"] = pool
        env["LEGAIA_FILM_POOL_SWEEPS"] = "0"
    elif not a.physical and "LEGAIA_SEAT_EFFECT_CHILDREN" in env and (n := sweeps_to_cast(out)) is not None:
        if ram_children is not None:
            env["LEGAIA_SEAT_EFFECT_CHILDREN"] = ram_children
        env["LEGAIA_SEAT_EFFECT_MASTERS"] = ram_masters
        env["LEGAIA_FILM_POOL_SWEEPS"] = str(n)
    # ... and the effect-script table's parts with their program words, the
    # hit rays and sparks of a state saved inside a swing: the replay's burst
    # stands where the replay's own hit landed, on its own age. A state that
    # holds none retires the replay's. A harness seat.
    ram_parts = env.pop("LEGAIA_SEAT_ACTION_FX_PARTS_RAM", "")
    if a.physical:
        env.pop("LEGAIA_SEAT_ACTION_FX_PARTS", None)
        env["LEGAIA_FILM_ACTION_FX_PARTS"] = ram_parts
        # ... and the numerals on the state's ring timers: the replay landed
        # the hit on its own pass, and every draw since stood apart by it.
        # The film's opening frame shows the state's newest pass, whose draw
        # may have been a numeral's last.
        law = popup_law_values(env.get("LEGAIA_SEAT_POPUP_LAW", ""))
        if (popups := state_popup_ring(out, law)) is not None:
            env["LEGAIA_FILM_POPUPS"] = popups
    if a.physical and (ring := state_ghost_ring(out)) is not None:
        env["LEGAIA_DIAG_FILM_GHOST_RING"] = ring
    if a.physical and (ghosts := state_ghosts(out)) is not None:
        env["LEGAIA_FILM_GHOSTS"] = ghosts
    if a.physical and (cue := state_backdrop_cue(out)) is not None:
        env["LEGAIA_FILM_BACKDROP_CUE"] = str(cue)
    # ... and the ambient base the same way: the still's seat
    # (`LEGAIA_BATTLE_AMBIENT_BASE`, the displayed frame's) is stood on every
    # tick the capture's gate holds, which pinned the dim of a monster's magic
    # at its displayed value through the cast's opening state.
    if a.physical and (base := state_ambient_base(out)) is not None:
        env["LEGAIA_FILM_AMBIENT_BASE"] = str(base)
        env.pop("LEGAIA_BATTLE_AMBIENT_BASE", None)
    # A monster strike's drive (`action,<seat>,<state>,3,...`) plays the
    # state's own queue unless the still already steered it: by its own `q`,
    # or by a gate on the first swing's clip and cursor (`k` / `u`), which
    # reaches the phase only on a replay that drew the swing itself. Steered
    # again on top of that gate, `battle_rugi_barra_strike` and
    # `battle_taiku_topaz_strike` never met it and recorded no frame.
    drive = env.get("LEGAIA_BATTLE_DRIVE", "")
    f = drive.split(",")
    clip_gated = any(x[:1] == "k" and x[1:].isdigit() for x in f[4:])
    if (a.physical and len(f) > 3 and f[0] == "action" and f[1].isdigit() and int(f[1]) >= 3
            and f[3] == "3" and not any(x.startswith("q") and len(x) == 33 for x in f)
            and not clip_gated and not a.played_queue
            and (q := state_strike_queue(out))):
        env["LEGAIA_BATTLE_DRIVE"] = f"{drive},q{q}"
    # A party art whose target the replay's lead-in struck down
    # ([`run_engine`]): the other members commit Spirit (the drive's `spare`),
    # so the monster the capture holds standing still stands at the gate.
    if getattr(a, "spare_party", False) and len(f) > 5 and f[0] == "action" and f[1].isdigit() \
            and int(f[1]) < 3:
        f[5] = "1"
        env["LEGAIA_BATTLE_DRIVE"] = ",".join(f)
    # The backdrop's slot-1 angle at the cast begin, off the recording's RAM
    # image there: the child holds the state's until the cast begins, and a
    # recording that played rounds to its pick met the cast on another
    # angle ([`recording_cast_backdrop_yaw`]). A harness seat.
    if "LEGAIA_BATTLE_BACKDROP_YAW" in env and (
            yaw := recording_cast_backdrop_yaw(out, a.cast_ram, image=not a.physical)) is not None:
        env["LEGAIA_BATTLE_BACKDROP_YAW"] = str(yaw)
    # The field picture the battle intro left in the party's texture pages, which
    # a corner texel past a character's atlas reads
    # ([`state_capture_residue`]). A harness seat.
    if (residue := state_capture_residue(out)) is not None:
        env["LEGAIA_SEAT_VRAM_RESIDUE"] = str(residue)
    if "LEGAIA_SEAT_VRAM_RECTS" in env:
        env["LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION"] = "1"
        # The rects are the state's own instant, the recording's first row:
        # they land once on the engine's first pass in that action state,
        # ahead of its rolls, as every retail pass since rolled them
        # (`AmbientFxState::vram_rect_seed_until_state`).
        if (st := recording_first_state(out)) is not None:
            env["LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE"] = str(st)
        # The probe injects into the state some vsyncs after its instant and
        # the recording's first row is that vsync: every one of them rolled
        # retail's scrollers, which the landing rolls the seeded rects on by
        # (`AmbientFxState::vram_rect_seed_lead`). A harness seat.
        if (lead := recording_first_vsync(out)) is not None and lead > 0:
            env["LEGAIA_SEAT_VRAM_RECTS_LEAD"] = str(lead)
        # A state saved ahead of its cast stands on a state the engine's fresh
        # fight passes in its intro too, and landed there the rects rolled
        # through the whole intro. They land on the pass that opens the cast
        # instead, rolled on by the passes the recording runs up to it
        # ([`pre_cast_lead`]).
        if (pre := pre_cast_lead(out)) is not None and not a.physical:
            st, lead, step = pre
            env["LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE"] = str(st)
            env["LEGAIA_SEAT_VRAM_RECTS_LEAD"] = str(lead)
            env["LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP"] = str(step)
        # A `--physical` film opens on the capture's gate, the frame paired
        # with the recording's first row, which a state saved partway into its
        # action state reaches many passes after the engine's first pass in
        # it: the seed holds to the gate and lands there
        # (`AmbientFxState::vram_rect_seed_on_opening`). A harness seat.
        if a.physical:
            env["LEGAIA_SEAT_VRAM_RECTS_ON_OPENING"] = "1"
    # A `--physical` film opens on the state's own instant, so the frame
    # driver's burning-puff accumulator `ctx[+0x328]` is the state's: its low
    # nibble is the phase of the one or two puffs a step-3 pass sheds, which
    # the replay's own fight does not keep. Held until the film begins (lane J
    # harness seat, `LEGAIA_BATTLE_BURN_ACCUM`).
    # ... and the framing prologue's counters, the pitch ramp ctx[+0x26E],
    # its latch +0x26F, the death ramp +0x270 and the close-up accumulator
    # +0x87C: a monster special's dolly frames off the accumulator, and the
    # replay reached the gate on its own passes since the commit that zeroed
    # it (`battle_bylon_gimard_v2_tail_fire_mid_cast`: `72` where the state
    # holds `64`, the first pass a vsync of dolly ahead). A harness seat,
    # LEGAIA_SEAT_ATTACK_CAM.
    if a.physical and "LEGAIA_SEAT_ATTACK_CAM" not in env:
        ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
        if ram:
            ctx = ram_u32(ram, 0x8007BD24)
            if RAM_BASE <= ctx < RAM_TOP - 0x900:
                o = ctx - RAM_BASE
                env["LEGAIA_SEAT_ATTACK_CAM"] = (
                    f"{ram[o + 0x26E]},{ram[o + 0x26F]},{ram[o + 0x270]},{ram_u32(ram, ctx + 0x87C)}")
    if a.physical and "LEGAIA_BATTLE_BURN_ACCUM" not in env:
        ram = state_ram(read_kv(out / "retail" / "manifest.txt").get("sstate", ""))
        if ram:
            ctx = ram_u32(ram, 0x8007BD24)
            if RAM_BASE <= ctx < RAM_TOP - 0x400:
                env["LEGAIA_BATTLE_BURN_ACCUM"] = str(ram_u32(ram, ctx + 0x328) & 0xFFFF)
    # A spell film seats it on the cast's begin, where its recording opens:
    # the state's word wound on by the passes retail ran to the begin
    # (`retail_cast_burn_accum`). Left on the replay's own passes,
    # `retona_viguro_v2_pre_thunder_break`'s accumulator entered the cast on
    # the other half of a step-`3` pair, so every pass of the cast shed one
    # burning puff where retail's shed two and the rest of the stream went to
    # other consumers (`--retail-steps` `.960`, `.994` seated).
    if not a.physical and "LEGAIA_BATTLE_BURN_ACCUM" not in env:
        if (acc := retail_cast_burn_accum(out)) is not None:
            env["LEGAIA_BATTLE_BURN_ACCUM"] = str(acc)
    # The recording's drive is PCSX-Redux's, whose first `summon.dat` slot
    # reads with no seek ahead of it; the engine's modelled drive (mednafen's)
    # holds the side-band stage nine vsyncs longer. A harness seat.
    env.setdefault("LEGAIA_SEAT_SIDEBAND_SEEK", "0")
    # The core that made the recording: a clip's CD polls take slightly less of
    # the time on the recompiler than on the interpreter.
    if retail_on_recompiler(out):
        env.setdefault("LEGAIA_SEAT_RECOMPILER", "1")
    # Its slots also land up to three vsyncs later in some recordings (`119` to
    # `133` vsyncs for four), and the module arm that polls the stage runs a
    # pass more or less for it. Seated on the recording's own fall.
    if not a.physical and (n := retail_sideband_stage_vsyncs(out)) is not None:
        env.setdefault("LEGAIA_SEAT_SIDEBAND_STAGE", str(n))
    # The same drive answers a summon module's voice seeks (the selector's and
    # the module's own) in a couple of vsyncs, where the modelled one holds the
    # seek arm's whole frame `18..31` passes and the poll arm `14..30`, with the
    # fade and the rise spawned before it running on through the poll. A
    # harness seat ([CD-seek waits](docs/tooling/cast-sequence-oracle.md#cd-seek-waits)).
    env.setdefault("LEGAIA_SEAT_DRIVE_SEEK", str(drive_seek_seat(out) or DRIVE_SEEK_DEFAULT))
    # The capture band's `0x6E` poll holds `14..18` vsyncs in the recordings,
    # where the engine holds `14`: on a step-2 fight a vsync or two more is one
    # pass more, one frame-driver `rand()` more, and the module enters on
    # another word than retail's (Megaton Press's rocks, the Koru set). Seated
    # on the recording's own pass count where the film enters the band through
    # the cast begin. A harness seat.
    if not a.physical and (n := retail_capture_read_passes(out)) is not None:
        env.setdefault("LEGAIA_SEAT_CAPTURE_READ", str(n))
    # The summon band's `0x32` waits on the same kind of read, and the drive
    # answers a pass later in some recordings of one module (`18` vsyncs where
    # the others hold `15`), which stands every idling body a pass further on.
    if not a.physical and (n := retail_summon_read_vsyncs(out)) is not None:
        env.setdefault("LEGAIA_SEAT_SUMMON_READ", str(n))
    # The sound channel reads the audio director's command record, so the
    # child keeps its director, routed to no device (`LEGAIA_AUDIO_DETACHED`).
    if not a.no_sound:
        args = [t for t in args if t != "--no-audio"]
        env["LEGAIA_AUDIO_DETACHED"] = "1"
    exe = str(EXE)
    for j, t in enumerate(args):
        if t == "--screenshot-tick":
            args[j + 1] = "40000"
        if t == "--screenshot":
            args[j + 1] = str(work / "cast-sequence-unused.png")
    done = read_kv(out / "retail" / "done.txt")
    caster = int(done.get("caster", a.caster)) if done else a.caster
    if not done and child_inflight and a.caster == 0:
        # No retail recording yet (an engine-only look at a corpus mid-cast
        # state): keep the caster the state's own replay seeds.
        caster = int(child_inflight.split(",")[0])
    if a.physical:
        env["LEGAIA_DIAG_CAST_SEQ_BEGIN"] = "gate"
        # The child takes its frame on the drive's gate and leaves: push the
        # frame past the recording, which exits on its own tail.
        env["LEGAIA_DIAG_CAPTURE_TICK"] = "40000"
    elif not retail_cast_already_paid(out):
        # The probe injects at the command state `0x0A`, ahead of the `0x28`
        # MP debit, so the seed credits no price back and the band's own
        # debit lands on the state's MP, wrapping as retail's halfword does
        # (`0x801E458C`): a Seru cast past the caster's MP reads `65518`.
        # A state that already stands past the debit (a `*_mid_cast` state,
        # whose recording opens in the cast band) holds the MP after it, and
        # the seed credits the price back for the engine's own debit, as a
        # still's mid-cast replay does.
        env["LEGAIA_SEAT_SEED_MP_UNPAID"] = "1"
    if state_creature_restage(out):
        env["LEGAIA_SEAT_CREATURE_RESTAGE"] = "1"
    ring = (None if a.physical else recording_cost_ring(out)) or state_cost_ring(out)
    # The state's score, for the blanks' calcs past the film's first tick
    # (`LEGAIA_DIAG_FILM_SCORE_STATE`, `PlayWindowApp::seat_film_score`).
    if (score_state := state_file(out)) and "LEGAIA_DIAG_FILM_SCORE_STATE" not in env:
        env["LEGAIA_DIAG_FILM_SCORE_STATE"] = score_state
        # The film opens on the cast, and the score has played on from the
        # state through the vsyncs the recording ran ahead of it.
        ran_in = int(done.get("cast", 1) or 1) - 1
        if ran_in > 0:
            env.setdefault("LEGAIA_DIAG_FILM_SCORE_SHIFT", str(-ran_in))
    if (steps := state_step_counter(out)) is not None:
        env["LEGAIA_DIAG_RETURN_STEP_COUNTER"] = str(steps)
    if (live := state_fog_live(out)) is not None and live < 0x100:
        env["LEGAIA_SEAT_RETURN_FOG_LIVE"] = str(live)
    if (opening := recording_voice_opening(out)) is not None:
        env.setdefault("LEGAIA_DIAG_CAST_SEQ_VOICES", opening)
    if ring and "LEGAIA_BATTLE_COST_RING" not in env:
        env["LEGAIA_FILM_COST_RING"] = ring
    elif "LEGAIA_BATTLE_COST_RING" in env and (seated := ring_with_inflight_push(out, env["LEGAIA_BATTLE_COST_RING"])):
        env["LEGAIA_BATTLE_COST_RING"] = seated
    if a.category in (1, 4) and (head := injected_voice_head(out, caster)) is not None:
        env.setdefault("LEGAIA_SEAT_VOICE_HEAD", str(head))
    # The film opens inside a clip the replay's lead-in cued on a pass of its own.
    if a.physical and (xa_left := recording_xa_left(out)) is not None:
        env.setdefault("LEGAIA_SEAT_XA_LEFT", str(xa_left))
    cyclers = state_stage_cyclers(out)
    if cyclers:
        env["LEGAIA_SEAT_STAGE_CYCLERS"] = cyclers
        # A lead left to run (no RAM kept at the cast begin) runs on the
        # recording's own pass step, its first row's
        # (`BattleState::stage_cycler_lead_step`). A harness seat.
        if (step := recording_first_step(out)) is not None:
            env["LEGAIA_SEAT_CYCLER_STEP"] = str(step)
    if a.physical:
        pass
    elif caster < 3:
        ground = engine_ground(done.get("ground", "")) if not a.no_ground else ""
        env["LEGAIA_BATTLE_INFLIGHT"] = f"{caster},{a.spell},{a.target}" + (f";{ground}" if ground else "")
        if a.category != 2:
            env["LEGAIA_DIAG_INFLIGHT_CATEGORY"] = f"{a.category}:{state_party_agl(out)}:{retail_item_variant(out)}"
    else:
        # The seam takes the engine's actor index, and the engine packs the
        # party ahead of the monsters: retail seat 3 + m is engine slot
        # party_count + m. The party count is the seated party slots in
        # retail's ground list.
        pc = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        # The ground retail's earlier actions left (a party member's swing
        # walks it in, a knockback pushes the monster back): a walk-in body
        # walks from there, so its length is the capture's.
        ground = engine_ground(done.get("ground", "")) if not a.no_ground else ""
        # The target the monster's own pick (or the probe) left at cast begin:
        # a single-target cast lands on the same seat on both sides, and the
        # victim's voice cue and the framing follow it. A recording older than
        # that field takes --target.
        # `t` takes an engine slot too: a monster seat (a self-cast such as
        # Ultra Charge, whose pick stores the caster's own seat) re-keys as the
        # caster does, a group code (8 / 9) passes through.
        target = int(done.get("cast_target", "-1"))
        target = target if 0 <= target < 8 else a.target
        if 3 <= target < 8:
            target = pc + target - 3
        env["LEGAIA_BATTLE_MONSTER_CAST"] = f"{pc + caster - 3},{a.spell},p,t{target}" + (f";{ground}" if ground else "")
        if a.category == 5:
            env["LEGAIA_DIAG_INFLIGHT_CATEGORY"] = "5"
    if (pose := retail_opening_pose(out, first_row=a.physical)):
        env["LEGAIA_DIAG_CAST_SEQ_SEAT_POSE"] = pose
        if not a.physical and (before := retail_ghost_pose(out)):
            env["LEGAIA_DIAG_FILM_GHOST_POSE"] = before
    if (cursor := (state_opening_cursor(out) or retail_opening_cursor(out, first_row=True)) if a.physical else retail_opening_cursor(out)):
        env["LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR"] = cursor
    if a.physical and (bodies := state_body_cursors(out)):
        env["LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS"] = bodies
    if a.physical and (pairs := state_body_pairs(out)):
        env["LEGAIA_SEAT_BODY_PAIRS"] = pairs
    elif not a.physical and not a.no_body_seat:
        party = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        if (bodies := retail_begin_body_cursors(out, party)):
            env["LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS"] = bodies
    if not a.physical and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram)):
        if (pairs := state_body_pairs(out, ram)):
            env["LEGAIA_SEAT_BODY_PAIRS"] = pairs
        party = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        if (targets := cast_seat_targets(ram, party, caster)):
            env["LEGAIA_BATTLE_SEAT_TARGETS"] = targets
        # The image holds the ghost pass's own answer. Worked back from the
        # recording's rows, the pose it tested stands off by whatever the
        # separation pushed the seat the shift is read off.
        if (ghosts := state_ghosts(out, ram)) is not None:
            env["LEGAIA_FILM_GHOSTS"] = ghosts
            env.pop("LEGAIA_DIAG_FILM_GHOST_POSE", None)
        if (keys := state_turn_keys(out, ram)):
            env["LEGAIA_DIAG_FILM_TURN_KEYS"] = keys
    if a.physical and (left := retail_first_pass_left(out)):
        env["LEGAIA_DIAG_CAST_SEQ_PASS_LEFT"] = left
        if (ring := env.get("LEGAIA_FILM_COST_RING")) and (held := ring_without_gate_pass(ring, left)):
            env["LEGAIA_FILM_COST_RING"] = held
    edir = out / "engine"
    env.update({
        "LEGAIA_DIAG_CAST_SEQ": str(edir),
        "LEGAIA_DIAG_CAST_SEQ_SEAT": str(caster),
        "LEGAIA_DIAG_CAST_SEQ_TAIL": str(a.tail),
        # Past the retail side's own span (4000 grabs, every 2 vsyncs): the
        # recorder's 2000-frame default stops a long summon (Mule) short of
        # its last arms, and 4000 stopped Evil Seru Magic
        # (`4578` vsyncs of `0x70` on its recording) once its line's polled
        # arms ran retail's length.
        "LEGAIA_DIAG_CAST_SEQ_MAX": str(a.engine_frames),
    })
    if a.run_away:
        env["LEGAIA_DIAG_CAST_SEQ_BEGIN"] = "run"
        # Where the round before the grant left the party: the recording's
        # monsters struck on retail's rand() stream and shoved their targets,
        # the replay's on its own, and the flee staging halves and quarters
        # whatever it finds. A recording made with LEGAIA_PAIRS_TRACE holds
        # every seat's live pair; its first run-band row seats the party and
        # the monsters it runs from.
        if (seats := flee_seats(out / "retail" / "pairs.csv")):
            env["LEGAIA_SEAT_FLEE_SEATS"] = seats
    if a.battle_end:
        env["LEGAIA_DIAG_CAST_SEQ_END"] = str(a.battle_end)
        if a.end_presses:
            env["LEGAIA_DIAG_CAST_SEQ_END_PRESSES"] = a.end_presses
        if a.level_up:
            env["LEGAIA_DIAG_CAST_SEQ_END_XP"] = a.level_up
        # The round counter the win-pose tier ages by, off the recording's
        # first end.csv row (the replay's fresh fight is in its own round),
        # and retail's rand() word on the vsync its end signal rose, which
        # the win pose's two draws follow.
        try:
            with open(out / "retail" / "end.csv", newline="") as f:
                rows = list(csv.DictReader(f))
            if rows and rows[0].get("round") is not None:
                env["LEGAIA_DIAG_CAST_SEQ_END_ROUND"] = rows[0]["round"]
            signal = next((r for r in rows if int(r["state"]) >= 0xE0), None)
            if signal and not a.no_end_rand:
                env["LEGAIA_DIAG_CAST_SEQ_END_RAND"] = signal["rand"]
        except OSError:
            pass
    if guard := engine_guard(a, out, done):
        env["LEGAIA_BATTLE_GUARD"] = guard
    if a.physical and (film_guard := physical_film_guard(a, out, done)) is not None:
        env["LEGAIA_FILM_GUARD"] = film_guard or "-"
    if a.learned and caster < 3:
        env["LEGAIA_CAST_LEARN"] = f"{caster},{a.spell},{a.learned}"
    if (cast_hp := retail_cast_hp(out, done)) and env.get("LEGAIA_BATTLE_BARS"):
        members = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        def seated(e: str) -> str:
            f = e.split(":")
            slot = int(f[0])
            # The recorder's own write (`--monster-hp`) lands as the recording
            # opens: a monster it lowered stands on the state's HP till then.
            written = 0 < a.monster_hp and cast_hp.get(slot) == a.monster_hp < int(f[1])
            if slot in cast_hp and int(f[1]) > 0 and not written:
                f[1] = str(cast_hp[slot])
                # A monster dead on retail's cast begin stands faded out
                # (`d0`: the defeat fade's lanes at black), as the corpus
                # seeds a monster a capture holds long dead.
                if cast_hp[slot] == 0 and slot >= members and not any(t.startswith("d") for t in f[3:]):
                    at = next((i for i, t in enumerate(f) if i >= 3 and t[:1].isalpha()), len(f))
                    f.insert(at, "d0")
            return ":".join(f)
        env["LEGAIA_BATTLE_BARS"] = ",".join(seated(e) for e in env["LEGAIA_BATTLE_BARS"].split(","))
    if env.get("LEGAIA_BATTLE_BARS") and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram)):
        party = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        env["LEGAIA_BATTLE_BARS"] = bars_with_status(env["LEGAIA_BATTLE_BARS"], ram, party)
    if not a.physical and "LEGAIA_BATTLE_MYSTIC_SHIELD" not in env:
        cast = int(done.get("cast", "-1"))
        env.update(raised_shield_seat(out, cast, cast_ram_of(out, cast, None)))
    elif not a.physical and holds_shield_page_alone(env.get("LEGAIA_SEAT_VRAM_RECTS", "")):
        # The state holds the shield up too, and the turns between it and the
        # cast roll the page only on the passes that draw it: the page itself
        # at the cast begin, over the state's rolled on by the vsyncs between.
        cast = int(done.get("cast", "-1"))
        if seat := raised_shield_seat(out, cast, cast_ram_of(out, cast, None)):
            env.pop("LEGAIA_SEAT_VRAM_RECTS_LEAD", None)
            env.pop("LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP", None)
            env.update(seat)
    # The colour-wash block an earlier cast of the fight left in the battle
    # context: no cast start clears it, so the scroll `ctx[+0x32A]` a module
    # does not store runs on from there (a second Big Wave's sky bands).
    # Landed with the puff accumulator on the cast's begin. A harness seat.
    if (not a.physical and "LEGAIA_BATTLE_BURN_ACCUM" in env and "LEGAIA_SEAT_CAST_WASH" not in env
            and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram))):
        ctx = ram_u32(ram, 0x8007BD24)
        if RAM_BASE <= ctx < RAM_TOP - 0x400:
            o = ctx - RAM_BASE
            block = {f: ram[o + f] for f in range(0x27A, 0x287)}
            block |= {f: struct.unpack_from("<h", ram, o + f)[0] for f in (0x32A, 0x32C)}
            if any(block.values()):
                env["LEGAIA_SEAT_CAST_WASH"] = ",".join(f"{f}:{v}" for f, v in block.items())
    # What the fight's thieves hold (`0x801C8FE0`, a word a monster; the word
    # eight on says the loot came off a monster): a thief that dies gives it
    # back with a caption. A harness seat.
    if (not a.physical and "LEGAIA_BATTLE_BURN_ACCUM" in env and "LEGAIA_SEAT_STOLEN" not in env
            and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram))):
        held = [(m, ram_u32(ram, 0x801C8FE0 + 4 * m) & 0xFF, ram_u32(ram, 0x801C9000 + 4 * m)) for m in range(5)]
        if any(item for _, item, _ in held):
            env["LEGAIA_SEAT_STOLEN"] = ",".join(f"{m}:{i}:{t}" for m, i, t in held if i)
    if (not a.physical and "LEGAIA_BATTLE_BURN_ACCUM" in env and "LEGAIA_SEAT_PARTY_MP" not in env
            and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram))
            and (mp := party_mp_seat(ram, done))):
        env["LEGAIA_SEAT_PARTY_MP"] = mp
    if ":g" in env.get("LEGAIA_BATTLE_BARS", "") and (ram := cast_ram_of(out, int(done.get("cast", "-1")), a.cast_ram)):
        # The first monster's Spirit gauge (`+0x170`), carried for Dohati
        # alone, whose body follows it: the turns before the cast fill it past
        # the state's word.
        gauge = ram_u32(ram, ram_u32(ram, 0x801C9370 + 4 * 3) + 0x170) & 0xFFFF
        env["LEGAIA_BATTLE_BARS"] = re.sub(r":g\d+", f":g{gauge}", env["LEGAIA_BATTLE_BARS"])
    if a.monster_hp:
        # A monster the recorder's write lowered keeps the state's HP until the
        # recording opens: Cort's Mystic Shield breaks on the pass that reads it.
        env["LEGAIA_SEAT_CAST_MONSTER_HP"] = str(a.monster_hp)
    if a.monster_hp and env.get("LEGAIA_BATTLE_BARS"):
        # `slot:hp:mp[:..]`, engine slots: the party's first, `129+` empty seats.
        pc = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        def raised(e: str) -> str:
            f = e.split(":")
            lowered = int(f[1]) > a.monster_hp
            if pc <= int(f[0]) < 129 and int(f[1]) > 0 and not lowered:
                f[1] = str(a.monster_hp)
            return ":".join(f)
        env["LEGAIA_BATTLE_BARS"] = ",".join(raised(e) for e in env["LEGAIA_BATTLE_BARS"].split(","))
    if a.party_hp and env.get("LEGAIA_BATTLE_BARS"):
        pc = max(1, sum(1 for g in done.get("ground", "").split(",")[:3] if g not in ("", "-")))
        def cut(e: str) -> str:
            f = e.split(":")
            if int(f[0]) < pc and int(f[1]) > 0:
                f[1] = str(a.party_hp)
            return ":".join(f)
        env["LEGAIA_BATTLE_BARS"] = ",".join(cut(e) for e in env["LEGAIA_BATTLE_BARS"].split(","))
    # The state's word seats the stream at the gate, a dealt strike's too: the
    # deal re-seats it on every hit's own word, and the draws between the hits
    # (an art's spark children, a shout's clip pick) come from retail's stream
    # instead of the replay's, so a timing change before the gate no longer
    # re-deals them. A harness seat. A `--rand-track` film takes it too: the
    # track leaves out the key the recording opens on, and the gate's own
    # pass draws there. Death Game deals its four cards on that pass (arm 0,
    # `DeathGame::deal`), and dealt off the replay's stream the dead card stood
    # second where retail's stands fourth (`--retail-steps` `.926`, `.996`
    # seated).
    if (a.physical and not (a.rand_at or a.no_state_rand)
            and (w := state_rand_word(out)) is not None):
        env["LEGAIA_FILM_RAND"] = str(w)
    if a.physical and not a.no_state_yaw and (y := state_yaw_counter(out)) is not None:
        env["LEGAIA_FILM_YAW"] = str(y)
    if a.physical and not a.no_state_approach and (t := state_approach_terms(out)) is not None:
        env["LEGAIA_DIAG_FILM_APPROACH"] = t
    if a.physical and (r := state_target_ring(out)) is not None:
        env["LEGAIA_DIAG_FILM_TARGET_RING"] = r
    if a.physical and (k := state_turn_keys(out)) is not None:
        env["LEGAIA_DIAG_FILM_TURN_KEYS"] = k
    turns_at = b"" if a.physical else cast_ram_of(out, int(done.get("cast", "0") or 0), a.cast_ram)
    if (a.actions > 1 and (a.physical or len(turns_at) >= RAM_TOP - RAM_BASE)
            and (t := state_turns(out, turns_at)) is not None):
        env["LEGAIA_DIAG_FILM_TURNS"] = t
    if a.physical and (m := state_monsters(out)) is not None:
        env["LEGAIA_DIAG_FILM_MONSTERS"] = m
    if a.physical and (q := state_cue_ring(out)) is not None:
        env["LEGAIA_DIAG_FILM_CUE_RING"] = q
    if a.physical and (m := state_make_way(out)) is not None:
        env["LEGAIA_DIAG_FILM_MAKE_WAY"] = m
    if a.physical and (t := state_tint_blends(out, dim=True)) is not None:
        env["LEGAIA_DIAG_FILM_TINT"] = t
    # A spell film stands the state's draining flash blends on its first tick,
    # wound on to the cast begin ([`cast_tint_blends`]).
    if (not a.physical and "LEGAIA_DIAG_FILM_TINT" not in env
            and (cast := int(read_kv(out / "retail" / "done.txt").get("cast", "0") or 0))
            and (t := cast_tint_blends(out, cast, a.cast_ram)) is not None):
        env["LEGAIA_DIAG_FILM_TINT"] = t
    # A spell film enters the cast on the replay's own stream, whose draws
    # before the cast are not retail's: seat retail's word on the cast's
    # begin key unless another rand seat or `--no-cast-rand` says otherwise.
    # A harness seat (docs/tooling/cast-sequence-oracle.md, the rand stream).
    if (not a.physical and not (a.rand_at or a.rand_track or a.rand_force or a.no_cast_rand)
            and (key := retail_cast_begin_key(out, done)) is not None
            and (seed := retail_rand_seed(out, key)) is not None):
        env["LEGAIA_CAST_RAND_SEED"] = seed
    if a.rand_at:
        seed = retail_rand_seed(out, a.rand_at)
        if seed is None:
            print(f"[engine] --rand-at {a.rand_at}: the retail recording has no rand seed under that key")
            return False, 0, False
        env["LEGAIA_CAST_RAND_SEED"] = seed
    if a.rand_track and not a.rand_force:
        track = out / "retail-rand.txt"
        text = retail_rand_track(out)
        if not text:
            print("[engine] --rand-track: the retail recording has no rand words inside a module band")
            return False, 0, False
        track.write_text(text)
        env["LEGAIA_CAST_RAND_TRACK"] = str(track)
    if a.rand_force:
        # Every pass of the film on retail's word, the module bands' and the
        # rest: what is left in the picture is drawing and timing. The word is
        # read off the row a pass's wait ended on, which the scorer's pairing
        # already finds (`cast_sequence_strict::every_pass_track`).
        track = out / "retail-rand.txt"
        # A granted flee's film opens on its roll's pass, rounds past the
        # state's own word.
        from_state = a.physical and not a.run_away
        begin = "0" if from_state else done.get("cast", "0")
        opening = ["--opening", env["LEGAIA_FILM_RAND"]] if from_state and "LEGAIA_FILM_RAND" in env else []
        if subprocess.run([exe, "cast-sequence-rand-track", "--retail", str(out / "retail"),
                           "--from", str(max(0, int(begin))), "--out", str(track)] + opening, cwd=REPO).returncode:
            return False, 0, False
        env["LEGAIA_CAST_RAND_TRACK"] = str(track)
    if a.rand_callers:
        env["LEGAIA_DIAG_RAND_CALLERS"] = str(out / "engine-randcall.csv")
    if a.fx_spawns:
        env["LEGAIA_DIAG_FX_SPAWNS"] = str(out / "engine-fxspawn.csv")
    if a.retail_steps:
        track = out / "retail-steps.txt"
        track.write_text(retail_step_track(out, "LEGAIA_DIAG_CAST_SEQ_BEGIN" not in env))
        env["LEGAIA_CAST_STEP_TRACK"] = str(track)
    if a.strike_deal:
        env["LEGAIA_STRIKE_DEAL"] = ",".join(retail_hit_words(out))
        coins = retail_track_coins(out)
        if coins:
            env["LEGAIA_STRIKE_DEAL_COIN"] = ",".join(coins)
        yaws = retail_yaw_coins(out)
        if yaws:
            env["LEGAIA_STRIKE_DEAL_YAW"] = ",".join(yaws)
    elif coins := retail_track_coins(
        out, None if "LEGAIA_DIAG_CAST_SEQ_BEGIN" in env else int(done.get("cast", "-1"))
    ):
        # Without a deal the track coin is still a draw the replay's stream
        # makes on another word, and case 8's dead-target yaw reads it: Death
        # Game's Done band framed its victim half a turn from retail's. Dealt
        # from the recording's `coin` column (lane A seat, a harness seat).
        env["LEGAIA_FILM_COIN"] = ",".join(coins)
    if a.gpu_cost_step:
        env["LEGAIA_BATTLE_GPU_COST"] = "1"
    # The recordings are PCSX-Redux's, and so is the engine's default CD
    # timing; `--console-cd` opts in to a console's response time
    # (docs/subsystems/battle-stage-camera/frame-cost-cd.md, "The CD stop watch").
    env["LEGAIA_BATTLE_CD_TIMING"] = "console" if a.console_cd else "pcsx-redux"
    # What the shell or `--engine-env` put in the child beside the seat: the
    # strict score holds only without either (`StrictConfig`).
    if ambient := sorted(k for k in os.environ if k.startswith("LEGAIA_") and k not in DRIVER_ENV
                         and env.get(k) == os.environ[k]):
        env["LEGAIA_DIAG_CAST_SEQ_AMBIENT"] = " ".join(ambient)
    if a.engine_env:
        env["LEGAIA_DIAG_CAST_SEQ_OVERRIDES"] = " ".join(sorted(a.engine_env))
    env.update(CHILD_ENV)
    env.update(dict(kv.split("=", 1) for kv in a.engine_env))
    (out / "engine-cmd.txt").write_text(
        " ".join(f"{k}={shlex.quote(v)}" for k, v in sorted(env.items()) if k.startswith("LEGAIA_"))
        + " " + shlex.join([exe] + args) + "\n")
    key = record_key(exe, env, args)
    key_file = out / "engine-key.txt"
    if (not a.rerecord and (edir / "meta.csv").exists() and key_file.exists()
            and key_file.read_text() == key):
        print(f"[engine] cached: {edir} (same binary, command and inputs; --rerecord to run it again)")
        return True, sum(1 for _ in edir.glob("e_*.png")), pinned
    key_file.unlink(missing_ok=True)
    if edir.exists():
        shutil.rmtree(edir)
    seed = "pad drive" if a.physical else "inflight" if caster < 3 else "monster cast"
    print(f"[engine] recording the action ({seed} seed, seat {caster})")
    for last in (False, True):
        for pause in (2, 2, 2, None):
            r = subprocess.run([exe] + args, cwd=work, env=env, capture_output=True, text=True,
                               timeout=a.engine_timeout)
            if NO_WINDOW not in r.stderr or pause is None:
                break
            print("[engine] the child got no window or GPU device; starting it again")
            time.sleep(pause)
        (out / "engine.log").write_text(r.stdout + r.stderr)
        # A finished recording says so. One that began and did not (its window
        # closed on the desktop, the process killed) is no film to score.
        cut_short = any(edir.glob("e_*.png")) and not any(end in r.stdout + r.stderr for end in RECORDED)
        if not cut_short:
            break
        if last:
            print(f"[engine] FAILED: the recording ended early (status {r.returncode}); see {out / 'engine.log'}")
            return False, 0, False
        print("[engine] the recording ended early; recording it again")
        shutil.rmtree(edir)
    if not (edir / "meta.csv").exists():
        print(f"[engine] FAILED: the action never began (status {r.returncode}); see {out / 'engine.log'}")
        return False, 0, False
    if r.returncode == 0:
        key_file.write_text(key)
    frames = sum(1 for _ in edir.glob("e_*.png"))
    print(f"[engine] {frames} frames")
    return True, frames, pinned


DRIVE_SEEK_DEFAULT = 2


def _drive_seek_file(out: Path) -> Path:
    return out / "drive-seek.txt"


def _recording_id(out: Path) -> str:
    done = out / "retail" / "done.txt"
    return hashlib.sha256(done.read_bytes()).hexdigest()[:12] if done.exists() else ""


def drive_seek_seat(out: Path) -> int | None:
    """The seek seat read off this recording on an earlier run
    (`settle_drive_seek`), `None` when none was, or the recording changed."""
    kv = read_kv(_drive_seek_file(out))
    if kv.get("recording") != _recording_id(out) or not kv.get("seek", "").isdigit():
        return None
    return int(kv["seek"])


def _seat_settled(out: Path) -> bool:
    kv = read_kv(_drive_seek_file(out))
    return kv.get("recording") == _recording_id(out) and kv.get("settled") == "1"


def camera_settles_seat(a, out: Path) -> bool:
    """Whether a `--camera-only` run scores frames on this pass, to settle the
    drive seat first. The seat is read off the frame report's `drive_wait`, so
    a camera-only run on a fresh directory never settled it and ran every film
    on the default seat: `0x9C`, `0x8C` and `0x9A` settle on `4`, and on `2`
    `0x9C`'s arm 3 lost a pass to the drive (`16.7` px, every other row of the
    Seru set equal). Once settled, or where the recording's frames are gone,
    the run is camera-only again."""
    if a.physical or _seat_settled(out) or any(kv.startswith("LEGAIA_SEAT_DRIVE_SEEK=") for kv in a.engine_env):
        return False
    if not any((out / "retail").glob("r_*.raw")):
        print(f"[score] {out.name}: no retail frames to settle the drive seat on; "
              f"camera scored on LEGAIA_SEAT_DRIVE_SEEK={drive_seek_seat(out) or DRIVE_SEEK_DEFAULT}")
        return False
    return True


def settle_drive_seek(a, out: Path) -> bool:
    """Seat the cast drive's seek on the recording's own poll.

    The scorer reads how long retail's drive held the module's seek and poll
    arms on the game clock (`retail_live_wait`) against the engine's hold on
    the seat it ran (`engine_frozen` + `engine_poll_hold`): `live_shift` is the
    difference. A recording whose drive held longer than the seat gets the
    seat raised by it and the engine side re-run, then lowered once if that
    overshot; where that moves
    nothing (the module's poll never holds on this drive) the default stays.
    The seat is kept in `drive-seek.txt` beside the recording's id. One pass more or less in the poll arm is one frame-driver `rand()`,
    which parts the stream for the rest of the cast. A harness seat. Returns
    whether the engine side must run again."""
    if a.physical or any(kv.startswith("LEGAIA_SEAT_DRIVE_SEEK=") for kv in a.engine_env):
        return False
    if a.camera_only and not camera_settles_seat(a, out):
        return False
    kv = read_kv(_drive_seek_file(out))
    fresh = kv.get("recording") == _recording_id(out)
    if fresh and kv.get("settled") == "1":
        return False
    try:
        rep = json.loads((out / "report.json").read_text())
    except (OSError, ValueError):
        return False
    w = rep.get("drive_wait")
    seat = int(kv["seek"]) if fresh and kv.get("seek", "").isdigit() else DRIVE_SEEK_DEFAULT
    step = int(kv.get("step", "0")) if fresh else 0
    shift = w["live_shift"] if w else 0

    def keep(seek: int, step: int, settled: bool) -> None:
        _drive_seek_file(out).write_text(
            f"seek={seek}\nrecording={_recording_id(out)}\nstep={step}\nshift={shift}\nsettled={int(settled)}\n")

    if step == 0 and shift < 0:
        nxt = DRIVE_SEEK_DEFAULT - shift
        keep(nxt, 1, False)
        print(f"[engine] the recording's drive held {-shift} vsyncs past the seek seat: "
              f"re-running on LEGAIA_SEAT_DRIVE_SEEK={nxt}")
        return True
    # The raise overshot: the poll is sampled once a pass, so the first run's
    # shift rounds up to whole passes and the engine can now hold a pass past
    # the recording. One pass is one frame-driver word: on `6` for `4` the
    # 0x9C film dealt every ray of arm 4 off another word (`within` `.895`,
    # `1.000` on `4`, where the two streams never part).
    if step == 1 and shift > 0 and seat - shift > DRIVE_SEEK_DEFAULT:
        keep(seat - shift, 2, False)
        print(f"[engine] the raised seat held {shift} vsyncs past the recording's drive: "
              f"re-running on LEGAIA_SEAT_DRIVE_SEEK={seat - shift}")
        return True
    # A raise that moved nothing names no seat: the module's poll never held
    # on this drive (its seek was issued an arm earlier), and the default
    # stays without another run, the two recordings being the same.
    moved = step == 1 and shift != int(kv.get("shift", "0"))
    keep(seat if step != 1 or moved else DRIVE_SEEK_DEFAULT, step, True)
    return False


def score(a, out: Path) -> int:
    cmd = [str(EXE), "cast-sequence-score", "--retail", str(out / "retail"),
           "--engine", str(out / "engine"), "--out", str(out),
           "--label", out.name, "--strip", str(a.strip)]
    if a.retail_lag is not None:
        cmd += ["--retail-lag", str(a.retail_lag)]
    if a.physical and (skip := gate_film_skip(out, a.run_away)):
        cmd += ["--engine-skip", str(skip)]
    if a.actions > 1:
        cmd += ["--actions", str(a.actions)]
    if a.sound_tolerance is not None:
        cmd += ["--sound-tolerance", str(a.sound_tolerance)]
    if a.strict_drive:
        cmd += ["--strict-drive"]
    camera_only = a.camera_only and not camera_settles_seat(a, out)
    if camera_only:
        cmd += ["--camera-only"]
    r = subprocess.run(cmd, cwd=REPO)
    if r.returncode == 0 and not camera_only:
        rep = json.loads((out / "report.json").read_text())
        print(f"[score] {out.name}: mean {rep['mean_within']:.3f} over {rep['valid_pairs']} pairs "
              f"(min {rep['min_within']:.3f}; white {rep['white_pairs']}, dark {rep['dark_pairs']}, "
              f"unpaired {rep['unpaired_retail']}) -> {out / 'report.md'}")
        if w := rep.get("drive_wait"):
            # The module's CD-seek wait and its window: what the pairing absorbed.
            verdict = (f"absorbed, live shift {w['live_shift']:+}, {rep.get('drive_hold_pairs', 0)} hold "
                       f"frames, strict mean {rep['strict_mean_within']:.3f}") if w["accepted"] else "paired strictly"
            print(f"[score] {out.name}: CD-seek wait (arms {w['seek_arm']}/{w['poll_arm']}): engine "
                  f"{w['engine_frozen']} held + {w['engine_poll_hold']} poll, retail {w['retail_wait']}, "
                  f"window {w['window'][0]}..{w['window'][1]}: {verdict}")
        snd = rep.get("sound")
        if snd:
            print(f"[score] {out.name}: sound cue score {snd['score']:.3f} (id {snd['id_score']:.3f}): "
                  f"retail {snd['retail_cues']} engine {snd['engine_cues']} matched {len(snd['matched'])} "
                  f"timing {len(snd['timing'])} missing {len(snd['missing'])} extra {len(snd['extra'])}")
        else:
            print(f"[score] {out.name}: no sound channel (a side has no sfx.csv)")
    return r.returncode


# The recorder's files that name the game a film played, frame by frame.
PAGE_SAME_GAME = ("meta.csv", "cam.csv", "body.csv")


def page_film(a, out: Path) -> int:
    """The film just scored once more, with the browser play page drawing each tick beside
    the window (`legaia-page-film`), into `<out>/page/`.

    Both hosts draw with the console's arithmetic here: the window's PCSX-Redux instrument
    (`LEGAIA_PSX_CAPTURE_RASTER`) has no twin in the page's shaders. So the page is held to
    the window drawing the same tick (`pair.json`), which its own films hold to retail, and
    both console pictures are scored against retail besides (`report.json` and
    `window/report.json`).
    """
    toks = shlex.split((out / "engine-cmd.txt").read_text())
    first = next(i for i, t in enumerate(toks) if "=" not in t.split("/", 1)[0])
    env = dict(os.environ) | dict(t.split("=", 1) for t in toks[:first])
    env.pop("LEGAIA_PSX_CAPTURE_RASTER", None)
    page = out / "page"
    if page.exists():
        shutil.rmtree(page)
    window, drawn = page / "window" / "engine", page / "engine"
    window.mkdir(parents=True)
    drawn.mkdir()
    env |= {"LEGAIA_DIAG_CAST_SEQ": str(window), "LEGAIA_DIAG_PAGE_FILM": str(drawn)}
    args = toks[first + 1:]
    with open(page / "browser.log", "w") as log, open(page / "engine.log", "w") as elog:
        driver = subprocess.Popen(["node", str(REPO / "scripts" / "ci" / "page-film.mjs"), "--port-file",
                                   str(drawn / "port"), "--scene", args[args.index("--scene") + 1]],
                                  stdout=log, stderr=subprocess.STDOUT)
        try:
            rc = subprocess.run([str(EXE), *args], cwd=REPO, env=env, stdout=elog, stderr=subprocess.STDOUT,
                                timeout=a.engine_timeout * 3).returncode
            driver.wait(30)
        finally:
            driver.terminate()
    print("[page] " + (page / "browser.log").read_text().strip().replace("\n", "\n[page] "))
    if rc or not (window / "meta.csv").exists():
        print(f"[page] FAILED: status {rc}; see {page / 'engine.log'}")
        return 1
    other = [n for n in PAGE_SAME_GAME if (window / n).read_bytes() != (out / "engine" / n).read_bytes()]
    shots = {p.name for p in (out / "engine").glob("e_*.png")}
    missing = shots - {p.name for p in drawn.glob("e_*.png")}
    if other or len(missing) == len(shots):
        print(f"[page] FAILED: not the film that was scored: {', '.join(other) or 'no file'} differs, "
              f"{len(missing)} of {len(shots)} frames missing")
        return 1
    for f in window.iterdir():
        if f.is_file() and not f.name.startswith("e_"):
            shutil.copy2(f, drawn / f.name)
    for d in (page, page / "window"):
        (d / "retail").symlink_to((out / "retail").resolve())
    with open(drawn / "pair.csv") as f:
        rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(f)]
    mean = lambda k: sum(r[k] for r in rows) / len(rows)  # noqa: E731
    worst: list[dict] = []
    for r in sorted(rows, key=lambda r: r["step"] + r["exact"]):
        if len(worst) < 6 and r["exact"] < 1 and all(abs(r["tick"] - w["tick"]) > 12 for w in worst):
            worst.append(r)
    pair = {"frames": len(rows), "exact": mean("exact"), "step": mean("step"),
            "identical": sum(r["exact"] == 1 for r in rows), "lowest": min(r["step"] for r in rows),
            "worst": [{"tick": int(r["tick"]), "exact": r["exact"], "step": r["step"]} for r in worst]}
    (page / "pair.json").write_text(json.dumps(pair, indent=1) + "\n")
    page_worst_strip(page, pair["worst"])
    print(f"[page] against the window: exact {pair['exact']:.4f} step {pair['step']:.4f}, identical "
          f"{pair['identical']}/{len(rows)}; worst "
          + ", ".join(f"tick {w['tick']} {w['step']:.4f}" for w in pair["worst"][:3]))
    if missing:
        print(f"[page] {len(missing)} of {len(shots)} ticks lie outside the fight: no score against retail")
        return 0
    return score(a, page / "window") or score(a, page)


def page_worst_strip(page: Path, worst: list[dict]) -> None:
    """`worst.png`: window, page and their difference (x4) at each of the worst ticks."""
    try:
        from PIL import Image, ImageChops
    except ImportError:
        return
    if not worst:
        return
    rows = []
    for w in worst:
        both = [Image.open(d / f"e_{w['tick']:05}.png").convert("RGB")
                for d in (page / "window" / "engine", page / "engine")]
        rows.append([*both, ImageChops.difference(*both).point(lambda v: min(255, v * 4))])
    fw, fh = rows[0][0].size
    strip = Image.new("RGB", (fw * 3, fh * len(rows)))
    for y, row in enumerate(rows):
        for x, im in enumerate(row):
            strip.paste(im, (x * fw, y * fh))
    strip.save(page / "worst.png")


def resident_patch_of(label: str) -> str | None:
    """The scenario's `resident_patch` in scripts/scenarios.toml, if any."""
    import tomllib
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    for sc in manifest.get("scenarios", []):
        if sc.get("label") == label:
            return sc.get("resident_patch")
    return None


def gate_film_skip(out: Path, opens_past_save: bool = False) -> int:
    """Engine ticks a gate film spends on the state before the pass retail's first
    row already holds.

    The two sides' first rows do not fall in the same place of a frame step: the
    retail recording starts at the save, a vsync into the state's frame or on its
    boundary, and the engine's gate tick is the seat. Counted on the pose, the
    leading rows on the seated pose (engine `cam.csv` row 0): a recording whose
    first row has already left it drops the engine's leading rows. A harness
    alignment over the camera channel, measured to help strike openings.
    """
    def lead(rows: list[dict], first: list[str]) -> int:
        n = 0
        for r in rows:
            if [r[k] for k in POSE_COLS] != first:
                break
            n += 1
        return n

    POSE_COLS = ("pitch", "yaw", "try", "trz")
    try:
        with open(out / "engine" / "cam.csv") as f:
            engine = list(csv.DictReader(f))
        with open(out / "retail" / "cam.csv") as f:
            retail = list(csv.DictReader(f))
    except FileNotFoundError:
        return 0
    if not engine:
        return 0
    # A film that opens past the recording's first row (`--run-away`: the
    # recording plays the rounds ahead of the granted roll, the film starts on
    # the run band's `0x65`) is held to the row it opens on, not the save's.
    if opens_past_save:
        state = engine[0].get("st7")
        opens = next((i for i, r in enumerate(retail) if r.get("st7") == state), None)
        if opens is not None:
            retail = retail[opens:]
    first = [engine[0][k] for k in POSE_COLS]
    # A retail first row still on the state has not run its first pass, as the
    # engine's gate tick has not; only a recording whose first row has left the
    # state is a pass ahead.
    # One frame at most separates the two: a held camera (Jette's Shadow Break
    # stands still for its first arms) would otherwise count them all.
    return min(lead(engine, first), MAX_GATE_FILM_SKIP) if lead(retail, first) == 0 else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--spell", type=num, help="action id to inject (0x81..); not with --physical")
    ap.add_argument("--item", type=lambda v: int(v, 0), metavar="ID",
                    help="item id the party caster uses (category 1) in place of --spell; --target 8 is the whole "
                         "party, 9 every enemy")
    ap.add_argument("--run", action="store_true",
                    help="the caster runs (category 5) in place of --spell: a party member's Run command, granted "
                         "or refused by the escape roll, or a monster leaving the fight (with --monster-pick)")
    ap.add_argument("--spirit", action="store_true",
                    help="the party caster takes the Spirit turn (category 4) in place of --spell")
    ap.add_argument("--physical", action="store_true",
                    help="no inject: record the strike a mid-strike state (action state 0x1E) already "
                         "holds, on both sides, from the state's own instant to past the Done band")
    ap.add_argument("--state", required=True, help="scenarios.toml label of a PCSX-Redux battle state")
    ap.add_argument("--caster", type=num, default=0, help="seat whose action is rewritten (255 = any party seat)")
    ap.add_argument("--target", type=num, default=3, help="target seat")
    ap.add_argument("--formation", help="retail only: formation row bytes forced at FUN_801DA600 (comma list)")
    ap.add_argument("--cast-queue", metavar="HEX,HEX,..",
                    help="retail, with --monster-pick: bytes written behind the spell at +0x1E0 "
                         "(clip, shot, ff), as the state's own queue holds them")
    ap.add_argument("--monster-pick", action="store_true",
                    help="retail: a monster caster (--caster 3..7) gets the cast written where the AI "
                         "pick FUN_801E9FD4 returns (breakpoint core), so any battle state that reaches "
                         "its turn records any spell the monster owns a clip for")
    ap.add_argument("--allow-patched", action="store_true",
                    help="measure a state whose manifest entry carries resident_patch")
    ap.add_argument("--save-inject", action="store_true",
                    help="retail: keep the emulator state one vsync past the inject "
                         "(retail/state_inject.rawsstate), a pre-cast state for the save library")
    ap.add_argument("--party-spd", type=int, default=0, help="retail: write this SPD into the party seats")
    ap.add_argument("--every", type=int, default=2, help="retail vsyncs between frames")
    ap.add_argument("--tail", type=int, default=60, help="vsyncs / ticks past the Done band")
    ap.add_argument("--actions", type=int, default=1, metavar="N",
                    help="score the round's first N actions: with a --tail that covers them, the turns behind the "
                         "film's own (both sides play on past its Done band)")
    ap.add_argument("--frames", type=int, default=6000, help="retail capture cap in vsyncs")
    ap.add_argument("--battle-end", type=int, default=0, metavar="VSYNCS", dest="battle_end",
                    help="film through the battle's end and this many vsyncs of what follows it: both sides "
                         "write a battle-end state in the st7 column from the end signal on (the load hold, "
                         "the results hold, the exit fade, the loads, the field), so each is a segment of the "
                         "report with its own length. Retail records on the breakpoint core; --tail is the cap")
    ap.add_argument("--run-away", action="store_true", dest="run_away",
                    help="with --physical and --battle-end, from a state on the round prompt: both sides pick Run "
                         "until the roll is granted, and the film starts on the run band's wait 0x65")
    ap.add_argument("--no-end-rand", action="store_true", dest="no_end_rand",
                    help="with --battle-end: leave the engine's rand() stream its own at the end signal "
                         "instead of standing retail's word on it (the win pose is two draws of it)")
    ap.add_argument("--end-presses", default="", metavar="SPEC", dest="end_presses",
                    help="with --battle-end: `<anchor>+<vsyncs>:<BUTTON>[:<hold>]` presses on both sides, "
                         "anchored on s (the end signal), r (the results frame), x (the exit) or f (the field)")
    ap.add_argument("--window", action="store_true",
                    help="retail: run the emulator in its window instead of headless (the same frames, "
                         "slower, and it takes a display)")
    ap.add_argument("--retail-timeout", type=int, default=900, help="emulator wall-clock cap, seconds")
    ap.add_argument("--engine-timeout", type=int, default=600, help="engine child wall-clock cap, seconds")
    ap.add_argument("--engine-frames", type=int, default=6000,
                    help="frames the engine's film runs at most; set it for a cast that wipes the party, which "
                         "has no Done band to stop on")
    ap.add_argument("--retail-lag", help="display lag in vsyncs, or 'auto' (2 * frame step, the default)")
    ap.add_argument("--strip", type=int, default=12, help="pairs in strip.png")
    ap.add_argument("--strict-drive", action="store_true",
                    help="pair a summon module's CD-seek wait strictly, with no window")
    ap.add_argument("--sound-tolerance", type=int,
                    help="sound channel: ticks a cue still matches at (default 6)")
    ap.add_argument("--watch", default="",
                    help="retail: log each store into these byte addresses (comma list) with its pc and "
                         "ra (retail/watch.csv; breakpoint core); `sN+0xOFF` names pool slot N's actor "
                         "plus OFF, armed once the slot holds one")
    ap.add_argument("--calc-clock", action="store_true",
                    help="retail: each libsnd calc FUN_80062F98 and KON write with its CPU cycle "
                         "(retail/calc.csv; breakpoint core)")
    ap.add_argument("--range-trace", action="store_true",
                    help="retail: each range-law call FUN_8004E2F0 with the pairs it reads to retail/range.csv "
                         "(breakpoint core)")
    ap.add_argument("--ghost-trace", action="store_true",
                    help="retail: each after-image ghost FUN_80049348 draws to retail/ghosts.csv (breakpoint core)")
    ap.add_argument("--gte-at", default="", metavar="VA,..",
                    help="retail: the GTE control words at each execution of these addresses to gte.csv (breakpoint core)")
    ap.add_argument("--ribbon-trace", action="store_true",
                    help="retail: each streak-ribbon call FUN_801E1D98 with its seed word, anchor, "
                         "projected corners and GTE view registers to retail/ribbons.csv (breakpoint core)")
    ap.add_argument("--popup-trace", action="store_true",
                    help="retail: each damage numeral FUN_801DF6B8 projects, with its timer, anchor, corners, "
                         "ordering-table depth and GTE view, to retail/popups.csv (breakpoint core)")
    ap.add_argument("--hit-trace", action="store_true",
                    help="retail: each melee hit's rand() seed word to retail/hits.csv (breakpoint core), "
                         "which --strike-deal then deals in place of the spark-burst reading")
    ap.add_argument("--wrapper-trace", action="store_true",
                    help="retail: each capture-class damage roll (FUN_801DD4B0 / FUN_801DD6B4) to "
                         "retail/wrappers.csv (breakpoint core): power, slots, seed, stat words, the roll "
                         "words before and after the finisher")
    ap.add_argument("--rand-callers", action="store_true",
                    help="retail: each rand() draw (FUN_80056798) with its ra and the seed it steps from "
                         "(retail/randcall.csv; breakpoint core), and the engine's draws with their call "
                         "sites to engine-randcall.csv (LEGAIA_DIAG_RAND_CALLERS)")
    ap.add_argument("--voice-log", action="store_true",
                    help="retail: every SPU key-on's registers and libsnd record to retail/keyon.csv and the open "
                         "sequences' volume, tempo and flags to retail/seq.csv (breakpoint core); the engine writes "
                         "its own beside them whenever the recording holds one")
    ap.add_argument("--sfx-callers", action="store_true",
                    help="retail: log every call into the cue producers and routers with its ra "
                         "(retail/sfxcall.csv; breakpoint core)")
    ap.add_argument("--fx-spawns", action="store_true",
                    help="retail: log every effect-pool spawn (FUN_801DFDF0 / FUN_801DFDF8) and "
                         "prototype-table spawn (FUN_80050ED4) with its arguments, ra and the rand() "
                         "seed word (retail/fxspawn.csv; breakpoint core), and the engine's effect masters to "
                         "engine-fxspawn.csv (LEGAIA_DIAG_FX_SPAWNS)")
    ap.add_argument("--pose-objects", action="store_true",
                    help="retail: pose.csv, the summon creature's decoded object table at each burn emit "
                         "(breakpoint core; the engine half is LEGAIA_DIAG_CAST_PARTS's pose.csv)")
    ap.add_argument("--body-decode", action="store_true",
                    help="retail: decode.csv, each seat's body-pair store in FUN_8004998C (0x8004A5FC): "
                         "clip, cursor, pose centroid, facing, live and body pairs (breakpoint core)")
    ap.add_argument("--cd-trace", action="store_true",
                    help="retail: cd.csv, every libcd command, CdSync span, CD interrupt and its callbacks "
                         "with the CPU cycle, and each frame's CPU-done mark (breakpoint core)")
    ap.add_argument("--gpu-cost", action="store_true",
                    help="retail: also write gpu.csv, the frame-cost words and the GPU draw-time model "
                         "of the table drawn each vsync (scripts/ci/frame-cost-agreement.py reads it)")
    ap.add_argument("--retail-parts", action="store_true",
                    help="retail: parts.csv, every live move-VM part per vsync (the engine half is LEGAIA_DIAG_CAST_PARTS)")
    ap.add_argument("--prim-calls", action="store_true",
                    help="retail: primcall.csv, each prim dispatcher entry and cued leaf (breakpoint core)")
    ap.add_argument("--no-sound", action="store_true",
                    help="engine: keep the child's --no-audio (no audio director, no sfx.csv)")
    ap.add_argument("--no-ground", action="store_true", help="do not seat the combatants on retail's ground pairs")
    ap.add_argument("--no-body-seat", action="store_true",
                    help="spell film: leave the other bodies' clip cursors on the replay's own at the cast begin")
    ap.add_argument("--guard", default="", metavar="SEATS",
                    help="engine: party seats in the Spirit stance at the cast (comma list, `-` = none; "
                         "default: the recording's guard=, retail's +0x1DE == 4 at cast begin)")
    ap.add_argument("--no-state-rand", action="store_true",
                    help="--physical: leave the world rand() stream on the replay's own draws at the gate "
                         "(default: the state's seed word 0x80009010, LEGAIA_FILM_RAND; a --strike-deal re-seats it on each hit)")
    ap.add_argument("--no-state-yaw", action="store_true",
                    help="--physical: leave the action yaw counter ctx[+0x6DA] on the replay's own at the gate "
                         "(default: the state's word, LEGAIA_FILM_YAW)")
    ap.add_argument("--no-state-approach", action="store_true",
                    help="--physical: leave the block roll's approach terms ctx[+0x6D2] / ctx[+0x6D4] on the "
                         "replay's own at the gate (default: the state's words, LEGAIA_DIAG_FILM_APPROACH)")
    ap.add_argument("--rand-at", metavar="ST7:PHASE",
                    help="engine: hold the world rand() stream on retail's seed word under this cast key "
                         "(its last vsync there), so the arm that leaves it draws as retail's did")
    ap.add_argument("--no-cast-rand", action="store_true",
                    help="engine: a spell film enters the cast on the replay's own rand() stream, not on "
                         "retail's word under the cast's begin key (the default seat, LEGAIA_CAST_RAND_SEED)")
    ap.add_argument("--rand-track", action="store_true",
                    help="engine: seat every module-band pass on the rand() word retail's frame before it "
                         "ended on (a harness seat: an arm that draws each pass, such as Earthquake's "
                         "rocks, plays retail's draws)")
    ap.add_argument("--rand-force", action="store_true",
                    help="engine: open every pass of the film on the rand() word retail's pass opened on "
                         "(supersedes --rand-track; the strict score's forced run)")
    ap.add_argument("--retail-steps", action="store_true",
                    help="engine: run on the recording's own frame steps (a harness seat: it takes the "
                         "frame's cost out of what the film scores, so a law residual reads alone)")
    ap.add_argument("--gpu-cost-step", action="store_true",
                    help="engine: a battle pass's frame cost is max(its CPU term, the GPU draw-time model "
                         "of the frame drawn last) (LEGAIA_BATTLE_GPU_COST=1, opt-in; retail's "
                         "max(cpu, dma + draw) entry, docs/subsystems/battle-stage-camera.md)")
    ap.add_argument("--console-cd", action="store_true",
                    help="engine: price a voice clip's CD stop watch at a console's response time (opt-in, "
                         "LEGAIA_BATTLE_CD_TIMING=console), not the recording's and the default PCSX-Redux one")
    ap.add_argument("--played-queue", action="store_true",
                    help="--physical: leave the drive's own played queue (`b`) as the steer and add no "
                         "`q` rewrite of the state's queue; korb2_warhalf_strike's replay never reaches "
                         "its gate with both (the party wins first)")
    ap.add_argument("--strike-deal", action="store_true",
                    help="--physical: stand the engine's strike on the capture's queue, approach terms, "
                         "ATK and retail's word at each hit, so what differs is rules")
    ap.add_argument("--engine-env", action="append", default=[], metavar="K=V",
                    help="extra environment for the engine child (repeatable)")
    ap.add_argument("--out", help="output dir (default captures/cast-sequence/<state>_<spell>)")
    ap.add_argument("--recapture", action="store_true", help="re-run the retail capture")
    ap.add_argument("--retail-from", metavar="DIR",
                    help="use this finished retail recording (relative to the repo root) as <out>/retail, "
                         "symlinked; a film set names a re-pointed film's recording this way")
    ap.add_argument("--cast-ram", metavar="DIR",
                    help="a capture of the same state with a RAM image at the cast begin (LEGAIA_RAM_AT=0), read "
                         "for the backdrop's angle and the effect pool where the film's own recording holds no image")
    ap.add_argument("--rerecord", action="store_true",
                    help="run the engine recording even when its binary, command and inputs match the last one")
    ap.add_argument("--reseed", action="store_true", help="re-run retail-compare for the child command")
    ap.add_argument("--pin-seed", metavar="HEX",
                    help="the battle stream the seed tries first (LEGAIA_RC_PIN_SEED): a film set pins "
                         "each film to the stream it was baselined on, so a change to the draws before "
                         "the phase does not re-deal it")
    ap.add_argument("--engine-only", action="store_true", help="skip the retail stage (needs a cached capture)")
    ap.add_argument("--retail-only", action="store_true")
    ap.add_argument("--score-only", action="store_true")
    ap.add_argument("--learned", type=int, default=0, metavar="LEVEL",
                    help="both sides: the spell sits on the caster's list at this level "
                         "(off the list, a summon's hits read a wrapped level and cap at 9999)")
    ap.add_argument("--monster-hp", type=int, default=0, metavar="HP",
                    help="both sides: every living monster's HP at the inject / first prompt, "
                         "so the cast's whole damage shows in the HP columns")
    ap.add_argument("--level-up", default="", metavar="CHARS", dest="level_up",
                    help="both sides: roster slots (0 Vahn, 1 Noa, 2 Gala, comma list) whose experience stands "
                         "one short of the next level, so an end film's win levels them (a RAM poke on retail's side)")
    ap.add_argument("--party-hp", type=int, default=0, metavar="HP", dest="party_hp",
                    help="both sides: every standing party member's HP from the cast begin (1 lets a monster's "
                         "strike wipe a lone member, for an end film of a loss)")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--page", action="store_true",
                    help="film the browser play page beside the window and score it into <out>/page "
                         "(needs target/<profile>/legaia-page-film and a built play bundle)")
    ap.add_argument("--camera-only", action="store_true",
                    help="score only the camera channel (camera.csv); frames are read only until the "
                         "recording's drive seat is settled (drive-seek.txt)")
    a = ap.parse_args()
    if sum((a.spell is not None, a.item is not None, a.spirit, a.run, a.physical)) != 1:
        ap.error("give one of --spell, --item, --spirit, --run and --physical")
    a.category = 2
    global CAST_BEGIN
    if a.item is not None:
        a.category, a.spell = 1, a.item
    elif a.run:
        a.category, a.spell, CAST_BEGIN = 5, 0, (0x64, 0x68)
    elif a.spirit:
        a.category, a.spell, CAST_BEGIN = 4, 0, (0x46,)
    if a.battle_end and a.tail == 60:
        a.tail = 3000
        a.frames = max(a.frames, 9000)
    # The user's rule is retail states only. A state made on a patched disc
    # keeps the patched executable resident through every later load, and a
    # state saved from it (`--save-inject`) inherits it: the manifest's
    # `resident_patch` names those, and the driver refuses them unless told.
    patch = resident_patch_of(a.state)
    if patch and not a.allow_patched:
        print(f"[refuse] {a.state} holds a patched resident executable ({patch}); "
              "retail states only (--allow-patched to measure it anyway)")
        return 2

    out = Path(a.out) if a.out else REPO / "captures" / "cast-sequence" / f"{a.state}_{'strike' if a.physical else {1: 'item_', 4: 'spirit_', 5: 'run_'}.get(a.category, '') + format(a.spell, '02x')}"
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not a.no_build and not a.retail_only:
        lane_guards.warn_foreign_target_dir("cast-sequence")
        subprocess.run(["cargo", "build", "-p", "legaia-engine-shell", "-p", "psx-pcsx-redux", "--profile", PROFILE,
                        "--features", "legaia-engine-shell/oracles", "--bin", "legaia-engine", *(["-p", "legaia-page-film", "--bin",
                        "legaia-page-film"] if a.page else []), "--bin", "pcsxr-state"], cwd=REPO, check=True)
    if not a.score_only and not a.engine_only:
        if not run_retail(a, out):
            return 0 if not os.environ.get("LEGAIA_DISC_BIN") else 1
    if a.retail_only:
        return 0
    # The engine stage seeds its child from the recording state's RAM (the
    # frame-cost ring, the guard stance, the in-flight push), each read through
    # `pcsxr-state`. Without it every read returns `None` and the child runs on
    # its fallbacks with no error: the enemy films recorded so read `.03` to
    # `.10` under the image table (`korb2_aluru_cannon` `.849` for `.949`), the
    # opening pass priced on the lead-in's table and the first sixteen frames
    # a step slow. Refuse rather than measure that.
    if not a.score_only and not (REPO / "target" / PROFILE / "pcsxr-state").exists():
        print(f"[engine] FAILED: target/{PROFILE}/pcsxr-state is not built, and the child's state seeds "
              f"read through it: cargo build -p psx-pcsx-redux --profile {PROFILE} --bin pcsxr-state "
              "(or run without --no-build)")
        return 1
    if not a.score_only:
        lane_guards.require_oracles(EXE, "cast-sequence")
    if not a.score_only and not run_engine(a, out):
        return 1
    if not (out / "retail" / "meta.csv").exists():
        print(f"[score] no retail recording under {out / 'retail'}: engine side only")
        return 0
    rc = score(a, out)
    while rc == 0 and not a.score_only and settle_drive_seek(a, out):
        if not run_engine(a, out):
            return 1
        rc = score(a, out)
    if rc == 0 and a.page:
        rc = page_film(a, out)
    return rc


if __name__ == "__main__":
    sys.exit(main())
