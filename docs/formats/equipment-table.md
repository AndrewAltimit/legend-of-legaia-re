# Equipment stat-bonus table

A static `SCUS_942.54` table giving every equippable item (weapon / body armor /
head accessory / footwear) its passive stat bonuses, the characters that can
equip it, and its slot. It is the equipment analogue of the
[item-effect descriptor table](item-effect-table.md): both hang off the shared
[item property table](item-table.md) (`DAT_80074368`) and are reached through
the item's `+1` byte, which is overloaded per `kind` (effect subtype for
consumables, bonus-table index for equipment).

## Indexing

From the equip-effect aggregator `FUN_801CF650` (menu overlay, PROT 0899),
which walks a character's first five equipment slots and sums their bonuses
into the equip-screen preview:

```text
// FUN_801CF650
0x801CF6A4  id = char[+0x196 + slot]              // 0x80084140 + idx*0x414 + 0x75E; slot 0..4
0x801CF6AC  id == 0 -> next slot
0x801CF6C0  kind = item_table[id].byte(+0)        // 0x80074368 + id*0xC
0x801CF6C8  kind != 1 -> next slot
0x801CF6D0  record = 0x80074F68 + item_table[id].byte(+1) * 8
0x801CF6E0  record[+0..+4] add into the accumulators at 0x801EF09C / 08C / 090 / 094 / 098
0x801CF744  slti a2,5 -> loop
```

The three accessory slots (`+0x19B..+0x19D`) are not summed here: a
`kind == 1` item in one would not reach the preview. Retail accessories have `kind == 2`,
so this has no effect.

## Record layout (8 bytes, stride `0x8`)

| | |
|---|---|
| Record base | `DAT_80074F68` (file `0x65768`) |
| Stride | `0x8` bytes |
| Index | item property `+1` byte (per equippable id) |

| Offset | Type | Field |
|---|---|---|
| `+0` | u8 | **intelligence** (`INT`) bonus (head accessories set it) |
| `+1` | u8 | **attack** bonus (weapons' only field; boots also add a small amount) |
| `+2` | u8 | **upper-body defence** (`UDF`) bonus (body armor + head accessories) |
| `+3` | u8 | **lower-body defence** (`LDF`) bonus (body armor + boots) |
| `+4` | u8 | **speed** (`SPD`) bonus (only boots/shoes set it) |
| `+5` | u8 | **passive-effect index** slot - `0x40` (the no-passive value) on every retail row; the `kind == 1` arm of the passive aggregator `FUN_80042558` reads it (see [accessory-passive-table.md](accessory-passive-table.md)) |
| `+6` | u8 | **equip character mask**: bit `1` Vahn/Meta, `2` Noa/Terra, `4` Gala/Ozma; `7` = any |
| `+7` | u8 | **slot type** (`& 0x60`: `0x00` body, `0x20` head, `0x40` weapon, `0x60` footwear) + bit `0x01` = the [Genesis Tree set](#ra-seru-stages) |

<a id="which-stat-each-04-byte-targets"></a>

### Bonus byte targets

The five accumulators the aggregator sums into are pre-loaded from the active
character record by `FUN_801CF5D0`
(`ghidra/scripts/funcs/overlay_shop_save_801cf5d0.txt`) before the equipment
bytes are added. Reading those record load offsets pins each byte's stat target.
The aggregator's record base is `0x80084140 + idx*0x414`; the live character
record is `0x80084708 + idx*0x414` (i.e. `+0x5C8` further), whose live-stat
block is `(AGL, ATK, UDF, LDF, SPD, INT)` at `+0x110..+0x11B` (pinned in
`legaia_save` by the "Max AGL / Max ATK / ..." GameShark cheats):

```text
equip +0  ->  DAT_801EF09C  <- record +0x6E2  =  char +0x11A  =  INT
equip +1  ->  DAT_801EF08C  <- record +0x6DA  =  char +0x112  =  ATK
equip +2  ->  DAT_801EF090  <- record +0x6DC  =  char +0x114  =  UDF
equip +3  ->  DAT_801EF094  <- record +0x6DE  =  char +0x116  =  LDF
equip +4  ->  DAT_801EF098  <- record +0x6E0  =  char +0x118  =  SPD
```

Equipment therefore modifies ATK / UDF / LDF / SPD / INT and never AGL (the AGL
accumulator `DAT_801EF088` takes no equipment add). `+0`/`+4` are unrelated: `+0` is the INT bonus (head gear), `+4` is the SPD
bonus (footwear).

<a id="the-five-adds-in-instruction-order"></a>

### Stat sums in instruction order

`FUN_801CF650` walks five equipment slots (`a2 = 0..4`, bounded by
`slti v0,a2,0x5`), gates each on the item-table kind byte being `1`, and then
performs exactly five `lbu` / `lw` / `addu` / `sw` add-backs. Taken straight from
the instruction stream (`overlay_menu_801cf650.txt`; `overlay_shop_save_*` is
byte-identical, which is what rules out a VA-aliasing mix-up):

```text
801cf6c0  lbu v1,0x0(a0)   ->  sw 0x1c(a1)    equip +0  ->  record +0x6E2  INT
801cf6f0  lbu v1,0x1(a0)   ->  sw 0x0c(a1)    equip +1  ->  record +0x6DA  ATK
801cf704  lbu v1,0x2(a0)   ->  sw 0x10(a1)    equip +2  ->  record +0x6DC  UDF
801cf718  lbu v1,0x3(a0)   ->  sw 0x14(a1)    equip +3  ->  record +0x6DE  LDF
801cf72c  lbu v1,0x4(a0)   ->  sw 0x18(a1)    equip +4  ->  record +0x6E0  SPD
```

The `equip +0` byte is added to the last accumulator, while `+1..+4` go to consecutive ones. The decompiled C shows the five adds as one regular sequence, which hides this. A reader who assumes that order gets every stat wrong by one position.

There is no store to `0x8(a1)` anywhere in the function's 68 instructions,
which is the positive form of the "never AGL" claim above rather than an
absence-of-evidence argument.

<a id="what-is-pinned-vs-best-effort"></a>

### Confidence by field

All five `+0..+4` stat *targets* are **pinned** from the accumulator ->
record-offset mapping above. The curated gamedata carries every record's five
magnitudes (`int`, `atk`, `udf`, `ldf`, `spd` on armour; `attack` on weapons),
its `+6` wearer mask and its `+7` slot, and `crates/gamedata/tests/equip_slots_vs_disc.rs`
checks all of them against the disc for every weapon and armour piece. The `+7` slot byte separates weapons, body armour, head
gear and footwear. Bit `0x01` is the Genesis Tree set's flag.

Boots and shoes spread bonuses across `+1` (`ATK`), `+3` (`LDF`) and `+4`
(`SPD`), and helmets across `+0` (`INT`) and `+2` (`UDF`). The walkthroughs list
"two defense numbers" for each piece, which for a boot are `+1` and `+3` and for
a helmet `+2` and `+0` - the byte positions here are the ground truth, and the
curated table follows them.

## Provenance + parser

`legaia_game_tables::equip_stats::EquipStatTable::from_scus` resolves the property +
bonus tables from a `SCUS_942.54` image at runtime (`t_addr -> file-offset` map,
identical to the [item-name table](item-table.md) resolver). The disc-gated
`equip_stats_real` test checks the attack / defense bytes, equip masks, and slot types
against the real executable and the curated gamedata.

`EquipBonus::equips_party_slot(party_slot)` maps a party slot (`0` Vahn, `1`
Noa, `2` Gala) to the mask bit `1 << party_slot`, matching the retail equip-screen check
(`a3 = 1 << char_index`).

## Engine consumption

`legaia_engine_menus::equipment::DiscEquipInfo` takes the `+6` character mask and the `+7`
slot category from the parsed table, keyed by real item ids: `can_equip(id, party_slot)`
tells whether a character can equip the item, `category(id)`
returns the disc slot category. The equip session
(`legaia_engine_menus::equip_session::EquipSession::new_with_restrictions`)
filters each character's per-slot item list on it - a Vahn-only weapon no longer
appears in Noa's weapon picker. For the four UI slots that match one `+7` category (weapon
/ body armor / helmet / boots) the list is also filtered by category; the
helmet/ring/accessory/hand-guard slots all map to the disc "head" category (see below), so they are mask-gated only. The disc-gated
`equip_modifiers_disc::disc_equip_restrictions_gate_equip_session_item_list`
test runs all of these steps on the real executable.

Slot model (resolved): the four `+7` categories *are* Legaia's four
armour/weapon equip slots - there is no missing "8-slot" disambiguation. Cross-
referencing the parsed table against the curated [gamedata](../reference/gamedata.md)
by item name pins it exactly:

| `+7` category | gamedata slot | count (disc = gamedata) | example items |
|---|---|---|---|
| `0x40` Weapon | weapon | 50: 25 Ra-Seru stage rows and 25 weapon rows | Survival Knife, Mace |
| `0x00` Body | armor | **20 = 20** | (every body armour) |
| `0x20` Head | helmet | **15 = 15** | Warrior Seal, Royal Crown, Ra-Seru Helmet |
| `0x60` Footwear | shoes | **16 = 16** | (every greave / shoe) |

The disc "Head" bucket is *exactly* the 15 gamedata helmets (Legaia's
seals / clips / crowns / bands / earring / helmet / plume), not a helmet +
accessory mix - so there is no "helmet vs. ring vs. accessory" collision to
resolve. Weapon is the only category that does not match one to one, because half
of its ids are [Ra-Seru stages](#ra-seru-stages), which are not weapons. **None of the 77
accessories ("Goods") appear in this table at all**. They are a separate system, and the
`+7` byte does not classify them. The accessory
system is resolved in [accessory-passive-table.md](accessory-passive-table.md):
accessories are `kind == 2` items whose descriptor `+3` byte indexes the
64-slot passive-effect space. The disc-gated `legaia-gamedata` test `equip_slots_vs_disc`
checks these categories.

## Ra-Seru stages

Meta, Terra and Ozma are item ids, one per growth stage, and their rows here have
the weapon slot type and their owner's mask. They are not weapons, and they are never in
the bag.

| Character | Stages | Ids | Byte of the [record](save-record.md) |
|---|---|---|---|
| Vahn | Ra-Seru Meta `$1..$9` | `0x01..=0x09` | `+0x199` |
| Noa | Ra-Seru Terra `$1..$8` | `0x0A..=0x11` (`0x12` is a blank row) | `+0x198` |
| Gala | Ra-Seru Ozma `$1..$7` | `0x13..=0x19` | `+0x199` |

A stage is stored in the character's own Ra-Seru byte (`0x8007B424`), beside the weapon
byte (`0x8007B42C`). Only scripts write it, with field op `0x3B`. The menus have no
row for the byte. The shop's buy list skips every id below `0x1A` (`0x80030E28` and
`0x80030EA0` in `FUN_80030628`), and the Status screen prints a stage as a level
(`0x801D3524..0x801D35C8`).

Each Genesis Tree raises every Ra-Seru in the party by one:

| Tree | Scene | Meta, Terra, Ozma |
|---|---|---|
| 1 | `town0b` | `01` |
| 2 | `rikuroa` | `02`, `0A` (Terra joins) |
| 3 | `vozz` | `03`, `0B`, `13` (Ozma joins) |
| 4 | `teien` | `04`, `0C`, `14` |
| 5 | `retona` | `05`, `0D`, `15` |
| 6 | `korb3` | `06`, `0E`, `16` |
| 7 | `bubu1` | `07`, `0F`, `17` |
| 8 | `noaru` | `08`, `10`, `18` |

The last stages `09`, `11` and `19` come from three optional late visits, to `korb3`,
`rikuroa` and `vozz`, and each teaches its summon
([where the final form is written](../reference/glitches/summons-and-jette.md#where-the-final-form-is-written)).
Ozma is gone for the length of Gala's dream (`urudre3`), and all three are gone in the
epilogue and the endings.

### The scene picker's party

A scene picked on its own gives Vahn, Noa and Gala the stages the story has reached
when it first enters that scene (`ra_seru::first_visit_stages`,
`World::fit_picker_ra_seru`), the tree in the scene itself not counted. The table is
read off retail playthrough saves: the stages held in the scene, and the earliest save
with a story flag only that scene writes. Picking another scene moves the stages with
it; doors, saves and a New Game do not. The rest of the party is the picker's starter
set: level 1, no spells, no accessories. Each Boss Rush fight takes its scene's stages
the same way.

Three things can be mistaken for a stage but belong to ordinary equipment:

- Id `0x1A` is Vahn Fist (ATK 11, 500 G), his first weapon.
- Bit `0x01` of `+7` marks the Genesis Tree set: Ra-Seru Blade (`0x1B`), Fangs
  (`0x1F`), Club (`0x21`) and the Ra-Seru armour, head gear and footwear. No stage
  has it.
- The weapon slot type does not identify a stage: retail's candidate filter would list a
  stage as a weapon if one were in the bag.

`legaia_game_tables::ra_seru` implements the rule: `is_stage`, `stage_owner`,
`weapon_byte`, `ra_seru_byte` and the story order above. Every pool, list and writer asks it. Disc-gated
`ra_seru_stage_real` (`crates/patcher`) pins the ids, the script writes and the
pools. `ra_seru_home_library` (`crates/parity`) checks every retail state and card
save in the library: each stage on its owner's byte, none in a bag.

<a id="the-5-byte-has-two-readers-and-both-find-the-sentinel"></a>

## The `+5` byte

Besides the passive aggregator, the menu overlay's item-detail renderer
`FUN_801D5AE8` (shop window 39, the sell list's panel) reads the byte directly:
at `0x801D5C90..0x801D5CA0` it takes the item property record's `+0` class byte,
and on class `1` does `sll v0,a0,0x3; addu v0,v0,v1; lbu a0,0x5(v0)` with
`v1 = 0x80074F68` - the same stride-8 record the item's `+1` bonus index
selects - then bounds the result with `slti ...,0x40` at `0x801D5CC4` before
indexing the passive name / description table at `0x8007625C`. Class `2` takes
the item-effect record's `+3` instead.

The byte belongs to the bonus row. Several item ids resolve to one row, so a table keyed by item id repeats values. Because
every retail row has `0x40`, the class-`1` branch of that code never produces a passive on
an unmodified disc. Every passive line that window 39 prints comes from the class-`2`
branch.
The disc-gated `equip_stats_real` test checks that every parsed row has `0x40` in this
column.

Parser side: `legaia_game_tables::equip_stats::EquipBonus::passive_index` /
`has_passive`, mirrored row-keyed at
`legaia_engine_menus::equipment::DiscEquipInfo::row_passive_index`.

## See also

- [Item property / name table](item-table.md) - the shared table this indexes through.
- [Item-effect descriptor table](item-effect-table.md) - the consumable sibling reached through the same `+1` byte.
- [Accessory passive-effect table](accessory-passive-table.md) - the passive index space the `+5` byte feeds (sentinel-only in retail).
- [`reference/gamedata.md`](../reference/gamedata.md) - curated weapon/armor/accessory stat tables.
