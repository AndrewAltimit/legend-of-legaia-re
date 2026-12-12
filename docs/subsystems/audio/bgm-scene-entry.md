# BGM: entry-script pauses, the cold scene entry and the battle track

Part of [audio](../audio.md): entry-script pauses, the free-roam picker, the cold entry sequence and the battle music timeline.

A scene's entry script can start its track and immediately pause it for a
story moment: town01's `P1[0]` starts global id 2016 then, while system flag
`0x225` is clear, issues a sub-op 2 stop (`+0x5D..+0x91` of the record) -
the opening's silent dawn, repaired by the opening cutscene records' own
sub-op 9 restarts (`35 E7 07 09`, `35 E0 07 09` + sub-`0xA` commits in the
same MAN). The retail s3 free-roam capture confirms both halves: flag `0x225`
still clear, pause bit `_DAT_8007B750` bit 1 clear.

A scene-picker / `--scene` entry runs the entry script with none of that
choreography behind it, so the authored pause would park the BGM forever
("the music dies a second into the scene"). The engine's free-roam staging
(`World::seed_free_roam_story_baseline`) drops a sub-op 2 issued inside the
scene-entry window on picker entries only; the new-game chain keeps the
authored pause. The same staging seeds story-twin scenery flags (e.g.
`town0c`'s blown gate). Disc pins: `engine-scene-host/tests/free_roam_staging_disc.rs`.

A twin's flags pick its **track** too. `town0b` (Rim Elm under attack) is
reached only through `MV2.STR`'s hand-off, after `town01`'s attack timeline
(`P2[25]`) raised `0x147` and left `0x141` clear. Its entry script opens on
the Rim Elm theme (`35 E0 07 01`, 2016) and then, on exactly that pair,
takes the attack arm (`P1[0]` `+0xF3`): the attack theme `35 DA 07 01`
(2010) over the subtractive night grade `34 01 30 30 00 14`. Every retail
`town0b` state holds `0x8007BAC8 = 2010`; a picker entry with neither flag
staged takes the other arm and plays 2016, so the staging seeds `0x147`.

## The cold scene-entry sequence, and what each missing step sounds like

Anything that drops the engine into a scene from cold - both playable hosts
and every headless driver - owes the same three steps in order, because each
one is separately load-bearing for whether music sounds:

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

All three failures read identically from outside - silence - which is why a
driver missing any one of them reports as "the engine starts no BGM on scene
entry".

### Battle↔Field swap

The port reuses the same dispatch: `World::set_battle_bgm`
configures a battle track id, the live gameplay loop queues an ordinary
`FieldEvent::Bgm{sub_op: 1}` start for it at the intro's end (`swap_to_battle_bgm`)
and resumes the stashed field track on battle end (`restore_field_bgm`). Both
transitions run through the host's `AudioDirector` `start_inner` path - no
separate battle-audio code path. The battle id resolves like any op-`0x35` id
(`music_bank_entry_bytes` → `start_owned_vab`). The shipped default is the
global id `2026` (`music_labels::BATTLE_THEME_1_BGM_ID`, retail's
`battle_id == 0` bundle `0x36F` = extraction 877 = sound-test #26), installed
by `LiveLoopOpts::playable()` so both hosts swap without per-scene
configuration.

## The battle sound set picks the fight's track

Which track a fight plays is the field script's choice, not the formation's.
Op `0x35` sub-op `7` stores `_DAT_8007B880` - its operand as a signed
halfword, or `-1` when the operand's high byte is `0xFF` (`lbu v1,0x1(s6)`
over the little-endian halfword, `0x801E01DC..0x801E0208`; the shipped
operands are `0..=8` and `0xFFFF`) - and the scene map-init
`FUN_8003AEB0` zeroes it on every entry (`0x8003B4F8`). The battle intro
`FUN_801CF5BC` reads it: phase 2 loads battle bundle `0x36F + N` for `N >= 0`
(`0x370` for `N = 0` when `DAT_8007B64B` is set) and nothing for `-1`, and the
completion arm stops the field voice and starts the battle sequence only for
`N >= 0`. So a `-1` fight - Gaza on `korb3`, the first Nivora duel - plays
through on the boss theme the event started with sub-op `9` just before, and
the track word `0x8007BAC8` names that theme for the whole fight. The arm also
zeroes the set after the fight whose first monster is `0xA6`.

Each bundle of the battle bank (extraction `877 + N`) carries a byte-identical
copy of one `music_01` score: `0..9` = `2026`, `2027`, `2028`, `2030`, `2032`,
`2031`, `2051`, `2067`, `2061`, `2075` (`music_labels::BATTLE_BANK_BGM_IDS`,
pinned by `engine-scene-host/tests/battle_bank_bgm_disc.rs`); the evolved-Cort fight
selects `8`. `World::swap_to_battle_bgm` follows the set: no swap and no stash
for `-1`, the bank's track for `N > 0`, the configured theme for `0`.

A direct entry into a scripted row (`play-window --battle <row>`, the retail
comparison corpus's battle seed) runs the fight without the record that
picks its music, so it replays the record's op-`0x35` words through the
field VM's own handler (`World::replay_scripted_battle_score`): the last
track start before the record's `3E FF <row>` with the control words after
it, then the last sound-set selection
(`man_field_scripts::walk_battle_entry_scores`). The Gaza, first-Nivora and
evolved-Cort fights then play their event's theme instead of the scene
entry's track and the default battle theme.

<a id="the-battle-music-timeline"></a>
## The battle music timeline

`autorun_battle_harvest.lua` with `LEGAIA_AUDIO_LOG=1` logs both sound sources per
vsync through a walked fight. `teien_field_run` into a set-`0` fight, from the
mode-`8` store (`T`) and from the fight's end (`E`, mode `2`):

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

The spin is therefore the cue alone, for over two seconds, and the theme arrives with
the fight. Phase 2 only reads the bundle: its `FUN_800567A8` is the debug print of
`battle bgm %d`. Port: `World::silence_field_audio_for_intro` keys off the track
(sub-op `3`, set `0` only) and voices `0x10..0x17` on the third tick of the held mode-`8`
window, `T + 3` (the init's key-offs precede its display capture, which fills the rest of
the window; a walked roll stores mode `8` a game frame after it rolls, as a scripted fight's op `3E` does, so the window opens a frame step
after the roll, [cutscene](../cutscene.md#the-mode-8-window)), and queues the sustained teardown of the init's own mode init `FUN_8001DCF8(0xA)`
(`jal` at `0x801CE974`, ahead of the voice loop), and
`World::enter_battle_from_formation` attaches, both hosts through
`route_bgm_events`. A set above `0` leaves the field track alone until the attach, and
`-1` plays it through.

The session test `parity/tests/battle_music_timeline_disc.rs` reads the same order on a
forced fight: the key-off on the window's third tick, the start on the battle's, `138`
ticks after the encounter, where retail attaches at `T + 139`.

## The return closes the battle score before the field's track loads

The field init reads the battle-return word `_DAT_8007B8B8 == 2`
([`battle-round-loop.md`](../battle-round-loop.md#a-battle-left-before-its-exit)) and takes
a branch of its own (`0x801D6B30..0x801D6B80`): with the battle sound set at or above
`0` and the battle source `0x8007056C` open, it ramps that source's sequence to silence,
`FUN_80062004(seq, .., 0xB4)`. The field-source ramp and close
(`0x801D6A5C`) and the cue-voice mutes (`0x801D6BA0`) are skipped on that word. The
init then forces the loaded index to `-100` (`0x801D70D4`) and drives the poller to
completion with no `VSync` (`0x801D72D4..0x801D7320`); its stage 4 closes the battle
source and the field's track loads from its head. The MAN installer `FUN_8003AEB0`
runs the entry script's first slice inside that window, so a start the entry script
issues on the return loads with the field too. Nothing of the battle score sounds
under the field track's head, and the first field frame comes `55` vsyncs into it.

The engine's load is instant, so the `250` vsyncs of battle theme over the loading
screen collapse. The return takes the field close a door takes, in the same order:
`World::restore_field_bgm` queues `BGM_SUB_OP_ENGINE_FIELD_CLOSE` ahead of the
field track's start, so the battle score fades over `30` ms and is cut before the
start replays, and the post-battle re-run of the entry script opens the init's
window (`World::open_battle_return_field_init`), so its starts load at once. Before,
the score was keyed off under the field track's first notes, and the re-run's starts
took the mid-scene walk ([the swap takes a settle and a read](bgm-swap.md#the-swap-takes-a-settle-and-a-read)): after every
fight the field played without its music for `66` frames. Pinned by
`engine-session/tests/battle_return_audio_disc.rs` (a `teien` fight: battle voices gone
by the second frame, the field track on the second).

With an instant load the port does not play the `0xB4` ramp at its retail length. Retail runs it, and the
field track's first `55` vsyncs, over a loading screen: the player never hears the
fade with the field in view, and hears the field's music from the field's first frame.
Played over the engine's instant return, the ramp would either sound the battle score
over the field for two seconds and start the field's music that late, or lay the two
scores over each other, which retail never does. The compressed close keeps both
things the player hears: the battle score ends in a fade, and the field's track is
at its head when the field appears.

### A held return keeps the init's clock

In the retail-faithful mode the return holds the frame for
the init's reads, and there the score has retail's three stretches. It plays on at full while the overlay
and the scene's main entry read; the ramp starts behind that entry's descriptor walk (`0x801D6B7C`, past
`FUN_80020224` at `0x801D6B0C` and ahead of the pack at `0x801D6C18`), so the pack, the sound restore and
the poller's two reads are what is left of the load when it does (`mode_entry_init::battle_return_ramp_left_vsyncs`);
and the source closes as the field's track attaches, a side-band read ahead of the first field frame. The
host keeps the return's close and start back from the director until then (`SceneHost::step_battle_return_bgm`,
`World::take_battle_return_bgm`). Handed over on the load's first tick instead, the battle score is cut there
and the field's track plays through five seconds of black. Counted back from the first field frame, `teien` ramps at `185`
and attaches at `55`, and the port reads the same within two
(`battle_return_audio_disc.rs`, `a_held_return_fades_the_battle_score_under_the_load`).

The recordings of [real retail PCM](pcm.md) hold the same return, and the
[`mix` channel](pcm-cast-core.md#the-mix-channel) scores it: `noa_levelup_fight_pre` plays on with no input through its
last blow, the results and the load, and mednafen's score ramps down from `16.7` s to silence at `19.3` s with
the field's track opening at `19.35` s. The engine's own mix of the seeded fight stands within `0.1` s of it
throughout, and `rim_elm_gimard_seru_capture_after`'s field opens within `0.1` s as well, because the load is priced on the
drive that recorded it ([a return on a seeking drive](../cutscene.md#a-return-on-a-seeking-drive)). On PCSX-Redux's drive
the same return runs `0.9` s short: the ramp opens half a second early and the track `0.85` s.

The load's length is the scene's, so the offsets move and the order does not. From
`rim_elm_gimard_victory` (`town0b`, a scripted fight on the scene-local `1000`), with `E` the
mode-`2` store: the battle score plays at `107` through the results hold, its ramp starts at
`E + 151` and reaches `1` at `E + 258`, the poller forces `-100` at `E + 297`, the battle sequence
closes and the field track plays from its head at `E + 368`, and the first field frame is `E + 424`.
No cue keys between the results frame and the field.

### The game over keeps the battle score through the load

From
`battle_jou_party_wipe_results_retail` (`autorun_audio_timeline.lua`, no input), with `E` the
mode-`2` store: the battle score plays at `107` through the loss's hold and on into the field init,
whose `0xB4` ramp starts at `E + 167` and steps one unit a vsync; mode `0x16` is stored at `E + 169`,
the CARD init closes both sources at `E + 244` with the score at `31`, nothing sounds for `128`
vsyncs, and the title theme starts from its head at mode `0x17`, `E + 373`, at `0` and then `107`.
The port holds the black for the reads' length in the retail-faithful mode
(`mode_entry_init::party_wipe_hold_vsyncs`) and runs the same sound inside it
(`mode_entry_init::party_wipe_audio_step`, from `BootSession::step_party_wipe_hold` on both hosts): the ramp
two vsyncs ahead of mode `0x16`, the close `75` vsyncs into it with the score at `30`, the silence, and the
title theme `45` vsyncs ahead of the title's wash. The wipe arm's own stop (`FUN_800266E0(0x8007052C)` at
`0x8003B5EC`) is the field source's, so it silences a fight that kept the field's score and leaves a battle
source playing. With instant loads the hold is one frame, and the battle score stops as it resolves.

### A fight on the park word ends the music

The return loads what the track word
names, and the word `0x1000` names nothing. `retockin`'s word is the park, the door
from `retock` having kept `2014` behind sub-op 6, and a capture from
`battle_retockin_skull_knight_strike` reads the field source stopped by the intro, the
battle sequence ramped to volume `1` by the init, and no load: both are silent from the
fight's end until a scene starts a track. That fight was rolled by the harvester's
region write, so the capture pins the law and not a route a player walks. Port: `World::restore_field_bgm` restores the
word and stops the director rather than leaving the battle theme attached.

A row is not owned by its record. `teien`'s row `0` is the Berserker fight its
`P2[1]` stages, and it is also a row a random roll can land on: the
`teien_berserker_*` states rolled it, so nothing ran the record, the track word
holds the field's `2054` and the fight plays the default bundle's `2027`. The
record opens by raising `0x1C8`, which those states hold lowered. The comparison
seed therefore replays the words only when every flag the record raises on the
way to its entry op is up (`World::scripted_battle_record_ran`).

A record that starts no track before its entry op fights under the word of
the arm that spawned it. `nilboa`'s second and third Delilas duels are entered
by the records the entry script spawns on the return from the duel before
(`P2[22]` behind marker `0x477`, `P2[23]` behind `0x478`), and the entry's
install slice parks the track on `4096` under the same marker. The replay
therefore opens those rows' words with the start the spawner runs under the
flag that guards the spawn (`man_field_scripts::spawn_flag_arm_words`), then
the record's own sound set: `-1` for the Lu duel, `4` for the Gi duel.

### Track changes are hard cuts

Retail BGM changes cut (or run a short
`SsSeqSetVol` ramp), so `start_inner` calls `AudioOut::swap_bgm` when a track
is already playing: it closes the outgoing sequencer and installs the new one
to tick from its first event that same instant. The close is retail's source
close `FUN_80026520`: the stop `FUN_80064370` keys the notes off, then
`SsSeqClose` `FUN_80061D18` opens with the sequence-volume walk at level `0`
(`FUN_80067E9C(slot, 0, 0)`, `0x80061D38`), so every voice the sequence owns,
a release tail included, is at `(0, 0)` by the next flush. The outgoing score's
tails do not ring under the next track (`Sequencer::close`; a detach and every
other track replacement close the same way, where a bare stop, `FUN_800266E0`,
only keys off).

### A tail still releasing at the next attach sounds again

The close leaves
each voice record's owner halfword (`+0x10`) as it stands, and `SsSeqOpen`
(`FUN_80062340`) gives the incoming score the first free slot, the one just
closed, so the old notes' records carry the new sequence's owner key. The
re-attach `FUN_80026478` sets the sequence volume (`FUN_8002657C`), and that
walk (`FUN_80067E9C`) matches records by owner alone: it rebuilds each one from
its velocity, its keyed pan and its program and tone, read through the bank now
open on the record's VAB id, the new song's. A CC7 or CC10 of the new score on
the same program moves it too (`FUN_8006861C`). The swap poller's CD read and
settle put about `60` vsyncs between the close and the attach, which most
releases do not outlast; a slow one does. A retail run from
`retock_field_card_boot` that pokes track `2020` and then `2001` into the track
word ([`autorun_bgm_swap_voices.lua`](../../../scripts/pcsx-redux/autorun_bgm_swap_voices.lua), the latency probe's store with the voice records logged)
shows two of `2020`'s notes (program `0`, keys `60` / `61`) cut to `(0, 0)` by
the close, their envelopes near `27000` at the attach `61` vsyncs later, at
`2150` a side three vsyncs on and audible for about `80` more vsyncs; the same
poke from `2015` leaves no envelope above zero by the attach. Grade `capture`.
The port hands a closed sequence's records to the next one installed
(`Sequencer::tail_records`, `Sequencer::adopt_tail_records`), whose first flush
runs the walk; a switch fade's cut leaves none.
Only a click-guard fade-in on the SPU master (a couple of frames) softens the
onset. `AudioOut::crossfade_to`, a symmetric fade-out-then-swap, remains for
callers that want one; BGM transitions do not use it, because it holds the
incoming intro near-silent for its first half-second.
