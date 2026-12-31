#!/usr/bin/env python3
"""Score the engine's mix against real retail PCM, and ratchet it.

mednafen plays on from a library state while `-soundrecord` writes its output
to a WAV (`--capture`, needs mednafen and xvfb; the WAVs are Sony-derived and
stay under the gitignored `captures/audio-pcm/`). `legaia-engine pcm-retail`
then renders the same bars and scores them. See `docs/subsystems/audio/pcm.md`,
"Real retail PCM".

Two channels per state:

    track  the state's track from its libsnd read cursor on: sequencer + SPU
    core   the state's SPU resumed sample for sample, with the state's open
           sequence bitmap zeroed in a scratch copy so nothing writes a voice:
           the SPU model alone; ratchets its residual (dB) beside corr and level,
           since a sample-exact core reads 1.0000 whatever moves under it
    xa     the same recording of a state with a CD-XA clip sounding, the resumed
           SPU subtracted: the CD input against the channel through the port's
           rate converter and cue gain. Rate, level and waveform; not the start.
    emitter  the track channel with the state's own cue voices resumed into it:
           a looping positional emitter holds its voices for the whole recording.
           It is such a state's ratchet; its plain track score is kept as
           `place_corr` / `place_level`, where the score stands under the
           emitter's energy, printed by `--check` and never a drop. A state that is
           also a `cast` row keeps its track score the same way: the cast's voice
           is in the recording and not in the track render
    cast   the track channel with the engine's own cues mixed in: the fight
           seeded into a battle state by the retail comparison corpus's child,
           its mix recorded from the seed's gate on with the music bus silent
           (`LEGAIA_DIAG_AUDIO_WAV`), over the cast's own seconds, its world
           stream seated on the state's `rand()` word past the gate
           (`LEGAIA_SEAT_GATE_RAND`), and a voice the state's drive is reading
           stood where the state's stands when the replay's is more than a
           frame step off it (`LEGAIA_SEAT_GATE_XA_SECONDS`). A state inside
           the capture band's `0x6F` seek seats what the seek has left off the
           state's CD controller (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`)
    cast_core  the engine's cast against a recording of the state with its open
           sequence bitmap zeroed and the score's sounding voices stopped
           (`<label>.castcore.wav`; `.castcore_clock.wav`, the score played on
           at volume `0`, for `CAST_CORE_CLOCK_STATES`): the cue voices sounding at the state ring
           on, which the resumed SPU renders sample for sample, and the cast is
           all that moves, so no score reconstruction stands under it.
           Harness-only, beside `cast`; `cast_core_steps` is the same on the
           `cast_steps` run
    cast_steps  the cast channel with the engine's cast run on the recording's own
           frame steps (`<label>.steps` beside the WAV, mednafen's, from
           `scripts/mednafen/drive-timeline.py --steps-out`): the battle frame
           step is a measure of the emulated machine's frame cost, so this is
           the cast's sound with the two emulators' costs taken out. The step
           track opens on the state's own instant (a state inside the summon
           sustain names it by its band word, any other the capture's gate),
           and each battle ring cue keys
           a frame step after its push, where retail's drain keys it.
           Harness-only: `cast` stays the engine's own clock
    piece_<channel>_*  each cast channel refitted half a second at a time within four
           vsyncs of its one offset: the windows' correlation at that offset and
           at their own shift, and the mean shift in vsyncs. Report-only, never a
           drop (`docs/subsystems/audio/pcm-cast.md`, "The piecewise cast fit")

    mix    what the player hears: the engine's whole mix, both buses, from a state
           that plays on with no input into something that changes the sound (a
           fight's end and the field's return, a cutscene's fade, a minigame's
           front end), against the same seconds of the recording. The engine's
           own clock, frame steps and score, so no waveform lines up: each second is
           compared on its band envelopes (four bands and both sides, 20 a
           second) at its own best lag, where a neighbouring second shares it.
           `mix_within` is the share of seconds inside `MIX_WITHIN_DB`, `mix_lag`
           the widest lag of those seconds

    scripts/ci/audio-pcm.py --capture             # record what is missing, score
    scripts/ci/audio-pcm.py --capture --jobs 6    # the recordings side by side
    scripts/ci/audio-pcm.py --check               # fail below the baseline
    scripts/ci/audio-pcm.py --check --jobs 8      # states side by side, same report
    scripts/ci/audio-pcm.py --propose PATH        # candidate baseline (never the committed one)

Retail recordings (and the scratch states and frame steps they were recorded
from) live in `--out`; everything the engine writes - its cast renders, their
logs, the retail-compare seeds and the score JSONs - goes to `--work`, which
may not be `--out`. `captures/` is shared between checkouts, so a check reads
the retail folder and writes nothing into it; only `--capture` adds recordings
there. Paths under `--work` are never resolved through symlinks, so a link to a
retail file can not carry an engine render into the retail folder.

`--jobs` is how many states are scored at once. Each state's channels write files
named for the state, its lines are held and printed in the order the lists below
give, and the rows are merged in that order, so the report and the proposal are
the same bytes at any job count.

Exit 0 and a `[skip]` line when the recordings or the disc are missing, matching
the repo's disc-gated convention.
"""

import argparse
import concurrent.futures
import gzip
import itertools
import shlex
import json
import math
import os
import re
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "scripts" / "ci" / "audio-pcm-baseline.json"
PROFILE = "release-test"
TRACK_SECONDS = 45
CORE_SECONDS = 6
# Field, town, world map, battle, menu, title, minigames: a state's own cues
# stay in the recording, so a state without any scores the music cleanest.
STATES = [
    "title_screen_new_game",
    "mei_house_inside",
    "rimelm_wall_press_left",
    "keikoku_chest_pre",
    "sebucus_overworld_resident",
    "party_battle_gobu_gobu",
    "terra_party_battle",
    "menu_status_town",
    "minigame_slot_machine",
    "minigame_fishing",
    "minigame_baka_fighter",
    "noa_levelup_field_pre",
    "zeto_call_wave_mid_cast",
    "new_game_cutscene_intro_a",
    "ending_vignette_fullscreen",
    "rimelm_wall_press_down",
    "rimelm_npc_press_tetsu",
    "v0_1_post_battle_tetsu_town",
    "v0_1_pre_battle_tetsu",
    "door_warp_town01_to_map01",
    "keikoku_chest_open",
    "karisto_overworld_resident",
    "menu_status_field",
    "name_input_ui",
    "noa_levelup_field_post",
    "ending_vignette_biron",
    "v0_1_battle_command_menu",
    "menu_equipment_field",
    "menu_options_field",
    "door_warp_rim_elm_to_mei_house",
    "noa_levelup_banner",
    # A dialogue box over the field, the tutorial fight's loading screen and
    # first frame (the battle theme's opening bars, `2026` from event `29`), a
    # fight's turn menu on the overworld, the overworld beside a scene
    # entrance, a two-monster fight, two more credits frames (one in the black
    # between vignettes), the capture banner and the steal banner at a fight's
    # end, and the Equipment page in town.
    "v0_1_tetsu_dialogue_accept",
    "v0_1_battle_loading_tetsu",
    "v0_1_battle_start_tetsu",
    "overworld_battle_bg_angle_a",
    "keikoku_chest_preload",
    "enemy_ally_charm_gobu_slime",
    "ending_panel_corner",
    "ending_scene_load_gap",
    "rim_elm_gimard_seru_capture_after",
    "player_steal_skeleton_banner",
    "menu_equipment_town",
]
CORE_STATES = ["mei_house_inside", "keikoku_chest_pre", "title_screen_new_game"]
# The title screen times out into the attract sequence past this; the level-up
# banner's script leaves the victory theme seven seconds in.
# The capture banner's fight ramps its score down into the field return twelve
# seconds in.
SHORT_WINDOWS = {"title_screen_new_game": 10, "noa_levelup_banner": 7,
                 "rim_elm_gimard_seru_capture_after": 11}
# A state with a CD-XA one-shot sounding: the decoded channel it reads, where in
# that channel the state stands, and the stereo samples before the clip's stop.
# The start is on the converter's own six-step phase: it repeats every 6 samples,
# and three off reads a correlation of `0.991` against `0.999` on the same audio.
XA_STATES = {"battle_melee_hit_spark": ("XA2_file1_ch9.wav", 35891, 11025)}
# A state a looping emitter sounds through: the track alone reads its energy as
# level and correlation.
EMITTER_STATES = [
    "rimelm_wall_press_left",
    "rimelm_wall_press_down",
    "rimelm_npc_press_tetsu",
    "v0_1_post_battle_tetsu_town",
    "v0_1_pre_battle_tetsu",
    "v0_1_tetsu_dialogue_accept",
]
# Mid-cast battle states for the `cast` channel. The engine's recording runs from
# the seed's gate to `CAST_DONE_TAIL` vsyncs past the action SM's Done band, where
# the child plays on into its own next turn; the score is over that span. A state
# not in STATES is recorded for `CAST_RECORD_SECONDS` and scored on this channel
# alone.
CAST_STATES = [
    "zeto_call_wave_mid_cast",
    "zeto_big_wave_mid_cast",
    "cort_guilty_cross_mid_cast",
    "cort_mystic_shield_mid_cast",
    "theeder_summon_mid_cast",
    "zenoir_summon_mid_cast",
    "nighto_summon_mid_cast",
    "orb_summon_mid_cast",
    "swordie_summon_mid_cast",
    "gilium_summon_mid_cast",
    # Monster attacks and the boss's casts: Gimard's Tail Fire on its two
    # frames, Zora's Glare and Cort's Evil Seru Magic from inside the capture
    # band's `0x6F` seek (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`), Cort's Mystic Circle.
    "battle_gimard_tail_fire_a",
    "battle_gimard_tail_fire_b",
    "zora_glare_petrify_pre",
    "zora_glare_petrify_post",
    "cort_evil_seru_magic_mid_cast",
    "cort_mystic_circle_mid_cast",
    "evil_medallion_rage_battle",
    # The Delilas trio's duel finishers and the evolved Cort's two casts.
    "gi_delilas_blazing_slash_mid_cast",
    "che_delilas_megaton_press_mid_cast",
    "lu_delilas_plasma_strike_mid_cast",
    "cort_evolved_ultra_charge_mid_cast",
    "cort_evolved_final_crisis_mid_cast",
    # The rest of the Seru the library holds mid-cast.
    "vera_summon_mid_cast",
    "gizam_summon_mid_cast",
    "viguro_summon_mid_cast",
    "freed_summon_mid_cast",
    "nova_summon_mid_cast",
    "gola_gola_summon_mid_cast",
    "mushura_summon_mid_cast",
    "barra_summon_mid_cast",
    "aluru_summon_mid_cast",
    "slippery_summon_mid_cast",
    "iota_summon_mid_cast",
    "puera_summon_mid_cast",
    "juggernaut_summon_mid_cast",
    "meta_summon_mid_cast",
    "terra_summon_mid_cast",
    "ozma_summon_mid_cast",
    "palma_summon_mid_cast",
    "mule_summon_mid_cast",
    "horn_summon_mid_cast",
    "jedo_summon_mid_cast",
    # Party strikes and the fight's end: a melee impact, Vahn's arts string
    # that kills a skeleton into its steal banner, and Noa's last blow into
    # her level-up banner. `rim_elm_gimard_seru_capture_before` stands
    # partway into its action and the gate replays from the action's start,
    # about thirty vsyncs earlier than the recording opens, so it is not a
    # row.
    "battle_melee_hit_spark",
    "player_steal_skeleton_pre",
    "noa_levelup_fight_pre",
    # Terra's own strike, the AI companion's.
    "terra_party_battle_terra_string_pre",
    # A party's fight played on by the pad: Noa's auto string, Vahn's that ends
    # it, Noa's Spirit, Vahn's Hyper Elbow entered by its arrows and his
    # Healing Leaf, each from the first frame of the action.
    "party_battle_noa_string_pre",
    "party_battle_vahn_string_pre",
    "party_battle_gala_string_pre",
    "party_battle_noa_spirit_pre",
    "party_battle_vahn_hyper_elbow_pre",
    "party_battle_vahn_healing_leaf_pre",
    # The tutorial spar: Vahn's auto string on Tetsu, and Tetsu's own melee
    # string on Vahn, the one monster physical attack of the set.
    "tetsu_spar_vahn_string_pre",
    "tetsu_spar_tetsu_attack_pre",
]
# Cast states whose recording carries its own frame steps (`<label>.steps`) for
# the `cast_steps` channel, and how many mednafen frames the stepping logs: a
# frame-advance key the emulator drops repeats a vsync, so this runs past the
# cast's own length.
# Cast states whose cast-core recording keeps the score running at sequence
# volume `0` (`<label>.castcore_clock.wav`) instead of stopping it. Stopping
# the score takes the sequencer's CPU work out of the frame, and on a state
# whose frames sit on a step's edge that moves the frames: against their
# plain recordings the steal's stopped-score recording runs two vsyncs late
# from vsync `210` on and Rage's two to four early from its second second.
# Guilty Cross's keys its last cues a vsync late. Muted, each stands
# at lag `0` against its plain recording. A summon's duck re-volumes the
# sequence (`FUN_80067E9C`) and lifts the mute, so a ducked state stays on
# the stopped score (Theeder's muted recording plays its score at
# `+0.57` dB). See docs/subsystems/audio/pcm-residuals.md, "A shout on
# Mednafen's drive".
CAST_CORE_CLOCK_STATES = {
    "cort_guilty_cross_mid_cast",
    "evil_medallion_rage_battle",
    "player_steal_skeleton_pre",
}


def castcore_kind(label: str) -> str:
    """The cast-core recording's suffix: `castcore_clock` for a state the
    stopped score's lighter frames would move, `castcore` otherwise."""
    return "castcore_clock" if label in CAST_CORE_CLOCK_STATES else "castcore"


CAST_STEP_STATES = {
    "cort_guilty_cross_mid_cast": 1350,
    "zenoir_summon_mid_cast": 1650,
    "theeder_summon_mid_cast": 1900,
    "evil_medallion_rage_battle": 800,
    "gi_delilas_blazing_slash_mid_cast": 1300,
    "freed_summon_mid_cast": 2300,
    "party_battle_noa_string_pre": 700,
    "party_battle_vahn_string_pre": 700,
    "party_battle_gala_string_pre": 700,
    "terra_party_battle_terra_string_pre": 700,
    "party_battle_noa_spirit_pre": 900,
    "party_battle_vahn_hyper_elbow_pre": 900,
    "party_battle_vahn_healing_leaf_pre": 900,
    "tetsu_spar_vahn_string_pre": 400,
    "tetsu_spar_tetsu_attack_pre": 400,
}
# Of those, the states whose track is cut on `VSync`'s return word
# (`--vsync-steps-out`), which keeps an overrunning frame whole. A frame that
# sat in a summon module's own CD read loses its overrun: the engine's drive
# model times that read, and a track that carries it as well counts it twice.
VSYNC_CUT_STEP_STATES = {label for label in CAST_STEP_STATES if label.startswith(("party_battle_", "terra_party_battle_", "tetsu_spar_"))} | {
    "freed_summon_mid_cast",
}
CD_READ_OVERRUN = 10  # vsyncs: no frame's own work runs this far past its step


def without_cd_overruns(track: str) -> str:
    """A step track with the `over=` of every frame blocked in a CD read dropped."""
    return re.sub(r" over=(\d+)", lambda m: "" if int(m[1]) >= CD_READ_OVERRUN else m[0], track)


# States for the `mix` channel: the second the comparison opens on (a fight's
# replay stands anywhere in its score, so a battle end opens on the score's ramp)
# and the engine's length in seconds.
MIX_STATES = {
    "noa_levelup_fight_pre": (16, 39),
    "rim_elm_gimard_seru_capture_after": (12, 39),
    "minigame_muscle_dome": (1, 44),
    "minigame_baka_fighter": (0, 44),
    "new_game_cutscene_intro_a": (0, 44),
    "vahn_walks_out": (0, 44),
    "rim_elm_zoom_intro": (0, 44),
    # The victory theme under the level-up banner, its close and the field's
    # return.
    "noa_levelup_banner": (0, 44),
    # Field states heard through the walk film (MIX_FILM_STATES): two doors'
    # scenes and a chest, each standing mid-track.
    "door_warp_town01_to_map01": (0, 44),
    "door_warp_rim_elm_to_mei_house": (0, 44),
    "keikoku_chest_open": (0, 44),
    # The fishing shore, idle, its venue track stood on the state's bar
    # (MIX_SCORE_SEAT_STATES).
    "minigame_fishing": (0, 44),
    # A steal's banner, then the battle theme over an idle command menu
    # (MIX_IDLE_PROMPT_STATES).
    "player_steal_skeleton_banner": (0, 44),
    # A party's last string: the kill, the victory, the pose's voice and the
    # field's return.
    "party_battle_vahn_string_pre": (0, 44),
}
# Field states of MIX_STATES whose engine side is the walk film instead of the
# still's child: the film's session resumes the state as the walk films do
# (frame phase, records, placements) and stands its sounding score on the
# state's own bar (`LEGAIA_RC_WALK_WAV`), so a state that stands anywhere in
# its track is heard from there.
MIX_FILM_STATES = {
    "door_warp_town01_to_map01",
    "door_warp_rim_elm_to_mei_house",
    "keikoku_chest_open",
}
# Mix states of the still's child whose track the seed starts from its top
# where the state stands mid-track: the child stands its sounding score on
# the state's bar at the gate (`LEGAIA_SEAT_SCORE_STATE`), and cuts the
# cue voices its own departure scene left sounding when the state holds none
# (`LEGAIA_SEAT_GATE_CUE_VOICES`).
MIX_SCORE_SEAT_STATES = {"minigame_fishing", "player_steal_skeleton_banner", "party_battle_vahn_string_pre"}
# The win pose the recording of a mix state's victory picked (`_DAT_8007BD64`
# past the sequencer's phase 0, frame-stepped off the recording's state). The
# pick is two `rand()` draws some `180` vsyncs of idle draws past the kill, which
# the child's own frames do not reproduce, and a pose keys its voice on its own
# clip frame: `0x11`, `29` vsyncs in, where `0x13` keys the same voice at `42`.
MIX_WIN_POSE = {"party_battle_vahn_string_pre": 0x11}
# Battle mix states whose recording returns to the command menu and stays
# there, nobody on the pad: the child's drive lets go at the gate
# (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`) instead of committing the next round.
MIX_IDLE_PROMPT_STATES = {"player_steal_skeleton_banner"}
MIX_BANDS = ((40, 250), (250, 1000), (1000, 4000), (4000, 12000))
MIX_WITHIN_DB = 2.5  # a second's mean envelope difference
MIX_FLOOR_DB = 5.0  # both sides under this are silence
MIX_REACH_SECONDS = 2.0
MIX_SHARED_LAG = 2  # rows of twenty a second: how near two seconds' lags are one
MIX_WITHIN_SLACK = 0.05
MIX_LAG_SLACK = 0.1
MEDNAFEN_RECORD_GAIN = 0.75  # legaia_parity::pcm_retail's
CAST_DONE_TAIL = 20
CAST_RECORD_SECONDS = 40
OPEN_SEQUENCE_BITMAP = 0x1C_D2B8  # _DAT_801CD2B8, main-RAM offset
VOICE_RECORDS = 0x1C_DB50  # libsnd's per-voice records, 0x36 bytes each
SEQ_RECORD_TABLE = 0x1C_D2C0  # libsnd's per-slot record pointers, main-RAM offset
CUE_OWNER = 0x21  # a record's `+0x10` owner for the cue slot
ADSR_RELEASE = 3  # mednafen's ADSR.Phase for release
CORR_SLACK = 0.002
LEVEL_SLACK = 0.05
# The `core` channel's residual (dB under the recording): sample-exact cores sit
# on the recorder's own rounding, so a rise of a dB is a model change.
RESIDUAL_SLACK = 1.0


def state_file(label: str, library: Path, manifest: dict) -> Path | None:
    for s in manifest["scenarios"]:
        if s["label"] == label and s.get("backup_fingerprint"):
            p = library / "mednafen" / f"{s['backup_fingerprint']}.mcr"
            return p if p.exists() else None
    return None


def main_ram_offset(b: bytes | bytearray) -> int:
    """File offset of the `MainRAM.data8` value in a decompressed state."""
    name = b"MainRAM.data8"
    i = b.find(bytes([len(name)]) + name)
    if i < 0:
        raise RuntimeError("no MainRAM.data8 entry")
    return i + 1 + len(name) + 4


BATTLE_CTX_PTR = 0x07_BD24  # gp+0xA0C, the battle context pointer
SUMMON_SUSTAIN = 0x35
SUMMON_CLOSE_UP = (0x33, 0x34)


def band_instant(state: Path) -> str | None:
    """`state,phase,word` of a state that stands inside the summon sustain.

    The `cast_steps` run arms its step track on the first engine pass that
    leaves the action SM there with the band word `ctx[+0x6D8]` at or below
    the state's (`LEGAIA_DIAG_CAST_STEP_ARM`): the recording's frames open on the
    state's instant, and an arm that waits on the word reading exactly `0`
    (PROT 0908's arm 3) only meets it when they drain the word the state
    held. `None` outside `0x35`, where the word is no clock of the state's.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    if not ctx or ram[ctx + 0x07] != SUMMON_SUSTAIN:
        return None
    word = struct.unpack_from("<h", ram, ctx + 0x6D8)[0]
    return f"{ram[ctx + 0x07]},{ram[ctx + 0x279]},{word}" if word >= 0 else None


def arm_word_gate(drive: str) -> bool:
    """Whether a capture's drive gates on a directed module's arm word.

    A `0x70` capture whose body gates on a module countdown
    (`SpanGate::CaptureFade` with an arm word, the drive's kind `5` value
    `height/accum/phase/countdown`) is met on the replay's pass that lands the
    state's word: the pass the state stands behind, as the band word names a
    summon state's. `cort_guilty_cross_mid_cast` stands two vsyncs into that
    pass's frame; opened on the pass, the recording ran two vsyncs ahead of
    the state (arm 2 at `57` against the recording's `55`), which the cast
    offset fit took up (`-1391` samples, now `+83`).
    """
    f = drive.split(",")
    if len(f) < 9 or f[0] != "action" or f[7] != "5":
        return False
    parts = [p for p in f[8].split("/") if not p.startswith("y")]
    return len(parts) == 4 and parts[3] != str(PHASE_ONLY)


PHASE_ONLY = 2**31 - 1  # battle_drive::PHASE_ONLY: a capture placed by its arm alone


def close_up_lag(ram: bytes, gate: str) -> int | None:
    """Vsyncs from the still's gate to a state inside a summon's close-up.

    The gate `LEGAIA_CAPTURE_GATE` is the displayed frame's, two passes before
    the RAM the recording plays on from. The close-up's accumulator
    `ctx[+0x87C]` takes eight a vsync, and the gate's `k` field is its value on
    the displayed frame.
    """
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    shown = [int(f[1:]) for f in gate.split(",") if f[:1] == "k" and f[1:].isdigit()]
    if not ctx or ram[ctx + 0x07] not in SUMMON_CLOSE_UP or not shown:
        return None
    return max(struct.unpack_from("<I", ram, ctx + 0x87C)[0] - shown[0], 0) // 8


LAST_VSYNC = 0x07_97D4  # the vblank count libetc's `VSync` stored on its last return
VBLANKS = 0x07_A894  # its vblank counter
COST_RING = 0x08_4098  # 0x80084098, sixteen frame times in hblanks
COST_CURSOR = 0x07_B758  # gp+0x440, the slot the next frame stores to


def frame_phase(ram: bytes) -> int:
    """The vsync of its game frame a state was saved on.

    The pacer waits each frame out with `VSync(step)`, which stores the vblank
    count on return (`0x8005FC9C`), and the frame's pass runs from there.
    """
    return struct.unpack_from("<I", ram, VBLANKS)[0] - struct.unpack_from("<I", ram, LAST_VSYNC)[0]


def cost_ring(ram: bytes) -> str:
    """The frame pacer's history as `LEGAIA_DIAG_GATE_COST_RING` spells it."""
    entries = struct.unpack_from("<16H", ram, COST_RING)
    return f"{','.join(map(str, entries))};{struct.unpack_from('<I', ram, COST_CURSOR)[0] & 0xF}"


# The action states that poll the drive (`FUN_8003F2B8(1)`): the capture band's
# two, and the pre-action wait `0x0A`, which waits out the battle seek-ahead
# selector's `CdlSeekL` (`FUN_8004DA00`).
CAPTURE_POLLS = (0x0A, 0x6E, 0x6F)
CPU_HZ = 33_868_800
VSYNC_HZ = 59.826
LOGICAL_SEEK_VSYNCS = 2  # battle_cd_drive::LOGICAL_SEEK_VSYNCS


def mednafen_var(b: bytes, name: str, after: int = 0) -> int | None:
    """A mednafen state variable: `[len][name][u32 size][bytes]`, little-endian."""
    key = bytes([len(name)]) + name.encode()
    i = b.find(key, after)
    if i < 0:
        return None
    at = i + len(key)
    size = struct.unpack_from("<I", b, at)[0]
    signed = size == 4 and name == "PSRCounter"
    return int.from_bytes(b[at + 4 : at + 4 + min(size, 4)], "little", signed=signed)


PRE_ACTION = 0x0A  # the action SM's wait ahead of an action's seed pass


def state_action(state: Path) -> int | None:
    """The action state `ctx[+0x07]` a battle state stands in; `None` with no context."""
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    return ram[ctx + 0x07] if ctx else None


def state_clip_cursors(state: Path, displayed: str) -> str:
    """`displayed`'s `slot:clip:cursor` rows with each cursor read live off the anim node.

    A still's seats (`LEGAIA_SEAT_BATTLE_CLIPS`) name the keyframe on screen, two
    game frames behind the RAM. A recording starts at the RAM's instant: the
    seat's node `+0x22C`, cursor `+0x68`.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    party = ram[struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF]
    out = []
    for row in filter(None, displayed.split(",")):
        slot, clip, _ = row.split(":")[:3]
        seat = int(slot) if int(slot) < party else 3 + int(slot) - party
        actor = struct.unpack_from("<I", ram, BATTLE_ACTOR_TABLE + 4 * seat)[0] & 0x1F_FFFF
        node = struct.unpack_from("<I", ram, actor + 0x22C)[0] & 0x1F_FFFF
        out.append(f"{slot}:{clip}:{struct.unpack_from('<H', ram, node + 0x68)[0]}")
    return ",".join(out)


def pending_item(state: Path, drive: str) -> str | None:
    """`seat,item,target` where the drive's party seat (`action,<seat>,..`) holds an Item.

    The seat's category `+0x1DE` reads `1`, its queue's first byte `+0x1DF` the
    item and `+0x1DD` the target.
    """
    f = drive.split(",")
    if f[0] != "action" or int(f[1]) > 2:
        return None
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    actor = struct.unpack_from("<I", ram, BATTLE_ACTOR_TABLE + 4 * int(f[1]))[0] & 0x1F_FFFF
    if not actor or ram[actor + 0x1DE] != 1:
        return None
    return f"{f[1]},{ram[actor + 0x1DF]},{ram[actor + 0x1DD]}"


FRAME_STEP = 0x393  # 0x1F800393 in the scratchpad
PRE_ACTION_TAIL = 1.7  # vsyncs


def pre_action_wait(seek: float, step: int, phase: int) -> int:
    """Vsyncs the replay's `0x0A` is held for `seek` vsyncs of physical seek.

    `0x0A` polls the drive once a game frame, and leaves on the first frame that
    opens `PRE_ACTION_TAIL` past the seek's end. Eight frame-stepped recordings
    bound that tail between `1.45` and `1.97`, and any value in between holds
    every state for the same vsyncs. The lower bound is Gala's string (a seek of
    `2.55` vsyncs, which leaves on vsync `6` at step `2` and not on `4`), the
    upper one `noa_levelup_fight_pre` (`4.03`, on `6`).

    `phase` is how far into its frame the state was saved. It counts towards the
    frames the seek spans and not towards the hold: the replay's gate opens a
    fresh frame, so holding it for the same frames keeps the passes, and their
    `rand()` draws, level with retail's (`overworld_vahn_string_pre`, a vsync in,
    waits three passes). The hold is a vsync short of the last frame's opening,
    so a gate a vsync off the state's own still leaves on the same frame.
    """
    frames = math.ceil((seek + PRE_ACTION_TAIL + phase) / step)
    return max(frames * step - 1, 1)


def capture_read_left(state: Path) -> int | None:
    """Vsyncs of the seek a state inside a drive poll (`CAPTURE_POLLS`) has left.

    The seed stands the engine on the state's action with an idle drive, so its
    band leaves `0x6F` on its first pass where retail's waits out the `CdlSeekL`
    `0x6E` issued, and its `0x0A` leaves where retail's waits out the battle
    seek-ahead selector's. Mednafen's CD controller holds what is left of it: the
    physical seek's cycles (`PSRCounter` while `DriveStatus` is `2`) and the
    logical seek after it, the engine's `LOGICAL_SEEK_VSYNCS` in the capture
    band. Ahead of an action the wait is counted in game frames
    (`pre_action_wait`), the engine's model aside. A harness seat
    (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`); `None` outside those states or with no seek
    in flight.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    if not ctx or ram[ctx + 0x07] not in CAPTURE_POLLS:
        return None
    cdc = max(b.find(b"CDC"), 0)
    status, psr = mednafen_var(b, "DriveStatus", cdc), mednafen_var(b, "PSRCounter", cdc)
    if status == 2 and psr and psr > 0:
        if ram[ctx + 0x07] == PRE_ACTION:
            at = b.find(b"ScratchRAM.data8") + 16 + 4 + FRAME_STEP
            return pre_action_wait(psr * VSYNC_HZ / CPU_HZ, b[at] or 2, frame_phase(ram))
        return -(-psr * VSYNC_HZ // CPU_HZ) + LOGICAL_SEEK_VSYNCS
    return None


def summon_seek_left(state: Path) -> int | None:
    """Vsyncs a summon state inside a CD seek, its side-band stage down, has left of it.

    `DriveStatus` `2` is the physical seek, `PSRCounter` cycles from its end with
    the logical seek behind it; `-2` is that tail, under a vsync from done. The
    seek is the battle selector's or the module's own, whichever the child's module
    stands on at the gate. A harness seat (`LEGAIA_DIAG_GATE_SEEK_LEFT`); `None` outside the sustain `0x35`,
    behind the side-band stage, or with no seek in flight.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    if not ctx or ram[ctx + 0x07] != SUMMON_SUSTAIN or ram[ctx + 0x276]:
        return None
    cdc = max(b.find(b"CDC"), 0)
    status, psr = mednafen_var(b, "DriveStatus", cdc), mednafen_var(b, "PSRCounter", cdc)
    if status == 2 and psr and psr > 0:
        return int(-(-psr * VSYNC_HZ // CPU_HZ)) + LOGICAL_SEEK_VSYNCS
    return 1 if status == 0xFFFF_FFFE else None


DRIVE_READING = 5  # mednafen's DriveStatus while it reads data
XA_DRIVE_WORD = 0x7_BC20  # _DAT_8007BC20, set while a battle CD-XA clip plays


# Sectors the decoded voice trails the head past the channel's own place in the
# interleave: channel `c`'s audio stands `c + 2.6` sectors behind `CurSector` less
# `SeekTarget` (Ultra Charge `0`: `865` against `862.0`; Final Crisis `1`: `37`
# against `33.7`; Mystic Circle `4`: `604` against `597.3`; Guilty Cross `5`:
# `174` against `166.2`; Call Wave `0`: `15` against `12.9`; the melee spark's
# `9`: `154` against `142.4`, each read off its recording against the decoded
# channel).
XA_DECODE_LAG_SECTORS = 2.6
CD_SECTORS_PER_SECOND = 150  # a double-speed read


def gate_xa_seconds(state: Path) -> float | None:
    """How far into a sounding battle clip the state's voice stands, in seconds.

    A state saved inside a cast's voice holds the drive reading the clip
    (`DriveStatus` `5`, the drive word `0x8007BC20` set), its head `CurSector`
    past the `CdlSetloc` target `SeekTarget` the clip started from, filtering
    channel `FilterChan`. The replay's gate is matched on the game's clock
    (Ultra Charge's arm countdown), and retail's frames that overrun their
    step move the wall clock under the voice without moving that countdown, so
    the replay's voice can stand elsewhere in its clip. A harness seat
    (`LEGAIA_SEAT_GATE_XA_SECONDS`); `None` with no clip being read.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    if not struct.unpack_from("<I", ram, XA_DRIVE_WORD)[0]:
        return None
    cdc = max(b.find(b"CDC"), 0)
    status = mednafen_var(b, "DriveStatus", cdc)
    head, start = mednafen_var(b, "CurSector", cdc), mednafen_var(b, "SeekTarget", cdc)
    chan = mednafen_var(b, "FilterChan", cdc) or 0
    if status != DRIVE_READING or head is None or start is None or head < start:
        return None
    return max(head - start - chan - XA_DECODE_LAG_SECTORS, 0) / CD_SECTORS_PER_SECOND


RAND_SEED_WORD = 0x9010  # 0x80009010, the BIOS rand() seed word


def state_rand_seed(state: Path) -> int:
    """The state's BIOS `rand()` seed word (`0x80009010`): the world stream at
    the state's own instant. A harness seat (`LEGAIA_SEAT_GATE_RAND`) at the
    cast recording's gate, so a draw the cast makes past it (an arts shout's
    clip pick) draws from retail's stream, not the seed's replay of the fight.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    return struct.unpack_from("<I", b, main_ram_offset(b) + RAND_SEED_WORD)[0]


SFX_CURSOR_WORD = 0x7_B7D4  # gp+0x4BC, the cue drainer's one-shot cursor


def state_cue_voices(state: Path) -> int:
    """The cue voices sounding at the state: libsnd voice records the cue slot
    owns (`+0x10 == 0x21`) whose last read envelope `+0x06` is not zero."""
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    base = main_ram_offset(b)
    return sum(
        1 for v in range(24)
        if b[base + VOICE_RECORDS + v * 0x36 + 0x10] == CUE_OWNER
        and struct.unpack_from("<H", b, base + VOICE_RECORDS + v * 0x36 + 6)[0]
    )


def state_sfx_cursor(state: Path) -> int:
    """The cue drainer's one-shot cursor (`gp+0x4BC`) at the state.

    A harness seat (`LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR`) at the cast recording's
    gate: the cursor counts every one-shot voice keyed since boot, and the
    seed's replay of the fight keyed another history, so its first cue would
    take another voice than retail's and cut another held cue.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    return struct.unpack_from("<i", b, main_ram_offset(b) + SFX_CURSOR_WORD)[0] & 0xFF


def state_ring_cursor(state: Path) -> int | None:
    """The battle cue ring's write cursor `ctx[+0x9]` at the state, `None` with no
    context. A harness seat (`LEGAIA_DIAG_SEAT_GATE_RING_CURSOR`): it counts every
    cue the fight pushed, and the drain walks the slots in order, so it decides
    which of two cues of one pass keys first and on which voice."""
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    ctx = struct.unpack_from("<I", ram, BATTLE_CTX_PTR)[0] & 0x1F_FFFF
    return ram[ctx + 0x9] & 3 if ctx else None


BATTLE_ACTOR_TABLE = 0x1C_9370  # 0x801C9370, the battle actor pointers by seat


def state_seat_hp(state: Path) -> str:
    """Every battle seat's HP `+0x14C` at the state, `-1` for an empty seat.

    A harness seat (`LEGAIA_SEAT_GATE_HP`) at the cast recording's gate: the
    seed stands the fight on the state's HP and then replays the action the
    state stands in, so a string the state's HP already carries comes off a
    second time, and the hits past the gate meet another kill threshold and
    another block gate than retail's.
    """
    raw = state.read_bytes()
    b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    ram = b[main_ram_offset(b):][:0x20_0000]
    out = []
    for seat in range(8):
        actor = struct.unpack_from("<I", ram, BATTLE_ACTOR_TABLE + 4 * seat)[0] & 0x1F_FFFF
        out.append(struct.unpack_from("<H", ram, actor + 0x14C)[0] if actor else -1)
    return ",".join(str(v) for v in out)


def silenced_copy(state: Path, out: Path, stop_score: bool = False,
                  keep_clock: bool = False) -> None:
    """A copy of a state whose game code writes no more sequence voices.

    With `stop_score` the score's sounding voices stop too: every voice whose
    libsnd record (`0x801CDB50 + v * 0x36`) names a sequence, not the cue slot
    `0x21` at `+0x10`, has its envelope zeroed in release. A held note would
    otherwise ring on, and a summon's duck re-volumes it (`FUN_80067E9C`), which
    a resumed SPU does not; the cue voices sounding at the state ring on.
    """
    raw = state.read_bytes()
    b = bytearray(gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw)
    base = main_ram_offset(b)
    at = base + OPEN_SEQUENCE_BITMAP
    if keep_clock:
        # The score plays on, its work in every frame, at sequence volume `0`:
        # each open slot's channel record (`*(0x801CD2C0 + slot * 4)`) `+0x58` /
        # `+0x5A`, which the key-on chain `FUN_80067550` folds into every note.
        bitmap = struct.unpack_from("<H", b, at)[0]
        for slot in range(16):
            if bitmap & (1 << slot):
                rec = struct.unpack_from("<I", b, base + SEQ_RECORD_TABLE + slot * 4)[0]
                if rec & 0xFF00_0000 == 0x8000_0000:
                    struct.pack_into("<HH", b, base + (rec & 0x1F_FFFF) + 0x58, 0, 0)
    else:
        b[at : at + 2] = struct.pack("<H", 0)
    if stop_score:
        spu = max(b.find(b"SPU"), 0)
        for v in range(24):
            if b[base + VOICE_RECORDS + v * 0x36 + 0x10] == CUE_OWNER:
                continue
            for name, value in (("ADSR.EnvLevel", 0), ("ADSR.Phase", ADSR_RELEASE)):
                set_mednafen_var(b, f"Voices[{v}].{name}", value, spu)
    out.write_bytes(gzip.compress(bytes(b), 1))


def set_mednafen_var(b: bytearray, name: str, value: int, after: int = 0) -> None:
    """Overwrite a mednafen state variable found as `mednafen_var` reads it."""
    key = bytes([len(name)]) + name.encode()
    i = b.find(key, after)
    if i < 0:
        raise KeyError(name)
    at = i + len(key)
    size = struct.unpack_from("<I", b, at)[0]
    b[at + 4 : at + 4 + size] = value.to_bytes(size, "little")


# Each recording gets its own X server. `xvfb-run -a` moves on from a number in
# use, but two started together can pick the same one: start them apart.
_server_num = itertools.count(200)


def record(state: Path, wav: Path, seconds: int, disc: Path) -> None:
    """Run mednafen from `state` until `wav` holds `seconds` of output."""
    wav.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="audio-pcm-") as t:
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
        # `-autosave` loads the state before the first frame runs, so the
        # recording's sample 0 is the state.
        shutil.copy(state, home / "mcs" / "state.mca")
        partial = wav.with_suffix(".partial.wav")
        partial.unlink(missing_ok=True)
        cmd = [
            "xvfb-run", "-a", "-n", str(next(_server_num)), "-s", "-screen 0 800x600x24",
            "mednafen", "-autosave", "1", "-filesys.fname_state", "state.%X",
            "-sound.rate", "44100", "-sound.driver", "sdl", "-video.driver", "softfb",
            "-video.fs", "0", "-psx.input.port1", "gamepad",
            "-soundrecord", str(partial), str(stage / disc.with_suffix(".cue").name),
        ]
        env = dict(os.environ, MEDNAFEN_HOME=str(home), SDL_AUDIODRIVER="dummy",
                   MEDNAFEN_ALLOWMULTI="1")
        want = seconds * 44100 * 4 + 44
        p = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             start_new_session=True)
        try:
            for _ in range(seconds * 80):
                time.sleep(0.25)
                if partial.exists() and partial.stat().st_size >= want:
                    break
                if p.poll() is not None:
                    break
        finally:
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGTERM)
            p.wait()
        if not partial.exists() or partial.stat().st_size < want:
            raise RuntimeError(f"mednafen wrote too little for {state.name}")
        partial.replace(wav)


def capture_missing(want, library: Path, manifest: dict, out: Path, disc: Path, jobs: int) -> None:
    """Record every missing WAV, `jobs` mednafens at a time.

    Each recording is a private home, disc stage and X server, and the run is
    deterministic in emulated time however slowly it goes, so running them side
    by side leaves the WAVs' bytes as they are.
    """
    def track(label: str, state: Path, wav: Path) -> None:
        record(state, wav, TRACK_SECONDS, disc)

    def core(label: str, state: Path, wav: Path) -> None:
        silent = out / f"{label}.core.mcr"
        silenced_copy(state, silent)
        record(silent, wav, CORE_SECONDS, disc)

    def cast(label: str, state: Path, wav: Path) -> None:
        record(state, wav, CAST_RECORD_SECONDS, disc)

    def cast_core(label: str, state: Path, wav: Path) -> None:
        silent = out / f"{label}.castcore.mcr"
        silenced_copy(state, silent, stop_score=True)
        record(silent, wav, CAST_RECORD_SECONDS, disc)

    def cast_core_clock(label: str, state: Path, wav: Path) -> None:
        silent = out / f"{label}.castcore_clock.mcr"
        silenced_copy(state, silent, stop_score=True, keep_clock=True)
        record(silent, wav, CAST_RECORD_SECONDS, disc)

    tasks = []
    for labels, suffix, fn in ((STATES, "", track), (CAST_STATES, "", cast),
                               (MIX_STATES, "", track),
                               (CAST_STATES, ".castcore", cast_core),
                               (sorted(CAST_CORE_CLOCK_STATES), ".castcore_clock", cast_core_clock),
                               (CORE_STATES, ".core", core), (XA_STATES, ".core", core)):
        for label in filter(want, labels):
            state = state_file(label, library, manifest)
            wav = out / f"{label}{suffix}.wav"
            if state is not None and not wav.exists() and not any(t[2] == wav for t in tasks):
                tasks.append((fn, label, wav, state))
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        for f in [pool.submit(fn, label, state, wav) for fn, label, wav, state in tasks]:
            f.result()
    # The frame steps step the emulator by hand, one at a time.
    for label, frames in CAST_STEP_STATES.items():
        steps = out / f"{label}.steps"
        if want(label) and not steps.exists() and state_file(label, library, manifest):
            with tempfile.TemporaryDirectory(prefix="audio-pcm-steps-") as t:
                subprocess.run([sys.executable, str(REPO / "scripts" / "mednafen" / "drive-timeline.py"),
                                label, "--frames", str(frames), "--settle", "0.15",
                                "--display", str(next(_server_num)), "--out", str(Path(t) / "t.csv"),
                                "--vsync-steps-out" if label in VSYNC_CUT_STEP_STATES else "--steps-out",
                                str(Path(t) / "steps")], check=True)
                track_text = (Path(t) / "steps").read_text()
                steps.write_text(without_cd_overruns(track_text) if label in VSYNC_CUT_STEP_STATES else track_text)


# The report lines of the task this thread runs, held so `side_by_side` can print
# every task's in report order.
_task = threading.local()


def say(line: str) -> None:
    _task.lines.append(line)


def score(exe: Path, args: list[str], wav: Path, samples: int, out: Path) -> dict:
    env = dict(os.environ)
    env.setdefault("RUST_LOG", "error")
    cmd = [str(exe), "pcm-retail", *args, "--retail-wav", str(wav), "--samples", str(samples),
           "--json", str(out)]
    out.unlink(missing_ok=True)
    # A pass the score never gets back to (a position before its last Loop
    # Start) is no error: the caller takes the pass that exists.
    run = subprocess.run(cmd, cwd=REPO, env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    for line in run.stdout.splitlines():
        say(line)
    if run.returncode != 0:
        return {"corr_median": -1.0, "level_db": 0.0}
    s = json.loads(out.read_text())
    # Every window of the recording under the silence floor scores nothing, and
    # the oracle's empty score reads corr `0` and level `0` dB: an unscored row
    # must not pass for a level match, so it reads as a failed score instead.
    if s.get("windows", 1) == 0:
        say(f"[unscored] {out.name}: every window of {wav.name} is silent")
        return {"corr_median": -1.0, "level_db": 0.0}
    return s


def piece_rows(channel: str, s: dict) -> dict:
    """A cast channel's piecewise fit (`pcm-retail`'s `cast_piece`): each half second's
    cue correlation at its own shift and how far that shift sits from the one
    whole-cast offset `<channel>_corr` is scored at. Report-only (`piece_`): a
    cast whose keys drift partway through scores its `cast_corr` on the stretch
    the one offset fits, and these name what the rest does."""
    p = s.get("cast_piece")
    if not p or not p.get("windows"):
        return {}
    return {f"piece_{channel}_corr": p["corr_median"],
            f"piece_{channel}_at_offset": p["corr_at_offset"],
            f"piece_{channel}_shift": p["lag_mean_vsyncs"]}


def held_cue_voices(log: Path) -> int | None:
    """The cue voices the child's gate held (`held cue voices N` in its log)."""
    try:
        text = log.read_text(errors="replace")
    except OSError:
        return None
    for line in text.splitlines():
        if "held cue voices " in line:
            return int(line.rsplit("held cue voices ", 1)[1].rstrip(")").strip() or -1)
    return None


# `--own-step`: the rows on the engine's own clock drop the still's pins on the frame step.
OWN_STEP = False


def engine_cast_wav(exe: Path, label: str, eng: Path, library: Path, disc: Path,
                    steps: Path | None = None, fresh: bool = False,
                    mix_seconds: int | None = None, own_step: bool | None = None,
                    pad: str | None = None, extra: dict[str, str] | None = None) -> Path | None:
    """The engine's mix of a battle state's cast, the music bus silent.

    `extra` is set in the child's environment ahead of everything named here.

    With `own_step` the child drops the still's pins on the frame step
    (`LEGAIA_BATTLE_PARTY_STEP=0`, `LEGAIA_BATTLE_FRAME_STEP`): under them it
    runs the capture's step whatever its frames cost.

    With `mix_seconds` it is the whole mix instead, that long, whatever the state
    (`<label>.mix.wav`): a state with no gate opens on the tick its still is taken.
    `pad` then plays from there (`A-B:BTN,...` in vsyncs of the recording).

    The retail comparison corpus seeds the state (its image child, kept with
    `LEGAIA_RC_CHILD_LOG=1`); the child is run again with its director on a
    device-less output, reading the disc's CD-XA, and records from its gate on.
    With `steps`, the recorded run takes that frame-step track
    (`LEGAIA_CAST_STEP_TRACK`) and writes `<label>.steps.cast.wav`. With
    `fresh`, the cue voices already sounding at the gate are left out
    (`LEGAIA_DIAG_AUDIO_WAV_FRESH`, `<label>[.steps].fresh.cast.wav`): the
    `cast_core` channels render the state's own held cues off its resumed SPU,
    and the engine's copies of them would sound twice.

    Every file lands in `eng` (the engine side, `--work`), never beside the retail WAVs.
    """
    rc = eng / f"{label}.rc"
    extracted = REPO / "extracted"
    env = dict(os.environ, LEGAIA_RC_CHILD_LOG="1", RUST_LOG="error", XMODIFIERS="@im=none", **(extra or {}))
    kept = rc / "engine" / f"{label}.cmd.sh"
    # A fresh run follows the plain one, which has just kept the child's command.
    if not (fresh and kept.exists()):
        subprocess.run([str(exe), "retail-compare", "--out", str(rc), "--library", str(library),
                        "--extracted-root", str(extracted), "--manifest",
                        str(REPO / "scripts" / "scenarios.toml"), "--images", "--filter", f"={label}"],
                       cwd=REPO, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not kept.exists():
        say(f"[cast] {label}: retail-compare kept no child command")
        return None
    toks = shlex.split(kept.read_text())
    work, rest = Path(toks[1]), toks[3:]
    i = 0
    while i < len(rest) and "=" in rest[i] and not rest[i].startswith("/"):
        k, v = rest[i].split("=", 1)
        env[k] = v
        i += 1
    if (OWN_STEP and not steps) if own_step is None else own_step:
        env.pop("LEGAIA_BATTLE_PARTY_STEP", None)
        env.pop("LEGAIA_BATTLE_FRAME_STEP", None)
    args = [t for t in rest[i + 1:] if t != "--no-audio"]
    # The child exits when its frame tick passes with the frame untaken.
    if "--screenshot-tick" in args:
        j = args.index("--screenshot-tick") + 1
        if mix_seconds and "LEGAIA_BATTLE_DRIVE" not in env:
            env["LEGAIA_DIAG_AUDIO_WAV_FROM_TICK"] = args[j]
            if pad:
                args += ["--pad-script", shifted_pad(pad, int(args[j]))]
        if mix_seconds and pad and "LEGAIA_BATTLE_DRIVE" in env:
            # A driven state's tick is known only as its gate is met, so its presses count from there,
            # up to the fight's end: the field behind it is not the one the state stood in.
            env["LEGAIA_DIAG_CAST_SEQ_END_PRESSES"] = gate_presses(pad)
        args[j] = "40000"
    if "--extracted-root" in args:
        j = args.index("--extracted-root")
        args[j : j + 2] = ["--disc", str(disc)]
    stem = f"{label}.steps" if steps else label
    stem += ".mix" if mix_seconds else ".fresh.cast" if fresh else ".cast"
    # Absolute for the child (it runs in its own work dir), but not resolved:
    # a symlink here is unlinked, not followed into the folder it points at.
    wav = Path(os.path.abspath(eng / f"{stem}.wav"))
    wav.unlink(missing_ok=True)
    if steps:
        env["LEGAIA_CAST_STEP_TRACK"] = str(steps.resolve())
        # On retail's steps a ring cue keys where retail's does, a frame step
        # after the pass that pushed it (`LEGAIA_DIAG_CAST_RING_AT_FRAME_END`); on
        # the engine's own steps that lag is on steps retail does not run.
        env["LEGAIA_DIAG_CAST_RING_AT_FRAME_END"] = "1"
        # A track whose lines carry the frame's measured time (hblanks, the
        # pacer's ring) keys each batch on the vsync its drain ran in instead.
        env["LEGAIA_DIAG_CAST_RING_AT_FRAME_COST"] = "1"
        manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
        if (st := state_file(label, library, manifest)) and (at := band_instant(st)):
            env["LEGAIA_DIAG_CAST_STEP_ARM"] = at
        else:
            # The recording's frames open on the state, which the gate names.
            # The child's default opening is the acting seat's cast begin
            # (`0x28` / `0x3C`), which a party strike never enters: the
            # Rage string ran its whole recording on the engine's own steps.
            env["LEGAIA_DIAG_CAST_SEQ_BEGIN"] = "gate"
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())
    # The gate places a summon band's state at its arm's entry; the band word
    # places it inside the arm (`slippery_summon_mid_cast` stands `8` vsyncs into
    # arm 2), so the recording opens there.
    if st := state_file(label, library, manifest):
        raw = st.read_bytes()
        b = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
        ram = b[main_ram_offset(b):][:0x20_0000]
        at, lag = band_instant(st), close_up_lag(ram, env.get("LEGAIA_CAPTURE_GATE", ""))
        if at:
            env["LEGAIA_DIAG_AUDIO_WAV_ARM"] = at
        elif lag is not None:
            env["LEGAIA_DIAG_AUDIO_WAV_LAG"] = str(lag)
    # A `0x70` capture gated on its module's arm word is met on the pass that
    # lands the state's word, so that gate names the state's pass too.
    arm_word = arm_word_gate(env.get("LEGAIA_BATTLE_DRIVE", ""))
    # So does the wait ahead of an action's seed pass, which a replay whose last
    # frames cost more leaves on a longer step.
    if st and (at or lag is not None or arm_word or state_action(st) == PRE_ACTION):
        # Each clock names the state's pass, and the state stands this far
        # behind it, on this history of frame times.
        env["LEGAIA_DIAG_AUDIO_WAV_PHASE"] = str(frame_phase(ram))
        env["LEGAIA_DIAG_GATE_COST_RING"] = cost_ring(ram)
    if (st := state_file(label, library, manifest)) and (left := capture_read_left(st)):
        env["LEGAIA_SEAT_CAPTURE_SEEK_LEFT"] = str(int(left))
    if (st := state_file(label, library, manifest)) and (left := summon_seek_left(st)):
        env["LEGAIA_DIAG_GATE_SEEK_LEFT"] = str(left)
    if st := state_file(label, library, manifest):
        env["LEGAIA_SEAT_GATE_RAND"] = str(state_rand_seed(st))
        env["LEGAIA_DIAG_SEAT_GATE_SFX_CURSOR"] = str(state_sfx_cursor(st))
        env["LEGAIA_SEAT_GATE_HP"] = state_seat_hp(st)
        if (cursor := state_ring_cursor(st)) is not None:
            env["LEGAIA_DIAG_SEAT_GATE_RING_CURSOR"] = str(cursor)
        if state_action(st) == PRE_ACTION and "LEGAIA_BATTLE_GROUND_SNAP" in env:
            # The seed pass ahead recentres the formation on where it stands.
            env["LEGAIA_SEAT_GATE_GROUND"] = env["LEGAIA_BATTLE_GROUND_SNAP"]
            env["LEGAIA_SEAT_GATE_CLIPS"] = state_clip_cursors(st, env.get("LEGAIA_SEAT_BATTLE_CLIPS", ""))
            if item := pending_item(st, env.get("LEGAIA_BATTLE_DRIVE", "")):
                # The drive's pad commits an Attack; the item's turn is seeded
                # at the prompt instead, as the cast films seed theirs.
                env["LEGAIA_BATTLE_INFLIGHT"] = item
                env["LEGAIA_DIAG_INFLIGHT_CATEGORY"] = "1"
    if (st := state_file(label, library, manifest)) and (at := gate_xa_seconds(st)) is not None:
        env["LEGAIA_SEAT_GATE_XA_SECONDS"] = f"{at:.6f}"
    if not mix_seconds and (st := state_file(label, library, manifest)):
        # A vertical blank that keys notes costs the battle frame it falls in,
        # and the replay's score stands on another bar than the state's.
        env["LEGAIA_DIAG_FILM_SCORE_STATE"] = str(st.resolve())
    if fresh:
        env["LEGAIA_DIAG_AUDIO_WAV_FRESH"] = "1"
    env.update({
        "LEGAIA_AUDIO_DETACHED": "1",
        # The frame is not taken: the child plays on past its gate.
        "LEGAIA_DIAG_CAPTURE_TICK": "40000",
        "LEGAIA_DIAG_AUDIO_WAV": str(wav),
        "LEGAIA_DIAG_AUDIO_WAV_SECONDS": str(CAST_RECORD_SECONDS),
        "LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL": str(CAST_DONE_TAIL),
    })
    if mix_seconds:
        env.update({"LEGAIA_DIAG_AUDIO_WAV_SECONDS": str(mix_seconds), "LEGAIA_DIAG_AUDIO_WAV_BUS": "all"})
        # The capture drive answers every command prompt; a state whose
        # recording sits on the prompt lets go of it at the gate.
        if label in MIX_IDLE_PROMPT_STATES or pad:
            env["LEGAIA_DIAG_CAST_SEQ_BEGIN"] = "gate"
        if (pose := MIX_WIN_POSE.get(label)) and env.get("LEGAIA_BATTLE_DRIVE"):
            env["LEGAIA_BATTLE_DRIVE"] += f",W{pose}"
        if (label in MIX_SCORE_SEAT_STATES or pad) and (st := state_file(label, library, manifest)):
            env["LEGAIA_SEAT_SCORE_STATE"] = str(st)
            # The seed departs from a scene whose emitter sounds; a state
            # with no cue voice was reached from where none did.
            if state_cue_voices(st) == 0:
                env["LEGAIA_SEAT_GATE_CUE_VOICES"] = "0"
        del env["LEGAIA_DIAG_AUDIO_WAV_DONE_TAIL"]
    log = eng / f"{stem}.log"
    with log.open("w") as f:
        subprocess.run([str(exe), *args], cwd=work, env=env, stdout=f, stderr=subprocess.STDOUT,
                       timeout=900)
    if not wav.exists():
        say(f"[cast] {label}: the child wrote no recording (see {log})")
        return None
    return wav


def shifted_pad(pad: str, by: int) -> str:
    """A film's pad script (`A-B:BTN,...`, B exclusive) as `--pad-script` takes it
    (B inclusive), `by` ticks later."""
    out = []
    for item in filter(None, pad.split(",")):
        span, _, button = item.partition(":")
        a, _, b = span.partition("-")
        out.append(f"{int(a) + by}-{int(b) - 1 + by}:{button.title()}")
    return ",".join(out)


def gate_presses(pad: str) -> str:
    """A film's pad script as presses counted from the recorder's gate
    (`LEGAIA_DIAG_CAST_SEQ_END_PRESSES`)."""
    out = []
    for item in filter(None, pad.split(",")):
        span, _, button = item.partition(":")
        a, _, b = span.partition("-")
        out.append(f"g+{a}:{button.title()}:{int(b) - int(a)}")
    return ",".join(out)


def engine_film_wav(exe: Path, label: str, eng: Path, library: Path, seconds: int,
                    pad: str = "900-901:L2") -> Path | None:
    """The engine's whole mix of a field state from the walk film's session, idle (or
    under `pad`) for `seconds` (`LEGAIA_RC_WALK_WAV`, `<label>.mix.wav`): the hosts' audio
    director behind a detached output, the score stood on the state's bar."""
    eng.mkdir(parents=True, exist_ok=True)
    wav = Path(os.path.abspath(eng / f"{label}.mix.wav"))
    wav.unlink(missing_ok=True)
    env = dict(os.environ, RUST_LOG="error", XMODIFIERS="@im=none",
               LEGAIA_RC_WALK_FILM=pad, LEGAIA_RC_WALK_POKE="",
               LEGAIA_RC_WALK_OUT=str(eng / f"{label}.film.csv"),
               LEGAIA_RC_WALK_TICKS=str(seconds * 60), LEGAIA_RC_WALK_AUDIO="1",
               LEGAIA_RC_WALK_WAV=str(wav))
    with (eng / f"{label}.mix.log").open("w") as f:
        subprocess.run([str(exe), "retail-compare", "--out", str(eng / f"{label}.rc"),
                        "--library", str(library), "--extracted-root", str(REPO / "extracted"),
                        "--manifest", str(REPO / "scripts" / "scenarios.toml"),
                        "--filter", f"={label}"],
                       cwd=REPO, env=env, stdout=subprocess.DEVNULL, stderr=f, timeout=900)
    if not wav.exists():
        say(f"[mix] {label}: the film wrote no recording (see {eng / f'{label}.mix.log'})")
        return None
    return wav


# The cast_core score under which a gate that held cue voices takes the fresh
# recording: at or above it the held voices' second copy moved no row by more
# than `0.005`, and the fresh run costs a second child.
FRESH_BELOW = 0.99


def cast_core_score(exe: Path, label: str, work: Path, library: Path, disc: Path, silent: Path,
                    core_wav: Path, cast: Path, steps: Path | None,
                    reach: list[str] | None = None) -> dict | None:
    """The `cast_core` score of one cast recording against `<label>.castcore.wav`.

    The resumed SPU renders the state's held cue voices, and a child whose gate
    held its own copies of them sounds them a second time. Where the child's
    log names any (`held cue voices N`) and the plain recording scores under
    `FRESH_BELOW`, the child runs again with them left out
    (`LEGAIA_DIAG_AUDIO_WAV_FRESH`) and that recording is the score.
    """
    stem = f"{label}.steps" if steps else label
    run = lambda wav, name: score(exe, ["--resume-state", str(silent), "--cast-wav", str(wav),
                                        *(reach or [])],
                                  core_wav, (wav.stat().st_size - 44) // 4, work / name)
    k = run(cast, f"{stem}.castcore.json")
    if held_cue_voices(work / f"{stem}.cast.log") == 0 or k["corr_median"] >= FRESH_BELOW:
        return k
    fresh = engine_cast_wav(exe, label, work, library, disc, steps, fresh=True)
    return run(fresh, f"{stem}.fresh.castcore.json") if fresh else None


def band_envelopes(wav: Path, gain: float, vsync_hz: float):
    """`wav`'s level in dB, a row every three vsyncs: `MIX_BANDS`, then each side.

    Retail's vsyncs run at `VSYNC_HZ` and the engine's film at `60`. On a common
    clock of seconds the engine would read `0.1` s early after `35` s.
    """
    import numpy as np

    raw = wav.read_bytes()[44:]
    pcm = np.frombuffer(raw[: len(raw) // 4 * 4], "<i2").reshape(-1, 2) / gain
    n, hop = 4096, 44100 * 3 / vsync_hz
    window = np.hanning(n)[:, None]
    f = np.fft.rfftfreq(n, 1 / 44100)
    rows = []
    for k in range(max(0, int((len(pcm) - n) / hop))):
        i = int(k * hop)
        p = np.abs(np.fft.rfft(pcm[i : i + n] * window, axis=0)) ** 2
        rows.append([p[(f >= lo) & (f < hi)].sum() for lo, hi in MIX_BANDS] + [*p.sum(axis=0)])
    return np.maximum(10 * np.log10(np.array(rows) * 8 / 3 / (n * n) + 1e-3), MIX_FLOOR_DB)


def mix_score(retail: Path, engine: Path, opens: int) -> dict:
    """The `mix` channel: two seconds of envelopes a second, each at the lag of
    the engine's that fits it best within `MIX_REACH_SECONDS`.

    A score that starts late is late in every second after it, and the spans
    overlap, so a lag no neighbouring second shares is a bar that repeats and
    not a time: such a second is read at its nearest neighbour's shared lag.
    """
    import numpy as np

    r = band_envelopes(retail, MEDNAFEN_RECORD_GAIN, VSYNC_HZ)
    e = band_envelopes(engine, 1.0, 60.0)
    span, reach = 40, int(MIX_REACH_SECONDS * 20)
    starts = range(opens * 20, min(len(r), len(e) - reach) - span, 20)
    off = [{d: np.abs(r[i : i + span] - e[i + d : i + d + span]).mean()
            for d in range(-min(reach, i), reach + 1)} for i in starts]
    best = [min(o, key=lambda d: (o[d], abs(d))) for o in off]
    shared = [k for k in range(len(best))
              if any(abs(best[k] - n) <= MIX_SHARED_LAG for n in best[max(k - 1, 0) : k] + best[k + 1 : k + 2])]
    inside, widest = 0, 0.0
    for k, i in enumerate(starts):
        d = best[k]
        if shared and k not in shared:
            near = best[min(shared, key=lambda n: abs(n - k))]
            d = near if near in off[k] else d
            say(f"[mix] {engine.name}: {i / 20:.0f} s fits {best[k] / 20:+.2f} s alone, read at {d / 20:+.2f} s")
        mad = off[k][d]
        if mad <= MIX_WITHIN_DB:
            inside += 1
            widest = max(widest, abs(d) / 20)
        else:
            diff = (r[i : i + span] - e[i + d : i + d + span]).mean(axis=0)
            mark = "  " + " ".join(f"{v:+.1f}" for v in diff)
            say(f"[mix] {engine.name}: {i / 20:.0f} s is {mad:.1f} dB off at {d / 20:+.2f} s (bands, L, R:{mark})")
    return {"mix_within": inside / max(len(best), 1), "mix_lag": widest}


def side_by_side(tasks: list[tuple], jobs: int, cost=lambda t: 0):
    """Run `(fn, *args)` tasks `jobs` at a time, costliest first; yield their
    results in the list's order, each after printing the lines it said."""
    def run(task: tuple) -> tuple[list[str], object]:
        _task.lines = lines = []
        try:
            return lines, task[0](*task[1:])
        except BaseException:
            # The lines before a failure say where it was.
            print("\n".join(lines), flush=True)
            raise

    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        futures = {i: pool.submit(run, tasks[i])
                   for i in sorted(range(len(tasks)), key=lambda i: -cost(tasks[i]))}
        try:
            for i in range(len(tasks)):
                lines, value = futures[i].result()
                for line in lines:
                    print(line, flush=True)
                yield value
        except BaseException:
            pool.shutdown(wait=False, cancel_futures=True)
            raise


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--capture", action="store_true", help="record the WAVs that are missing")
    ap.add_argument("--check", action="store_true", help="assert the baseline")
    ap.add_argument("--propose", help="write a candidate baseline to this path")
    ap.add_argument("--filter", help="only labels containing this (comma = any of several)")
    ap.add_argument("--jobs", type=int, default=4,
                    help="states scored, and --capture's recordings made, side by side (same report at any count)")
    ap.add_argument("--out", default=str(REPO / "captures" / "audio-pcm"),
                    help="the retail recordings (written only by --capture)")
    ap.add_argument("--work", default=str(REPO / "target" / "audio-pcm"),
                    help="the engine's renders, logs and score JSONs (never --out)")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--own-step", action="store_true",
                    help="drop the still's pins on the frame step (`LEGAIA_BATTLE_PARTY_STEP=0`) from the casts "
                         "played on the engine's own clock: a pinned cast runs the capture's step whatever its "
                         "frames cost. The baseline's rows are taken with them")
    a = ap.parse_args()
    global OWN_STEP
    OWN_STEP = a.own_step
    if a.propose and Path(a.propose).resolve() == BASELINE.resolve():
        ap.error("--propose never writes the committed baseline")

    disc = os.environ.get("LEGAIA_DISC_BIN")
    library = Path(os.environ.get("LEGAIA_SAVES_LIBRARY", REPO / "saves" / "library"))
    if not disc or not Path(disc).exists() or not library.is_dir():
        print("[skip] disc image or save library not found")
        return 0
    disc = Path(disc)
    out = Path(a.out)
    if not a.capture and not out.is_dir():
        print(f"[skip] no recordings folder {out} (run with --capture)")
        return 0
    out.mkdir(parents=True, exist_ok=True)
    work = Path(a.work)
    (work / "mix").mkdir(parents=True, exist_ok=True)
    if work.resolve() == out.resolve():
        ap.error("--work must not be the retail folder --out")

    def silenced(label: str, kind: str, state: Path, stop_score: bool = False) -> Path:
        """The silenced scratch state: the retail folder's when it was recorded
        from one, otherwise a fresh copy on the engine side."""
        kept = out / f"{label}.{kind}.mcr"
        if kept.exists():
            return kept
        made = work / f"{label}.{kind}.mcr"
        if not made.exists():
            silenced_copy(state, made, stop_score=stop_score, keep_clock=kind == "castcore_clock")
        return made
    manifest = tomllib.loads((REPO / "scripts" / "scenarios.toml").read_text())

    if not a.no_build:
        subprocess.run(
            ["cargo", "build", "-p", "legaia-engine-shell", "--profile", PROFILE,
             "--features", "oracles", "--bin", "legaia-engine"],
            cwd=REPO, check=True,
        )
    exe = Path(os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target" / PROFILE / "legaia-engine")
    want = lambda label: not a.filter or any(f in label for f in a.filter.split(","))
    if a.capture:
        capture_missing(want, library, manifest, out, disc, a.jobs)

    def track_rows(label: str) -> dict:
        state = state_file(label, library, manifest)
        wav = out / f"{label}.wav"
        if state is None or not wav.exists():
            return {}
        # A state can sit on a later pass of its score, with its own tick phase
        # against the vsync. `0` finds the pass whose wait matches the state's;
        # a state whose wait no pass reproduces takes whichever early pass fits.
        seconds = SHORT_WINDOWS.get(label, TRACK_SECONDS)
        s = max(
            (score(exe, ["--label", label, "--pass", p], wav, seconds * 44100, work / f"{label}.json")
             for p in ("0", "1", "2")),
            key=lambda r: r["corr_median"],
        )
        rows = {"track_corr": s["corr_median"], "track_level": s["level_db"]}
        if label in CAST_STATES:
            # The recording holds the cast's voice and cues, which the track
            # render does not: where the score stands, not how it sounds. The
            # cast channel renders both, and is the state's ratchet.
            rows = {"place_corr": s["corr_median"], "place_level": s["level_db"]}
        if label in EMITTER_STATES:
            # An emitter sounds through the whole recording and the track
            # render holds none of it, so the plain track score reads the
            # emitter's energy as a loss: it says where the score stands
            # (`place_*`, reported and never ratcheted), and the state's
            # ratchet is the emitter channel.
            rows = {"place_corr": s["corr_median"], "place_level": s["level_db"]}
            e = max(
                (score(exe, ["--label", label, "--pass", p, "--cue-voices"], wav, seconds * 44100,
                       work / f"{label}.emitter.json")
                 for p in ("0", "1", "2")),
                key=lambda r: r["corr_median"],
            )
            rows |= {"emitter_corr": e["corr_median"], "emitter_level": e["level_db"]}
        return rows

    def cast_rows(label: str) -> dict:
        state = state_file(label, library, manifest)
        wav = out / f"{label}.wav"
        if state is None or not wav.exists():
            return {}
        cast = engine_cast_wav(exe, label, work, library, disc)
        if cast is None:
            return {}
        # A state seated inside a CD seek: its gate can stand a frame step and
        # the seek's rounded-up vsync off the state's instant.
        reach = ["--cast-reach-extra", "1"] if capture_read_left(state) else []
        samples = (cast.stat().st_size - 44) // 4
        c = max(
            (score(exe, ["--label", label, "--pass", p, "--cast-wav", str(cast), *reach], wav, samples,
                   work / f"{label}.cast.json")
             for p in ("0", "1", "2")),
            key=lambda r: r["corr_median"],
        )
        if d := c.get("cast_drive"):
            # The voice past the cast's CD-seek wait is aligned on its own, within
            # the seek window (docs/subsystems/audio.md): reported, never silent.
            vs = 737.1365
            say(f"[cast] {label}: CD-seek wait {d['held_ticks']} ticks; voice "
                f"{(d['voice_offset'] - d['offset']) / vs:+.1f} vsyncs past the cast's offset, "
                f"window {d['window'][0] / vs:+.1f}..{d['window'][1] / vs:+.1f} vsyncs")
        rows = {"cast_corr": c["corr_median"], "cast_level": c["level_db"]}
        rows |= piece_rows("cast", c)
        kind = castcore_kind(label)
        core_wav = out / f"{label}.{kind}.wav"
        if core_wav.exists():
            silent = silenced(label, kind, state, stop_score=True)
            k = cast_core_score(exe, label, work, library, disc, silent, core_wav, cast, None, reach)
            if k and k["corr_median"] >= 0:
                rows |= {"cast_core_corr": k["corr_median"], "cast_core_level": k["level_db"]}
                rows |= piece_rows("cast_core", k)
        steps = out / f"{label}.steps"
        if steps.exists() and (sc := engine_cast_wav(exe, label, work, library, disc, steps)):
            samples = (sc.stat().st_size - 44) // 4
            c = max(
                (score(exe, ["--label", label, "--pass", p, "--cast-wav", str(sc), *reach], wav, samples,
                       work / f"{label}.steps.cast.json")
                 for p in ("0", "1", "2")),
                key=lambda r: r["corr_median"],
            )
            rows |= {"cast_steps_corr": c["corr_median"],
                     "cast_steps_level": c["level_db"]}
            rows |= piece_rows("cast_steps", c)
            if core_wav.exists():
                silent = silenced(label, kind, state, stop_score=True)
                k = cast_core_score(exe, label, work, library, disc, silent, core_wav, sc, steps, reach)
                if k and k["corr_median"] >= 0:
                    rows |= {"cast_core_steps_corr": k["corr_median"],
                             "cast_core_steps_level": k["level_db"]}
                    rows |= piece_rows("cast_core_steps", k)
        return rows

    def mix_rows(label: str) -> dict:
        state = state_file(label, library, manifest)
        wav = out / f"{label}.wav"
        if state is None or not wav.exists():
            return {}
        opens, seconds = MIX_STATES[label]
        if label in MIX_FILM_STATES:
            mix = engine_film_wav(exe, label, work / "mix", library, seconds)
        else:
            # A play session prices its own frames; the still's pin would hold the capture's step.
            mix = engine_cast_wav(exe, label, work / "mix", library, disc, mix_seconds=seconds, own_step=True)
        return mix_score(wav, mix, opens) if mix else {}

    def core_rows(label: str) -> dict:
        state = state_file(label, library, manifest)
        wav = out / f"{label}.core.wav"
        if state is None or not wav.exists():
            return {}
        silent = silenced(label, "core", state)
        s = score(exe, ["--resume-state", str(silent)], wav, CORE_SECONDS * 44100,
                  work / f"{label}.core.json")
        return {"core_corr": s["corr_median"], "core_level": s["level_db"],
                "core_residual": s.get("residual_db", 0.0)}

    def xa_rows(label: str) -> dict:
        channel, start, samples = XA_STATES[label]
        state = state_file(label, library, manifest)
        wav = out / f"{label}.core.wav"
        decoded = REPO / "extracted" / "XA_WAV" / channel
        if state is None or not wav.exists() or not decoded.exists():
            return {}
        silent = silenced(label, "core", state)
        s = score(exe, ["--resume-state", str(silent), "--xa-wav", str(decoded),
                        "--xa-start", str(start)], wav, samples, work / f"{label}.xa.json")
        return {"xa_corr": s["corr_median"], "xa_level": s["level_db"]}

    tasks = [(fn, label) for fn, labels in ((track_rows, STATES), (cast_rows, CAST_STATES),
                                            (mix_rows, MIX_STATES),
                                            (core_rows, CORE_STATES), (xa_rows, XA_STATES))
             for label in filter(want, labels)]

    def cost(task: tuple) -> int:
        """A cast plays its child, and one with frame steps plays it again: begun
        last, one of those would be the whole run's tail."""
        fn, label = task
        if fn is mix_rows:
            return 1
        return 0 if fn is not cast_rows else 2 if label in CAST_STEP_STATES else 1

    results: dict[str, dict] = {}
    for (_, label), rows in zip(tasks, side_by_side(tasks, a.jobs, cost)):
        if rows:
            results.setdefault(label, {}).update(rows)

    if not results:
        print("[skip] no recordings (run with --capture)")
        return 0
    rounded = {k: {c: round(v, 4) for c, v in r.items()} for k, r in results.items()}
    if a.propose:
        # Where a piece's own search landed is a reading, not a score to hold.
        held = {n: {k: v for k, v in r.items() if not k.endswith(("_at_offset", "_shift"))} for n, r in rounded.items()}
        Path(a.propose).write_text(json.dumps({"states": held}, indent=2, sort_keys=True) + "\n")
        print(f"[propose] wrote {a.propose}")
    if a.check:
        if not BASELINE.exists():
            print(f"[no baseline] {BASELINE.relative_to(REPO)} is not committed yet")
            return 0
        base = json.loads(BASELINE.read_text())["states"]
        drops = []
        for label, chans in rounded.items():
            for c, v in chans.items():
                was = base.get(label, {}).get(c)
                if c.startswith("place_"):
                    print(f"[place] {label}.{c}={v}" + ("" if was is None else f" (was {was})"))
                elif c.startswith("piece_"):
                    print(f"[piece] {label}.{c}={v}" + ("" if was is None else f" (was {was})"))
                elif was is None:
                    print(f"[new] {label}.{c}={v}")
                elif c.endswith("corr") and v < was - CORR_SLACK:
                    drops.append(f"{label}.{c}: {was} -> {v}")
                elif c == "mix_within" and v < was - MIX_WITHIN_SLACK:
                    drops.append(f"{label}.{c}: {was} -> {v}")
                elif c == "mix_lag" and v > was + MIX_LAG_SLACK:
                    drops.append(f"{label}.{c}: {was} -> {v} s")
                elif c.endswith("level") and abs(v) > abs(was) + LEVEL_SLACK:
                    drops.append(f"{label}.{c}: {was} -> {v}")
                elif c.endswith("residual") and v > was + RESIDUAL_SLACK:
                    drops.append(f"{label}.{c}: {was} -> {v} dB")
        for d in drops:
            print(f"[drop] {d}")
        print(f"audio-pcm check: {len(drops)} drop(s)")
        return 1 if drops else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
