# Field menu: the window system

Part of [the field menu](../field-menu.md): the descriptor table, the live window structs, painter dispatch, which screen opens a window, and the draw primitives and ink CLUTs.

## Window descriptor table

Every menu window - rect plus content renderer - is one record of a 52-entry
table in the menu overlay's data segment, indexed by window id. The base is
VA `0x801E4738`: the window-script runner `FUN_801D6628` passes
`0x801E4738 + id*0x10` to the SCUS window creator `FUN_800326AC`, whose field
reads (`lbu 0x0(s4)` / `lbu 0x1(s4)` / `lhu 0x2(s4)` / `lh 0x4..0xa(s4)` at
`0x800326dc..`, `0x80032874..0x8003288c`) fix the layout:

```text
 +0x0      +0x1       +0x2        +0x4   +0x6   +0x8   +0xA   +0xC
+---------+----------+-----------+------+------+------+------+----------------+
| content | slide    | class u16 | x    | y    | w    | h    | renderer VA    |
| id  u8  | home u8  |           | i16  | i16  | i16  | i16  | u32 (0 = list) |
+---------+----------+-----------+------+------+------+------+----------------+
```

| off | type | field |
|---|---|---|
| `+0x0` | u8 | **content id** - copied into live window `+0x1C` at create (`sb` at `0x80032990`); selects the SCUS content-builder case and gates the [kind-4 kernel](submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) |
| `+0x1` | u8 | slide-home variant (the `< 8` switch at `0x800326e8`: which screen edge a closed window parks against) |
| `+0x2` | u16 | window class: 2 = title tab, 3 = standard, 4 = list page (low byte lands in live `+0x1D`) |
| `+0x4..+0xb` | 4 x i16 | `x, y, w, h` - the **content** rect the renderer receives |
| `+0xc` | u32 | content-renderer VA (a menu-overlay function); `0` = a list window the content builder fills |

Facts about the table:

- **Extent** is structural: record 52 fails the rect / renderer validity
  envelope.
- **Content ids** are non-zero exactly on the renderer-less list windows:
  15 (Items Use list) = `3`, 16 (Throw Out) = `0x22`, 18 (spell list) = `5`,
  11 (Door of Wind) = `0x19`, 23 (Equip candidates) = `0x15`, 38 (price-gated
  bag list) = `2`, 40 (shop list) = `0xB` - the id space of the kernel
  allowlist at `0x80073E1C`.
- **Disc vs RAM**: the disc bytes match the resident overlay in the six
  catalogued menu-open mednafen states
  (`menu_{status,equipment,options}_{field,town}`) except id 23's content id
  (rewritten per Equip slot row) and id 49's `y` (178 -> 180).
- **Frame**: the drawn frame extends 8 px past the content rect on every side
  (window 26's content `(14, 38)` frames from `(6, 30)`; GPU-prim scan of the
  `menu_status_town` state, cross-checked against its framebuffer).
- **Not `0x801E473C`**: the decompiled C of `FUN_801D6628` renders the base as
  `&DAT_801e473c + id*0x10`, folding the `x` load offset into the symbol. Read
  as a record base that address is skewed by `+4` - each record would open on
  `x, y, w, h` and close on the next record's head fields. The corpus hex dump
  `ghidra/scripts/funcs/data_801e473c_overlay_operand_table_801E473C.txt`
  carries the skewed address; the record boundary is `0x801E4738`.

Window sets per screen, in draw order, read from the live window lists (each
live window carries its descriptor id). Status / Equip / Options come from the
mednafen states above, Items / Magic from PCSX-Redux pad walks
(`scripts/pcsx-redux/autorun_menu_screen_dump.lua`):

| screen | windows (draw order) |
|---|---|
| top-level | 50 command list `(24,24,104,94)` -> `FUN_801CFD68`; 49 money / play-time `(24,178,104,24)` -> `FUN_801D0148`; 51 party panel `(144,24,152,180)` -> `FUN_801D030C` |
| Status | tab 3 -> `FUN_801DCAD8`; 26 party list `(14,38,60,38)` -> `FUN_801D2094`; 27 pager `(14,92,60,10)` -> `FUN_801D30A4`; 30 summary `(14,134,60,70)` -> `FUN_801D31EC`; 28 main panel `(90,16,218,188)` -> `FUN_801D33D8` |
| Equip | tab 2 -> `FUN_801DCA94`; 21 party `(14,42,80,38)` -> `FUN_801D2094`; 23 candidate list `(174,22,132,182)` (renderer-less); 22 main `(14,96,292,108)` -> `FUN_801D21C0` |
| Options | tab 4 -> `FUN_801DCB1C`; 48 settings `(24,40,256,148)` -> `FUN_801DCEF0`; 47 value popup `(170, *, 128, *)` -> `FUN_801D2B44` (y / h stamped per open) |
| Items | tab 0 -> `FUN_801DCA0C`; 13 command `(32,44,80,38)` -> `FUN_801D0D18`; 15 item list `(174,22,132,182)` (renderer-less); 17 info `(14,108,144,40)` -> `FUN_801DCB60` |
| Magic | tab 1 -> `FUN_801DCA50`; 18 spell list `(174,22,132,182)` (renderer-less); 19 caster `(14,40,144,96)` -> `FUN_801D2C98`; 20 spell info `(14,152,144,52)` -> `FUN_801D2E74` |

## Live window structs

Windows are a doubly-linked list of `0x5C`-stride structs (at `0x800AB7BC..`
in the captures):

| off | field |
|---|---|
| `+0x0` / `+0x4` | next / prev |
| `+0x8` | descriptor id |
| `+0xa..+0x11` | the **live** rect (`x, y, w, h`) - the animated position |
| `+0x18` | list node pointer (list windows) |
| `+0x1C` / `+0x1D` | content id / class byte |
| `+0x20` | slide motion (zeroed by script op 6) |
| `+0x28` | content-renderer VA |

Windows slide to the nearest screen edge on exit and park offscreen (x = 332
right, x = -124 left, y = 240 bottom). The parks are measured off the display
box at scratchpad `0x1F800388..0x1F80038E`, which every field, overworld, menu
and shop state holds as `(0, 4, 0x140, 0xE4)`: the bottom park is `0xE4 + 0xC`,
so the Items info window (`y = 108`) leaves at 11 px a frame. The top-level
windows 49 / 50 / 51 stay parked while a sub-screen is up.

The money / play-time box (49) slides off the record the menu open rewrites
(`FUN_801DC6B4` state 0, `0x801DC810..0x801DC844`: `y = 0xB4`, `h = 0x18`,
then `y -= 0xE`, `h += 0xE` with the casino coin row), not off the disc's
`y = 178`: with the coin row it runs from `0xA6` to its park at 6 px a frame.

**Overlap order.** The create `FUN_80032434` keeps the list sorted by
ascending id (`0x80032528..0x8003255C` inserts before the first node whose id
is not below the new one), the draw walker `FUN_80031D00` walks it in order,
and every window's primitives are linked into the same ordering-table slot
(`FUN_8003D2C4` on `*(0x1F8003F4) + 4`, `0x8002C90C`), which draws the last
linked first. So where two windows overlap, the **lower id is on top**: a
closing item list (15) covers the party panel (51) sliding in under it, and
the closing command window (13) covers the root list (50).

**The typewriter kind has no producer.** The walker's kind-`1` arm
(`0x800321F0..0x800322DC`) is a typewriter: it draws nothing while the total
`+0x14` is zero or the slide word `+0x20` is non-zero, and otherwise the
reveal counter `+0x1E` steps once a frame and is walked over the
record string's length-prefixed segments, each segment drawn on its own row
`0xE` px below the last and the segment the counter stops in drawn partly;
when the counter reaches the total at `+0x14` the node turns to kind `0x11`,
which a press under the record's masks turns to `0xD`
(`0x80032340`). A static sweep finds nothing that registers a kind-`1` node.
The `FUN_8003541C` call sites in `SCUS_942.54` and the mapped overlays pass
the kind `0`, `0xC` or `0xD` as an immediate or a zeroed register, or (in
`FUN_801D8DE8`) a record's default kind `0` / `13`, an id offset `3..6` or
one of the literals `6` / `7` / `9` / `0x1E`. The menu window table's content
ids are the list ids above, and field 0897's six `FUN_80032434` calls read
kind `0` configs (`0x801F2B98`). The port therefore draws no kind-`1` node:
`menu_list_rows::text_actor_arm` names the arm and nothing builds one. A
node the game builds at run time could still reach it, and a capture of a
`gp+0x148` list holding one would reopen the question.

### Window-script runner (`FUN_801D6628`)

A sub-screen opens and closes windows by handing `FUN_801D6628` a script of
4-byte entries `[op u8][window id u8][arg u16]`, op `0` terminating; the op
jump table is at `0x801CED70`. Ops the pause screens use:

| op | effect |
|---|---|
| 1 | create if absent + slide to the descriptor home rect |
| 2 | open at a packed position |
| 3 | poke live-window byte `+0x1D` |
| 4 | close (slide out) |
| 5 | close all |
| 6 | zero live `+0x20` (snap the slide) |
| 8 | destroy |
| 9 | create + slide to `arg` |
| 0x0A | destroy + re-create in place (content refresh at the animated position) |

The format and the full program table are on
[`window-script.md`](../../formats/window-script.md). The field overlay's
dispatcher at the same VA is a different image (see
[Overlay identity](../field-menu.md#overlay-identity--va-aliasing)).

### Which painter draws a descriptor (`renderer_va` dispatch)

Retail resolves the renderer per window, not per screen: `FUN_800326AC` copies
descriptor `+0xC` into live `+0x28`, and the per-frame walker `FUN_80031D00`
calls it indirectly (`lw v0,0x28(s4); beq v0,zero,..; jalr v0; move a0,s4` at
`0x80031E30..0x80031E44`). A `0` is a renderer-less list window.

The port mirrors that step in
[`engine-ui::menu::window_dispatch`](../../../crates/engine-ui/src/menu/window_dispatch.rs):
`painter_for_renderer_va` maps a renderer VA to its painter, `painter_at`
resolves one id through a parsed table and refuses a descriptor whose renderer
is not the painter the caller expected, and `menu_window_painters` reports
every window the crate can paint. Keying on the renderer means:

- The six plain title tabs are one painter. `FUN_801DCA0C` / `CA50` / `CA94` /
  `CAD8` / `CB1C` (tabs 0..=4) and `FUN_801DCFE4` (window 43) are the same 17
  instructions with a different string pointer; all resolve to
  `title_tab_draws_for`.
- The two counter windows differ only in data. Window 32 reads party gold
  `_DAT_8008459C` with pictogram `0x62`, window 45 the coin bank
  `_DAT_800845A4` with `0x66`; `CounterSource` tells the host which total to
  feed.

Both hosts draw the pause tabs, the shop's vendor plate / purse / item-info /
sell-quantity windows, the recipient picker (window 36,
`recipient_picker_draws_for`) and the prize counter through this dispatch at
the disc-parsed rects. Shop composition is on
[shop.md](../shop.md#screen-composition).

### Which screen opens a window

The descriptor says what a window looks like; the **open script** says which
screen shows it. Every `jal 0x801D6628` in the overlay carries its script
address in `a0`, so decoding those scripts and mapping each call site back
through the sub-screen table gives a complete window -> screen map from the
bytes alone. A window no `01 <id>` command names is never created. A second
sweep - every `sw rt,0x46a4(rs)`, the writers of the selector `DAT_801E46A4` -
pins which sub-screen each site requests (66 writers).

| Window | Script | Sub-screen | Screen |
|---|---|---|---|
| 5 | `0x801E4BD4` | `3` (`FUN_801D6D38`) | battle-start ready check; reached from the root picker's cancel when the entry-context kind is `0x0D` (`0x801d6cf8..0x801d6d18`) |
| 6 | `0x801E4BE0` | `4` (`FUN_801DD1B8`) | briefing notice; the entry screen for kind `0x0D` (selector written only at `0x801dc8e4`) |
| 7 | `0x801E4D50` / `0x801E4D78` | `0x10` / `0x11` | spell level-up notice after a menu cast |
| 8 | `0x801E4C60` | `0xA` | art-learned notice after a Hyper-Art book |
| 24 + 25 | `0x801E4DC8` (loaded at `0x801d9d00`) | `0x14` (`FUN_801D9C14`) | the Equip screen's candidate step |
| 31 | `0x801E4EDC` / `0x801E4EA8` | `0x1D` / `0x1C` | the shop's Point Card toast |
| 41 | `0x801E4E64` | shop entry | the shop's party stat compare |
| 46 | `0x801E4F2C` | `0x20` (`FUN_801DC1CC`) | the casino prize counter's Yes/No confirm (selector written only at `0x801dc8cc`, on kind `7`) |

Notes on those rows:

- **Window 25 is an Equip window.** Its id appears in exactly one `01`
  command in the overlay; the shop's own stat compare is window 41, and the
  shop's recipient sub-screen adds only window 36.
- **Windows 5 / 6 belong to entry-context kind `0x0D`**, a scripted pre-battle
  party menu. Window 5's two headings are the ready check whose Yes exits
  into the fight (its rows step on Up / Down through the list kernel
  `FUN_801D688C`, two rows, wrapping, with confirm and cancel tested ahead of
  any move); window 6's six labels are the matching briefing - six
  static VAs in the overlay's own pool (`lui a0,0x801d` + `addiu` pairs at
  `0x801d636c..0x801d6448`), not content the entry-context record owns.
- **Window 31** is opened by both shop buy commits with a one-command script
  (`01 1F` + terminator), from the quantity commit `FUN_801DB7F4` and the
  recipient picker `FUN_801DB380`, which then park until a confirm / cancel
  press. See [shop.md](../shop.md#point-card).
- **Window 46**: `FUN_801DC1CC` hands the runner `0x801E4F2C` (`01 2E 00 00`)
  at `0x801DC3F4..0x801DC41C`, staging the state word `_DAT_801E46D0` at
  `0x801DC414`. A `04 2E` close command at `0x801E4F38` has no reference in
  any image.

#### Scripted menu opens (entry-context kinds)

A field script can open the menu without a Start press. Op `0x49`'s Idle arm
spawns the same subsystem actor the pad path spawns
(`FUN_80020DE0(0x8007065C, *0x8007C34C)` at `0x801E0998..0x801E09A4`, against
`0x801D0324` on the pad path) and parks the operand pointer in `_DAT_8007B450`
(`0x801E09A8`). The actor's enter half `FUN_801F1278` stores handler `7` into
`+0x50` (`0x801F140C`) and zeroes `+0x54` (`0x801F141C`) before it reads the
signed 14-byte table at `0x801F33A4` (`0x801F1468`); a `-1` row only skips the
overwrite (`0x801F1470`). Handler `7` is the state pick `FUN_801F1F4C`, which
with a park live moves on to `0x30`, the pause-menu session `FUN_801ED308`.
The menu's entry decode then picks the screen off the record's kind byte:
`0x19` (save-card driver) for a save point's `49 01`, the notice panel for
`49 0D`, sub-screen `0x20` for kind `7`.

Release is the dispatcher's retire arm: the session's last phase clears the
cursor context's `+0x3E` (`0x801ED52C`), `FUN_801F159C` retires the actor and,
with the park still live, stores the Done sentinel `1`
(`0x801F1678..0x801F16AC`); the op's Done arm zeroes it (`0x801E08D8`). The
two SCUS leaves that zero `gp+0x138` are not on this path (`FUN_8003540C` has
no reference on the disc; `FUN_800353E0` is reached only from the scene
loaders at `0x8003B2C8`, `0x80055FC8`). Capture:
[`autorun_save_point_press.lua`](../../../scripts/pcsx-redux/autorun_save_point_press.lua)
at the `town01` save point logs the park store, the enter half, the state pick
and game mode `23` with no Start press.

Port: `World::scripted_menu_open_pending` is the press; every host opens the
menu on it (no Start edge, no engagement refusal, no confirm cue).
`FieldMenuSession::open_entry_screen` opens a kind-`1` menu straight on the
Save sub-session, and carries the `Notice` (entry) and `ReadyConfirm`
(root-cancel) phases for kind `0x0D`; their labels are read from the PROT
0899 image (`pause_screens::ContextLockedLabels`).
`World::release_menu_entry_context_park` resumes the parked op on close. A
save point carries no text, so its interaction record is installed by
`man_field_scripts::placement_scripted_menu_record`.

The talk that reaches the press holds on it while the menu is up
(`World::menu_press_park_live`), as retail's op `0x49` holds on any live park
word, and takes the Done on the first step after the close. A talk that ended
at the press instead left the Done standing with no context to take it, and
the next talk to reach an op `0x49` read it as its own: `town0c`'s Variety
Store merchant (P1[42]), talked to after the village save point (P1[44]),
skipped his shop and went straight to the line after it.

### Ported painters

The table's content renderers for windows 5 (`FUN_801D61B0`), 6
(`FUN_801D6360`), 7, 8, 24, 31, 32, 33, 34, 36, 37, 43, 45 and 46, plus the
bottom-clipped box emit `FUN_801E4140`, are draw-list builders in
[`engine-ui::menu::window_painters`](../../../crates/engine-ui/src/menu/window_painters.rs)
(windows 25 and 41 in `menu::equip_stat_compare`). Every window painter
is reached by a screen on both hosts. The port keeps the pen arithmetic, the
state-word rules and the ink word `DAT_8007B454` as each draw's colour. Most
text is ink `7` (white). The **accent pen** `6` (`PAINTER_INK_ACCENT`, the same
colour as a rising stat) covers window 34's item name and owned count, window
24's count and window 31's number; the **choice ink** `5`
(`PAINTER_INK_CHOICE`, teal) covers the two choice labels of windows 46 and 5,
staged before the first label and held through the second. Each window
restores `7` afterwards. The byte some painters stage at `DAT_80073F20` is the
string writer's width-table entry for byte `0x04` (`0x80073F1C + 4`), not a
mode; no string these windows draw carries that byte, so the port drops it.
The retail differential `crates/retail-exec/tests/menu_painters.rs` holds
every painter here to its routine, ink included.

`FUN_801E4140` is not a painter. Past its `y < 0xF1` guard it calls the
fill-state setter `FUN_80034B6C` and the box writer
`FUN_8002C69C(x, y, w, h)`. `a0` / `a1` are untouched from the prologue to the
setter's `jal`, so the setter receives the caller's first two arguments - a
mode selector and a packed RGB word (`0x44`, `0x02202020` at the menu call
site), which the decompiled C drops. The pair is a **shaded colour fill**, not
the gold 9-slice border, and `FUN_8002C69C` inflates its rect by 8 px per
side, so the guard tests the content y. The port is `guarded_box_rect`, which
no host calls (see [Engine port](../field-menu.md#engine-port)).

Three rules the shop-side painters encode:

- **Window 36's character mask is a table, not a shift.** `FUN_801D56FC`
  indexes four bytes at `0x801E43F0` (`01 02 04 00`). Classes `0..=2` agree
  with `1 << class`; class `3` gets mask zero and matches no equipment, not
  even the "any party member" mask `7` of
  [equipment-table.md](../../formats/equipment-table.md). A row that fails the
  mask is drawn at ink `0`, not skipped.
- **Window 37's sell total is halved**: `FUN_801D5944` multiplies quantity by
  unit price and arithmetic-shifts right by one.
- **Window 37's digit field is a ladder**: it starts at 4; `>= 100` and
  `>= 1000` each add one, and `>= 10000` assigns 5 before those two still add -
  widths 4 / 5 / 6 / 7, so a four-digit price reserves six cells.

### Frame and interior

The frame chrome and the navy filigree interior come from the system-UI TIM
at `PROT.DAT[0x018E0]`, CLUT row 2: gold-bronze 9-slice tiles plus the 32 x 32
marbled-blue patch at texels `(128, 0)`. Under every menu frame retail's
window drawer `FUN_8002BDC4` runs the **class-0 fill**: 32-texel columns and
bands of the patch, each band a neutral-grey gouraud ramp from `0x40` at the
frame's top to `0x88` at its bottom in steps of `0x900 / h` (the 204-tall
status window of `menu_status_town` draws seven bands
`64, 75, 86, 97, 108, 119, 130 -> 136`).

Port: `engine-ui::menu_window_chrome_draws_for` frames each window;
`nine_slice_panel_into(.., tile_filigree = true)` runs the fill through the
battle banners' kernel `battle_hud_chrome::class0_fill_draws_at` over
`SaveMenuAtlasRects::panel_filigree`. The save / load screen keeps the
gradient-baked `panel_interior` variant.

The band grey modulates the patch the way every textured primitive is
modulated: the 5-bit texel times the colour word, truncated, `(T5 * C) >> 7`.
The result sits on the 5-bit grid, a grid step below an 8-bit multiply where
the product's fraction is large - `menu_options_field` reads `(16, 24, 123)`
where an 8-bit multiply drew `(21, 29, 125)`. Both play hosts tint their
overlay through `legaia_render_kernels::ui_tint` (the native text shader's
WGSL is generated from it, the browser's tinted atlases come from it through
the wasm runtime), retail's 5-bit law by default and the plain multiply behind
`Renderer::set_ui_psx_tint(false)` / `set_ui_psx_tint(false)` on the page.
The engine's text inks are stored on the 5-bit grid (`T / 31`) so the law
lands each on its CLUT entry exactly.

## Draw primitives + CLUT staging

| tag | function | signature | notes |
|---|---|---|---|
| STR | `FUN_80036888` | `(str, count, 0, x, y)` | proportional string; tokens: `0x7c` = line break (`y += 0xe`, x resets), `0xcf b` = set text CLUT inline, `0xce b` = inline icon / number via aux record `b` of `0x80074050` (`[i16 ico_code, u8 x_advance, i8 dy]`; a zero code draws a number variable) |
| ICO | `FUN_8002c488` | `(x, y, code)` | one UI-icon sprite; 12-byte records at `0x800732a4`: `+3` CLUT byte, `+4..+7` U/V/W/H, `+8/+0xa` baked dx/dy (codes `0x86..0x8a`, texpage from `0x80073db8`) |
| NUM | `FUN_80034b78` | `(value, digits, x, y)` | decimal digits against the powers-of-ten table `0x80073dcc`; fixed 8-px cells, right-aligned, leading cells blank |
| CUR | `FUN_8002b994` | `(kind, mode, x, y)` | 16x16 cursor; 4 records x `0x18` at `0x80073d18` (`[frames u8, clut u8, period i16, last_xy 2 x i16, frame UVs 4 bytes each]`): kind 0 pointing hand `(152,64)`, 1 two-frame `(224/240,64)`, 2 left triangle `(168,8)`, 3 right triangle `(168,40)`, all CLUT row 7. Mode 1 animates (0..2-px bob from `0x80073d78`), 0 is static |

The ICO CLUT byte: `& 0x7f` = a row at VRAM y 511; bit `0x40` = the alternate
encoding `(896 + (b&3)*16, 0x1F2 + ((b&0x3f)>>2))`; bit `0x80` = blend.

The text palette is staged in **`DAT_8007b454`**; the in-primitive CLUT
halfword is `index + 0x7f86`. Only the string primitive reads it (at
`80036b74`) - icons take their CLUT from the `0x800732a4` record and numbers
from `gp+0x13c` - so a write just before an ICO / NUM draw is staging the
*next* string.

The menu overlay's own literals open with `@` (`"@Equip"`, `"@Status"`,
`"@Best Equipment"`, `"@Use"`, `"@Yes"`, ... in PROT 0899's data segment;
`FUN_801DCA94` passes `0x801CE9E0`, which reads `@Equip`). `@` is a blank
cell of width `0`, so STR draws nothing for it and advances the pen by the
glyph pad alone: each such label's first glyph lands one pixel right of the
pen its caller passes. Strings from SCUS tables (item, spell and character
names) carry no lead. Port: `engine-ui::menu::window_painters::menu_string_lead`,
taken by the title tabs and the Equip screen's `Best Equipment` header.

### Ink CLUT rows

The staged index selects a 16-colour CLUT at VRAM `(16*(6+index), 510)`. The
main ink is palette **entry 15**; entries 12..14 are the outline / shade ramp.
Entry-15 values from the `menu_status_town` VRAM:

| index | entry-15 RGB | role |
|---|---|---|
| 0 | `(132,132,132)` | grey (disabled / non-selected rows) |
| 1 | `(107,107,231)` | lavender (command labels, falling stat) |
| 2 | `(231,33,0)` | red (0 HP) |
| 4 | `(107,222,107)` | green (skill passives, MP Used) |
| 5 | `(66,222,222)` | teal (separators, parenthesised base values) |
| 6 | `(231,173,0)` | gold (caution tier, headers, accent) |
| 7 | `(206,206,206)` | white (default text) |
| 9 | `(222,90,0)` | orange (danger tier, moves header) |

<a id="hp--mp-health-tier-inks"></a>

### Health-tier ink (`FUN_800349EC` / `FUN_80035EA8`)

HP and MP number fields (current **and** max) take their ink from two SCUS
functions. Both take a character index, resolve the record at
`0x80084140 + id*0x414`, compare the **live** pairs, and use integer shifts of
the max (`srl 2`, `srl 1`) with a strict `max_frac < current` test - an exact
quarter or half falls in the lower tier.

`FUN_800349EC` (HP, `+0x104` max / `+0x106` current) runs five tests in order.
The ailment arm sits between the two HP thresholds, so a character under a
quarter HP stays orange while poisoned:

| Test | Ink |
|---|---|
| `hp == 0` | `2` (red) |
| `hp <= max/4` | `9` (orange) |
| `+0x12E != 0` (the battle-status halfword) | `6` (gold) |
| `hp <= max/2` | `6` (gold) |
| otherwise | `7` (white) |

`FUN_80035EA8` (MP, `+0x108` max / `+0x10A` current) has no zero case and no
ailment arm: `mp <= max/4` -> `9`, `mp <= max/2` -> `6`, else `7`. An empty MP
bar is orange, not red.

Port: `engine-ui::{menu_hp_ink, menu_hp_ink_with_status, menu_mp_ink}`; the
party view structs carry `+0x12E` as `status`. The battle HUD's resolution of
the same tiers is [battle readout tint law (the panel's sibling)](other-windows.md#battle-readout-tint-law-the-panels-sibling).
