# Field menu: the Equip screen

Part of [the field menu](../field-menu.md): the Equip screen, its candidate lists, Best Equipment, the applier and the stat-compare panels.

## Equip screen

Browse-step windows in draw order: tab 2, party 21, candidate list 23, main 22
(the main window's opaque interior covers the list window's lower span). The
candidate step swaps in a different set, [below](#what-the-candidate-step-draws-measured).
Dumps `overlay_menu_801d2094.txt`, `_801d21c0.txt`, `_801dca94.txt`.

**Party window (id 21, rect `(14,42,80,38)`)** - `FUN_801D2094`, the same
renderer as the Status [party list](pause-and-status.md#status-satellite-windows). Its hand
bobs while the character picker has the pad (`0x12` masks `DAT_801E46C4` to
the row, `0x801D9948..0x801D9958`) and stands still once the slot browse does
(`0x13` raises bit `0x1000` on it, `0x801D9A4C`), where the main window's
hand bobs. Port: `equip_screen_sprites_for` takes both cursor words; the
`equip_main` differential runs both painters.

**Main window (id 22, rect `(14,96,292,108)`, `FUN_801D21C0`)** - early-outs
unless the shown character's roster byte is `< 3`. First pass:

- "Best Equipment" at `(X+0x10, Y)` - cursor row 0 of `DAT_801E46C0`, hand at
  `(X, Y)`.
- Seven slot rows at `Y + 0xE*(i+1)`: hand at `X`, the slot pictogram (ICO
  code `DAT_801E43F4[i]`) at `X+0x10`, the equipped item's name at `X+0x20`.
  The item id is resolved through the [row map](#the-0x801e43e8-run-is-three-tables-not-one).

Second pass, only when the screen is settled on slot browse
(`DAT_801E46A4 == DAT_801E46A8 == 0x13`) and no slide is pending
(`_DAT_8007BB80 == 0`):

- **Cursor row 0**: for each armament row 0..3 whose best candidate
  (`DAT_801EF0C0[i]`) differs from the equipped id: a change arrow
  `FUN_8003C310(2)` at `X+0x8E` (CLUT 0), then for class-1 (equipment) items a
  class pictogram at `X+0xA8` (equip record `+7` bits `0x60` indexing
  `DAT_801E43F4`: class 2 -> 0 weapon, 1 -> 1 helmet, 0 -> 2 armour, 3 -> 3
  boot, `0x801D24F8..0x801D251C`) with the candidate name at `X+0xB8`
  (non-equipment names at `X+0xA8`). Below, the stat-compare block: rows at
  `Y+0x48 / +0x55 / +0x62`; label (`0x801CE9A0/A4/A8`) at `X+0xA0`, current
  value (3 digits, clamp 999, `DAT_801EF08C/90/94`) at `X+0xC8`; when the
  preview value (`DAT_801EF0AC/B0/B4`) differs, an arrow `FUN_8003C1F8(4|5)`
  at `X+0xE4` (CLUT 6 raised / CLUT 1 lowered) and the preview value (ink 7)
  at `X+0xF0`.
- **Cursor rows 1..7**: the slot's equipped id lands in `DAT_801E46B0` and,
  when non-zero, an item info panel draws at `(X+0x94, Y+0xC)`:
  `FUN_801D0F1C` over two `0x90 x 0x28` shade boxes (`FUN_8002C69C`) at
  `Y+0xC` and `Y+0x44`.

### Sub-screen chain

| id | handler | behaviour |
|---|---|---|
| `0x12` | `FUN_801D98F0` | pick the character; confirm -> `0x13`, cancel -> root |
| `0x13` | `FUN_801D99F0` | browse 8 rows; row = `DAT_801E46C0 & 0xFFF`, dispatched by `beq row, zero` at `0x801D9B4C`. Row 0 = Best Equipment, row `n` = slot `n - 1` -> `0x14`; cancel -> `0x12` |
| `0x14` | `FUN_801D9C14` | candidate list through the kind-4 kernel |

**Best Equipment confirm** recomputes the candidates
([`FUN_801CF88C`](#best-equipment-how-the-candidates-are-picked)) and applies
them through `FUN_801CF760`: per armament slot, skip when candidate ==
equipped or the bag lacks it, else take one from the bag, return the old item,
write the slot; SFX `0x24` on any change, buzz `0x23` on none.

**Candidate list `0x14`**: per frame it resolves the hovered row (class
`0x4000` payload 0 = Remove, `0x7000` = the equipped item itself, else a bag
slot) and derives the stat preview by **trial-equipping** - the record's 8
equip bytes save into `DAT_801EF0C8`, the candidate is written (the Remove row
stages `-1` into `DAT_801E46B0` and writes `0`), the stat aggregator
`FUN_80042558` runs over the record, `FUN_801CF650` sums the trial block into
`0x801EF0A0` (the two blocks swap around it), the bytes restore and the
aggregator runs again. Because the trial goes through the aggregator, an
accessory's percent boosts and the maxima clamps reach the trial block, HP and
MP words included. It also has a side effect: the aggregator lowers a current
HP or MP that exceeds the trial maximum, and the restore does not raise it
back, so hovering a candidate that lowers a maximum (Remove on an HP-boosting
accessory, say) clips the character's current value. The port previews on
copies and does not reproduce the clip. The confirm arm
(`0x801DA0B4..0x801DA1D0`) tests only class `0x4000` (Remove: return the
equipped item to the bag, buzz `0x37` on an empty slot) and the bag classes
`0x6000` / `0x9000` (take one copy via `FUN_80042EE0` + `FUN_80043048`, return
the old item via `FUN_800421D4`, write the slot). Every other row - including
the equipped row - falls through to the shared tail at `0x801DA1DC`, which
steps the hand to the next slot row (wrapping at 8) and returns to `0x13`. So
do a commit and a refusal: there is no Yes/No step, and the screen stays up, so
a player equips down the rows with one press each.

Both appliers write the live record and bag on the frame of the press. The
port's `EquipSession` edits copies and lists each swap;
`tick_open_subsession` drains the list onto the world every frame, so the
character picker's rebuild on another member reads the commit.

<a id="the-0x801e43e8-run-is-three-tables-not-one"></a>

#### The three tables at `0x801E43E8`

The slot rows do not index the record's equip bytes in order. Three small
tables in the overlay's data segment and one in SCUS do the mapping:

| VA | shape | read by |
|---|---|---|
| `0x801E43E8` | 7 bytes `00 01 00 04 05 06 07` - browse row -> equip byte (entry `0` unused) | ten `lui` / `addiu` sites in PROT 0899 |
| `0x801E43EF` | one alignment byte | nothing, in any image |
| `0x801E43F0` | 4 bytes `01 02 04 00` - per-character equip **mask bits**, `and`ed with the equipment record's `+6` mask | `0x801CFA0C`, `0x801D5808`, `0x801DB580` |
| `0x801E43F4` | 8 halfwords - per-row slot **pictogram ids** (`0x24, 0x22, 0x23, 0x25`, `0x46` x 3, `0` terminator) | `lh` at `0x801D22B4`, `0x801D252C`, `0x801D3F44` |
| `0x8007B42C` (SCUS) | 3 halfwords `2, 3, 2` - per-character weapon byte | row 0 of every resolver |

Row 0 reads `lh` from `DAT_8007B42C + char*2`; rows 1+ read `lbu` from
`0x801E43E8 + row`; the resulting index addresses
`0x80084140 + char*0x414 + 0x75E`, which is record `+0x196`. Nine of the ten
sites inline that two-arm resolver; the tenth (`0x801D3C14`) reads the fixed
entry `1`. In `FUN_801D1290` the two arms are the `lh` at `0x801D1308` and the
`lbu` at `0x801D131C`.

So the retail `+0x196` array is
`[body, head, weapon (Vahn / Gala), weapon (Noa), footwear, goods x 3]` -
**not** weapon-first - and the browse order is weapon, helmet, body, footwear,
Goods x 3. The byte of the weapon pair a character does not use is the
Ra-Seru byte; no row resolver names it, so the Equip screen neither shows nor
changes a Ra-Seru. A [Ra-Seru stage](../../formats/equipment-table.md#ra-seru-stages)
found in the bag is listed as a weapon by retail's filter; the port's lists,
Best Equipment and Remove refuse it. The hub's
[equipment sub-panel](../world-map/panel-subpanels.md#the-per-entry-equipment-sub-panel)
resolves `(+7 & 0x60) >> 5` to the same four destinations.

`FUN_801CF760` uses the same indirection for its armament writes (`bne
s1,zero` / `lbu v1,0x0(v0)` at `0x801CF7B4..0x801CF7C8`): armament 0 through
the weapon halfword, armaments 1..3 through `DAT_801E43E8[i]`.

<a id="which-candidate-list-a-slot-row-opens"></a>

### Candidate list per slot row

The slot-browse step writes window 23's content id per row from the 8-byte
table at `0x801E4DC0` (`00 17 15 16 18 1C 1D 1E`, stored by the `sb` at
`0x801D9AC4`). Those are two builder families in `FUN_80030628` with
different filters:

| Family | Content ids | Reads | Accepts |
|---|---|---|---|
| armament (rows 1..4) | `0x15`..`0x18` (also `7`..`10`) | the row's equip byte | item record `+0` class `1`, equipment `+7` category matching the row, and the `+6` character mask against `0x8007B48C[char]` (`lui 0x8008` / `addiu -0x4b74` at `0x80031538`) |
| Goods (rows 5..7) | `0x1C`..`0x1E` (also `0xE`..`0x10`) | equip bytes `5` / `6` / `7` | item record `+0` class **2** (`bne` at `0x800317D8`) and item-effect `+3` other than `0x41` (`0x800317F4..0x800317F8`); no character-mask term |

Armament rows are tagged `0x6000`, Goods rows `0x9000`. Both lists lead with
the Remove verb (`0x4000`, payload 0) and build the equipped id (`0x7000`)
next when the slot is occupied; an armament list then sorts, so its worn row
ends up among the others. `0x41` is one past the 64-slot passive index space: on
retail data the Goods gate is exactly "this item carries an accessory
passive".

<a id="the-armament-row-sort"></a>

#### Armament row order

Only the armament cases sort; the Goods cases copy their rows as built. The
key `FUN_800302E4(char, row word, category)` resolves the row to an item id
(class `0x6000` through the bag slot, `0x7000` from the payload) and reads the
equipment record by the row's category (`0x8007B484` per content id, the value
the builder filters on):

| Category | Key |
|---|---|
| `0` body | `+2 + +3` |
| `1` helmet | `+2` |
| `2` weapon | `+1 + FUN_801DD0C0(char, id, 0)` |
| `3` footwear | `+1 + +3` |

The weapon's favour check runs in group `0` here where Best Equipment uses
group `1`, which is why the Astral Sword (mask `0x01`) leads Vahn's list and
Best Equipment never picks it. The sort is a selection sort over rows `1..n`,
swap and strict `>` included, so ties land where the swaps leave them.

The step opens with the selection on row `1`, below Remove (`0x801D9D20`);
`FUN_80030104` clamps it to the last row. The rows run through the kind-4
kernel at its usual placements: a pictogram row draws its ICO at `WX + 0xC`
(`0x21` on the worn row, `0x46` on a Goods row, the category's on an armament
row) and its name at `WX + 0x1C`, with no count column for equipment; Remove
has no pictogram and its name at `WX + 0xC`.

Window 24's text is the shared panel's: `FUN_801D0F1C` prints the name and
hands the description to the detail printer `FUN_800337B0`, which adds
equipment's stat line one row down (`ATK 97`). The bag count beside the name is
`FUN_801DCC20`'s own, at `WX + 0x80`.

<a id="what-the-candidate-step-draws-measured"></a>

### Candidate step: drawing

The candidate step opens its windows through one script, `0x801E4DC8` =
`[05 00] [01 02] [06 17] [0A 17] [01 18] [01 19]`: close-all, reopen the tab
(2), snap and refresh the list (23, drawn to its full height), open 24 and
25. The party (21) and main (22) windows are gone, and three panels stack in
the left column on the rects they vacated. One frame per row is captured by
`scripts/pcsx-redux/autorun_equip_item_panel_capture.lua`; all seven rows open
a populated list.

- **Window 25** (top) - the character's name, then one stat row set
  ([below](#window-25---the-active-character)).
- **Window 24** (middle) - the hovered item's name with its owned count, its
  description, and for equipment its bonus values.
- **Window 24's reserved box** (`(WX, WY + 0x38)`, `0x90 x 0x28`) - the
  accessory-passive name and description, only when the hovered item has a
  passive. Gear rows leave it empty.

Rows 1..4 (weapon, helmet, body, footwear) always print ATK / UDF / LDF in
window 25. The Goods rows depend on the hovered item: an HP-boost accessory
draws the MAX HP / MAX MP pair, one outside the banded ranges draws the same
ATK / UDF / LDF triple.

<a id="the-equip-screen-at-other-accessory-counts"></a>

### Other accessory counts

The port's [accessory-slot rule](../run-rules.md#accessory-slots) gives a character `0` to `5` Goods slots. Retail's layout is the one for three, number for number; `EquipMainLayout::for_goods` (`engine-ui` `menu::screens::equipment`) holds the others, and the browse lists `1 + 4 + n` rows with the hand wrapping at the last.

| Slots | Main window | Row step | Compare block |
|---|---|---|---|
| `0` / `1` / `2` | retail's `(14,96,292,108)` | `24` / `19` / `16` | in window 23, which the browse leaves empty |
| `3` | retail's | `14` | retail's, `(+0xA0, +0x48)` |
| `4` / `5` | `14` / `19` taller, downward | `14` / `13` | lower by the growth |

Under three slots the window keeps its size because the item panel needs all of it, and the rows open out to fill it; the Best Equipment change list stays level with its rows, so the compare block under it moves up into the list window. Over three, the item panel's two boxes share the growth and still end with the window. The candidate step (windows 23, 24 and 25) does not depend on the count. Each UI layout preset places the resized window as it does retail's.

On the Status page a fourth accessory takes the free row of the equipment grid's right column and five stand at a step of `11`. The Skills page gives up to three passives retail's four lines each; with four or five the effect's name moves onto the item's line.

<a id="best-equipment-how-the-candidates-are-picked"></a>

### Best Equipment

`FUN_801CF88C` seeds `DAT_801EF0C0` with the four items the character wears,
then walks the bag (`0x80085958 + i*2` over
`_DAT_8007B5EA.._DAT_8007B5EC`), keeping one winner per armament slot. An id
competes only when its item record `+0` is `1` and its equipment `+6` mask
shares a bit with `0x801E43F0[char]`. Its slot is `(equip[+7] & 0x60) >> 5`
(body / head / weapon / footwear) permuted through `[2, 1, 0, 3]` into the
weapon-first candidate array.

- **Armour ranks on `UDF + LDF` only** (equipment `+2` plus `+3`). INT (`+0`)
  and SPD (`+4`) are never read.
- A weapon's category check dominates its ATK. The score is
  `equip[+1] + FUN_801DD0C0(char, id, 1)`, and that check returns a flat
  `1000` or `0` from the favour table `DAT_801E4B88`.
- An empty slot is filled by the **first** eligible entry (the
  `incumbent == 0` test runs first); ties keep the incumbent (strict `<`).

The routine then trial-equips the winners (backup, write, `FUN_801CF650`,
swap the stat block into the preview pair, restore, re-aggregate), leaving the
character wearing exactly what it found.

### Manual equip applier (`FUN_801E5A08`)

A whole per-slot equip commit resident in the **field** overlay (PROT 0897,
file `+0x171F0`, 81 instructions). Signature
`FUN_801E5A08(item_id, char, slot_row)`; returns `1`, or `0` if the bag pull
fails.

**Nothing on the disc calls it**: no `jal` (encoding `0x0C079682`), no data
word and no `lui` / `addiu` pair in any image. The live commit is
`FUN_801D9C14`'s confirm arm, with `FUN_801CF760` behind Best Equipment. The
routine is documented because it states the equip law in one place, and the
port mirrors it.

1. `FUN_80042EE0(item_id & 0xFF)` locates the id in the bag; `0x100` = miss,
   return `0`.
2. `FUN_80043048(bag_index, 1)` takes one.
3. **Destination.** `slot_row >= 4` (a Goods row) writes equip byte
   `slot_row + 1`. Otherwise the destination comes from the item's equip class
   (equip record `+7` bits `0x60 >> 5`, via item record `+1` into
   `0x80074F68`), not from the row confirmed.
4. The prior occupant (`record[0x196 + slot]`) returns to the bag through
   `FUN_800421D4(old, 1)` when non-zero.
5. The new id is stored and SFX `0x24` plays (`FUN_80035BD0`).

| Equip class | Equip byte | Branch |
|---|---|---|
| `0` body | `0` | `bnez v0,0x801E5AE8` at `0x801E5A9C`, `a2 = v1 = 0` |
| `1` head | `1` | `beq v1,1` at `0x801E5A94` -> `0x801E5ADC` |
| `2` weapon | `*(i16*)(0x8007B42C + char*2)` = `2` / `3` / `2` | `0x801E5AC0..0x801E5AD8` |
| `3` footwear | `4` | `beq v1,3` at `0x801E5AB0` -> `0x801E5ADC` |

Class `3` lands on byte `4` through a **delay slot**: the branch that takes it
to the shared `move a2,v1` carries `addiu v1,zero,4`.

<a id="why-0x801e5ae8-is-not-a-second-function"></a>
`0x801E5AE8` is this routine's own inline placer at `+0xE0` (file `+0x172D0`),
reached by its intra-function `j`; it is not a separate function. The dump
`ghidra/scripts/funcs/overlay_0897_801d71f0.txt` is mis-based by `0xE818`
(printed `0x801D71F0` = `0x801E5A08`), so its body addresses print low while
its `j` targets print correctly - see
[`call-target-integrity.md`](../../tooling/call-target-integrity.md) and
[`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md).

### Port of the Equip screen

- **Session**: `engine-menus::equip_session::EquipSession`
  (`preview_candidate`, `unequip`, `slot_browse_confirm`,
  `apply_best_equipment`, `best_equipment_candidates`, `armament_slot_of`).
  The `0x12` character picker is the `picking` phase of
  `FieldMenuSubsession::Equip`. The browse cursor is the retail row space: row
  0 runs Best Equipment, row `n` opens slot `n - 1`.
- **Slot order**: the engine's `EquipSlot` array inserts a Hand Guard (Ra-Seru)
  slot retail has no row for, so footwear is engine slot `4`.
  `engine_equip_from_record` reads the record,
  `BROWSE_SLOT_ORDER` gives retail's seven rows, `ARMAMENT_ENGINE_SLOTS`
  carries `FUN_801CF760`'s indirection, and
  `retail_slot_row_for_engine_slot` converts for window 25. That order is
  the session's alone: the roster record keeps retail's bytes, so a routine
  that indexes in retail's space reads it verbatim
  (`field_submode_screen::hub_panel_slots`).
- **Commit**: `EquipSession::commit` runs
  `engine-dev-menu::dev_equip_commit::commit_equip` (the `FUN_801E5A08` body) over
  `world_map_overlay::resolve_equip_slot`, staging the record's `+0x196`
  window in retail order; `retail_destination_slot` exposes the routing.
- **Developer-menu `EQUIP` row**: `DevMenuWorldExt::tick_host` hands the same
  body the staged item's equip record `+7` (`EquipStatTable::row_for_item`,
  the applier's own unguarded read through item byte `+1`) and the weapon
  bytes `2, 3, 2`, so the item lands on its class's byte.
- **Candidate lists**: Goods slots use
  `menu_list_rows::{goods_candidate_accepts, build_goods_candidate_rows}` with
  ids indexed by `equipment::DiscEquipInfo::install_goods`, and take the
  builder's row order (`EquipSession::items_for_slot`: Remove, the equipped
  item, then accepted bag slots).
- **Favour table**: `DAT_801E4B88` is parsed from PROT 0899 by
  `World::install_menu_overlay_tables` and handed to the session with the
  party slot by `field_menu_dispatch::build_equip_session`. Without the
  overlay the table is empty and Best Equipment ranks on raw ATK.
- **Drawing**: `pause_screens::equip_screen_model` -> `engine-ui`
  `equip_screen_draws_for`, `equip_screen_sprites_for`,
  `equip_best_change_sprites_for`; the candidate step adds windows 24
  (`item_info_panel_draws_for` + `count_panel_draws_for`) and 25.

- **Armament lists** take retail's armament build
  (`EquipSession::armament_rows`, `FUN_80030628` cases `7`..`10` /
  `0x15`..`0x18`): the Remove verb always (`0x800314D0`), the worn id when
  the slot holds one (`0x800314DC`), then the accepted bag slots of the
  active window (`0x80031544..0x800315E4`), the worn id skipped; then a
  selection sort of every row below Remove on `FUN_800302E4`
  (`0x80031614..0x800316E0`), [below](#the-armament-row-sort).
Disc-gated oracle:
  `pause_learned_content_ladder::the_weapon_candidate_list_is_remove_worn_then_bag_order`.
  A disc-free session (no restriction tables) keeps the id-sorted placeholder
  list.

## Equip stat-compare panels (windows 25 and 41)

| Window | Rect `(x, y, w, h)` | Class | Renderer | Opened by |
|---|---|---|---|---|
| 25 | `(14, 40, 144, 52)` | 4 | `FUN_801D1290` | Equip candidate step (`0x14`, script `0x801E4DC8`) |
| 41 | `(14, 46, 108, 158)` | 3 | `FUN_801D4C28` | shop entry script `0x801E4E64` |

No script opens both.

### The eight-word stat block

Both read eight words at `0x801EF080` and the trial-equip mirror at
`0x801EF0A0`. `FUN_801CF5D0(char)` seeds the first from the character record
(`overlay_menu_801cf5d0.txt`) and `FUN_801CF650` sums equipment bonuses in:

| Word | Game-state offset | Record | Stat |
|---|---|---|---|
| `+0x00` | `+0x6CC` | `+0x104` | HP max |
| `+0x04` | `+0x6D0` | `+0x108` | MP max |
| `+0x08` | `+0x6D8` | `+0x110` | AGL |
| `+0x0C` | `+0x6DA` | `+0x112` | ATK |
| `+0x10` | `+0x6DC` | `+0x114` | UDF |
| `+0x14` | `+0x6DE` | `+0x116` | LDF |
| `+0x18` | `+0x6E0` | `+0x118` | SPD |
| `+0x1C` | `+0x6E2` | `+0x11A` | INT |

A row prints the `0x801EF080` value and, **only when the two words differ**, a
rise / fall arrow (`FUN_8003C1F8` glyph `4` at ink `6`, or `5` at ink `1`)
followed by the `0x801EF0A0` value at ink `7`.

<a id="the-five-slot-menu-walk"></a>
`FUN_801CF650` sums only the first **five** equip bytes (`slti a2, 5` at
`0x801CF744`); the battle aggregator `FUN_80042558` walks all eight. Port:
`pause_screens::menu_stat_block` zeroes the tail before calling the shared
`compute_battle_stats`.

### Window 25 - the active character

Draws the name at the content origin, then one of three row sets at
`+0x10 / +0x1D / +0x2A`:

| Category byte | Rows | Layout |
|---|---|---|
| `< 6` | HP / MP pair | icon pairs `0x64` / `0x3F` and `0x65` / `0x40` at `+0x10` / `+0x24`; the record halfword (4 digits) at `+0x34`; arrow / delta at `+0x58` / `+0x64`, clamp 9999 |
| `10..=12` | SPD, INT, AGL (words 6, 7, 2) | label `+0x10`, value `+0x38`, arrow `+0x54`, delta `+0x60`; clamp 999 |
| anything else | ATK, UDF, LDF (words 3, 4, 5) | same columns |

Both compares are unsigned (`sltiu cat, 6`, then `sltiu (cat - 10), 3`); there
is no jump table. The byte defaults to `0x40` and a lookup may replace it:

- The **staged** id `DAT_801E46B0` is consulted only on slot rows `>= 4`
  (`(DAT_801E46C0 & 0xFFF) - 1`; the `slti v0, s0, 4` guard at `0x801D137C`).
  Gear rows keep `0x40`.
- When **nothing** is staged (`DAT_801E46B0 == -1`) the category comes from
  the item already in the slot, with no row gate.

<a id="both-category-arms-are-live-on-retail-data"></a>

#### Category arms

The lookup reads the item record's class byte (`0x80074368 + id*0xC + 0`),
then one of two tables indexed by the record's `+1` byte:

| Item class | Table | Byte |
|---|---|---|
| `1` (equipment) | equipment bonus row `0x80074F68 + row*8` | `+5` |
| anything else | item-effect descriptor `0x800752C0 + row*4` | `+3` |

Of the 255 non-zero item ids, 104 are class `1` and every equipment row they
resolve to carries the `0x40` no-passive sentinel at `+5`, so that arm only
ever yields ATK / UDF / LDF - which is why retail skips the lookup on gear
rows. Of the remaining 151 ids, 80 carry a passive index `< 0x40` at `+3`: 9
under `6` (HP / MP), 4 in `10..=12` (SPD / INT / AGL), the rest in the ATK /
UDF / LDF band. The category byte is the **accessory passive index**
([accessory-passive-table.md](../../formats/accessory-passive-table.md)), and the
panel shows the stats that passive moves. Port:
`pause_screens::compare_category_for_item`.

<a id="two-early-outs-of-fun_801d1290"></a>

#### Early returns of `FUN_801D1290`

The renderer returns before the name draw when:

- the staged id `DAT_801E46B0` is `0` (`0x801D12BC`) - the panel appears and
  disappears with the candidate list;
- the record slot the party cursor resolves to
  (`roster[DAT_801E46C4 & 0xFFF]`) is not `< 3` (`slti v0, s5, 3` at
  `0x801D1340`).

### Window 41 - the whole party

Iterates the roster at a `0x37` pitch, drawing each name at the content origin
and then one of:

1. the staged id is already in one of the member's eight equip bytes - one
   note at `(+0x0C, +0x14)`, ink `4`;
2. the equip record's `+6` mask rejects the member - the same position, ink
   `9`;
3. otherwise ATK / UDF / LDF at `+0x0D / +0x1A / +0x27`, columns `+0x04`
   label, `+0x2C` value, `+0x48` arrow, `+0x54` delta.

The candidate column is an inline trial equip: back the eight bytes up to
`0x801EF0C8`, write the staged id into the resolved slot, swap the two stat
blocks, re-run `FUN_80042558` and `FUN_801CF650`, swap back, restore,
re-aggregate. A non-equipment id draws current values with no arrows.

Port: `engine-ui::equip_compare_panel_fields` (window 25, from
`pause_screens::EquipCompareModel`) and `party_compare_panel_fields` (window
41, from `engine-world-views::shop::party_compare_members`, drawn for the whole buy
flow through `engine-ui::shop_screen`). The port installs the staged id in a
copy of the equip bytes and re-runs the aggregator rather than swapping
blocks.
