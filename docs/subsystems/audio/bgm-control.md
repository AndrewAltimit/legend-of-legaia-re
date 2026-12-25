# BGM: stop, pause, replay and timed release

Part of [audio](../audio.md): the field script's control words for a playing track, music under a
movie, the timed release (sub-op 5) and sub-op 8.

<a id="the-control-words-stop-pause-replay"></a>

## Control words

Op `0x35` has three control sub-ops: `2` stops the track, `3` pauses it and `4` replays it from
the start. No script word resumes a track mid-phrase. The op's arm table is `0x801CEE00` in the
field overlay, indexed `sub - 1` behind `sltiu 0xB`. Each control arm sets or clears pause bit 1
of the [flag word](bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa) and
passes the BGM slot `0x8007052C` to one sound-source primitive, whose libsnd call determines the
effect:

| Sub-op | Arm | Primitive -> libsnd | What the sequence does |
|---|---|---|---|
| `2` | `0x801E0138`, sets bit 1 | `FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC` | **stop**: the channel's notes are killed now (`FUN_800684CC`), the read cursor goes back to the sequence start (`+0x4`), flag `0x4` is raised |
| `3` | `0x801E015C`, sets bit 1 | `FUN_80026740` -> `FUN_8006282C` -> `FUN_8006275C` | **pause**: `FUN_8002657C(0, slot)` first sets the playing sequence's volume to `0`, the sounding notes with it (`FUN_80067E9C`), so they cut at once; then flags `0x1` / `0x8` clear and `0x2` raised; the next calc (`FUN_80062F98`) keys the notes off through `FUN_800638D8`, and the cursor is left alone |
| `4` | `0x801E0180`, clears bit 1 | `FUN_80026478` -> `FUN_80062880(id, 1, 1)` -> `FUN_800628F0` | **replay**: `FUN_800628F0` resets the read cursor to the sequence start for every mode, then mode `1` raises the play flag |

What the replay sounds like depends on what came before it, because only the stop puts the score's
clock and channels back:

| Before the replay | Tempo (`+0x94`) and pending wait (`+0x90`) | Notes and channels |
|---|---|---|
| a stop (sub-op `2`, or a timed release running out) | reset to the header's tempo and the first event's wait | notes cut, channels back to their defaults |
| a pause (sub-op `3`) | kept from the paused position | notes keyed off, channels kept |
| nothing: the track is still playing | kept from the playing position | sounding notes and channels kept |

Behind a stop the lead-in therefore has the same length as a fresh start's ([an inn
stay](case-notes.md#replay-in-an-inn-stay) is the measured case). Over a playing track the first
event comes when the wait already running ends, at the tempo of the moment: `jiji`'s scene of
`P2[10]` replays its own running track this way. The op replays whether or not a pause held the
slot ([`bubu2`](case-notes.md#replay-after-a-timed-release)).

The replay also re-applies the audio level. `FUN_80026478` sets the slot's volume to `0` before it
plays and to `_DAT_8007B910 >> 1` after (`FUN_8002657C` at `0x800264D4` and `0x80026504`, an
`SsSeqSetVol` behind a cached-value test), so a score that a [timed release](#timed-release) faded
and stopped comes back at full volume. The replay does not clear a running slide's flag
(`FUN_800628F0` clears `0x200` and `0x4` only). `bylon`'s dinner scene depends on this ([case
notes](case-notes.md#fade-and-replay-in-bylon)).

See `ghidra/scripts/funcs/800266e0.txt`, `80064370.txt`, `800641ec.txt`, `8006282c.txt`,
`8006275c.txt`, `80062880.txt`, `800628f0.txt`, `80062f98.txt`.

### Port of the control words

- `BgmDirector::stop_source` (sub-op `2` and the timed release's expiry) runs
  `Sequencer::restart`: the owned voices are cut, the cursor goes to the first event, and the tempo
  and channels go back to their defaults.
- `BgmDirector::pause` (sub-op `3`) closes the sequencer gate, which keys off the attached
  sequencer's notes and holds the playhead.
- `BgmDirector::resume` (sub-op `4`) runs `Sequencer::replay`, which moves the cursor alone,
  reopens the gate, and sets the sequencer's volume to the ducked level.
- The frame-cost model's score shadow restarts on every replay (`AudioState::bgm_replays`), and
  the field model charges the replay call's cost to the frame whose tick runs it
  ([measured](case-notes.md#replay-after-a-timed-release)).

- The battle and minigame restores that stop the score when no field track was playing raise the
  engine's own word, `BGM_SUB_OP_ENGINE_STOP`, which retail's bounds test would dispatch nowhere.

<a id="movies-and-the-score"></a>

## Music under a movie

A movie inherits whatever state the script left the music in, because retail's movie path makes no
BGM-slot call and no `SsSeq*` call. A running score plays on under the movie and a stopped one
stays silent. The path is master mode `0x1A`'s entry `FUN_80025FB4`, the dispatch `FUN_801CEA3C`,
the play loop `FUN_801CF098` and the main loop's mode-change arm (`FUN_80015E90` at
`0x800161B8..0x80016200`, with the pass `FUN_80016230` it calls); the play loop's only sound calls
open and close the SPU CD input (`FUN_800643C4`, `FUN_80062A0C`). The sequencer is clocked from
the root-counter callback (the word at `0x8007A910` names `FUN_80062F98`) and does not depend on
the main loop. Each of the nine `0x4C 0xE2` movie triggers is preceded by its own op-`0x35` words:
a pause, a commit, a flag set, or nothing.

### Running score

The sequencer keeps keying notes during the movie, and the SPU mixes them with the CD input
(`capture`). The probe `scripts/pcsx-redux/autorun_movie_bgm_audibility.lua` makes the trigger
op's two stores (`sh fmv_id -> 0x8007BA78`, `sh 0x1A -> 0x8007B83C`, handler
`0x801E30E4..0x801E3104` in PROT 0897) from a field state whose score is sounding, and samples the
SPU every ten vsyncs while the movie is on screen. A voice counts as sounding when its envelope
level and channel volume are both non-zero.

| Scene (state) | Samples with a sounding voice | Samples with a fresh key-on (envelope `>= 0x7000`) | Master volume | SPUCNT |
|---|---|---|---|---|
| `town01`, `fmv_id 1` (`town01_field_card_boot`) | 81 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |
| `chitei2`, `fmv_id 3` (`chitei2_field_card_boot`) | 83 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |
| `town0d`, `fmv_id 6`, organic (`town0d_crowd_wide`) | 142 of 142 | 142 of 142 | `0x3FFF` throughout | `0xC081` |
| `jouine`, `fmv_id 8`, organic (`cort_evolved_card_battle_init`) | 148 of 149 | 115 of 149 | `0x3FFF` throughout | `0xC081` |

The BGM id at `0x8007BAC8` stays the scene's own track throughout, and the screenshots taken with
the samples show movie frames. The words these records run first leave the score sounding:
`town01` starts and commits a new track (sub-ops 9, `0xA`) and sets flag bit 2 (sub-op 6); `deroa`
and `chitei2` only set bit 2.

The two organic rows reach the movie through the scene's own record, on pad input: `town0d` by
paging the Songi scene, `jouine` by winning the Cort fight with his HP held at `1`. `town0d`'s Songi
record `P2[31]` runs `9` (`2034`), `5` (`120`), `0xA`, then a long scene before `fmv_id 6`.
`jouine`'s post-Cort record `P2[16]` runs `9` (`2040`), `0xA`, `5` (`60`), then `9` (`2069`), a
60-frame wait, `0xA`, a 20-frame wait and `fmv_id 8`. In both, the last word before the trigger is
a commit that attaches a fresh track, as in `town01`, and both movies play over that score (ids
`2034` and `2069` at the trigger).

### Stopped score

A score that was stopped before the movie stays silent under it (`capture`):

| Run | Samples with a sounding voice, movie on | Before the movie |
|---|---|---|
| `town01`, sub-op 2 emulated, then `fmv_id 1` | 0 of 85 | voices `0..8` sounding until the call, none 10 vsyncs after |
| `town01`, `fmv_id 1`, same core, no call (control) | 74 of 85 | score voices sounding |
| `garmel`, organic, `fmv_id 2` | 0 of 90 | no score voice; only voices `0x13` / `0x14` (and briefly `0x16` / `0x17`) |

- **Sub-op 2** (`taiku`'s one word before its trigger) raises bit 1 and calls `FUN_800266E0` on
  the slot. The probe issues the same flag store and call from the field tick (`LEGAIA_CALL`,
  `LEGAIA_FLAGS_OR`), then the trigger's two stores. It runs on the interpreter core, where
  neither the run nor the control draws a movie frame within 840 vsyncs, so the pair differs only
  in the call.
- **`garmel`** plays its own trigger record from `chapter2_garmel_post_zeto`
  (`LEGAIA_MASH_EVERY=30`; mode `0x1A` at vsync 2619, `fmv_id 2`). The score is already stopped in
  that state (bit 1 set, track id `2043`); the voices sounding in the field are in the
  `0x10..0x17` band and end before the switch. Its sub-op 7 (arm `0x801E01DC`) makes no sequencer
  call: it stores the operand, or `-1` for `0xFF`, to `_DAT_8007B880` ([the battle sound
  set](bgm-scene-entry.md#the-battle-sound-set-picks-the-fights-track)). The field initialiser
  `FUN_801D6704` reads that word at `0x801D6B48` and, when it is not negative and a track is
  attached, calls `FUN_80062004` with `0xB4`, a level ramp on the next scene's entry.

<a id="the-title-attract-is-the-exception"></a>

### Title attract movie

The title screen's attract movie is the exception: the title theme stops for it and restarts from
its first beat afterwards. The attract underflow arm of the title tick releases the slot with
`FUN_800266E0` + `FUN_80026520` at `0x801DDD7C` / `0x801DDD84`, behind the entry word
`_DAT_8007BB00 != 0`, which the boot image always raises. The return runs `CARD INIT`
(`FUN_8002574C`), which streams the title theme again (raw TOC `0x41F` into category 1,
`0x800258CC..0x80025934`) and re-attaches the slot (`0x80025948`). The load route's `LaunchFade`
arm releases the slot the same way (`0x801DFB74`) before master mode 2 brings the field up.

<a id="port"></a>

### Port of the movie rules

Both hosts decode a movie's XA onto the mixer the BGM plays through, and both use one engine-side
policy for the layering, `legaia_engine_system::movie::movie_audio::MovieScore`:

- The attract stops the score when it is armed and restarts the title theme when it ends, whether
  or not the movie played.
- A cutscene movie leaves the score alone, as retail does (`MovieScore::new`). The ducking policy (`MovieScore::ducking`) is the enhancement: a movie that stages an XA track ducks the score by closing the sequencer gate, but only if the gate is open. A track the script already paused is not claimed, so the movie's end does not reopen it.
- A movie with no audio track (an extracted-root boot, a cut slot, a page that never installed it) touches nothing.
- Every end of a movie (played out, skipped, never installed, dropped) runs the same code, which
  reopens the gate only if this movie closed it.

The gate is the directors' only pause latch on both hosts, so the duck and the op-`0x35` pause
arms read and write the same bit.

<a id="the-timed-release-is-a-scheduled-bgm-pause"></a>

## Timed release

Op `0x35` sub-op `5` fades the track over a number of vsyncs and then stops it. The arm
(`FUN_800267A8(0, operand)` at `0x801E01B4`) starts the fade and sets a deadline, and the tick
`FUN_800267FC` counts the deadline down and runs the stop.

### Deadline

`FUN_800267FC` runs once a game frame, from the frame-begin driver `FUN_8001698C` (`0x800169FC`).
It adds that frame's step `DAT_1F800393` to the elapsed count (`0x80026878..0x80026888`) and
expires on the first frame whose count is past the deadline. Two consequences follow:

- The release fires only on a frame boundary. At frames of 4 vsyncs a deadline of `60` fires 68
  vsyncs past the beginning of the arm's frame.
- A field init runs no frame, so a release armed before a door holds its count across the load.

The [case notes](case-notes.md#timed-release-counts) list the measured counts.

The expiry releases the field-BGM slot `0x8007052C` (`addiu s0,v0,0x52c` at `0x80026828`) with
`FUN_800266E0`'s body inline: behind the same `_DAT_8007B868` gate, `FUN_8002657C(0, slot)`,
`FUN_80064370(slot[+0xA])`, then `DAT_8007B708 = 0` (`0x80026834..0x8002686C`; see
`ghidra/scripts/funcs/800267fc.txt`). This is sub-op `2`'s stop.

### Fade

`FUN_800267A8` passes the slot's sequence handle (`lh 0x536` = slot `+0xA`), the audio level
`_DAT_8007B910` halved (`sll 15` / `sra 16`) and `deadline | 1` to `FUN_80062004` (`0x800267E4`),
the `SsSeqSetVol`-ramp shim.

The ramp is a libsnd decrescendo. `FUN_80061EDC` clamps the amount to the sequence's live volume
(`0x80061F3C..0x80061F5C`), arms the slide through `FUN_8006206C` and raises flag `0x20`. The
installer stores the amount as the slide's span and level counter and the tick count as its total
and remaining count, and the larger of the two sets the rate: one unit every `ticks / amount`
calcs, or `amount / ticks` units a calc. Every vsync's `SsSeqCalc` then runs the descending slide
`FUN_8006352C`, and each of its steps is a sequence-volume set that changes the volume of the held
notes.

At the cold level the amount is `107`, the whole volume. A release of `60` (`61` ticks) therefore
lowers the score one unit a vsync, and the expiry cuts it under `50`. A release of `106` or more
steps one unit every one or more vsyncs and reaches `1`; the slide's last unit is the level
counter's zero, which moves nothing.

### Release inside a track change

A cutscene's commonest music change is `9 · 5 · 0xA`, in which the release fades the **outgoing**
track: the poller keeps that track in the slot until the `0xA` commit ([the
handshake](bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)), so the old
score fades while the new one loads. 204 of the disc's 205 sub-op `9` starts are committed later
in their own record, and 91 of those run a sub-op `5` before the commit
(`engine-scene-host/tests/bgm_swap_commit_disc.rs`; the one exception is `bubu1`'s `2057`). The
port holds the selected track until the commit the same way.

### Cancelling a release

The slot's stop and its re-attach each cancel a pending release with `sw zero,0x808(gp)`: the stop
`FUN_800266E0` at `0x800266F4`, ahead of its active test, and the re-attach `FUN_80026478` at
`0x800264A0`. The following therefore end a release:

- the commit, the stop (sub-op `2`) and the replay (sub-op `4`);
- a mid-scene start's stage-2 teardown and stage-6 attach;
- the field init's close;
- a fight's attach of the battle source (`0x801CF930`), for a sound set of `0` and up. A set of
  `-1` attaches nothing, and the release counts on through the fight.

A `9 · 5 · 0xA` committed before its deadline never stops the track the commit brings in. A
release armed right after a commit (`jouine`'s `P2[16]`, `9 (2040) · 0xA · 5 (60)`) is cancelled
by `2040`'s attach two frames on: the track is still sounding at every sample of the `4,000`
vsyncs after it starts, where the release would have silenced it after `60` (`capture`). A door behind
sub-op 6 has no close, so a release armed before it counts on in the next scene, as `opstati`'s
does.

### Port of the timed release

- On the expiry frame `World::tick` pushes a sub-op `2` BGM event, and
  `SceneHost::route_bgm_events` passes it to either host's director. The raw expiry flag
  (`World::take_pending_sound_release`) stays for the mode code that reads it directly.
- In the field and on the world map the world services the release on the ticks that open a game
  frame and credits that frame's step. Elsewhere (the in-field menu's CARD mode, outside the
  master driver) it counts one a tick. Pinned by
  `engine-scene-host/tests/opening_audio_timeline_disc.rs`.
- The slide runs on the sequencer's own record (`legaia_engine_audio::seq_calc::set_decrescendo`,
  ticked by `Sequencer::tick_vol_slide` at each flush behind the pump). The field VM's sub-op `5`
  reaches the director as `BgmDirector::timed_release_fade`, with the live level halved and the
  deadline's low bit raised (`scene_host::timed_release_fade_args`), on the field-BGM source only;
  the ending theme on source `10` is not the slot the arm names. The installer and the setter are
  checked against retail in `retail-exec/tests/seq_calc.rs`.
- `World::disarm_sound_release` is called at each of the cancelling calls above.

<a id="sub-op-8-replays-an-empty-record"></a>

## Sub-op 8

Sub-op `8` has no audible effect in any captured state, because the record it replays is empty. It
is `FUN_80019898`, and it does not use the field-BGM slot: it passes the sound-source record at
`0x8007057C` to `FUN_80026478`. Behind `_DAT_8007B438 == 0`, the dual-mode word and the record's
`+8` active halfword, that routine replays the record's sequence once (`FUN_80062880(id, 1, 1)`,
the `SsSeqPlay` form), raises `DAT_8007B708` and applies `_DAT_8007B910 >> 1` as its level.
`FUN_80019898` then sets that sequence's volume to `(DAT_8007B6EC << 15) >> 16` through
`FUN_80064890` (see `ghidra/scripts/funcs/80019898.txt`, `80026478.txt`).

The record is laid out like the field-BGM record `0x8007052C`. Across the mednafen state library:

- Its `+0xA` sequence id is always the one of the two ids `{1, 2}` that the field-BGM record is
  not holding.
- In 97 of the 98 states the libsnd channel record that id names (`*(0x801CD2C0 + id * 4)`)
  carries no stream: its start pointer is below RAM. The 98th has the record's `+8` clear, where
  `FUN_80026478` returns before replaying anything.
- `DAT_8007B6EC` reads `215` (`0xD7`, the cold audio level) in 90 of those states. A boot-table
  reading of it gives `-1`, which is wrong.

A five-form and `gp`-relative scan finds no static reference to the record beyond `FUN_80019898`
itself. `BgmDirector::reattach_volume`'s default no-op therefore matches retail. The op is issued
eleven times on the disc, each right before a `49 08` state resume and mostly next to a sub-op `2`
pause or a sub-op `0xA` commit.
