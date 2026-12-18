# Battle HUD: the item and magic windows

Part of [the battle HUD and screen chrome](../battle-hud.md): the battle item window, its target confirm and the battle magic window.

## The battle item window (`0x3C`)

Choosing Item in the command ring opens a list of the bag (state `0x3C`) with a description box for the highlighted item. The seats below are read from the window's display list in the `battle_item_window` / `battle_item_window_cursor1` captures, one Down press apart (`scripts/pcsx-redux/autorun_battle_item_window_capture.lua`, pad-walked from `cort_evolved_battle_first_menu`):

| Piece | Pin |
|---|---|
| item-list window | system-UI window-skin tile grid (widget page `(896, 256)`, CLUT row 511 sub-palette 2), spanning x `166..=313`, y `28..=164` |
| description window | same skin, x `8..=167`, y `122..=164`; shows the highlighted item's info-window description in ink 7 on placement record `0x17`'s pen `(16, 132 - 2)`, a second line one `0xE` pitch down |
| hand cursor | 16x16 pointing-finger `POLY_FT4` (CLUT row 511 sub-palette 7), the [list kernel's](../field-menu/submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) `FUN_8002B994(0, browsing, WX - 6, row_y)`: `x = 168` plus the bob table's `-2..2` (`167` on this capture), `y = 45 + 14*row` - row pitch 14; the quad's 15 texels put the body one pixel right of the call ([field-menu.md](../field-menu.md#status-satellite-windows)) |
| rows | eight per page on the list kernel's node `(WX, WY, w, h) = (174, 36, 131, 120)` (read off the live node in the state; placement record `0x16`'s content box `(174, 38)`): name at `WX + 0xC` on the hand's own `row_y`, ink from `y = 47`; the bag count in the three-cell number field at `WX + 0x6C`; ink 7, ink 0 for a disabled row - its enable bit, not the hand |
| header | the kernel's `PAGE` tag and digits at `WY - 2`, as on a shop list (`battle_item_window_gaza2_retail`: tag at `(249, 34)`, digits at x `279`, `293`, `299`); the page triangles at `(WX + w + 4, WY + h/2 - 3)` = `(309, 93)` and `(WX - 0xC, ..)` = `(162, 93)` blink on the frame word |
| breadcrumbs | the HUD's [trail](chrome.md#the-actor-name-plaque): `Begin` tab (record 1), the plaque behind it (record `0x1A`), the `Item` tab (record `0x0C`) |

### Selectable rows

The SCUS list builder `FUN_80030628` decides which rows are selectable, and it branches on the menu context word `gp+0x85C`. The field
list (`0`) enables a field-usable row only when the relevance check
`FUN_8003043C` finds a member it would help (`0x800309A4`). The battle list
(`1`) enables a row on the descriptor's battle-usable bit alone
(`0x800309C8..0x800309E4`). A Healing Leaf with the whole party at full HP is
therefore pickable in a fight and greyed in the pause menu.

### Rows and bag slots

The list is the builder's content id 3 in the battle
context: one row per occupied slot of the active window, never one per id.
Battle-usable rows keep slot order; the rest (equipment, battle-unusable items,
then the effect-flag-`0x8` group) follow, greyed. An id held in two slots is
two rows with their own counts. The commit names the row's slot
(`_DAT_8007BB88`, read at `0x801D187C`), stores its id in the actor's
`+0x1DF`, and the copy comes off through `FUN_80042310(id, 1)` - the first
window slot holding the id, not necessarily the row's.

Two stacks of one id meet only in one place: Vahn's and Noa's halves of the bag
once both are in the party. Retail closes that case at the join itself, which
[normalizes the bag](../inventory.md#a-list-rows-payload-is-a-slot-and-the-bag-is-not-compacted-first),
so the pair's Caruban fight lists one Healing Leaf stack.

### Cursor

The window is a kind-4 list, driven by the [list kernel](../field-menu/submenus.md#the-kind-4-list-kernel-scus-fun_80032a44). The hand can rest on greyed rows (a Confirm there buzzes), Up / Down wrap inside the eight-row page, and Left / Right flip pages. Down on a page's last
row returns to that page's top; it never scrolls onto the next page.

### Description lines

The disc description breaks its lines with the MES
`0x7C` token, and the string primitive `FUN_80036888` takes it as "x back to
the pen, y down `0xE`" (`0x80036924..0x80036934`). Nothing else wraps or clips:
every named item's description fits the box by the measurer's advance, with
one retail exception, item `0xAB`, whose line runs two pixels into the frame.

### Row names

Every held id gets a row, unusable ones included, and its name
is the static [item-name table](../../formats/item-table.md)'s, which names all
256 ids. The port's item catalog carries only the usable items, so the battle
builder (`World::build_battle_item_session`) installs the table's names on the
session (`InventoryUseSession::item_names`, through `World::item_display_name`)
ahead of the catalog's; a weapon or key item otherwise falls through to its raw
id. The field VM's dialog escapes `0xC2` / `0xC4` and the spoils window's drop
line resolve through the same lookup.

### Target confirm (`0x64`)

After an item is chosen, state `0x64` asks for its target. The item windows close, the third breadcrumb becomes the selected item's name (`Begin | Vahn | Healing Leaf`), and one full-width **target strip** appears at the bottom of the screen. The seats are read the same way, from `battle_item_target` / `battle_item_target_cursor1`, one RIGHT press apart (`scripts/pcsx-redux/autorun_battle_item_target_capture.lua`):

| Piece | Pin |
|---|---|
| plate | window-skin caps at x `8` and `304`, one 20-px row at y `188` |
| target name | glyphs from `(16, 192)` |
| `HP` label widget (`#0x07`) | `(80, 194)`; current numerals ending at x `134`, maximum from `146` |
| `MP` label widget (`#0x08`) | `(192, 194)`; numerals at `214..238` / `250..` |

The regular three-member HUD parks offscreen (its digit rows sit at y
`234..264`), a name tag floats beside the targeted actor, and the camera
re-frames on the target. RIGHT steps the target across the party band and the
whole strip follows.

The strip is not a widget of its own. Every pen above is a seat of the
[active-actor bar](chrome.md#the-party-status-readout), and the sub-draw step the menu
SM runs into `0x64` (`FUN_801D388C(0x12)`:
`01/3 07/0 1A/3 29/0 2A/0 34/1 3B/3`) opens **placement record 7** - the record
step 1 opens for the ring - sends the description window (`34/1`) off, and
re-points the bar per cursor move (step `0x18`).

**Port.** The rows come from `World::battle_item_rows` (the builder,
`menu_list_rows::build_use_list_rows`, in the battle context), and the session
runs them under the list kernel (`InventoryUseSession::with_list_kernel_rows`).
`battle_item_ui::desc_lines` splits the description at its break; the
disc-gated `engine-ui` test `battle_item_desc_fit` measures every description
against the box.

`engine-ui::battle_item_ui` carries the pins and composes the windows
through the shared 9-slice menu-window chrome and the save-select hand cell; the
trail and the name tag are the HUD builder's. The projection (dedup row list with the cursor mapped
into it, disc description, breadcrumb name, same-side target rows) is
`engine-battle-hud::battle_item_menu_model` /
`InventoryUseSession::menu_view`, consumed by both play hosts. At target select
the window draws only the breadcrumb trail; the strip is the HUD builder's
party bar (`battle_readout_bar_slot` names the pointed member through
`CommandSurface::ItemTarget`), and the `TARGET_*` pins are held equal to the
bar's seats by test.

The name tag over the strip is the [target-select plaque](chrome.md#the-target-select-plaque-record-0x29),
record `0x29`, which the step opens for the pointed member: `Vahn` at plate
x `211` on `battle_item_target_gaza2_retail`.

Known divergences, disclosed in the module doc:

- the strip capture starts the HP maximum at `146` where the ring capture's
  three-digit maximum starts at `154`; the bar draws the ring's right-align to
  `178`, under which `146` is where a four-digit maximum starts;
- the target-camera re-frame is not drawn.

## The battle magic window (`0x46`)

The magic window uses the item window's frame and lists the member's spells. A PCSX-Redux film of `cort_evolved_battle_first_menu` walked one RIGHT press into the ring
(`scripts/pcsx-redux/autorun_film.lua`, pad `60:LEFT,150:RIGHT`) shows:

| Piece | Pin (screenshot-read) |
|---|---|
| list window | the item list's rect, x `166..=313`, y `28..=164`, `PAGE n/m` header |
| description window | the item description's rect, x `8..=167`, y `122..=164`; two lines, the spell's name then its scope (`Inferno` / `Attack all enemies.`), pitch 14 |
| hand cursor | the item window's seat and pitch |
| rows | eight per page; a leading element icon at the item rows' pen, the name 25 px right of it (32 px past the wider winged Ra-Seru icon) |
| `Lv` / `MP` tabs | two gold tab plates top right, placement records `0x64` and `0x1F` (seat B `(196, 14)` / `(257, 14)`, content widths `45` / `49`, gliding down from `y = -24`): plates x `188..=248` and `249..=313`, y `8..=28`; [labels and figures](#the-tabs-labels-and-figures) |
| breadcrumbs | `Begin` \| member \| the Ra-Seru arm's label - the HUD's trail (record `0x0E`), not the window's |

<a id="the-tabs-labels-and-figures"></a>

**The tabs' labels and figures.** Each label is its record's string: `0x64` holds `" $"`, a space
and font cell `0x24`, the level mark, and `0x1F` holds `"MP"`. The figures are number records,
which the window's open registers on the tabs' elements (`FUN_8003563C` at
`0x801D14D0..0x801D151C`): the MP cost `ctx[+0x13]` on element `0x25` at `x + 0x1A` in three
cells, the level `ctx[+0x15]` on element `0x0D` at `x + 0x26` in one, both type `1` (a byte).
`FUN_80031D00` draws every number record type through the 8x12 menu numeral cells
(`uv = (8d, 0xD0)`, `0x80032108..0x80032130`) on the place walk the HUD's figures use, so the
tabs' digits are the bold fixed-width ones, not the dialog font's.

The magic window's target step closes both windows; with an all-enemies spell
the screen keeps only the trail and an `All` plate.

**Port.** `engine-ui::battle_item_ui::battle_spell_window_*` composes the two
windows, the tabs and the hand through the same 9-slice, tab-banner and hand
cells the item window uses; `engine-battle-hud::battle_spell_menu_model` projects the open
`BattleSpellSession` (rows, hand row, the disc spell table's info lines, the
caster's record `+0x161` level, the effective MP cost), and
`engine-screens::with_battle_spell_frame` hands it to both play hosts. Each
row carries its name's `0xCE` plate operand (`BattleSpellMenuModel::icons`)
and lays the raw `0xCE op 0x20 name` string out through the host font's
escape sprites, the way the pause Magic list does
([field-menu.md](../field-menu.md#magic-screen)): the plate at the row pen, the
name `20 + 5` or `28 + 5` px on (the screenshot read of `32` behind the
winged plate is one pixel short of the table width). Disc-gated oracle:
`battle_spell_plate_disc`. The target step's `All` plate is the target
plaque's (`engine-battle-hud::battle_target_select_plate`, the preset label
records `0x3D` / `0x3E` at `0x801D4404..0x801D443C`), and a target step the
plaque covers draws no port text line.
