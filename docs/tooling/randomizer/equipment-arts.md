# Randomizer: equipment, Arts and AP

Part of [the randomizer / disc patcher](../randomizer.md): equipment stats, equip masks, weapon specialty, the equipment editor, Arts combos and power, Super Arts and AP.

## Equipment

### Equipment stat bonuses

`--equip-bonus` redistributes the passive stat tuples on the static
`SCUS_942.54` equipment bonus table (`DAT_80074F68`, 8-byte rows; see
[equipment-table.md](../../formats/equipment-table.md)). Each row's `+0..+4` is the
five-stat bonus `[INT, ATK, UDF, LDF, SPD]`; `+5` the accessory passive, `+6` the
equip-character mask, `+7` the slot type (body / head / weapon / footwear, plus a
Ra-Seru bit). The pass moves only the `+0..+4` tuple, and only **within a slot
category** - a weapon's stats only ever land on another weapon, armor on armor -
so the mask, passive, and slot type stay welded to their row and the per-category
power budget is kept. `Shuffle` permutes each category's tuples (the per-category
multiset is preserved); `Random` draws each row's tuple from its category pool.

It edits bonus **rows**, not item ids: several items can share one record, so a
per-id rewrite would double-edit a shared row and corrupt its bonuses
(`equip_stats::items_for_rows` maps rows → the ids that reach them). Rows no
equippable item references are left untouched, so an unused/garbage row can never
hand a real item a junk tuple. The table is in `SCUS_942.54`, so the edit is a
same-size in-place SCUS patch. `legaia-patcher equip-bonuses` lists the table,
grouped by slot category, with the items that reference each row.

### Equip mask (who can equip what)

`--equip-mask` randomizes the `+6` equip-character mask of that same bonus table
(`1` Vahn, `2` Noa, `4` Gala, `7` = any) - **who** can wear each piece of gear.
It moves only the `+6` byte, disjoint from the stat pass, so the two compose: run
both and a shuffled-stat sword also lands on a shuffled owner. The reassignment is
**within a slot category** (`+7 & 0x60`), so `Shuffle` preserves each category's
mask multiset - a character keeps exactly the same *count* of equippable weapons /
body / head / footwear it had in retail (it can never be left with zero equippable
gear in a slot); `Random` draws each row's mask from its category pool. Like the
stat pass it edits bonus **rows** (not item ids) and skips rows no equippable item
references, so a garbage row can't hand a real item an unequippable (zero) mask.
The engine reads the same `+6` byte
(`legaia_engine_menus::equipment::DiscEquipInfo::can_equip`), so a patched disc
re-gates each character's equip picker. `legaia-patcher equip-bonuses` lists the
current mask (`V/N/G` / `any`) beside each row. The pass runs after the
[equipment editor](#equipment-editor-command-costs-and-equip-owners), so a named
`--equip-owner` mask joins the pool it redistributes. In the browser patcher it
is **Who can equip what**, beside the stat-bonus control.

### Weapon specialty

`--weapon-specialty` (a toggle, not a mode) reassigns which weapon **class** each
character favors. In retail, equipping a weapon outside a character's favored class
(Vahn blades, Noa claws, Gala clubs/axes) makes that character's **arm** command
cost more AP in an arts combo, so fewer commands fit. As the
[arts command gauge](../../subsystems/arts-command-gauge.md) doc traces, the cost is
not a runtime class comparison - it is a per-(character, weapon) byte baked into
the player battle file, at the weapon section's `decoded_section[+0x04]` (swing
record) `+0x74` (favored `0x1E` / off-class `0x2A`).

The pass permutes the three favored families (`{blade, claw, club}`) among the
three characters - a seeded bijection, so each class keeps exactly one specialist -
then walks each player file (`0863` Vahn / `0864` Noa / `0865` Gala) and, for every
weapon section, decompresses it, rewrites the arm-cost byte for the character's new
favored relationship, and re-compresses in place. The byte lives inside an LZS
stream, so this is the one feature that decompresses + re-compresses a section per
edit (a section too tight to re-pack is skipped and reported; in practice every one
re-packs). The Astral Sword and non-class gear carry no family and are never
touched, so the Astral Sword stays always-wide. `legaia-patcher weapon-specialty`
shows each character's current favored class.

### Equipment editor (command costs and equip owners)

Two manual, seedless edits over the same tables the specialty shuffle and
the equip-mask shuffle randomize, for modders who want a specific outcome -
"the Astral Sword should not be so costly to use", "let Noa use axes at the
favored price", "make the kicks wider", "let everyone equip the Ra-Seru
Blade and Gala's boots".

**Command cost** - `--swing-cost CHAR:ITEM[:up]=COST` (repeatable,
comma-separated). `CHAR` is `Vahn` / `Noa` / `Gala` (or `V` / `N` / `G`, or
`0..2`), `ITEM` an item id (decimal or `0xHH`), `COST` the byte the Arts gauge
reads for one press of the command that item prices: the AP the press charges
**and** the pennant width plus 6. Each of the four commands is priced by the
equipment section that fills it in that character's player battle file
(`section[+0x04]` swing record `+0x74`): section 2 prices Left and section 3
Right - the weapon and the Ra-Seru arm, in that order for Vahn and Gala and
the reverse for Noa, whose weapon is her Right - and the footwear section
prices Down from its `+0x04` record and Up from a second record at `+0x08`,
addressed with the `:up` suffix (`Gala:0x5E:up=42`). Body and head gear price
nothing. Retail weapon tiers are 30 favored / 42 off-class / 54 far off-class;
every Ra-Seru and footwear record ships at 30. The minimum is **24**: the
pennant is a text window `cost - 6` pixels wide and the command label
(`High` / `Arms` / `RaSeru` / `Low`) is condensed to fit it - legible down to
24, clean only from retail's 30 up, a smear of glyph fragments below that and
a 1-pixel sliver at 7 (measured on an emulator sweep; see
[arts-command-gauge.md](../../subsystems/arts-command-gauge.md#how-the-gauge-consumes-it)).
The same item is priced per character, so each edit names one. An
item the character's file has no section for (or `:up` on anything but
footwear) is reported (`no section`) and skipped - there is no byte to set;
what that character pays instead is the **section's default record**,
addressable in place of an item id: `default` (or `fist` / `unarmed`) for the
weapon section, `raseru` for the Ra-Seru section, `feet` (or `barefoot`) for
the footwear section with `feet:up` for its Up kick - e.g. `Noa:default=42`,
`Gala:feet:up=36`. One value per character per record, shared by every
unlisted item of that slot they equip and by the empty-slot swing. The
section is decompressed, rewritten and recompressed in place; a section that
does not fit is reported and left alone. Applied after `--weapon-specialty`,
so a named cost wins over the permutation.

**Equip owner** - `--equip-owner ITEM=OWNERS` (repeatable). `OWNERS` is any
set of the letters `V` `N` `G`, `any`, or `none`. Rewrites the low three bits
of the item's `+6` equip-character mask in the SCUS equipment stat-bonus
table, the byte the equip screen gates on - for every slot: weapon, body,
head, footwear. Several items can share one bonus row, in which case they
move together and the report says which.

A character's battle look for an item comes from a per-item record in their
own player file, and the retail files only carry records for the items their
character can equip, so an owner edit alone would leave the new owner on the
section's **default record** at battle load (the bare hand, and for a weapon
or footwear the default record's cost - see
[arts-command-gauge.md](../../subsystems/arts-command-gauge.md#if-the-astral-sword-is-forced-onto-another-character)).
For a **weapon**, the patcher instead **carries the model over**: the weapon's
primitives are cut out of the donor file's record with the same item-alone
cut the equipment viewer uses, re-seated into the new owner's own grip (the
three skeletons' hand frames differ by up to a right angle; the transform
is calibrated from the weapons both files carry, per weapon class - see
[battle-data-pack.md](../../formats/battle-data-pack.md#carrying-a-weapon-into-another-characters-file)),
seated on the new owner's own bare arm and
swing records, the donor's texture tile and palettes ride along on the
owner's section columns, and the record keeps the donor weapon's arm cost
(so the Astral Sword swings at 54 for Noa too until `--swing-cost Noa:0xBA=…`
says otherwise) - format detail in
[battle-data-pack.md](../../formats/battle-data-pack.md#carrying-a-weapon-into-another-characters-file).
The rebuilt record is appended to the owner's weapon section and the file
re-packed. Room is the constraint: the retail player files tile their
footprints exactly, so the patcher re-packs the three files with the optimal
LZS parse (a few sectors each) and **moves the boundaries between PROT
entries 863..865** - same total footprint, index space preserved, still a
PPF - which pays for one or two carried-over weapons. Past that the records
go to the **`DMY.DAT` annex**: the rebuilt file's header (with the
descriptor table) stays in its PROT entry and its whole slot region is
written into `DMY.DAT`, the 18,000-sector developer-fixture file at the end
of the disc that no retail code path loads, with the table's offsets
displaced to reach it. The loader streams a player file by those offsets
alone - a fixed 16-sector prologue from the entry's TOC start, then each
selected slot by a forward seek of its offset - and discards the entry's
TOC span, so nothing in retail notices where the records sit (detail in
[battle-data-pack.md](../../formats/battle-data-pack.md#parking-the-records-in-dmydat)).
Same-size image, still a PPF, room for every weapon on every character; a
bump marker in `DMY.DAT`'s last sector lets a second patch of the same disc
allocate past the first. Only when the annex is missing or full does the
CLI's `--allow-relayout` grow the target entries with a whole-disc relayout
(`--output` only, no PPF; the web patcher never relays out); without it the
model stays out and the report says so (`no room in the player files or
the DMY.DAT annex`), the owner falling through to the default record.
`--no-model-transplant` keeps the default-look behaviour on purpose. Ra-Seru level forms, body, head and
footwear are never carried over (a Ra-Seru arm or an armour section is the
donor's whole re-sculpted limb, not an item to seat); they fall through, and
the report names every such (character, item) pair with the cost it pays.

`legaia-patcher equipment --input disc.bin` lists every equippable item with
its owners, attack bonus, and the command cost each character's file carries
(`L30` / `R42` / `D30/U30` - the command letter and its cost; `-` where the
file has no section) plus the three default records per character. The
ROM-patcher page's **Equipment** group shows the same table read from the
user's disc - the default records on top, a number box per command per
character (two for footwear), an owner checkbox per character, a dash where
a character cannot equip the item, and once a box is ticked either a
highlighted cost box at the donor's price (the model will be carried over)
or `-> N` for the default cost that applies - and sends the identical token
lists.

```bash
legaia-patcher randomize --input disc.bin --output out.bin \
  --swing-cost Vahn:0xBA=30 \
  --swing-cost Noa:0x2E=30,Noa:0x31=42 \
  --swing-cost Vahn:0x09=36,Gala:0x5E:up=42,Gala:feet:up=42 \
  --equip-owner 0xBA=any,0x63=any
```

Disc-gated oracle: `crates/patcher/tests/equipment_edit_real.rs` (round trip
off the patched image for weapon, Ra-Seru, footwear Up and default records,
Noa's section-3 keying, the fall-through report, EDC/ECC validity,
idempotence).

## Arts and AP

### Arts button combos

Each art's combo lives in **two** files, and both must change together
(emulator playtests proved editing only the menu copy leaves the trigger on the
old combo - see [art-data.md](../../formats/art-data.md)):

- **The matcher** (what fires the art) reads the per-character art records at RAM
  `0x80160EFC`/`0x80176998`/`0x8018BA54`, where the combo is the `1=L,2=R,3=D,4=U`
  byte run at record `+0`, on a fixed `0xD0` stride. They load from each
  character's player-data file `record0` - Vahn `PROT 0863`, Noa `0864`, Gala
  `0865`. `randomize_arts` decompresses `record0`, rewrites each art's combo
  bytes in place (located by clean-start search filtered to the `0xD0` grid;
  multi-record arts like Noa's 3-level Hurricane Kick get all their records),
  and recompresses to fit the original footprint.
- **The display** is the SCUS `DAT_80075EC4` arts-name table `+8` glyph string
  (the menu arrows), rewritten in place to the same combo.

`apply::randomize_arts` (`--arts shuffle|random`) assigns each art a new combo
and writes it to both copies. Because the display glyph strings are
**deduplicated across characters** (Vahn's Cyclone and Noa's Swan Driver share
one `D U U U` string), the assignment is a permutation of the *distinct combo
strings'* contents within each length class - so each art keeps its **input
count** (a 4-input art stays 4 inputs) and each character's combos stay unique
(every character's arts map to distinct strings; a bijection keeps them
distinct). `Shuffle` reassigns existing same-length combos (no new input
ambiguity); `Random` writes fresh same-length combos. The per-character
**Miracle Art** (`0xFF09` marker) is left untouched. `legaia-patcher arts` lists
the current combos.

### Arts damage power

A party member's Tactical Art does **not** draw its damage from the move-power
table (that is special-attack-only). Each art's 1-4 per-strike **power bytes**
live at a fixed offset `+0x24` inside the same `0xD0`-stride `record0` art record
whose combo the [button-combo](#arts-button-combos) editor rewrites - pinned by
back-tracing the arts damage kernel `FUN_801EC3E4` and byte-validating every
art's tier across the three player files (see
[art-data.md § Damage power byte](../../formats/art-data.md#damage-power-byte---pinned-to-record0-0x24)).
A power byte is a tier: `mult = [12,18,20,22,28][(v-0xC)%5]`, defence facet
`(v-0xC)%10 < 5 ? UDF : LDF`; valid values are `0x0C..=0x1F`.

`apply::set_arts_power` (`--arts-power COMBO=VALUE`) targets an art by its input
combo (`RDLDL` = Vahn's Burning Flare), decompresses that character's `record0`,
and sets **every active** power byte of the matched record to `VALUE` (the hit
count is preserved - a non-hit slot is never promoted, and an art with no damage
byte, e.g. Gala's spirit-only Biron Rage, is skipped), then recompresses to fit.
`VALUE` is a power tier `0x0C..=0x1F` (lower = weaker, an "arts power-down") or
`0` to disable the art's hits. There is **no** second copy to sync (the power has
no menu display). A combo shared across characters (e.g. `UDU`) edits the
matching art in each file. `legaia-patcher arts` lists every art's combo, AP, and
current power tiers. Seedless targeted edit; no Sony bytes. Module
[`legaia_arts_patch::arts_power`](../../../crates/arts-patch/src/arts_power.rs); disc oracle
`crates/patcher/tests/arts_power_real.rs`. The web patcher exposes this (and the
AP override below) as a per-art picker - "Tactical-Art overrides": choose the art
by name, pick a per-hit damage tier or "no damage", and a note under the row
spells out any combo-sharing art the edit also reaches; the raw
`combo=value` syntax stays available on the same page as an advanced input.

### Super Art damage power

`--super-art-power NAME=VALUE` is the Super Art sibling of the knob above -
`--super-art-power "Tri-Somersault"=0x1A`. It takes the same power tier
(`0x0C..=0x1F`, or `0` to disable the hits), sets every active per-strike byte of
the named Super Art (hit count preserved), and is a same-size `record0` edit with
no display copy to sync. Module
[`legaia_arts_patch::super_art_power`](../../../crates/arts-patch/src/super_art_power.rs);
disc oracle `crates/patcher/tests/super_art_power_real.rs`. Browser: the fifteen
Super Arts are options in the "Tactical-Art overrides" **picker**, in a per-
character `... - Super Arts` group beside that character's regular arts. A Super
Art row's damage control behaves exactly like a regular row's; its AP control is
**disabled** and reads "Paid by the chain arts", and the row names that Super
Art's own chain arts with a button that adds a picker row for each - see
[Where a Super Art's AP actually lives](#where-a-super-arts-ap-actually-lives).
The advanced `name=value` text field remains as the CLI-syntax route and merges
with the picker rows.

**Why a Super Art needs its own knob.** Every other arts knob keys on something a
Super Art does not have. `--arts-power` and `--arts` address an art by its
**input combo**, and a Super Art is not entered as a combo at all - it is a
find/replace over the finished action queue (`FUN_801EF9E4`), so its record
carries no combo run at `+0`. `--arts-ap-grant` / `--arts-ap-cost` address an art
by its **row in the SCUS arts-name table** `DAT_80075EC4`, and that table holds
exactly 45 records - 15 per character - none of them a Super Art. And there is no
AP cost to override: retail charges the chain arts and the Super itself is free
(see [arts-command-gauge.md](../../subsystems/arts-command-gauge.md#what-an-art-costs-in-ap)).
Damage is the knob a Super Art has.

#### Where a Super Art's AP actually lives

"A Super Art has no AP cost" is true of the *record* and false of the
*experience*, and the tooling says both. Firing a Super does spend AP - all of
it charged to the **chain arts** that trigger it, which is exactly trigger
condition 2 in [art-data.md](../../formats/art-data.md): every art in the Find
string must already be known and paid for. Condition 3 is the other half - the
Super itself consumes nothing.

That split is structural, not an oversight. Retail computes an art's cost as
`multiplier x command_count` with the multiplier keyed on the art's position in
its character's arts list, and a Super Art has no position in that list. The
`+2` AP byte in the 45-record arts-name table is a display mirror with a single
reader (the status-panel renderer `FUN_801D33D8`), and no Super Art has a row
there either. So there is no per-Super number on the disc for `--arts-ap-grant`
/ `--arts-ap-cost` to key on - but the lever the player feels is real and is
already reachable: it is the chain arts, each of which *is* an arts-table row.

To make a Super Art cheaper or dearer to set up, target its chain arts by
combo. Tri-Somersault fires on Somersault > Cyclone > Somersault - `UDU` at 18
AP and `DUUU` at 24 AP on the retail disc - so:

```bash
legaia-patcher randomize --input DISC.bin \
  --arts-ap-cost Vahn:UDU=6 --arts-ap-cost Vahn:DUUU=6   # cheaper Tri-Somersault setup
```

(`legaia-patcher arts` prints each Super Art's trigger chain and each regular
art's combo.) The browser picker does this for you: a Super Art row names its
chain arts and its **+ Add rows for those arts** button drops a row for each,
pre-set to "Costs AP". No per-Super AP field is injected - making a Super Art
charge AP of its own would be a new mechanic, not a fix.

**How its record is addressed.** The `0xD0`-stride art array in a decoded
`record0` is indexed by **action constant**: the record for constant `c` is at
`base + (c - 0x10) * 0xD0`. Each Super Art's finisher constant is the `finisher`
field of `legaia_art::SuperArt`, so the address is derived rather than searched -
and it is self-checking, because the landed record's `+0x10` name field is the
Super Art's own English name for all fifteen. The editor returns a row only on a
name match, so an unrecognized build yields nothing instead of a wild write. The
constant-to-row mapping is documented at
[art-data.md § Art records are indexed by action constant](../../formats/art-data.md#art-records-are-indexed-by-action-constant).

`legaia-patcher arts` now lists each character's Super Arts under its regular
arts, with the finisher constant, the current power tiers, and the chain of named
arts that triggers it.

### Show Super Arts on the in-battle move list

`--show-super-arts` lists a character's Super Arts on the Tactical-Arts list the
Triangle button opens in battle, and on the pause menu's Status Moves page.
Retail lists them nowhere. A row appears once that Super Art has been
**performed**, sits in AP order among the regular arts, and carries the name, the
chain's AP cost and the arrows to type.

It is mutually exclusive with `--shiny-seru`, the arts AP overrides,
`--oscillating-ap`, `--super-arts-pack` and `--delilas-challenge`: they contend
for the same injected-code regions.
<a id="the-injected-code-arena-budget"></a>
Why the pair cannot fit is the
[arena budget](../randomizer-internals.md#the-injected-code-arena-budget); the hook
itself is described under
[internals](../randomizer-internals.md#show-super-arts-on-the-in-battle-move-list).

### Super Arts Pack (by ZetaPhoenix)

`--super-arts-pack` installs the **Super Arts Pack**, a community mod by
**ZetaPhoenix**. Each character gains **five Super Arts** on top of the retail
five, each with its own name banner, hit count and animation, triggered by its
own arts chain exactly the way a retail Super Art is:

| | Added Super Arts |
|---|---|
| Vahn | Ultra Elbow, Somersault Duo, Searing Rush, Criss-Cross, Blazing Typhoon |
| Noa | Double Lizard, Falcon Talons, Chilling Smash, Zephyr Swipes, Grand Maelstrom |
| Gala | Ground Pound, Storm Kick, System Shock, Skyvolt Knee, Raging Bull |

The author's block and hook words are installed byte-for-byte, with his
name-banner fix. Mutually exclusive with `--shiny-seru`, `--show-super-arts`,
the arts AP overrides and `--delilas-challenge`. What the block holds, how it
reaches RAM and which words are edited:
[internals](../randomizer-internals.md#super-arts-pack-by-zetaphoenix).

### Arts AP override

`--arts-ap-grant [CHARACTER:]COMBO=AMOUNT` makes a targeted Tactical Art
**grant** `AMOUNT` AP (clamped at the native 100 cap) instead of costing it, and
admits it at any AP level. `--arts-ap-cost [CHARACTER:]COMBO=AMOUNT` instead sets
what the art **costs** (`1..=100`), replacing the value retail computes; the
art's menu AP number is rewritten to match. Both are keyed per (character, arts
row), are repeatable or comma-separated, leave enemies untouched, and are
mutually exclusive with `--shiny-seru`.

```bash
legaia-patcher randomize --input DISC.bin --arts-ap-grant Vahn:RDLDL=10   # Burning Flare grants 10 AP
legaia-patcher randomize --input DISC.bin --arts-ap-cost  Vahn:RDLDL=5    # ... or costs a flat 5
```

Hook design: [internals](../randomizer-internals.md#arts-ap-override) and
[arts-command-gauge.md](../../subsystems/arts-command-gauge.md#arts-ap-override-hook).

### Spirit AP

`--spirit-ap AP` sets how much AP the **Spirit** command charges into the battle
AP gauge (the 0..100 gauge Super and Miracle Arts spend). Retail charges 32. `0`
turns Spirit into a pure defensive stance (the guard boost is untouched), `100`
fills the gauge in one press, and a negative value makes Spirit drain the gauge.
Range `-100..=100`. Patched site:
[internals](../randomizer-internals.md#spirit-ap).

### Enemy-damage AP

`--damage-ap AP` sets how much AP an actor's gauge gains when it is **damaged**,
as AP per **100% of max HP lost**. Retail is 100: a hit for a quarter of max HP
grants 25, and every damaging hit grants at least 1. `0` stops damage feeding
the gauge, `200` fills twice as fast, and a negative value makes being hit drain
the gauge, floored at zero. Range `-200..=200`. Patched sites:
[internals](../randomizer-internals.md#enemy-damage-ap).

<a id="the-signed-accrual-tail"></a>
Negative settings of both sliders need a zero floor retail does not have; see
[the signed accrual tail](../randomizer-internals.md#the-signed-accrual-tail).

### Oscillating AP costs

`--oscillating-ap [DAMAGE_PCT]` deals every Tactical Art, at the start of every
battle, onto one of two sides at random:

| Side | AP | Damage |
|---|---|---|
| **cost** | retail: gated on and charged its computed cost | 100% |
| **grant** | admitted at any AP level; *adds* the AP it would have cost (clamped at 100) | `DAMAGE_PCT`% (default 20) |

The deal is per art and per battle, so a fight is a mix of both sides and the
next fight a different mix. Enemies are untouched, and the in-battle arts list
shows a grant-side art as `0` AP. Mutually exclusive with every other feature
that uses the injected-code regions. Hook design:
[internals](../randomizer-internals.md#oscillating-ap-costs).
