# Field menu: Options, prize exchange and the remaining windows

Part of [the field menu](../field-menu.md): the Options screen, the prize-exchange windows, windows 34 and 46, name columns, the reading box, the inn stay and the battle tint law.

## Options screen

Three functions in the menu overlay:

- **Row renderer** `FUN_801D2910` (`overlay_menu_801d2910.txt`), called by
  window 48's renderer `FUN_801DCEF0` as `FUN_801d2910(win, 0, 9)`. Per row:
  cursor arrow at `x-10`, label at `x+8`, value string at `x+140`, then y
  advances by the row's pitch.
- **Input SM** `FUN_801DA9F8` (cursor `DAT_801E46C0`: low 12 bits = row, bit
  `0x1000` = editing, `0x4000` = hidden), entered through
  `FUN_801DD330` = `FUN_801DA9F8(0, 9, 0x30, 1)` (`overlay_menu_801dd330.txt`).
  Arguments: display-row span, a **window id** and the exit sub-screen. State
  0 stores the third into bytes `+5` and `+9` of the window script at
  `0x801E4E08` (`0x801DAA78` / `0x801DAA7C`) - `0x30` is window 48 - and the
  exit arm stores the fourth into `DAT_801E46A4` (`0x801DAC24`).
- **Value-popup renderer** `FUN_801D2B44` (window 47).

| VA | contents |
|---|---|
| `0x801E4404` | display layout: 10 x `[u16 row_id, u16 advance]` - row ids `0,1,2,3,6,4,7,9,8,10`, advance 14 px (20 px on Battle Command and Field HP Display) |
| `0x801E44B8` | row descriptors: 8-byte nodes `[config_word_ptr u32][value_count u8][label_ink u8][row_id u8][string_index u8]`, a linked list keyed on `row_id` |
| `0x801E442C` | string pointer table; value string = `strings[string_index + value + 1]` |

| row | choices | config word |
|---|---|---|
| Battle Camera | Close / Normal / Far | `0x800846C0` |
| Battle Select Attack | Select / Automatic / Command | `0x800846C4` |
| Battle Command | Directional Buttons / cross-glyph " button" | `0x800846C8` |
| Field Move | Walk / Run | `0x800846CC` |
| Field HP Display | Immediate / Gradual / Display Off | `0x800845C4` |
| Sound | Stereo / Monaural | `0x800846BC` |
| Dual Shock (header, no value) | - | - |
| "  Battles" | Vibration On / Off | `0x800845C8` |
| "  Events" | Vibration On / Off | `0x800845A8` |
| "  Encounters" | Vibration On / Off | `0x800845CC` |

A descriptor node with no layout row exists: "Battle Voices" (Voices On / Off,
`0x800845AC`) - strings present, never displayed in the US build.

**Inks**: labels 7, values 6, the indented Dual Shock sub-rows 5 (the node's
`+5` byte). While the popup is open every non-cursor row drops to ink 0,
except a header row above the cursor.

**Interaction**: Up / Down move the cursor, skipping valueless rows; Cross
opens the popup seeded with the current value; Cross inside writes the popup
cursor **directly into the config word** (committing "Events" to Off also
zeroes the live rumble state `0x8007B92C / 0x8007B930`, on every such
commit, an Off over an Off included); Circle backs out. The picker tests the
confirm mask before the cancel mask, so Cross with Circle on one frame opens
the popup. There is no revert. The popup's x / w `(170, 128)` are static; y / h are
stamped per open: `y = window-48 y + 0x16 + sum of advances above the cursor
row`, `h = choices * 13 - 4`, flipped up by `choices * 13 + 0x1C` when the
bottom would pass y = `0xB0`. `FUN_801D2B44` lists the choices at a 13-px
pitch, text inset `+0x14`, and puts the hand sprite (`FUN_8002B994` kind 0)
at the content origin on the cursor row. `menu_painters` in the retail
differential holds `engine-ui::options_draws_for` to both routines, the ink-0
rows and the popup hand included.

The popup stands in the ordinary window frame, 8 px past its content on every
side, and slides like any other window: the confirm runs `0x801E4E20` (`[01 47]`,
`0x801DAC08`). Both ways out set the screen's phase to `1` (`0x801DACE4`,
`0x801DAD30`), and the frame after runs the settings program `0x801E4E08` again,
which closes the popup and leaves the settings window and the tab where they are.
So the press frame draws the popup still in place over rows already back at
full ink (`OptionsSession::left_popup`), and the popup then slides off with its
choices in it.

**Port**: `engine-menus::options` (`OPTIONS_DISPLAY_ROWS`,
`options_display_rows`, the `OptionsSession` Browsing -> Editing SM,
`options_popup_content_rect`) + `engine-ui::options_draws_for`. Sound drives
libsnd's monaural fold (`AudioSink::set_mono`, per voice only - see
[audio](../audio.md)); Field HP Display sets the
field party HUD's idle delay (`WorldToggles::field_hp_display`, read through
`world_map_panel_host::field_hud_view_mode`: `0x28` frames, `0xA0` frames, or
no HUD - see
[`world-map.md`](../world-map/panel-actors.md#fun_801d0d38---the-field-party-hud)); the rest
persist in the engine's options config file.

The settings window is retail's ten rows on every host. The port's one
engine-only screen, **Key Config**, is not a row: on a host with a keyboard
binding table, Select on the Options screen opens it (retail's picker reads no
Select edge). It reuses window 48 with its sixteen buttons in two columns of
eight at the popup's 13-px pitch.

<a id="dev-menu-event-flag-editor-debug-build-only"></a>

### EVENT FLAG editor (debug build)

The debug build's developer menu lives in the field overlay (0897), not in the
pause menu. Its EVENT FLAG editor is a raw index / value poke tool; two
kernels are ported from the disassembly. Both are arms of the dev-menu
dispatcher, and the `ghidra/scripts/funcs/overlay_0897_*` dumps print them
`0xE818` low (at `0x801DBD04`, `0x801DB8F4` and `0x801DB8B4`; see
[dump-corpus integrity](../../tooling/dump-corpus-integrity.md)) - the VAs below
are the slot-A load base's:

- **Value step** (`0x801EA51C`): `DAT_801f2aa0` moves by Up / Down (`0x8`,
  or `0x80` with Triangle held) and Left / Right (`1`), clamped to
  `[0, 0xFFF]`.
- **List cursor** (`0x801EA10C` / `0x801EA0CC`): the row cursor
  `DAT_801f2e90` steps and wraps across the `'X'` (0x58) end sentinel of the
  stride-`0xA` table at `DAT_801f2e94`.

They read the **packed** pad words from `FUN_8001822C` (`_DAT_8007bb84` edge,
`_DAT_8007b850` held: `0x10` Triangle, `0x1000` Up, `0x2000` Right, `0x4000`
Down, `0x8000` Left). `FUN_801d3444` and `FUN_801d9bbc` are decompiler
fragments of the same dispatcher (a PC-delta exit and a row-text emit), not
functions. Port: `engine-dev-menu::dev_menu_flags` (`edit_flag_value`, `flag_list_prev`,
`flag_list_next`, `EventFlagEditor`); it has no draw code.

## Prize-exchange (ticket-counter) windows

The casino prize counter is hosted in this overlay: its prize table is at VA
`0x801E4518` (PROT 0899 file `0x15D00`), its session is sub-screen `0x20`
(`FUN_801DC1CC`, entered on entry-context kind `7`), and it draws from the
same window pool. Its content renderers:

| renderer | draws |
|---|---|
| Exchange tab `FUN_801DCFE4` (window 43) | "Exchange" (`0x801CEC6C`) at `(WX, WY)` CLUT 7 |
| Gold box `FUN_801DCF84` (window 32) | ICO `0x62` at `(WX, WY+2)` + 8-digit party gold `_DAT_8008459C` at `(WX+0x28, WY)` |
| Coin box `FUN_801DD028` (window 45) | ICO `0x66` at `(WX, WY+2)` + 8-digit coin bank `_DAT_800845A4` at `(WX+0x28, WY)` |
| Points box `FUN_801DCE20` (window 31) | label (`0x801CEA40`) at `(WX, WY)`; 8-digit point-card bank `_DAT_800845B4` at `(WX, WY+0xE)` CLUT 6; "point(s)" (`0x801CEA50`) at `(WX+0x40, WY+0xE)`; hand `FUN_8002B994(1,1, WX+0xE6, WY+0xD)` |
| Item-info `FUN_801DCC20` (window 24) | when an id is staged: `FUN_801D0F1C` (name / description), then the 2-digit bag count (`FUN_80042F4C(id)`, CLUT 6) at `(WX+0x80, WY)`; always a `0x90 x 0x28` box at `(WX, WY+0x38)` |
| Prompt line `FUN_801DCF14` (window 33) | the armed record's trailing string at `(WX, WY)` CLUT 7, with the monospace override (`DAT_80073F20 = 0x10`) set for the draw |
| Message box `FUN_801DCCB4` (window 7) | the [spell level-up notice](magic.md#menu-cast-spell-leveling--the-window-7-notice) |

Dumps: `overlay_menu_801dcfe4.txt`, `_801dcf84.txt`, `_801dd028.txt`,
`_801dce20.txt`, `_801dcc20.txt`, `_801dcf14.txt`, `_801dccb4.txt`.

<a id="these-window-ids-are-shared-not-exchange-only"></a>
The window ids are a shared pool. The town shop's open script
`DAT_801E4E38` slides in `0x20` (32), `0x21` (33), `0x22` (34), `0x28` (40)
and `0x2A` (42) - see [shop.md](../shop.md#mode-select-panel-buy--sell--quit) -
and the only caller that opens window 31 is the shop's buy commit
([shop.md](../shop.md#point-card)). `FUN_801DB380` / `FUN_801DB7F4` are the
shop's sub-screens (they debit the gold purse `0x8008459C`), not exchange
drivers, and `0x801DB510` is interior to `FUN_801DB380`.

`FUN_801DCF14` prints "the armed record's trailing string":
`_DAT_8007B450` points at the armed op-`0x49` opcode's sub-op byte (see
[boot.md](../boot.md) and
[tile-board.md](../tile-board.md#where-the-board-comes-from)), and the string
starts at `_DAT_8007B450 + record[2] + 3`, where `record[2]` is a skip count
the record owns. For a shop record `[count][count x item_id][ASCII name]` that
lands on the vendor name
([`legaia_scene_formats::shop_stock`](../../../crates/scene-formats/src/shop_stock.rs)), which is
why window 33 is the vendor plate in a shop and a prompt line here.

Small sub-screen ticks on the same phase protocol:

- **`FUN_801DD12C`** runs script `0x801E4A78`, then exits the menu with
  `DAT_801E46A0 = 0xF2` + outer exit code `_DAT_8007B43C = 3`.
- **`FUN_801DD1B8`** (script `0x801E4BE0`) and **`FUN_801DD26C`** (script
  `0x801E4CA4`) wait for a confirm / cancel edge
  (`_DAT_8007B874 & (_DAT_800846D0 | _DAT_800846D4)`): the first plays SFX
  `0x20` and requests the prior sub-screen, the second requests sub-screen 5.
- **`FUN_801DD310`** only pumps the window engine `FUN_80031D00`.

Port: `engine-minigames::prize_exchange` (the `FUN_801DC1CC` session) drawn by
`engine-ui::prize_exchange::prize_exchange_draws_for` on both hosts.

<a id="two-more-descriptor-table-renderers-windows-34-and-46"></a>

## Windows 34 and 46

| Window | Rect `(x, y, w, h)` | Class | Renderer |
|---|---|---|---|
| 34 | `(138, 166, 168, 38)` | 4 | `FUN_801D4A80` |
| 46 | `(16, 84, 104, 42)` | 3 | `FUN_801D603C` |

**`FUN_801D4A80` - item / accessory description box** (shop). Returns when the
selected id `_DAT_801E46B0` is `<= 0`. Otherwise:

1. Ink `6`, the item **name** (`0x80074368 + id*0x0C`, field `+0x04`) at the
   content origin.
2. `FUN_80042EE0(id)`; `0x100` means "not held", otherwise it indexes the bag
   count byte at `0x80085959 + result*2`. The count draws at origin `+0x94`
   through `FUN_80034B78`.
3. Ink `7`, the description. When the item record's leading byte is `2` and
   the item-effect `+0x03` index is `< 0x40`, the **accessory-passive**
   description (`0x8007625C + index*0x0C`, field `+0x08`) through the
   segment printer `FUN_8003CD00` at `y + 0x0E`; otherwise the item's
   own `+0x08` string through `FUN_800337B0`. Neither wraps or tests a width
   ([`dialog-font.md`](../../formats/dialog-font.md#item-and-spell-descriptions)).

`FUN_801D603C` - the prize counter's Yes / No confirm. Two labels from
rodata (`0x801CEA84`, `0x801CEA8C`) under a heading (`0x801CEAC8`, "Is this
OK?"), inks `7` / `5`, on a 16 px then 14 px step. Each row is followed by a
cursor sprite whose kind is decoded from `_DAT_801E46D0`:

- bit `0x4000` set - no marker for that row;
- else bit `0x2000` set - kind `(!(w & 0x1000)) << 2`, i.e. `4` or `0`;
- else - kind `(w >> 12) ^ 1` masked to one bit, compared against `0` on the
  first row and `1` on the second.

## Name columns and translated text

None of these surfaces wraps or clips; a name longer than its column draws
over the next one. Each budget is the distance from the name pen to the first
cell the next column can ink, at `DAT_800740E8 = 0`. A number field is a run
of 8-px cells with leading zeros blank, so its first used cell depends on the
value range.

| Surface | Name pen | Next column | Budget |
|---|---|---|---|
| Item list (class `0x1000`) | `WX+0xC` (`0x8003316C`) | 3-cell count from `WX+0x6C` (`0x8003317C`); counts cap at 99 | **104 px** |
| Shop buy list (`0x3000` / `0xA000`) | `WX+0x18` (`0x800335A8`) | 5-cell price from `WX+0x80` (`0x800335B0`) | **104 px** |
| Item info window (17) | `WX` (`0x801D0F8C`) | 2-digit count at `WX+0x7C` (`0x801DCBD4`) | **124 px** |
| Status magic page | `WX+0x10` (`0x801D42EC`) | level string at `WX+0x78` (`0x801D430C`); the element-icon escape counts against it | **104 px** |
| Status moves page | `WX+0x10` (`0x801D44F4`) | 3-cell AP field at `WX+0x82` (`0x801D4538`) | **114 px** (+8 while every cost is under 100) |

A class-`0x6000` row draws a non-equipment item's count from `WX+0x78`
(`0x80033374`), and equipment as a pictogram plus the name at `WX+0x1C` with
no count.

These are the `legaia_font::limits::TEXT_LIMITS` entries `item_list_name`,
`shop_buy_name`, `item_info_name`, `status_magic_name` and
`status_moves_name`; `legaia_font::Font::measure` gives a string's advance.
Dialog and battle budgets are on
[`dialog-font.md`](../../formats/dialog-font.md#line-width-and-wrapping).

## Dialog reading box (`FUN_801D84D0`)

The field dialog pager `FUN_801D84D0` (dialog overlay) draws the message box
with the same emitter `FUN_8002C69C` the menu uses. Geometry from the live
pager context (`*DAT_801C6EA4`) in the `v0_1_tetsu_dialogue_accept` state:

- **Centre rect** = `(ctx+0x12, ctx+0x14, 0xF4, lines*0xF + 5 - 8)` with
  `ctx+0x12 = 0x26`, `ctx+0x14 = 0x10` and `_DAT_801F2740 = 3` lines - the box
  sits at the top of the screen. The skin extends 8 px past the centre rect
  (measured footprint `x 30..289, y 8..65`): the outer 4 px are the tan
  border, the gradient fill covers the centre inflated by 4.
- **Frame** = `ctx+0x10`, read each frame the box has lines
  (`0x801D9958`): `1` draws no frame at all, only the text; `0` draws the
  skin with emitter mode `0x61`; `2` draws it once with mode `0` and clears
  the word (`0x801D99F0..0x801D9A00`); any other value is itself the widget
  record the emitter draws in (`FUN_80034B6C` stages it). Field-VM op `0x4F`
  writes `+0x10`, `+0x12` and `+0x14` together, and the scene reset
  `FUN_8003A024` stores `0` / `0x26` / `0x10`. The opening's title cards run
  `4F 01 38 5A`, frameless text at `(0x38, 0x5A)`; a caption a record moves
  is put back with `4F 00 26 10`. The one other record a script names is
  `0x0B` (`4F 0B 26 50` on the ending's closing card): the dark marble of
  record `0x43` with bit `0x80` of its palette byte raised, which makes the
  border sprites and the fill semi-transparent (`0x8002C874`, `0x8002BEF4`).
  The page mark's X is a constant of the call (`0x10A`), so it does not
  follow a box moved sideways.
- **Interior** = two stacked semi-transparent gouraud `POLY_G4` quads (top
  `(0x18,0x18,0x28)`, bottom `(0x40,0x40,0xA0)`), composing to
  `0.25*back + 0.75*gradient`.
- **Text** = `FUN_80036888(line, 0, 0, ctx+0x12, ctx+0x14 + i*0xF)`, CLUT 7
  (first-line ink at `x 38, y 18`). The pager stores `DAT_800740E8 = 1` before
  each row, so dialogue glyphs advance one pixel wider than menu text - see
  [`dialog-font.md`](../../formats/dialog-font.md#the-field-dialog-box).
- **Advance hand** (page-wait state `0x19`) =
  `FUN_8002B994(1, 1, 0x10A, ctx+0x14 + lines*0xF - 0x13)`.
- **Option picker** = `x 0x26, y 0x94 + ((4-n)*0xF)/2, w 0xF4,
  h 0x38 - (4-n)*0xF` (2..4 options); rows at `x+0x10`, `y + i*0xF`; hand
  `FUN_8002B994(0, 1, x-6, y + cursor*0xF)`.

Port: `engine-ui::dialog_window_chrome_draws_for`,
`dialog_advance_hand_sprite`, `dialog_option_hand_sprite`;
`engine-screens::dialog_screens::dialog_stage_layout` carries the rects for
both hosts, off the register the world keeps
(`DialogState::box_register`, `DialogBoxRegister`). A record the port has
no skin for draws the reading box's.

<a id="inn-stay-there-is-no-inn-screen"></a>

## Inn stay

An inn stay is not a menu. Retail composes it inline in the scene's MAN script
from generic field-VM ops (dialogue, an option picker, the `0x4E` gold gate,
`0x3A` `ADD_MONEY`, fades), and the only inn-specific opcode is the restore:

```text
4C 82 <slot>        ; hp_cur (+0x106) = hp_max (+0x104); mp_cur (+0x10A) = mp_max (+0x108)
```

The slot is a literal operand against the `0x80084708` records, one op per
party member. Charge and restore are decoupled, so a free rest is the same
tail without the gate, and the price is a script literal - there is no inn
cost table. The full flow, the cost scanner (`legaia_scene_formats::inn_costs`) and
the port (`restore_party_slot`) are on [`inn.md`](../inn.md).

<a id="battle-readout-tint-law-the-panels-sibling"></a>

## Battle readout tint

The battle roster panel uses the same tier functions as the field panels.
`FUN_800349EC` / `FUN_80035EA8` return a tier, and retail resolves it by
selecting a 16-entry font CLUT: palette byte `tier + 6`, CLUT at VRAM
`(16 * (tier + 6), 510)`, glyph body = **entry 15**.

| tier | palette byte | VRAM CLUT x | entry 15 | reads as |
|---|---|---|---|---|
| 2 empty / K.O. | 8 | 128 | `(230, 32, 0)` | red |
| 3 status lock | 9 | 144 | `(230, 106, 230)` | magenta |
| 6 caution | 12 | 192 | `(230, 172, 0)` | amber |
| 7 normal | 13 | 208 | `(205, 205, 205)` | light grey |
| 9 danger | 15 | 240 | `(222, 90, 0)` | orange |

From a retail battle frame with a downed third member (its HP **and** MP
numerals on CLUT `(128, 510)`, all three names on `(208, 510)`):

- a downed member's readout is **red**, not greyed;
- a downed member's **name is not tinted**, and its MP field takes the death
  tier even when its own ratio says "normal" - the death override sits above
  the MP tier.

The field party HUD `FUN_801D0D38` has no such override: it stages
`FUN_80035EA8` before the MP pair (`0x801D1114`), so a fallen member's MP keeps
its own tier there, and only the HP pair turns red, through the HP law's
`cur == 0` arm. The retail differential (`field_hud`) holds
`engine-ui::field_hud_readout_inks` to it.

Port: `engine-ui::gauge_fill_color` + `READOUT_NORMAL`.

The tier-7 CLUT is also the ink of every battle caption - the actor and
target plaques, the breadcrumb tabs, the command chips, the move name and the
message bar - and of the menus' body text: a retail frame shows its 5-bit `25`
as `(206, 206, 206)`, never white. The 8x12 numeral cells and the strip's `/`
sprite are decoded under this same CLUT (sub-palette 13), so they already
carry its ink and its `(33, 33, 33)` outline. A tier is a CLUT pick, not a
modulation: the number primitive `FUN_80034B78` and the separator primitive
`FUN_8003C1F8` both pass the staged ink id plus `0x7F86` as the sprite's CLUT
word (`addiu a2,a2,0x7f86` at `0x80034C80`, `addiu v1,v1,0x7f86` at
`0x8003C260`), so each ink brings its own outline and mid-tone, not only its
entry 15. The caution tier's outline is `(66, 66, 33)` and the danger tier's
`(66, 49, 24)`. The port bakes the numeral and separator cells once per
ink-staging id (`save_menu_atlas::atlas_rect_hud_digits_ink` for the HUD
strips, `legaia_font::sprite_cell_ids::ink_numeral` / `ink_separator` for the
menu cells) and draws a cell in the ink's own strip, unmodulated
(`engine-ui::hud_numeral_cell` / `menu_numeral_cell`). Scaling the tier-7 cell
onto another ink (`engine-ui::numeral_cell_tint`) is only the fallback for an
ink no font CLUT carries: it lands entry 15 but not the ink's own outline (the
caution outline comes out `(33, 24, 0)`).

### Status-element badge on the roster panel

`FUN_8002C2E4` draws one element per panel, and its two arms share a seat. The
no-ailment arm is `FUN_8002C488(pen.x + 0x3B, pen.y + 2, 10)` (the `LV`
marker) plus the level at `pen.x + 0x4B`. The matched-ailment arm does
`addiu s1, s1, 0x27` / `addiu s2, s2, -0x4` and calls
`FUN_8002C488(s1 + 0xC, s2, sprite)`, so the badge lands at `pen + (0x33, -4)`.
With the pen at the name seat `+(5, 4)` that is panel-relative **`(56, 0)`**;
the badge is a 48x16 cell, running to `104` on a 102-wide plate.

Capture: a frame with a downed third member queues widget record `0x20` as a
48x16 `SPRT` at `(267, 164)` with CLUT `(288, 511)` (sub-palette 18), with
panel backgrounds at `(7, 164)` / `(109, 164)` / `(211, 164)`; the badge reads
`Faint`. A host that cannot bake the cell (the atlas slice must be rooted at
the row-511 CLUT extension) falls back to a text tag centred in the same cell.

<a id="the-party-surface-is-an-exclusive-seat-like-the-plaque"></a>

### Party panel slot

The sparring-tutorial prompt (`battle_tutorial::BoxStyle`) bottom-anchors at
`0xCC` / `0xB0` / `0x9A`, and its skin extends 8 px past the centre rect. A
one-line style-2/3 box spans `186..212` - through the active-actor bar at
`188..208` and inside the roster panels' `164..212`.
`engine-ui::BattleHudFrame::host_box` carries the live box's centre rect and
the builder omits whichever party surface its inflated footprint covers. The
target cursor's name draws as the target-select plaque (placement record
`0x29`, row `162`; see
[`battle-action.md`](../battle-action.md#the-target-select-plaque-record-0x29)).
