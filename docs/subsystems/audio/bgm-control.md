# BGM: stop, pause, replay, movies and the timed release

Part of [audio](../audio.md): the control words, movies under a score, the scheduled pause and sub-op 8.

## The control words: stop, pause, replay

The op's arm table is `0x801CEE00` in the field overlay, indexed `sub - 1`
behind `sltiu 0xB`. The three control arms each set or clear pause bit 1 and
hand the BGM slot `0x8007052C` to one sound-source primitive, and what each
does to the sequence is read off the libsnd call under it:

| Sub-op | Arm | Primitive -> libsnd | What the sequence does |
|---|---|---|---|
| `2` | `0x801E0138`, sets bit 1 | `FUN_800266E0` -> `FUN_80064370` -> `FUN_800641EC` | **stop**: the channel's notes are killed now (`FUN_800684CC`), the read cursor goes back to the sequence start (`+0x4`), flag `0x4` is raised |
| `3` | `0x801E015C`, sets bit 1 | `FUN_80026740` -> `FUN_8006282C` -> `FUN_8006275C` | **pause**: `FUN_8002657C(0, slot)` first sets the playing sequence's volume to `0`, the sounding notes with it (`FUN_80067E9C`), so they cut at once; then flags `0x1` / `0x8` clear and `0x2` raised; the next calc (`FUN_80062F98`) keys the notes off through `FUN_800638D8`, and the cursor is left alone |
| `4` | `0x801E0180`, clears bit 1 | `FUN_80026478` -> `FUN_80062880(id, 1, 1)` -> `FUN_800628F0` | **replay**: `FUN_800628F0` resets the read cursor to the sequence start for every mode, then mode `1` raises the play flag |

So no script word resumes a track mid-phrase: the re-attach plays it again
from its first event, at the header's tempo. A stopped sequence is rewound
whole, so the lead-in ahead of the score's first tempo event runs at the
header's placeholder tempo as it does on a first start: an inn stay's
closing sub-op replays `retock`'s `2015` on vsync `356` and its first chord
keys on `372`, the sixteen vsyncs a fresh start takes
([walk film](../../tooling/walk-film.md#the-musics-columns), `inn_stay`). The
engine's `Sequencer::restart` puts the tempo back with the cursor; left on
the body's tempo the chord came `51` vsyncs in, on both hosts. The engine's `BgmDirector::pause` (sub-ops `2` and `3`)
closes the sequencer gate, which keys off the attached sequencer's notes and
holds the playhead, and `BgmDirector::resume` (sub-op `4`) rewinds before it
reopens (`AudioOut::rewind_sequencer`, and the browser twin). The held
playhead is never heard through a script word - every way out of the pause
either replays from the top or replaces the track. A gate that only stopped
the clock held whatever was sounding for as long as it stayed shut - the
title theme's last note sustaining under the whole attract movie. `see
ghidra/scripts/funcs/800266e0.txt`, `80064370.txt`, `800641ec.txt`,
`8006282c.txt`, `8006275c.txt`, `80062880.txt`, `800628f0.txt`,
`80062f98.txt`.

The replay also re-applies the audio level. `FUN_80026478` sets the slot's
volume to `0` before it plays and to `_DAT_8007B910 >> 1` after
(`FUN_8002657C` at `0x800264D4` and `0x80026504`, an `SsSeqSetVol` behind a
cached-value test), so a score a [timed release](#the-timed-release-is-a-scheduled-bgm-pause)
faded and stopped comes back at full volume; the replay leaves a running slide's
flag alone (`FUN_800628F0` clears `0x200` and `0x4` only). `BgmDirector::resume`
sets the sequencer's volume to the ducked level after the rewind. `bylon`
`P2[13]`, Master Zopu's dinner talk, is the case that needs it: it fades the score
(`5 (200)`) under "I will tell everyone", replays it with `2 · 4` when the hall
cheers, and fades it for good after the meal (`5 (200)` at `+0x1377`). A replay
that kept the faded volume ran silent from the cheer to the scene change
(disc-gated `engine-session/tests/bylon_dinner_disc.rs`).

Sub-op `3` is the pause and `4` the replay; the legacy labels have them the
other way round, and routing by those labels silences the score where retail
brings it back. The battle and minigame restores that stop the score when no
field track was playing raise the engine's own word,
`BGM_SUB_OP_ENGINE_STOP`, which retail's bounds test would dispatch nowhere.

## Movies and the score

Retail's movie path never touches the sequencer. Master mode `0x1A`'s entry
`FUN_80025FB4`, the dispatch `FUN_801CEA3C`, the play loop `FUN_801CF098` and
the main loop's mode-change arm (`FUN_80015E90` at `0x800161B8..0x80016200`,
with the pass `FUN_80016230` it calls) issue no BGM-slot call and no `SsSeq*`
call; the play loop's only sound calls open and close the SPU CD input
(`FUN_800643C4`, `FUN_80062A0C`). The sequencer is clocked from the
root-counter callback (the word at `0x8007A910` names `FUN_80062F98`), not
from the main loop. So **a movie inherits whatever state the script left**:
each of the nine `0x4C 0xE2` movie triggers is preceded by its own op-`0x35`
words - a pause, a commit, a flag set, or nothing.

**A running score plays on under the movie** (`capture`). The probe
`scripts/pcsx-redux/autorun_movie_bgm_audibility.lua` makes the trigger op's
two stores (`sh fmv_id -> 0x8007BA78`, `sh 0x1A -> 0x8007B83C`, handler
`0x801E30E4..0x801E3104` in PROT 0897) from a field state whose score is
sounding and samples the SPU every ten vsyncs while the movie is on screen. A
sounding voice is one with a non-zero envelope level and a non-zero channel
volume.

| Scene (state) | Samples with a sounding voice | Samples with a fresh key-on (envelope `>= 0x7000`) | Master volume | SPUCNT |
|---|---|---|---|---|
| `town01`, `fmv_id 1` (`town01_field_card_boot`) | 81 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |
| `chitei2`, `fmv_id 3` (`chitei2_field_card_boot`) | 83 of 84 | 79 of 84 | `0x3FFF` throughout | `0xC081` |

The BGM id at `0x8007BAC8` stays the scene's own track throughout and the
screenshots beside the samples show movie frames: the sequencer keeps keying
notes and the SPU mixes them next to the CD input. The words these records run
first leave the score sounding - `town01` starts and commits a new track
(sub-ops 9, `0xA`) and sets flag bit 2 (sub-op 6); `deroa` and `chitei2` only
set bit 2, the flag the field initialiser reads to skip its BGM ramp and its
key-off of voices `0x10..0x17`.

**A stopped score stays silent under the movie** (`capture`):

| Run | Samples with a sounding voice, movie on | Before the movie |
|---|---|---|
| `town01`, sub-op 2 emulated, then `fmv_id 1` | 0 of 85 | voices `0..8` sounding until the call, none 10 vsyncs after |
| `town01`, `fmv_id 1`, same core, no call (control) | 74 of 85 | score voices sounding |
| `garmel`, organic, `fmv_id 2` | 0 of 90 | no score voice; only voices `0x13` / `0x14` (and briefly `0x16` / `0x17`) |

- **Sub-op 2** (`taiku`'s one word before its trigger) is the arm at
  `0x801E0138`: it raises `_DAT_8007B750` bit 1 and calls `FUN_800266E0` on
  the slot `0x8007052C`, whose `FUN_80064370` stops the sequence. The probe
  issues the same flag store and call from the field tick (`LEGAIA_CALL`,
  `LEGAIA_FLAGS_OR`), then the trigger's two stores. It runs on the
  interpreter core, where neither run nor control draws a movie frame within
  840 vsyncs, so the pair differs only in the call.
- **`garmel`** plays its own trigger record from `chapter2_garmel_post_zeto`
  (`LEGAIA_MASH_EVERY=30`; mode `0x1A` at vsync 2619, `fmv_id 2`). The score is
  already stopped in that state (`_DAT_8007B750` bit 1 set, track id `2043`);
  what sounds in the field are voices in the `0x10..0x17` band, which end
  before the switch. Its sub-op 7 (arm `0x801E01DC`) makes no sequencer call:
  it stores the operand, or `-1` for `0xFF`, to `_DAT_8007B880`. The field
  initialiser `FUN_801D6704` reads that word at `0x801D6B48` and, when it is
  not negative and a track is attached, calls `FUN_80062004` with `0xB4` - a
  level ramp on the next scene's entry.

`town0d` and `jouine` are not captured (`inference` from their script words).
`town0d`'s Songi record `P2[31]` runs `9` (`2034`), `5` (`120`), `0xA`, then a
long scene before `fmv_id 6`; `jouine`'s post-Cort record `P2[16]` runs `9`
(`2040`), `0xA`, `5` (`60`), then `9` (`2069`), a 60-frame wait, `0xA`, a
20-frame wait and `fmv_id 8`. In both the last word before the trigger is a
commit that attaches a fresh track (the commit releases the one before it, or
[the timed release](#the-timed-release-is-a-scheduled-bgm-pause) does first),
the `town01` shape measured sounding above, so both movies play over the score.

### The title attract is the exception

The attract underflow arm of the title
tick releases the slot - `FUN_800266E0` + `FUN_80026520` at `0x801DDD7C` /
`0x801DDD84`, behind the entry word `_DAT_8007BB00 != 0`, which the boot image
always raises - and the return runs `CARD INIT` (`FUN_8002574C`), which streams
the title theme again (raw TOC `0x41F` into category 1,
`0x800258CC..0x80025934`) and re-attaches the slot (`0x80025948`). The theme
restarts from its first beat. The load route's `LaunchFade` arm releases the
slot the same way (`0x801DFB74`) before master mode 2 brings the field up.

### Port

Both hosts decode a movie's XA onto the mixer the BGM plays through,
so the layering is one engine-side policy
(`legaia_engine_system::movie::movie_audio::MovieScore`) the native window and the
browser page both consult:

- The attract stops the score when it is armed and restarts the title theme
  when it ends, played or not - the retail release and `CARD INIT` pair.
- A cutscene movie leaves the score alone, as retail does
  (`MovieScore::new`). The ducking policy (`MovieScore::ducking`) is the
  enhancement: a movie that stages an XA track ducks the score by closing the
  sequencer gate, but only if the gate is open. A track the script already
  paused is not claimed, so the movie's end does not reopen it.
- A movie with no audio track (an extracted-root boot, a cut slot, a page
  that never installed it) touches nothing.
- Every way a movie ends - played out, skipped, never installed, dropped -
  runs the same end, which reopens the gate only if this movie closed it.

The gate is the directors' only pause latch on both hosts, so the duck and
the op-`0x35` pause arms read and write one bit.

## The timed release is a scheduled BGM pause

Op `0x35` sub-op `5` arms a deadline in vsyncs (`FUN_800267A8(0, operand)` at
`0x801E01B4`); the frame-begin driver's tick `FUN_800267FC` counts it down.
What the expiry does is read off its own arm: the record it releases is the
field-BGM slot `0x8007052C` (`addiu s0,v0,0x52c` at `0x80026828`), and the
arm is `FUN_800266E0`'s body inline - behind the same `_DAT_8007B868` gate,
`FUN_8002657C(0, slot)`, `FUN_80064370(slot[+0xA])`, then
`DAT_8007B708 = 0` (`0x80026834..0x8002686C`; see
`ghidra/scripts/funcs/800267fc.txt`). `FUN_800266E0` is sub-op `2`'s primitive,
so the expiry is the stop sub-op `2` issues, scheduled in advance. The port surfaces it
as exactly that: `World::tick` pushes a sub-op `2` BGM event on the expiry
frame, and `SceneHost::route_bgm_events` hands it to either host's director.
The raw expiry flag (`World::take_pending_sound_release`) stays for the mode
seat's own reader.

The deadline is in vsyncs. `FUN_800267FC` runs once a game frame, from the
frame-begin driver `FUN_8001698C` (`0x800169FC`), and adds that frame's step
`DAT_1F800393` to the elapsed count (`0x80026878..0x80026888`); it expires on
the first frame whose count is past the deadline. A field init runs no frame,
so a release armed before a door holds its count across the load.
[`autorun_audio_timeline.lua`](../../../scripts/pcsx-redux/autorun_audio_timeline.lua)
off `s1_newgame_field` reads it on the opening: `opstati`'s closing record arms
`5 (90)` as it changes scene, the count climbs `2` a frame to `72` before the
init, holds there through `opurud`'s load, and expires in `opurud` at `91`,
after the fade has left `2063` at volume `16` and before `opurud`'s `2064`
commit. From `nilboa_delilas_family_pose`, inside `P2[7]`'s `9 (2028) · 5 (60) · 0xA`,
the count reads `24` and climbs one a vsync to `62`, where the release stops
`2032` (`39` vsyncs on); the commit follows `165` vsyncs later. The expiry
test is made on a frame begin only, so a release fires on a frame boundary:
at frames of 4 a deadline of `60` fires 68 vsyncs past the arm frame's begin
(`kor5` `P2[5]`'s closing fade opens on vsync `2307` and its source stops on
`2375`), and the inn's `90` stops its score on the frame the step-4 hold reaches
it. In the field and on the world map the world services the release on the
ticks that open a game frame, crediting that frame's step; elsewhere (the
in-field menu's CARD mode, outside the master driver) it counts one a tick. A
count that took the step on every tick would expire a field release at half
its deadline and an overworld one at a third; one that counted a vsync at a
time ran every release on a step above 1 up to two frames early.
Pinned by `engine-scene-host/tests/opening_audio_timeline_disc.rs`.

The arm half also starts the fade the stop finishes: `FUN_800267A8` hands the
slot's sequence handle (`lh 0x536` = slot `+0xA`), the audio level
`_DAT_8007B910` halved (`sll 15` / `sra 16`) and `deadline | 1` to
`FUN_80062004` (`0x800267E4`), the `SsSeqSetVol`-ramp shim. So sub-op `5`
fades the slot's occupant over the deadline and then stops it.

The ramp is a libsnd decrescendo. `FUN_80061EDC` clamps the amount to the
sequence's live volume (`0x80061F3C..0x80061F5C`), arms the slide through
`FUN_8006206C` and raises flag `0x20`; the installer stores the amount as the
slide's span and level counter and the tick count as its total and remaining
count, and picks the rate by which is larger: one unit every
`ticks / amount` calcs, or `amount / ticks` units a calc. Every vsync's
`SsSeqCalc` then runs the descending slide `FUN_8006352C`, whose each move is a
sequence-volume set that re-volumes the held notes. At the cold level the
amount is `107`, the whole volume, so a release of `60` (`61` ticks) takes the
score down one unit a vsync and the expiry cuts it under `50`; a release of `106`
or more steps one unit every one or more vsyncs and reaches `1`, the slide's
last unit being the level counter's zero, which moves nothing. The retail
state `nilboa_delilas_family_pose`, inside `nilboa` `P2[7]`'s `9 (2028) · 5
(60) · 0xA`, holds `2032` at `83` with flag `0x20` up: twenty-four calcs in.

The port runs the same slide on the sequencer's own record
(`legaia_engine_audio::seq_calc::set_decrescendo`, ticked by
`Sequencer::tick_vol_slide` at each flush behind the pump): the field VM's
sub-op `5` reaches the director as `BgmDirector::timed_release_fade`, with the
live level halved and the deadline's low bit raised
(`scene_host::timed_release_fade_args`), on the field-BGM source only (the
ending theme on source `10` is not the slot the arm names). The installer and
the setter are checked against retail in `retail-exec/tests/seq_calc.rs`.

Which track that is depends on the swap window. A cutscene's commonest
music change is `9 · 5 · 0xA`: sub-op `9` raises sound-flag bit 0, the poller
keeps the **outgoing** track in the slot until the `0xA` commit
([the track-swap handshake (`FUN_800243F0` + op-`0x35` sub-op `0xA`)](bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)), and
the release fades that outgoing score out while the new one loads. 204 of the
disc's 205 sub-op `9` starts are committed later in their own record, and 91
of those run a sub-op `5` before the commit
(`engine-scene-host/tests/bgm_swap_commit_disc.rs`; the one exception is
`bubu1`'s `2057`). The port holds the selected track until the commit the same
way, so an expiry inside the window releases the outgoing track and the commit
then starts the new one.

Three calls disarm a release before it expires, each with `sw zero,0x808(gp)`:
the slot's stop `FUN_800266E0` (`0x800266F4`, ahead of its active test) and
re-attach `FUN_80026478` (`0x800264A0`). So the commit, the stop (sub-op `2`),
the replay (sub-op `4`), a mid-scene start's stage-2 teardown and stage-6
attach, the field init's close and a fight's attach of the battle source
(`0x801CF930`, sound set `0` and up) each end it; a set of `-1` attaches
nothing, and the release counts on through the fight. A `9 · 5 · 0xA` committed
before its deadline never stops the track the commit brings in, and a release
armed right after a commit (`jouine`'s `P2[16]`, `9 (2040) · 0xA · 5 (60)`) is
disarmed by `2040`'s attach two frames on (`inference` from the script words:
not captured). Behind sub-op 6 there is no close, and a release armed before
the door counts on in the next scene, as `opstati`'s does. The port's
`World::disarm_sound_release` sits at each of those calls.

## Sub-op 8 replays an empty record

Op `0x35` sub-op `8` is `FUN_80019898`, and it does not touch the field-BGM
slot. It hands the sound-source record at `0x8007057C` to `FUN_80026478`, which
- behind `_DAT_8007B438 == 0`, the dual-mode word and the record's `+8` active
halfword - replays the record's sequence once (`FUN_80062880(id, 1, 1)`, the
`SsSeqPlay` shape), raises `DAT_8007B708` and applies `_DAT_8007B910 >> 1` as
its level; `FUN_80019898` then sets that sequence's volume to
`(DAT_8007B6EC << 15) >> 16` through `FUN_80064890`
(see `ghidra/scripts/funcs/80019898.txt`, `80026478.txt`).

The record is a sibling of the field-BGM record `0x8007052C`: across the
mednafen state library (98 states) its `+0xA` sequence id is always the other
of the two ids `{1, 2}` the field-BGM record is not holding, and in 97 of the
98 the libsnd channel record that id names (`*(0x801CD2C0 + id * 4)`) carries
no stream - its start pointer is below RAM. The 98th has the record's `+8`
clear, where `FUN_80026478` returns before replaying anything. A five-form and
`gp`-relative scan finds no static reference to the record beyond
`FUN_80019898` itself. So in every captured state the op replays nothing
audible, and `BgmDirector::reattach_volume`'s default no-op is the faithful
director behaviour. `DAT_8007B6EC` reads `215` (`0xD7`, the cold audio level)
in 90 of those states, not the `-1` a boot-table reading gives it. The op is
issued eleven times on the disc, each right before a `49 08` state resume and
mostly next to a sub-op `2` pause or a sub-op `0xA` commit.
