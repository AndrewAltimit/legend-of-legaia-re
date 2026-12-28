# Field menu: the pause menu and the Status screen

Part of [the field menu](../field-menu.md): the top-level pause menu, the tab banner, the status satellites and the status main panel.

## Top-level pause menu

Three windows: 50 command list, 49 money / play-time box, 51 party panel.
Dumps `overlay_menu_801cfd68.txt` / `_801d0148.txt` / `_801d030c.txt`.

**Command list (id 50, `FUN_801CFD68`)**: seven rows at
`(WX+0x14, WY + n*0xe)` - **Items, Magic, Equip, Status, Options, Load,
Save** - CLUT 7. The selected row draws the hand at `(WX, row_y)` via
`FUN_8002b994` (skipped when `DAT_801e46bc` bit `0x4000` is set; bit `0x2000`
selects the dimmed variant). Two rows grey to CLUT 0 when blocked: **Load**
when the entry-context pointer `DAT_8007b450` targets an `0x0D` byte,
**Save** when the save-enabled flag `DAT_8007b6a8` is clear. The confirm arm
applies the same two gates in the same order, so no row draws white and then
buzzes.

`DAT_8007b6a8` is per-scene: the MAN header bit `[0x01] & 1`
(`legaia_scene_formats::man_section::ManHeader::low_flag`) seeds it. The bit is set on
the three kingdom world maps and clear on every field scene, so Save is grey
everywhere but the overworld.

The seven labels are NUL-terminated strings in the overlay's leading rodata
pool: `@Items` at `0x801CE9D0`, then `@Magic` / `@Equip` / `@Status` /
`@Options` / `@Load` / `@Save`. Each pointer targets the leading `0x40` (`@`)
byte, which nothing strips: neither the expander `FUN_80036514` nor the
renderer `FUN_80036888` tests for it, and it is a blank glyph of width `0`, so
it draws as a one-pixel advance (`widths[c] + pad + 1`). Every pool string's
first visible glyph therefore sits one pixel past its pen - the root rows ink
from `WX + 0x15` on a `sol_to_karisto_worldmap` capture, against the
`WX + 0x14` pen. The port's pool readers (`pause_screens::menu_overlay_string`,
`shop::ShopLabel`, `pause_screens::menu_overlay_bytes`) keep the byte so the
host font places each line the same way. The same pool (`0x801CE81C..0x801CEC78`)
holds the options choices, the stat labels (`ATK` / `UDF` / `LDF` / `SPD` /
`INT` / `AGL`, `Experience`, `Next Level`) and the shop / equip / status
command strings. The battle overlay (PROT 0898) keeps its own pool at
`0x801F4B98..0x801F4D2A` (`Spirit` / `Defense` / `Escape` / `Begin` and the
result messages; the `Attack` / `Arts` / `Magic` / `Item` ring labels are
sprites). These pools are what the translation pipeline's `ui_menu` section
patches in place ([`ui-strings.md`](../../tooling/translation/ui-strings.md)).

**Money / play-time box (id 49, `FUN_801D0148`)**: money pictogram (ICO
`0x62`) at `(WX, WY+2)`, amount as an 8-digit field at `(WX+0x28, WY)`. When
the casino-coin flag `FUN_8003ce64(8)` is set a coin row follows: ICO `0x66`
at `(WX, y+0x10)`, coin bank `0x800845A4` 8-wide at `(WX+0x28, y+0xe)`. The
play-time row draws ICO `0x63` at `(WX, y+0x10)` and the clock from the 60 Hz
counter `0x80084570`: hours 3-wide at `+0x20` (clamped 99, then minutes /
seconds pin 59), colon glyphs (`FUN_8003c1f8` code 9) at `+0x38` / `+0x50`,
zero-padded 2-wide minutes / seconds (`FUN_80034e4c`) at `+0x40` / `+0x58`.
The counter is read on every draw (`lw v1,0x430(s4)` at `0x801D0204`, `s4 =
0x80084140`) and runs while the menu is open, so the clock ticks on the open
menu; the port reads the world's live counter, not a copy taken at the open.
With the coin row the live window grows past its descriptor rect
(`(24,166,104,38)` against `(24,178,104,24)`).

The rect is the menu-open state's, not the descriptor's: `FUN_801DC6B4`
state 0 first raises system flag `8` when the coin bank `0x800845A4` is
non-zero (`0x801DC7EC..0x801DC800`, never cleared), then stores the
descriptor's `y = 0xB4` and `h = 0x18` (`0x801DC810..0x801DC820`) and, with
the flag set, `y -= 0xE`, `h += 0xE`. So the box draws at `y = 180` without
coins (the disc's `178` never shows) and grows upward one row with them; a
`sol_to_karisto_worldmap` capture of a coin holder's root menu has the gold,
coin and clock values inking from y `168`, `182` and `196`. Port:
`BootSession::open_field_menu` raises the flag,
`engine-ui::pause_menu::money_box_rect` applies the rewrite, and
`field_menu_draws_for` / `field_menu_icon_sprites_for` draw the coin row.
Disc-gated oracle:
`pause_learned_content_ladder::a_coin_holder_s_root_menu_shows_the_coin_row`.

**Party panel (id 51, `FUN_801D030C`)**: one block per roster member (ids
`u8[3]` at `0x80084598`, count `0x80084594`) at stride `0x3e`:

| element | position | source |
|---|---|---|
| name | `(WX+0x10, Y)` | record `+0x2A7` |
| LV icon (ICO `0x0a`) + 2-digit level | `(WX+0x70, Y+2)`, `WX+0x80` | `+0x130` |
| HP label (ICO `0x3f`), current / slash / max | `(WX+0x28, Y+0x11)`; `WX+0x38` / `+0x58` / `+0x60` on row `Y+0xf` | `+0x106` / `+0x104` |
| MP label (ICO `0x40`), current / max | rows `Y+0x1e` / `Y+0x1c` | `+0x10A` / `+0x108` |
| AP gauge (widget kind `0x31`) | `(WX+0x28, Y+0x29)` | persistent AP `+0x10E` |

ICO `0x3f` is the same `(208,86,16,10)` sheet rect as status code `0x07`. HP /
MP values take the [health-tier ink](windows.md#health-tier-ink-fun_800349ec--fun_80035ea8).

<a id="the-party-readout-under-the-pause-wipe"></a>

### Party readout during the pause fade

The field party readout (`FUN_801D0D38`) is gone before the field starts to
darken. A capture pressing the menu button in a retail field state with the
readout up (`scripts/pcsx-redux/autorun_pause_hud_fade.lua`, `town01`) shows
the routine build the panel on the accept tick and never again: the accept
raises the player's engaged bit (`+0x10 & 0x80000`), and from the next field
tick the scene-entry arm rearms the idle countdown to `0x28`, so every frame of
the wipe (screen fade `_DAT_8007B440` from `20` up to `160`) has no readout.
None of the suppress words (`_DAT_8007B868`, the D-pad, the menu lock) is
raised. Both hosts (the play page's overlay included) draw no readout from the
press on.

<a id="the-menu-does-not-open-at-all-while-a-dialogue-is-up"></a>

### Opening during dialogue

Retail has no separate Start handler: the menu-open accept sits in the
pre-movement header of the locomotion controller `FUN_801D01B0`
(`0x801D0250..0x801D02DC`). That function's first test (`0x801D01F0`) branches
out when the player actor's engaged bit `+0x10 & 0x80000` is set - the bit the
touch post `FUN_801D5B5C` raises on every talk and the dialog teardown
clears. A talking player's Start opens nothing and buzzes nothing.

The accept's button is the menu mask `_DAT_800846D8`, which the new-game
init `FUN_80034A6C` seeds to `0x10` (Triangle) and nothing rewrites, widened by
`0x100` (Select) on the fall-through (`0x801D0258..0x801D0284`); retail's
accept never tests Start. A capture over `conc_field_card_boot` pressing
Triangle opens the menu, as one pressing Select does. The port takes Triangle
and its own Start (`legaia_engine_session::MENU_BUTTONS`, both hosts through
`BootSession::claim_tick`); it leaves Select out, since both hosts read Select
held with a Start press as the settings chord.

<a id="which-scenes-the-menu-opens-in"></a>
Because the accept is a leg of `FUN_801D01B0`, the menu opens in every scene
that controller walks, including the three kingdom overworlds - ordinary
`game_mode 0x03` scenes on the same `FUN_801D1344` -> `FUN_801D01B0` chain as
a town. That is the only reason the Save row is reachable. `FUN_801E76D4` is
the top-view debug renderer, not a second controller; see
[`save-screen.md`](../save-screen.md#where-the-save-rows-pad-route-is).

<a id="the-frame-after-the-spawn-and-the-hold-after-the-close"></a>

### The frame after the spawn and the hold after the close

The pause session `FUN_801ED308` runs once a game frame from the field's actor
walk. The pass whose level crosses `0xF2 - 0x70` calls `FUN_801D841C`, which
links the menu actor (`0x801ED3DC`), and the menu actor runs from the next
frame's walk. That next frame is still a field frame: its ticks, its draws and
its `rand()` calls all run, under the curtain one pass darker, and the mode
word moves to `CARD INIT` (`0x16`) at its end. A cold-booted PCSX-Redux run
over `rikuroa` (the free-running comparison's card-load stretch) reads the
field's `79` draws of a frame and game mode `0x16` on the same vsync, one frame
after the spawning pass (grade: capture, disassembly for the link). The port
runs that frame as `PauseWipe::Spawning`: `PauseWipe::menu_spawned` is false
through it, and `BootSession::tick` hands the mode word over as the frame's
world tick returns (`BootSession::finish_pause_spawn`). The retail-faithful
load hold (`LOAD_HOLD_OPEN_VSYNCS`) still counts from the spawning pass.

The screen is black for the whole load. `CARD INIT`'s handler `FUN_8002574C` blanks the display
before it reads the menu overlay from the CD, so the field under the curtain's last level is never
shown. The port holds the wipe at its closed level from the moment the mode word moves
(`PauseWipe`), for a shop as well as for the pause menu.

The curtain starts a game frame after the accept. The accept's own walk runs the subsystem actor's
default handler, the state pick `FUN_801F1F4C`, which raises nothing. At step `2` a run over
`town01_field_card_boot` (`autorun_pause_wipe_step.lua`) reads the accept's cue at vsync `34`, level
`20` at `36`, level `140` at `48` and game mode `0x16` at `50` (grade: capture). The field keeps
ticking until the mode word moves.

The session outlives the menu. On the close it draws one more pass at `0xF2`,
lowers the level by `10 * DAT_1F800393` a pass (phase `4`,
`0x801ED4CC..0x801ED508`) and tears down a frame after the level reaches `0`.
The player's engaged bit the accept raised stays up the whole time, so the
field tick skips the pad controller (`0x801D1694`): no walk, no talk and no
menu accept. The same `rikuroa` run reads the bit up for `30` vsyncs from the
field's return at step `2`, and a Triangle pressed on the return's first vsync
opens nothing. The port keeps the bit up through `PauseWipe::Closing` and one
game frame after it (`BootSession::pause_session_holds_player`). The session's
node is behind the player's in the actor walk. The first field pass draws the
full level, each later pass lowers it by its own step, and the pass that clears
the bit comes too late for the player's tick on that pass: over `conc`, with
Down held, he stands for `15` field passes (`BootSession::finish_pause_pass`). Both
hosts' pad accept (`BootSession::claim_tick`, and the headless `tick`) waits
for it. The page's own menu button (`play_menu_open`) is not a pad press and
is not held.

### Port: session and composition

The port runs the menu as a two-level session owned by
`engine-session::BootSession`, the same on every host:

| Piece | Owner |
|---|---|
| Open gate (mode test + engaged bit; `SceneMode::Field` and `WorldMap`) | `World::field_menu_open_allowed`, called by `BootSession::press_field_menu`; `open_field_menu` re-checks the engaged bit |
| Save / Load row gates | `World::install_scene_save_permission` seeds `party.scene_save_allowed`; sampled with `World::menu_entry_context_kind` into `field_menu::FieldMenuGate` |
| Root list | `engine-menus::field_menu::FieldMenuSession`; `pause_screens::root_menu_confirm_route` decides both row ink and advance-vs-buzz, over `ROOT_MENU_ROUTES` |
| Sub-screen | `engine-menu-runtime::field_menu_dispatch::FieldMenuSubsession`; a confirm suspends the root (`FieldMenuPhase::Suspended { row }`) until the sub-screen ends and `apply_*_outcome` runs |
| Persistence | a finished Save / Load leaves a `save_screen::SaveCommit` on `BootSession::last_save_commit`; the host owns the bytes behind the `SaveRack` |
| Descriptor rects with pinned fallback | `engine-ui::pause_menu::MenuRects` (`MENU_WINDOW_FALLBACK`) |
| Window set, tab painter, draw order, 320x240 stage scale | `engine-ui::pause_menu::pause_screen_draws` + `stage_transform` |
| Top-level content | `engine-ui::field_menu_draws_for` + `field_menu_info_draws_for` (text), `field_menu_icon_sprites_for` (hand, pictograms, labels, `ap_gauge_sprites`) |

A gated row stays navigable and draws grey, matching retail's unconditional
7-row cursor walk. `engine-ui` does not depend on `engine-core`, so each host
projects the session into plain view structs and the shared composition takes
those; the Load / Save sub-screen is the save-select surface
(`SaveScreenFlow::overlay_model` + `save_select_overlay_draws`), shared with
the boot Continue path - see [`save-screen.md`](../save-screen.md). Tests:
`crates/engine-shell/tests/menu_replay.rs` walks all seven rows from
`World::set_pad` alone, and `engine-ui/tests/pause_menu_compose.rs` drives
every screen's composition with no disc, GPU or host. The host-drift row for
the press is in
[`host-drift.md`](../../tooling/host-drift.md#tier-3---simulation-do-both-hosts-feed-the-same-kernel).

## Tab banner

The class-2 title-tab windows (ids 0..=4) draw no 9-slice frame. Their chrome
is the carved brown **plaque**, textured sprites on CLUT row 12 of the
system-UI sheet (`PROT.DAT[0x018E0]`):

| piece | src rect | placement |
|---|---|---|
| left cap | `(208, 64, 8, 20)` | `(WX-8, WY-4)` |
| body tile | `(192, 64, 16, 20)` | tiled from `WX` across the content width (partial remainder) |
| right cap | `(216, 64, 8, 20)` | `(WX+w, WY-4)` |

All five tab renderers stage CLUT 7 and draw the label at `(WX, WY)`. Port:
`engine-ui::tab_banner_draws` + `tab_label_draws`, both taking the same pen.

## Status satellite windows

The three left-column windows of the Status screen:

**Party list (id 26, `FUN_801D2094`)** - shared with the Equip screen's
window 21. One row per roster slot (roster byte `< 3` only) at pitch `0x0e`:
name (`+0x2A7`) at `(WX+6, Yrow)`, always CLUT 7. The focused row draws the
hand at `(WX-0xc, Yrow)`, gated by the focus word `DAT_801E46C4`
(`0x801D2134..0x801D2180`): bit `0x4000` hides it, `0x2000` puts a hand on
every present row, otherwise the low 12 bits pick the row; bit `0x1000` makes
the hand static, and without it the hand bobs.

Every hand in the menu overlay is kind `0` of the cursor primitive
`FUN_8002B994` (`clear a0` ahead of each call), so all of them share one
timer. The cursor word picks the mode (`0x801CFE24..0x801CFE70`): `0` (still)
under bit `0x1000`, `4` on every row under `0x2000`, else `1` on the cursor's
row. Mode `1` steps the timer by the frame step and starts it over when the
hand is called somewhere new (`0x8002BA00..0x8002BA38`), so a moved hand's
bob begins again at the table's first entry; mode `4` stores the play counter
`0x80084570` into it, so every all-rows hand bobs in step; mode `0` leaves it
alone. A few calls pass the mode as a constant instead: the Status page
list's hand is animated (`li a1,0x1` at `0x801D4194`) and the Magic list's
latched hand still (`a1 = 0` at `0x801D42B8`); the shop's quantity window is
animated (`0x801D56D0`).

Port: each pause screen marks the hands it draws with their mode
(`PauseMenuDraws::hands`): the root list, Items (command list, item list,
the throw and use confirms), Magic (caster window, spell list), the target
panels (all-party picks clocked, a staged confirm still), Status (page list,
latched row, party list), Options (settings list, popup) and Equip (party,
slot and candidate lists); the shop's windows carry the mode on their marks.
`engine-screens`' `bob_pause_hands` steps `World::pause_cursor_bob` with the
frame's calls at their stage positions, by the play clock's vsyncs since the
last draw, and moves each by its mode's bob. The hands are drawn at the
position their call passes (a list hand at `X - 6`, `0x80032FB4`); the bob is
added only there. Which list holds the pad (the `0x1000` bit's state) follows
the screen's phase: the list being browsed animates, the one behind it stands
still. In the Status captures `0x1000` stands over both
`DAT_801E46C0` and `DAT_801E46C4` while a page's list holds the pad and is
clear while the pager does.

The retail comparison seats each kind's timer from the state
(`0x801C6010 + kind*4`, taken back by the display lag), since a timer counts
from the call's arrival, which the seed's drive does not replay
(`retail_cursor_timers`, `LEGAIA_SEAT_CURSOR_TIMERS`,
`World::seat_pause_cursor_timers`). Battle states take the same seat: the
item and magic windows' hand is the list kernel's mode-`1` call on the same
kind-`0` timer.

The primitive's quad is 16 pixels wide but spans only 15 texels: `u0` to
`u0 + 0xF` (`addiu v1,t0,0xf` at `0x8002BBF4`) over `x` to `x + 0x10`, while
`v` spans the full 16. Stepping `u` by 15/16 a pixel, one texel column shows
twice and the last never shows; which column doubles is the rasteriser's.
The console starts the interpolator half a texel up and takes the integer
part, so pixel `i` samples texel `(15i + 8) / 16`: columns `0..=8` one to
one, column `8` again, then `9..=14`. The Mednafen captures show it
(`menu_options_town`'s and `menu_status_town`'s hands). PCSX-Redux's software
GPU walks the quad from the left edge's `u` and truncates, so pixel `0` and
pixel `1` both sample column `0` and the hand stands one pixel right of a
one-to-one draw from there (`menu_items_conc_retail`).
Port: `engine-ui::cursor_prim_texel_span` splits each marked draw into two,
columns `0..=8` on the call and `8..=14` nine pixels on; under the PCSX-Redux
capture rule (`ui_tint::truncated_rows`, the image child of a PCSX-Redux
state) the body from `x + 1` and the doubled column `0`.
`bob_pause_hands` applies it after the bob, and the battle item and magic
windows draw their hand the same way. The other `FUN_8002B994` calls take it too: the shop's
hands, the dialogue picker hand and page mark, the tile-board prompt
(`jal` at `0x801EFF48`), the name entry's grid and confirm hands
(`0x801E6C48`, `0x801F0A5C`) and the sparring box's page mark. Two hands go
through other routines and stay one to one: the fishing venues' cursor is
widget record `0x4E` through `FUN_8002C488`, which builds a `SPRT` (code
`0x64808080`, `lui v1,0x6480` at `0x8002C4C0`), a primitive the GPU draws
texel for pixel, so its one-to-one draw is retail's; and the save-select
hand, which is the same `SPRT` (`jal 0x8002C488` with `a2 = 0x4E` at
`0x801E07F8` in the slot grid `FUN_801E06C0`), so it is one to one in retail
too.

**Pager (id 27, `FUN_801D30A4`)** - the folded submenu id picks the label
("Condition" for the status page; Skills / Magic / Moves for ids 1..3) at
`(WX+6, WY)` CLUT 7, flanked by the triangle cursors: kind 2 at
`(WX-0x10, WY-2)`, kind 3 at `(WX+0x3A, WY-2)` (`0x801D3190..0x801D31D0`).
Both take their mode from `DAT_801E46C0`'s `0x1000` bit (still under it,
animated without it) and bob on their own kinds' timers, kind 3 mirrored, so
the two triangles step apart and back together while the pager has the pad.
The port marks them with their kinds beside the hands.

**Summary (id 30, `FUN_801D31EC`)** - name at `(WX, WY)`; LV icon at
`(WX+0x1c, WY+0xf)` with the level at `(WX+0x2c, WY+0xd)`; "ATR:" at
`(WX, WY+0x1a)` followed by the **element icon**, drawn through the
per-character 2-byte string at `0x801E4720 + char*4` (`0xCE 0x1D/0x1F/0x1E`).
Aux records `0x1D/0x1F/0x1E` resolve to ICO codes `0x94/0x96/0x95`
(Vahn / Noa / Gala): 28x12 sprites at sheet V 208 with the alternate CLUT
encoding. Their pixels are in the system-UI extension strip TIM at
`PROT.DAT[0x10178]` (256x32 4bpp, VRAM `(896,448)`); the row-500 palettes are
the CLUT block of the TIM at `PROT.DAT[0x10028]` (rows 498 / 499 / 501 come
from `0x10178` / `0x100D0` / `0xFF80`). A character carrying a Seru gets a
second block: class icon (ICO `0x45`) + Seru name at `WY+0x2f`, its level at
`WY+0x3c`.

<a id="plumbing"></a>
<a id="submenu-dispatch"></a>
<a id="header-row-always-drawn"></a>

## Status main panel (`FUN_801D33D8`)

Window 28, content origin `(90, 16)`. Dump `overlay_menu_801d33d8.txt`.

| Item | Value | Instr |
|---|---|---|
| Menu / party base `s2` | `0x80084140` | `801d33dc` |
| Highlighted record index | `*(u8*)(0x80084598 + (DAT_801e46c4 & 0xfff))` | `801d33f0`, `801d3424` |
| Submenu id | `DAT_801e46c0 & 0xfff`, folded `if id >= 6 { id -= 5 }` | `801d33f4`, `801d3460` |
| Live record base | `0x80084708 + index*0x414` | `801d3440`, `801d3454` |
| Window X `s7` / Y `s8` | `*(i16*)(a0+0xa)` / `*(i16*)(a0+0xc)` | `801d3494`, `801d3490` |

`s8` is a running Y cursor (`+0x13` after the header, then `+0x2f` / `+0x2b` /
`+0x38` between status blocks); `s7` is set to `WX+0x10` for the list pages.

The folded id selects the page (raw ids 6..10 alias onto 1..5):

| id | page |
|---|---|
| 0 or 5 | full status page |
| 1 | skills / accessory-passive list |
| 2 | magic list |
| 3 | moves / arts list |
| 4 | header only |

**Header row** (always drawn, instr `801d3478..801d35c8`):

| element | prim | X | Y | source |
|---|---|---|---|---|
| character name | STR | +8 | +0 | record `+0x2A7` |
| "LV" label | ICO | +0x50 | +2 | icon `0x0a` |
| LV value | NUM | +0x60 | +0 | record `+0x130`, 2 digits |
| class / Seru label | ICO | +0x8a | +0 | icon `0x45` (conditional) |
| class / Seru name | STR | +0x96 | +0 | `*(u32*)(0x801e46d4 + char*4)` |

### Status page (submenu 0 or 5)

**HP row** (`WY+0x13`) / **MP row** (`WY+0x20`), instr `801d35e8..801d374c`:
current at `X+0x30`, max at `X+0x58`, base at `X+0x84` (4-digit NUM);
separators at `X+0x50`, `X+0x7c`, `X+0xa4`, the separator primitive's
8x12 cells `FUN_8003C1F8(6 | 7 | 8)` (`/`, `(`, `)`; `li a0,0x6` at
`0x801D363C`), not font glyphs - the derived-stat rows' parentheses are the
same cells 7 / 8. HP = record
`+0x106 / +0x104 / +0x11c`, MP = `+0x10a / +0x108 / +0x11e`. Current / max
take the health-tier ink; the `/` is white and the whole parenthesised base
group is teal. Fields end flush against their separators
(`180/ 180 ( 180)`).

**AP gauge** at `(X+0x40, WY+0x2d)`, value record `+0x10e`.
`FUN_80034b6c(0x31)` stages the widget kind into `gp+0x14c`; the widget
dispatcher `FUN_8002c69c(x, y, 1, value)` sees kind `0x31`, calls the content
renderer `FUN_8002c0b0(x, y, value)` (dump `8002c0b0.txt`) and falls through
to the table-driven frame. Frame = four 1:1 sprites, CLUT row 4:

| piece | src rect | at |
|---|---|---|
| left arrow cap with the red "AP" chip | `(128,64,24,16)` | anchor |
| trough body | `(128,80,56,16)` | `+0x18` |
| bordered value box (ICO `0x69`) | `(176,64,16,16)` | baked `dx = 0x50` |
| pointed right end (ICO `0x6A`) | `(184,80,8,16)` | baked `dx = 0x60` |

Content:

- **Fill** (`value > 0`): two untextured gouraud quads spanning
  `x+0x1B .. x+0x1B + value/2` (50 px at 100 AP; `value > 100` clamps the width
  to `0xFF` for the wider field-HUD variants), rows `y+5..y+10`, dark red
  `rgb(0x80,0x20,0x10)` to gold `rgb(0xC0,0xA0,0x40)` at the shared middle
  edge and back. Prepended into the frame's OT bucket, so drawn on top of the
  trough.
- **Value**, all at `y+5`: `== 100` draws ICO `0x6B` (`(64,136,16,6)`, CLUT
  row 1) at `x+0x50`; otherwise the tens digit ICO `0x6C+tens` at `x+0x50`
  (when non-zero) and the ones digit at `x+0x56`. Digit records are ten 6x6
  cells at `(64 + 6*digit, 128)`, CLUT row 4.

**Derived-stat grid** (instr `801d3780..801d3b48`): rows at
`WY+0x42 / +0x4f / +0x5c`, two columns. Left: label `X+0`, live value
`X+0x28`, `(` `X+0x40`, growth value `X+0x48`, `)` `X+0x60`. Right: label
`X+0x74`, value `X+0x9c`, `(` `X+0xb4`, growth `X+0xbc`, `)` `X+0xd4`. Live
values (3 digits, clamp 999, white) are the aggregator words
`DAT_801ef088..09c` computed by `FUN_801cf650` (see
[the stat block](equip.md#the-eight-word-stat-block)); growth values are record
`+0x122..+0x12c` in teal.

**Equipment grid** (instr `801d3b4c..801d3dd8`): seven slots, icon + item
name. Icon codes are the fixed array `DAT_801e43f4` =
`[0x24, 0x22, 0x23, 0x25, 0x46, 0x46, 0x46]` (u16); names via
`*(u32*)(0x8007436c + id*0xc)` with `id = record[0x196 + slot_off]`
([`item-table.md`](../../formats/item-table.md)). Slots 0..3 stack at
`X+0 / +0x10` on rows `WY+0x6d / +0x7a / +0x87 / +0x94`; slots 4..6 sit at
`X+0x6a / +0x7a` on rows `WY+0x7a / +0x87 / +0x94`. The codes are 12x12
pictograms on CLUT row 8: weapon fist `(244,36)`, helmet `(244,24)`, body
armour `(232,36)`, boot `(232,48)`, Goods ring `(0,128)`. All seven draw
whether or not the slot is equipped.

**Experience / Next Level** (instr `801d3ddc..801d3e60`): "Experience" at
`(X+0x18, WY+0xa5)` with the 8-digit value (record `+0x0`) at `X+0x78`;
"Next Level" at `(X+0x18, WY+0xb2)` with the threshold (record `+0x4`).

### Magic list (submenu 2)

Instr `801d4098..801d43c4`. `X = WX+0x10`. Header (CLUT 6): "Magic" at
`(X, WY+0x13)`, "MP Used" at `(X+0x60, WY+0x13)`. Rows from `WY+0x28`, pitch
`0x0d`, up to 7 visible, scroll `_DAT_8007bb90`, count `record[+0x13c]`. Per
spell (id `+0x13d`, level `+0x161`): name via `0x800754d0 + id*0xc`
([`spell-table.md`](../../formats/spell-table.md)); level digit at `X+0x78`;
3-digit MP cost at `X+0xa8` via `FUN_80035394`. The selected row draws a
cursor and a CLUT-6 preview line; other rows use CLUT 0. Empty: "-No magic
skills-" at `(X, WY+0x50)`.

### Moves list (submenu 3)

Instr `801d43c4..801d477c`. `X = WX+0x10`. Header (CLUT 9): "Moves" at
`(X, WY+0x13)`, "AP Used" at `(X+0x60, WY+0x13)`. Rows match the arts table
`DAT_80075ec4` (stride `0x14`, [`art-data.md`](../../formats/art-data.md)); up
to 7 rows, pitch `0x0d`. Per art: name (CLUT 7) at `X+0x10`, 3-digit AP cost
at `X+0x82` (halved when record `+0x800` bit `0x800` is set). The selected row
also draws "Command:" (CLUT 1) plus the direction arrows via `FUN_8003c310`
(X step `0xc` per input) and a description glyph. Empty: "You have not learned
any moves."

### Skills page (submenu 1)

Instr `801d3e64..801d4098`. `X = WX+0x10`. Loops accessory equip slots 5..7; a
slot draws only when its passive index is `< 0x40`. Per slot (pitch `0x3b`):
label icon (CLUT 6) at `(X+0x10, Y)`, item name at `X+0x20`, and two
passive-effect lines from `0x8007625c`
([`accessory-passive-table.md`](../../formats/accessory-passive-table.md)) at
`(X+0x30, Y+0xe)` (CLUT 4) and `(X+0x38, Y+0x1c)` (CLUT 7). Empty: "You do not
have any skills."

<a id="scroll-widgets-submenu-2-or-3"></a>
**The list pages' pens are `X = WX + 0x10`** on the instructions above: the Magic
level glyph (`$` + digit, the font's small "Lv", string `0x801E46E0`) at `X + 0x68`,
the MP at `X + 0x98`, the Moves AP at `X + 0x72`, rows from `WY + 0x28` at pitch
`0x0D`. The hand on a list row is `FUN_8002B994` at `(X - 0x14, Y)`; a Magic row's
latch marks it with a second hand three pixels up. The preview under the hand sits
in the box below (`WY + h - 0x28`): a Magic row's name and level in ink 6 and its
info lines at `(WX + 0xC, +0xE)`; a Moves row's `Command:` tag in ink 1, its arrows
from `WX + 0x3C` in the ink its `0xFF XX` markers stage, and its description at
`(WX + 0xC, WY + h - 0x1A)`. A Moves name's `0xCF XX` restages the ink its AP then
prints in, so a Miracle Art's row reads in ink 9. Lines of a `|` string stand 14
apart: the renderer `FUN_80036888` takes the byte `0x7C` itself (`0x80036924`) and
adds `0xE` to its pen (`0x80036934`). `FUN_8003CD00`'s `0x0D` (`0x8003CD84`) is its
step between strings split by a control byte.

**Scroll widgets** (submenus 2 and 3, instr `801d477c..801d4838`): up arrow
(ICO `0x67`) when `_DAT_8007bb90 > 0` and down arrow (ICO `0x68`) when rows
follow, both at `X = WX + (w >> 1) - 4`; scrollbar thumb at
`(WX, WY + h - 0x28)`, length from `w`, `FUN_80034b6c(3)`.

<a id="record-fields-consumed"></a>
### Record fields the panel reads

| offset | field |
|---|---|
| `+0x0` / `+0x4` | cumulative experience / next-level threshold |
| `+0x104 / +0x106 / +0x11c` | HP max / current / base |
| `+0x108 / +0x10a / +0x11e` | MP max / current / base |
| `+0x10e` | persistent out-of-battle AP (0 on a fresh party) |
| `+0x122..+0x12c` | growth-stat values |
| `+0x12E` | battle-status halfword |
| `+0x130` | displayed level |
| `+0x13c / +0x13d / +0x161` | spell count / ids / levels |
| `+0x196..` | eight equip bytes |
| `+0x2A7` | name string |

The page is the picker's second cursor: Left / Right walk it with a wrap, Up / Down
walk the party, and a confirm routes on the page (`0x801DA3C8..0x801DA448`): Magic
and Moves hand the pad to their lists, Skills buzzes, Condition hops to the other
column, which shows the same panel. Port: `engine-menus::status_screen`, with the
list itself a `list_order::ListOrderSession` whose exchanges replay on the record
when it closes. The grid's live words are the stat block `FUN_801CF650` sums
(`pause_screens::menu_stat_block`), not the record's own, so worn gear moves them.

Port of the Status screen: `engine-ui::status_screen_draws_for` (main panel,
off the id-28 origin), `status_satellite_draws_for`, and the sprite passes
`status_icon_sprites_for` / `status_satellite_icon_sprites_for` (labels at
codes `0x0A/0x07/0x08`, pictograms, gauge pieces, hand, triangles, element
icons). Values come from the typed record in `legaia_save`; number fields use
the retail 8-px cells (`num_field_draws`). The gauge fill is a baked column of
the gouraud endpoint colours stretched to `value/2` px with per-row linear
interpolation; retail's GPU sub-pixel truncation is not pinned (both reference
captures hold AP 0).
