# Patcher module reference

This page describes the library modules of `legaia-patcher`, for a developer changing one or
calling it: which disc data each module reads, which functions plan and apply the edit, what it
guarantees, and which test covers it. The [patcher README](../../crates/patcher/README.md) says
which crate each module belongs to.

What each option does for the player is on the [randomizer pages](randomizer.md), and every option
is listed on the [CLI page](randomizer/cli.md). The write path, the memory regions used for
injected code and the design of each hook are on
[`randomizer-internals.md`](randomizer-internals.md).

Most feature modules have the same shape. A `locate` or `parse` function finds the data, a
`plan_*` function chooses the new values from the seed without touching the disc, and an entry in
[`apply`](#orchestration-apply) writes them and returns a report. `Shuffle` permutes the existing
values, so the set of values on the disc stays the same; `Random` draws each value from a pool.

## Foundations

Every feature uses these modules.

### `rng`

The `SplitMix64` random number generator, in
[`legaia-randomizer`](../../crates/randomizer/README.md). The same crate holds the drop planner
(`drops`) and the monster and encounter safety lists (`monsters`, `encounters`) that the engine's
[run rules](../subsystems/run-rules.md) share. The generator is the project's own, so a published
seed always reproduces a run; a test pins the first output for seed 0.

### `items`

The pool of valid item ids, from the SCUS item-name table (`legaia_game_tables::item_names`), so a
randomized drop is always an item that has a name and a handler.

- `valid_item_pool` - the pool builder.
- `default_static_chest_items` - the items that the chest randomizer leaves in place: named items
  with price 0 (`item_price::quest_item_ids`), minus the chest-found equipment. See [keep-static
  items](randomizer/loot-economy.md#keep-static-items).
- `DEFAULT_STATIC_CHEST_ITEMS` - a curated subset, used only when the item table cannot be read.

### `monster`

Re-packs a monster slot in the `battle_data` archive (PROT 867).

- `repack_slot` decompresses the `0x14000`-byte slot, passes the decoded record to a mutator
  function, recompresses with `psx_lzs::compress`, and pads with zeros to the original slot size,
  so no offset moves.
- `set_drop` sets the drop id and chance.
- `legaia-patcher monster-block --dump/--write` runs the same steps for hand edits.

### `disc`

`DiscPatcher` holds a mutable disc image, locates PROT.DAT and reads its TOC, and applies
same-size edits through the Mode 2/2352 sector write-back in `psx_iso::write`.

- `patch_monster_slot` / `monster_slot` are the `battle_data` helpers.
- `patch_prot_entry` is the generic form.
- `patch_named_file` handles non-PROT files (like `SCUS_942.54`).

## Drops

`drops` module, in `legaia-randomizer`. `plan_drops` reassigns the items of the monsters that
currently drop something. `Shuffle` redistributes the existing drops and `Random` draws from the
item pool. The result depends only on `(current drops, pool, seed, mode)`.

## Bonus equipment drop

`bonus_drop` and `equipment` modules. A hook in the battle-end reward routine that grants one
extra random piece of equipment on a low chance per battle. The hook site, the routine and its
placement are under [internals](randomizer-internals.md#equipment-drops).

- `equipment::equipment_pool` / `equipment_ids` decide which item ids are equipment, by matching
  the public weapon, armor and accessory names (`legaia_gamedata`) against the disc's own
  item-name table. The consumable *Honey*, whose id falls in the range, is excluded by name.
- `bonus_drop::BonusDropInjection::plan` / `assemble_routine` build the edit. The reward routine
  `FUN_8004E568` tallies a battle once (gated on `actor+0x6ce == 0`). After the normal drop grant
  `FUN_800421d4(item, 1)` at `0x8004f608`, the two instructions at `0x8004f610` (`lui v0,0x8008` /
  `lw v0,-0x4540(v0)`) become `j <routine>` + `nop`.
- The routine rolls `rand() % 100 < chance` with the battle generator `FUN_80056798` (default
  `DEFAULT_CHANCE_PCT` = 5), then `rand() % table_len` into an embedded table of equipment ids,
  calls `FUN_800421d4(id, 1)` (an unguarded add, like the minigame reward `FUN_801D0F60`), replays
  the two displaced instructions and jumps back.
- The routine and its table are in the 1024-byte preserved rodata gap at `0x8007AB38` that [name
  injection](#name-injection) also uses, at an offset clear of the Seru-Bell string. The planner
  refuses an image whose words at the hook site differ from the known US build, or whose routine
  region is not all zero.

The victory screen shows no message for the extra item. `apply::inject_equipment_bonus_drop`
writes both edits.

## Encounters

`encounter` module. The rules (which formations are random, the pool scopes, the protected ids)
are on the [encounters page](randomizer/encounters.md).

- `SceneEncounters::locate` finds a scene bundle's MAN inside a PROT entry and decompresses it. It
  marks a formation random if a region with `rate_increment > 0` reaches it through its
  `[base, +count)` range (`random_formation_mask` / `is_random_formation`).
  `PROTECTED_FORMATION_IDS` forces a formation that holds one of its ids to scripted.
- `randomize` rewrites the ids of the random formations from the scene's own pool.
  `randomize_with_extra` adds the [unused enemies](#unused-content) to the `Random` pool.
- `apply::randomize_encounters_scoped` widens the pool with `EncounterScope` (`Scene`, `Kingdom`
  or `World`). The kingdoms come from a table keyed by CDNAME label in the `kingdom` module.
  `Shuffle` keeps the multiset of the whole scope even when a scene cannot be re-packed.
- `repack` recompresses and reports whether the result fits the original footprint.

### Solo strong fights

`randomize_encounters_full` adds the solo-strong pass (`SoloStrongConfig`), which reduces a random
formation with an over-strong monster to that one enemy
([rule](randomizer/encounters.md#solo-strong-fights)). `monster_stats::combat_power` scores each
monster into a `MonsterPowerTable`, `SceneEncounters::baseline_power` takes each scene's native
average before randomizing, and `SceneEncounters::enforce_solo_strong` applies `threshold_pct`.
The pass runs on both MAN carriers after the ids are assigned, and with `solo == None` the output
is byte-identical to a run without it.

## Run-away EXP

`flee_exp` module. A hook that gives the party a share of a fight's experience on a successful
escape ([internals](randomizer-internals.md#run-away-exp)). The escape path never reaches an
experience grant, so there is no value to edit.

- `flee_exp::FleeExpInjection::plan` / `assemble_routine` build the edit. The battle state machine
  `FUN_801E295C` (battle-action overlay, base `0x801CE818`, PROT entry 898) handles Run in states
  `0x64..0x66`. State `0x66` is the teardown after a successful escape; a failed one goes
  `0x65 → 0x50`. Its handler entry at `0x801E5A10` (`lui v1,0x801d` / `addiu a0,v1,-0x6f90`)
  becomes `j <routine>` + `nop`. The overlay entry maps linearly from its base
  (`file_off = va - 0x801CE818`).
- The routine sums the EXP halfword (`+0x46`) of each enemy record in the formation (table
  `0x801C9348`, `actor[+1]` entries), scales the sum to `pct`% (default `DEFAULT_PCT` = 5) and
  adds it to every party member's experience cell (`0x80084140 + (id-1)*0x414 + 0x5C8`, slot to id
  map at `0x8007BD10`), clamped to `9,999,999`. State `0x66` runs once per escape, and the state
  before it raises party HP to at least 1, so every member is alive.
- The routine is in the same rodata gap as the equipment drop, at `0x8007AD00`, clear of that
  routine and its table. The guards are the same.

The grant only writes the experience cell. It shows in the status screen at once and applies as a
level after the next battle won. `apply::inject_flee_exp` writes both edits.

## Enemy HP bars

`enemy_hp_bar` module. `--enemy-hp-bar` draws a red HP gauge over every living monster
([internals](randomizer-internals.md#enemy-hp-bars)). Retail shows no monster HP, except the
`HP Left` percentage in the Koru fight.

- **Drawing.** The plate uses retail's own parts: the roster panel's `HP` label (icon-table record
  `0x07`) and the gauge primitive `FUN_8002C0B0(x, y, value)`, which draws the AP meter's two
  gouraud strips and the numerals. The routine passes the monster's HP percentage and changes the
  gold end of both strips to red in the packets just emitted.
- **Value.** The gauge shows the displayed-HP mirror `+0x172`. A player art writes live HP
  `+0x14C` once, at the end of the action, but each hit credits the pending delta `+0x10` and the
  drain `FUN_80047430` applies it to the mirror in the same frame on a monster slot, so the bar
  falls hit by hit within a combo. Live HP is used only to test whether the monster is alive.
- **Position.** Each monster slot has its own 16-px row at the top of the screen, under the
  acting-actor plaque, and follows its monster's screen X through the billboard projector
  `FUN_800195A8`, as the damage numbers do. A plate at the monster's head would overlap a retail
  widget for some monster size in every phase, and a single shared row would stack when an attack
  camera zooms in.

`apply::inject_enemy_hp_bar` performs five same-size edits:

- A two-word detour at the head of the damage-popup renderer `FUN_801DF6B8` (PROT 0898,
  `0x801DF6B8`). It runs once per frame in the fighting phase from the actor-render callback,
  after the frame's camera matrix is in the GTE. The routine replays the two displaced words and
  resumes at `+8`. The detour is only in PROT 0898's bytes, so another slot-A image never carries
  it.
- The routine, in four fragments over four routines that nothing on the disc references:
  `FUN_801F2D54` (cast colour-wash pulse), `FUN_801F463C` (learned-art predicate) and
  `FUN_801DBB2C` (card-slot highlight reset) in the battle overlay, and `FUN_8005126C` (battle
  sprite on-screen test) in `SCUS_942.54`. The reference scan covers every image in five forms
  (word, `jal`, `j`, branch, `lui`+`addiu` pair; `scripts/ci/port-catalog-ignore.toml`
  `[unreferenced]`). The three overlay bodies are within branch range of each other, and the SCUS
  body is a `jal` leaf that draws one plate. Every body is checked by its prologue words and its
  own `jr ra`, and a fragment that would overrun its body is refused.

The hosts are unused code rather than zero bytes, so the usual all-zero check does not apply and
the reference scan takes its place. The feature uses none of the shared injected-code regions and
combines with every other hook. The routine allows for the R3000 load-delay slot (checked by a
static scan in the tests), keeps four instructions between `mflo` and the next `divu` (the R3000
leaves `lo` undefined otherwise), and opens its own frame under the popup's caller, because this
render pass runs with the stack in the scratchpad. The tests run the assembled words in `mips_sim`
with stubbed retail helpers; the runtime check is the PCSX-Redux probe
`scripts/pcsx-redux/autorun_enemy_hp_bar_inject.lua`.

## Enemy ally (charm)

`enemy_ally` module. On a per-battle chance (`--enemy-ally`, `--enemy-ally-pct`%, default 20) a
random enemy fights on the player's side ([internals](randomizer-internals.md#enemy-ally-charm)).
Battles are fixed at 3 party and 4 monster slots, so the module uses the game's AI-delegated flag
instead of adding a combatant: with `+0x16E |= 0x380` the action state machine retargets an actor
to the opposite side. The routine does nothing when there is no second monster
(`DAT_8007BD0C[1]`), because charming the only enemy locks an input-gated tutorial such as the
Tetsu sparring match. `apply::inject_enemy_ally` writes five same-size edits, two of which are the
[softlock guard](#charm-softlock-fix-charm_fix-module):

- A setup detour at `FUN_800513F0` `0x80051990`, after the monster loop, into a routine at
  `0x8007ACA0` (between the equipment-drop table and the run-away EXP routine, so all three fit).
  It rolls the chance and sets `0x380` on the frontmost enemy (actor slot 3).
- A wider victory mask in battle-action overlay 0898 at `0x801E6638` (`andi v0,v0,0x4` ->
  `0x384`), so the charmed enemy counts as down and the player does not have to defeat it.

The guards are those of the other hooks.

### Charm softlock fix (`charm_fix` module)

With the wider mask, the state-`0x5A` monster-wipe scan (`0x384`) no longer matches the initiative
scheduler `FUN_801DABA4` (still `0x4`), so a living charmed enemy can be the acting actor at
victory. The win-pose staging then reads the acting slot's character id from the 3-byte party
roster `DAT_8007BD10` (`0x801E6770`). For a monster slot (`3..6`) the read is out of bounds and
requests a meaningless "ME" archive, which freezes the battle.

`charm_fix` does what the engine's `victory_pose_fixup` does. A one-word detour at the victory
branch (`0x801E6690`, `bne a0,zero,0x801E6728`) goes to a 10-instruction guard in the SCUS rodata
gap (`0x8007AB50`, between the Seru-Bell string and the equipment routine). The guard keeps the
acting slot only if it is a living party slot (`alive && slot < 3`); otherwise it uses retail's
own search for a valid slot. The `j`'s delay slot leaves the original `sb v0,-0x42a0(v1)` in
place. The fix is always applied with the charm feature.

## Jewel fix (`jewel_fix` module)

`--jewel-fix` makes the boss cinematic casts respect elemental guards
([internals](randomizer-internals.md#jewel-fix)). These casts are per-spell streamed code modules.
Six modules send their damage through the wrapper `FUN_801DD6B4`, which passes the finisher
`param_5 = 1` and so skips the party-defender resist block (Jewels, elemental guards, All Guard):
Xain's Bloody Horns / Terio Punch (and Bull Charge, which shares a module), Cort's Guilty Cross,
and the Delilas trio's Blazing Slash / Megaton Press / Plasma Strike.

The fix changes all thirteen `jal` words in PROT 944 / 952 / 953 / 958 / 959 / 960 to the
guard-respecting `FUN_801DD4B0`. Both wrappers take the same arguments, and the affinity scale
already reads the caster's element. Two spells share one of these modules but dispatch to their
own tick and already respect guards: Gaza's Astral Slash (confirmed by play) and Neo Star Slash.
There is no injected routine. Each original word is checked first, and an unrecognized or already
patched image is refused. Neighbouring `09xx` extents overlap on the disc (entry 953 starts
`0x1800` into 952's window); each site is in its module's own extent, so no word is written twice.

## Approach-softlock fix (`approach_fix` module)

`--approach-softlock-fix` fixes the retail "endless camera orbit" softlock
([internals](randomizer-internals.md#approach-softlock-fix)). A monster attacking out of reach
waits in the battle-action state machine's in-range poll (state `0x19`, PROT 898), which has no
movement code and no timeout, because the staged approach clip does the moving. If that clip ends
during the approach, for example after a summon immediately before the melee, nothing starts it
again. The fix rewrites nine words of the poll's redundant facing calculation so that the game's
own staging state starts the clip again. The edits are same-size, and the original words are
checked first.

## Fortress encounter fix (`fortress_encounter_fix` module)

`--fortress-encounter-fix` restores random battles in Jette's Absolute Fortress on a save with the
Floating Castle's stale "no battles" flag
([internals](randomizer-internals.md#fortress-encounter-fix)). Both Fortress scene MANs (`deroa`,
PROT entry 606; `chitei2`, PROT entry 706) open their encounter condition list with a flag-`0x15`
group copied from the castle, and the castle's escape clock leaves that flag set on a save that
had under a minute left. The module changes condition 0's flag id to the scene's post-Jette flag
`0x521` and its single region row to a copy of that group's whole-map row. That is 14 decoded
bytes at the same size, and the MAN is re-packed into its own footprint. `locate` accepts the
retail shape and the fixed shape and refuses anything else. The `apply` entry plans and re-packs
both scenes before it writes either.

## Conkram freeze fix (`conkram_freeze_fix` module)

`--conkram-freeze-fix` stops the freeze in present-day Conkram's Room of Mirrors on a fast
emulated CPU ([internals](randomizer-internals.md#conkram-freeze-fix)). Both heap allocations that
a move-VM part makes can end in a write through NULL: the keyframe-pose op `0x3C` (`0x80023CA4`)
copies its pose through an unchecked block, over the exception vector, and `FUN_80020F88` leaves a
failed render node's NULL at `actor+0x44` for later stores.

The module, in `legaia-code-hooks`, makes four same-size `SCUS_942.54` edits:

- A malloc entry without the `PRG ERR` failure branch, written over the unreferenced thunk
  `0x80025B10`.
- Op `0x3C` rearranged so that a NULL block branches to op `0x08`'s HALT.
- The render-node `jal` pointed at the new entry.
- The render-node failure block rewritten to install a shared spare node in free RAM at
  `0x801FAA00`.

Each site and its surroundings are checked first. An unrecognized or partly patched build is
refused, and a fixed image is left as it is. `apply::apply_conkram_freeze_fix` writes the edits.

## Fishing prize prices (`fishing_price` module)

`--fishing-price ITEM=POINTS` sets the point cost of a fishing prize
([rules](randomizer/loot-economy.md#fishing-prize-prices)). The rows are 12-byte
`[u32 limit][u32 price][u32 item_id]` records in the raw fishing overlay (PROT 972,
`legaia_minigame_formats::fishing_exchange`). `plan_set_price` matches by item id in both venues,
skips prices that already match, and refuses an item that no prize grants. Disc oracle:
`fishing_price_real`.

## Place names (`location_name` module)

`--rename-location TARGET=NAME` renames a place in all three copies that the game reads: the SCUS
landmark cells (`legaia_game_tables::worldmap_menu`), the 29-record table at the end of every
kingdom MAN, and each scene MAN's section-2 display name (both
`legaia_scene_formats::place_names`). What each copy displays and how targets are matched are on
the [navigation page](randomizer/navigation.md#location-names), and the byte layout is in
[`place-names.md`](../formats/place-names.md). A refused name aborts before the first write. Disc
oracles: `location_name_real`, `place_names_real`.

## Earth Egg coin threshold (`earth_egg` module)

`--earth-egg-price VALUE` sets the coin count for the Earth Ra-Seru Egg
([rules](randomizer/loot-economy.md#earth-egg-coin-threshold)). The exchange is scripted in the
`koin1` scene MAN (PROT entry 543): an op-`0x4E` sub-11 coin compare and an op-`0x4C` nibble-E
sub-5 debit. The module changes both at the same size in the decompressed MAN (`gate = VALUE - 1`,
`debit = VALUE`), then recompresses it in place. It refuses a value outside `1..=8388608` and
returns `None` when the entry is not the exchange bundle. Disc oracle: `earth_egg_real`.

## Shiny Seru

`shiny_seru` module. On a per-battle chance (`--shiny-seru`, `--shiny-pct`%, default 2) the
frontmost capturable enemy gets +35% stats at battle load and a translucent render, and the Seru
captured from it deals +35% damage on every later cast (the engine's
`seru_learning::SHINY_DAMAGE_BONUS_PCT`). A shiny cast draws the creature semi-transparent and
shows "+35% DMG!" in place of the spell name ([internals](randomizer-internals.md#shiny-seru)).

Whether an enemy is capturable is looked up by the first monster's id (`DAT_8007BD0C`) in a
256-bit bitmap, built at patch time from the disc's monster names that match a player Seru-magic
name (`capturable_monster_ids` / `SERU_NAMES`). The byte `actor+0x3e` cannot be used, because it
is volatile and not a Seru flag.

The bonus is stored in a separate byte per spell slot at `record+0x1C0` (`+0x788` from the runtime
base), inside the saved record. The spell-level byte's `0x80` bit is not usable, because the
shared level-up and display function `FUN_800402f4` reads it. A hook on the grant shift keeps the
byte aligned with its slot when a new spell is inserted at the front of the list. The caption is
drawn at Y `0x1E`, one line below the native "Magic effect:" box. The feature applies to Seru
captured after patching.

<a id="region-placement---zero-is-not-dead-three-times"></a>

### Region placement

A run of zero bytes can hold injected code only if nothing reads it. Tables that the game indexes
at runtime also contain zero padding, so the all-zero check (`assert_zero`) is not enough. Code
placed in such padding has caused these faults:

| Padding used | What read it | Result |
|---|---|---|
| victory mouth-override table (`ART_MOUTH_VA 0x80077E80`, rows `0x800781B0..`) | the victory face animator, as facial keyframes | a corrupted mouth at victory |
| move-power table (`0x801F4FC4`) | six move ids, as move-power records | wrong damage and texture pages |
| the `0x80079xxx` SsAPI sound and effect tables | the item-use sound engine, which indexes `0x800794F0` | using a Healing Leaf in the Tetsu tutorial froze the battle, because the item banner never closed |

A region is therefore accepted only if it is all zero, stays zero across battle states, is outside
every known table (`assert_not_in_tables` over `SCUS_TABLE_RANGES` / `OVERLAY_TABLE_RANGES`, which
include the SsAPI sound ranges), and was not read during a read-watch on a live battle (item use,
victory, summon cast).

#### Regions and hook sites

`apply::inject_shiny_seru` writes nine same-size detours. The code and data are in four regions of
the executable that pass the checks above:

| Region | Holds |
|---|---|
| gap 1 `0x80077728` | scratch, setup, capture, capturable bitmap, cast flag, "+35% DMG!" string |
| arena 1 `0x8007AE00` (usable to `0x8007AF00`, where the seru-trade config blob begins) | damage, grant, grant shift, battle-menu flag, field-menu colour |
| arena 2 `0x8007AFF8` | +35% caption routine |
| slot 6 `0x80078A88` | summon fade |

| Hook | Site |
|---|---|
| setup boost and capturable check | `0x80051A20` |
| capture copy | `0x801EE2E8` |
| grant: clean level and shiny byte | `0x801E93B4` |
| grant shift | `0x801E9320` |
| damage `×135/100` | `0x801DDB08` |
| menu-digit colour | `0x801D2FA0` (overlay 0899) |
| battle-menu flag | `0x801D1B00` |
| summon fade | `0x8004AD0C` |
| "+35% DMG!" caption | `0x800321D4` |

Every routine allows for the R3000 load-delay slot. The all-zero and known-build guards are those
of the other hooks. The web Balanced and Full Chaos presets include the feature.

## Seru trading

`seru_overlay` module and `apply::inject_trade_full`. `--seru-trade` adds a Trade row to every
merchant, where the player swaps a party member's learned Seru-magic for a different one at a
stated level ([internals](randomizer-internals.md#seru-trading)).

### Offers

`legaia_game_tables::seru_trade` computes the offers, and the engine uses the same code. Each of
64 time buckets holds one `(want, give, give_level)` preference, with ids in the player Seru-magic
block `0x81..=0x95`.

- `bucket_offers` derives the schedule from the seed, and `bucket_table_to_bytes` writes it out at
  3 bytes per entry.
- `roll_give_level` favors low levels: `1..=3` is 70%, `4..=6` is 25% and `7..=9` is 5%.
- `expand_offers` turns a bucket into one line per party member who owns the wanted Seru and does
  not already own the one offered. The screen names both sides in its header (`Wants <seru>` /
  `Offers <seru> <lvl>`), and draws `No <want> available / to trade for <give>` when nobody
  qualifies.
- `vendor_bucket_offset` gives each vendor its own phase: the shop record's stock count, item ids
  and name bytes (the op-0x49 operand at `_DAT_8007B450`) summed mod 64, added before the bucket
  mask. Different vendors therefore show different offers from the same schedule, in retail and in
  the engine.
- The counter at `0x80084570` ticks about once per frame, and the handler divides it by
  `RESEED_PERIOD_FRAMES` (about 9 minutes per bucket and 9.6 hours per full cycle).

### Placement

Everything is in the menu overlay (PROT 0899), which is resident throughout the shop. Two edits
add the Trade row and send a confirm to an unused picker sub-mode. The stubs, the trade handler,
the strings, the bucket table and the runtime cells are in the overlay's unreferenced all-zero run
of about 3.8 KB, `0x801EA440..0x801EB340`. This is the blank lower band of the save-menu atlas,
clear of the save screen's card buffers (`space_ledger::BUFFERS`). The SCUS rodata gap is not
used, so the feature combines with those that are there. `apply::inject_trade_full` writes each
piece with `patch_prot_entry(899, …)`.

### The swap

The handler rewrites the owner's spell list in place (id at `+0x13D`, level at `+0x161` set to the
bucket's `give_level`), as `legaia_engine_battle::seru_trade::apply_trade` does in the engine. The
engine's own trade screen reads a `SeruTradeConfig` blob (`apply::enable_seru_trades`).

## Chests

`chest` module. How a chest stores and names its item, and how the walk finds it, are on the [loot
page](randomizer/loot-economy.md#treasure-chests).

- `give_item_sites` walks each MAN partition-1 record with the field-VM disassembler, skips `0x1F`
  dialogue, and returns the `[0x39, item_id]` ops. Each walk stops at the end of its record.
- `give_sites_and_display_tokens` also returns each site's `0xC2 <id>` dialogue tokens.
- `SceneChests::locate` bundles the sites with the decoded MAN (275 sites in 50 scenes on the
  retail disc), and `SceneChests::set_site` rewrites an operand and its tokens together.

## Steals

`steal` module. Table format and rules: [loot
page](randomizer/loot-economy.md#steal-items-evil-god-icon).

- `StealEdits::locate` reads the static `SCUS_942.54` steal table (`DAT_80077828`,
  `[chance, item]` per monster; [`steal-table.md`](../formats/steal-table.md)).
- `plan` uses the drop planner to reassign the item of every monster that can be stolen from.
- `item_patches` emits one single-byte SCUS edit per item. The steal chance is not changed, and no
  edit can be skipped.

## Monster stats

`monster_stats` module. Rules and protected monsters: [encounters
page](randomizer/encounters.md#monster-combat-stats).

- `plan_stats` permutes each stat (HP / MP / ATK / UDF / LDF / INT / SPD) across the roster of the
  `battle_data` archive (PROT 867), or draws each value from the stat's pool. The AGL gauge
  (`+0x0E`) is not changed.
- `set_stats` re-packs a slot through [`monster::repack_slot`]. The decoded length does not
  change, and a slot too tight to re-pack is skipped.

## Enemy difficulty scale

`monster_stats::plan_scale`. `--enemy-stat-scale` multiplies the same seven halfwords by a factor.
The option's forms, the arithmetic, what is left out and how bosses are recognised are on the
[battle tuning page](randomizer/battle-tuning.md#enemy-difficulty-scale).

- `StatScale` holds a `ScalePermille` per stat, and `ScaleProfile` a `StatScale` per enemy group.
  One parser and one planner serve all three forms of the option and both panes of the browser
  page.
- `monster_class` classifies monsters as regular or boss with the encounter randomizer's mask.
  `STORY_BOSS_MONSTER_IDS` adds the boss forms that no formation names, and `TUTORIAL_MONSTER_IDS`
  returns the opening fights to regular. The scan runs only when the two groups have different
  scales.
- `SCALE_PINNED_MONSTER_IDS` holds the Rim Elm sparring partner, which keeps its retail stats at
  every setting. The randomizer's `PROTECTED_MONSTER_IDS` does not apply.

## Experience multiplier + Seru catch rate (`rewards` module)

`--exp-scale`, `--gold-scale` and `--seru-catch-rate`
([rules](randomizer/battle-tuning.md#experience-multiplier)). All three edit the monster record
through `monster::repack_slot`, take no seed and are idempotent.

| Option | Record field | Apply |
|---|---|---|
| `--exp-scale MULT` | base EXP, `+0x46` | `apply::scale_monster_exp` |
| `--gold-scale MULT` | base gold, `+0x44` | `apply::scale_monster_gold` (`rewards::scale_gold_value`) |
| `--seru-catch-rate PCT` | catch chance, `+0x3F`, on the 63 records whose Seru id (`+0x3E`) is non-zero | `apply::set_seru_catch_rate` |

The multipliers use `ScalePermille` with the difficulty scale's range, rounding and clamps.
`crates/patcher/tests/rewards_real.rs` checks the expected value of every record, that
neighbouring fields are untouched, the slot footprint and determinism.

## Enemy attack count (`attack_count` module)

`--enemy-attack-count MULT` changes how many hits an enemy's physical turn lands, by dividing the
AGL cost byte (`+0x74`) of each attack entry. The mechanism, the clamp to `1..=min(AGL, 0xFE)` and
the entries that are left alone are on the [battle tuning
page](randomizer/battle-tuning.md#enemy-attack-count). Disc oracle
`crates/patcher/tests/attack_count_real.rs`.

## Move power

`move_power` module. `plan_powers` permutes or redraws the `+0x00` power halfwords of the
move-power table (`0x801F4F5C`, PROT 0898), among populated records only. The write is a same-size
raw edit ([rules](randomizer/battle-tuning.md#special-attack-power)).

## Element affinity

`element_affinity` module. `plan_matrix` permutes or redraws the 64 cells of the affinity matrix
(`matrix[attacker][defender]`, PROT 0898), as a same-size raw write
([rules](randomizer/battle-tuning.md#element-affinity-matrix)).

## Spell cost

`spell_cost` module. `plan_costs` permutes or redraws the `+3` MP byte of the named spells that
have a cost, in the static `SCUS_942.54` table (`DAT_800754C8`). `spell_names::stats_file_offset`
resolves the offset, and the write goes through `patch_named_file`
([rules](randomizer/battle-tuning.md#spell-mp-costs)).

## Equipment bonuses

`equip_bonus` module. `plan_bonus_shuffle` groups the rows of the equipment bonus table
(`DAT_80074F68`) by their `+7` slot category and permutes or redraws the `+0..+4` tuple
(`INT/ATK/UDF/LDF/SPD`) within each. It works on rows, since several items can share one;
`equip_stats::items_for_rows` maps rows to items, and rows that no item uses are skipped.
`equip_stats::bonus_table_file_offset` and `EquipStatTable::rows` resolve the table
([rules](randomizer/equipment-arts.md#equipment-stat-bonuses)).

## Equip mask

`equip_mask` module. `plan_mask_shuffle` does the same for the `+6` equip-character mask of that
table, so the two passes write different bytes and combine. `apply::randomize_equip_masks` writes
the result. The engine reads the same byte (`engine-menus::equipment::DiscEquipInfo::can_equip`)
([rules](randomizer/equipment-arts.md#equip-mask-who-can-equip-what)).

## Weapon specialty

`weapon_specialty` module. `plan_favored` assigns the three weapon families
(`{blade, claw, club}`) to the three characters, and `weapon_family` maps each weapon id to its
family, or to `None` for the Astral Sword and other gear without a class.
`apply::randomize_weapon_specialty` walks the player files (`0863`/`0864`/`0865`) and rewrites the
arm-cost byte (`decoded_section[+0x04]` swing record `+0x74`, action-gauge command `0x0C`) of
every weapon section, recompressing each in place. A section that does not fit is skipped and
counted ([rules](randomizer/equipment-arts.md#weapon-specialty)).

## Equipment editor (command costs and equip owners)

`apply::equipment_edit`. The manual edits `--swing-cost` and `--equip-owner`, applied after
[`--weapon-specialty`](#weapon-specialty). `equip_transplant` copies a weapon's model into the new
owner's player file, with the per-class grip calibration in `equip_hand_frame` (measured by
`examples/hand_frame_fit.rs`). Full reference: [equipment
editor](randomizer/equipment-arts.md#equipment-editor-command-costs-and-equip-owners).

## Arts

`arts` module. An art's combo is stored in the player file's `record0`, which fires the art, and
in the SCUS arts-name table, which draws the menu arrows. `randomize_arts` writes both;
`patch_player_record0` handles the first. The entries are `PROT 0863` for Vahn, `0864` for Noa and
`0865` for Gala. How combos are assigned: [arts button
combos](randomizer/equipment-arts.md#arts-button-combos).

## Arts damage power (`arts_power` module)

`--arts-power COMBO=VALUE` sets every active per-strike power byte (`+0x24` of the art's `record0`
record) to a tier. The tier formula, valid values and source are under [arts damage
power](randomizer/equipment-arts.md#arts-damage-power).

## Super Art damage power (`super_art_power` module)

`--super-art-power NAME=VALUE` does the same for a Super Art. The record is addressed by action
constant, `base + (c - 0x10) * 0xD0` with `c` = `legaia_art::SuperArt::finisher`, and a row is
returned only when its `+0x10` name matches, so nothing is written on an unrecognized build. Names
match ignoring case, spaces and punctuation. Why these arts need their own option, and how to
change what one costs: [Super Art damage
power](randomizer/equipment-arts.md#super-art-damage-power).

## Show Super Arts on the move list (`super_art_list` module)

`--show-super-arts` adds a character's performed Super Arts to the in-battle arts list and to the
pause menu's Moves page ([what it
shows](randomizer/equipment-arts.md#show-super-arts-on-the-in-battle-move-list), [full
design](randomizer-internals.md#show-super-arts-on-the-in-battle-move-list)).

### Performed flag

Retail does not record that a Super Art was performed. The applier `FUN_801EF9E4` rewrites the
finished queue, and its match branch at `0x801EFBCC` (the `sw 1 -> 0x801F696C` "a Super fired"
flag) runs with `t5` = the character and `t2` = the matched trigger-table row `* 16`. (`a1` holds
the finisher constant at that point, because the copy loop reuses it.) A two-word detour there
sets bit `row` in the character record's `+0x75D` byte (save-record `+0x195`) and keeps a count in
its top three bits. That byte is the sixteenth learned-id slot, which fifteen arts per character
never reach and nothing else references. It is saved with the record, so the rows survive a save
and an old save starts with none. The routine is in the tail of the replaced pager.

### Arrows

A row shows the arrows that the player types, which differ from the Super Art's `find` pattern.
Retail's builder (`legaia_art::tokenize`, from `FUN_801EED1C`) writes `0x19` over the last arrow
of a matched art, inserts the art's constant after it, keeps the earlier arrows, and scans from
the tail, so arts can overlap. Tri-Somersault is `↑↓↑↑↑↓↑`, seven arrows. Every retail Super Art
derives to a unique string of 7..=9 arrows that agrees with the walkthrough tables.

The arrows are stored in three bits each: the direction, and whether a sub-art ends there
(`legaia_art::art_ends`). They are expanded per row into the `[count][0x81 0xA8+dir]*` glyph
layout of retail's own strings, with a `0xFF style` marker at each colour change. Arrows are blue,
yellow where a sub-art ends, and the Miracle Art's orange (style 9) for the last one.

### Order and drawing

Retail keeps the learned list sorted by id (`FUN_801EFBFC`), and ids run in descending AP, so the
list is in descending AP. The second hook merges the character's five Super Arts into it, each
with the lowest id at or below its AP as a threshold, and skips the ones not yet performed.

The list renderer `FUN_80034358` draws a row from a 20-byte `DAT_80075EC4` record that it finds by
scanning for `(character, id)`. The feature builds such a record in unused space (`+2` AP, `+0xC`
name pointer, `+8` glyph pointer) and jumps past the scan into the renderer's own draw code. Two
same-size detours do this:

- `0x800343C4` reads the performed byte from `v0` before the stock `lbu` replaces it, and returns
  `count + performed`.
- `0x80034450` merges the lists. It replays the stock `lbu` for a learned row. For a Super Art row
  it branches to the fill routine, which looks up the name
  (`DAT_801C9360[char] -> +0x58 -> + name offset`), expands the arrows and enters the draw code.

Both test `_DAT_8007B83C == 0x15`, so nothing runs while the battle overlay is unloaded. The pager
`FUN_801D3748`, an 81-instruction leaf with one caller, is replaced in place in PROT 0898, so the
page offset advances while another page exists.

### Status page

The pause menu's Status page (Left = Moves) lists the same rows with name, chain AP, coloured
arrows for the selected row and a description (`Super Arts. Somersault,|Cyclone, Somersault.`).
[`super_art_menu`](../../crates/arts-patch/src/super_art_menu.rs) does this with four detours into
the menu overlay's row loop, count reads and cursor bound. The routines, names and descriptions
are in two unreferenced runs of PROT 0899, both in the save-menu atlas's blank band
`0x801EA440..0x801EB94F`; `--seru-trade` uses the first of them too, at lower addresses. Neither
may overlap the save screen's card buffers (`0x801E5120..0x801E9120`), because a save from the
pause menu fills them while the overlay stays resident. `space_ledger::BUFFERS` lists every such
span, and a test rejects an overlap. The names are stored with the feature because the battle art
records are not resident in the menu.

### Placement and known defect

The battle half uses about 600 of the 652 bytes in the four free SCUS regions, so the option
cannot be combined with `--shiny-seru`, `--arts-ap-grant` / `--arts-ap-cost` or
`--delilas-challenge`. The Triangle caption keeps its retail page thresholds, so on a later page
it can still read "View Hyper Arts list".

## Super Arts Pack, by ZetaPhoenix (`super_arts_pack` module)

`--super-arts-pack` installs ZetaPhoenix's Super Arts Pack, five more Super Arts per character
([what it adds](randomizer/equipment-arts.md#super-arts-pack-by-zetaphoenix),
[internals](randomizer-internals.md#super-arts-pack-by-zetaphoenix)). The payload is his: a
3764-byte block written as a GameShark-style RAM patch at `0x801FD000`, stored in
[`data/zetaphoenix-super-arts-pack.bin`](../../crates/patcher/data/zetaphoenix-super-arts-pack.bin)
and installed unmodified (the licence is still to be confirmed with him; see
[`data/README.md`](../../crates/patcher/data/README.md)).

The block is stored in the `DMY.DAT` annex (`DiscPatcher::annex_blob`). At battle load a
12-instruction stub in arena 1 streams it to `0x801FD000`; the stub is hooked into `FUN_80055B6C`
one instruction past the CD wait that ends the battle overlay's own read. Nine more same-size word
edits connect the retail applier `FUN_801EF9E4`, the arts queue builder and the two banner
routines to the block. Each is derived from his code, since every routine of his replays the
instruction it displaces. The main one changes `move t5,a1` to `sll t5,a1,1`: the applier
multiplies that register by 65 and 80 to find a character's rows, so doubling it gives the pack's
strides of `10 x 13` and `10 x 16`, and makes his `(t5>>1) + t5 + t5` equal `5 * character`.

The pack also installs his name-length fix (`arts_name_fix` module). Retail centres a Super or
Miracle Art banner for the width of a fixed placeholder name; a 3-word SCUS detour into an arena-1
routine measures the installed name instead.

The option cannot be combined with `--shiny-seru`, `--show-super-arts`, the arts AP overrides or
`--delilas-challenge`, which use the same regions.

## Arts AP override (`arts_ap_grant` module)

`--arts-ap-grant` and `--arts-ap-cost` set what a Tactical Art gives or costs in AP
([use](randomizer/equipment-arts.md#arts-ap-override),
[internals](randomizer-internals.md#arts-ap-override)). Retail stores no AP cost per art: the
builder computes `multiplier x command_count` from three code immediates, so the change is a hook.
A cost of `0` is not available, because it is the config table's "leave at retail" value.

One hook into the party arts queue-builder `FUN_801EED1C` (PROT 0898, base `0x801CE818`; slot < 3,
so enemies are not affected) does both. It has three same-size detours: the affordability guard
(`0x801EF410`), the AP debit and accrual (`0x801EF490`), and the end-of-turn refund clamp
(`0x801EF988`). The routines are in `arenas::ARENA1_VA` / `ARENA2_VA`, and a `4 x 32` `i8` config
table is in `SCUS_GAP_VA`. [Shiny Seru](#shiny-seru) uses the same regions, so the CLI and the web
patcher refuse the pair. The guard replays `mflo t7` and issues no multiply of its own, because a
`mult`/`mflo` pair must not be split.

The config index is `(DAT_8007BD10[slot] - 1) * 32 + (s3 - 0x0B)`: the 1-based party-record id
that the builder holds in `t6`, times the row stride, plus the art-table row cursor. An override
therefore applies to one character's art. The art is chosen by its combo with an optional
`Vahn:`/`Noa:`/`Gala:` prefix; without one, every character who has that combo is changed.

The menu's AP number is a separate byte (`+2` of the SCUS arts-name table record) with one reader
in the menu overlay, so it is rewritten too: the cost for an override, or `0` for a grant, which
no retail art shows. Site details and the AP arithmetic:
[`arts-command-gauge.md`](../subsystems/arts-command-gauge.md#arts-ap-override-hook). The disc
oracle `crates/patcher/tests/arts_ap_grant_real.rs` checks where the bytes are written; the
in-game behaviour still needs a battle playtest.

## Spirit AP (`spirit_ap` module)

`--spirit-ap AP` sets how much AP the Spirit command adds to the gauge (`actor[+0x170]`; retail
32) ([internals](randomizer-internals.md#spirit-ap)). It changes four `addiu` immediates in the
raw battle-action overlay (PROT 0898) and uses no injected code, so it combines with everything:

- `0x801E5D84`, the state-`0x50` accrual, which is the value the game adds.
- `0x801E5320`/`0x801E536C`/`0x801E5378`, the state-`0x46` targets of the gauge animation. The
  last two follow the AP Boost equipment, `n + n/4` and `n + n/10`.

A negative value also rewrites the shared add and clamp tail into a signed add with a floor at
zero, and moves retail's over-100 branch into the AP-Boost-1 block, which a negative value makes
unreachable ([the signed accrual tail](randomizer-internals.md#the-signed-accrual-tail)). The
build is checked before writing, the setting can be changed again later, and `32` restores the
original bytes. Disc oracle `crates/patcher/tests/spirit_ap_real.rs`.

## Enemy-damage AP (`damage_ap` module)

`--damage-ap AP` (-200..=200) sets how much AP an actor gains when it is damaged, as AP per 100%
of max HP lost (retail 100) ([internals](randomizer-internals.md#enemy-damage-ap)).

Overlay 0898 contains the gauge fill twice: in `FUN_801DDB30`, the closed-form finisher for magic,
summon and special hits, and in `FUN_801EC3E4`, the arms execution resolver for ordinary physical
hits. The patch writes both and refuses an image whose copies disagree. With only the finisher
changed, ordinary enemy hits would keep the retail value.

In each copy the scale is a chain of shifts and adds, which the patch replaces with a multiply
(`ori`/`multu`/`mflo`). At 100 the original chain is kept, so `--damage-ap 100` changes nothing.
`0` also removes the `max(pct, 1)` floor. A negative value turns the accrual into a subtraction
with a floor at zero and disables both "spirit gain up" bonuses, which read the accrual unsigned,
so an AP-Boost accessory has no effect while the setting is negative. Disc oracle
`crates/patcher/tests/damage_ap_real.rs`.

Negative settings of both options are verified statically only: the oracles check placement and
that the branches resolve, and not the in-game behaviour.

## Doors

`door` module. Which doors are shuffled, and why, is on the [navigation
page](randomizer/navigation.md#doors-scene-transitions). The record format and the relocation
engine are in [`man-relocation.md`](../formats/man-relocation.md).

- `SceneDoors::locate` lists a scene's `0x3F` sites
  (`legaia_scene_formats::man_edit::scene_change_sites`). Each record is walked from its own
  partition's header, so an overworld's object-bound partition-0 entrances are listed too; they
  have no partition-2 slot and are never shuffled.
- `classify_sites` gives each site its `DoorSiteClass`. Only walk-through doors with no overworld
  endpoint (`map01`/`map02`/`map03`) are shuffled. `door_exclusions_real` checks that the others
  stay byte-identical.
- `rebuild` applies the new destinations through the variable-length `man_edit` engine,
  recompresses, validates, and reports whether the result fits.

The meaning of `Coupled` and `Decoupled` is under [door coupling](#door-coupling).

## House doors

`house_door` module. `SceneHouseDoors::locate` lists a scene's classified door warps
(`0xA3 0xF8 xb zb` ops in named partition-0 records), and `shuffle` exchanges interior tiles among
the ＩＮ sites and doorsteps among the ＯＵＴ sites with 2-byte operand edits. The recognition rules
and tests are on the [navigation page](randomizer/navigation.md#house-doors-intra-town).
`--house-doors` also runs the next pass.

## Map doors

`map_door` module. The kind-0 teleports of the `.MAP` files, which most house exits use
([rules](randomizer/navigation.md#map-doors-map-kind-0-intra-scene-teleports)).

- `SceneMapDoors::locate` parses a `.MAP` entry's kind-0 sub-table and assigns each record's
  trigger tile and destination to the scene's walkable components.
- `plan_shuffle` permutes the destinations per scene and accepts the result only if reachability
  is preserved.
- Edits are 2-byte writes into the uncompressed `.MAP` sectors. Records past the `.MAP`'s own
  `0x12000` footprint are never touched.

## Shops

`shop` module. The shop record and the scan are on the [loot
page](randomizer/loot-economy.md#town-shops-what-stores-sell).

- `SceneShops` finds the op-`0x49` records (`[u8 count][count× item_id][ASCII name\0]`) by
  scanning the MAN. `locate_with_items` also requires every id to name a real item.
- `set_id` rewrites one item id, and `repack` recompresses the MAN.
- The global pass is in `apply`. `Random` draws from the sellable pool (see [Item
  prices](#item-prices)).

## Casino

`casino` module. `CasinoExchange::parse` / `randomize` / `write_back` move whole prize records
within the static raw table in PROT entry 899 (`0899_xxx_dat`, file offset `0x15D00`), so price
and gate stay with the prize ([table format](randomizer/loot-economy.md#casino-prize-exchange)).

## Starting items

`starting_items` module. The bag is built by code, so this module rewrites the seed routine ([how
it works](randomizer/new-game.md#starting-items);
[`legaia_game_tables::new_game::StartingInventory`] reads the bag back).

- `plan_starting_items` picks distinct consumables from `STARTING_ITEM_POOL` (`0x77..=0x8e`) with
  small random counts.
- `build_seed_patch` encodes one halfword store per slot
  (`addiu $v0,(count<<8)|id; sh $v0,off($s0)`). The inventory region holds `INV_REGION_SLOTS` = 5
  and the warp region two more (`MAX_STARTING_ITEMS` = 7).

### Door-of-Wind / all-warps toggles

`StartingSeedOptions` / `plan_seed` carry the
[toggles](randomizer/new-game.md#starting-bag-convenience-toggles): `door_of_wind` and `incense`
(default 10), `speed_chain` / `chicken_heart` / `good_luck_bell` (default 1), the `extra_items`
list of `--start-with`, and `all_warps`. Counts are clamped to 99. The second region at
`0x80034adc` holds either the all-towns bitmask (`build_warp_patch`) or two more item slots
(`build_warp_items_patch`).

### Beyond the direct cap (`starting_bag` module)

Items past the direct limit (`overflow_bag`) are granted by a guarded run of `GIVE_ITEM` ops in
the opening scene ([how it works](randomizer/new-game.md#more-than-seven-items)).
`starting_bag::guarded_grant_block` emits the block, round-tripped through
`legaia_scene_formats::field_disasm`, and `man_edit::apply_insertions` inserts it after the entry
script's BGM op. Before that op the grants would run before the sound bank is loaded and show a
stray "WARNING VAB NO …". Disc-gated oracle: `starting_bag_real`.

## Starting level

`starting_level` module. `apply_starting_level` sets the level, experience, threshold and stats of
every growth-capable slot with same-size SCUS edits. The four edits, with their addresses, and the
tests are on the [new-game page](randomizer/new-game.md#starting-level). One 16-bit immediate
carries the experience, which limits the level to `MAX_STARTING_LEVEL` (14). `GROWTH_CHAR_COUNT`
characters have a growth curve; Terra has none and keeps her base stats.

## Item prices

`item_price` module. The price is the `u16` at item-record `+2` (table base `0x80074368`); price
`0` marks an item that is only found.

The shop price is the `u16` at item-record `+2` (table base `0x80074368`); price
`0` marks a quest/found-only item.

- `sellable_pool` returns the ids priced `> 0`, the pool for `Random` shops.
- `CHEST_EQUIPMENT_PRICES` gives the 13 chest-found pieces of gear a price (about 28800–55000),
  and `price_patches` emits the same-size SCUS edits.

## Unused content

`unused` module. The cut content behind the two toggles ([what it
is](randomizer/content-art.md#unused-content)).

- `UNUSED_ENEMY_IDS`: "Comm" (id 78) and the Evil Bat copies 176/177/178, added to a scene's
  `Random` pool with `SceneEncounters::randomize_with_extra`.
- `UNSAFE_UNUSED_ENEMY_IDS`: 183..=186, the copies of Cort (id 180), which are left out because
  the action picker would divide by a swing count of zero.
- `UNUSED_ITEM_IDS`: Something Good `0x6B` and the unnamed accessory `0xFD`, added to the item
  pool by `extend_pool`.

## Name injection

`item_name` module. `NameInjection` gives the unnamed accessory `0xFD` the name "Seru Bell" with a
same-size SCUS patch. The string goes into preserved rodata padding
(`SERU_BELL_STRING_VA = 0x8007AB40`, for the US build), and only `0xFD`'s `name_ptr_slot` is
changed. Why that padding is safe: [unused items](randomizer/content-art.md#unused-items).

## Delilas party swap (`delilas_party` module family)

The party plays as Gi, Lu and Che while the ravine duels field Vahn, Noa and Gala. The modules are
in [`legaia-delilas-party`](../../crates/delilas-party/README.md), except `party_swap`
([`legaia-party-swap`](../../crates/party-swap/README.md)) and `mips_sim`
([`legaia-code-hooks`](../../crates/code-hooks/README.md)). How the swap works is on
[`randomizer-delilas.md`](randomizer-delilas.md#delilas-party-swap).

| Module | Carries |
|---|---|
| `delilas_party` | Orchestrator + `PartyMapping` (any permutation of `gi`/`lu`/`che`); battle + field model swap both directions, names both directions. `DelilasPartyOptions::keep_che_hammer` (`--delilas-che-hammer`) keeps Che's welded hammer on the mesh, skips his weapon fusion, and flips the kept hand to the sibling's natural wrist relation (`retarget_clip_wrist`) so the hammer holds Che's own model-space attitude - `delilas-verify` detects the state, `delilas-audit` needs `--allow-kept-hammer`. |
| `delilas_voice` | Battle grunt voices resampled from the sibling SPU banks in place. |
| `delilas_voice_fx` | `--delilas-arts-voice` modes (`original` / `removed` / `adjusted`, default `original`; `adjusted` is the pitch/formant re-voice). |
| `delilas_xa_voice` | The XA-sector write path (Form 2 EDC re-encode via `psx_iso::write`). |
| `delilas_signature_attack` | Hero Hyper -> sibling signature: stage-chain retarget, event-frame replace, `name_field` renames in both id spaces. |
| `delilas_effects` | Signature effect-prototype transplant into the spare prototype-table ids (the 88-byte cave). |
| `delilas_cast` | The retail cast route: SCUS queue-hook stub + expect-verified word edits in PROT 958/959/960 ([cast-module.md](../subsystems/cast-module.md)), plus the un-folded stage caves: staging stores `jal` into SCUS-resident repoint code so the player caster walks the FULL retail clip chain (folded two-row fallback when the LZS budget refuses); the hosted-clip timing laws live in the cast-route section of [randomizer.md](randomizer.md). `CastRoutePolicy::Install` wires it; the frontend passes `ArenaTaken` when shiny-Seru / show-super-arts / arts-AP own the SCUS arena, and the route silently downgrades to the art-side signature, noted in the apply summary. |
| `enemy_anim_mirror` | Hero idles + hero Hyper chains written into the swapped monster blocks (the enemy-side animation mirror). |
| `nivora_field` | The duel field scene rebuilt with the mapped heroes' field rigs (PROT 0639 members 106-108, whole-pack re-emit). |
| `party_swap` | Party ↔ Delilas battle-model swap. Both animation systems address poses by part index, so a swap is a part permutation plus a pivot-anchored rest-pose bake: `playerize_player_file` rebuilds a `PLAYERn` file so the character wears a sibling's model under their own clips, `fieldize_pack` / `fieldize_pack_npc` do the field-form (PROT 0874) direction. |
| `legaia_party_swap::moveset` | The whole-archive sibling rebuild behind `--delilas-moves delilas`: `swing_entries` picks a sibling's distinct attack clips out of the `0x0C..=0x1F` action-tag band (minus the caller's signature chain), and `rebuild_moveset_archive` re-emits a character's art `"ME"` slot as the carried signature stream plus one retargeted entry per clip. Rebuilding rather than extending is forced by the slot budget - retail leaves 20374 / 2446 / 17361 free bytes - and made safe by the record `+0x0A` stream index being a free-standing pointer. |
| `legaia_party_swap::cast_stage` | The staged CASTER rows behind the patcher's Megaton Press cast route: `build_staged_cast_rows` authors real wind-up/payoff action entries (the sibling's clips through `winpose::retarget_clip`, re-encoded raw-packed) on player rows `0x0A`/`0x0B`, hosted in the record[0] face-pixel payloads (dead on a playerized file), with the retail Block entry re-homed onto placeholder row `0x06`; `push_up_desc_table` reclaims the descriptor-table slack as compressed-stream footprint. |
| `legaia_party_swap::winpose` | The clip-side rebuilds: `rebuild_idle_stream` (a character's battle idle re-authored from a monster idle, rewritten in place at its exact retail length - the record[0] stream is raw, so holding `parts`/`frames` needs no relocation - with frame 0 re-anchored on the host rest), `retarget_clip`, `rebuild_art_slot_entry` / `rebuild_base_slot` for the `readef.DAT` art slots, and `encode_channel_delta`, the encoder side of `me_archive`'s codec. |
| `legaia_party_swap::enemy_anim` | The enemy-side animation mirror: hero idles + hero Hyper chains re-authored into the swapped monster blocks, so the duel-side Vahn / Noa / Gala fight under their own clips inside the monster-archive format. |
| `legaia_party_swap::nivora_field` | The duel field scene: PROT 0639 members 106-108 (the siblings' field NPC meshes) re-emitted as the mapped heroes' field rigs - a whole-pack rebuild, since the 112 members tile the stream with zero slack. |
| `legaia_party_swap::fieldize` / `legaia_party_swap::event_field` | The field-form direction (PROT 0874 + the story scenes' Delilas NPC meshes rebuilt as the mapped heroes'). |
| `legaia_party_swap::weapon_fuse` | Fuses the host's own equipped weapon, with its real texture, into the swapped hand (also the item-alone cut `equip_transplant` reuses). |
| `mips_sim` | In-crate MIPS interpreter the hook stubs execute under in unit tests (load-delay-accurate). |

### Arts and camera

Each hero's 50-AP Hyper carries the mapped sibling's signature special. The enemy version of that
clip is a chain of monster-archive entries that the cast module stages in sequence, so the clips
are retargeted stage by stage and joined. The art's event frames (entry `+0x10..0x13`, its hit
timing) are replaced so that the hits land in the last stage. Names are exchanged in both
directions, the party art through `arts_table::name_field` and the enemy row through
`spell_names::name_field`, each within its own record's spare bytes.

`--delilas-moves delilas` (`apply_delilas_moveset`) rebuilds the character's whole art `"ME"`
archive from the sibling's clips. The three slots have only 20374 / 2446 / 17361 free bytes, so
the archive cannot be extended, but it can be rebuilt in place, because several art records may
share one stream. Every record is pointed at one of the sibling's swings in turn, re-timed to the
clip's rate, stripped of the host's impact class and loop hold, and renamed after the clip. The
repeated names also keep `record[0]` inside its LZS footprint (spare: 143 / 268 / 48 bytes). Arts
that no Super or Miracle trigger needs get a blank combo, which hides them. The Miracle's row 11,
every row that a Super `find` names, and the innate block below the `0x801F686C` cap are kept.

`retime_camera_arm` re-times the swing camera for the longer clips. The shot changes are `slti`
immediates in the battle overlay, set for the clip that the art plays in retail (the highest is
keyframe 17); without the change, a longer chain would hold one shot after its wind-up. Every
branch of the dispatcher is already used by some character's table, so a slot is exchanged with
another one; retargeting it would leave two arts on one branch. The immediates are found by their
form, `slti` against a register loaded by `lh`/`lhu` from `+0x68` with a threshold in the keyframe
range, since the dispatcher's own bounds checks use `sltiu`. Format side:
[`battle-attack-camera-table.md`](../formats/battle-attack-camera-table.md).

Disc oracles: `delilas_party_real`, `delilas_cast_stage_real`, `delilas_cast_remap_real`,
`enemy_anim_mirror_real`, `nivora_field_real`, `party_swap_real` and its `party_swap_*_real`
siblings.

## Texture replacement (`texture` module)

Replaces a TIM on the disc with an edited PNG. The commands, texture families and rules are on the
[content page](randomizer/content-art.md#texture-replacement), and the encoder rules (alpha to
STP, palette reuse, byte-exact round trips) are in
[`tim.md`](../formats/tim.md#encoding-png---tim-texture-replacement).

- `read_texture` resolves and strictly parses the target. `replace_texture` encodes and writes it,
  with a `dry_run` mode that the site's preview uses. Raw textures are written in place. For an
  LZS section, the new stream must fit the original's byte count (`decompress_tracked`'s consumed
  count).
- `texture_catalogs` joins the raw and deep catalogs for `tim-list` and the browser's texture
  grid.
- `replace_texture_png` / `export_texture_png` add the shapes with several palettes (composite,
  palette strip, indexed PNG, per-region in-game view).
- `texture_palettes` turns the per-texel palette map of the menu and battle UI sheet
  (`legaia_ui_formats::tim_palette_context::texel_palettes`, also used by the asset viewer) into
  this texture's palette numbers, which `tim-palette-map` prints.

## Battle character art (`battle_texture` module)

The party's battle skins (body, face, weapon and armour, one block per equipment variant) are in
the player battle files (PROT 863..866) as headerless 4bpp blocks:
`[u16 clut_x][u16 clut_n][BGR555 run][4bpp pixels]`, with the geometry in the loader's static rect
table. Neither TIM catalog finds any row in those four entries, so this module addresses them by
`--entry` + `--battle-slot` (a record index, or `header0`/`header1`).

Two things differ from `tim-replace`:

- The limit is the slot allocation. The descriptor chain `offset[i+1] == offset[i] + size[i]`
  fixes every later record, so the edited record must recompress into `size - 4`. Retail leaves a
  median of a few hundred spare bytes and as few as 2, so a refusal that names the excess is a
  normal result.
- A block holds several palettes (usually 32 or 48 entries, one palette per recolour variant). A
  replacement rewrites the pixels and only the palette it was exported through. Entries are
  matched as the runtime samples them, after the STP bit is applied, and an unchanged slot keeps
  its stored bytes, so an unedited round trip writes nothing.

The CLI loop is `tim-list --tier battle` -> `tim-export --battle-slot`
-> edit -> `tim-replace --battle-slot` (`--clut N` picks the palette).
Format reference:
[`docs/formats/battle-data-pack.md`](../formats/battle-data-pack.md#the-upload-block-is-not-a-tim).

## Monster battle skins (`monster_texture` module)

Every enemy and boss has one 4bpp page inside its LZS-compressed slot of the monster archive (PROT
867), as a bare `[15 x 16 BGR555][w*h/2 bytes]` pool. Counts, addressing and the two rules below
are explained on the [content page](randomizer/content-art.md#monster-pages).

- Palettes are not rewritten. A replacement maps each texel to the colours its own region already
  holds, exactly, or to the nearest one with `quantize`.
- A polygon picks its palette with its CBA column, so `export_page` decodes through
  [`MonsterPage::ownership`](../../crates/actor-formats/README.md#monster_archive) and leaves
  unused texels transparent.

The limit is the fixed `0x14000` archive slot; an excess is reported with its byte count and
nothing is written.

## Save-slot portraits (`save_icon` module)

Replaces one of the 16x16 character faces that the save screen draws and that the memory-card
block icon is cut from. It is separate from `tim-replace` because each tile of the sheet has its
own palette, and because a tile is stored as 16 eight-byte runs 128 bytes apart, so one
replacement is 17 small same-size writes.

The commands are `save-icon-list`, `save-icon-export` (16x16 PNG) and `save-icon-replace`. Fifteen
slots are offered; tile 15 is blank padding that no code selects, and `replace_slot` refuses it.
The encoder starts from the tile's existing palette, so re-encoding an unmodified portrait
reproduces the disc bytes. Format reference: [`save-icon.md`](../formats/save-icon.md).

## Translation packs

`translation` module and the `legaia-patcher translate` subcommands (`export` / `init` / `strip` /
`merge` / `stats` / `diff-disc` / `lift-official` / `fit-report` / `space` / `coverage` /
`import`). The workflow and the pack schema are on the [translation pages](translation/index.md).

### Export and packs

`export` writes every cataloged string into an editable YAML pack: the SCUS name pools (items,
item types, spells, Tactical Arts, accessory passives, new-game party names) and the
`0x1F`-segment dialog (scene-bundle MANs, plus the raw carriers: v12 event-script prescripts and
the streaming-MAN dungeon scenes).

It reads the build from `SYSTEM.CNF` (`legaia_translate::build`). The USA disc exports every
section, a PAL disc its dialog and monster names, and the Japanese disc its dialog, whose
count-led Shift-JIS lines (`legaia_translate::sjis`) decode to Unicode and re-encode byte-exact.
The Japanese export is for reading only, since `import` refuses that disc. `translate coverage`
(`legaia_translate::coverage`) measures the export against the script walk per scene ([measuring
coverage](translation/index.md#measuring-coverage)); disc-gated oracle
`crates/patcher/tests/translation_export_coverage_real.rs` (`LEGAIA_DISC_BIN`,
`LEGAIA_DISC_BIN_JP`, `LEGAIA_DISC_BIN_PAL`).

A working pack carries `source:`, the game's own text, and is gitignored. `translate strip` drops
the source and leaves `key -> translation`, which holds no original script and can be committed;
the `site/lang/*.yaml` packs are of this kind. Their byte budgets are checked against the disc at
import. `translate init --resume` makes a working pack from a shipped one, `--chunk` splits a pack
for parallel work and `merge` joins the parts.

### Import

`import` applies the filled `translation:` fields in place. Untranslated entries stay
byte-identical, and a character outside the retail ASCII glyph set is an error for that entry.
When a string is longer than the original:

| String | What happens |
|---|---|
| any SCUS string | uses the 4-byte-alignment padding after it |
| a pointer-table name | moves into room that the other names give up (`legaia_translate::name_pool`) |
| `ui_menu` / `system_text` | moves, with every `lui` pair, pointer word and `$gp` form that reaches it rewritten (`legaia_translate::code_refs`, `legaia_translate::code_strings`) |
| a monster name | its record grows |
| dialog | segments are padded to their exact framing; if the scene overflows its LZS footprint, its longest lines are rolled back one at a time |

Accents follow the pack's `accents:` header (`legaia_translate::accents`), which
`translate import --accents` overrides. `strict` reports each accented character, `fold` writes
its ASCII form, and `font` writes an accent font, built at patch time from the disc's own letters
(`legaia_font::accent_font`), into the dialog font TIM and the SCUS width table
([`dialog-font.md`](../formats/dialog-font.md#the-accent-font)). `stats` and `space --pack` list
every character that will not draw as typed. Disc-gated oracle
`crates/patcher/tests/translation_accent_font_real.rs`.

### Growing scenes

`translate import --allow-relayout` lets a scene MAN whose dialog does not fit grow by whole
sectors. It is meant for the official PAL localizations, whose dialog is longer than the USA
sectors allow, and imports them byte for byte. The full-ISO relayout
(`DiscPatcher::grow_prot_entries` -> `psx_iso::relayout`) grows the PROT entry, shifts the later
sub-assets and rewrites their `scene_asset_table` offsets, shifts the PROT-relative internal TOC,
and updates every ISO9660 / PVD LBA reference. The PROT index space is preserved, so the
randomizer's edits still resolve. The image grows, so the result is an `--output` image and not a
`--patch` ([`pal-localizations.md`](pal-localizations.md)).

The streaming dungeon scenes (`raw:` keys, an uncompressed MAN at the head of a
`MAN / MES / MOVE / VDF` chunk stream) grow through `legaia_translate::stream_man`. The MAN chunk
is relocated with the scene-MAN rewriter and given a new header, the later chunks shift unchanged,
and the entry grows into its own sector slack or, with `--allow-relayout`, by whole sectors. The
limit is the loader's `0x62C00`-byte asset arena; the importer keeps 64 KiB free under it for the
VDF morph scratch window at the arena's top.

### Space report

`translate space --input DISC [--pack P] [--section S] [--allow-relayout] [--scene PROT] [--json]
[--verbose]` shows how much room each translatable string has and what uses it
(`legaia_translate::space`, JSON schema `legaia-space-v1` in the module docs). The output is keys
and numbers only.

With a disc alone it lists:

- The room per category (`items`, `monster_names`, `place_names`, `ui_menu`, `system_text`):
  carrier, addressing, growable strings, free and spare bytes, and competing mods, with the
  movable and pinned strings per code image.
- The SCUS name regions with the bytes English uses in each, which names may move, and why the
  rest may not.
- Each monster record's room and growth limit, the fixed `ui_menu` / `system_text` pools, every
  scene MAN's compressed footprint against its size on the disc, and the streaming dungeon scenes'
  sector slack.

With a pack it runs `import` on an in-memory copy and adds the encoded length and outcome per key
(`in_place`, `moved`, `grown`, `relocated`, `relayout`, or the skip class), the free bytes left
per region, and per scene the recompressed size, the overflow before rollback, the rolled-back
keys, whether the relocator refused it, and the sectors that `--allow-relayout` would add.

The numbers come from the importer's own code. `import_pack_phase` records what it measures and
decides in `ImportReport::trace` (`ImportTrace`), and the report reads that. The scene planner
(`import::plan_scene_man`) and the SCUS pass (`import::apply_scus_work`) can also be called
separately, for the translation editor. `space::scene_fit` re-plans one scene without writing
(milliseconds for most scenes, under a second for a scene that rolls back many lines), and
`space::NameFitter` runs the SCUS pass over a copy of the executable, because one name's room
depends on where all the others go. `crates/patcher/tests/translation_space_real.rs` checks the
predicted outcome of every filled key, and every scene's rolled-back set, against a real import of
the same pack.

## Orchestration (`apply`)

The entry points that the CLI calls. Most features have a read-only collector and a randomize
entry that returns an `*ApplyReport`.

| Feature | Read-only | Writes | Report and notes |
|---|---|---|---|
| Drops | `current_drops` | `apply_drop_plan` / `randomize_drops` | `DropApplyReport`, with any slot too tight to re-pack |
| Equipment drops | - | `inject_equipment_bonus_drop` | two `SCUS_942.54` edits |
| Run-away EXP | - | `inject_flee_exp` | an overlay detour and a `SCUS_942.54` routine |
| Enemy HP bars | - | `inject_enemy_hp_bar` | five edits over unreferenced routines; no shared region used |
| Enemy ally (charm) | - | `inject_enemy_ally` | always includes the `charm_fix` guard |
| Shiny Seru | - | `inject_shiny_seru` | nine hooks; placement checked by `assert_not_in_tables` |
| Shops | `current_shops` | `randomize_shops` | `ShopApplyReport`; `apply_item_price_edits` first prices the chest-found equipment |
| Casino | `current_casino` | `randomize_casino` | |
| Encounters | - | `randomize_encounters` / `randomize_encounters_scoped` / `randomize_encounters_full` | `EncounterApplyReport`; takes the `unused_enemies` ids for the `Random` pool |
| Chests | - | `randomize_chests` | `ChestApplyReport`; takes the `keep_static` ids, which stay in place |
| Steals | `current_steals` | `randomize_steals` | `StealApplyReport` |
| Arts | `current_arts` | `randomize_arts` | `ArtsApplyReport` |
| Doors | `current_doors` | `randomize_doors` | `DoorApplyReport`; takes a `DoorCoupling` |
| House doors | `current_house_doors` | `randomize_house_doors` | `HouseDoorApplyReport`; shuffle only |
| Starting items | `current_starting_items` | `randomize_starting_items` | `StartingItemsApplyReport` |
| Starting level | `current_starting_level` | `apply_starting_level` | `StartingLevelReport` |
| Name injection | - | `inject_seru_bell_name` | names the unnamed accessory |

## Door coupling

`Decoupled` uses the variable-length relocation, so any destination can go to any door, and a
scene that overflows on rebuild is skipped. `Coupled` pairs doors in both directions and only
exchanges names of equal length, so no scene can overflow; a door without a matching partner keeps
its destination and is reported as `unpaired`. The full rules are on the [navigation
page](randomizer/navigation.md#coupling).

## PPF output (`ppf`)

PPF 3.0 patch writer.

- `diff_runs` finds the byte runs that differ between the original and the patched image.
- `write_ppf3` serializes them.
- `apply_ppf3` replays a patch (used by the round-trip test).

The PPF is the file to share. It holds only the changed bytes.

## CLI (`legaia-patcher`)

The commands and every option are on the [CLI page](randomizer/cli.md). `translate stats` /
`translate import` summarize skipped entries per reason, and `--verbose` prints each one.

### Probe helpers

Two read-only commands serve the PCSX-Redux probes:

- `scus-pokes --patched P --baseline B` prints `0xADDR:0xWORD` RAM pokes for every SCUS word where
  a patched disc differs from its baseline. They are needed because a save state carries the old
  resident SCUS ([pcsx-redux-automation.md](pcsx-redux-automation.md)).
- `delilas-pokes [--custom-items]` prints the Delilas dome's SCUS-side edits in the same
  `LEGAIA_POKES` form.

## How an edit reaches the disc

An offset relative to a PROT entry maps to the PROT.DAT offset
`start_lba[entry] * 2048 + offset_in_entry`, which `psx_iso::write::patch_file_logical` turns into
physical-sector writes with EDC/ECC re-encoded. Every edit is same-size and in place, so no LBA,
TOC or directory record moves. The exception is `--allow-relayout` (`randomize` with
`--equip-owner`, `translate import`), which grows entries by whole sectors and lays the disc out
again, and so writes an image but no PPF.

## Tests

The synthetic tests run in CI. They cover planner determinism, that a shuffle preserves the
multiset, generator stability, `set_drop`, the PPF diff / write / apply round trip, and a patch
round trip through a hand-built Mode 2 disc with a PROT TOC in the real format.

The disc-gated tests apply a feature to a copy of the disc in memory and decode the result again.
Each checks that only the intended bytes change, that every touched sector stays EDC/ECC-valid and
that a fixed seed gives the same bytes. Beyond that:

| Test subject | Also checked |
|---|---|
| monster drops | a full-archive shuffle written to a PPF reproduces the patched image |
| encounters | every patched scene MAN keeps its counts and id multiset, ids stay in the pool, and scripted formations (Tetsu, …) stay byte-identical |
| solo-strong pass | a World-scope random run has strong groups (a monster ≥ 2× the area's native average) without it and none with it |
| chests | the sites' offsets do not move and the item multiset is preserved |
| equipment drop | `SCUS_942.54` carries the detour, the routine (which replays the displaced pair and returns) and the id table; the build guard refuses a changed hook site or a routine region that is not all zero |
| run-away EXP | the real disc's hook site holds the expected pair, the overlay carries the detour and the executable the routine; the guard refuses an unknown layout |
| shops and casino | the Variety Store and its 10 ids are found, and shuffles preserve the items, counts and prize set |
| item prices | the 13 chest-equipment items get their prices, the sellable pool has no quest ids, and a `Random` shop pass stocks only priced items |
| equipment bonuses | each slot category keeps its set of tuples, and every row's other bytes stay identical |
| equip masks | each category keeps its set of masks, no other byte changes, no row in use becomes unequippable, and the pass combines with the stat pass |

```bash
cargo test -p legaia-patcher                                   # synthetic only
LEGAIA_DISC_BIN="/path/to/Legend of Legaia (USA).bin" \
    cargo test -p legaia-patcher                               # + disc-gated
```

The patched image is never written to disk by the tests; it lives only in
memory. A patched `.bin` contains Sony data and must never be committed.
