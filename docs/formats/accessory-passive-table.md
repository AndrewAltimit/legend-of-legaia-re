# Accessory passive-effect table

The static data behind every accessory's ("Goods") passive effect - max-HP/MP
percent boosts, stat percent boosts, status-nullify guards, elemental guards,
AP / encounter / loot / escape modifiers. It completes the item-data triple:
the [item property table](item-table.md) (`DAT_80074368`) routes an id's `+1`
subtype byte either to the [equip stat-bonus table](equipment-table.md)
(`kind == 1`) or to the [item-effect descriptor table](item-effect-table.md)
(`kind == 2`), and the index of the **passive effect** is stored as a third field in those
same two records.

There is **no separate per-accessory effect record**. The static side is a
64-slot passive-effect index space (`0x00..=0x3F`): one index = one
effect, and an equipped item's index becomes a **bit position** in the
per-character ability bitfield. The accessory's index is the descriptor's
`+3` byte; consumable rows have `0x41` (`'A'`) there, which is the **no-passive
sentinel**. Likewise the equip record's
`+5` byte is the equipment-side index slot, carrying the sentinel `0x40` on
every retail row.

## Indexing

From the stat aggregator `FUN_80042558` (event-driven, not per-frame, static
`SCUS_942.54`), which walks the eight equipment-slot bytes at char record
`+0x196` of each of the three character records `0x80084708 + k*0x414`:

```text
// FUN_80042558
0x800425EC  char[+0xF4..+0x103] = 0                      // four sw zero
0x80042620  id   = char[+0x196 + slot]                    // slot 0..7, loop at 0x8004270C
0x80042638  kind = item_table[id].byte(+0)                // 0x80074368 + id*0xC
0x80042640  kind == 1: index = equip_bonus[sub].byte(+5)  // 0x80074F68 + sub*8
0x800426B0  kind == 2: index = descriptor[sub].byte(+3)   // 0x800752C0 + sub*4
0x80042664  index < 0x40 (sltiu):
0x80042684      char[+0xF4 + (index>>5)*4] |= 1 << (index & 0x1F)   // sllv / or / sw
0x80042D38  global[0..3] |= char[+0xF4..+0x103]           // 0x80074358
0x80042D8C  k < 3 -> next record (+0x414)                  // no active-member test
```

The loop has no party-membership test: the record of a member who has left the party is
still rebuilt and still ORed into the global mask, so a party-wide passive on an absent
member's accessory stays active.

- `char +0xF4..+0x103` is the per-character 4×u32 **ability bitfield** (the
  word the MP-cost ability bits `0x10`/`0x20` = indices `0x04`/`0x05` live
  in - see `engine-battle-vm::battle_formulas::mp_cost_after_ability_bits`).
- The aggregator then ORs all three records' bitfields into the **global**
  4×u32 mask at `DAT_80074358..0x80074368` (bit-tested by `FUN_800431D0`). Party-wide
  passives are read from this mask.
- Index `>= 0x40` grants nothing. Retail data: every equip-bonus row carries
  `+5 = 0x40` (no equipment grants a passive, so the `kind == 1` path has no effect)
  and every consumable descriptor carries `+3 = 0x41`. Only accessory and quest-item
  descriptor rows contain usable indices.

The same gate (`descriptor +3`, `< 0x40`) is read by the menu overlay's Goods
detail panel `FUN_801D0F1C` (`ghidra/scripts/funcs/overlay_menu_801d0f1c.txt`)
and the static description resolver `FUN_80034250`
(`ghidra/scripts/funcs/80034250.txt`) to fetch the display text below.

The battle damage finisher `FUN_801ddb30`
(`ghidra/scripts/funcs/overlay_battle_action_801ddb30.txt`) consumes the
bitfield's first two words (`+0xF4`/`+0xF8`) directly as the party defender's
elemental-resist / spirit words: its per-element ladder tests bit
`0x1D + attacker_element` (the contiguous elemental-guard band below, so
elements 0..=2 land in `+0xF4` bits 29..31 and elements 3..=6 in `+0xF8` bits
0..3), `+0xF8 & 0x10` is the All-Guard (`0x24`) 3/4-scale gate, and
`+0xF8 & 0x100`/`0x200` (AP Boost 1/2, `0x28`/`0x29`) accelerate the
defender's spirit-gauge fill. Engine mirror:
`engine-battle-vm::battle_formulas::DefenderResist` +
`engine-core World::defender_resist`. See
[battle-formulas](../subsystems/battle-formulas.md).

## Passive name/description table (`0x8007625C`)

A static 64-record table gives each index its menu name, effect description,
and scope:

| | |
|---|---|
| Record base | `0x8007625C` (file `0x66A5C`) |
| Stride | `0xC` bytes |
| Record count | `0x40` (indices `0x00..=0x3F`) |

| Offset | Type | Field |
|---|---|---|
| `+0` | u32 | **scope**: `1` = party-wide (one wearer benefits the whole party), `0` = wearer-only |
| `+4` | u32 | pointer to the effect **name** string (e.g. `"HP Boost 1"`) |
| `+8` | u32 | pointer to the effect **description** string (e.g. `"Increase max HP 10%"`; `0x7C` `'|'` is the line break) |

Party-wide scope is set on exactly indices `0x30..=0x37` and `0x3B..=0x3F`
(the battle-end / encounter / escape modifiers).

## Status-guard clear masks

Seven of the indices are **status guards**, and the meaning of each battle status-flag bit
is known from the routine that applies them. `FUN_8004CE2C`
(`ghidra/scripts/funcs/8004ce2c.txt`, `0x8004CEF4..0x8004CFF8`) reads the
wearer's ability bitfield word at char `+0xF4` once per guard and, for each
set bit, ANDs a fixed mask into the battle actor's status word `+0x16E` -
mirroring the result into the display record's `+0x6F6` in the same
instruction pair. Each mask clears the status bits the guard protects against:

| Index | Name | AND mask | Bits cleared | Ailment |
|---:|---|---|---|---|
| `0x16` | Poison Guard 1 | `0xFFFE` | `0x0001` | Venom |
| `0x17` | Poison Guard 2 | `0xFFFC` | `0x0003` | Venom + Toxic |
| `0x18` | Rot Guard | `0xFF87` | `0x0078` | Rot (three limb bits + one unused) |
| `0x19` | Curse Guard | `0xEFFF` | `0x1000` | Curse |
| `0x1A` | Stone Guard | `0xFFFB` | `0x0004` | Stone |
| `0x1B` | Numb Guard | `0xFBFF` | `0x0400` | Numb |
| `0x1C` | Master Guard | `0xE380` | `0x1C7F` | every ailment |

Master Guard's mask, `0x1C7F`, is the union of the six above plus `0x0800`, a condition
that has no guard of its own. The game treats these bits as the ailments.
Notably it does not clear `0x0380`, the AI-delegation group Rage
(`0x2D`) sets. Rage is a passive, so a full cure does not remove it.

The `0x2A` Maximum AP row lands in the same routine's second word
(`+0xF8` bit `0x400`, index 42) and writes `0x64` to the actor's `+0x170`
gauge on every battle frame for a living wearer, which identifies that offset as the 0..100 AP gauge. Port: `World::tick_battle_passive_sweep`.

Bit assignments, priorities and the HUD element each drives are in
[`save-record.md`](save-record.md#0x12e-is-the-battle-status-word) and
mirrored at `engine-battle-vm::status_effects::display_flags`.

## The 64 passive indices

Names/descriptions are the on-disc strings; the index assignments are
byte-verified against the curated [gamedata](../reference/gamedata.md)
accessory table (`accessory_passives_vs_disc`).

| Index | Name | Effect | Items |
|---|---|---|---|
| `0x00` | HP Boost 1 | max HP +10% | Life Ring, Mei's Pendant |
| `0x01` | HP Boost 2 | max HP +25% | Life Armband, Minea's Ring |
| `0x02` | MP Boost 1 | max MP +10% | Magic Ring, Yuma's Ring |
| `0x03` | MP Boost 2 | max MP +25% | Magic Armband |
| `0x04` | MP Used Down 1 | consume 25% less MP | Spirit Jewel |
| `0x05` | MP Used Down 2 | consume 50% less MP | Spirit Talisman |
| `0x06` | ATK Boost | ATK +20% | Power Ring |
| `0x07` | UDF Boost | UDF +20% | Scarlet Jewel |
| `0x08` | LDF Boost | LDF +20% | Azure Jewel |
| `0x09` | UDF & LDF Boost | both +20% | Guardian Ring |
| `0x0A` | SPD Boost | SPD +20% | Speed Ring |
| `0x0B` | INT Boost | INT +20% | Wisdom Ring, Star Pearl |
| `0x0C` | AGL Boost | AGL +20% | Vitality Ring |
| `0x0D` | Attack x2 | attack twice in a row | War God Icon |
| `0x0E` | Guard Attack | penetrate enemy defense | Unholy Icon |
| `0x0F` | Counterattack | counter at a fixed rate | Warrior Icon |
| `0x10` | Steal Attack | steal items and attack | Evil God Icon |
| `0x11` | First Attack | first turn in battle | Speed Chain |
| `0x12` | Last Attack | last turn in battle | Slowness Chain |
| `0x13` | Bull's Eye | hit rate up | Target Chain |
| `0x14` | Shield Boost | block rate up | Defender Chain |
| `0x15` | Zero Defense | neither side can block | Guardian Chain |
| `0x16` | Poison Guard 1 | nullify venom | Cure Amulet |
| `0x17` | Poison Guard 2 | nullify venom + toxin | Pure Amulet |
| `0x18` | Rot Guard | nullify rot | Forest Amulet |
| `0x19` | Curse Guard | nullify curse | Magic Amulet |
| `0x1A` | Stone Guard | nullify stone | Stone Amulet |
| `0x1B` | Numb Guard | nullify numb | Nature Amulet |
| `0x1C` | Master Guard | nullify all status | Wonder Amulet |
| `0x1D` | Earth Guard | Earth defense up | Earth Jewel, Earth Egg, Earth Talisman |
| `0x1E` | Water Guard | Water defense up | Deep Sea Jewel, Water Egg, Water Talisman |
| `0x1F` | Fire Guard | Fire defense up | Burning Jewel |
| `0x20` | Wind Guard | Wind defense up | Tempest Jewel |
| `0x21` | Thunder Guard | Thunder defense up | Madlight Jewel, Ra-Seru Egg |
| `0x22` | Light Guard | Light defense up | Luminous Jewel, Light Egg, Light Talisman |
| `0x23` | Dark Guard | Dark defense up | Ebony Jewel, Dark Stone, Dark Talisman |
| `0x24` | All Guard | defense vs all elements | Rainbow Jewel |
| `0x25` | HP After | recover HP each turn | Life Grail |
| `0x26` | MP After | recover MP each turn | Magic Grail |
| `0x27` | Final Heal | full revive on death | Lost Grail |
| `0x28` | AP Boost 1 | AP accrual +10% | Mettle Ring, Zalan's Crown |
| `0x29` | AP Boost 2 | AP accrual +25% | Mettle Armband, Seru Flame |
| `0x2A` | Maximum AP | AP stays at 100 | Mettle Goblet, Fire Droplet |
| `0x2B` | AP Used Down | consume 50% less AP | Mettle Gem |
| `0x2C` | Arts Power | arts power up | War Soul |
| `0x2D` | Rage | unpredictable behavior | Evil Medallion |
| `0x2E` | Magic Boost | Seru catch roll +30 percentage points (the killing-blow absorb roll in `FUN_801EC3E4` reads ability word `+0xF8` bit `0x4000` and adds a flat `0x1E` to the monster's catch byte before the d100) | Ivory Book |
| `0x2F` | EXP Boost | XP after battle up | Crimson Book |
| `0x30` | Gold Boost† | gold +25% after battle | Golden Book |
| `0x31` | Items Up† | item drop rate up | Bronze Book |
| `0x32` | First Draw† | allies attack first more | Golden Compass |
| `0x33` | Ambush Down† | ambush rate down | Silver Compass |
| `0x34` | Escape Boost† | escape rate up | Chicken Heart |
| `0x35` | Safe Escape† | defense up while escaping | Chicken Safe |
| `0x36` | No Escape† | enemies can't escape | Chicken Guard |
| `0x37` | Great Escape† | assured escape (non-boss) | Chicken King |
| `0x38` | HP Walk | recover HP while walking | Life Source |
| `0x39` | MP Walk | recover MP while walking | Magic Source |
| `0x3A` | AP Walk | gain AP while walking | Mettle Source |
| `0x3B` | High Encounter† | encounter rate up | Bad Luck Bell, Nemesis Gem |
| `0x3C` | Low Encounter† | encounter rate down | Good Luck Bell, Evil Talisman |
| `0x3D` | Seru Encounter† | encounter Seru only | (unused item id `0xFD`) |
| `0x3E` | (Point Get)† | shop points worth 10% of price | - (see below) |
| `0x3F` | (Secret Buy)† | buy secret items | - (see below) |

† = party-wide scope (`+0 = 1`).

Quest items share indices with their purchasable twins (Mei's Pendant = Life
Ring, Minea's Ring = Life Armband, each Egg / Talisman = the matching Jewel) -
which is what first exposed the index space: the talisman descriptor rows
carry the same `+3` byte as the jewels'.

Indices `0x3E`/`0x3F` have populated description records, but the Point Card
(`0xFE`) / Platinum Card (`0xFF`) descriptor rows carry the `0x41` sentinel -
the cards are special-cased by item id (the menu's Goods panel branches on
`id == 0xFE` to render the points balance; see
`overlay_menu_801d0f1c.txt`), so these two indices are display-text-only.

<a id="stat-boost-magnitudes-pinned-from-fun_80042558"></a>

## Stat-boost magnitudes (`FUN_80042558`)

The percent stat boosts (`0x00..=0x0C`) are applied **inline** by the
aggregator when it rebuilds the effective stat block from the base stats;
there is no magnitude table. Per index: `+10%` = `base/10`, `+25%` =
`base>>2`, `+20%` = `base/5`, added to the copied base, then capped
(HP `9999`, AGL `0x118` = 280, others `999`):

```text
char +0x104 (eff max HP) = +0x11C (base) [+ base/10 | + base>>2]
char +0x108 (eff max MP) = +0x11E (base) [+ base/10 | + base>>2]
char +0x110..+0x11B (AGL,ATK,UDF,LDF,SPD,INT) = +0x122..+0x12D [+ base/5]
```

The remaining indices are point-of-use flags: each consumer tests the
bitfield bit where the mechanic lives (MP cost at cast time - battle overlay
`0x801E3D0C`; the [steal table](steal-table.md) for Steal Attack; status /
elemental guards in the battle damage path; encounter rate in the field step
roll; loot in the battle-end reward resolver `FUN_8004E568`). The two escape
bits are consumer-pinned in the run roll `FUN_801E791C` (battle-action state
`0x64`): `0x34` Escape Boost scales the party's escape roll x1.5 and `0x37`
Great Escape forces the roll compare to a tie (the escape succeeds unless the scripted
no-escape flag `ctx+0x287` is set, as in boss fights); both count only for *living*
wearers. See
[battle-action](../subsystems/battle-action-helpers.md#the-escape-roll-fun_801e791c).

### Talisman spell grants (same function)

A separate branch of `FUN_80042558` checks the equip slots for specific **item
ids** (not passive indices) and grants/revokes battle spells: the five
Talismans `0x72..=0x76` grant the summon spells `0x9A/0x9B/0x9C/0x9D/0x99`
(Palma / Mule / Horn / Jedo / Juggernaut), and the top-tier Ra-Seru weapons
`0x09/0x11/0x19` grant `0x9E/0x9F/0xA0`. The spell-slot list is maintained at
`char +0x13D` via `FUN_800432BC` / `FUN_80042DBC`. So a Talisman is "guard
passive by index + summon by id" - the curated `summon_seru` class refers to this branch
and not to a passive index. Port: `legaia_save::CharacterRecord::sync_equipment_summons`.

## Provenance + parser

`legaia_game_tables::accessory_passive::AccessoryPassiveTable::from_scus` resolves
the property / descriptor / equip-bonus index bytes and the `0x8007625C`
records from a `SCUS_942.54` image (`t_addr -> file-offset` map, identical to
the [item-name table](item-table.md) resolver); `stat_boosts(index)` mirrors
the aggregator arithmetic and `bit_location(index)` the bitfield placement.
The disc-gated `accessory_passive_real` test pins the per-item indices, the
table text, the scope flags, and the retail equip `+5` sentinel invariant;
`legaia-gamedata`'s `accessory_passives_vs_disc` cross-validates every
curated accessory effect class against its decoded index. CLI:
`asset accessory-passive <SCUS> [--json]`.

## Engine consumers

The engine reads the table through
`legaia_engine_battle::accessory_passives::AccessoryPassives` (item id →
passive index + party-wide scope flags, built from the same parse at boot).
`World::refresh_party_ability_bits` is the port of the aggregator's bitfield
pass: each party member's record `+0xF4` field is rebuilt from the eight
equipment slots, all members OR into the engine's global-mask mirror
(`World::party.party_ability_mask`, bit-tested by `World::party_has_ability` - the
`FUN_800431D0` port), and the record's word 0 feeds the one MP-cost kernel
(`spells::caster_mp_cost`, over `MpCostModifier::from_ability_flags`), so an equipped
MP-saver cuts the cast cost by a half or a quarter both on the field Magic screen and in
battle. Retail runs both through `FUN_80035394`
([battle-formulas.md](../subsystems/battle-formulas.md#field-casts-pay-the-same-discounted-price)). The percent stat boosts apply inside
`compute_battle_stats_with_passives` (percent of the **base** stat window,
truncating division, retail clamp block) and the max-HP boost is applied to the live
battle actor in `World::seed_party_battle_stats`. The global mask is not part of the saved
data (it is outside the save block's live-state window), so a load (`World::load_full`, both play hosts' card and LGSF paths) rebuilds
it from the loaded equipment. Without this it would be empty until the next battle entry.
The field code that reads it (the encounter-rate modifiers, the passive-ability badge
column) uses the loaded accessories immediately. Disc-gated coverage:
`engine-core/tests/accessory_passives_disc.rs`.

## See also

- [Item property / name table](item-table.md) - the shared table this indexes through.
- [Item-effect descriptor table](item-effect-table.md) - the `+3` byte lives in its records.
- [Equipment stat-bonus table](equipment-table.md) - the `+5` byte lives in its records (sentinel-only in retail).
- [Steal table](steal-table.md) - what Steal Attack (`0x10`, Evil God Icon) steals.
- [`reference/gamedata.md`](../reference/gamedata.md) - curated accessory effects (the validation ground truth).
