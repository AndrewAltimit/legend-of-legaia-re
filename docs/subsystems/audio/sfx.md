# SFX: the bank, the scheduler and residency

Part of [audio](../audio.md): the cue ring, field cues, sustained cues, slot-2 / slot-6 residency, the BGM tail banks and announcer lines.

Maps battle / field cue IDs (the `kind` byte the art-record `HitCue` / overlay scripts emit) to per-cue `SfxEntry` descriptors that describe how to fire a one-shot through the SPU. Engines populate the catalog at startup, then forward `ScheduledCue`-like requests through `SfxScheduler` which queues each request with its retail timing offset and dispatches when the per-frame tick reaches the firing frame.

`SfxBank::from_descriptors` builds the catalog straight from the disc-decoded static SFX table (`legaia_game_tables::sfx_table`): each active descriptor's `program` becomes the `program_index` and its `note` the `key`, so the cue ids `0x00..=0x63` resolve to the retail program/tone instead of a hand-authored stand-in.

## The bank those programs index is named by the cue itself

`FUN_80065034`
calls `FUN_80068b98(vab_id, program)` *before* the program lookup, and that
repoints the libsnd current-bank globals
(`_DAT_801ce33c`/`_DAT_801ce334`/`_DAT_801ce340`) at the slot the cue's `+4`
category selects. Not "whichever VAB is open": the globals are shared with the
sequencer, so a save state sampled after a BGM note holds the music bank in
them (13 distinct VABs across the catalogue), which says nothing about where a
cue keys. Full law, the category -> slot -> PROT map and its four entries:
[`formats/sfx-table.md`](../../formats/sfx-table.md#category-is-a-bank-selector-and-four-banks-are-open-at-once).

Practically, that makes the low id range emphatically **not** the scene's music VAB. The class-2 bank (PROT 0869) that the battle scene loader `FUN_800520F0` (`a1 = 2`) and the Baka init `FUN_801CF00C` stage carries a purpose-built SFX key map at **program 0**: one distinct VAG per semitone, single-note windows `min == max == 60 + i`, lining up 1:1 with the descriptor notes of the UI cue ids (`0x20` note 60, `0x21` note 61, `0x23` note 63, `0x09` note 69). The slot-0 system bank (PROT 0868) carries its own copy of that map, and it is the one the shared UI cues - which are category `0` - actually key.

A scene *music* VAB's program 0 is an ordinary melodic instrument instead - in the `town01` case two tones spanning keys `0..=68` and `69..=101`, with tones 3/5/9 empty - so those same ids would resolve there to an arbitrary instrument note or to nothing at all. The host therefore stages the two pinned SFX banks itself and fires each cue with `SfxBank::play_one_shot(spu, vab)` against the one its category names, falling back to the scene `VabBank` only when nothing staged.

| Cue ID | Meaning |
|---|---|
| `0x1A` | Generic SFX trigger ("play sound" hit cue). Catalog typically maps to per-strike weapon impact tones. |
| `0x4C` | Hit-effect visual (no sound on its own; engines that fold the visual into a synced sound use this slot). |
| `0x80..=0xFE` | Reserved per-character / per-art SFX IDs. Indexed from the per-actor `+0x9C0` table at retail. |

`SfxBank::play_one_shot` delegates to `VabBank::play_tone` - tone by explicit **region index**, the retail cue shape, not the sequencer's key-range `play_note` - for sample, ADSR and the [cue-arm pitch](sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center); the scheduler is a frame-driven queue that returns an `SfxFireBatch` per `tick_frame` call so engines can dispatch through the same `VabBank` they already wired for the BGM sequencer. A `PendingCue` with `frames_remaining = 0` fires on the next tick, so a cue queued mid-frame doesn't fire immediately and gives the host a chance to clear render state first - matching the retail timing where a `HitCue::timing_frames = 1` cue plays one frame after the strike begins.

Implementation: [`crates/engine-audio::sfx`](../../../crates/engine-audio/src/sfx.rs).

## The field's scripted cues ride the retail ring

The field scripts' cues are not `PendingCue`s. Field-VM op `0x36` sub `0` and
the motion VM's op `0x09` call the ring enqueue `FUN_80035B50` with the id
straight from their bytecode, and op `0x36` sub `4` sets that slot's
countdown through `FUN_80035BAC`
([`sfx-table.md`](../../formats/sfx-table.md#the-fields-producers-op-0x36-and-the-motion-vms-op-0x09)).
The engine queues each call on the world as a `SfxRingOp`;
`AudioDirector::route_world_sfx`, which both play hosts call every tick,
replays the queue onto the scheduler's four-slot ring, and the
scheduler returns due ring cues in `SfxFireBatch::ring`, apart from the router
queue. A ring id is keyed as the drainer `FUN_80016B6C` keys it: below `0x200`
through the static table and its category's bank, at or above it through the
scene's own prescript record 0 and the bank that row's `+4` names - the
side-band slot `3` in a town, staged behind the BGM from the op-`0x36` sub-`1`
request ([`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)).

Across every scene MAN on the disc, every scripted id resolves to a row of its
own scene's bank except one: `balden2`'s scripts push `0x20B`, one row past its
eleven-row record 0, which reads the next record's header - voice count zero -
and keys nothing in retail either. `engine-scene-host/tests/field_sfx_ring_disc.rs`
is the census. No scene reaches either producer with no input in its first
4000 ticks: the sites sit behind interactions, walk-ons and timeline branches.

The static half of a field cue is mostly category `6` (the rest are category `0`),
so it keys slot `6` - PROT 0876, the field bank, which shares slot `2`'s SPU
region and which retail's field init reloads whenever a battle, a minigame or a
side-band teardown has cleared the field-bank latch `0x8007BAFC`. Both play
hosts refill that region per mode from `World::sync_sfx_residency`, so a
category-`6` cue keys PROT 0876 in the field and is silent in battle, where
retail's slot 6 is closed; the latch, the writers and the closed-slot rule are
in [`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6).

<a id="a-slot-6-side-band-bank-takes-every-cue"></a>

### A slot-6 side-band bank takes every cue

A side-band request of `3000` or
more (or `1000..=1999`) streams its bank into slot 6, over the field bank, and
when that load lands the swap poller raises `_DAT_8007BA88` (`gp+0x770`; `li v0,0x1`
/ `sw v0,0x770(gp)` at `0x80024B00..0x80024B04`, behind `s1 == 6`). While it is up
the drainer replaces every cue's category with `6` before it reads the mixer record
(`lw v0,-0x4578(v0)` / `li s3,0x6` at `0x80016CB8..0x80016CC8`), the actor tick does
the same for its emitters (`0x8002251C..0x8002252C`), and the poller acknowledges
any new side-band request without loading it (`0x800244C0..0x800244F0`). The only
writer that lowers it is the teardown, op `0x36` sub `3` (`FUN_801D8450`). So a
cutscene that requests such a bank keys its runtime rows from it whatever their
`+4` says: `vozz`'s Genesis Tree touch `P1[7]` requests `3103` (`36 01 80 1F 0C`
at `+0x5B`), pushes `0x211`, a category-`3` row of `vozz`'s record 0, and the
retail states from `vozz_tree_vahn_touch_box` on sound its two voices out of VAB
slot 6 (voice records 22 and 23, `+0x18 = 6`, with the latch at `1`); `map01`'s
story-cutscene arms request `3001` ahead of each spawn, and each of those records
tears it down before its scene change. The port keeps the latch
(`AudioState::sfx_forced_bank`, raised by the sub-`1` arm when the request resolves
to slot 6, lowered by `World::release_field_audio`); both hosts' director keys
ring cues and emitters through slot 6 while `World::sfx_forced_slot` names it.
Without it the tree's cues would read slot 3, which no longer holds the request's bank,
and the whole revival would be silent of its chimes. Retail's latch outlives a fight, in
which slot 6 is closed and a forced cue keys nothing; every shipped request is torn
down inside its own cutscene, and the port applies the latch in the field and on
the overworld only.

## Sustained cues loop until the teardown releases them

A descriptor with `+3 & 0x20` is a sustained cue: the drainer keys it on voices
`7 .. 7 + n` and records `n` in `gp+0x5D0`
([`sfx-table.md`](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)).
Its sample loops (the VAG repeat flag) under a held ADSR sustain, so nothing in
the voice ends it. Two things do: the drainer's own release of the old run when
the next sustained cue keys, and the teardown `FUN_80017910`, which keys off
voices `7 .. 7 + gp+0x5D0`, clears the count and writes `-1` to `gp+0x40C`, the
latched cue id the battle funnels
[drop a repeat against](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat).
With no run held it stores neither.
Its callers:

| Caller | Site | When |
|---|---|---|
| mode init `FUN_8001DCF8` | `0x8001DDA8` | every mode entry - the battle intro's init (`0x801CE974`), a battle's start and the field init after it |
| battle anim commit `FUN_8004AD80` | `0x8004AE68` | any actor's commit whose staged clip `+0x1DA` differs from its latched clip `+0x1DB` (`0x8004AE54..0x8004AE60`), a hit reaction's install and its hand-off to idle included ([below](#a-reactions-commits-release-the-run)); a re-commit of the same clip leaves the run sounding |
| battle tint pass `FUN_80050120` | `0x8005040C` | a monster seat (`3..=6`) in its fade arm, while the low 24 bits of its render node's `+0x74` word are non-zero |
| debug sound test | `overlay_debug_menu` | "stop all" |

So a monster's looping attack sound - the `bse.dat` row a clip's cue track rings
(cue `0x202` in a `map03` fight) - ends on the frame the next clip commits.
Port: `SfxBank::release_sustained` is the teardown over the live voices; the
anim commit raises `SfxRingOp::ReleaseSustained` in call order with the ring
writes, `AudioDirector::apply_sfx_ring_ops` runs it ahead of the frame's drain,
`route_world_sfx` runs it on the edge into or out of a battle, the battle intro's first tick queues it (the intro init's own mode init), a scene load
queues it (`World::release_sustained_sfx`), and the defeat-fade pass
(`World::tick_battle_defeat_sink`) queues it for every fading monster seat
ahead of the sink's absorb / capture gates, as the tint pass's call sits. Measured on the same harness: the `map03` fight keys
`0x202` on voice 7, the next clip commit keys it off, and no cue voice sounds
for longer than a clip.

<a id="a-reactions-commits-release-the-run"></a>

### A hit reaction's commits release the run too

Retail has one clip channel, so the
victim's flinch, its knockdown and the hand-off back to idle are each a commit
`FUN_8004AD80`, and each latches its staged id into `+0x1DB` and tears down a held run
when that id differs from the one before. Frame-stepped from `theeder_summon_mid_cast`
with every seat's anim bytes and the drainer's latch logged
(`scripts/mednafen/drive-timeline.py --seats-out`), the three struck monsters commit their
knockdown `4` at `+881`, `+890` and `+917` vsyncs from the state, and each knockdown rings the
sustained cue `0x27A` `36` vsyncs in. Seat 3's keys at `+918` and `gp+0x40C` reads `0x27A`
with one voice held; seat 5's push at `+926` is a held repeat and is dropped; seat 3's
hand-off to idle at `+941` (`+0x1DB` `4`, staged `0`) writes `-1` and releases the voice,
so seat 4's push at `+953` keys again, and seat 4's own hand-off at `+977` releases that. The
engine plays reactions on a channel of its own, whose commits ran no teardown, so the cue
latched at the first knockdown dropped both later pushes and sounded to the cast's end:
the recording held `4.7` dB more than the engine's render in the cast's last second. The
reaction channel's commits now run the teardown against a latch both channels share
(`Actor::battle_commit_latch`, `World::commit_sustained_teardown`). On the engine's own
steps the struck seats' knockdowns commit a few ticks apart from retail's, so seat 4's
knockdown lands just after seat 3's cue and tears it down, and the engine keys three
`0x27A` where retail keys two. That is pacing, not a missing law: the three hits land a
constant `6` ticks off retail's and each knockdown rings its cue `36` vsyncs in on both
sides, while the flinches run `99`, `100` and `102` ticks where retail's run `98`, `99`
and `98`. Retail's seat 4 commits its knockdown on the vsync before seat 3's cue drains
(`+917` against `+918`), so its teardown finds nothing held; the engine's comes three
ticks after. The child run on the recording's own steps (`LEGAIA_CAST_STEP_TRACK`) leaves
those flinch ends where they were.

A dead monster's death arm runs inside a commit as well, and its staged id decides it.
For a monster at HP `0` the knockdown's ladder row writes neither `+0x1DA` nor `+0x1DC`
(`0x8004BEB4..0x8004BEE0`), so the knockdown's natural end commits the knockdown's own
id and releases nothing, unless `+0x1DC` bit 2 survived into the knockdown (the cut
commit masks `0xFC`, `0x80047A38`), when it stages `0` (`0x80047B44`) and the run is
released. The held knockdown's later passes commit that same id again.

## Retail capture of the slot-2 / slot-6 residency

The VAB slot records sit at `0x80091508 + slot * 12` (the drainer's `lui t1,
0x8009; addiu t1,t1,0x1508` at `0x80016CD8`), with the enable byte at `+0xB`;
slots 2 and 6 share the header pointer `0x8008D708`, so one header copy serves
whichever of them is open. Two probes of
[`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)
watch the latch `0x8007BAFC` for writes, exec-break the VAB loader
`FUN_8001FC00` (`a0` raw PROT index, `a1` slot), the closer `FUN_8001FF58`, the
mode initialiser `FUN_8001DCF8` and the warp `FUN_80025980`, and sample both
enable bytes every vsync.

**Field -> battle -> field** (`retona_field_card_boot`, the step counter
`0x8007B5FC` poked to `1`, a Cross cadence through the fight; vsyncs):

| vsync | event |
|---|---|
| 174 | `FUN_8001DCF8(0x0A)` - the encounter transition; latch still `1` |
| 444 | `FUN_8001DCF8(0x0C)` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`), latch `-> 0` at `0x8001DFC0`; slot 6's enable drops |
| 638, 674 | the battle scene loader (`ra 0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`, twice; slot 2 enabled at 675 |
| 3853 | raw `0x37B` (PROT 0889) into slot `11` at results, closed again at 3886 |
| 4252 | the field init closes `2`, `7`, `8`, `11` (`0x801D68A4..0x801D68BC`); slot 2's enable drops |
| 4379 | the field init loads raw `0x36E` (PROT 0876) into slot `6` (`ra 0x801D7034`), latch `-> 1` at `0x801D7028`; slot 6 enabled at 4437 |

Every row is the table in `sfx-table.md`, site for site.

**Field -> minigame** (`baka_fighter_entry_pretransition`; that state's resident
SCUS carries the new-game starting-bag seed, a patch site outside every audio
path): the warp `FUN_80025980` (`ra 0x800161A4`) clears the latch at `0x800259A4`
and closes nothing; `FUN_8001DCF8(0x0C)` runs from the minigame overlay
(`ra 0x801CF05C`) with the mode word `0x18`, so its close-and-clear arm - keyed on
the mode word reading `0x14` (`0x8001DF74..0x8001DF80`) - does **not** run; the
overlay then loads PROT 0869 into slot `2` (`0x801CF250` / `0x801CF288`). From
vsync 381 on, slots 2 **and** 6 are both enabled over the one region: slot 6's
header is PROT 0876's, the samples under it PROT 0869's.

**The Muscle Dome's hub** (`minigame_muscle_dome`, a retail mednafen state at mode
`0x19`): latch `0`, slot 2 **closed**, slot 6 **open**, and the shared header at
`0x8008D708` is PROT 0876's (`pBAV`, total size `0x2C090`, the same header bytes
as the field state `s3_rimelm_freeroam`). So at the dome's hub the region holds
the field bank intact and no class-2 bank at all.

**A Muscle Dome round** takes the battle residency, exactly as a field battle
does. [`run_w3a_captures.sh dome`](../../../scripts/pcsx-redux/run_w3a_captures.sh)
starts from `baka_fighter_entry_pretransition` (the same seed-only SCUS as
above), re-pokes the warp's `u16` sub-id `0x8007BA34` from `4` to `5` so the
mode-24 init streams the arena (PROT 0977) instead of the Baka overlay, and
drives a Cross cadence into a round (vsyncs):

| vsync | event |
|---|---|
| 140 | the warp `FUN_80025980` clears the latch at `0x800259A4` |
| 347 | the hub runs (mode `0x19`): slot 2 closed, slot 6 open, header at `0x8008D708` PROT 0876's |
| 933 | `FUN_8001DCF8(0x0C)` from `0x80055D64` with the mode word `0x14`: closes `6` (`0x8001DFB4`) and `3` (`0x8001DFBC`); slot 6's enable drops |
| 1095, 1131 | the battle scene loader (`ra 0x800523B4`, `0x8005241C`) loads raw `0x367` (PROT 0869) into slot `2`; slot 2 enabled at 1132 |

In the round the shared header at `0x8008D708` is PROT 0869's (`pBAV`, total
size `0x2FB00`). So the class-2 bank replaces the field bank in the region for a
round, which is the port's model: `World::sync_sfx_residency` runs
`battle_init` on entering `SceneMode::MuscleDome`
([`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)).

### Engine port

`SfxBankResidency` tracks slot 2's and slot 6's enables
separately (`slot_open`), so the Baka Fighter state - both open, slot 6 stale
(`stale_open_slot`) - is represented; the hosts stage only the bank the region
holds, so a cue on the stale slot is silent rather than played through the wrong
header. The port's dome mode is a leg and takes the battle arm.

## The banks that borrow the BGM region's tail

The port's SPU map has no room for two of retail's variable banks, so both play
hosts park them behind the current track, in the BGM region above its samples:
the reward bank (PROT 0889, slot `11`, staged when the results frame queues cue
`0x50`) and a script-selected side-band bank (slot `3`, staged while the world
is in a field-family mode). One kernel, `legaia_engine_audio::bgm_tail::BgmTail`,
holds their placement, their residency and the side-band retry memo, and both
directors drive it (`AudioDirector` natively, `LegaiaRuntime`'s SFX channel
on the browser page).

### Residency follows retail's closes, not the track

Retail gives both banks
their own SPU base (slot `3` at `0x60010`, slot `11` at `0x6F010`,
[`sfx-table.md`](../../formats/sfx-table.md#which-prot-entry-reaches-which-slot)),
and `FUN_800243F0`'s BGM stream arm loads the next track into slot `1`
(`jal 0x8001FC00` with `a1 = 1` at `0x80024678`, then `FUN_8001E54C(1, ..)` at
`0x80024780`) with no call to the VAB closer `FUN_8001FF58`. A track change
therefore leaves both banks open. What closes them is their own close: the
battle mode init closes slot `3`, and the field init `FUN_801D6704` closes slots
`7`, `8` and `11` (`jal 0x8001FF58` at `0x801D68A4` / `0x801D68AC` /
`0x801D68B4`, each `a0` a delay-slot immediate; PROT 0897, read from the
image's bytes). The kernel's rule is that pair plus the port's own placement: a
track whose samples end past a borrower's base overwrote it and drops it
(`observe_bgm_end`); one that ends below keeps it. The side-band bank leaves
with the field-family mode, and the reward bank is dropped whenever the world
is in one.

Both directors apply that one rule, including the reward bank's drop at the
field init, so it cannot outlive its battle when the field track is smaller.

### The retry memo keys on the free tail

A side-band bank that does not fit is
not re-read every tick: the attempt is remembered against
`BgmTail::generation`, which moves only when the free tail can have changed - the
track's sample end moved, or a borrower was dropped. A door stages no bank, so
the free tail is unchanged and the memo survives a door on both hosts, as
retail's side-band request does.

The director calls `observe_bgm_end` after every track upload and before each
tail placement; the call is idempotent.

### A voice follows its bank up the tail

A borrower's sample can still be
sounding when a track lands on it. `rikuroa`'s entry script, with flag `0x289`
up after the Caruban fight, requests side-band `2012`, starts track `2025` and
spawns P2[50], which shatters Caruban and rings cue `0x20D`. That cue is a
side-band one-shot whose sample ends on an end flag with no repeat, and the
track loads a few frames after it. Retail's slot `3` has its own base, so
the sample plays out. In the port the track overruns the bank, and a voice
left on the old span reads the track's instruments: a looped one holds for
good, which players heard as a horn looping over the scene. `observe_track`
records every voice reading a dropped span (`BgmTail::observe_bgm_end_spans`)
with its key-on count. A re-stage of the same bank in that slot moves those
voices onto the new copy at the same offset (`Voice::rebase`), so the cue
ends where retail's does. Any voice no re-stage claims is cut once the frame's
SFX routing ends, because its sample is gone.
Pinned by `engine-session/tests/rikuroa_caruban_aftermath_audio_disc.rs`.

## The scheduler under a menu-overlay screen

Retail runs the pause menu, a shop and the prize exchange at game mode `0x17`,
with the field overlay swapped out. That mode's per-frame handler `FUN_80025F74`
still calls the cue drainer `FUN_80016B6C` (`jal` at `0x80025F9C`, after
`FUN_8001698C` and `FUN_80017978` both return `0`) - the same shape as the
default handler `FUN_80025EEC`. A cue already delayed when the screen opened
therefore keeps ageing under it and fires on time.

Both hosts step the scheduler once per sim tick under such a screen, through
one session step, `BootSession::step_overlay_sfx`: the native window's frozen
arms call it as `tick_menu_sfx`, and the page's frame loop, which runs no
`tick_frame` while the field is frozen, calls it through the export
`play_tick_overlay_sfx`. Menu blips themselves fire
immediately on both.

## Minigame announcer lines are listed ahead of use

The field's CD-XA one-shots are listed at scene load
(`field_xa::scene_xa_prestage` into `World::drain_field_xa_prestage`), so the
page, which decodes a clip the bank lacks one request per frame, has them
staged before their ops. The two minigame chromes that start `FUN_8003D53C`
lines feed the same list through `World::queue_xa_prestage`:

- **Baka Fighter.** Entering the duel lists every line the chrome can start -
  the intro card's two (`XA33` channels `0x0E` / `0x0F`), the countdown's four
  (`0x0A`..`0x0D`) and the round banner's `XA32` line for this round and the
  next (`baka_fighter_chrome::announcer_xa_prestage`). Each round advance lists
  the banner line one round further (`BakaChrome::take_xa_prestage`).
- **Muscle Dome hub.** The hub starts its first-visit intro line on the same
  frame the leg opens, and the scene host drains a door warp inside the tick
  whose field step armed it, so the hub's two lines (the intro and the ROUND
  card, `muscle_ringside::hub_xa_prestage`) are listed before the door
  instead: when a scene whose MAN carries a `3E 69` warp loads
  (`field_xa::scene_minigame_door_xa_prestage` - koin1's course menu), and at
  a launcher's `World::request_minigame_warp`, whose page export stages the
  list before the next tick. Each leg's opening lists them again (a no-op
  once staged).

The native window reads a clip's span synchronously and drains the list
unread.
