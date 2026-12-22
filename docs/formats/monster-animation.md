# Monster (enemy) battle animation

A battle monster animates as a set of rigid body parts: one translation + rotation keyframe per TMD object per frame, with no skinning. The clips live **inside the monster's own archive block** (extraction PROT entry 867, CDNAME block `monster_data` under the [-2 numbering correction](cdname.md#numbering-space)), one clip per *action entry*. Each action entry also carries everything timed to that clip: hit beats, effect spawns, sound cues, root motion and loop window.

This is a different format from the [ANM container](anm.md) that drives field actors, and the archive is not the [player battle files](battle-data-pack.md) (extraction 863..866), although those files carry the same per-action entry family for the party.

Parser: `legaia_actor_formats::monster_archive` (`MonsterAnimation`, `PartPose`, `animations`, `animations_by_entry`, `idle_animation`), implemented in `crates/actor-formats`.

## At a glance

```mermaid
flowchart TD
    A["PROT 867 monster archive"] --> S["slot (id-1) * 0x14000<br/>LZS stream at slot+4"]
    S --> B["decoded block"]
    B --> R["stat record<br/>+0x4A count, +0x4C u32 offsets[]"]
    B --> M["TMD mesh (+0x04)"]
    B --> X["texture pool (+0x08)"]
    R --> E["action entry i"]
    E --> H["head +0x00..+0x8B<br/>tag, beats, effects, cues, motion"]
    E --> K["+0x8C packed stream<br/>parts x frames x 9 bytes"]
```

Action entry head (offsets from the entry start). The byte at `+0x00` is read two ways: as the action tag by the installers and searches, and as the first power byte by the damage kernel.

| Offset | Size | Field | Meaning | Confidence |
|---|---|---|---|---|
| `+0x00` | 1 | action tag | Semantic tag, [tabulated below](#action-tags-and-the-0x1ef-reaction-map) | Confirmed |
| `+0x00..+0x03` | 4 | power bytes | One per hit, indexed by the actor's per-clip hit index `+0x1F4` | Confirmed |
| `+0x04`, `+0x08` | 4 + 4 | clip-morph lanes | 1-based index into the block's extra offsets (`0` = none); the loader turns it into a pointer to a [clip morph](#clip-morphs-fun_800495c8--fun_80049858) | Confirmed |
| `+0x0C` | i16 | root speed | Per-tick approach speed along the facing | Confirmed |
| `+0x0E` | i16 | end step | Distance the clip leaves the body from its start ([details](#the-end-of-clip-step-0x0e)) | Confirmed |
| `+0x10..+0x13` | 4 | event-frame list | Zero-terminated ascending frame indices ([details](#event-frame-list-entry-0x100x13)) | Confirmed; "contact" Inferred |
| `+0x14..+0x53` | 8 x 8 | effect-script records | `[gate][effect][i16 x, y, z]` ([details](#effect-script-records-entry-0x140x53)) | Confirmed |
| `+0x54..+0x73` | 8 x 4 | sound-cue track | `[u16 frame][u16 cue]` ([details](#sound-cue-track-entry-0x540x73)) | Confirmed |
| `+0x74` | 1 | AGL cost | Action cost spent from the AGL gauge | Confirmed |
| `+0x76` | 1 | event gate | `0` enables the mid-clip event commit and the hit-event side | Confirmed |
| `+0x77` | 1 | sub-id / attach key | Read by the party loader's clip-morph key scan ([player battle files](battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)) and the weapon-trail trigger; the after-image ring id is this byte plus `0x10`. On a monster seat it is also the move-name id: the commit opens the name label on this spell-table id ([below](#a-monster-clip-names-its-move)) | Confirmed |
| `+0x78` | 1 | playback rate | `1` or `2` in retail | Confirmed |
| `+0x7A` | 1 | status / impact selector | Same enum as a move-power record's `+0x0A` | Confirmed |
| `+0x84` | 1 | loop-hold seed | Seeds the actor's loop-hold counter | Confirmed |
| `+0x85`, `+0x86` | 1 + 1 | loop window | Start and end frame | Confirmed |
| `+0x87` | 1 | solo / freeze | Non-zero freezes the other actors; not a sound cue | Confirmed |
| `+0x88` | 4 | stream self-pointer | Zero on disc; loader points it at `+0x8C` | Confirmed |
| `+0x8C` | var | packed stream | `[u8 parts][u8 frames][parts x frames x 9 bytes]` ([details](#packed-stream-entry-0x8c)) | Confirmed |

## Where it lives

Each monster's decoded archive block is `[stat record + +0x4C action-offset array][name][TMD mesh @ +0x04][per-action entries][texture pool @ +0x08]`. The stat record's `magic_count` byte (`+0x4A`) counts the action entries the `+0x4C` `u32` array points at. Every animation the monster has is one of these entries, not only its spells.

Action **index 0** is the neutral **idle** the engine loops. Index 1 is the **move** cycle played while the monster advances on a target (a walk, or a flight cycle for fliers). The rest are reactions, attacks and special actions.

<a id="the-slot-is-transferred-whole-the-block-only-fills-part-of-it"></a>

### Slot transfer size

The archive is a flat array of fixed `0x14000`-byte slots, `slot = (id-1) * 0x14000`. The loader `FUN_800542C8` (`ghidra/scripts/funcs/800542c8.txt`):

1. Computes the slot offset as `(id-1) * 5 << 14` (`sll v0,v1,0x2; addu v0,v0,v1; sll v0,v0,0xe` at `0x80054524`) and turns it into a sector seek.
2. Reads a literal `0x28` sectors (`li a1,0x28` at `0x80054608`, before `jal 0x8003E800`). The host-file branch at `0x800545F0` passes the same span as a byte count (`lui a2,0x1; ori a2,a2,0x4000`).
3. Hands `slot + 4` to the LZS decoder (`jal 0x8001A55C` at `0x8005465C`), which stops at the stream's own terminator.

So the bytes between a block's compressed stream and the end of its slot are transferred and never interpreted. Every slot ends in such a run and the entry's extent is an exact multiple of the stride, so the slot boundary is a **declared** bound. [Byte accounting](../tooling/byte-accounting.md) claims those runs as `pad`; they are the largest run of declared slack on the disc and hide no format.

Slots whose head word is `0x10` are not blocks: they carry a raw PSX TIM at the slot head, zero-filled to the same stride. The loader reads one eight slots past any formation id above `0xB2` and uploads it at fixed coordinates ([battle.md](../subsystems/battle.md#the-boss-effect-page)).

<a id="action-tags-and-the-0x1ef-reaction-map"></a>

## Action tags and the reaction map

The entry's first byte (`+0x00`) is a tag that gives the clip's meaning:

| tag | meaning |
|---|---|
| `0` | idle loop |
| `1` | walk / approach cycle |
| `2`, `3` | light hit reactions (flinch variants) |
| `4` | knockdown (heavy hit / death fall) |
| `5` | get-up |
| `7`, `8`, `9` | ready / recover / defeat poses (player files) |
| `0x0B` | block |
| `0x0C..0x1F` | castable spell / special actions (monster AI roll space); within it `0x0D`, `0x0E`, `0x0F` are the monster's **attack moves** (each a distinct move per monster, gameplay-verified across the archive) |
| `0x20`, `0x21`, `0x22` | attack pre-approach / close-in / knockout taunt - `0x22` plays when the monster's attack downs its target while a party member still stands, see [battle-action.md](../subsystems/battle-action.md) (monster files) |
| `0x23` | cast clip - the entry a magic pick plays, addressed by the monster's magic **slot**, not by the spell id ([below](#a-magic-picks-cast-clip)) |

At battle init the monster installer `FUN_80054CB0` scans the entry table and caches the **entry index** of each tag in `{2,3,4,5,0x0B}` into battle-actor bytes `+0x1EF..+0x1F3`. The party installer `FUN_80053CB8` hardcodes `[2,3,4,5,0xB]` because the player files store the family identity-ordered.

Two properties of the scan matter to a port:

- Last match wins: one forward loop without a `break` over the entry array (`0x80055338`..`0x80055408`), five independent tag compares per entry, every match stored unconditionally. Do not build it out of the first-match search `FUN_80050E2C`; the `0xFF` sentinel belongs only to that search.
- A missing reaction is stored as zero. Nothing pre-initialises `+0x1EF..+0x1F3` (the actor block arrives zeroed), and the knockdown fallback at `0x80055428` tests `+0x1F1` against zero before copying `+0x1EF` over it. A monster with no knockdown entry reuses its light flinch. A knockdown entry at index `0` would be indistinguishable from absent, but entry `0` is the idle loop for every monster in the archive.

Consumers:

- the damage primitive `FUN_800402F4` stages the target's reaction from the
  map - a surviving target with no get-up entry queues `+0x1EF` (light
  flinch, with the exit-to-idle flag), any other hit queues `+0x1F1`
  (knockdown);
- the melee / arts kernel `FUN_801EC3E4` picks its own reaction per
  connecting hit rather than the primitive's: a flinch on the struck half -
  `+0x1EF` when the power byte's `(byte - 0x0C) % 10 < 5`, else `+0x1F0`,
  each falling back to the other when absent (`0x801EDE18..0x801EDEBC`) -
  escalated to the knockdown `+0x1F1` only on a hit that reaches the kill
  compare and either kills, or leaves a get-up-carrying survivor whose combo
  total exceeds a quarter of its max HP or whose HP it drops under a quarter
  (`0x801EE1C0..0x801EE3B4`). So most swings flinch, and a combo's closing
  hit is what knocks down. Two exceptions keep the flinch: a kill with a Seru
  staged in `ctx[+0x269]` skips the knockdown load (`0x801EE350`) unless the
  absorb that staged it found a get-up entry (`0x801EE2F4..0x801EE304`), and
  the War God Icon carry (apply mode `0xFF`) branches to `0x801EE3B8`, past
  every knockdown load;
- the anim commit `FUN_8004AD80` stages behind a committed knockdown
  (record tag 4) the get-up `+0x1F2` while the actor lives, or anim id 7 for a
  downed party member (whose own commit stages 8), and tests the queued id
  against `+0x1EF/+0x1F0/+0x1F3` to seed the sound-cue cursor `+0x1F6`
  ([below](#sound-cue-track-entry-0x540x73));
- the battle-action SM (`FUN_801E295C`) resolves monster attack anims by
  **first-byte search** over the entry table (`FUN_80050E2C` with tags
  `0x20`/`1`/`0x21`/`0x22`), staging the returned *index*.

<a id="a-magic-picks-cast-clip"></a>

### Spell clips

The monster AI picker `FUN_801E9FD4` does not look a cast's clip up by the
spell id. Its generic magic pick counts the record's live magic slots
(`+0x21..+0x23` at `>= 2`, `0x801EA3E0..0x801EA408`), rolls
`k = rand() % count`, then walks the entry table from index 2 counting the
entries tagged `0x23` (`0x801EA4C8..0x801EA4D0`). The `k`-th such entry is the
clip, stored at `+0x1E0` behind the spell id (`sb s2,0x1e0(s4)` at
`0x801EA540`), and the spell is magic slot `count - 1 - k`, so the pairing is in reverse order. The action SM's `0x29` arm stages that byte into `+0x1DA` and runs
the `0x2A` / `0x2B` animation chain on it. Gimard's lone Tail Fire `0x27`
therefore plays entry 8, his only tag-`0x23` entry (the
`battle_gimard_tail_fire_a` capture reads `+0x1E0 = 8`); no entry carries tag
`0x27`. Engine: `World::monster_cast_clip`.

A match does not end the walk. The stores and the target-class arm after
them fall through to the loop bottom (`0x801EA948`), which steps on to the
next entry; only the empty-slot or MP-short arm (`0x801EA8B4`, which sets
`s2 = 0xFFFE`) leaves the loop. With `k` spent, every later tag-`0x23` entry
matches again and overwrites `+0x1E0` / `+0x1E7`, so the clip is the last
tag-`0x23` entry from the `k`-th on. The Tower Guardian (slots `0x57`,
`0x34`; tag-`0x23` entries `0x0A`, `0x0B`) stages entry `0x0B` for both
spells: `battle_tower_guardian_windhash_mid_cast` holds `34 0B 0E FF` and
`battle_tower_guardian_v_windhash_mid_cast` `57 0B 07 FF`. A re-match also
re-runs the MP test and the target-class arm: the single-target arm draws its
target again, and the heal (class `0x00`) and `0x20` arms loop on `s1`, so the
slot the next match reads (`+0x21 + s1 - 1`) is no longer the `k`-th one. The
port walks it as the picker does (`legaia_engine_battle::monster_ai::generic_core`)
and stages the clip the last match stored.

<a id="which-byte-a-cast-actually-plays"></a>

### Cast clip byte

The picker writes the clip twice - `+0x1E7` one instruction ahead of
`+0x1E0` (`sb s2,0x1e7(s4)` at `0x801EA53C`) - and the action seed then
routes the cast into one of three bands, each of which takes the caster's
clip from a different place:

| Route | Taken when | Caster clip |
|---|---|---|
| `0x28` -> `0x29` | the spell record's class byte is `>= 0x14` (or the id `>= 0x65`) and not `0x63` | `+0x1E0`, staged by the `0x29` arm |
| `0x3C` Spirit band | class `< 0x14` and id `< 0x65` - the heals and buffs (`0x801E2EEC..0x801E2EFC`) | `+0x1E7` (`lbu v0,0x1e7(s3); sb v0,0x1da(s3)` at `0x801E3B4C..0x801E3B54`), held until it commits and runs back to idle |
| `0x28` -> `0x6E` capture band | class `0x63` | neither: the slot-B cast module stages literals of its own |

The capture route is where most monster specials go, and its clips are code, not data:

- Each module body loads the caster from `actor_table[ctx[+0x13]]` and writes `sb <clip>,0x1DA(<caster>)` with a literal, then closes with `sb zero,0x1DA`.
- Usually that is one wind-up or cast entry at arm `0`. Sometimes it is two in sequence (PROT 0937 Hyper Lightning stages `0x0D` then `0x0C`), occasionally chosen on a monster id (PROT 0940's `0x3C` stages `9` for monster `0xA9` and `8` for anyone else).
- The literal is an entry index into the caster's own record, so a module works only with the monsters it was written for.
- Several bodies stage nothing on the caster; their only `+0x1DA` writes are the victim's reaction, so the caster holds its idle through those casts in retail too.
- Melee bodies walk the caster into reach first: arm `0` turns the caster onto its victim, stages the walk entry `1` (its root motion carries the body) and holds on the range poll `FUN_8004E2F0` until it reads zero. It does not walk back afterwards.

Engine side: the per-body table with the stage sites is `legaia_engine_cast::cast_module_ticks::CAPTURE_CASTER_STAGES` and `CAPTURE_BODIES_WITHOUT_CASTER_STAGE`; `CAPTURE_APPROACH_BODIES` lists the ported walking bodies beyond the table's `approach` rows. The engine replays the listed stages, each to its clip's natural end, at the head of battle phase `0x70` (`World::capture_stager_tick`), except where a row places its stores in their arms (`CasterStageRow::arms`): those clips go in on the tick the arm passes, with the module's arms running on, as retail stages them.

The disc-gated sweep `crates/engine-core/tests/monster_special_anim_sweep_disc.rs` casts every monster's every magic-slot spell plus the scripted per-monster AI's casts, and asserts the caster plays a moving special clip unless its body is one of the non-staging ones. It arms its seeded cast and the record's clips before the fight, so the monster's first pick is the cast and no world-stream draw (a strike, another spell, the flee checkpoint `FUN_801EC0DC`) sits in front of it.

<a id="anim-selection-actor-0x1d90x1da--entry"></a>

## Animation selection (`actor +0x1D9/+0x1DA`)

The per-actor anim state is a pair of bytes: `+0x1DA` = queued anim id, `+0x1D9` = current. The id is the entry index. The commit function `FUN_8004AD80` installs the entry and then snaps `+0x1D9 = +0x1DA`:

| Actor | Install | Table |
|---|---|---|
| Monster | `node+0x4C = *(record_ptr + 0x4C + id*4)` | record pointers at `0x801C9348 + (slot-3)*4` |
| Party | `node+0x4C = *(table + id*4)` | per-character record[0] tables at `0x801C9360 + slot*4` |

There is no remap table and no special case for id 6: retail's idle id is 0. The battle SM's `FUN_801D5854(actor, 6..9)` "pose" calls are a separate camera / presentation program space that never touches the anim fields.

Party ids `>= 0x10` trigger the dynamic-slot path instead. Basic swings staged as direction bytes `0x0C..0x0F` are still table-direct; art starters `0x19`/`0x1A` and art constants `0x1B+` are not. The party's entries use the same head layout with the packed stream at entry `+0xAC` instead of `+0x8C`, and `parts` = the character's skeleton bone count. See [`battle-data-pack.md` § Battle animations](battle-data-pack.md#battle-animations-record0).

<a id="a-monster-clip-names-its-move"></a>

### Clip names

The anim commit `FUN_8004AD80` gives a monster seat a move-name label off the clip entries
themselves (`sltiu v0,s3,0x3` at `0x8004AEBC` skips the block for a party seat). It reads the
seat's entry table `0x801C9348 + (seat - 3) * 4`, then entry `+0x4C + clip * 4`:

- the outgoing clip `+0x1D9`: a non-zero `+0x77` destroys widget `0x21`, the label
  (`jal 0x800319A8` with `a0 = 0x21`, `0x8004AED8..0x8004AF04`);
- the incoming clip `+0x1DA`: a non-zero `+0x77` is a [spell-table](spell-table.md) id. The
  commit measures that record's `+8` name (`FUN_80035F04`), writes `0xA0 - width / 2` into
  the four X fields of placement records 76 / 77, stores the string in both and opens the
  label with `FUN_801D8DE8(0x4C, 0)` (`0x8004AF08..0x8004AF88`).

Every commit runs it, the hand-off to idle included, so the label is shown only during the clip that named it. A physical attack shows its move's name this way with no spell queued:
the films of `battle_vell_nighto_49_strike` and `battle_rugi_caruban_3_strike` hold
`Propeller`, `Flap` and `Bite` at the label's seat for their clips. Port:
`BattleState::monster_move_label`, set in `World::commit_staged_battle_anim_at_boundary` and
read by `legaia_engine_battle_hud::battle_move_name`. A still saved on the pass a swing
committed (`battle_map02_hell_s_trigger_strike`, cursor `0`) holds the label in its RAM and
not on its frame, which lags two passes; the retail comparison seats the label closed there
(`RetailBattle::move_label_unseen`, from the clip the history ring shows displayed).

<a id="a-special-attack-can-be-a-chain-of-entries"></a>

### Chained entries

An action id is one entry, but a move can use several. The per-spell cast
modules paged into the slot-B overlay window for a capture-class cast
([`spell-table.md` § Capture-class module index](spell-table.md#capture-class-module-index-prot-09350966);
module anatomy on [cast-module.md](../subsystems/cast-module.md))
drive the caster's clip themselves, writing `actor[+0x1DA]` directly, and a
boss signature attack is several archive entries staged in sequence (a wind-up, a carry and a strike). The archive does not mark the grouping, because the chain is in the module's code.

The staging sites are `sb ?,0x1DA(<caster>)` in the module image, at module VA
= the slot-B link base `0x801F69D8` + file offset. Sites that store
`<target>[+0x1F1]` (the knockdown index from the reaction map) are the
victim's clip, not the caster's, and the ~936-byte tail the modules share -
including a `sb zero,0x1DA(s0)` at `0x801F96F4` is a common epilogue and stages nothing for the move. For the three Delilas siblings:

| Module | Cast | Caster stages (entry indices, hex) | Closing entry |
|---|---|---|---|
| PROT 958 | Gi, `0x79` | `0x0A -> 0x0B -> 0x0C -> 0x0A -> 0x0B` | `0x0D` |
| PROT 959 | Che, `0x7A` | `0x0A -> 0x0B` | none |
| PROT 960 | Lu, `0x7B` | `0x0E -> 0x0C -> 0x0D` | `0x0F` |

Two staging idioms appear. A **literal** seeds or jumps the chain:
`li v0,0xA` at `0x801F6F88` (Gi), `li v1,0xA` at `0x801F6F40` (Che), and
Lu's whole chain as three of them - `li v0,0xE` at `0x801F7744`,
`li v1,0xC` at `0x801F7A6C`, `li v0,0xD` at `0x801F7AE0`. A **stepper**
advances it in place, `lbu +0x1DA; addiu +1; sb`: Gi's at `0x801F72C0` /
`0x801F7628` / `0x801F854C`, Che's single one at `0x801F768C` - and one
stepper **rewinds**: Gi's `addiu v0,v0,-2` at `0x801F839C` steps `0x0C`
back to `0x0A`, replaying the wind-up/smash pair before the close, so his
walk is not linear. The closing entries are literals too - `li v0,0xD` at
`0x801F89B0` and `li v0,0xF` at `0x801F8214`.

The walks are pinned two ways: the staging-site scan above, and per-frame
capture of natural duel casts (the choreography watcher
`autorun_delilas_enemy_cast_watch.lua` logs the `+0x1D9..+0x1DB`
transitions against the module phase byte) - the capture is what exposed
Gi's rewind. A staging literal can also carry a **paired confirmation
literal** elsewhere in the module (a phase gate on `lbu +0x1D9`), so both must be edited together; see
[cast-module.md](../subsystems/cast-module.md).

The archive agrees with the scan. Gi's `0x0A`/`0x0B`/`0x0C` are his three
consecutive tag-`0x23` entries (11 / 30 / 23 frames, rates 1 / 2 / 2) with
`0x0D` his tag-`0x22` close; Che's `0x0A`/`0x0B` are his only two
tag-`0x23` entries (50 / 50 frames) and his archive carries no tag-`0x22`
entry at all, which is why his module stages no closing index; Lu's `0x0E`
is her tag-`0x23` entry and `0x0C`/`0x0D` her two tag-`0x0C` entries
(16 / 19 / 39 frames, rates 1 / 2 / 2), with `0x0F` her tag-`0x22` close.

Two consequences for anyone reading a chain out of the archive. **The stages
are addressed by entry index, not by tag** - Gi's and Che's are all tagged
`0x23`, so no tag search separates a stage from a generic castable. And
stages do not share a rate byte, so a chain's real duration is
`sum(frames_i * 4 / rate_i)` vsyncs at the normal speed, not a frame sum.

## Event-frame list (entry `+0x10..+0x13`)

Four bytes ahead of the effect script are a **zero-terminated list of up to
four clip frame indices** - the action's own significant beats. The list is
strictly ascending and never holed: across every action entry of every archive
in PROT 867 no populated run is out of order and no zero is followed by a
non-zero, and only four entries carry a value at or past their own
`frame_count`. Frames, not sixteenths - these are compared against the anim
tick's integer frame, `cursor >> 4`.

The damage kernel `FUN_801EC3E4` reads the list directly, indexed by the
actor's per-clip hit index `+0x1F4`: called from the anim tick every frame a
battle clip plays (`0x800478A0`, `0x80047BF0`, with `cursor >> 4` in `a2`),
it fires one hit on the first frame with `frame + 1 >= entry[+0x10 + idx]`
(`0x801EC45C..0x801EC484`), resolves it with the power byte at the same index
of `+0x00..+0x03`, and bumps `+0x1F4` in its epilogue; every commit zeroes the
index (`0x8004B064`). A swing entry's single beat is therefore its hit, and an art entry's beats are the hits of its combo, timed by the clip ([battle-action-queue.md](../subsystems/battle-action-queue.md#3-damage-is-one-power-byte-per-animation-hit-event)).
The frame is the cursor before the natural-end test, so on the tick a clip
ends it is the frame count and a beat one past the count still lands. None of
the four entries with a beat at or past their count is in that reach: each
stands three or more keyframes past it (monster `0xA8` entry 5 at `255`,
`0xB5` entry 2 at `10` over 7 keyframes, `0xB6` entries 5 and 6 at `200`), and
a pass advances at most two keyframes, so those beats never take effect in retail.
The two `FUN_80050E00` consumers below are the other readers.

Both traced consumers are in the anim tick `FUN_80047430`, and both locate the
slot through the helper `FUN_80050E00(entry + 0x10)`
(`ghidra/scripts/funcs/80050e00.txt`), which walks `+0x11..+0x13`. The helper returns the byte that ended the walk: the walk keeps its 1-based
position in `v1`, but the caller consumes `v0` (`andi v0,v0,0xff` at
`0x8004791C` / `0x80047E30`), and `v0` is the byte that ended the walk - `0`
whenever any of `+0x11..+0x13` is zero - or, on the fall-through exit with
all three non-zero, the delay-slot `addu v0,v1,a0`, i.e. `entry + 0x13`
itself, whose low byte then indexes the list. The tick reads
`entry[+0x10 + v0 & 0xFF]`:

- `0x80047918` - the event-flag path. With `actor[+0x1DC]` bit 1 set and
  `entry[+0x76] == 0`, the queued clip commits mid-clip once
  `event_frame + 2 < frame` (the bit-1 arm of [Playback](#playback) below).
- `0x80047E28` - runs every tick and latches
  `actor[+0x1F7] = (frame < event_frame)`. That byte is the battle's
  **juggle window**: the damage kernel grows the juggle counter while the
  *defender's* byte is up ([battle-formulas.md](../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)),
  the commit `FUN_8004AD80` reads it (`0x8004AFD4`) to seed the sound-cue
  cursor `actor[+0x1F6]` at `1` on a juggled re-commit
  ([sound-cue track](#sound-cue-track-entry-0x540x73)), and it paces the
  arts-input band. Live-pinned by a write-watch: these two stores are the byte's only
  writers, and the flinch's beat over its rate is the window (Gobu Gobu
  `8` at rate `2` = 16 ticks at the normal speed scale `8`).

So for every list short of four entries - every reaction entry on the disc -
the consumed beat is the first byte, `entry[+0x10]`. It is not "the index
of the terminator": the routine's result lives in `v0`, which the decompiled C
renders as `void`. A four-slot list hands the tick an index taken from the entry's load
address instead; only attack-band entries carry one.

A list that uses all four slots depends on where the fight loads the entry; see [lists with four beats](#lists-with-four-beats).

The beats are hit frames only in attack entries. Over the archive, the idle, walk, knockdown,
get-up and approach/victory entries are almost all zero, while
every light-flinch (tags `2`/`3`) and every block (`0x0B`) entry carries
exactly one early frame, and the castable/attack band (`0x0C..0x15`) carries
one to four ascending ones. The field therefore marks the main moment of a clip. For an attack that is the contact; for a reaction it is the turning point of its own motion (Confidence: the layout, the ordering
invariant and the two consumers are **Confirmed**; "contact" for the offensive
band is **Inferred**).

The same field sits at the same offset on the player battle files' record[0]
entries, their equipment swing records and the art-bank records' embedded
entries ([`battle-data-pack.md`](battle-data-pack.md#battle-animations-record0)),
with the same shape - Vahn's flinch and block entries each carry a single
frame `3`, his idle / walk / knockdown / get-up entries none.

## Effect-script records (entry `+0x14..+0x53`)

Every per-action entry's head carries the action's **battle effect script**:
up to eight 8-byte records the battle anim-node tick walks once per frame to
place the action's visual effects. The walker is `FUN_801DEA50`, reached only
from the per-frame anim-node tick `FUN_80047430` (`jal` sites `0x800478B8` /
`0x80047C08`); its block argument is the committed anim record itself
(`node[+0x4C]`, shadowed from `actor[+0x234 + i*4]` by `FUN_80049348`), so the effect script is this region of the entry: record `cursor` sits
at `entry + 0x14 + cursor*8` (`0x801deca8`), cursor bound `8`.

```
+0x00  u8   frame_gate   // skip while anim frame+1 < gate; 0 ends the walk
+0x01  u8   effect       // & 0x7F == 0x7F terminates (installs move power);
                         // & 0x80 selects the direct spawn (FUN_801DFDF0),
                         // else 0x801F6324[effect] via FUN_80050ED4
+0x02  i16  off_x        // actor-local offsets, scaled by the render node's
+0x04  i16  off_y        //   mesh scale (+0x72) and rotated by the actor's
+0x06  i16  off_z        //   facing (+0x46); Y is SUBTRACTED
```

The rotation reads the sin/cos pair `_DAT_8007B81C` / `_DAT_8007B7F8` -
both point into one static SCUS sine table at `0x80070A2C` (5120 `i16`
entries of `trunc(sin(i*2pi/4096)*4096)`, installed by `FUN_80026BE0`; the
`+0x800`-byte second pointer is the quarter-revolution cosine view, and the
table's last 1024 entries repeat its first 1024 so that read never wraps).

The same region exists on the player battle files' record[0] entries, the
equipment swing records, and the art-bank records' embedded entries
([`battle-data-pack.md`](battle-data-pack.md#battle-animations-record0)) -
retail walk clips carry per-footfall dust records, hit reactions carry impact
flashes, and monster casts carry per-frame emitter trains. Terminator
(`0x7F`) records appear only on entries that install a move-power record
([`move-power.md`](move-power.md)).

Parser: the region rides `legaia_actor_formats::monster_archive::MonsterAnimation::effect_script`
(the entry head `+0x00..+0x54`); the walker port is
`legaia_engine_effects::action_effect_script::step_effect_script`.
`see ghidra/scripts/funcs/overlay_battle_action_801dea50.txt`.

## Sound-cue track (entry `+0x54..+0x73`)

Eight `[u16 frame][u16 cue]` pairs, walked in order and truncated at the
first zero cue. Every battle sound synchronised to a clip comes from here or from the effect script: footsteps on the walk clips,
swing whooshes, and the per-punch impact volleys of the Delilas cast
flurries (monster 164's flurry entries fire a `0x4A` + `0x172` pair at
each punch frame).

The per-frame player is `FUN_800508DC(slot, entry, frame)`: it resumes
at the actor's cue cursor (`actor +0x1F6`), fires every pair whose
`frame` the clip cursor has reached, and hands each cue to the ring
producer `FUN_8004FE5C` - with **per-arm id treatment**: a monster
actor's cue passes verbatim, a party actor's cue `>= 0xC8` (outside the
special-cased `0xD7/0xE7/0xF7/0xFA` swing set) takes `+0x38` first, and
the producer then maps per band (`id-1` / raw / `+0x19C` / `+0x281`
element-tinted; the full band table is on the
[`8004FE5C` row](../reference/functions/battle.md)). A party id
`>= 0x100` bypasses the ring for the XA-direct player (busy-guarded).
The ring itself is the scheduled-delay pair documented in
[`sfx-table.md`](sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another).

The walk runs ahead of the tick's mid-clip cut (`0x800478E4` before the commit call at
`0x80047A3C`), so a cue due on the cut's own pass still sounds: monster 165's clip `7` has a
third cue on frame `11`, and a chained swing cuts that clip at frame `12`.

The anim commit `FUN_8004AD80` seeds the cursor. Every commit stores `0`
(`0x8004AFD0`); a commit that re-stages the clip already playing
(`+0x1DA == +0x1D9`, `0x8004AFCC`) while the juggle byte `+0x1F7` is up
stores `1` instead (`0x8004B05C`) when the entry is the light flinch
`+0x1EF` / `+0x1F0`, or the block `+0x1F3` on a party seat or with a first
cue id `entry[+0x56] >= 0x64` (`0x8004B048..0x8004B050`). A juggled re-hit
therefore restarts its reaction without the track's first cue. Port:
`clip_ladder::recommit_cue_cursor`.

Capture-pinned (retail Lu Plasma Strike, FE5C-arg probe): each punch
volley is three fires - the VICTIM's reaction-clip track fires `0xAD`
(ring `0x249`) and `0xD` (ring `0xC`), the CASTER's flurry track fires
`0x172` (ring `0x30E`, a runtime-bank voice line of the battle's own
VAB). Reader: `legaia_actor_formats::monster_archive::animation_cue_tracks`
(index-aligned with `animations`).

## Packed stream (entry `+0x8c`)

```
u8  part_count    // animated objects per frame == TMD object count
u8  frame_count
frames[frame_count]:
  parts[part_count]:
    u8 b[9]       // six packed 12-bit fields (see below)
```

Each part record is 9 bytes encoding six 12-bit fields. Low bytes sit at
`[0,1,3,4,6,7]`; the high nibbles are packed into `[2,5,8]`:

```
v0 = b0 | (b2 & 0x0f) << 8     tx  (translation X)
v1 = b1 | (b2 & 0xf0) << 4     ty
v2 = b3 | (b5 & 0x0f) << 8     tz
v3 = b4 | (b5 & 0xf0) << 4     rx  (rotation X)
v4 = b6 | (b8 & 0x0f) << 8     ry
v5 = b7 | (b8 & 0xf0) << 4     rz
```

- `tx, ty, tz` are **sign-extended** 12-bit (`-2048..2047`) translation in TMD
  model units.
- `rx, ry, rz` are unsigned 12-bit Euler angles (`0..4095`, where `4096` =
  a full turn); values near `4095` are small negative rotations.

One part maps to one [TMD](tmd.md) object (a rigid body part). Across the retail
roster the part count equals the TMD object count for >98% of actions (one model
carries an extra non-animated object).

A clip with fewer parts than the model leaves the extra objects where the last clip left them: the decoder `FUN_8004998C` writes the pose pool `ctx+0x6F4` only as far as the stream's count. Ozma's clips 2 and 3 are 15 parts over 21 objects, and in retail RAM entries 15..20 hold clip 1's final pose, folded onto the shoulders, through both clips. The engine keeps those parts the same way, from the pose before a looping clip's wrap (`World::tick_battle_animations`). Those poses are held but not drawn: the draw pass stops at the stream's part count ([the model table](../subsystems/battle-actor-rendering.md#model-table)), and a retail table of Ozma's arm 21 holds a fifth of arm 9's prims on the shell's CLUT `0x7980`.

The transform is **absolute model-space**, not a delta from a rest pose: each TMD
object is modelled at its own local origin (all parts overlap near `(0,0,0)`),
and the per-part `[tx, ty, tz]` places that object at its socket while
`[rx, ry, rz]` orients it about its local origin. The assembled vertex is
`world = Rz·Ry·Rx · v_local + t`. **Frame 0 is therefore the assembled rest
pose** - the translations of a humanoid's left/right limb objects are mirror-symmetric (e.g. Gobu Gobu's arm sockets at `tx ≈ +120` / `-115`), and assembling
frame 0 spreads the collapsed model into its full silhouette.

## Playback

The renderer (`FUN_80048a08`) keeps a 12.4 fixed-point phase in the per-actor
draw struct (`+0x68`): integer frame index = `phase >> 4`, sub-frame fraction =
`phase & 0xf`. The decoder (`FUN_8004998c`) interpolates between the cursor's
frame and the entry the next-entry rule picks: **linear** for translation,
shortest-path angle-wrap for rotation, with an Euler-flip retry when a
part's three angle steps run long (see
[the blend](#the-blend-short-arcs-a-per-part-step-sum-and-the-euler-flip-retry)).
The result is written to a pose buffer (6 shorts per object) and applied per
object via the GTE in the draw loop. The entry's
[clip morphs](#clip-morphs-fun_800495c8--fun_80049858) deform the mesh's
vertices around that draw.

The decoder also leaves one value on the actor. While it builds the pose it
sums every part's translation into scratch `+0x120/+0x122/+0x124` (halfword
adds in both the blending and the exact-frame loop), divides each by the part
count - the pose **centroid** - and writes the actor's body pair
`+0x3C/+0x3E/+0x40` as the live position `+0x34/+0x36/+0x38` plus that
centroid rotated by the facing `+0x46` and scaled by the render scale `+0x72`
(`0x8004A3DC..0x8004A5F8`). It is recomputed on every drawn frame, so the pair is the body's current position. The range check and the separation pass measure
actors by it ([battle-action.md](../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)).

<a id="the-blend-short-arcs-a-per-part-step-sum-and-the-euler-flip-retry"></a>

### Blending

A zero fraction skips the blend and decodes the cursor's frame alone
(`beq v0,zero,0x8004A284` at `0x80049A1C`), so whole-frame samples are the
plain decode. Otherwise one pass per part (`0x80049C18..0x8004A21C`):

- Translations are sign-extended 12-bit values lerped as
  `cur + (((next - cur) * frac) >> 4)` - an arithmetic shift, stored with
  `sh`. The Z delta carries one extra term before the multiply
  (`addu v1,v1,s7` at `0x80049D64`): the committed entry's `+0xE` halfword
  when the next entry is the queued clip's frame 0 and the actor's `+0x228`
  byte is clear (`0x80049BA8..0x80049BC8`), zero otherwise.
- Angles are unsigned 12-bit values. Two sequential guards bring the pair
  onto the short arc: if `next - cur > 0x800` add a turn to `cur`, then (on
  the bumped `cur`) if `cur - next > 0x800` add a turn to `next`, each a
  signed `slti 0x801`. The blend is
  `(cur + (((next - cur) * frac) >> 4)) & 0xFFF`. The field's angle helper
  `FUN_8001D088` runs the same two guards on `>= 0x800`, so the two decoders
  part at exactly half a turn: a `-0x800` step runs backward here and forward
  in the field ([`anm.md`](anm.md)).
- The step sum: each axis's `|next - cur|` after the unwrap goes into
  `gp+0xA10` (`_DAT_8007BD28`, the field blender's counter too). The
  part's Z-translation arm zeroes it (`sw zero,0xa10(gp)` at `0x80049D6C`)
  and X stores rather than adds, so the sum is **per part**. The unwrapped
  pairs are journaled at `0x801C9060` (`next` at `+0/+4/+8`, `cur` at
  `+2/+6/+A`), a scratch block the next part overwrites.
- The retry: `slti v0,s1,0xc01` at `0x80049FD8`: when the three steps
  total more than `0xC00`, the three angles are blended again against the
  next frame's equivalent Euler triple - `(x + 0x800, -(y + 0x800),
  z + 0x800)`, masked to 12 bits and built from the journaled unwrapped
  `next` (`0x80049FE4`, `0x8004A094..0x8004A0A4`, `0x8004A15C`) - with the
  journaled `cur` masked back to 12 bits as the other operand. The rewrite
  goes to the journal only; the keyframe stream is never written. There is no
  second gate. For a Z-Y-X composition the triple is the same orientation, so
  the retry takes the shorter path when three individually short arcs
  together turn a long way (a pose passing near gimbal lock).

The next-entry rule: the next entry is the cursor frame plus one, with
two exceptions tested in order:

1. On frame `+0x86 - 1` of the committed entry while the loop counter
   `actor+0x21B` is non-zero, the next entry is frame `+0x85` - the loop
   window's start (`0x80049A28..0x80049A78`).
2. On the stream's last frame, the next entry is frame 0 of the **queued**
   clip when the actor's HP (`+0x14C`) is non-zero and its queued id
   (`+0x1DA`) is below `0x10`: entry 0 when `+0x1DC` bit 2 (stage idle at the
   end) is set, else entry `+0x1DA`, looked up through the party table
   `0x801C9360` or the monster record table `0x801C9348` by seat (the part
   count is checked only on the monster's non-idle arm). A monster whose
   queued stream has a different part count blends the last frame toward
   itself but keeps the Z term (`0x80049B9C` falls into the `+0xE` arm with
   `a1 = t0`); every other case blends toward itself with no Z term
   (`0x80049A7C..0x80049BD0`).

The walk over the parts runs on the **playing** stream's count (`lbu v1,0x0(s4)` at `0x80049BE8`),
so a party clip that ends into a shorter stream reads on into that stream's second frame. Noa's
claw swings do: a swing with surplus channels leans them toward the idle's second keyframe,
parts `0` and up, and the body pair, the centroid of every channel, moves a few units with them.
Port: `queued_first_frame` in `world/actors/battle_fx.rs`.

A knockdown reads its get-up there. The commit ladder's tag-`4` row stores `+0x1DA` (the get-up
`+0x1F2`, or a dead member's `7`) and clears `+0x1DC` on the commit that installs the knockdown
(`sb zero,0x1dc`), so a bit 2 raised before the hit does not survive into the knockdown's last
frame: the body pair of Noa's knockdown under Water Column holds `(1508, 656)` through the last
half keyframe and the get-up's first, where a blend toward the idle stance reads `(1317, 556)`
(`vozz_gizam_water_column`). Port: `World::battle_tween_target`.

Census over the monster archive (PROT 867, every decodable action clip,
every in-clip frame pair, every non-zero fraction, every part): 103650 of
9448740 blended part samples take the retry, in 832 of 1811 clips, and the
retry changes every one of them; the 653436 whole-frame part samples are the
plain decode. Disc-gated test
`parity/tests/battle_anim_real.rs::monster_archive_pose_blend_retry_census`.

#### Cursor advance and commit

The per-frame cursor advance lives in the anim-node tick `FUN_80047430`:

```text
phase += (frame_dt * actor[+0x21D] * entry[+0x78]) >> 1
```

- `actor[+0x21D]` is the actor's speed scale: `8` in normal play (a live watch reads `8` on every actor of a plain Gobu Gobu fight), dropped to `4` / `2` on everyone by an Art's slow-motion arms.
- `entry[+0x78]` is the **playback rate**, `1` or `2` across the retail corpus: `rate/4` keyframes per 60 Hz tick at scale `8`, so a clip lasts `frames * 4 / rate` vsyncs.
- An actor under Slow (`+0x16E & 0x1000`) plays its idle at half speed: with `+0x1D9 == 0` the product is shifted by two bits (`0x800476D8..0x8004772C`). Every other clip takes the formula above.
- When the cursor passes the stream's frame count, or the `+0x1DC` event flags fire mid-clip, the tick calls the commit `FUN_8004AD80`. The natural end is `(+0x68 << 16 >> 20) < stream[1]` on the cursor the pass's advance stored (`0x80047764`, then `0x80047A48..0x80047A60`, `stream` = `entry[+0x88]`): byte `1` of the packed stream, which is the frame count. The [differential](../tooling/retail-kernel-differential.md) pins it at advances `2`, `3`, `4`, `8` and `16` over counts to `40`. A clip that ends a pass earlier was cut by a newly staged clip, as when Evil Seru Magic's arms 12..15 cut the party's get-ups ([PROT 0966](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). The commit swaps the entry, zeroes the cursor and converges `+0x1D9 = +0x1DA`.
- On the last frame the decoder cross-blends toward frame 0 of the queued entry's stream (looked up by `+0x1DA`), so transitions are interpolated.

<a id="head-bytes-the-tick-and-the-commit-read"></a>

#### Header bytes read at run time

Loop window (`+0x84..+0x86`): `+0x84` seeds a loop-hold counter (`actor +0x176`) and `+0x85` / `+0x86` bound the window; the player defeat entries hold a 2-frame loop. The window test runs before the natural-end test, so a windowed clip holds or repeats inside its window and does not reach the re-commit. The Delilas cast clips lean on this through their long module stage dwells. Reader: `legaia_actor_formats::monster_archive::animation_loop_windows`.

The seed is a finite hold time, and a module can end a hold early by clearing the actor's `+0x176` / `+0x21B` pair. Module 0960 releases Lu's strike from its authored `[15, 15]` park this way (file `+0x1638`), letting the cursor run frames 15..22 so the damage tick's `>= 0x160` test fires a fixed 28 ticks after the release. 

Solo / freeze (`+0x87`): not a sound cue. A non-zero value is passed to `FUN_8004E13C`, the solo / freeze dispatcher: it writes battle ctx `+0x243` and raises the other actors' pause flag `+0x21C` (the "everyone freezes during a special" spotlight). Value 2 additionally re-rolls a coin into ctx `+0x6DA` when a party member is acting. The anim tick reads the byte again when it stamps the after-image history ring: a monster record with `+0x87 == 1` gets ring id `0x11` (otherwise `+0x77 + 0x10`), which lets the ghost walk `FUN_80049348` trail that clip - see [battle-actor-rendering.md](../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348). Parser field `MonsterAnimation::solo_flag`.

Status / impact selector (`+0x7A`). The same enum space as a move-power record's `+0x0A`. When the action lands, the melee / arts routine `FUN_801EC3E4` acts on it:

| `sel` | Effect on the struck actor |
|---|---|
| `1..=5` | Stamps `0x801F53D4[sel - 1]` into the `+0x04` tint word, with `+0x21F = sel` and `+0x0C = 0x1000` (`sltiu v0,v0,0x6` at `0x801EE3E0`) |
| `3` / `4` | Also rolls bit `1` / bit `2` into `+0x16E`, one in eight |
| `5` | Also rolls a rot-limb bit on a party target |
| `6` | Rolls bit `0x1000` into `+0x16E` one in four with no tint (`0x801EE690`): the Curse class |

Six archive entries carry `6` (two three-member families, all on attack tag `0x10`), which is why the `sltiu` guard is needed. See [battle.md](../subsystems/battle.md#how-the-tint-words-reach-the-pixel). Parser field `MonsterAnimation::impact_class`; the player-file art records carry the same byte (`ArtAnimRecord::impact_class`). Census: `crates/engine-battle/tests/battle_afterimage_gate_real.rs`.

#### The commit shape

The commit has three consequences:

- A "looping" clip (idle, the walk/Move cycle) loops by re-committing. At every natural end the commit re-installs the
  still-queued `+0x1DA` and zeroes the cursor, so the same entry repeats until `+0x1DA` changes.
- The event-flag byte `actor +0x1DC` steers the commit. Bit 0 = commit
  now; bit 1 = commit when the cursor passes the entry's event frame
  (list at entry `+0x10`, gated on `entry[+0x76] == 0`); bit 2 = **stage
  idle at the natural end** (the tick clobbers `+0x1DA` to `0` at
  `0x80047B44` before committing - the exit-to-idle that returns a hit
  reaction to the idle loop, set with bit 0 by the damage primitive
  `FUN_800402F4`); bit 3 = the root-motion latch (blocks the drive
  below). Its writers are the commit of a **tag-8** entry
  (`0x8004BF28..0x8004BF4C`) - the end of a downed party member's
  knockdown -> `7` -> `8` chain - and the monster-death arm
  (`0x8004B664..0x8004B674`); the knockdown's own commit clears the whole
  byte, so a knockdown is never latched and the bit does not belong to the
  tag-4 chain (see
  [battle.md](../subsystems/battle.md#the-commits-clip-tag-ladder)). The two commit sites clear different bits: the mid-clip event path clears bits 0-1
  only (`andi 0xFC`) while the natural-end path clears bits 0-2
  (`andi 0xF8`) - so a pending bit 2 survives an event-path commit onto
  the next clip, which causes the summon-then-melee stall at `0x19`
  ([battle-action-exit-gates.md](../subsystems/battle-action-exit-gates.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)).
- The tick, not the battle state machine, applies approach motion: while a clip plays
  (and `+0x1DC` bit 3 is clear), `0x80047D20..0x80047E18` advances the
  actor by `facing sin/cos × entry[+0xC] × frame_dt × actor[+0x21D] >>
  0xF` per tick while out of range, and entry `+0xE` contributes a
  phase-proportional displacement at clip end. This moves a monster toward its target during the `0x19` range poll.

<a id="clip-morphs-fun_800495c8--fun_80049858"></a>

### Clip morphs

An action entry's `+0x04` and `+0x08` are two **morph lanes**: per-vertex deltas the battle draw blends onto the monster's own mesh while the clip plays. On disc each is a 1-based index (`0` = none) into the offsets that follow the `+0x4C` entry array; `FUN_800542C8` turns it into a pointer (`0x80054750..0x800547D8`). Every resolved target on the disc is one, 313 lanes in all. A party entry's two lanes are `0` on disc and linked at load out of the equipment sections ([player battle files](battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)); the draw treats them the same.

```text
+0x00  u8      unread
+0x01  u8      k1   ramp-up start frame
+0x02  u8      k2   full-weight frame
+0x03  u8      k3   hold end frame
+0x04  u8      k4   ramp-down end frame
+0x05  u8[3]   unread
+0x08  u32     record_count
+0x0C  record[record_count]:
         u32 object         TMD object index
         u32 first_vertex
         u32 count
         count x 8-byte (x, y, z, pad) i16 deltas
```

From `+0x08` on it is a scene VDF sub-entry (see [`field-ambient-fx.md`](../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain)) behind an eight-byte envelope head.

The per-actor draw `FUN_80048A08` calls `FUN_800495C8` before it draws (`jal` at `0x80048A7C`) and `FUN_80049858` after (`0x800492C0`):

- Weight: with `f = phase >> 4` (actor `+0x68`, frames in 12.4), the lane weight is a trapezoid (`0x80049634..0x80049704`): `((phase - k1*16) << 12) / ((k2 - k1)*16)` while `k1 <= f < k2`, `0x1000` while `k2 <= f <= k3`, `((k4*16 - phase) << 12) / ((k4 - k3)*16)` while `k3 < f <= k4`, else `0`.
- Blend: per lane (`+0x04`, then `+0x08`) and per record, `FUN_800495C8` finds the object through the mesh's `0x1C`-stride table (actor table `0x801C9370[+0x5A]` -> `+0x230`), saves the `count` authored vertices from `first_vertex` into the per-slot buffer at `gp[+0xA0C] + 0x1060` (`0x80049778..0x800497C4`), then blends the deltas into them in place through `FUN_8005B038` at the lane weight (`0x800497DC`).
- Restore: `FUN_80049858` copies the saved vertices back, lane `+0x08` first (`li t1,0x1` at `0x80049860`, counting down), so overlapping runs unwind to the rest pose and the next frame starts clean.

The morph moves the mesh's vertices, and the per-part matrices then place them. **Port.** `monster_archive::clip_morph_table` builds the per-monster table the indices address, and the scene host installs it on each monster actor with its action clips (`Actor::battle_clip_morphs`). The animation player keeps the playing entry's two indices; `World::battle_clip_morph_lanes` weighs them at the clip cursor (`clip_morph_weight`), and `World::battle_morphed_tmd` blends them into a clone of the monster's TMD (`apply_clip_morphs`), Both play hosts draw that clone: the native window builds its posed mesh from it, and the browser page poses `play_battle_actor_morph`'s positions in place of the rest upload. Pinned by `engine-core`'s `battle_clip_morph_disc`.

## Provenance

- `FUN_8004998c` - packed-stream decoder + frame interpolation (`ghidra/scripts/funcs/8004998c.txt`).
- `FUN_80048a08` - per-actor battle draw; reads the phase, drives the decoder, applies the pose per object (`ghidra/scripts/funcs/80048a08.txt`).
- `FUN_80048310` - a second decoder consumer: the weapon swept-trail builder (documented in [`battle.md`](../subsystems/battle.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)) calls `FUN_8004998c` per sweep step, then submits the swept quads through the GTE emitter `FUN_800485bc`. Ported: `render-kernels::battle_trail` + `render-kernels::battle_trail`, sweeping the engine's pose-history ring instead of re-decoding (`ghidra/scripts/funcs/80048310.txt`, `800485bc.txt`).
- `FUN_800495c8` / `FUN_8005b038` - the clip-morph lanes: envelope weight, vertex save, in-place delta blend (`ghidra/scripts/funcs/800495c8.txt`, `8005b038.txt`).
- `FUN_80049858` - the clip-morph restore: copies the saved vertices back, lane `+0x08` first (`ghidra/scripts/funcs/80049858.txt`).
- `FUN_80054cb0` - monster init; copies the action/effect pointer (record `+0x04`) into actor `+0x230` and builds the `+0x1EF..+0x1F3` tag map (`ghidra/scripts/funcs/80054cb0.txt`).
- `FUN_80047430` - per-frame anim-node tick: cursor advance, end-of-clip detect, commit dispatch (`ghidra/scripts/funcs/80047430.txt`). Its own caller is not in the dump corpus (open).
- `FUN_8004AD80` - anim commit/transition: id → entry install, `+0x1D9` convergence, reaction chaining, dynamic party art slots (`ghidra/scripts/funcs/8004ad80.txt`).
- `FUN_800402F4` - damage primitive; stages the target's hit reaction from the `+0x1EF` map (`ghidra/scripts/funcs/800402f4.txt`).
- `FUN_80050E2C` - **first-match** tag search over the entry-pointer array. Signature `(table, tag, count) -> idx_or_0xFF`; both `count` and the result are byte-truncated, so a table longer than 255 entries is unrepresentable and index `0xFF` is indistinguishable from the "not found" sentinel. Ported as `legaia_actor_formats::monster_archive::find_action_by_tag` (sentinel surfaced as `None`).

`ghidra/scripts/funcs/80050e2c.txt` disassembles the whole 72-byte body of `FUN_80050E2C`, including the returning `addiu v0,zero,0xff` at `0x80050e68`.

Both the search port and the reaction-map port take their tags from `action_tags`, which walks every entry in the `+0x4C` array. `animations` skips entries whose keyframe stream is empty or malformed, and since the engine addresses animations by raw entry index (`+0x1DA`), pairing an index against the filtered list mis-maps it.

Two properties of the map are **not observable on the retail disc**, so synthetic tests in `legaia_actor_formats::monster_archive::animation` cover them: no shipped monster duplicates a reaction tag (so last-wins and first-wins agree everywhere on disc), and every monster carrying a light-flinch entry also carries a real tag-4 knockdown (so the fallback never fires). The disc-gated `monster_reaction_maps_match_an_independent_last_wins_transcription` checks the port against a separate transcription of the loop over all 120 archives and reports the count of duplicate tags.

## Engine playback

The engine plays this stream for battle actors.

- Decode and blend: at battle entry the shell decodes each monster's clips into a `legaia_engine_battle::battle_anim::MonsterAnimPlayer`, an 8.8 fixed-point loop cursor. Its `tick()` blends the keyframes on the cursor's 1/16 nibble through `legaia_engine_battle_vm::battle_pose_blend::blend_part_pose` (the blend arm above, retry included, with the loop-window arm of the next-entry rule) into a `legaia_anm::PoseFrame`: one `(translation, rotation)` per object, the same shape the field ANM player produces.
- Deform: `World::tick_battle_animations` advances every battle actor's player each frame. The renderer deforms the mesh with the rigid `legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot` builder (`R·v + T`, `Rz·Ry·Rx` about each object's local origin), the same composition as the glTF export below and the site animator.
- Rate: the per-tick phase advance is retail-pinned through the entry's rate byte (`battle_anim::step_for_rate`, the `>> 2` form of the `FUN_80047430` formula at `frame_dt = 1`, `+0x21D = 8`; `tick_rated` doubles it for every clip but a Slowed actor's idle).
- Reactions: `World::queue_battle_reaction` mirrors the `FUN_800402F4` staging and `tick_battle_animations` the knockdown → get-up chain.
- Cross-blend: the decoder's blend into the queued clip is ported with its `+0xE` Z term. `World::battle_tween_target` resolves the entry the engine will install at the natural end (the reaction channel's staged entry, a byte staged behind a swing, the swing itself on a re-commit, else the idle), applies retail's HP / `< 0x10` gate, and hands its frame 0 to the player. The one-shot runs to the frame count (retail's natural end) and does not stop on its last keyframe. The crossing tick draws the queued frame 0 and moves the actor by the entry's `+0xE` ([below](#the-end-of-clip-step-0x0e)). The decoder runs in the draw and reads the queued byte `+0x1DA` live, so a hit staged after the body's own tick still turns that pass's blend toward the reaction (`World::lean_into_staged_reaction`).
- Entry head: the player carries what the tick and the damage kernel read off the committed entry: the `+0x84..+0x86` loop window (`apply_loop_window`, run before the natural-end test), the signed `+0x0C` root speed (`root_speed`, driven by `World::tick_battle_locomotion`) and the `+0x00..+0x03` / `+0x10..+0x13` / `+0x76` hit-event side (`hit_source`, read by `World::tick_battle_hit_events`).
- Positional install: the hosts install a monster's clips by `+0x4C` index with holes kept (`monster_archive::animations_by_entry`). A monster's staged anim id is that index, so the compacted `animations` list would mis-address every entry after the first undecodable one.

The disc-gated `battle_anim_real` test drives the whole decode → player → deform path on a real monster and asserts the posed mesh moves frame to frame.

### The end-of-clip step (`+0x0E`)

The entry's signed `+0x0E` halfword is the distance the clip leaves the body
from where it began, along the actor's facing. It has two readers:

- The **decoder** adds it to the Z delta of the last frame's blend into the
  queued frame 0 (above), so the body travels the step in model space over the
  final interval.
- The **anim tick**, at the natural end, moves the live pair by it -
  `+0x34 += sin(facing) * step >> 12`, `+0x38 += cos(facing) * step >> 12` -
  unless the `+0x1DC` bit-3 root latch is up, the actor's HP is `0` with no
  Seru staged in `ctx[+0x269]`, or the `+0x228` byte is set
  (`0x80047A68..0x80047B2C`). The event-path commit, which cuts a clip short,
  moves it by the step pro-rated as `trig * step * frame / frames >> 12`
  (`0x80047950..0x80047A28`), with no HP test.

The natural end's step also comes after the walks of the clip that ends. The cue group and
effect records of its last frame spawn where the body stood through the clip: a flinch's landing
puff stands ahead of the step, not behind it (`World::step_natural_end`).

A lunge therefore ends one step forward without a visible jump: the interpolation carries the
body to `frame0 + step`, and the commit puts the actor there and the pose back
at `frame0`. The `+0x228` byte has three readers and no store in the dump
corpus; the port takes it as clear. Every monster's idle entry carries `0`
and the action entries carry steps up to several hundred units
(`battle_anim_real.rs::monster_archive_end_step_census`). Kernels:
`legaia_engine_battle_vm::battle_action::motion::{end_root_step, event_cut_root_step}`.

## Export

`legaia_actor_formats::monster_gltf::export_glb(entry, id)` packs a monster's mesh, its baked texture, and every action animation into one binary glTF (`.glb`). CLI: `asset monster-archive --id N --glb <out>`; the site's enemy table exposes the same export as a download button.

- Nodes: the rigid-per-object model maps directly onto glTF node animation: each TMD object becomes a node, and the keyframe stream drives its `translation` / `rotation` channels (the `Rz·Ry·Rx` order recomposed as a quaternion).
- Axes: a root node rotates the rig 180° about X to convert the PSX `+Y`-down space to glTF's `+Y`-up.
- Palettes: the per-prim CLUTs (`cba & 0x3F`) that one glTF material cannot index are baked into a vertical palette atlas, with each vertex's `V` remapped into its palette band.
- Shading: a `COLOR_0` attribute carries the prim's packet word as the `texel * colour / 128` blend factor, over a material marked `KHR_materials_unlit`. Retail applies no light source, so the export uses an unlit material; see [the renderer page](../subsystems/renderer/lighting.md#the-same-shading-in-an-exported-glb).

## Case notes

### Lists with four beats

The four-slot read: every action entry sits on a word boundary of a
word-aligned block, so the low byte of `entry + 0x13` is one of the 64
values `0x13 + 4k`, and the tick reads `entry[0x23 + 4k]` as RAM holds it:
the high byte of a head word or, from `k = 0x1B`, a byte of the animation
stream. RAM differs from the decoded block at the words the loader
relocates, and one of them is in reach: the loader rewrites every entry's
`+0x88` to the absolute address of its own `+0x8C` stream (`addiu
v0,v1,0x8c; sw v0,0x88(v1)` at `0x8005473C..0x80054740`), so `k = 0x1A`
reads that address's high byte, `0x80`.

`k` depends on the fight and can be computed from disc data. The battle heap starts
empty for every fight and allocates in a fixed order
([battle.md](../subsystems/battle.md#the-battle-heap-budget)), so a monster
block's address follows from three inputs:

| Input | Rule | Instructions |
|---|---|---|
| Load order | The loader `FUN_800542C8` walks monster ids **upward** and, for each id, the four seats `0x8007BD0C[s3]`; the first seat naming the id loads it, a later one copies the pointer. Blocks load in ascending id order, not seat order. | outer loop `s5` `0x800543EC..0x800549F0`; seat match `0x80054414..0x8005442C`; pointer copy `0x80054454..0x800544F0` |
| Block cost | `block[+0x08]` bytes, carved from the **top** of the free node, so each block ends one 12-byte node header below the last. | `lw s0,8(s1)` `0x80054668`; `jal 0x80017888` `0x8005468C` |
| First top | The first block ends at `0x800B9A50` with one party member seated and `0xA8` (a render node and its header) lower per further seated member: `0x800B9900` with three. | measured |

This is measured: 145 seat placements across 86 retail battle save
states (one, two and three members seated) and the 22 four-slot reads in
them match the law byte for byte. The two-member state is Noa beside Terra:
the AI companion (`0x8007BD10` value `4`) counts as seated, and the
first block ends at `0x800B99A8`. The count is of members in the battle: a Muscle Dome leg has its one fighter with three members
in the party (`0x80084594`), and its block ends at `0x800B9A50`. Most reads are non-zero: Demon Fly's tag-`0x0C` entry
reads `209` in a three-member fight (its clip runs 80 frames, so the window
holds for the whole clip and the event-path commit never cuts it), Swordie's
`227`, id 24's `215`, id 1's `16` beside Gobu Gobu with Vahn alone, and
id 101's entry 6 reads `0` beside id 45 but `0x80` beside id 134. Nivora's
id 164 entry `0x0C` at `0x800B5D2C` and the Terra fight's id 22 entry 5 at
`0x800B7740` read `0`.

The disc carries 34 four-slot entries, one per monster id, all attack-band
(Gaza's Astral Slash entry `0x0A`, id 165, among them);
11 lack the `+0x76` lock, so for those the beat also decides how early a
staged byte cuts the clip. No third consumer exists: a word-wise `jal` scan
over `SCUS_942.54` and every image in `extracted/overlays/` finds no third
call site for `FUN_80050E00`.

Port: `legaia_actor_formats::monster_archive::monster_block_bases` places the
blocks and `four_slot_beats` reads each entry through the relocation; the
scene host resolves them when it installs a monster's clips
(`install_battle_monster_action_clips`), and both consumers take the resolved
beat (`battle_action::event_commit_gate_frame`). An entry with no resolved
placement falls back to `battle_action::FOUR_SLOT_GATE_FRAME` (`0`). Reader
`legaia_actor_formats::monster_archive::juggle_windows` (`gate_frame()` is
the plain beat, `None` for the four-slot case). Disc test
`actor-formats/tests/monster_heap_placement_real.rs` pins the measured
placements and reads.

## See also

- [Legaia TMD](tmd.md) - the mesh whose objects these keyframes place.
- [ANM animation](anm.md) - the player/field-actor animation container.
- [Player battle files](battle-data-pack.md) - the sibling `battle_data` block (party-character containers, a distinct format from this archive).
- [`subsystems/battle.md`](../subsystems/battle.md) - the battle scene that drives the playback.
