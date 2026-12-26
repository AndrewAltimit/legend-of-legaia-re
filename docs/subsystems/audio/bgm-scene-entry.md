# BGM: scene entry and battle music

Part of [audio](../audio.md): what a scene entry has to do before its music can start, which track
a fight plays, and how the music changes at the start and end of a fight.

<a id="the-cold-scene-entry-sequence-and-what-each-missing-step-sounds-like"></a>

## Cold scene entry

A host or headless driver that enters a scene from cold has to run three steps in order. Leaving
out any of them gives a silent scene:

| Step | Kernel | Skipping it |
|---|---|---|
| 1. Free-roam story staging | `World::seed_free_roam_story_baseline` | The entry script's authored pause parks the track: a sequencer attaches on the first frame and its playhead never leaves tick 0. |
| 2. Live field entry | `BootSession::enter_field_live` (browser: the same pair in `runtime.rs`) | `load_scene` alone installs no field record, so the field VM steps nothing and op `0x35` never executes. |
| 3. Global-pool start hook | `BgmDirector::start_owned_vab` | Every real music cue is a global id, so a director that leaves this on the trait's no-op default plays nothing while looking fully wired. |

```mermaid
sequenceDiagram
    participant H as Host or headless driver
    participant W as World + field VM
    participant R as SceneHost router
    participant D as BGM director
    participant M as Mixer, SPU + Sequencer
    H->>W: 1. seed_free_roam_story_baseline
    H->>W: 2. enter_field_live, installs the field record
    W->>W: entry script runs op 0x35 sub-op 1, global id
    W->>R: FieldEvent Bgm
    R->>D: 3. start_owned_vab with the music_01 entry bytes
    D->>M: upload the entry's VAB, attach its Sequencer
```

### Story flags on a cold entry

A scene's entry script can start its track and pause it at once for a story moment, and a later
cutscene restarts it. Rim Elm's opening is the case ([case
notes](case-notes.md#rim-elms-opening-and-its-attack)). A scene-picker or `--scene` entry runs the
entry script without that cutscene, so the authored pause would never end. The free-roam setup
(`World::seed_free_roam_story_baseline`) therefore drops a sub-op 2 issued inside the scene-entry
window, on picker entries only; the new-game chain keeps the pause. The same setup seeds the flags
that select a story version of a scene, such as `town0c`'s blown gate, because those flags can
select the track as well. Tests: `engine-scene-host/tests/free_roam_staging_disc.rs`.

<a id="the-battle-sound-set-picks-the-fights-track"></a>

## Battle track selection

The field script chooses the track a fight plays; the formation does not. Op `0x35` sub-op `7`
stores the battle sound set to `_DAT_8007B880`: its operand as a signed halfword, or `-1` when the
operand's high byte is `0xFF` (`lbu v1,0x1(s6)` over the little-endian halfword,
`0x801E01DC..0x801E0208`; the shipped operands are `0..=8` and `0xFFFF`). The scene map-init
`FUN_8003AEB0` zeroes it on every entry (`0x8003B4F8`).

The battle intro `FUN_801CF5BC` reads it at four points:

| Phase | Set `N >= 0` | Set `-1` |
|---|---|---|
| Phase 0 (`0x801CF678..0x801CF6A0`) | fades the field track over `100` vsyncs (`FUN_80062004`), heard only for `N > 0` | leaves the field track playing |
| Phase 2 | loads battle bundle `0x36F + N` (`0x370` for `N = 0` when `DAT_8007B64B` is set) | loads nothing |
| Six vsyncs ahead of the end (`0x801CF898..0x801CF8B4`) | keys the field track off (`FUN_80026740`) | leaves the field track playing |
| Completion arm | releases the field slot and starts the battle sequence | leaves the field track playing |

A `-1` fight therefore keeps the track its event started with sub-op `9` just before, and the
track word `0x8007BAC8` names that track for the whole fight. Gaza on `korb3` and the first Nivora
duel are the cases. The completion arm also zeroes the set after the fight whose first monster is
`0xA6`.

Each bundle of the battle bank (extraction `877 + N`) carries a byte-identical copy of one
`music_01` score. Bundles `0..9` hold `2026`, `2027`, `2028`, `2030`, `2032`, `2031`, `2051`,
`2067`, `2061` and `2075` (`music_labels::BATTLE_BANK_BGM_IDS`, pinned by
`engine-scene-host/tests/battle_bank_bgm_disc.rs`). The evolved-Cort fight selects `8`.

<a id="battlefield-swap"></a>

### Port of the battle track

The port sends battle music through the same dispatch as field music. `World::set_battle_bgm`
configures a battle track id, the live gameplay loop queues an ordinary
`FieldEvent::Bgm{sub_op: 1}` start for it at the intro's end (`swap_to_battle_bgm`) and resumes
the stashed field track on battle end (`restore_field_bgm`). Both run through the host's
`AudioDirector` `start_inner` path; the battle id resolves like any op-`0x35` id
(`music_bank_entry_bytes` → `start_owned_vab`). The default battle track is the global id `2026`
(`music_labels::BATTLE_THEME_1_BGM_ID`, retail's `battle_id == 0` bundle `0x36F` = extraction 877
= sound-test #26), installed by `LiveLoopOpts::playable()`, so both hosts change tracks without
per-scene configuration.

`World::swap_to_battle_bgm` follows the sound set: no swap and no stash for `-1`, the bank's track
for `N > 0`, the configured theme for `0`.

A direct entry into a scripted fight (`play-window --battle <row>`, the retail comparison corpus's
battle seed) runs without the record that picks its music, so it replays the record's op-`0x35`
words through the field VM's own handler (`World::replay_scripted_battle_score`). It takes the
last track start before the record's `3E FF <row>` with the control words after it, then the last
sound-set selection (`man_field_scripts::walk_battle_entry_scores`). The Gaza, first-Nivora and
evolved-Cort fights then play their event's theme.

Two conditions apply to that replay:

- The words are replayed only when every flag the record raises on the way to its entry op is up
  (`World::scripted_battle_record_ran`), because a random roll can land on the same formation row
  ([`teien`](case-notes.md#formation-rows-shared-with-random-encounters)).
- A record that starts no track before its entry op fights under the word of the script arm that
  spawned it, so the replay first runs the start the spawner runs under the flag that guards the
  spawn (`man_field_scripts::spawn_flag_arm_words`), then the record's own sound set
  ([`nilboa`](case-notes.md#formation-rows-shared-with-random-encounters)).

<a id="the-battle-music-timeline"></a>

## Music at the start of a fight

With sound set `0`, the field track stops as the transition begins, only the battle-start cue
plays for over two seconds, and the theme starts with the fight. A set above `0` fades the field
track as the spin starts and cuts it at the end, and `-1` plays it through.

The fade is a decrescendo of the halved audio level over `100` vsyncs, one step a vsync. On `garmel`
(set `4`, Zeto; `scripts/mednafen/play-words.py garmel_zeto_threshold`) the sequence volume runs from
`107` to `7` between vsyncs `1875` and `1975` and the track is off by `2017`, where the game mode
reads `0x14`.

The table comes from `autorun_battle_harvest.lua` with `LEGAIA_AUDIO_LOG=1`, which logs both sound
sources per vsync through a walked fight: `teien_field_run` into a set-`0` fight, counted from the
mode-`8` store (`T`) and from the fight's end (`E`, mode `2`).

| Vsync | Retail | Cause |
|---|---|---|
| `T` | mode `8`, the field sequence plays | `FUN_801DA51C`'s hand-off |
| `T + 3` | field sequence stopped (flag `0x2`, then `0x20`), volume `0`: its notes cut, their release unheard | the intro init `FUN_801CE8CC`: `FUN_80026740(0x8007052C)` under `_DAT_8007B880 == 0` (`0x801CEB58..0x801CEB70`) |
| `T + 7` | three cue voices: the battle-start sound | phase 0's ring store |
| `T + 80` | the field's last envelopes reach `0` | |
| `T + 139` | mode `0x14`, source 5 attached and playing | the completion arm: `FUN_8001E54C(5, ..)` + `FUN_80026478(0x8007056C)` (`0x801CF91C..0x801CF930`) |
| `E` | mode `2`, the battle sequence plays on | |
| `E + 121` | it ramps down one step a vsync, over `129` vsyncs | the field init's `FUN_80062004(.., 0xB4)` on the battle source, while the map reads |
| `E + 251` | the field source plays from its head | the init's poller |
| `E + 306` | mode `3`, the first field frame | |

Phase 2 only reads the bundle: its `FUN_800567A8` is the debug print of `battle bgm %d`.

### Port of the intro

- `World::silence_field_audio_for_intro` keys off the track (sub-op `3`, set `0` only) and voices
  `0x10..0x17` on the third tick of the held mode-`8` window, `T + 3`. The init's key-offs precede
  its display capture, which fills the rest of the window.
- The same call queues the sustained teardown of the init's own mode init `FUN_8001DCF8(0xA)`
  (`jal` at `0x801CE974`, ahead of the voice loop).
- `World::tick_battle_intro` raises the fade of a set above `0` on the intro's first tick
  (`BGM_SUB_OP_ENGINE_DECRESCENDO`) and the key-off (sub-op `3`) six ticks ahead of its end.
- A walked roll stores mode `8` a game frame after it rolls, as a scripted fight's op `3E` does,
  so the window opens a frame step after the roll
  ([cutscene](../cutscene/battle-intro.md#the-mode-8-window)).
- `World::enter_battle_from_formation` attaches the theme, on both hosts through
  `route_bgm_events`.

The session test `parity/tests/battle_music_timeline_disc.rs` reads the same order on a forced
fight: the key-off on the window's third tick and the start on the battle's, `138` ticks after the
encounter, where retail attaches at `T + 139`.

<a id="the-return-closes-the-battle-score-before-the-fields-track-loads"></a>

## Music at the end of a fight

On a battle return the field init fades the battle score to silence and loads the field's track
from its beginning before the first field frame, so nothing of the battle score sounds under the
field track. The first field frame comes `55` vsyncs into the field track.

The init reads the battle-return word `_DAT_8007B8B8 == 2`
([`battle-round-loop.md`](../battle-round-loop.md#a-battle-left-before-its-exit)) and takes its
own branch (`0x801D6B30..0x801D6B80`):

1. With the battle sound set at or above `0` and the battle source `0x8007056C` open, it ramps
   that source's sequence to silence, `FUN_80062004(seq, .., 0xB4)`. The field-source ramp and
   close (`0x801D6A5C`) and the cue-voice mutes (`0x801D6BA0`) are skipped on that word.
2. It forces the loaded index to `-100` (`0x801D70D4`) and runs the poller to completion with no
   `VSync` (`0x801D72D4..0x801D7320`). Stage 4 closes the battle source, and the field's track
   loads from its head. A start that the entry script's install slice issues on the return loads
   here too ([the install slice](bgm-swap.md#a-door-keeps-its-music-only-behind-sub-op-6)).

A fight under sound set `-1` ran on the field's own source, which the return word does not close,
so its score plays on through the load. The poller runs behind the entry script's install slice
and reads its last word alone. `korb3`'s slice behind Gaza's marker `0x41D` starts `2062` and then
parks, so nothing is loaded and Gaza's theme sounds until the field's first frame. `nilboa`'s
slice behind the first Nivora duel (marker `0x477`) starts `2004` and `2054` and then parks. The
second duel's record starts no track, and the retail state inside it plays `2028`, the first duel's.
On such a return the port drops the starts ahead of the slice's last one (`keep_last_start`), with
the load held or instant.

The length of the load depends on the scene, so the offsets change from fight to fight and the
order does not ([two measured returns](case-notes.md#battle-returns)).

<a id="a-fight-on-the-park-word-ends-the-music"></a>

The return loads the track the word names, and the [park
id](bgm-dispatch.md#0x1000-is-a-park-sentinel-not-a-track) `0x1000` names none. A fight entered
with the word parked is therefore followed by silence until a scene starts a track
([`retockin`](case-notes.md#fight-under-a-parked-word)). In the port `World::restore_field_bgm`
restores the word and stops the director, so the battle theme does not stay attached.

### Return with instant loads

With an instant load the port closes the battle score as a door closes the field's.
`World::restore_field_bgm` queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE` ahead of the field track's
start, so the battle score fades over `30` ms and is cut before the start replays. The re-run of
the entry script opens the init's window (`World::open_battle_return_field_init`), so its starts
load at once and do not take [the mid-scene walk](bgm-swap.md#the-swap-takes-a-settle-and-a-read).
Pinned by `engine-session/tests/battle_return_audio_disc.rs` (a `teien` fight: battle voices gone
by the second frame, the field track on the second).

The port does not play the `0xB4` ramp at its retail length here. Retail runs the ramp and the
field track's first `55` vsyncs over a loading screen, so the player never hears the fade with the
field in view. Over an instant return the ramp would either hold the field's music back two
seconds or overlap the two scores, which retail never does.

<a id="a-held-return-keeps-the-inits-clock"></a>

### Return in the retail-faithful mode

In the retail-faithful mode the return holds the frame for the init's reads, and the score follows
retail's three stretches:

1. It plays on at full volume while the overlay and the scene's main entry are read.
2. The ramp starts behind that entry's descriptor walk (`0x801D6B7C`, past `FUN_80020224` at
   `0x801D6B0C` and ahead of the pack at `0x801D6C18`), with the pack, the sound restore and the
   poller's two reads left to run (`mode_entry_init::battle_return_ramp_left_vsyncs`).
3. The source closes as the field's track attaches, one side-band read ahead of the first field
   frame.

The host withholds the return's close and start from the director until then
(`SceneHost::step_battle_return_bgm`, `World::take_battle_return_bgm`). Counted back from the
first field frame, `teien` ramps at `185` and attaches at `55`, and the port reads the same within
two (`battle_return_audio_disc.rs`, `a_held_return_fades_the_battle_score_under_the_load`). The
[recordings](case-notes.md#battle-returns) show the same return.

<a id="music-after-a-minigame"></a>

## Music after a minigame

Leaving a minigame loads the field again, through the same init arm a fight's end takes. The return
warp `FUN_80026018` stores mode `2` and the field-entry word `2`, and a minigame's own score plays from
the battle source `0x8007056C`, so it ramps down and closes as [a battle
score](#the-return-closes-the-battle-score-before-the-fields-track-loads) does. Two things differ:

- The warp zeroes the player pack's residency word (`0x8007B9C4`, `0x800260A0`), so the init reads the
  pack behind the field overlay. The load is `31` vsyncs longer than a battle's into the same scene.
- The entry script of a venue may park the track word under a marker its door raised. The poller
  latches a parked word without a read, which takes `55` vsyncs off the load. The init's warp arm does
  not close the field source (`0x801D6A68`), so a track that was playing there plays on.
  Nothing closes the minigame's score behind a park either: it ramps down to volume `1` and stays there
  until the next track's walk closes its source (`0x8002474C..0x80024760`).

| Exit | Mode `2` | Field track |
|---|---|---|
| Fishing pond into `map02` | `363` vsyncs | starts from its head, `55` vsyncs ahead of the picture |
| Slot machine into `koin1` | `351` | parked under `0x4B6..0x4B8`; the casino's `2018` never stops |
| Dance into `koin3` | `362` | parked under `0x59C`; the judging's script starts `2055` later |

Port: `SceneHost::open_minigame_return_field_init`. It runs the entry script's install slice ahead of
the load, keeps only the slice's last start, and prices the load with
`mode_entry_init::battle_return_mode2_vsyncs`. The load is held in the retail-faithful mode only; the
rule for the parked word applies in both. Grade `disassembly` + `capture`
(`minigame_return_audio_disc.rs`, and the exits of [the minigame sound
set](../../tooling/minigame-film.md#the-sound-set)).

<a id="the-game-over-keeps-the-battle-score-through-the-load"></a>

### Music after a lost fight

After a lost fight the battle score plays on into the field init, fades there, and is cut when the
game-over screen's CARD init closes both sources; after a silence the title theme starts from its
beginning. From `battle_jou_party_wipe_results_retail` (`autorun_audio_timeline.lua`, no input),
with `E` the mode-`2` store:

| Vsync | Retail |
|---|---|
| before `E + 167` | the battle score plays at `107` through the loss's hold and on into the field init |
| `E + 167` | the init's `0xB4` ramp starts, one unit a vsync |
| `E + 169` | mode `0x16` is stored |
| `E + 244` | the CARD init closes both sources, the score at `31`; nothing sounds for `128` vsyncs |
| `E + 373` | mode `0x17`: the title theme starts from its head, at `0` and then `107` |

The wipe arm's own stop (`FUN_800266E0(0x8007052C)` at `0x8003B5EC`) is the field source's, so it
silences a fight that kept the field's score and leaves a battle source playing.

In the retail-faithful mode the port holds the black for the reads' length
(`mode_entry_init::party_wipe_hold_vsyncs`) and runs the same sound inside it
(`mode_entry_init::party_wipe_audio_step`, from `BootSession::step_party_wipe_hold` on both
hosts): the ramp two vsyncs ahead of mode `0x16`, the close `75` vsyncs into it with the score at
`30`, the silence, and the title theme `45` vsyncs ahead of the title's wash. With instant loads
the hold is one frame, and the battle score stops as it resolves.

<a id="track-changes-are-hard-cuts"></a>

## Cuts between tracks

Retail cuts from one track to the next, or runs a short `SsSeqSetVol` ramp; it does not crossfade.
In the port `start_inner` calls `AudioOut::swap_bgm` when a track is already playing, which closes
the outgoing sequencer and installs the new one to tick from its first event at the same instant.
Only a click-guard fade-in on the SPU master (a couple of frames) softens the onset.
`AudioOut::crossfade_to`, a symmetric fade-out-then-swap, is not used for BGM because it holds the
incoming intro near-silent for its first half-second.

The close is retail's source close `FUN_80026520`. The stop `FUN_80064370` keys the notes off,
then `SsSeqClose` `FUN_80061D18` opens with the sequence-volume walk at level `0`
(`FUN_80067E9C(slot, 0, 0)`, `0x80061D38`), so every voice the sequence owns, including a release
tail, is at `(0, 0)` by the next flush and does not ring under the next track. The port's
`Sequencer::close` does this, and a detach and every other track replacement close the same way. A
bare stop, `FUN_800266E0`, only keys off.

<a id="a-tail-still-releasing-at-the-next-attach-sounds-again"></a>

### Release tails at the next attach

A slow release that outlasts the swap becomes audible again when the next track attaches:

1. The close leaves each voice record's owner halfword (`+0x10`) unchanged, and `SsSeqOpen`
   (`FUN_80062340`) gives the incoming score the first free slot, the one just closed. The old
   notes' records therefore carry the new sequence's owner key.
2. The re-attach `FUN_80026478` sets the sequence volume (`FUN_8002657C`), and that walk
   (`FUN_80067E9C`) matches records by owner alone. It rebuilds each one from its velocity, its
   keyed pan and its program and tone, read through the bank now open on the record's VAB id,
   which is the new song's.
3. A CC7 or CC10 of the new score on the same program changes it too (`FUN_8006861C`).

The swap poller's CD read and settle put about `60` vsyncs between the close and the attach,
longer than most releases ([a measured case](case-notes.md#slow-release-across-a-swap)). The port
passes a closed sequence's records to the next one installed (`Sequencer::tail_records`,
`Sequencer::adopt_tail_records`), whose first flush runs the walk; a switch fade's cut leaves
none.
