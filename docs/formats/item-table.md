# Item-name table

The single source of truth for every item's display name lives in a static
table inside `SCUS_942.54`. The MES interpreter's item-substitution opcodes
(`0xC2 XX` / `0xC4 XX`, see [`mes.md`](mes.md)) print an item name by indexing
this table, so it is the executable's ground-truth name for weapons, armor,
accessories, consumables and key items - one shared 256-entry id space.

The same id space is what a monster record's `drop_item` byte indexes (see
[`monster-animation.md`](monster-animation.md) / the monster archive's
[`+0x48`](../subsystems/battle.md) drop field), which is how a raw drop id
becomes a readable name (`0x79` → `Healing Berry`).

<a id="table-base--record-layout"></a>

## Table base and record layout

| | |
|---|---|
| Record base | `DAT_80074368` |
| Stride | `0xC` bytes |
| Id range | `0x00..=0xFF` (256 ids) |

The MES `0xC2`/`0xC4` substitution indexes the table by the **name pointer** at
record `+4` (`PTR_DAT_8007436C = DAT_80074368 + 4`), which is why the name table
reads as `PTR_DAT_8007436C[id*3]` (three `u32` words: name, type-ptr, …) - but
the record proper starts 4 bytes earlier, at `DAT_80074368`:

| Offset | Type | Field |
|---|---|---|
| `+0` | u8 | kind (`1` = equipment, `2` = item/consumable/key) |
| `+1` | u8 | per-kind index - equipment: row in the [stat-bonus table](equipment-table.md); items: [item-effect](item-effect-table.md) subtype |
| `+2` | u16 | **shop price** in gold - what the buy/sell UI charges; `0` = a quest item or an item that is only found, never sold |
| `+4` | u32 | `name_ptr` - pointer to the NUL-terminated display name |
| `+8` | u32 | `desc_ptr` - pointer to the info-window **description** string |

The `+8` word is the description the pause menu's item info window prints:
the shared item-info panel `FUN_801D0F1C` draws the `+4` name (staged CLUT 6)
at the window origin and the `+8` string (staged CLUT 7) one text row below
(`WY + 0x10`) - see `ghidra/scripts/funcs/overlay_menu_801d0f1c.txt` and
[`../subsystems/field-menu.md`](../subsystems/field-menu.md#items-screen).
For consumables this is a sentence about the effect, for accessories a word for their class; many equipment ids share an empty or `Best:`-type string. Descriptions use the MES `0x7C`
line-break token; `legaia_game_tables::item_names` decodes it to `'\n'`.

The shop price at `+2` is decisive (verified live: War God Band = 21000, Healing
Leaf = 100, the Ra-Seru / quest items = 0). The shop randomizer reads it to drop
quest items from the for-sale pool and to give the chest-found equipment a value
(`legaia_game_tables::item_names::price_slot` / `legaia_patcher::item_price`).

The size of the table was found by reading until the `name_ptr` words are no longer valid pointers into the PSX-EXE data segment, which happens after `id 0xFF`.

## Name strings

The display strings have the same MES control codes as every other in-game
string: a leading `0x01` icon escape and `0xCE XX` colour-control bytes. The
parser strips control bytes (keeping printable ASCII) and trims surrounding
whitespace. Five ids (`0x00`, `0x12`, `0x52`, `0xB9`, `0xFD`) share one empty string
and decode to `None`. Id `0x1A` is not one of them: its string is
`C1 00 " Fist"`, the MES party-name substitution then the word, so it reads as
the first hero's name ("Vahn Fist"). Its `00` is the argument of the substitution. The string does not end there. Ids `0x01..=0x19` are the [Ra-Seru stages](equipment-table.md#ra-seru-stages), which have names but are not items a bag holds. Ids `0x1C` (`C1 01 " Feral"`) and `0x20` (`C1 02 " Mace"`) take
the same form for the second and third heroes.

`ItemNameTable::name` returns the text that retail shows with the default hero names (`PARTY_NAMED_ITEMS`, `DEFAULT_PARTY_NAMES`); when a save is loaded, the calling code inserts the names from the save. `ItemNameTable::pool_name` is used by the randomizer pools and to match the curated game data. It leaves out the hero's name (`Feral`, `Mace`) and returns nothing for `0x1A`. Vahn Fist is his first weapon and an ordinary item in play, but the randomizer's random pools leave it out. A
fixed seed's output does not move with what `name` prints, and a name a patch writes
into one of these slots stands in both.

## Provenance + parser

`PTR_DAT_8007436C` and the `*3`-word index form are read straight from the MES
`0xC2`/`0xC4` substitution dispatch (`docs/formats/mes.md`). The
`legaia_game_tables::item_names::ItemNameTable` parser resolves the table from a
`SCUS_942.54` image at runtime (PSX-EXE `t_addr` → file-offset map, identical
to the [arts-name table](art-data.md#arts-name-table-dat_80075ec4) resolver in
`legaia_art::arts_table`). The web viewer's enemy table uses it to show drop
item names; the disc-gated `item_names_real` test pins a span of ids against the
real executable.

The French, German and Italian executables carry the same table at a base that
drifts per language (`0x80074C4C`, `0x80075360`, `0x80075130` for
`SCES_019.44/45/46`, the bases the translation lift pins).
`ItemNameTable::from_exe` chooses the address by the executable's name (`item_names::table_va_for_exe`) and keeps the accented letters of a PAL string, using the font's Latin layout. Strings of the USA version are read as plain ASCII.

## See also

- [Item-effect descriptor table](item-effect-table.md) - the sibling table this id space indexes into for effect class / targeting / usability.
- [Equipment stat-bonus table](equipment-table.md) - the equipment sibling reached through the same `+1` byte (stat bonuses / equip mask / slot).
- [Spell table](spell-table.md) - the sibling static `SCUS_942.54` name+stat table.
- [Art records](art-data.md) - the Tactical Arts records and arts-name table.
- [`reference/gamedata.md`](../reference/gamedata.md) - the curated ground-truth item/drop tables.
