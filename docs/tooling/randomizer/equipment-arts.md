# Randomizer: equipment, Arts and AP

Part of [the randomizer / disc patcher](../randomizer.md): equipment stats, equip masks, weapon specialty, the equipment editor, Arts combos and power, Super Arts and AP.

## Equipment

### Equipment stat bonuses

`--equip-bonus` redistributes the stat bonuses that equipment gives. `Shuffle` permutes them
within each slot category and `Random` draws each from its category's pool, so a weapon's stats
only go to another weapon and armor to armor.

The bonuses are in the static `SCUS_942.54` equipment bonus table (`DAT_80074F68`, 8-byte rows;
see [equipment-table.md](../../formats/equipment-table.md)):

| Bytes | Content | Edited by |
|---|---|---|
| `+0..+4` | the five-stat bonus `[INT, ATK, UDF, LDF, SPD]` | `--equip-bonus` |
| `+5` | accessory passive | - |
| `+6` | equip-character mask | `--equip-mask`, `--equip-owner` |
| `+7` | slot type (body / head / weapon / footwear, plus the Genesis Tree set's bit) | - |

The pass edits rows and not item ids, because several items can share one row and an edit per item
would change a shared row twice (`equip_stats::items_for_rows` maps rows to the ids that reach
them). Rows that no equippable item uses are left alone, so a meaningless row never reaches a real
item. So are the rows of the [Ra-Seru stages](../../formats/equipment-table.md#ra-seru-stages):
Meta, Terra and Ozma have weapon-type rows but are not gear, and their attack is their growth
(`EquipStatTable::redealable_rows`). The edit is a same-size in-place SCUS patch. `legaia-patcher equip-bonuses` lists the table
by slot category, with the items that use each row.

### Equip mask (who can equip what)

`--equip-mask` randomizes who can wear each piece of gear: the `+6` mask of the same table (`1`
Vahn, `2` Noa, `4` Gala, `7` any). It writes only that byte, so it combines with the stat pass.

The masks move within a slot category (`+7 & 0x60`). `Shuffle` keeps each category's set of masks,
so every character can equip as many weapons, body pieces, head pieces and footwear as in retail.
`Random` draws each row's mask from its category's pool. Like the stat pass, it edits rows and
skips those that no equippable item uses; otherwise an unused row could give a real item a zero
mask, which nobody could equip. It skips the Ra-Seru stages' rows too. A stage holding a dealt mask
would leave its character one weapon short, since nobody can equip a stage.

The engine reads the same byte (`legaia_engine_menus::equipment::DiscEquipInfo::can_equip`), so a
patched disc changes each character's equip picker there too. `legaia-patcher equip-bonuses` lists
the current mask (`V/N/G` / `any`) beside each row. The pass runs after the [equipment
editor](#equipment-editor-command-costs-and-equip-owners), so a mask set by `--equip-owner` joins
the pool it redistributes. In the browser patcher it is Who can equip what, beside the stat-bonus
control.

### Weapon specialty

`--weapon-specialty` (a toggle) changes which weapon class each character favors. In retail Vahn
favors blades, Noa claws, and Gala clubs and axes. A weapon outside the favored class makes that
character's arm command cost more AP in an arts combo, so fewer commands fit. The cost is not
computed from the class at runtime. It is one byte per character and weapon in the player battle
file, at the weapon section's `decoded_section[+0x04]` (swing record) `+0x74`: favored `0x1E`,
off-class `0x2A` ([arts command gauge](../../subsystems/arts-command-gauge.md)).

The pass assigns the three favored families (`{blade, claw, club}`) to the three characters by a
seeded permutation, so each class keeps one specialist. It then walks each player file (`0863`
Vahn / `0864` Noa / `0865` Gala), decompresses every weapon section, rewrites the arm-cost byte
and recompresses the section in place. A section too tight to re-pack would be skipped and
reported; every retail one re-packs. The Astral Sword and gear without a class are never changed,
so the Astral Sword always has the high cost. `legaia-patcher weapon-specialty` shows each
character's current favored class.

### Equipment editor (command costs and equip owners)

Two manual edits change the same bytes as the specialty shuffle and the equip-mask shuffle, for
modders who want a specific result such as a cheaper Astral Sword, axes for Noa at the favored
price, or Gala's boots for everyone. Neither takes a seed.

```bash
legaia-patcher randomize --input disc.bin --output out.bin \
  --swing-cost Vahn:0xBA=30 \
  --swing-cost Noa:0x2E=30,Noa:0x31=42 \
  --swing-cost Vahn:0x09=36,Gala:0x5E:up=42,Gala:feet:up=42 \
  --equip-owner 0xBA=any,0x63=any
```

#### Command cost

`--swing-cost CHAR:ITEM[:up]=COST` (repeatable, comma-separated) sets what one press of an arts
command costs.

| Part | Values |
|---|---|
| `CHAR` | `Vahn` / `Noa` / `Gala`, or `V` / `N` / `G`, or `0..2` |
| `ITEM` | an item id, decimal or `0xHH`, or one of the default records below |
| `:up` | footwear only: the Up command instead of Down |
| `COST` | the AP that one press charges, which is also the command pennant's width plus 6 |

Retail weapon costs are 30 favored, 42 off-class and 54 far off-class; every Ra-Seru and footwear
record ships at 30. The minimum is 24. The pennant is a text window `cost - 6` pixels wide, and
its label (`High` / `Arms` / `RaSeru` / `Low`) is condensed to fit. On an emulator sweep the label
is clean from 30 up, readable down to 24 and illegible below that, and at 7 the pennant is 1 pixel
wide ([arts-command-gauge.md](../../subsystems/arts-command-gauge.md#how-the-gauge-consumes-it)).

Each command takes its cost from the equipment section that fills it in that character's player
battle file (`section[+0x04]` swing record `+0x74`):

| Command | Section |
|---|---|
| Left | section 2: the weapon for Vahn and Gala, the Ra-Seru arm for Noa |
| Right | section 3: the Ra-Seru arm for Vahn and Gala, the weapon for Noa |
| Down | footwear, the record at `+0x04` |
| Up | footwear, a second record at `+0x08`, addressed with `:up` (`Gala:0x5E:up=42`) |

Body and head gear price nothing. The same item has a separate cost per character, so each edit
names one. If the character's file has no section for the item, or `:up` is used on anything but
footwear, the edit is reported as `no section` and skipped. Such an item uses the section's
default record, as does an empty slot, and that record can be set by name: `default` (or `fist` /
`unarmed`) for the weapon section, `raseru` for the Ra-Seru section, and `feet` (or `barefoot`)
with `feet:up` for footwear, for example `Noa:default=42` or `Gala:feet:up=36`.

The section is decompressed, rewritten and recompressed in place; one that does not fit is
reported and left alone. The edit runs after `--weapon-specialty` and overrides it.

#### Equip owner

`--equip-owner ITEM=OWNERS` (repeatable) sets who can equip an item. `OWNERS` is any set of the
letters `V` `N` `G`, or `any`, or `none`. It rewrites the low three bits of the item's `+6` mask,
which the equip screen checks for every slot: weapon, body, head and footwear. Items that share a
bonus row change together, and the report names them.

A new owner also needs a battle model for the item. The model comes from a per-item record in each
character's own player file, and the retail files only hold records for the items their character
can equip. Without one, the new owner gets the section's default record at battle load: the bare
hand, and the default record's cost for a weapon or footwear
([example](../../subsystems/arts-command-gauge.md#if-the-astral-sword-is-forced-onto-another-character)).

For a weapon, the patcher copies the model across ([format
detail](../../formats/battle-data-pack.md#carrying-a-weapon-into-another-characters-file)):

1. It cuts the weapon's primitives out of the donor file's record, with the same cut that the
   equipment viewer uses.
2. It fits them to the new owner's grip. The three skeletons' hand frames differ by up to a right
   angle; the transform is calibrated per weapon class from the weapons that both files hold.
3. It places them on the new owner's own bare arm and swing records, with the donor's texture tile
   and palettes on the owner's section columns.
4. It keeps the donor weapon's arm cost, so the Astral Sword costs 54 for Noa too unless
   `--swing-cost Noa:0xBA=…` changes it.

Ra-Seru level forms, body, head and footwear are never copied, because such a section is the
donor's whole re-sculpted limb. The new owner gets the default record, and the report names every
such pair of character and item with the cost it pays. `--no-model-transplant` keeps the default
look for weapons too.

#### Room for copied models

The copied record is appended to the owner's weapon section. The retail player files fill their
footprints completely, so the patcher finds room in this order:

1. It re-packs the three files with the optimal LZS parse, which saves a few sectors each, and
   moves the boundaries between PROT entries 863..865. The total footprint and the index space
   stay the same. This is enough for one or two weapons.
2. It moves the records to the `DMY.DAT` annex, the 18,000-sector developer-fixture file at the
   end of the disc that no retail code loads. The rebuilt file's header, with the descriptor
   table, stays in its PROT entry, and its whole slot region is written into `DMY.DAT` with the
   table's offsets displaced to reach it. The loader streams a player file by those offsets alone
   (a fixed 16-sector prologue from the entry's TOC start, then a forward seek per selected slot)
   and discards the entry's TOC span, so it reads the records normally
   ([detail](../../formats/battle-data-pack.md#parking-the-records-in-dmydat)). There is room for
   every weapon on every character. A marker in `DMY.DAT`'s last sector lets a second patch of the
   same disc allocate past the first.
3. If the annex is missing or full, the CLI's `--allow-relayout` grows the target entries with a
   whole-disc relayout. This needs `--output`, cannot produce a PPF, and is not available in the
   browser.

The first two keep the image size and still produce a PPF. If none applies, the model is left out,
the owner gets the default record, and the report says
`no room in the player files or the DMY.DAT annex`.

#### Listing the current values

`legaia-patcher equipment --input disc.bin` lists every equippable item with its owners, attack
bonus and the cost in each character's file (`L30` / `R42` / `D30/U30`, the command letter and its
cost; `-` where the file has no section), plus the three default records per character.

The ROM-patcher page's Equipment group shows the same table from the user's disc: the default
records first, a number box per command per character, an owner checkbox per character, and a dash
where a character cannot equip the item. Ticking an owner shows either a highlighted cost box at
the donor's price (the model will be copied) or `-> N`, the default cost that applies. The page
sends the same option strings as the CLI.

Disc-gated oracle: `crates/patcher/tests/equipment_edit_real.rs` (round trip
off the patched image for weapon, Ra-Seru, footwear Up and default records,
Noa's section-3 keying, the fall-through report, EDC/ECC validity,
idempotence).

## Arts and AP

### Arts button combos

`--arts shuffle|random` gives each art a new button combo. Each combo is stored in two places, and
both must change together; with only the menu copy edited, the old combo still fires the art
([art-data.md](../../formats/art-data.md)):

- The matcher, which fires the art, reads the per-character art records at RAM
  `0x80160EFC`/`0x80176998`/`0x8018BA54`. The combo is the `1=L,2=R,3=D,4=U` byte run at record
  `+0`, on a fixed `0xD0` stride. The records load from `record0` of each character's player-data
  file (Vahn `PROT 0863`, Noa `0864`, Gala `0865`). `randomize_arts` decompresses `record0`,
  rewrites each art's combo bytes in place (found by a clean-start search limited to the `0xD0`
  grid; arts with several records, such as Noa's 3-level Hurricane Kick, get all of them) and
  recompresses it into the original footprint.
- The menu arrows are the `+8` glyph string of the SCUS `DAT_80075EC4` arts-name table, rewritten
  in place to the same combo.

Each art keeps its number of inputs, and each character's combos stay unique. The menu strings are
shared between characters (Vahn's Cyclone and Noa's Swan Driver share one `D U U U` string), so
`apply::randomize_arts` assigns new combos per distinct string within each length class. `Shuffle`
reassigns existing combos of the same length, which adds no new input ambiguity; `Random` writes
new ones of the same length. Each character's Miracle Art (`0xFF09` marker) is left alone.
`legaia-patcher arts` lists the current combos.

### Arts damage power

`--arts-power COMBO=VALUE` sets the damage of one Tactical Art, chosen by its combo (`RDLDL` is
Vahn's Burning Flare). `VALUE` is a power tier `0x0C..=0x1F`, or `0` to disable the art's hits.

Each art's 1-4 per-strike power bytes are at `+0x24` of the same `0xD0`-stride `record0` art
record that holds its [combo](#arts-button-combos); the move-power table covers special attacks
only. A power byte is a tier: `mult = [12,18,20,22,28][(v-0xC)%5]`, defence facet
`(v-0xC)%10 < 5 ? UDF : LDF`. The offset is traced back from the arts damage kernel `FUN_801EC3E4`
and byte-validated against every art in the three player files ([art-data.md § Damage power
byte](../../formats/art-data.md#damage-power-byte---pinned-to-record0-0x24)).

`apply::set_arts_power` decompresses that character's `record0`, sets every active power byte of
the matched record to `VALUE` and recompresses it to fit. The hit count is kept: an unused strike
slot stays unused, and an art with no damage byte, such as Gala's Biron Rage, is skipped. A combo
shared between characters (for example `UDU`) edits the matching art in each file. The menu does
not show the power, so there is no second copy to update. `legaia-patcher arts` lists every art's
combo, AP and power tiers. Module
[`legaia_arts_patch::arts_power`](../../../crates/arts-patch/src/arts_power.rs); disc oracle
`crates/patcher/tests/arts_power_real.rs`.

In the browser patcher this option and the AP override below are the "Tactical-Art overrides"
picker: choose an art by name, then a per-hit damage tier or "no damage". A note under the row
names any art that shares the combo and is edited too. The `combo=value` syntax is available on
the same page as an advanced input.

### Super Art damage power

`--super-art-power NAME=VALUE` does the same for a Super Art, chosen by name, for example
`--super-art-power "Tri-Somersault"=0x1A`. It takes the same tiers (`0x0C..=0x1F`, or `0` to
disable the hits) and sets every active per-strike byte with the hit count kept. The edit is a
same-size change to `record0`. Module
[`legaia_arts_patch::super_art_power`](../../../crates/arts-patch/src/super_art_power.rs); disc
oracle `crates/patcher/tests/super_art_power_real.rs`.

In the browser, the fifteen Super Arts are in the "Tactical-Art overrides" picker, in a
`... - Super Arts` group per character. The damage control works as for other arts. The AP control
is disabled and reads "Paid by the chain arts", and the row names the chain arts with a button
that adds a picker row for each (see [Super Art AP](#super-art-ap)). The advanced `name=value`
text field merges with the picker rows.

Super Arts have their own option because the keys that the other options use do not exist for
them. A Super Art is not entered as a combo: it is a find/replace over the finished action queue
(`FUN_801EF9E4`), and its record has no combo run at `+0`. It has no row in the SCUS arts-name
table `DAT_80075EC4` either, which holds 45 records, 15 per character.

<a id="where-a-super-arts-ap-actually-lives"></a>

#### Super Art AP

A Super Art has no AP cost of its own. Performing one still spends AP, all of it charged by the
chain arts that trigger it: every art in its Find string must be known and paid for (trigger
condition 2 in [art-data.md](../../formats/art-data.md)), and the Super itself consumes nothing
(condition 3; see
[arts-command-gauge.md](../../subsystems/arts-command-gauge.md#what-an-art-costs-in-ap)).

Retail computes an art's cost as `multiplier x command_count`, with the multiplier taken from the
art's position in its character's arts list, and a Super Art has no position there. The `+2` AP
byte in the arts-name table is a display copy with a single reader (the status-panel renderer
`FUN_801D33D8`). The disc therefore holds no Super Art cost for `--arts-ap-grant` /
`--arts-ap-cost` to change.

To make a Super Art cheaper or dearer to perform, change the cost of its chain arts.
Tri-Somersault fires on Somersault > Cyclone > Somersault, which on the retail disc are `UDU` at
18 AP and `DUUU` at 24 AP:

```bash
legaia-patcher randomize --input DISC.bin \
  --arts-ap-cost Vahn:UDU=6 --arts-ap-cost Vahn:DUUU=6   # cheaper Tri-Somersault setup
```

`legaia-patcher arts` prints each Super Art's trigger chain and each regular art's combo. In the
browser picker, the + Add rows for those arts button on a Super Art row adds a row for each chain
art, preset to "Costs AP".

##### Record addressing

The `0xD0`-stride art array in a decoded `record0` is indexed by action constant: the record for
constant `c` is at `base + (c - 0x10) * 0xD0`. Each Super Art's finisher constant is the
`finisher` field of `legaia_art::SuperArt`, so the address is computed. The record's `+0x10` name
field holds the Super Art's English name for all fifteen, and the editor only writes when the name
matches, so it changes nothing on an unrecognized build. The mapping is documented at [art-data.md
§ Art records are indexed by action
constant](../../formats/art-data.md#art-records-are-indexed-by-action-constant).

`legaia-patcher arts` lists each character's Super Arts under its regular
arts, with the finisher constant, the current power tiers, and the chain of named
arts that triggers it.

### Show Super Arts on the in-battle move list

`--show-super-arts` lists a character's Super Arts on the Tactical-Arts list the
Triangle button opens in battle, and on the pause menu's Status Moves page.
Retail lists them nowhere. A row appears once that Super Art has been
performed, sits in AP order among the regular arts, and carries the name, the
chain's AP cost and the arrows to type.

It cannot be combined with `--shiny-seru`, the arts AP overrides, `--oscillating-ap`,
`--super-arts-pack` or `--delilas-challenge`, because they use the same injected-code regions.

<a id="the-injected-code-arena-budget"></a>
The sizes are in the [arena budget](../randomizer-internals.md#the-injected-code-arena-budget),
and the hook is described under
[internals](../randomizer-internals.md#show-super-arts-on-the-in-battle-move-list).

### Super Arts Pack (by ZetaPhoenix)

`--super-arts-pack` installs the Super Arts Pack, a community mod by ZetaPhoenix. Each character
gains five Super Arts on top of the retail five. Each has its own name banner, hit count and
animation, and is triggered by its own arts chain in the same way as a retail Super Art:

| | Added Super Arts |
|---|---|
| Vahn | Ultra Elbow, Somersault Duo, Searing Rush, Criss-Cross, Blazing Typhoon |
| Noa | Double Lizard, Falcon Talons, Chilling Smash, Zephyr Swipes, Grand Maelstrom |
| Gala | Ground Pound, Storm Kick, System Shock, Skyvolt Knee, Raging Bull |

The author's block and hook words are installed byte-for-byte, with his name-banner fix. The
option cannot be combined with `--shiny-seru`, `--show-super-arts`, the arts AP overrides or
`--delilas-challenge`. What the block holds, how it reaches RAM and which words are edited:
[internals](../randomizer-internals.md#super-arts-pack-by-zetaphoenix).

### Arts AP override

`--arts-ap-grant [CHARACTER:]COMBO=AMOUNT` makes a Tactical Art grant `AMOUNT` AP instead of
costing it, up to the normal cap of 100, and lets it be used at any AP level.
`--arts-ap-cost [CHARACTER:]COMBO=AMOUNT` sets what the art costs (`1..=100`) in place of the
value retail computes, and rewrites the art's AP number in the menu to match. Both apply per
character and arts row, can be repeated or comma-separated, do not affect enemies, and cannot be
combined with `--shiny-seru`.

```bash
legaia-patcher randomize --input DISC.bin --arts-ap-grant Vahn:RDLDL=10   # Burning Flare grants 10 AP
legaia-patcher randomize --input DISC.bin --arts-ap-cost  Vahn:RDLDL=5    # ... or costs a flat 5
```

Hook design: [internals](../randomizer-internals.md#arts-ap-override) and
[arts-command-gauge.md](../../subsystems/arts-command-gauge.md#arts-ap-override-hook).

### Spirit AP

`--spirit-ap AP` sets how much AP the Spirit command adds to the battle AP gauge, the 0..100 gauge
that Super and Miracle Arts spend. Retail adds 32. `0` leaves only Spirit's guard boost, `100`
fills the gauge in one press, and a negative value makes Spirit drain it. Range `-100..=100`.
Patched site: [internals](../randomizer-internals.md#spirit-ap).

### Enemy-damage AP

`--damage-ap AP` sets how much AP an actor gains when it is damaged, as AP per 100% of max HP
lost. Retail is 100: a hit for a quarter of max HP gives 25, and every damaging hit gives at least
1. With `0`, damage gives no AP; `200` fills the gauge twice as fast; a negative value makes being
hit drain it, down to zero. Range `-200..=200`. Patched sites:
[internals](../randomizer-internals.md#enemy-damage-ap).

<a id="the-signed-accrual-tail"></a>
Negative values of both options need a floor at zero that retail does not have; see [the signed
accrual tail](../randomizer-internals.md#the-signed-accrual-tail).

### Oscillating AP costs

`--oscillating-ap [DAMAGE_PCT]` puts every Tactical Art on one of two sides at random at the start
of every battle:

| Side | AP | Damage |
|---|---|---|
| cost | retail: needs and spends its computed cost | 100% |
| grant | usable at any AP level; adds the AP it would have cost (up to 100) | `DAMAGE_PCT`% (default 20) |

The draw is per art and per battle. Enemies are not affected, and the in-battle arts list shows a
grant-side art as `0` AP. The option cannot be combined with any other feature that uses the
injected-code regions. Hook design: [internals](../randomizer-internals.md#oscillating-ap-costs).
