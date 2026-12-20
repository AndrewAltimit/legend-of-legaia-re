# SFX: cues, banks and scheduling

Part of [audio](../audio.md): how a sound-effect cue becomes a voice, which bank it plays from,
how long it sounds, and which banks are resident in each game mode.

A **cue** is a sound-effect id. A cue names a descriptor (program, tone, note, voice count and
bank category), and the descriptor's category names the VAB it plays from. Cues wait in a
four-slot ring with a countdown each; the drainer `FUN_80016B6C` keys the ones that are due once a
frame.

In the port, `SfxBank` maps cue ids to `SfxEntry` descriptors, and `SfxScheduler` queues each
request with its retail timing offset. `SfxBank::from_descriptors` builds the catalog from the
static SFX table on the disc (`legaia_game_tables::sfx_table`): each active descriptor's `program`
becomes the `program_index` and its `note` the `key`, so cue ids `0x00..=0x63` resolve to the
retail program and tone. Battle ids arrive as the `kind` byte of an art record's `HitCue` or from
overlay scripts.

<a id="the-bank-those-programs-index-is-named-by-the-cue-itself"></a>

## Bank selection

Each cue selects its own bank; it does not play from the scene's music VAB. `FUN_80065034` calls
`FUN_80068b98(vab_id, program)` before the program lookup, which points the libsnd current-bank
globals (`_DAT_801ce33c`/`_DAT_801ce334`/`_DAT_801ce340`) at the slot the cue's `+4` category
selects. The category -> slot -> PROT map is in
[`formats/sfx-table.md`](../../formats/sfx-table.md#category-is-a-bank-selector-and-four-banks-are-open-at-once).

The sequencer shares those globals, so a save state sampled after a BGM note holds the music bank
in them (13 distinct VABs across the catalogue). They do not show which bank a cue uses.

The shared interface cues (category `0`) play from the slot-0 system bank (PROT 0868). It and the
class-2 bank (PROT 0869) each carry a purpose-built key map at **program 0**: one distinct VAG per
semitone, single-note windows `min == max == 60 + i`, matching the UI cue ids' descriptor notes
one to one (`0x20` note 60, `0x21` note 61, `0x23` note 63, `0x09` note 69). The class-2 bank is
loaded by the battle scene loader `FUN_800520F0` (`a1 = 2`) and the Baka init `FUN_801CF00C`.

A scene music VAB's program 0 is an ordinary instrument (in `town01`, two tones spanning keys
`0..=68` and `69..=101`, tones 3/5/9 empty), so those ids would give an arbitrary note or nothing
there. The host loads the two SFX banks itself and fires each cue with
`SfxBank::play_one_shot(spu, vab)` against the bank its category names. It uses the scene
`VabBank` only when neither is loaded.

Some cue ids have a fixed meaning:

| Cue ID | Meaning |
|---|---|
| `0x1A` | Generic SFX trigger ("play sound" hit cue). Catalog typically maps to per-strike weapon impact tones. |
| `0x4C` | Hit-effect visual (no sound on its own; engines that fold the visual into a synced sound use this slot). |
| `0x80..=0xFE` | Reserved per-character / per-art SFX IDs. Indexed from the per-actor `+0x9C0` table at retail. |

### Port of the key-on

- `SfxBank::play_one_shot` calls `VabBank::play_tone` for the sample, ADSR and [cue-arm
  pitch](sequencer-voices.md#the-key-on-pitch-law---note-against-the-tones-center). `play_tone`
  takes the tone by explicit **region index**, as retail cues do; the sequencer's `play_note`
  looks it up by key range.
- The scheduler returns an `SfxFireBatch` per `tick_frame`, so hosts play it through the `VabBank`
  already connected for the BGM sequencer.
- A `PendingCue` with `frames_remaining = 0` fires on the next tick. In retail too, a
  `HitCue::timing_frames = 1` cue plays one frame after the strike begins.

Implementation: [`crates/engine-audio::sfx`](../../../crates/engine-audio/src/sfx.rs).

### The ring's two write cursors

A battle writes the ring through a cursor of its own. The cue funnels `FUN_8004FE5C` and
`FUN_8004FCC8` and the cast commit (`0x8004B24C..0x8004B298`) take the slot from the battle
context's byte `ctx[+0x9]` and wrap it to `0` past `3`. The field's `gp+0x158` / `gp+0x15A` stay
where they were: they read the same in two states of one fight whose `ctx[+0x9]` moved from `0` to
`3`. `FUN_80055B6C` clears the byte with the rest of the context as a battle starts (the zeroing
loop at `0x80055F14`).

The drain walks the slots in order, not in the order of the pushes. Of two cues pushed in one pass
on slots `3` and `0`, the later one keys first, takes the first voice, and decides which voice the
next cue cuts short.

A pass's pushes follow the seats. `FUN_80047430` runs each seat's cue walk, the one behind a
commit included, inside that seat's own tick. A party member struck by a monster sits in an
earlier seat than the striker, so the member's reaction (`0x54`) is pushed ahead of the striker's
impact cue (`0x08`) on the same pass.

Port: `SfxCueRing::push_battle_cue`, `World::seat_order_pass_cues`. The item and magic lists of the
battle menu write through the field cursor in retail and through the battle's in the port; nothing
else is pushed on their frames. Grade `disassembly` + `capture` (the ring's slots frame by frame in
`party_battle_vahn_string_pre` and `tetsu_spar_tetsu_attack_pre`).

<a id="the-fields-scripted-cues-ride-the-retail-ring"></a>

## Cues from field scripts

Field and motion scripts put cues on the same ring. Field-VM op `0x36` sub `0` and the motion VM's
op `0x09` call the ring enqueue `FUN_80035B50` with the id from their bytecode, and op `0x36` sub
`4` sets that slot's countdown through `FUN_80035BAC`
([`sfx-table.md`](../../formats/sfx-table.md#the-fields-producers-op-0x36-and-the-motion-vms-op-0x09)).

The drainer looks the id up in one of two tables:

| Id | Descriptor | Bank |
|---|---|---|
| below `0x200` | the static table | the one its category names |
| `0x200` and up | the scene's prescript record 0 | the one that row's `+4` names; in a town the side-band slot `3`, loaded behind the BGM from the op-`0x36` sub-`1` request ([`sfx-table.md`](../../formats/sfx-table.md#the-side-band-bank-a-field-script-selects)) |

In the port the engine queues each call on the world as a `SfxRingOp`.
`AudioDirector::route_world_sfx`, which both play hosts call every tick, replays the queue onto
the scheduler's four-slot ring, and the scheduler returns due ring cues in `SfxFireBatch::ring`,
apart from the router queue.

Every scripted id on the disc resolves to a row of its own scene's bank except one: `balden2`'s
scripts push `0x20B`, one row past its eleven-row record 0, which reads the next record's header
(voice count zero) and plays nothing in retail either.
`engine-scene-host/tests/field_sfx_ring_disc.rs` is the census. No scene reaches either producer
without input in its first 4000 ticks, because the sites are behind interactions, walk-ons and
timeline branches.

Field cues from the static table are mostly category `6` (the rest `0`) and play from slot `6`,
PROT 0876, the field bank. It shares slot `2`'s SPU region, and retail's field init reloads it
whenever a battle, a minigame or a side-band teardown has cleared the field-bank latch
`0x8007BAFC`. Both hosts refill that region per mode from `World::sync_sfx_residency`, so a
category-`6` cue plays PROT 0876 in the field and is silent in battle, where retail's slot 6 is
closed ([`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)).

<a id="a-slot-6-side-band-bank-takes-every-cue"></a>

<a id="a-slot-6-side-band-bank-takes-every-cue"></a>

### Side-band bank in slot 6

A cutscene can load a sound bank over the field bank, and while it is loaded every cue plays from
it. A side-band request of `3000` or more (or `1000..=1999`) streams its bank into slot 6. When
that load lands, the swap poller raises the latch `_DAT_8007BA88` (`gp+0x770`; `li v0,0x1` /
`sw v0,0x770(gp)` at `0x80024B00..0x80024B04`, behind `s1 == 6`). While the latch is up:

- the drainer replaces every cue's category with `6` before it reads the mixer record
  (`lw v0,-0x4578(v0)` / `li s3,0x6` at `0x80016CB8..0x80016CC8`);
- the actor tick does the same for its emitters (`0x8002251C..0x8002252C`);
- the poller acknowledges any new side-band request without loading it (`0x800244C0..0x800244F0`).

Only the teardown, op `0x36` sub `3` (`FUN_801D8450`), lowers it. The scenes that use it are in
the [case notes](case-notes.md#cutscene-banks-in-slot-6).

The port keeps the latch in `AudioState::sfx_forced_bank`. The sub-`1` arm raises it when the
request resolves to slot 6, and `World::release_field_audio` lowers it. Both hosts' director plays
ring cues and emitters through slot 6 while `World::sfx_forced_slot` names it. Retail's latch
outlives a fight, where slot 6 is closed and a forced cue plays nothing. Every shipped request is
torn down inside its own cutscene, so the port applies the latch only in the field and on the
overworld.

<a id="sustained-cues-loop-until-the-teardown-releases-them"></a>

## Sustained cues

A descriptor with `+3 & 0x20` is a sustained cue: it loops until something releases it. The
drainer keys it on voices `7 .. 7 + n` and records `n` in `gp+0x5D0`
([`sfx-table.md`](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)).
Its sample loops (the VAG repeat flag) under a held ADSR sustain, so nothing in the voice ends it.
Two things release it:

- the next sustained cue, for which the drainer releases the old run first;
- the teardown `FUN_80017910`, which keys off voices `7 .. 7 + gp+0x5D0`, clears the count and
  writes `-1` to `gp+0x40C`, the latched cue id the battle funnels [drop a repeat
  against](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat). With no run held it
  stores neither.

The teardown's callers are:

| Caller | Site | When |
|---|---|---|
| mode init `FUN_8001DCF8` | `0x8001DDA8` | every mode entry - the battle intro's init (`0x801CE974`), a battle's start and the field init after it |
| battle anim commit `FUN_8004AD80` | `0x8004AE68` | any actor's commit whose staged clip `+0x1DA` differs from its latched clip `+0x1DB` (`0x8004AE54..0x8004AE60`), a hit reaction's install and its hand-off to idle included ([below](#a-reactions-commits-release-the-run)); a re-commit of the same clip leaves the run sounding |
| battle tint pass `FUN_80050120` | `0x8005040C` | a monster seat (`3..=6`) in its fade arm, while the low 24 bits of its render node's `+0x74` word are non-zero |
| debug sound test | `overlay_debug_menu` | "stop all" |

A monster's looping attack sound (the `bse.dat` row a clip's cue track plays) therefore ends on
the frame the next clip commits. In a measured `map03` fight cue `0x202` keys on voice 7, the next
clip commit keys it off, and no cue voice sounds longer than a clip.

### Port of the teardown

`SfxBank::release_sustained` is the teardown over the live voices. It runs or is queued at these
points:

- The anim commit raises `SfxRingOp::ReleaseSustained` in call order with the ring writes, and
  `AudioDirector::apply_sfx_ring_ops` runs it ahead of the frame's drain.
- `route_world_sfx` runs it on the edge into or out of a battle.
- The battle intro's first tick queues it, for the intro init's own mode init.
- A scene load queues it (`World::release_sustained_sfx`).
- The defeat-fade pass (`World::tick_battle_defeat_sink`) queues it for every fading monster seat,
  ahead of the sink's absorb / capture gates, where the tint pass makes its call.

<a id="a-reactions-commits-release-the-run"></a>

<a id="a-hit-reactions-commits-release-the-run-too"></a>

### Release by hit reactions

A struck monster's reaction also releases a held cue. Retail has one clip channel, so the flinch,
the knockdown and the hand-off back to idle are each a commit `FUN_8004AD80`. Each commit latches
its staged id into `+0x1DB` and tears down a held run when that id differs from the one before.
The [case notes](case-notes.md#knockdown-cues-under-theeder) follow three monsters struck by one
summon.

The port plays reactions on a separate channel. Their commits run the teardown against a latch
both channels share (`Actor::battle_commit_latch`, `World::commit_sustained_teardown`).

A dead monster's death arm also runs inside a commit, and its staged id decides whether the cue is
released. For a monster at HP `0` the knockdown's ladder row writes neither `+0x1DA` nor `+0x1DC`
(`0x8004BEB4..0x8004BEE0`), so the knockdown's natural end commits its own id and releases
nothing. The exception is a knockdown into which `+0x1DC` bit 2 survived (the cut commit masks
`0xFC`, `0x80047A38`): it stages `0` (`0x80047B44`) and the run is released. The held knockdown's
later passes commit that same id again.

<a id="retail-capture-of-the-slot-2--slot-6-residency"></a>

## Residency of slots 2 and 6

Slots 2 and 6 are one region of SPU RAM used by two banks: the field bank in the field and the
class-2 bank in battle. The VAB slot records are at `0x80091508 + slot * 12` (the drainer's
`lui t1,0x8009; addiu t1,t1,0x1508` at `0x80016CD8`), with the enable byte at `+0xB`. The two
slots share the header pointer `0x8008D708`, so one header copy serves whichever is open.

| Transition | Slot 2 | Slot 6 | Region holds |
|---|---|---|---|
| Field to battle | loaded with PROT 0869 | closed | class-2 bank |
| Battle to field | closed | loaded with PROT 0876 | field bank |
| Field to a minigame that loads PROT 0869 (Baka Fighter) | loaded | still open, but stale | class-2 bank |
| Muscle Dome hub | closed | open | field bank |
| Muscle Dome round | loaded with PROT 0869 | closed | class-2 bank |

The retail captures behind each row are in the [case
notes](case-notes.md#slot-2-and-slot-6-captures), and they match the table in
[`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6) site for site.

<a id="engine-port"></a>

### Port of the residency

`SfxBankResidency` tracks slot 2's and slot 6's enables separately (`slot_open`), so it can
represent the Baka Fighter state with both open and slot 6 stale (`stale_open_slot`). The hosts
load only the bank the region holds, so a cue on the stale slot is silent and does not play
through the wrong header. A Muscle Dome round takes the battle arm: `World::sync_sfx_residency`
runs `battle_init` on entering `SceneMode::MuscleDome`.

<a id="the-banks-that-borrow-the-bgm-regions-tail"></a>

## Banks stored behind the music

The port's SPU map has no room for two of retail's variable banks, so both hosts place them in the
BGM region, above the current track's samples:

- the reward bank (PROT 0889, slot `11`), loaded when the results frame queues cue `0x50`;
- a script-selected side-band bank (slot `3`), loaded while the world is in a field-family mode.

`legaia_engine_audio::bgm_tail::BgmTail` holds their placement, their residency and the record of
failed side-band attempts. The `AudioDirector` both hosts run drives it (the page's `PageDirector`
in `web-play::play_sfx`).

<a id="residency-follows-retails-closes-not-the-track"></a>

### Residency

In retail a track change leaves both banks open. Each has its own SPU base (slot `3` at `0x60010`,
slot `11` at `0x6F010`,
[`sfx-table.md`](../../formats/sfx-table.md#which-prot-entry-reaches-which-slot)), and
`FUN_800243F0`'s BGM stream arm loads the next track into slot `1` (`jal 0x8001FC00` with `a1 = 1`
at `0x80024678`, then `FUN_8001E54C(1, ..)` at `0x80024780`) with no call to the VAB closer
`FUN_8001FF58`. The banks have their own closes: the battle mode init closes slot `3`, and the
field init `FUN_801D6704` closes slots `7`, `8` and `11` (`jal 0x8001FF58` at `0x801D68A4` /
`0x801D68AC` / `0x801D68B4`, each `a0` a delay-slot immediate; PROT 0897, read from the image's
bytes).

The port applies those closes and adds one rule for its own placement: a track whose samples end
past a stored bank's base has overwritten it, so the bank is dropped (`observe_bgm_end`). The
side-band bank is dropped with the field-family mode. The reward bank is dropped whenever the
world is in one, so it cannot outlast its battle when the field track is smaller.

<a id="the-retry-memo-keys-on-the-free-tail"></a>

### Retries

A side-band bank that does not fit is not read again every tick. The attempt is remembered against
`BgmTail::generation`, which changes only when the free space can have changed: the track's sample
end moved, or a stored bank was dropped. A door stages no bank, so the record survives a door, as
retail's side-band request does. The director calls `observe_bgm_end` (idempotent) after every
track upload and before each placement.

<a id="a-voice-follows-its-bank-up-the-tail"></a>

### Voices on a moved bank

A cue can still be sounding from a side-band bank when a new track overwrites it. In retail the
bank has its own address and the sample plays out. In the port, a voice left on the old span would
read the new track's instruments, and a looped one would not end. The scene that shows this is the
aftermath of the [Caruban fight](case-notes.md#side-band-cue-after-caruban).

`observe_track` records every voice reading a dropped span (`BgmTail::observe_bgm_end_spans`) with
its key-on count. When the same bank is loaded into that slot again, those voices move onto the
new copy at the same offset (`Voice::rebase`), so the cue ends where retail's does. A voice whose
bank is not loaded again is cut once the frame's SFX routing ends, because its sample is gone.

<a id="the-scheduler-under-a-menu-overlay-screen"></a>

## Cues under a menu screen

A cue already delayed when a menu-overlay screen opens keeps counting down and fires on time.
Retail runs the pause menu, a shop and the prize exchange at game mode `0x17`, with the field
overlay swapped out. That mode's per-frame handler `FUN_80025F74` still calls the cue drainer
`FUN_80016B6C` (`jal` at `0x80025F9C`, after `FUN_8001698C` and `FUN_80017978` both return `0`),
as the default handler `FUN_80025EEC` does.

Both hosts step the scheduler once per sim tick under such a screen through one session step, `BootSession::step_overlay_sfx`: the native window's frozen arms call it as `tick_menu_sfx`, and the page's frame loop, which runs no `tick_frame` while the field is frozen, calls it through the export `play_tick_overlay_sfx`. Menu blips fire immediately on both.

<a id="minigame-announcer-lines-are-listed-ahead-of-use"></a>

## Minigame announcer lines

Announcer lines are CD-XA clips, and the browser page decodes a clip it lacks at one request per
frame, so each line is listed before it is needed. The field's CD-XA one-shots are listed at scene
load (`field_xa::scene_xa_prestage` into `World::drain_field_xa_prestage`). The two minigames that
start `FUN_8003D53C` lines feed the same list through `World::queue_xa_prestage`:

- **Baka Fighter.** Entering the duel lists every line the chrome can start - the intro card's two (`XA33` channels `0x0E` / `0x0F`), the countdown's four (`0x0A`..`0x0D`) and the round banner's `XA32` line for this round and the next (`baka_fighter_chrome::announcer_xa_prestage`). Each round advance lists the banner line one round further (`BakaChrome::take_xa_prestage`).
- **Muscle Dome hub.** The hub starts its first-visit intro line on the frame the leg opens, and the scene host drains a door warp inside the tick whose field step armed it, so the hub's two lines (the intro and the ROUND card, `muscle_ringside::hub_xa_prestage`) are listed before the door: when a scene whose MAN carries a `3E 69` warp loads (`field_xa::scene_minigame_door_xa_prestage` - koin1's course menu), and at a launcher's `World::request_minigame_warp`, whose page export stages the list before the next tick. Each leg's opening lists them again (a no-op once staged).

The native window reads a clip's span synchronously and drains the list unread.
