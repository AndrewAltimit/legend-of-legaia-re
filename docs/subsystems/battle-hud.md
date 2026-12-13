# Battle HUD and screen chrome

Everything the battle screen draws around the fight: the actor-name plaque, the
party status readout, the command chips, message and intro banners, status and
element badges, the item window and the Arts announcement banner. Retail does
not draw this per frame from game state. It keeps a list of retained text
actors, rebuilds that list from **disc data** at every state transition, and
frames each actor with sprites looked up in two static `SCUS_942.54` tables.
Knowing those two tables - the screen-element placement table and the
widget-class table - is enough to derive every seat, plate and palette below.

The geometry on this page is read out of retail's own display list (see
[Evidence](#evidence-the-display-list-in-a-save-state)), and the port draws the
same surface on both hosts from one shared builder.

## At a glance

| Thing | Where |
|---|---|
| Screen-element placement table | `SCUS_942.54` `0x80076C10`, `0x18`-byte records, 103 initialised; parser `legaia_ui_formats::screen_elements` |
| Widget-class table | `SCUS_942.54` `0x800732A4`, `0x0C`-byte records, `0x9D` records; parser `legaia_ui_formats::ui_widgets` |
| Frame tile-set pool | `0x80073A00` (9-slice sets), cap pairs viewed at `0x80073A60` |
| Sub-draw script table | `PTR_DAT_801F4D34`, battle overlay (PROT 0898) rodata, fifty steps |
| Element raiser | `FUN_801D8DE8(record, mode)` (PROT 0898) |
| Text-actor spawner / sweep | `FUN_8003541C` / `FUN_800355F0` (SCUS); list head `gp[+0x148] = 0x8007B460` |
| Sprite emitters | `FUN_8002C488` (one sprite), `FUN_8002C69C` (sized widget), `FUN_8002BDC4` (window fill) |
| Retained handle list | `ctx[+0x1074]`, forty handles; glide slots `ctx[+0x11B4 + slot * 0xC]` |
| Art | resident system-UI TIM `PROT.DAT` `0x18E0` -> VRAM page `(896, 256)`, CLUT row 511; menu-glyph atlas page `(896, 0)`, CLUT row 510 |
| Port | model `engine-battle-hud`, draw builder `engine-ui::battle_hud::battle_hud_draws_for`, pins `engine-ui::battle_chrome` |

Every HUD element, with its art, placement record, retail draw routine and port module:

| Element | Art / widget record | Placement record | Retail draw | Port |
|---|---|---|---|---|
| Actor-name plaque | gold plate run, widget `0x02` | 68 (`0x44`); 26 (`0x1A`) behind the `Begin` tab | `FUN_801D8DE8` from the action seed `FUN_801E6D84` | `battle_chrome::name_plaque`, `battle_hud::battle_active_actor` |
| Roster panels | 102x48 marbled plate, chains `0x07` and `0x33..0x35` | 6, 78, 79 (`0x06` / `0x4E` / `0x4F`) | sub-draw steps; seats from `FUN_801D84C0` | `battle_hud::battle_panels_visible`, `engine-battle-vm::battle_party_panel` |
| Active-actor bar | blue plate run, chain `0x2B` | 7 | sub-draw step 1, action-SM openers | `battle_hud::battle_readout_bar_slot` |
| Status badge | 48x16 word cells, widgets `0x18..=0x20` | none (drawn off the panel pen) | `FUN_8002C2E4` -> `FUN_8002C488` | `BattleSlotHud::status_element`, `battle_hud_chrome` |
| Element badge | 20x12 cells, widgets `0x8B..=0x92` | none (markup in the name string) | text engine icon escape | `battle_hud::battle_plaque_element_badge` |
| Command chips | blue plate run, widget `0x01`, D-pad glyph | 0..=5 prompt (`Begin` = 1), 8..=11 ring (up / left / right / down), `0x0C..=0x0E` trail tabs | sub-draw steps 0 / 1 | `engine-ui::battle_command_ui`, `battle_hud::battle_command_chips` |
| Target-select plaque | blue plate run | 41 (`0x29`), outgoing copy 42 (`0x2A`) | `FUN_801D5854` target arm | `BattleHudFrame::target_select`, `battle_chrome::target_select_plaque_x` |
| Action target plaque | blue plate run | 81 (`0x51`) | `FUN_801E6D84` | `battle_hud::battle_target_plaque` |
| Move name | plain glyphs, no plate | 76 / 77 (`0x4C` / `0x4D`) | SCUS `0x8004AF44..0x8004AF88` | `battle_hud::battle_move_name` |
| Combo cluster (`HIT` / `TOTAL`) | value-readout sheet | 80 (`0x50`) | `FUN_801E805C` | `engine-battle-vm::battle_value_readout`, `battle_hud::battle_combo_style` |
| AP plate | blue plate | 82 (`0x52`); arts AP bar 15 | sub-draw steps 1 / 9 | `battle_hud::battle_ring_ap_plate_value` |
| Message banner | class-0 window, widget `0x03` | `0x45..=0x4B`, `0x59`, `0x65`, `0x66`; formation line 67 | `FUN_8002C69C` + `FUN_8002BDC4` | `engine-ui::battle_hud_chrome` |
| Intro enemy names | class-0 window, widget `0x03` | none (immediate geometry) | `FUN_801D9D3C` | `battle_hud::battle_intro_names` |
| Item window | window-skin 9-slice, hand cursor | step `0x05`; target strip = record 7 | state `0x3C` / `0x64` | `engine-ui::battle_item_ui` |
| Magic window | the item window's skin plus two gold tabs | trail tab `0x0E` | state `0x46` | `engine-ui::battle_item_ui::battle_spell_window_*` |
| Arts banner | value-readout sheet, tpage `(448, 0)` | none | `FUN_801E2524` / `FUN_801E2650` | `engine-battle-vm::battle_action::flash_ramp`, `battle_numerals::arts_banner_prims` |

### Screen layout

Retail's display window is 320 wide and 228 lines tall. Seats are the plate
origins measured below, except the rows marked `y=`, which are content-box
rows. The plaque and the message banner share one seat, and
the roster panels and the active-actor bar are mutually exclusive.

```text
 x=0        96      160   196  240       312
  +----------------------------------------+ y=0
  | [plaque (8,8)]  or  [message banner    |     banner frame (8,4)..(304,32)
  |                      (8,4) 296x28]     |
  |              [Item (196,28)]           |     command diamond, centre (228,70)
  | [intro enemy-name labels, pen y=48]    |
  |      [Attack (152,60)] [magic (240,60)]|
  |     [Begin (96,82)] [Run (172,82)]     |     prompt pair, centre (160,92)
  |              [Spirit (196,92)]         |
  |           [move name, y=150]           |     centred on x=160
  |                  [target-select plaque, y=162, centred on x=232]
  | [panel][panel][panel]  y=164, 102x48   |     x = 7 / 109 / 211 (trio)
  |        [combo (168,170)] [AP (208,172)]|
  | [active-actor bar (8,188) 304x20]      |     replaces the panels
  +----------------------------------------+ y=228   park rows: y=230..236
```

## Draw pipeline

Retail's battle HUD is a list of retained text actors - `ctx[+0x1074]`, forty
handles - that the two battle state machines rebuild at every transition.

```mermaid
flowchart TD
    M["Menu SM FUN_801D0748"] -->|"ctx+0x06 edge"| S["FUN_801D388C(step)"]
    S --> T["Sub-draw script PTR_DAT_801F4D34"]
    T -->|"(record, mode) pairs"| E["FUN_801D8DE8(record, mode)"]
    A["Action SM FUN_801E295C"] -->|"seed arms open, 0x51 band closes"| E
    E --> P["Placement record 0x80076C10 + id * 0x18"]
    P --> X["FUN_8003541C text actor"]
    E --> G["FUN_801DB7B0 glide, stepped by FUN_801D9BBC"]
    X --> D["Per-frame draw dispatcher FUN_80031D00"]
    D --> W["FUN_8002C69C frame emitter"]
    W --> C["Widget-class table 0x800732A4"]
```

- The **placement record** supplies an element's two seats, content box, frame
  style, node kind and string ([layout](#placement-record-layout)).
- The **frame style** byte is an index into the **widget-class table**, which
  supplies the sprites, palette and seat bias ([layout](#record-layout)).
- The **sub-draw script** decides which records are up in which phase
  ([per-phase rule](#the-per-phase-rule---what-the-sub-draw-script-builds)).

Terminology: this page calls the placement record's `+0x0E` / `+0x0F` byte the
*frame style* and its `+0x10` byte the *node kind*. Where both style bytes are
quoted as one halfword (`0x0101`, `0x0202`) other pages call it the "kind
pair"; it is the same field.

### Evidence: the display list in a save state

A mednafen battle save state carries main RAM verbatim, and libgpu leaves its
queued primitives there as ordering-table nodes (`[u32 tag][GP0 words]`,
`tag = len<<24 | next`). The RAM image is therefore the frame's packet stream:
each `SPRT` carries its own `(x, y)`, `(u, v)`, `(w, h)` and CLUT id inline, and
the `DR_TPAGE` node traversed before it fixes the texture page. Seats are
cross-checked against a full-VRAM dump of the same frame
(`mednafen-state vram-dump`). A walk that keeps only `SPRT` packets misses the
`POLY_GT4` window fill and the `POLY_FT4` cursor and banner quads.

Anchor states (see [`scripts/scenarios.toml`](../../scripts/scenarios.toml)): the
Tetsu-tutorial pair `v0_1_battle_command_menu` / `v0_1_battle_command_submenu`,
the three-member `party_battle_gobu_gobu`, and the solo action frames
`battle_gimard_tail_fire_a` / `battle_melee_hit_spark` /
`player_steal_skeleton_pre`.

<a id="battle-screen-chrome-packet-pinned"></a>
## Battle screen chrome

The actor-name plaque, the party status readout and the command-chip cluster.
Port pins: [`engine-ui::battle_chrome`](../../crates/engine-ui/src/battle_chrome.rs).

### One sheet, one 3-slice, two palettes

The whole chrome samples the **resident system-UI TIM**
([`title_pak::OVERLAY_SYSTEM_UI_TIM_OFFSET`](../../crates/ui-formats/src/title_pak.rs),
`PROT.DAT` `0x18E0`). Its pixels upload to VRAM page `(896, 256)` and its CLUT
block packs into VRAM row **511** as side-by-side 16-entry sub-palettes. The
chrome plates use the first sixteen; the
[status badges](#the-status-element-badge-sheet) reach sub-palette 18.

Text comes off the neighbouring menu-glyph atlas at page `(896, 0)` through row
**510** sub-palette 13, as 14x15 blits of 16x16 cells (`cell = ascii - 0x20`,
sixteen cells per row, `u = (i%16)*16`, `v = (i/16)*16`) advanced by each
glyph's own width.

The name plaque, the party bar and every command chip are the **same three
tiles** at two sheet rows:

| Row | Left cap / body / right cap | Sub-palette | Drawn by |
|---|---|---|---|
| `v = 0` | `(208,0)` / `(192,0)` / `(216,0)`, 8x20 / 16x20 / 8x20 | 4 (blue) | party status bar, command chips |
| `v = 64` | `(208,64)` / `(192,64)` / `(216,64)` | 12 (carved gold) | actor-name plaque |

The `v = 64` row is the art
[`title_pak::OVERLAY_SYSTEM_UI_TAB_CAP_L`](../../crates/ui-formats/src/title_pak.rs)
pins as the field menu's tab banner: the battle plaque and the pause menu's
title tab are one asset (`battle_chrome::gold_plate_matches_tab_banner`).

A run is composed left to right: cap at `x`, 16-wide body tiles from `x + 8`
with the **final tile clipped** to the remainder, cap at `x + 8 + interior`. A
27-pixel interior emits a 16-wide and an 11-wide tile.

### One placement record derives every plate

The plate is not stored anywhere. It is derived from a **content box**, and the
box is a record of the
[placement table](#screen-element-placement-table-0x80076c10-and-its-copy-helpers).
One arithmetic fits every plate surface:

```text
glyph pen = (rec.x, rec.y - 2)
plate     = (rec.x - 8, rec.y - 6),  size (rec.w + 16, 20)
```

`rec.h` is `0x0C` on the plate records, so a plate is always 20 tall, and
`rec.w` **is** the interior width. The `-8` / `-4` content-to-plate bias is the
one `FUN_801DBC30` applies when it frames a box.

| Surface | Record `(x, y, w)` | Glyph pen | Plate |
|---|---|---|---|
| actor-name plaque | `(16, 14, 63)` | `(16, 12)` | `(8, 8)` 79x20 |
| active-actor bar | `(16, 194, 288)` | `(16, 192)` | `(8, 188)` 304x20 |
| `Item` chip | `(204, 34, 48)` | `(204, 32)` | `(196, 28)` 64x20 |
| `Begin` chip | `(104, 88, 36)` | `(104, 86)` | `(96, 82)` 52x20 |

The roster panel is the one exception: it is a fixed 102x48 sprite rather than a
plate run, so its record (`w = 88`, `h = 50`) insets by `(-5, -6)` and widens by
14 instead.

The table is **disc data** - initialised rodata in the executable's data
segment. The runtime writes back only the measured width, the string pointer
and the live seat while an element slides. The disc-gated oracle
`crates/ui-formats/tests/screen_elements_real.rs` re-decodes it off the user's
`SCUS_942.54` and asserts each seat above.

### The actor-name plaque

Fixed seat `(8, 8)`, 20 px tall, in every battle. It names whichever actor is
currently acting - the party member on their turn, the monster through its
attack. Retail draws no monster gauge, so the plaque name is the whole of what
a monster contributes to the HUD.

The plaque is record **68** (`0x80077270`, element id pair `0x2323`, style pair
`0x0202`). Its `w` tracks the measured name exactly, its live seat is
`(16, 14)` and its parked seat `(16, -24)`, so it slides in from above the
screen. Its `+0x14` points at the name scratch buffer the string was measured
out of (a party-name buffer for a member, a monster-name buffer for an enemy).

The interior is exactly its content:

- no badge: `interior = name width`, first glyph at `(16, 12)`;
- with an element badge: `interior = 20 + 5 + name width`, badge at `(16, 12)`,
  first glyph at `(41, 12)`.

Captured widths: `Noa` 20 (right cap at x=36), `Carl` 23, `Zeto` 24, `Vahn` 27
(cap at 43), `CheDelilas` 62, `Gimard` behind a badge 63 (cap at 79). Total
plate width is `interior + 16`. The badge itself is covered in
[the element-badge section](#the-element-badges-and-their-per-badge-palette).

**Slide.** An action's plaque and its target plaque (record 81) are both opened
by the action seed: every category arm of state `0x0C` ends at
`jal 0x801E6D84` (`0x801E3028`), which measures the acting actor's name and
raises `FUN_801D8DE8(0x44, 0)` - plus `(0x51, 0)` for a single monster target.
Mode `0` spawns each at seat A and `FUN_801D9BBC` glides it to seat B over
`ctx[+0x1C] = 0x10` frames. A frame taken on the step the seed ran therefore
shows neither plate: the `super_queue_replace_*` captures, saved with
`ctx[+0x07]` already `0x14`, hold record 68 at `(16, -24)` and record 81 at
`y = 236`. Both hosts draw the two plates on that glide
(`battle_hud::battle_action_plaque_dy` / `battle_target_plaque_dy`).

**One seat, two surfaces.** The plaque and the
[message banner](#the-full-width-message-banner) share content pen `(16, 12)`.
They are alternatives, not layers. In the port `BattleHudFrame::banner` wins
when a message is up, and `plaque_seat_taken` lets a host claim the seat for a
box it draws itself (the sparring-tutorial prompt).

**The breadcrumb trail.** From the command ring on, the plaque sits behind the
round prompt's `Begin` chip, which has glided to `(16, 14)` as a gold tab
(record 1); the plaque (record `0x1A`) rests at `(68, 14)`. The commit-confirm
screen `0x6E` keeps the tab and sends the plaque back up
(`party_basic_attack_vs_gobu_gobu`: record `0x1A` at `(68, -24)`, the `Begin`
tab alone at the top left; port `battle_begin_tab_alone`). Choosing a ring arm
glides that arm's chip onto the trail as a third tab abutting the plaque, at
`x = width(name) + 0x54`:

| Third tab | Record | Shown through | Seat stores |
|---|---|---|---|
| `Attack` (SCUS `0x8007B674`) | `0x0D` | attack-mode prompt `0x78`, target cursor `0x5A`, arts entry `0x50` | `0x801D39A0..0x801D39AC` |
| magic arm (the member's Ra-Seru name, `FUN_801D8DE8` case `0xE`) | `0x0E` | the spell window and its target step | `0x801D3968..0x801D3974` |
| `Item` | `0x0C` | the item window (step 5, `0C/0`) | - |
| the selected item's name | `0x3B` | the item target step `0x64` (step `0x12`, `3B/3`), plate sized to the name | - |

`0x0C`, `0x0D` and `0x0E` carry interior `w = 0x30` and a seat-B `x` of `0`
that the step overwrites; the `arts_bar_*` captures read `Begin | Vahn | Attack`
over the direction chips, and `battle_item_window_gaza2_retail` reads
`Begin | Vahn | Item` on plates `8..60`, `60..103` and `103..167`. Port:
`engine-battle-hud::battle_breadcrumb_third_tab`, drawn by
`engine-ui::battle_hud` on both hosts.

<a id="the-party-status-readout---and-it-has-no-gauge"></a>
### The party status readout

Two mutually exclusive surfaces, and **neither draws a gauge**. There is no HP
or MP meter primitive in either packet run, for party or for monsters: a label
sprite, numerals and a separator, nothing else.

**The roster panels** are the resting surface: one 102x48 marbled plate per live
member, texels `(0, 0)` of the system-UI sheet through sub-palette 0, at
`y = 164`, seated at x `109` (solo), `58` / `160` (pair), `7` / `109` / `211`
(trio) - a 102-pixel pitch. Content is panel-relative:

| Piece | Panel-relative seat |
|---|---|
| name glyphs | `(+5, +4)` |
| `LV` label sprite `(192,86)` | `(+64, +6)`, digits at `(+88, +4)`, right edge `+96` |
| `HP` / `MP` label | `(+4, +21)` / `(+4, +36)` |
| current value | right-aligned to `+57` |
| `/` separator | `(+57, row y - 4)` |
| maximum | right-aligned to `+97` |

The panel seats are the layout `FUN_801D84C0` publishes: its per-party-size
anchors (solo `0x72`; pair `0x3F` / `0xA5`; trio `0x0C` / `0x72`, port
[`battle_party_panel::panel_anchors`](../../crates/engine-battle-vm/src/battle_party_panel.rs))
are the **name pen**, five pixels inside the panel plate.

**The active-actor bar** is one full-width blue run at `(8, 188)`, interior 288,
spanning `8..=312`. It appears while one actor holds the screen - entering a
command or playing an action out - and shows that actor only:

| Piece | Seat |
|---|---|
| name glyphs | `(16, 192)` |
| `HP` label sprite `(208,86)` 16x10 | `(80, 194)` |
| HP current | right-aligned to x=134, `y = 192` |
| HP `/` separator `(96,64)` 8x16, sub-palette 5 | `(136, 188)` |
| HP maximum | right-aligned to x=178 (three digits start at 154) |
| `MP` label sprite `(224,86)` | `(192, 194)` |
| MP current / separator / maximum | right edge 238 / `(240, 188)` / right edge 274 (two digits start at 258) |

<a id="a-figure-field"></a>

**A figure field has a cell count, and a longer figure overruns it.** The readout
spawner `FUN_801D8DE8` registers each figure through `FUN_8003563C` with its field's
left edge and a cell count: `4` for both HP figures and `3` for both MP figures, on the
panel (`li s0,0x4` at `0x801D958C`, `li s3,0x3` at `0x801D9604`) and on the bar
(`0x801D982C`, `0x801D9888`). The record's draw `FUN_80031D00` walks nine places from
that left edge (`0x80032064..0x80032148`): a leading zero at a place inside the field
leaves a blank cell, one past it takes no cell, and the first non-zero digit and every
digit after it draws. So a figure that fits is right-aligned, and one with more digits
than its field starts on the field's left edge and runs on past the right one. The case
that shows it is a wrapped MP: the cast's debit is a halfword `subu` (`0x801E458C`) with
no floor, so a Seru cast past the caster's MP reads `65518`, five cells from the MP
field's left edge, over the `/`. The `/` is a sprite of the panel's chain and the
figures are number records drawn after it, so an overrunning figure covers the slash,
which shows only through the digits' transparent texels: Horn's film reads
`65363 27` with no slash on top. Port: the HUD's `numerals` takes the field's
`(right edge, cells)` pair (`HP_FIELD_CELLS`, `MP_FIELD_CELLS`), and each row lays
its separator down ahead of its figures.

The current values are the displayed words, not the live ones: HP `+0x172` and
MP `+0x174`. The battle frame's bar step `FUN_80047430` moves a quarter of a
signed accumulator onto each a frame - `+0x10` for HP, `+0x178` for MP (the MP
block at `0x800475A4..0x80047620`, on a party seat) - so a cast's MP counts down
over a few frames rather than dropping, and the gauge colour (`0x80046B78`)
reads the same `+0x174`.

The step is the head of the actor node tick (`0x800474E8..0x80047638`, ahead of
the cursor advance), which runs once a main-loop **pass**, and nothing in it reads
the frame step `DAT_1F800393`: a quarter a pass, not a quarter a vsync. At step
`3` a hit's readout therefore takes three times as many vsyncs to count down as
at step `1`, and the action SM's `0x51` settle check, which the frame driver runs
earlier in the pass, reads the bar the previous pass left. A Blade Breath film
reads `9582` on Vahn's bar 42 vsyncs into the damage (`17` of `434` to go); on
the per-pass ramp and the recording's own frame steps the engine reads `15` of
`404` to go at the same pair. Port: `World::tick_battle_anim_pass` runs
`tick_battle_hp_bars` once a pass on retail's cadence; the per-vsync cadence
keeps it ahead of the SM. Port: `BattleActor::mp_display` carries `+0x174`,
`tick_mp_bar` runs `party_mp_step` beside the HP ramp, and the HUD rows draw it.

**Terra's readout is `?` cells.** The readout spawner `FUN_801D8DE8` tests the
member's present-party id on both arms - the roster panel's
(`lbu v1,0(DAT_8007BD10 + member)` / `li v0,4` / `beq` at
`0x801D949C..0x801D94A4`) and the bar's (`0x801D9734..0x801D973C`) - and for id
`4`, Terra, registers the four number records through `FUN_8003563C` with type
`5` where every other member gets type `2`. The per-frame draw `FUN_80031D00`
(`0x80031FAC..0x80032008`) draws a type-`5` record as `FUN_8003C1F8(0xC, x + 8i,
y)` once per cell, never reading the value: glyph `0xC` is the 8x12 `?` at
`uv = (0xB0, 0xD0)` on the menu-glyph page. Her HP fields take three cells
and her MP fields two, seated to keep the usual right edges (bar `x = 0x5E` /
`0x8A` / `0xCE` / `0xF2` off the pen, panel `0x1C` / `0x44` / `0x24` / `0x4C`),
so she reads `??? / ???` and `?? / ??`. Her panel also carries no level or
status element: its frame style is her id plus `0x32` (`FUN_801D84C0`),
`0x36`, and the frame emitter `FUN_8002C69C` calls the element
`FUN_8002C2E4` only for styles `0x33..=0x35` (`0x8002C70C..0x8002C764`). The
retail frame of `terra_party_battle` shows both. The test is identity, not a
flag: a scripted fight that seats her anywhere draws her this way. Port:
`BattleSlotHud::hidden_readout`, drawn by `engine-ui::battle_hud` on both
hosts.

When the bar takes over, the panels do not stop drawing. Retail moves the whole
cluster to `y = 230`, below the 228-line display window - the same park row the
arts input screen uses
([`minigame-muscle-dome.md`](minigame-muscle-dome.md#arts-command-input-packet-pinned)).
Which frames show which surface is
[the per-phase rule](#the-per-phase-rule---what-the-sub-draw-script-builds).

Inside an action the panels come back up for a party-wide target (`t2 == 8`)
through two openers, each raising records 6, `0x4E` and `0x4F` and leaving `6`
for the Done hold's close:

- the seed's plate routine `FUN_801E6D84`, only for a **monster** caster
  (`sltiu v0,v0,3` on the caster seat at `0x801E7038..0x801E7080`) and only past
  its Run / Arts / Spirit returns;
- the item band's `0x3E` arm (`0x801E404C`), reached from a single branch at
  `0x801E3E88` off its non-gauge-extend path, for any caster.

The seed reads the code before the cast begin `0x28` can rewrite it to a lone
survivor's slot, so a party-wide cast on a solo Vahn keeps the panels up through
the whole action, as `battle_rikuroa_caruban_fire_breath_mid_cast` shows
(`+0x1DD = 0`, panel up). Its recording raises no `DAMAGE` readout either.

Each opener calls `FUN_801D8DE8` with mode `0` (`a1 = 0` in the delay slot of
each `jal`), so the panels rise from seat A on the tracked glide's sixteen
vsyncs rather than standing at rest from the opener's pass. A monster's
party-wide special shows them still rising through the capture band's reads:
the Dead End Crisis recording draws the panel's top edge at row `173`, nine
rows short of its seat, on the vsync the action reaches `0x6F`, and the
seed-to-`0x6F` span (two vsyncs to `0x28`, fourteen in `0x6E`) is shorter than
the glide. Port: the seed's and the item band's raise start
`BattleState::action_panels_glide` (`World::note_action_plate_raise`).

The close is the Done band's, so the panels hold through every band the action
runs before it - including the capture band `0x6E..=0x71`, whose state bytes
sit above `0x51` but which exits into `0x50`. A boss special is such an action:
`cort_mystic_circle_mid_cast`, `cort_evil_seru_magic_mid_cast` and
`zeto_big_wave_mid_cast` hold `0x70` / `0x6F` with Cort's or Zeto's `+0x1DD`
at `8` and all three panels up. Port: `battle_panels_visible` keeps them open
below `0x52` and across `0x68..=0x71`.

So a party member's magic cast on the whole party keeps them parked at the
seed: `orb_summon_mid_cast` holds `ctx[+0x18] = 0` with Orb's `+0x1DD` at
`8`. A cast module can raise them itself. PROT 0911 (Orb) arm 9's pass calls
`FUN_801D8DE8(6, 0)`, then `(0x4E + i, 0)` for each further member, and
stores `ctx[+0x18] = 6` (`0x801F7E64..0x801F7ED4`): the panels glide up under
the heal, in place of the readout bar, and the HP readout counts up in them;
the Done hold closes them like the openers' ([cast-module.md](cast-module/port-spawns.md#module-stagers-and-spawn-reports)).
PROT 0919 (Spoon) and PROT 0930 (Horn) make the same calls on their heal arms
(`0x801F83E4..0x801F8450`, Horn's arm `0xA` at `0x801F7BF0..0x801F7C5C`): Horn's film
holds the panel through arm `0xB`, its HP tally counting up.
The
same routine opens the target plaque (record 81) for a monster target, except
for Theeder, Zenoir and Mushura (`0x82` / `0x86` / `0x8D`), which it sends down
its row arm whatever their target byte (`0x801E6E4C..0x801E6E68`). An
every-enemy code `9` opens it on the census's lone survivor `ctx[+0x24B]`, the
record's name pointer that seat's `+0x1BC` (`0x801E6FC8..0x801E7008`), and the
record keeps that name whatever the target byte reads later: Viguro's arm 10
writes the code back, and retail's film holds `Gobu Gobu` to the Done band. Port:
`battle_hud::battle_panels_visible` / `battle_target_plaque`; the module raise
is `BattleState::action_panels_glide`.

### Numbers are cells, names are glyphs

Every **number** on the battle screen is a run of fixed 8x12 cells - `v = 208`,
`u = digit * 8` on the font page, sub-palette `tier + 6` (13 on the normal
tier). Only names use the
proportional dialog font. The separator sprite sits four rows above the
numerals it separates.

**Both halves of a `cur / max` pair are right-aligned.** Captures at different
digit counts pin the right edges:

| Field | 2 digits | 3 digits | 4 digits | Right edge |
|---|---|---|---|---|
| bar HP maximum | - | `154` | `146` | `178` |
| bar MP maximum | `258` | `250` | - | `274` |
| panel maximum | `81` | `73` | `65` | `97` |
| panel level | `80` | - | - | `96` |

**A field's width budget is a cell count**: four cells per HP field and per
panel field, three per bar MP field. The panel's numerals close five pixels
short of its right edge, mirroring the five-pixel inset of its name pen. A
proportional-font `9999` is wider than four cells and would overrun the 102-px
plate into the neighbouring panel.

The `LV`, `HP` and `MP` label cells are three texels in **one** sub-palette
(CLUT row 511 sub-palette 1). The gold-versus-green difference is baked into
the texels, so they draw untinted.

### The status element

Retail draws **one** status marker per party slot, chosen by a fixed priority
ladder in `FUN_8002C2E4` (`ghidra/scripts/funcs/8002c2e4.txt`). Its inputs come
from the display record at `0x80084140 + slot * 0x414`, which is the live
character record read `0x5C8` bytes early (`0x80084140 + 0x5C8 == 0x80084708`):

| Display offset | Character-record offset | Field |
|---|---|---|
| `+0x6F6` | `+0x12E` | packed status word |
| `+0x6CE` | `+0x106` | current HP |
| `+0x6F8` | `+0x130` | displayed level |

The status word is battle actor `+0x16E` verbatim: `FUN_80047430` mirrors it
with a paired `lhu` / `sh` on both its arms (`0x80047680`, `0x80048040`).
The port seats that word on each HUD row from `World::raw_status_word` (the
raw half a cast or a hit's status arm writes, OR the tracker,
`BattleHud::sync_status_word`), for this element and for the gauge colours
below. Reading the tracker alone left a Curse a cast wrote, an enemy special's
Venom or a rotted limb with no element and no tier `3`; the retail
differential `battle_gauge` holds the colours to `FUN_80046A20`.

| Condition | Draw |
|---|---|
| word `== 0`, HP `!= 0` | base marker sprite `0x0A` at `(pen + 0x3B, pen + 2)`, then the **level** from `+0x6F8` as two digits at `(pen + 0x4B, pen)` |
| HP `== 0` | sprite `0x20`, tested before any bit - the KO marker wins outright |
| HP `!= 0`, bits set | the ladder's first match, at `(pen + 0x33, pen - 4)` |

The ladder tests `0x0004`, `0x0400`, `0x0800`, `0x0380`, `0x0078`, `0x1000`,
`0x0002`, `0x0001` in that order, emitting sprites `0x1A`, `0x1D`, `0x1E`,
`0x1C`, `0x1B`, `0x1F`, `0x19`, `0x18`. The band `0x18..=0x20` is nine sprites
for the nine conditions the status model tracks, KO being a zero-HP test rather
than a bit. Per-bit provenance is in
[`accessory-passive-table.md`](../formats/accessory-passive-table.md#status-guard-clear-masks) -
the seven accessory guards each clear exactly one ailment's mask - and the
badge art agrees independently ([the badge sheet](#the-status-element-badge-sheet)).

Three bits - `0x0040` inside the Rot group, and `0x2000` / `0x4000` / `0x8000`,
which survive even Master Guard's clear - have no writer anywhere in the dumped
corpus and stay unassigned.

Port: `BattleSlotHud::status_display_flags` packs the engine's typed status set
into the retail word (mirrored at `engine-battle-vm::status_effects::display_flags`)
and `status_element` runs the ladder. The no-ailment arm is the level, drawn as
a panel row - the `LV` label cell at the panel's `(64, 6)` with its digits at
`(88, 4)`. The ladder is exclusive, so any set bit (or zero HP) replaces that
level with the selected badge at `panel + (56, 0)`, which is the caller's
`pen + (0x33, -4)` off the panel's `(+5, +4)` name pen. The HUD blits retail's
own 48x16 cell there; a host whose atlas cannot reach one badge's sub-palette
falls back to a labelled tag for that badge only.

### The command chips

Chips are blue plate runs around a D-pad glyph - texels `(0, 112)` 16x16,
sub-palette 7, drawn 15x15 as a textured quad centred on the cluster. The quad
is `FUN_801DB8F4`'s (`battle_party_panel::dpad_glyph`), whose UVs run `0..16`
over those fifteen pixels, and the two emulators sample it differently. The
mednafen command-menu frames (`v0_1_battle_command_menu`, `_submenu`) hold the
whole cell squeezed into the seat. PCSX-Redux holds the cell's top-left 15x15
texels one to one, on the ring, the attack-mode prompt and the arts entry
alike. One emulator's rasteriser is not the console's, but the draw is one
leaf at one anchor in every state, so the port draws one glyph: the arts
entry's is the clusters' squeeze at the clusters' seat
(`arts_input::DPAD_SEAT`). Drawn as a crop beside the clusters' squeeze, it
changed size the frame the arts entry opened. Every
chip in one cluster is built at the **same** interior width. The label is
left-aligned at the interior's left edge, four rows down.

| Cluster | Centre | Chip interior | Seats |
|---|---|---|---|
| `Begin` / `Run` | `(160, 92)` | 36 | horizontal pair, plates at x=96 and x=172, y=82 |
| per-actor commands | `(228, 70)` | 48 | four-way diamond, `dx = 44`, `dy = 32` |

The command diamond seats `Item` up `(196, 28)`, `Attack` left `(152, 60)`, the
element command right `(240, 60)` and `Spirit` down `(196, 92)`. The
`Begin` / `Run` cluster is seat- and size-identical in a solo tutorial fight
and in a three-member battle. The Muscle Dome's element table names the same
four seats (`(204, 34)` / `(160, 66)` / `(248, 66)` / `(204, 98)` through the
plate law), so this is the one battle command cluster, not a per-mode variant -
see [`minigame-muscle-dome.md`](minigame-muscle-dome.md#the-command-cluster-is-the-battle-cluster).

**The ring's right arm** is record 10, and `FUN_801D8DE8`'s own case
(`0x801D8EC8`) picks its string: `0x801F4B9E + char_id * 10` - the character's
Ra-Seru, `Meta` / `Terra` / `Ozma` for `char_id` `1..=3` - when the member's
gate `ctx[+0x25F + member]` is set, and index 4 of the run, a lone `-`, when it
is clear. The gate has one writer, the party battle-actor init `FUN_80053CB8`
(`0x800541D0..0x80054270`). It reads the record's Ra-Seru equipment byte -
`+0x199`, through the `0x80084140` display alias as `+0x761`, for every
character but Noa, whose `char_id == 2` arm reads `+0x198` - and stores `1`
when it is non-zero. A fourth character (Terra is `char_id` 4) lands on the `-`
entry.

Two "cannot pick this" marks are different widgets: the `-` glyph is an
unavailable command, which still gets its chip, while a *forbidden* command
wears the red cross-out X (`FUN_801DBC30`, port
`battle_party_panel::cross_out_mark`).

**The selection cue is the plate, not a tint.** Every chip packet carries the
neutral colour `0x808080` and every label the same glyph palette, the `-` of an
unavailable command included: the `koru_strip_forced` and
`v0_1_battle_command_submenu` display lists hold both round-prompt chips and
all four ring arms on CLUT `0x7FC4` at `0x808080`. A highlight exists only
under the Battle Command option's cross-button value (`_DAT_800846C8 != 0`):
the menu SM's pre-dispatch block stamps the highlighted arm's text actor
`+0x1D = 2` and every other arm `1` (`0x801D0850..0x801D089C` for the Left arm,
one such block per direction). That byte is the frame style, so the highlighted
chip draws widget record `2`, the carved-gold plate run the actor plaque wears
(tile-set 4, sub-palette 12), and the rest record `1`, the blue run. On the
option's default, the directional buttons, the block is skipped and all chips
are blue. Port: `battle_hud::battle_chip_highlight` gates the highlight on
`WorldToggles::battle_command`, and `battle_command_ui` draws the gold run for
the chip it names.

**Port.** [`engine-ui::battle_command_ui`](../../crates/engine-ui/src/battle_command_ui.rs)
draws the plate run, both clusters, the shared D-pad glyph cell and the `-`
chip, and both hosts seat their command menu through it. The two clusters are
three **phases**, and the phase a frame is in
([`ChipPhase`](battle-command-flow.md#the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing))
names the seats. The `engine-ui` literals are pinned equal to `battle_chrome`
by `engine-shell`'s
`engine_ui_command_chips_mirror_the_packet_pinned_battle_chrome`.

### The per-phase rule - what the sub-draw script builds

Both rebuilds of the handle list are disc data:

- The menu SM `FUN_801D0748` runs `FUN_801D388C(step)` on every `ctx[+0x06]`
  edge, and `step` indexes the sub-draw script table `PTR_DAT_801F4D34`
  (overlay 0898 rodata, fifty steps). A step is `[count][anim][panel]` plus
  `count` x `(placement record, mode)`. `anim = 1` first hard-resets the handle
  list (`FUN_801D99BC`), so after the step the live elements are exactly the
  pairs listed.
- The action SM `FUN_801E295C` opens the per-action elements in its seed arms
  and closes every one of them in the `0x51` band (`0x801E6170..0x801E6364`).

`FUN_801D8DE8(record, mode)` is one body for both. The record indexes the
placement table directly (`0x80076C10 + id * 0x18`) and its text actor is
`FUN_8003541C(id byte, node kind, string, x, y - 2, w, h, frame style)`.

| Mode bit | Effect |
|---|---|
| bit 0 | which seat the actor spawns at: `+0x02/+0x04` for `0`, `+0x0A/+0x0C` for `1`; `FUN_801DB7B0` then glides it to the other |
| bit 1 | suppresses the glide (`0x801D92E0..0x801D93DC`) |

The glide stepper `FUN_801D9BBC` walks `ctx[+0x11B4 + slot * 0xC]` -
`[total][elapsed] .. [target x][target y][start x][start y]`, linear, snapping
on arrival. `elapsed` grows by the frame step `*(0x1F800393)` per battle pass
and a pass spans that many vsyncs, so `total` counts vsyncs: the sixteen-frame
raise lasts sixteen vsyncs at any cadence. The records a host draws without a
gate on them - the combo cluster, the multi-row value window and the
target-select plaque pair - step as retail's do, by the frame step on the vsync
that opens a battle frame and not between (`BattleHud::step_slides`, ahead of the
tick's opens, so a record draws its spawn pass at `elapsed = 0`). Stepped by one
a vsync, a slide drew between retail's pass positions on two vsyncs of every
three at step `3`; on the pass seats every arts film rises (`.9646` to `.9652`
over the set, none falls). Grade `disassembly` + `capture`.

The menu-side records step the same way: the plates, the round prompt, the
ring, the surface hold, the Done band's closing glides and the result windows
move by the frame step on the tick that opens a battle frame and stand between
(`BattleState::pass_step`), and the stepper's return stands with them. The
menu SM's gate is decided on that pass and holds the frame
(`BattleState::menu_gate_held`, `World::battle_command_glide_gate`), so a record
that lands on a pass still gates that pass's frame, and the first press a
surface reads is on the pass after - retail's, where the port's per-vsync step
had opened the surface on the tick the record landed. A glide a surface raises
between passes holds the gate at once, as the next pass's stepper would. Grade
`disassembly`.

A state arm spawns its records behind that pass's stepper, so they draw the
spawn pass at `elapsed = 0`. The fight's first round prompt is one: `0x0B`
stores `0x14` on the pass its intro timer expires, and the next pass runs
`0x14`, whose sub-draw step `0` (`FUN_801D388C(0, 0)` at `0x801D0EE4`) spawns
the prompt after `jal 0x801D9BBC` at `0x801D0B2C`. That pass dispatched `0x14`,
not `0x1E`, so it reads no press (`World::open_first_round_on_pass`); the
sparring fight's round start after its caption drains takes the same pass.
Grade `disassembly`.

Which seat is on screen is per record, so "mode 0" means *appear* for the bar
and *unfold* for a chip. The port's `SubdrawStep::shows` reads it as "seat B is
the on-screen one", which holds for every record the battle HUD draws.

The steps the menu SM runs (`engine-battle::battle_hud_state::subdraw_steps` /
`placement_record`):

| Transition | Step | Panels 6/78/79 | Bar 7 | Tab 1 + plaque 26 | AP plate 82 |
|---|---|---|---|---|---|
| `0x14` -> `0x1E` round prompt | 0 | up | - | - | - |
| `0x1E` -> `0x28` ring | 1 | park | up | both slide in | slides in |
| `0x28` -> `0x3C` item / `0x46` magic window | 5 / 7 | back up | park | snap | leaves |
| item / magic target step | `0x18` / `0x1B` | park | up, pointed member | snap | - |
| `0x28` -> `0x78` attack-mode prompt | `0x2A` | - | snap | snap | snap |
| `0x5A` cursor cancelled -> `0x78` prompt | `0x2E` | - | up | snap | slides in |
| `0x78` -> `0x5A` cursor, or `0x28` -> `0x5A` under `Automatic` | `0x2D` / `0x30` | - | park | snap | leaves |
| `0x28` / `0x78` -> `0x50` arts entry | 9 / `0x2C` | - | park (AP bar 15 takes the seat) | snap | snap |
| `0x28` -> `0x6E` all committed | `0x23` | - | - | tab only | leaves |
| `0x6E` / `0x32` -> `0xFE` round armed | `0x24` / `0x29` / `0x25` | - | - | tab leaves | - |

So the roster panels belong to the round prompt and the browsed windows, the
full-width bar to the ring, the attack-mode prompt and the target steps, and
the AP plate to the ring, the attack-mode prompt and the arts entry. The prompt
is the ring with its arms swapped: step `0x2A` (`55/0 54/0 01/3 07/3 08/1 0A/1
0B/1 0D/0 1A/3 52/3`) opens the `Auto` / `Command` chips (records `0x54` /
`0x55`) on the left and right arm seats, sends the other three arms off and
keeps everything else where it stands (`arts_input_start_gala_nail`'s
displayed frame).

The handle lists of the catalogued states agree with the table element for
element:

| State | Holds |
|---|---|
| `v0_1_battle_command_menu` (`0x1E`) | `Begin`, `Run`, one panel at `(114, 168)` |
| `v0_1_battle_command_submenu` (`0x28`) | four ring chips, `Begin` at `(16, 12)`, plaque at `(68, 12)`, bar at `(16, 192)`, parked panel at `y = 234`, parked `Run` at `x = 328`, AP plate at `(208, 172)` |
| `party_battle_gobu_gobu` / `terra_party_battle` | three / two panels |
| `evil_medallion_rage_battle` (action `0x0A`, a round's first actor) | nothing |
| `chitei2_kemaro_v2_pre_lava_breath` (action `0x0A`, after a monster's strike on Noa) | bar, actor plaque and combo cluster, each on its closing glide at elapsed `15` of `16` |

#### The round prompt opens on a glide

Step 0 is `[5][1][2]` with pairs `00/0 03/0 06/0 4E/0 4F/0`: every record on
mode `0`, so each spawns at seat A and glides to seat B over sixteen vsyncs.

| Record | Element | Seat A -> seat B |
|---|---|---|
| 0 | `Begin` | `x = 142 -> 104` |
| 3 | `Run` | `x = 142 -> 180` |
| 6 / `0x4E` / `0x4F` | roster panels | `y = 236 -> 170` |

The two chips unfold from the cluster centre and the panels rise from under
the screen.

**`Begin` is drawn over `Run`.** Each chip is a text actor that queues its
plate and then its label, and the later chip walks first in the ordering
table: `gaza2_card_first_menu`'s table, taken with the pair still folded
together, holds `Run`'s plate pieces and glyphs ahead of `Begin`'s, so
`Begin`'s plate covers the left of `Run`'s, label and all. Apart, the two
never overlap. The port draws the plates last chip first and cuts each label
where an earlier chip's plate lies over it
(`engine-ui::battle_command_ui::chip_plate_rect`).

**No D-pad glyph until it lands.** The menu SM runs the glide stepper ahead of
its state switch and leaves without dispatching while the stepper reports a
glide in flight (`jal 0x801D9BBC` at `0x801D0B2C`, `bne s0,zero` at
`0x801D0B38`, the exit at `0x801D0BA0`). The glyph is drawn by the state's own
arm (`FUN_801DB8F4(0x98, 0x58)` at `0x801D1030` for `0x1E`), so an unfolding
prompt shows none: the older of `koru_strip_forced`'s two ordering tables
holds `Begin` and `Run` five pixels short of their seats, the panel nine rows
short of its own, and no glyph packet.

The same holds at every edge between the glyph's states. Each of `0x28`,
`0x78` and `0x50` calls the leaf first thing (`0x801D118C`, `0x801D16EC`,
`0x801D1D84`), and each edge between them runs a sub-draw step whose records
glide: step `0x2A` slides `Auto` / `Command` in from `168` right of their
seats while the ring's other arms leave, step `9` or `0x2C` slides the arts
entry's four chips in the same way. A PCSX-Redux film of
`battle_menu_rugi_barra_retail` (`CROSS`, `LEFT`, `RIGHT`) drops the glyph
for eighteen vsyncs at each edge while the chips move and puts it back at
the same seat and size once they land. The stepper walks the arts chips on the
passes the gate holds, so they land as the hold opens, not a hold later.
Port: `battle_hud::battle_chip_dpad_visible` reads the surface hold beside
the prompt and ring glides, `ArtsCommandInputSession::step_glides` runs on a
held battle pass, and `battle_chip_offsets` slides the attack-mode prompt's
chips in over the hold.

#### The ring opens on a glide

Step 1 is `[12][1][4]` with pairs
`09/0 0A/0 08/0 0B/0 01/0 05/0 06/1 4E/1 4F/1 07/0 1A/0 52/0`, run by the
round prompt's confirm arm (`jal 0x801D388C` at `0x801D109C`):

| Record | Element | Seat the step starts from -> seat it lands on |
|---|---|---|
| 9 / `0x0A` / 8 / `0x0B` | the four ring arms | `x = seat + 168 -> seat` (`328 -> 160` for record 9) |
| 1 | `Begin`, now the tab | `(104, 88) -> (16, 14)`, from the prompt's own `Begin` seat |
| 5 | `Run` | `x = 180 -> 328`, off the right edge |
| 6 / `0x4E` / `0x4F` | roster panels (mode `1`) | `y = 170 -> 236`, sinking |
| 7 | the bar | `y = 236 -> 194` |
| `0x1A` | the plaque behind the tab | `y = -24 -> 14` |
| `0x52` | the AP plate | `x = 328 -> 208` |

#### The round's confirm leaves on a glide

`Begin` on the commit confirm `0x6E` stores `ctx[+0x06] = 0xFE` and runs step
`0x24`, or `0x29` when no member is left to log (`0x801D31AC..0x801D31DC`);
the flee confirm `0x32` runs step `0x25` (`0x801D1144..0x801D1150`). Every
pair is the exit's own twin record, so the confirm leaves the screen instead
of vanishing:

| Record | Element | Seat the step starts from -> seat it lands on |
|---|---|---|
| `0x12` | the left chip, gold plate, record `0x10`'s `Begin` / `Escape` | `x = 92 -> -56`, off the left edge |
| `0x14` | `Reselect`, blue plate | `x = 180 -> 328`, off the right edge |
| `0x3F` / `0x40` | the `Begin` / `Run` tab | `y = 14 -> -24`, off the top edge |
| `0x2B..` (mode `1`, step `0x24` only) | every commit-log row | one display width left of its rest seat; the first row ends on `y = 0xAA` behind a Spirit second commit ([the rows' seat A](battle-command-flow.md)) |

The gate holds the `0xFE` arm until the records land; the pass after, its
handle reset (`FUN_801D99BC` at `0x801D31E8`) drains them with every text
actor and the action SM starts. A capture on that pass reads an empty glide
table and a running action while the displayed frame, two passes older,
still shows the chips leaving: `nilboa_koru_pre_dead_end_crisis` (step `2`)
draws them fourteen vsyncs in, `taiku_topaz_pre_hyper_heal` (step `3`)
fifteen; the older ordering table of each holds them landed at `(-56, 88)`
and `(328, 88)` and the log `320` left of its seats.

Port: `World::arm_round_execution` raises `BattleState::commit_exit` beside the
hold, `begin_round_execution` drains it, and `engine-battle-hud`'s chip, tab
and log projections draw the exit off it (`battle_commit_exit`), so both
hosts slide the confirm off. The hold itself is the surface hold's; the exit
moves no input window. The retail-compare image child seats it from the
older ordering table (`hud_glide::commit_exit_pool_seat`).

#### A Spirit turn raises its gauge on a glide

The Spirit arm of the action seed sizes the AP bar (record `0x0F`) off the
acting member's AGL less 6 and raises it with the AP plate (record `0x52`),
both with mode `0` on the seed pass (`jal 0x801D8DE8` at `0x801E2FD4` and
`0x801E2FE0`). The bar rises `y = 234 -> 192` and the plate slides
`x = 328 -> 208` over the same sixteen vsyncs as the actor plaque raised
beside them. The port runs both on one glide
(`BattleState::spirit_gauge_glide`, `BattleState::spirit_gauge_glide_offsets`),
which the arts-entry chrome builder offsets the Spirit view by.

#### A retired record keeps its last `elapsed`

The stepper snaps a record whose remaining `total - elapsed` is within the
frame step without writing `elapsed` (`0x801D9C20` branches to the snap,
which jumps to the retire at `0x801D9D1C` past the `sb v0,0x1(a1)` at
`0x801D9C44`). A retired record therefore still holds its target, its start
and the `elapsed` of its last in-flight pass, and only `total` reads zero.

#### The stepper's return holds the pad

`FUN_801D9BBC` returns a value the menu SM reads as "a glide is still up":

- it is seeded from the first live record's flag byte `+3`
  (`0x801D9C00..0x801D9C08`), which is `ctx[+0x1B]` at spawn
  (`lbu a2,0xa(s1)` at `0x801D93C0`) - `1` from the round reset
  (`0x801D88FC..0x801D8900`), cleared only around the arts entry's own spawns
  (`0x801D3D40`);
- every record still in flight after its step rewrites it to
  `total - elapsed + 1` (`0x801D9D04..0x801D9D18`);
- a record that lands leaves it alone and retires (`sb zero,0(a1)` at
  `0x801D9D1C`).

So the pass a glide lands on still returns the flag, and the first zero return
is the pass after. The menu SM's pre-dispatch block acts on it:

```text
s0 = FUN_801D9BBC()                              ; 0x801D0B2C
if s0 != 0 || ctx[+0x26A] != 0 {
    if s0 < 6 && s2 != 0 && ctx[+0x884] == 0 && _DAT_800846C8 == 0 {
        ctx[+0x884] = s2                         ; 0x801D0B5C..0x801D0B98
    }
    ctx[+0x6B2] = s0; return                     ; 0x801D0B9C..0x801D0BA4
}
if ctx[+0x6B2] != 0 && stage_id != 0 {           ; 0x801D0BA8..0x801D0BCC
    ctx[+0x6B2] = 0; return
}
...
if s2 == 0 && ctx[+0x884] != 0 { s2 = ctx[+0x884] }   ; 0x801D0C1C..0x801D0C3C
ctx[+0x884] = 0                                  ; 0x801D0C58
```

No state arm runs under a glide, so nothing reads the pad and the state's own
draws are not issued. A press made while the return is under `6` - the last
passes of the glide and the pass it lands on - is parked in `ctx[+0x884]`, one
press only, and only under the Battle Command option's directional-buttons
value (`_DAT_800846C8 == 0`). The first dispatched pass reads the parked word
when it has no press of its own, and the park is emptied either way. A battle
with a stage module paged in (`_DAT_8007B64A != 0`) spends one more pass
clearing `ctx[+0x6B2]` before it dispatches.

Port: `BattleState::round_prompt_glide` and `ring_open_glide`, started where
the round prompt opens (`World::open_battle_command`, `arm_round_open_prompt`)
and where `Begin` takes the ring (`World::tick_battle_command`), and stepped
with the action plates by `BattleState::step_action_plate_glides`, which also keeps
the stepper's return. `World::battle_command_glide_gate` is the pre-dispatch
block, ahead of every command surface in the battle tick, and
`World::take_command_pad_buffer` hands the round prompt and the ring the
parked press. `battle_hud::battle_round_prompt_panels_dy`,
`battle_chip_offsets`, `battle_chip_dpad_visible`, `battle_begin_tab_offset`,
`battle_ring_ap_plate_dx` and the two plate offsets
(`battle_action_plaque_dy`, `battle_readout_bar_dy`) hand both hosts the
seats.

Differences from retail:

- the port reads a press on any vsync of an ungated frame, where retail's menu
  SM reads one a pass;
- the `ctx[+0x26A]` term of the exit is not modelled;
- `Run` sliding off the right edge as the ring opens is not drawn;
- the steps past the ring glide off the step table
  ([every step's glide](#every-steps-glide)), on the hold they cost: every
  `ctx[+0x06]` edge runs a sub-draw step whose records glide sixteen vsyncs
  (every step the menu SM runs has at least one pair with mode bit 1 clear;
  the `0x50` screen's own presses use the empty step `0x0B` and hold
  nothing). The hold is `BattleState::surface_hold_glide`, raised by
  `BattleState::set_battle_flow` on every edge into a surface, and by the
  commit that walks to the next member's ring without moving the byte.
  `0xFE`'s step counts too: `Begin` and the `0x32` Run confirm store it and
  the action SM starts on the pass after the records land
  (`BattleState::round_armed`, `World::arm_round_execution`);
- a press the item, magic or arts window would read on the first dispatched
  pass after its hold is not parked for it. Only the ring's surfaces read
  `World::take_command_pad_buffer`.

#### Every step's glide

Every pair of every step runs the same way, so the table is the whole of the
command HUD's motion. `FUN_801D8DE8(record, mode)` raises the record's text
actor on seat A for mode bit 0 clear and on seat B for bit 0 set, both at
`y - 2` (`0x801D92E0..0x801D93DC`), and unless bit 1 is set registers a glide
to the other seat with `FUN_801DB7B0(slot, ctx[+0x1C], ctx[+0x1B], x, y - 2)`.
`FUN_801D9BBC` then moves it `start + (target - start) * elapsed / total` a
pass, `elapsed` growing by the frame step `*(0x1F800393)`
(`0x801D9C14..0x801D9C28`), and snaps it onto the target on the pass whose
remaining frames are within the step. A record not in the step's list is gone
at once when the step's `anim` byte is `1` or `3` (the handle reset
`FUN_801D99BC`).

Which seat is on screen is per record, so the table below sorts each glide by
where it goes: **In** rises on an off-screen seat and lands on screen, **Out**
goes from where it stands to an off-screen seat, **Moves** goes between two
on-screen seats, **Snap** is raised with no glide (mode bit 1). Records by id:
`00`-`05` the round prompt's `Begin` / `Run` and their tab and exit twins,
`06` / `4E` / `4F` the roster panels, `07` the active-actor bar, `08`-`0B` the
ring's Item / Attack / magic / Spirit arms, `0C`-`0E` the chosen arm on the
breadcrumb trail, `0F` the arts entry's AP bar, `10`-`15` the flee and commit
confirm chips and their exit twins, `16`-`19` the item and magic windows
(list, description), `1A` the plaque behind the tab, `1B`-`1E` the arts
entry's direction chips, `1F` / `64` the magic window's `MP` / `Lv` tabs, `29`
/ `2A` the target plaque and its outgoing twin, `2B`-`2D` the commit log's
rows, `32` / `33` / `3B` / `3C` the target steps' name plates, `34` / `53` /
`58` the bar's, the plate's and the magic arm's Spirit twins, `3F` / `40` the
lone tab's exit twins, `52` the AP plate, `54` / `55` the attack-mode
prompt's `Command` / `Auto` and `56` / `57` their gold twins (the pressed
chip leaves on its twin).

| Step | Edge | In | Out | Moves | Snap |
|---|---|---|---|---|---|
| `0x00` | `0x14` -> `0x1E` | 06 4E 4F | - | 00 03 | - |
| `0x01` | `0x1E` -> `0x28` | 09 0A 08 0B 07 1A 52 | 05 06 4E 4F | 01 | - |
| `0x02` | `0x28` -> `0x1E` | 05 06 4E 4F | 07 08 09 0A 0B 1A 52 | 01 | - |
| `0x03` | `0x1E` -> `0x32` | - | 02 06 4E 4F | 10 13 04 | - |
| `0x04` | `0x32` -> `0x1E` | 02 06 4E 4F | 11 15 | 04 | - |
| `0x05` | `0x28` -> `0x3C` | 06 4E 4F 16 17 | 07 09 0A 0B 52 | 0C | 01 1A |
| `0x06` | `0x3C` -> `0x28` | 09 0A 0B 07 52 | 06 4E 4F 16 17 | 0C | 01 1A |
| `0x07` | `0x28` -> `0x46` | 06 4E 4F 18 19 1F 64 | 07 08 09 0B 52 | 0E | 01 1A |
| `0x08` | `0x46` -> `0x28` | 09 08 0B 07 52 | 06 4E 4F 18 19 1F 64 | 0E | 01 1A |
| `0x09` | `0x28` -> `0x50` | 0F 1B 1C 1D 1E | 07 08 0A 0B | 0D | 01 1A 52 |
| `0x0a` | `0x50` -> `0x28` | 0A 08 0B 07 | 0F 1B 1C 1D 1E | 0D | 01 1A 52 |
| `0x0b` | `0x50` press | - | - | - | - |
| `0x0c` | `0x50` -> `0x5A` | 29 | 1B 1C 1D 1E 52 | - | 01 0D 0F 1A |
| `0x0d` | `0x5A` cursor | 29 | 2A | - | 01 0D 1A |
| `0x0e` | `0x5A` commit, next ring | 09 0A 08 0B 07 1A 52 | - | 2B 2C 2D | 01 |
| `0x0f` | `0x5A` -> `0x50` | 1B 1C 1D 1E 52 | 29 | - | 01 0D 0F 1A |
| `0x10` | `0x28` back a member | 0A 07 52 | 34 53 58 | 2B 2C 2D | 09 08 0B 01 |
| `0x11` | Spirit, next ring | 0A 0B 07 1A 52 | 34 53 58 | 2B 2C 2D | 09 08 01 |
| `0x12` | `0x3C` -> `0x5B` / `0x5D` | 29 | 06 4E 4F 16 17 | 33 3B | 01 1A |
| `0x13` | `0x5B` / `0x5D` -> `0x3C` | 06 4E 4F 16 17 | 29 3C | 33 | 01 1A |
| `0x14` | `0x5B` cursor | 29 | 2A | - | 01 1A 3B |
| `0x15` | item / magic commit, next ring | 09 0A 08 0B 07 1A 52 | - | 2B 2C 2D | 01 |
| `0x16` | `0x3C` -> `0x64` | 07 29 | 06 4E 4F 16 17 | 33 3B | 01 1A |
| `0x17` | `0x64` -> `0x3C` | 06 4E 4F 16 17 | 07 29 3C | 33 | 01 1A |
| `0x18` | `0x64` cursor | 07 29 | 2A 34 | - | 01 1A 3B |
| `0x19` | `0x46` -> `0x5C` / `0x5E` | 29 | 06 4E 4F 18 19 1F 64 | 32 3B | 01 1A |
| `0x1a` | `0x5C` / `0x5E` -> `0x46` | 06 4E 4F 18 19 1F 64 | 29 3C | 32 | 01 1A |
| `0x1b` | `0x46` -> `0x65` | 07 29 | 06 4E 4F 18 19 1F 64 | 32 3B | 01 1A |
| `0x1c` | `0x65` -> `0x46` | 06 4E 4F 18 19 1F 64 | 07 29 3C | 32 | 01 1A |
| `0x1d` | `0x3C` -> `0x66` | 29 | 16 17 | 33 3B | 01 06 4E 4F 1A |
| `0x1e` | `0x66` -> `0x3C` | 16 17 | 29 3C | 33 | 01 06 4E 4F 1A |
| `0x1f` | `0x46` -> `0x67` | 29 | 18 19 1F 64 | 32 3B | 01 06 4E 4F 1A |
| `0x20` | `0x5A` commit -> `0x6E` | - | - | 10 13 2B 2C 2D | 01 |
| `0x21` | `0x6E` -> `0x28` | 09 0A 08 0B 07 52 | 11 15 | 2B 2C 2D | 01 |
| `0x22` | item / magic commit -> `0x6E` | - | - | 10 13 2B 2C 2D | 01 |
| `0x23` | Spirit -> `0x6E` | - | 08 09 0A 34 52 | 10 13 2B 2C 2D | 01 |
| `0x24` | `0x6E` -> `0xFE` | - | 12 14 3F | 2B 2C 2D | - |
| `0x25` | `0x32` -> `0xFE` | - | 12 14 40 | - | - |
| `0x26` | `0x50` cancel, wipe | - | - | - | 01 0D 0F 1A 1B 1C 1D 1E 52 |
| `0x27` | `0x1E` -> `0x6E` | - | 05 06 4E 4F | 10 13 01 | - |
| `0x28` | `0x6E` -> `0x1E` | 05 06 4E 4F | 11 15 | 01 | - |
| `0x29` | `0x6E` -> `0xFE`, no log | - | 12 14 3F | - | - |
| `0x2a` | `0x28` -> `0x78` | 55 54 | 08 0A 0B | 0D | 01 07 1A 52 |
| `0x2b` | `0x78` -> `0x28` | 0A 08 0B | 54 55 | 0D | 01 07 1A 52 |
| `0x2c` | `0x78` -> `0x50` | 0F 1B 1C 1D 1E | 07 55 56 | - | 01 0D 1A 52 |
| `0x2d` | `0x78` -> `0x5A` | 29 | 07 52 54 57 | - | 01 0D 1A |
| `0x2e` | `0x5A` -> `0x78` | 55 54 07 52 | 29 | - | 01 0D 1A |
| `0x2f` | `0x50` -> `0x78` | 55 54 07 | 0F 1B 1C 1D 1E | - | 01 0D 1A 52 |
| `0x30` | `0x28` -> `0x5A` | 29 | 07 08 0A 0B 52 | 0D | 01 1A |
| `0x31` | `0x5A` -> `0x28` | 0A 08 0B 07 52 | 29 | 0D | 01 1A |

The edges are read off each arm's `li a0,<step>` / `jal 0x801D388C` in
`FUN_801D0748` (`BattleState::surface_step_for_edge` lists the sites). Step
`0x0B` is the arts entry's own presses and holds nothing; steps `0x0D`,
`0x14` and `0x18` are cursor steps on a surface already up.

A step's case code can re-seat a record before the shared tail spawns it,
and then the static seats are not the motion: the breadcrumb chips land at
`width(name) + 0x54` (`0x801D3968..0x801D39AC`), the arts chips are seated by
their cost ([the arts entry](arts-command-gauge.md)), the commit log's rows
by their member, and the target steps' name plates by the name. The second
argument of `FUN_801D388C` picks the battle camera's case
(`0x801D41C0..0x801D43B0`), not anything the HUD draws.

Every glide runs on the battle pass: `elapsed` takes the frame step on each
pass and a pass spans that many vsyncs, so the sixteen-frame glide lasts
sixteen vsyncs at any cadence and draws only retail's pass positions.

Grade: `disassembly` (the spawner, the stepper and the call sites) and
differential (below).

Port: `engine-battle::battle_hud_state::SUBDRAW_TABLE` and `PLACEMENT_SEATS`
carry the table and the seats (`engine-scene`'s `battle_hud_subdraw_disc`
pins both against the disc and the SCUS image), `record_motion` /
`RecordMotion::at` the spawner's seat pick and the stepper's arithmetic.
`BattleState::start_surface_glide` names the step beside the surface hold -
`set_battle_flow` on every flow edge, the commit arms for the steps that do
not move the byte (`0x0E`, `0x11`, `0x15`, `0x10`, and `0x20` / `0x22` /
`0x23` into the confirm) - and the hold's own clock is the glide's.
`engine-battle-hud::surface_record_offset` answers where any record stands
this frame, which the shared builders draw: the bar, the panels, the AP
plate, the tab plaque, every chip cluster, the cluster a step sends off
(`battle_leaving_command_chips`), the trail's third tab
(`battle_third_tab_glide`), the item and magic windows and their tabs
(`engine-screens::battle_item_window_slide`), the arts entry's AP bar, and
the entry an abort closed (`World::arts_input_closing_view`, steps `0xA` /
`0x2F`). The glide moves no press: the hold it shares is the one the port
already kept.

The differential `arts_entry_build::every_steps_records_glide_as_the_port_moves_them`
runs each step whole through the tail with the spawner and the glide
registration live, then the stepper pass by pass at frame step `1`: every
record of all fifty steps matches `record_motion` on all seventeen passes, and
the HUD's read off a stepped `BattleState` matches retail's actor on every pass
for every record not re-seated at its spawn end. Steps `0x21` and `0x24` walk
the member cursor back a member (`FUN_801D32BC(1)`: the previous seat with HP
`+0x14C` and no `+0x16E & 0xF84` status, `ctx[+0x1F] - 1`) and raise the
logged members' launched rows (`0x2E + i` for `i < 3 * ctx[+0x1F]`,
`0x801D5570` / `0x801D56A0`), so the differential seats two members logged and
the cursor on the third; on a zeroed context the walk leaves the count at
`0xFF` and the raise runs into records the SCUS image never initialises.

The case code re-seats these records before the tail spawns them, and the
port draws each from the same seats:

- The chosen arm's chip on the trail (`0x0C` / `0x0D` / `0x0E`) lands at
  `width(name) + 0x54`, written into its seat B by steps 5 / 7 (`0x0C`,
  `0x0E`) and 9 / `0x2A` / `0x2C` (`0x0D`) and by no later step, so a step that
  sends it back (`0C/1`, `0D/1`, `0E/1` in steps 6, 8, `0xA`, `0x2B`, `0x31`)
  raises it there and glides it onto the arm's ring seat, standing in for the
  arm the step leaves out (`battle_trail_return_offset`).
- A target step's name plate: the item steps (`0x12`, `0x16`, `0x1D`,
  `0x801D4138`) and the spell steps (`0x19`, `0x1B`, `0x1F`, `0x801D42F0`)
  stage the item's or spell's name into records `0x3B` / `0x3C` (spell `0`'s
  name from `0x65` up) with its measure as their width, give both the trail's
  `x`, seat `0x3B` on the window's hand row (`*(0x8007BB64)` /
  `*(0x8007BB68)`, `(174, 45)` on row 0) and land the arm's tab copy (`0x33` /
  `0x32`, `FUN_801D5718`) on the trail with seat B at `y = -24`. So the open
  flies the name from the hand onto the trail while the arm's tab leaves off
  the top, and the cancel (`0x13`, `0x17`, `0x1E`; `0x1A`, `0x1C`) brings the
  tab back down and sends the name off the top (`3C/0`). Port:
  `battle_third_tab_glide`, the cancel's name `BattleState::target_step_pick`.

A step's records that leave with the surface draw on their way off: the item
and magic windows under the ring (steps 6 / 8, from
`BattleState::item_menu_closing` / `spell_menu_closing`, the window as it stood
before the cancel), the magic window under its target steps (`18/1 19/1 1F/1
64/1`), the target-select plaque on a cancel (`29/1`, back to the seat it slid
in from, `BattleHud::sync_target_select_leaving`).

The flee confirm's `Run` tab walking back (`04/1`, step 4) leaves the tab seat
as the round prompt's blue `Run` chip, not as the gold tab it stood as: a
PCSX-Redux film of `gaza2_card_first_menu` (Right, Cross, then Circle under
`autorun_hud_glide_film.lua`) shows the record blue from its first frame at
`(16, 12)` to its landing at `(180, 86)`, which is what the port draws.

Not drawn as retail yet: the logged members' launched rows steps `0x21` /
`0x24` raise (`0x2E..`) are the commit log's own launch.

#### The leaving arm stores the flow byte on its own pass

Every arm that leaves a command surface for the ring or the attack-mode
prompt stores `ctx[+0x06]` and runs its sub-draw step in one go: the target
cursor's commit walking on to the next member (step `0x0E`), the item and
magic windows' cancels (`6` / `8`), the arts entry's empty cancel (`0xA` /
`0x2F`). The step's records spawn at `elapsed = 0` on that pass, the stepper
moves them from the next, and the menu SM reads no press until they land.

The empty cancel's target is the option word's: under `Select`
(`_DAT_800846C4 == 0`) it stores the attack-mode prompt `0x78` and runs step
`0x2F`, under `Automatic` / `Command` the ring `0x28` and step `0xA`
(`0x801D2178..0x801D21AC`).

Port: `World::return_to_battle_command` reopens the surface and records the
edge where the arm runs. Left to the ring's next tick, the edge after a commit
fell on the first pass after the commit's own glide landed, where it ran a
second step (`0x31`, the cursor's cancel): the next member's ring slid in
twice and the pad stayed held sixteen vsyncs more. Grade `disassembly`.

#### A film against retail

`autorun_hud_glide_film.lua` drives a battle state from a pad schedule and
writes, each vsync, the flow byte, the frame step and every live glide record
(`ctx[+0x11B4 + 0xC*k]`: total, elapsed, target, start; the actor at
`ctx[+0x1074 + 4*k]` and its drawn seat) beside a screenshot; `play-window`'s
sweep writes the engine's step and glide clock beside each frame under
`LEGAIA_DIAG_HUD_GLIDE=1`. A film of `gaza2_card_first_menu` through the ring,
the item window and back, the attack prompt, the arts entry and its cancel,
`Auto`'s cursor and back, the magic window, its all-allies target and back
and the window back to the ring, each element tracked by template in both
films and paired by elapsed, puts every tracked element where retail's stands
at each elapsed both films reach.

Two differences are the frame's, not the HUD's. Retail passes at step `3`
there and the port's frame-cost model at `2`, so the films share every second
or third position. And retail displays the frame it built two passes earlier:
its frame at vsync `v` shows the glide table of `v - 6`, where the port draws
the tick it ran, so retail's motion shows six vsyncs later on screen.

#### The closing glides and the round boundary

The menu SM runs on every battle pass, ahead of the action SM: the frame
driver calls `FUN_801D0748` at `0x80047014` and then, while the flow byte
reads `0xFF`, `FUN_801E295C` at `0x80047048`. So the stepper walks the Done
band's closing glides through the action phase like any other record, and
its gate holds the flow byte's dispatch there as well; what that dispatch is
at a round's end is the next round's `0x14`.

The teardown launches the closing glides on the first `0x51` pass that
leaves the countdown `ctx[+0x6D8]` under `0xC` (`0x801E6154`), and the band
exits on the first pass that leaves it negative (`0x801E60F0`). Both counts
fall by the frame step on the same passes the stepper adds it to the glides'
`elapsed`, and the hand-off to `0x14` takes two more passes (`0x5A` stores
`0xFF`, whose arm stores `0x14`). So the sixteen-vsync glides snap within a
pass of the `0xFF` pass, and the stepper returns non-zero on the pass a
record snaps on: when that is the flow byte's first pass at `0x14`, the gate
skips it and `0x14` dispatches a pass later.

| Recording | Cadence over the band | `0x14` |
|---|---|---|
| `party_basic_attack_vs_gobu_gobu` | `2` throughout | the glides snap on the `0xFF` pass (return `1`); `0x14` dispatches on its first pass, six vsyncs after the exit |
| `chitei2_kemaro_v2_pre_lava_breath` | `3` from the launch, `2` from the exit | the glides snap on `0x14`'s first pass (return `1`), which the gate skips; `0x14` dispatches a pass later |
| `battle_kor_spoon_strike` (a full party) | `3` throughout | `0x14` dispatches on its first pass (`autorun_cast_sequence.lua`'s flow log: `0x5A`, `0xFF`, `0x14`, `0x1E` three vsyncs apart) |

The first two read off `autorun_round_boundary_hold.lua` (one row per pass
at `0x801D0B34`, the dispatch at `0x801D0C84` and the action SM's entry);
all three are battles with no stage module. The level-up banner's press skip
(`0x801E6078..0x801E60B4`, the countdown snapped to `-1`) exits on the
launching pass itself, so a press there holds the next round's `0x14` for
the glides' remaining passes: `ceil(16 / step) - 2` of them.

Between the teardown and the next action's seed the band holds no actor
plaque: the teardown's list wipe (`FUN_801D99BC` at `0x801E6170`) leaves
only the closing glides it re-spawns, and the next seed raises `0x44` from
the top edge (`FUN_801E6D84`). The port keeps the wipe
(`BattleState::action_hud_wiped`) until that raise, and the plaque draws
nothing under it once its closing glide has landed
(`legaia_engine_battle_hud::battle_active_actor`), as the move label does.
The readout bar (record 7) follows the same wipe
(`battle_readout_bar_slot`). On an item turn it names the member in `ctx[+0x20]`, the
item's target, and a Fury Boost raises the AP bar and plate (`0x0F` / `0x52`) over that
target in its place ([state `0x3E`](battle-action/states-spirit-run.md#state-0x3e---spirit---fire)). A retail recording across a turn handoff
(map01's Gobu Gobu strike into Evil Fly's turn, every vsync) holds it so:
the plaque slides out over twelve vsyncs, the band shows no plaque for
twelve more (`0x0A`, the seed `0x0C`, `0x14`, `0x19`), and the next plaque
slides in from above; the bar slides out, is absent for four vsyncs, and
rises again.

Port: the stepper counts the closing launch in its return
(`BattleState::step_action_plate_glides`), and
`BattleState::step_pass_glide_gate` reads the gate on the pass grid - a
pass is gated when a glide was in flight as the last pass ended, and a
staged battle spends the next ungated pass on the latch. The round boundary
(`RoundFlow::boundary_hold`) holds its last pass, the `0x14` dispatch,
while that gate is shut.

#### Action-phase openers

The action SM raises the bar from three places:

| Opener | Address | Raises |
|---|---|---|
| `0x0C` seed | `0x801E2F24` | the bar for the acting actor's target byte `+0x1DD` when it is a party slot; mode `0`, so it rises from `y = 234` to `192` beside the plaque's descent |
| Item pre-arm `0x3C` | `0x801E3DA0` | the bar for the acting member |
| item band `0x3E` | `0x801E401C` | the bar for a member target, or all three panels for a party-wide one (`t2 == 8`) |

A party member's attack on a monster therefore shows **no** readout at all, and
a monster's cast on a member shows that member's bar
(`nivora_duel_mid_blazing_slash` holds bar and plaque at ten of sixteen). The
openers test the target byte once, so a group cast raises no bar even after the
band rewrites its `8` / `9` to a slot (`sb t2,0x1dd(s3)` at `0x801E42D0` /
`0x801E431C`): `evolved_0x91_midcast`, Holy Eyes from a lone Vahn, holds `0`
mid-cast and its handle list carries no bar. The port draws the bar only after
an opener ran this action (`BattleState::readout_bar_glide`).

A counterattack runs no seed of its own. The strike loop's swap hands the
monster's action to the counterer, so the elements the monster's seed opened
stay up - the bar for its party target, the counterer - and the combo cluster
is never opened (`battle_vahn_tri_somersault_super`'s glide slots hold the bar
at `(16, 192)` and the move name, and no cluster record). Port:
`BattleState::counter_hud`, read by the bar and combo-style predicates.

#### Action-phase records

| Record | Element | Behaviour |
|---|---|---|
| 68 | actor plaque | at `(16, 12)` through every action |
| 81 | target plaque | a party member's action on a monster; `x` written to `304 - w` so the blue plate's cap ends at 312; rises from `y = 236` to the bar's row; wiped by the `0x51` teardown, sliding back out for categories `1..=3` |
| 76 / 77 | move name | `y = 150`, four X fields written to `0xA0 - width / 2`; plain glyphs, no plate |
| 80 | combo cluster anchor | `(328, 170)` to `(168, 170)` over sixteen frames |

A monster spell's name opens on the cast-begin pass `0x28` (`FUN_801D8DE8(0x4C, 0)`
at `0x801E4458`), not on the seed that stores `0x28`: the films of Bloody Horns and
Scythe Wind hold no name on the frame the seed's framing shows and the name on the
next. The port shows it from the pass after `0x28` (`battle_move_name`).

A monster's physical attack opens the same label from its clip: the anim commit
`FUN_8004AD80` reads the incoming clip entry's `+0x77` as a spell id and opens element
`0x4C` on that name, and the next commit takes it down
([monster-animation](../formats/monster-animation.md#a-monster-clip-names-its-move)).

A party art's name opens on the art's **commit**, not on the pass that stages it: the
anim commit's art-constant arm (`FUN_8004AD80`, `0x8004BB5C..0x8004BC40`) places the
record with `FUN_8004C650` and opens element `0x4C`. The strike loop stages the art's
byte as soon as the clip ahead of it commits and raises the `+0x1DC` bit-1 latch
(`0x801E3758`), so an art behind its starter waits out the starter's whole clip with
its byte staged and no name on screen. The port names the last art byte the strike
cursor has passed, less the byte the latch still holds (`battle_move_name`): the
`battle_ropeway_party_vahn_slash_kick_mid` film shows `Slash Kick` from the art's
commit on, as retail's frames do, where it had shown it through the `0x19` starter.

The target plaque's name carries the `0xCE` badge escape (`Gimard` at `x = 241`,
`Skeleton A` at 245, `Gobu Gobu` at 249). Move-name seats: `Somersault` 130,
`Tail Fire` 135, `Glare` 146. The cluster's own seats are in
`engine-battle-vm::battle_value_readout`.

**The cluster counts the total's digits over the whole word.** Its draw
(`FUN_801E805C`, `0x801E89D8..0x801E91B8`) seats every part off record 80's
widget: the word at `x + 0x50 - 0x10 * digits` (`DAMAGE` eight further left,
when the push count `ctx[+0x273]` reads `1`), the value's 16-px cells ending at
`x + 0x88`, and on a count above `1` the `HIT` word and the count's 24-px cells
above. The digit loops multiply by ten over the 32-bit total in
`DAT_8007BD14`, so a string's total past `65535` draws all its digits rather
than saturating. `crates/retail-exec/tests/value_readout.rs`
(`the_combo_cluster_draws_as_retail`) holds `combo_cluster` to that draw.

**A melee string opens the cluster when its total lands.** The melee kernel
banks each hit's damage in the target's word `+0x00` and writes the bank to
live HP in one arm (`FUN_801EC3E4`, `0x801EEA10..0x801EEA78`, selected by the
apply mode - [battle-action-queue](battle-action-queue.md)). That arm is the
kernel's only store to the readout flag: it raises `DAT_8007B64C = 0x78` and
stores the bank in `DAT_8007BD14` (`0x801EEA64..0x801EEA78`). A hit the mode
leaves banked pushes its numeral and writes neither. The readout pass
`FUN_801E805C`, which the action SM's prologue calls on every pass
(`0x801E2A70`), answers a raised flag with a non-zero damage word by calling
`FUN_801D8DE8(0x50, 0)` and clearing the flag (`0x801E808C..0x801E80B0`). Mode
`0` spawns record 80 at seat A and registers a fresh glide to seat B
(`0x801D92E8..0x801D93D8`). `battle_melee_hit_spark` is such a frame: the
Somersault's parked last beat landed the string, and the cluster reads `3 HIT`
/ `TOTAL 29` beside its `15`, at elapsed 12 of 16, `x = 208`.
`minigame_muscle_dome_retail_skeleton_hyper_arts` is the other side: three
swings' `430` sit in the Skeleton's bank at full HP, `DAT_8007BD14` reads `0`,
and no cluster is up as the Hyper Art commits. Port: `BattleHud::push_popup`
counts a melee hit hidden and `BattleHud::land_combo_total` opens (or
restarts) the cluster on the next battle frame after the hit event whose
`applied` is set (`BattleHud::defer_combo_total`): the frame driver runs the
action SM, and with it the readout pass, ahead of the actor-list walk whose
anim tick raised the flag, so the flag waits a frame. On
`map03_speed_wolf_strike`'s film retail's cluster stands at `x = 274` twelve
vsyncs past the bank on the displayed frame, where a same-tick open put the
engine's there in eight.

**A cast's hit opens it on the next battle frame.** The finisher `FUN_801DDB30` raises the
flag on the hit's own pass (below), the readout pass answers it at the head of the next
(`0x801E8068`) by seating record 80 at seat A, and the record takes its first glide step
on the pass after, the delay a released module cluster takes as well. On Gigaton Press's
film the `DAMAGE` word stands one step in (`x = 314`) two passes past the hit. A later hit leaves a cluster already up where it stands until its own open
restarts the slide. Port: `BattleHud::release_cast_open`. Grade `disassembly` for the
order, `capture` for the films.

**A hit that clears the flag counts without opening.** PROT 0959's wrapper
hits store `0` into `DAT_8007B64C` beside each HP write
(`0x801F7244` / `0x801F7AF4` / `0x801F7F18`) and its arm `0xF` raises it once
as it passes, so Megaton Press opens the cluster on the barrage's last pass
already reading `11 HIT` / `TOTAL 378`. Port: `BattleHud::hold_combo`, driven
by `BattleState::combo_cluster_held`. PROT 0960's Plasma Strike burst does the same
(`0x801F81BC`, raised by arm `0xF` at `0x801F84BC`): its one number goes up over the
victim and the `DAMAGE` cluster follows on arm `0xF`'s pass. The summon pre-hits do the same (PROT 0908, 0915, 0928, 0929, 0932, 0933, 0934): their popups go up with no cluster, which opens on the band's fold.
Mule's fold (PROT 0929) is the last pass of its arm 18, which counts its timer `0x801F9A80` down and strikes the row only on the pass it runs out (`0x801F869C..0x801F8904`): its cluster slides in as `4 HIT` once the arm's `154` vsyncs are over, where the port's had shown the wave's `3 HIT` from the arm's first pass.
PROT 0910's party slashes clear the flag on all but the fourth (`sb zero,-0x49B4(v1)` at `0x801F88DC`, behind a count of the module's own at `0x801F8DAC`), and they run past the band's fold, so Swordie's cluster first slides in on the lethal slash as `4 HIT` / `TOTAL`; the port held it from the cast's start only for the other modules, and the `0x88` film showed `DAMAGE` from the first slash on.

**Two enemy casts split their hits the same way.** Hyper Lightning's arm 7 (PROT 0937) and
Spore Gas's arm 4 (PROT 0939) land four wrapper hits each, and every one but the fourth
stores `0` into the flag (`0x801F76F8` beside the `HP - 1` cap, `0x801F70FC` behind a
`bne` on the count the arm bumps ahead of its roll), so the cluster slides in two battle
frames after the fourth hit already reading `4 HIT` / `TOTAL`. The hold is read a frame
late, so both casts hold it from their arming; with the hold raised on the first hit alone,
that hit's popup had opened the cluster and the `retona_songi_hyper_lightning` and Spore
Gas films showed `DAMAGE`, then `HIT` / `TOTAL`, under every hit retail frames bare.
Port: `SplitHits::holds_cluster_below`. Grade `disassembly` + `capture`.

**The cluster's word is the hit count's, not the action's.** The readout pass
tests the action's damage-number push count `ctx[+0x273]` against `1`
(`0x801E8AB0..0x801E8AB8`, and again at `0x801E8B64` ahead of the `HIT` word):
one push draws `DAMAGE` and its value, any other count draws `HIT` / `TOTAL`
with the count. So a cast that lands more than one hit reads `HIT` / `TOTAL`
as Megaton Press does, a one-hit cast reads `DAMAGE`
(`battle_gimard_tail_fire_a`), and so does any one-hit melee: every one-swing
monster strike closes on `DAMAGE` (the Ogre's on `battle_geremi_ogre_strike`,
Cort's on `battle_jou_cort_181_strike`). Port: `BattleHud::push_popup` sets the
cluster's style from its hit count.

**A monster's string on the party opens it too.** The cluster is the action's, not
the party's: the retail film of `battle_map03_heavy_grude_strike` reads `6 HIT` /
`TOTAL 1392` beside Vahn once the sixth hit lands, the sum of the six banked hits
(`207 + 251 + 227 + 204 + 209 + 294`), not the 180 HP he had, and holds it through the
fall. The engine film of the same state draws it on the same frames at the same seat
and value. Grade `capture`.

**A row-aimed cast opens value rows instead.** The action seed `FUN_801E6D84`
lists every living monster in `0x801F6978` when the target is the every-enemy code
`9` and no lone survivor replaced it (`ctx[+0x24B]`), and always for spells `0x82`,
`0x86` and `0x8D`, whose single target stays on the plate list. The finisher then
adds each hit to its target's halfword in the value window `0x801F6980`
(`0x801DE3C4..0x801DE43C`) with `_DAT_8007BD14` left at `0`, so the flag pass finds
no cluster to open. It opens a pair of records per row instead (`0x801E8128..`): the
row's name plate `0x60..=0x63`, rising from `y = 236` to `194`, and its value record
`0x5C..=0x5F` at the same `x`, gliding in from `160` off it; `0x801F6834` lists the
records by row count, so one row rests at `x = 244` and four at `16 / 92 / 168 / 244`.
Each value record's seat A is its own: `0x5C` and `0x5D` spawn at `x = 404` / `328`,
right of their rests, and `0x5E` and `0x5F` at `-68` / `-144`, left of theirs, so a
three-row window brings its first row in from the left and the other two from the
right. Port: `battle_value_readout::MULTI_ROW_SLIDE_SIGN`, held to the placement
table by `value_readout::the_value_readout_tears_down_and_draws_as_retail`.

A plate rises on its own seat pair, not on the value rows' glide scaled down: the HUD
glide step `FUN_801D9BBC` sets `y = 236 + (194 - 236) * elapsed / total` (`mult`, then
a truncating `div`, `0x801D9CB4..0x801D9CC4`), and the negative quotient truncates up, so
a plate between two rows stands on the lower one. `theeder_summon_value_rows_rising`
holds its three plates a row below the rows' `160`-unit glide scaled to `42` units.
Port: `battle_value_readout::multi_plate_dy`.

A row's name plate does not print the plaque's name. The seed hands each plate the
seat's **name line** `ctx + 0x292 + (seat - 3) * 0x20` (`0x801E6EF0..0x801E6F78`),
which the battle install cuts from the record's name (`FUN_80054CB0`,
`0x80054D68..0x80054FF4`): past a `> ` lead, past the `^X` caret escape and its
space, up to the `$` level mark. A line measuring `0x40` or wider whose last space
sits at index `3` or later becomes its first letter, a `.` and the rest from that
space. The twin letters (`Gimard A`) go to the plaque's `+0x1BC` copy only, so a row
carries no instance letter, no level mark and no element badge. Port:
`monster_catalog::battle_name_line`, which `battle_multi_readout_plates` prints;
`monster_install::the_seat_name_line_is_retails` holds it to retail.

The twin letters come from the install's tail (`0x80054FF8..0x80055144`). A seat
past `0` walks back to the nearest earlier seat whose formation cell
(`0x8007BD0C`) holds the same monster id. If that seat's `+0x1BC` is still bare
(the same length as this one), this seat takes ` B` and, while the action-state
byte `ctx[+0x7]` reads `0`, that seat ` A`; if it already carries a letter, this
seat takes the next one. The battle init installs with `ctx[+0x7]` at `0` (a
retail three-Gilium state reads `A`, `B`, `C`); the summon's seat-`4` install
(`0x801F1D1C`) runs mid-action. Port: `engine-battle-hud`'s `monster_name`,
which letters the seated monsters sharing a catalog name in slot order;
`monster_install::twins_are_lettered_as_retail_letters_them` holds it to retail
over generated formations at battle init. Retail keys on the monster id and the
port on the name, which part only for two ids sharing one name.
`FUN_801E805C` draws a row's digits as `16` px cells under its value record and the
`DAMAGE` word once, over the last row. A hit that keeps the flag down counts without
opening: PROT 0915's rolls store `0` there and its arm `0xC`'s pass raises it
(`0x801F7DA0`), so `0x8D` holds `75`, then `2574`, in the window from arm 8 on and
shows the rows only at arm `0xD`. PROT 0904's sweep does the same: each ray hit in
arm 12 stores `0` (`0x801F7D58`) and the pass that leaves the arm raises it
(`0x801F7F00`), so Theeder's rows open with arm 13 in the port as in retail, not on
the first ray's fold (the `0x82` film's retail frames show no plate until arm 13).
Zenoir's slam raises it on its own exit pass (`0x801F8104`), the fold's pass.
A held cluster or row set opens on the battle frame after the pass that lets it go:
the readout pass answers the flag at the head of the next pass (`lbu v0,-0x49B4(s0)`
at `0x801E8068`) and seats the records at seat A, and they take their first glide step
on the pass after. On the `0x82` film, paired on retail's frame steps, the `DAMAGE`
word stands at `x = 288` on the same pass of arm 13 on both sides. Opened a frame later,
the port's stood there a pass behind retail's, and arm 13 read `.991` for `.998`.
Port: `BattleHud::hold_combo_at`. Retail states: `0x8D` reads count `1`, window
`2574` and `_DAT_8007BD14 = 0` in arm `0xC`; `0x82` and `0x86` read the same shape,
`+0x1DD` staying `3` under `0x82`. Port: `BattleHud::multi_readout`,
`battle_value_readout::multi_row_cluster`, `battle_multi_readout_plates`.

**A party-wide cast opens nothing.** The flag a cast hit raises is the
finisher's: `FUN_801DDB30` stores `0x78` and adds the hit to the damage word
`_DAT_8007BD14` only when the attacker's `+0x1DD` is a slot (`sltiu v0,v1,7`
at `0x801DE370`), or the every-enemy code `9` with a party or creature
attacker (`0x801DE3B8..0x801DE428`). The party-wide code `8` falls past
both, so a monster's party sweep (Neo Star Slash, Doomsday) lands every hit
with the cluster shut and the `0x51` close finds no damage to re-open it on.
Port: `battle_combo_style` returns `None` for a party-wide Magic or Item
action.

**The `0x51` fade-down closes it in reverse.** The band's teardown - countdown
under `0xC`, once per action (`0x801E6158..0x801E6214`) - wipes the element
list (`FUN_801D99BC` at `0x801E6170`) and, when the action landed damage
(`_DAT_8007BD14 != 0`), re-spawns record 80 with mode `1`
(`FUN_801D8DE8(0x50, 1)` at `0x801E6360`), which places it at seat B and glides
it out to seat A. A `0x51` capture taken before the teardown still shows the
cluster at rest (`noa_levelup_fight_pre`); the continuation band `0x52` shows
none (`rim_elm_gimard_seru_capture_after`). The teardown can run on the pass
that leaves the band: a level-up banner's pad skip snaps the countdown to `-1`
from above `0xC`, so one pass stores `0x5A` and falls into the teardown, and the
cluster glides out from there. Port: `BattleHud::close_combo_on_fade_down`,
keyed on the action SM's teardown latch in `0x51` and `0x5A`. The re-spawn's
`_DAT_8007BD14` gate stands for the cluster being up: the action's seed clears
the total (`0x801E2C4C`) and the readout pass opens the cluster only on a
non-zero one (`0x801E80A0`); `action_sm.rs` holds the two to the same pass.

**Every element the teardown re-spawns leaves on a glide.** Mode `1` places a
record at seat B and glides it to seat A, so each `FUN_801D8DE8(id, 1)` of the
`0x51` teardown (`0x801E6178..0x801E6204`) is a slide out, not an unload: the
action's own element `ctx[+0x18]` (record 7, the readout bar, for the member in
`ctx[+0x20]`; or record 6 with `0x4E` / `0x4F`, the roster panels), the
level-up banner `ctx[+0x26]`, the Spirit pair `0x0F` / `0x52` under the
`ctx[+0x19]` latch, and the actor plaque `0x44` for every category but Run.
All of them start on the one pass and run the same sixteen vsyncs, which
outlast the band: the next actor's `0x0A` still shows them low on the screen.
The `*_pre_*` monster-cast states record the closes of what came before
them - Kemaro's strike on Noa (bar, plaque, cluster), a party-wide item (the
three panels and the plaque), a Spirit turn (the AP bar and plate and the
plaque). The next action's seed wipes the list first (`FUN_801D99BC` at
`0x801E2CF4`) and clears `ctx[+0x18]` and `ctx[+0x19]` (`0x801E2D00` /
`0x801E2D08`), so the closes are per action. `ctx[+0x18]` is written where
a bar or the panels open: `7` by the seed's Attack arm and the Magic arm's
keep-`0x28` route for a party **target** (`sltiu v0,t2,0x3` at `0x801E2F2C`,
whoever the actor is) and by the `0x3E` band (`0x801E4044`), `6` by the `0x3E`
band for the party-wide code (`0x801E407C`) and by `FUN_801E6D84`'s
party-wide arm for a monster caster. Port:
`BattleState::action_hud_close`, read by the plaque, bar, panel and Spirit
predicates through `battle_hud::action_hud_closing`. The port's glide stepper
leaves the closes out of its return value, so a round prompt opening under
the last action's closes is not held for them as retail's menu SM is.

**The target plaque leaves the same way.** The wipe takes record 81 with the
rest of the list, and the sweep re-spawns it with mode `1` only for a monster
target under categories `1..=3` (`FUN_801D8DE8(0x51, 1)` at `0x801E6344`): it
slides from its row back to `y = 236` over sixteen vsyncs and is gone, and a
plaque the sweep does not re-spawn is gone at the wipe. The same `0x52` capture
shows none. Port: `BattleState::action_hud_wiped`, set on the teardown's
actor-plaque unload, with the closing launch on `target_plaque_glide`
(`battle_hud::battle_target_plaque` / `battle_target_plaque_dy`).

#### Party HP / MP seed

`FUN_80053CB8` seats every member's HP and MP from its **character record**,
never from a field actor. Per present-party id `n = DAT_8007BD10[slot]` it reads
record `0x80084140 + (n - 1) * 0x414` (`0x80053D8C..0x80053E58`):

| Record field | Actor field |
|---|---|
| `+0x6CE` | live HP `+0x14C` and the displayed-HP cursor `+0x172` |
| `+0x6CC` | max HP `+0x14E` |
| `+0x6D2` | MP `+0x150` and `+0x174` |
| `+0x6D0` | max MP `+0x152` |

The port's party band is the field actor table, which a scene script can blank
(`opurud` resets slots 1 / 2), so its battle entry re-seats the three values
off the roster (`World::seed_party_battle_hp_from_records`).

**Port.** `engine-battle-hud` carries the rule as predicates
(`battle_panels_visible`, `battle_readout_bar_slot`, `battle_begin_tab_visible`,
`battle_ring_ap_plate_value`, `battle_move_name`, `battle_target_plaque`,
`battle_combo_style`, `battle_magic_chip`) and decodes the table itself
(`subdraw_step`). The disc-gated
`crates/engine-scene/tests/battle_hud_subdraw_disc.rs` holds those constants to
the disc's bytes. Both hosts feed the predicates into one
`engine-ui::BattleHudFrame`, and the chip projection (`battle_command_chips`)
is shared too.

### The target-select plaque (record `0x29`)

While a target cursor rests on a monster, retail draws one blue plaque with that
monster's name (the item and spell target steps `0x12` / `0x1B` open it for a
pointed party member too) - placement record `0x29` (disc seats `(328, 162)` /
`(200, 162)`, width `96`, style pair `0x0101`). `FUN_801D5854`'s target arm
seats it ([the shift](#the-record-4142-shift-inside-fun_801d5854)). Captured on
`party_basic_attack_vs_gobu_gobu`: "Gobu Gobu" measures `55`, rests at
`(205, 162)` and reads `x = 333` mid-slide. The commit arms of `FUN_801D388C`
later copy this record into the commit log's target column (`jal 0x801D5718`
with `a1 = 0x29`, `0x801D3E64..0x801D3E70`).

The record's string is the target's name payload `+0x1BC`
(`addiu a0,a0,0x1bc` / `sw a0,0x3ec(s1)` at `0x801D5B40..0x801D5B48`), the
buffer the bottom-right target plaque prints, so a name carrying the caret
escape wears its [element badge](#the-element-badges-and-their-per-badge-palette)
on the picker too, and the measured width grows by `20 + 5`. "Gobu Gobu" is one
of the names with no escape; `Vera` (`^F`) shows the light badge.

**Slide.** Each cursor step re-seats the pair (records `0x29` / `0x2A`,
[the shift](#the-record-4142-shift-inside-fun_801d5854)) and opens both on mode
`0`: the `0x5A` arm's left / right presses run `FUN_801D388C(0xD)`
(`0x801D2218` / `0x801D2264`), whose step is `01/3 0D/3 1A/3 29/0 2A/0`, and
the item and spell target steps carry the same pair (`0x14`, `0x18`). The new
name walks from `max(rest + 0x80, 0x148)` to its rest seat while the name the
cursor left walks from its rest seat out to record `0x2A`'s disc seat B,
`x = 328`, on one sixteen-vsync linear glide (`FUN_801D9BBC`). The steps that
open the cursor (`0x2D`, `0x30`) carry `29/0` alone, so the first name slides
in with nothing going out.

Both hosts draw it from the shared builder (`BattleHudFrame::target_select`,
model `battle_hud::battle_target_select_plate`, seat law
`battle_chrome::target_select_plaque_x`). The glide is
`BattleHud::target_select` (`TargetSelectSlide`), seated by the per-tick HUD
fold and keyed on the pointed actor slot, so two monsters with one name still
slide.

### Enemy target strip

While a target picker's cursor is on the enemy row, both hosts can list the
deduplicated monster names: `battle_hud::battle_enemy_target_rows` builds the
rows off the live monster slots (identical adjacent monsters collapse into one
run whose label takes the dedup suffix, `FUN_801D9D3C`), and each host runs the
centre / relax / clamp layout (`target_picker::layout_enemy_menu_rows`) with
its font as the measurer. The X the layout averages is each monster actor's
`+0x34`, its battle world X (`0x801D9E00`), so each row sits over its group.

<a id="the-widget-class-table---where-every-chrome-sprite-comes-from"></a>
## The widget-class table

Every sprite the chrome draws comes out of one array: the widget-class table at
`SCUS_942.54` VA `0x800732A4`, `0x0C` bytes per record, `0x9D` records. The
run's end is structural: `0x800732A4 + 0x9D * 0x0C` is exactly `0x80073A00`,
the frame tile-set pool the class arms read next. Parser
`legaia_ui_formats::ui_widgets`; disc-gated oracle
`crates/ui-formats/tests/ui_widgets_real.rs`.

A placement record's two frame-style bytes are indices into this table. Style
`0x01` is widget record `0x01`, the blue plate body; style `0x02` is record
`0x02`, the carved-gold one. The join holds for all 103 initialised placement
records: every style byte names a real widget record, and each named surface
resolves to the art the packets drew.

### Record layout

| Offset | Type | Field |
|---|---|---|
| `+0x00` | u8 | frame **class** - which layout arm draws it (`0..=6`, jump table `0x80010D18`) |
| `+0x01` | u8 | **tile-set** index into the frame pool at `0x80073A00` |
| `+0x02` | i8 | **chain delta** to the next record in this widget; `0` ends the run |
| `+0x03` | u8 | **palette** byte - bit 7 semi-transparent, the rest a packed CLUT address |
| `+0x04`..`+0x07` | u8 x4 | source rect `u`, `v`, `w`, `h` on the system-UI sheet |
| `+0x08` / `+0x0A` | i16 | seat bias `dx` / `dy` |

Two SCUS routines read it:

| Routine | Draws | Bias |
|---|---|---|
| `FUN_8002C488(x, y, id)` (`ghidra/scripts/funcs/8002c488.txt`) | exactly one sprite at the caller's `(x, y)` | never applies `+0x08` / `+0x0A` |
| `FUN_8002C69C(x, y, w, h)` (`ghidra/scripts/funcs/8002c69c.txt`), the `POLY_FT4` / `SPRT` emitter | a sized widget, record index in `gp+0x14C` | applies the bias, then follows the chain |

The chain loop in `FUN_8002C69C` is `lb v1, 0x2(s7)` at `0x8002FF00`, `addu`
into the index, and re-entry at `0x8002C780` unless the delta is zero.

The `(x, y)` it is called with is the **glyph pen** - the content box's
`(x, y - 2)` - and the bias converts pen to frame origin. The plate run's
`(-8, -4)` takes the plaque's pen `(16, 12)` to the plate at `(8, 8)`, and the
framed window's `(-8, -8)` takes a banner pen `(16, 12)` to a frame at
`(8, 4)`. Both are packet-confirmed.

That split is why the status marker lands at `pen + (0x3B, 2)` - its caller
`FUN_8002C2E4` supplies the offset - while the roster panel's `HP` label lands
at `pen + (-1, 17)` because record `0x07` carries it.

### The palette byte is a packed CLUT address

Both routines decode `+0x03` with the same six instructions, and it has two
forms:

```text
bit 6 clear:  CBA  = 0x7FC0 + (b & 0x3F)      -> VRAM row 511, x = (b & 0x3F) * 16
bit 6 set:    fb_y = 498 + ((b & 0x3F) >> 2)
              fb_x = 896 + (b & 3) * 16
```

The first form is the system-UI sheet's own sub-palette strip on VRAM row 511
(blue is sub-palette 4, carved gold 12, the marbled panel 0). The second
addresses a separate 4-wide block of CLUTs at VRAM `(896.., 498..501)`, which
the [element badges](#the-element-badges-and-their-per-badge-palette) use.

Bit 7 selects the GP0 code: `0x66` (semi-transparent sprite) instead of `0x64`
(opaque). The packet word is `0x64808080` / `0x66808080` (`0x8002C4C0`,
`0x8002C5C4..0x8002C5CC`) - colour `0x808080`, the neutral multiply, so a
widget sprite shows its palette colours unchanged.

### Chains: a widget is a run of records

`+0x02` is a signed hop, so one style draws several sprites:

| Style | Chain | What it lays out |
|---|---|---|
| `0x2B` | `0x2B → 0x2C → 0x2D → 0x2E → 0x2F` | the active-actor bar: `HP` label `(+64, +2)`, `/` `(+120, -4)`, `MP` label `(+176, +2)`, `/` `(+224, -4)`, then the blue plate body |
| `0x07` | `0x07 → 0x08 → 0x09` | a roster panel: `HP` row `(-1, +17)`, `MP` row `(-1, +32)`, then the 102x48 marbled plate at `(-5, -4)` |
| `0x33` / `0x34` / `0x35` | `→ 0x41 → 0x42 → 0x08 → 0x09` | the same panel with its level / status marker, one style per party slot |

Against the bar's pen `(16, 192)` those biases give `(80, 194)`, `(136, 188)`,
`(192, 194)`, `(240, 188)` - the four seats the packets carry.

### Classes and the frame pool

The class byte picks the layout arm. Two matter for the battle screen:

- **class 3** - the rounded **plate run**. It reads a `(left cap, right cap)`
  quad pair from `0x80073A60 + tileset * 8`; tile-set 3 gives
  `(208, 0, 8, 20)` / `(216, 0, 8, 20)` (blue) and tile-set 4
  `(208, 64, ...)` / `(216, 64, ...)` (gold). Body tiles come from the record's
  own rect. Tile-set `0` is the sentinel the arm skips, so a cap-less run is
  expressible.
- **class 0** - the rectangular **9-slice window**. It reads eight quads from
  `0x80073A00 + tileset * 0x20` in the order top-left, top-right, bottom-left,
  bottom-right, top, bottom, left, right. Tile-set 0 is the gold border: 4x4
  corners and 24x4 / 4x24 edges cut from one 32x32 patch at texels `(160, 0)`.

A cap pair is the last two quads of a frame set, which is why `0x80073A60` sits
three tile-sets into the pool.

### The status-element badge sheet

The nine ids the status ladder emits, `0x18..=0x20`, are **48x16 cells in a
two-column block** on the system-UI sheet, each with its own row-511
sub-palette. The art is a word tag, not an icon:

| Sprite | Mask tested | Sheet cell | Sub-palette | Reads |
|---|---|---|---|---|
| `0x18` | `0x0001` | `(0, 48)` | 9 | `Venom` |
| `0x19` | `0x0002` | `(48, 48)` | 10 | `Toxic` |
| `0x1A` | `0x0004` | `(48, 80)` | 16 | `Stone` |
| `0x1B` | `0x0078` | `(48, 112)` | 14 | `Rot` |
| `0x1C` | `0x0380` | `(0, 96)` | 17 | `Rage` |
| `0x1D` | `0x0400` | `(0, 64)` | 11 | `Numb` |
| `0x1E` | `0x0800` | `(0, 80)` | 15 | `Sleep` |
| `0x1F` | `0x1000` | `(48, 64)` | 13 | `Curse` |
| `0x20` | HP `== 0` | `(48, 96)` | 18 | `Faint` |

The block's tenth cell (`(0, 112)`) is other art - there is no tenth badge. The
no-ailment marker, sprite `0x0A`, is a plain 16x10 `LV` label at `(192, 86)` on
sub-palette 1, the same label set as `HP` and `MP`.

**Sub-palettes 16..18 come from a second file.** The system-UI sheet's own CLUT
block is `16 x 16` at VRAM `(0, 511)` - sub-palettes 0..15 and no more.
Sub-palettes 16 / 17 / 18 come from a separate **CLUT-only TIM** immediately
before it at `PROT.DAT[0x1858]` (`0x1858 + 0x88 == 0x18E0`), whose block is
`16 x 3` at VRAM `(256, 511)` (so the strip runs to VRAM x 288) and whose image
block is a four-word stub. An atlas bake rooted at the sheet cannot see it,
which is why the port's badge accessor answers per cell. Constants and bake:
`engine-menus::save_menu_atlas::SYSTEM_UI_CLUT_EXT_TIM_OFFSET`.

### The element badges and their per-badge palette

The badge strip is eight consecutive records, `0x8B..=0x92`: `20 x 12` at a
32-texel pitch from `u = 6`, row `v = 192`. Their palette bytes are
`0x40 + index`, and the bit-6 decode turns that walking byte into a 4-wide by
2-tall block of CLUTs:

```text
badge i -> palette 0x40 + i -> CLUT ( 896 + (i % 4) * 16 , 498 + i / 4 )
```

This reproduces every captured pair - `u = 6` with `(896, 498)`, `38` with
`(912, 498)`, `166` with `(912, 499)`, `230` with `(944, 499)`. The low two bits
of the index pick the column and the next two the row, so the colour is
per-element and the geometry is not.

A sibling strip of eight *winged* badges lives at `0x94..=0x9B`, `28 x 12` from
`u = 2` on row `v = 208`, on the second CLUT block (`0x48 + index`, rows
500 / 501 - byte-identical to 498 / 499 in a live frame). Record `0x9B` is the
one asymmetry: it reads `v = 192`, so the eighth wide badge samples the
square-framed art on the plain row. The winged eighth badge exists in VRAM and
no record selects it.

**Neither strip's texels are on the system-UI sheet.** Rows `v = 192` and
`v = 208` are past that TIM's 192 and belong to the **extension strip** that
continues the page at VRAM `(896, 448)`
(`title_pak::OVERLAY_SYSTEM_UI_EXT_TIM_OFFSET`, strip `v` = sheet `V - 192`).
Each of the four CLUT rows `498..501` is a whole sibling TIM of its own -
`0x10178` / `0x100D0` / `0x10028` / `0xFF80` - so a badge's palette is
`(row TIM, index & 3)`. The port bakes the plain eight from the first two
(`save_menu_atlas::add_element_badge_sprites`); the winged four on row 500 are
already baked as the status screen's ATR icons, which is the same art.

**The selector is markup in the monster's own name.** No code computes a badge
id. The badge is the `^`-plus-letter escape the archive name carries
([monster record](battle.md#monster-record-source-layout)), so the plaque draws
whatever badge its string names and nothing when the string has none. A census
of the decoded blocks (`asset monster-archive --dump-block`, all 186 populated
slots):

- **64 of 186** names begin with `5E` (`^`) plus a letter; the other **122** do
  not, and those actors wear no badge.
- The caret letter is a **bijection** onto the record's element byte `+0x1D`
  with zero exceptions:

  | Letter | Element byte | Element | Count |
  |---|---|---|---|
  | `^A` | 2 | Fire | 9 |
  | `^B` | 4 | Thunder | 9 |
  | `^C` | 3 | Wind | 9 |
  | `^D` | 1 | Water | 9 |
  | `^E` | 0 | Earth | 9 |
  | `^F` | 5 | Light | 12 |
  | `^G` | 6 | Dark | 6 |
  | `^H` | 7 | Neutral | 1 |

- Thirteen records carry element `7`; exactly one of them carries `^H`, and the
  other twelve carry no escape and draw nothing. So the badge follows the name,
  not the element byte.

Two escape encodings coexist. The **archive name's** badge prefix is plain
ASCII `^` (`5E`) plus a letter, verbatim in the decoded block and copied
verbatim into the actor's display-name buffer `+0x1BC`. The `0xCE`-lead form is
the *runtime-composed* HUD label string (actor `+0x29`, an icon index then the
text), where the text engine carries the leading `^X` as the `0xCE` icon escape
(`0xCE 0x14 0x20 'G' ...` for `^A Gimard`).

**Port.** The plaque widens by `20 + 5` exactly as `name_plaque` lays out, and
the geometry and palette decode are disc-read. Both plaques that carry a badge -
the top-left actor plaque (`battle_hud::battle_plaque_element_badge`) and the
bottom-right target plaque (`battle_hud::battle_target_plaque`) - read the caret
letter `legaia_actor_formats::monster_archive` lifts off the name
(`MonsterDef::plaque_badge`), never the `+0x1D` element byte. Reading the
element byte would give Fire Gimard (element `2`) strip cell `2`, the green
Wind badge, and would badge every unescaped monster where retail draws
`Skeleton A` bare.

### Four ids are not on this sheet at all - they are the save-slot portraits

`FUN_8002C488` has a second arm for ids `0x86`, `0x87`, `0x88` and `0x8A`. They
draw through texture page `0x1F` (VRAM `(960, 256)`) instead of `0x1E`
(`(896, 256)`), take their CLUT from the four-word side table at `0x80073DB8`
instead of their palette byte, and are the only ids whose `+0x08` / `+0x0A` bias
appears on the single-sprite path. Only `0x8A` carries a non-zero one,
`(-8, -8)`, which centres the 32x32 frame on the seat a 16x16 face takes.

The side table reads `(976, 304)`, `(976, 305)`, `(976, 306)`, `(976, 307)`. The
records' rects (`(64|80|96, 0, 16, 16)` and `(64, 16, 32, 32)`) address VRAM
`x = 976 + u/4` at 4bpp, i.e. `(976..988, 256..272)` and `(976..984, 272..304)`.
Those are the framebuffer coordinates of the four load-screen TIMs at
`PROT.DAT[0x1AC90]` and `[0x1AED0]` - the three party-member face portraits and
the empty-cell frame the save-slot grid draws
(`title_pak::OVERLAY_LOAD_PORTRAIT_TIM_OFFSET`, port
`engine-ui::title_save::slot_grid`). One asset, two consumers.

## Message and intro banners

### The full-width message banner

The top-of-screen banner every battle message uses is a class-0 window,
packet-pinned mid-fight (`rim_elm_gimard_seru_capture_after`,
`noa_levelup_banner`).

| Property | Value |
|---|---|
| content pen | `(16, 12)` |
| frame | origin `(8, 4)`, 28 tall (interior 20), spanning `(8, 4)..(304, 32)` |
| border | left / right columns 4 wide; top / bottom edges tile 24 wide from `x = 12`, last tile clipped |
| content box | fixed `280 x 12` - **not** measured from the message |
| raising records | `0x45..=0x4B`, `0x59`, `0x65`, `0x66`, frame style `3`, seat `(16, 14)` |

The class-0 law is the content box grown by 4 on each side for the interior
(`w + 8`) and by 4 more for the border, so the right column starts at
`pen.x + w + 4`.

**The frame is filled.** Ahead of the border sprites the display list carries a
run of opaque gouraud textured quads (`POLY_GT4`, code `0x3C`) covering the
whole frame rect: the 32x32 blue-marbled patch widget record `3` carries as its
own rect, texels `(128, 0)` on CLUT `(32, 511)`, tiled in 32-pixel columns from
the frame origin with the last one clipped (eight full columns and an 8-wide
one for the 296-wide frame), texels 1:1 with pixels, vertex grey `0x40` along
the top edge and `0x88` along the bottom. The emitter is `FUN_8002BDC4`, which
the layout dispatcher calls for every class-0 node (`jal` at `0x8002D7E8`). It
steps columns by the record's `w` and bands by its `h`, restarts the texture at
each band, and ramps the grey `0x900 / height` per band, so a taller frame -
the 58-tall window under the same `noa_levelup_banner` frame - is two bands,
`0x40 -> 0x67` and `0x67 -> 0x88`.

The same frames catch the actor-name plaque parked: a gold plate run at
`(8, -30)` with a 27-pixel interior (cap, one 16-wide body tile, one clipped to
11) and `Vahn` on the pen at `(16, -26)` - record 68's parked seat `(16, -24)`
through the pen and bias law.

**Port.** [`engine-ui::battle_hud_chrome`](../../crates/engine-ui/src/battle_hud_chrome.rs)
carries the geometry: `banner_frame` / `banner_interior`, the fixed
`BANNER_BOX_W`, the tiled-edge emit, and the fill `class0_fill_draws_at`, which
draws a one-band frame from the gradient-baked interior tile and a taller one
as tinted rows of the raw tile. The HUD builder draws it in place of the
plaque. It carries the port's two battle messages, level-up and Seru-capture.
The port raises both a mode-tick **after** the fight has handed the frame back
to the field, where retail raises them on the battle result screen, so the
widget is not gated on battle mode. A multi-line message grows the interior by
the 14-px text pitch per extra row and nothing else moves.

**The banner glides.** Records `0x59`, `0x65` and `0x66` are raised and unloaded
through the spawner `FUN_801D8DE8` like every other element, so each raise and
unload is a tracked glide (`FUN_801DB7B0`, stepped by `FUN_801D9BBC`): the raise
spawns the line at seat A `(16, -24)` and walks it down onto seat B `(16, 14)`
over sixteen frames, the unload walks it back up and the line goes when it
lands. The plaque stays drawn under the frame until the frame reaches its row;
a recording of Viguro's magic-level line holds `Vahn` below the half-lowered
frame. The port keeps the glide on `BattleMessageBanner::glide` and steps it
with the other plates, so it holds the menu SM's pass gate as they do.

### The bottom message bar (record `0x5B`)

The steal captions ("Stole the ...", a thief's loot handed back) rise on the
active-actor bar's seat, and they are a framed window like the banner above,
not a plate run like the bar. Placement record 91 ships seats `(16, 236)` /
`(16, 194)` and content box `288 x 12` - the bar's (record 7) - but node kind
`13` against the bar's `0`, and frame style `0x44` against the bar's `0x2B`.
Style `0x44` is widget record `0x44`, byte-identical to the banner's record
`3`.

`player_steal_skeleton_banner` shows the result: the blue marble fill inside
the gold border over `(8, 184)..(312, 212)`, the pen `(16, 192)` inflated by
the class-0 frame's 8 pixels, with the caption on the pen. Port:
`BattleHudFrame::message_bar` draws `class0_frame_draws_at` on the bar's name
pen; while it is up the readout bar does not draw.

**It rises on a glide.** `FUN_801D8DE8(0x5B, 0)` spawns the bar at seat A and
registers a glide record to seat B like any mode-`0` raise. The record
`zeto_call_wave_mid_cast` holds reads start `(16, 234)`, target `(16, 192)`,
total `16`, elapsed `11`; the older ordering table draws the frame's top edge at
`y = 208` (elapsed `7`, a step-`4` pass) and the displayed frame at `y = 219`
(elapsed `3`). Port: `BattleState::message_bar_glide`, stepped with the action
plates' glides, read by `battle_hud::battle_message_bar_dy` into
`BattleHudFrame::message_bar_dy`; started by a cast module's raise
(`World::raise_module_message_bar`). Glare's raise is a mode-`0` call like the
rest (`clear a1` at `0x801F7160` / `0x801F7178`, `jal 0x801D8DE8` at
`0x801F7188`) and glides the same way. So are the melee steal's two raises
(`jal 0x801D8DE8` / `move a1,zero` at `0x8004B37C` and `0x8004B628`) and
Fatal Decision's prompt and outcome lines.

The frame covers the plates on its row from below, row by row: the readout bar and the target plaque keep the rows above its top edge until it has climbed past them. The hosts draw every glyph over every sprite, so the builder cuts the hidden rows out of both (`cut_draws_under`).

**A mode-`1` call sends it back down.** Fatal Decision's arm 6 calls the
spawner with `a1 = 1` as the wheel is stopped (`0x801F7708`): mode bit 0 set
spawns the element at seat B and glides it to seat A (`0x801D935C..0x801D93D8`),
so the bar sinks with its line still on it and the readout shows again as the
frame clears the plate. Seat A's row `234` puts the frame's top edge at `226`,
under the battle display's last row (`224`), so a landed bar is out of view;
the port retires it there. A recording of Shade's cast holds the bar eight
rows down two vsyncs after the stop and gone by the twelfth. Port:
`LogLaunch::inbound` on `BattleState::message_bar_glide`, read by
`battle_message_bar_dy`. Grade `disassembly` + `capture`.

**The readout bar stays under it until it is covered.** The bar is queued behind
the readout on the same seat, so a bar still rising from below leaves the plate
in view and a risen one hides it: films of Glare and Melt Spray hold the
victim's readout through the first half of the glide, the frame's top edge
climbing under it. The readout's numbers ride the text layer, so the builder
drops the readout once the frame's top reaches the plate's bottom row
(`battle_hud_draws_for`). Dropped on the raise, the plate went a half glide
early. Grade `capture`.

**It is queued after the target plaque.** The same capture's ordering table
links the target plaque's sprites ahead of the bar's, so a bar risen over the
plaque hides it and a bar still gliding up from below leaves it in view. The
port's plaque name rides the text layer, which draws over every sprite, so the
builder drops the plaque once the bar's frame top reaches the plaque's top.

**Cast modules raise it with their own lines.** Sites across the band
store a pointer into the module image at `0x800774AC` and call
`FUN_801D8DE8(0x5B, 0)`: Call Wave's "Expect a powerful attack on the next
turn!" (`0x801F7EF4`, PROT 0946 arm 0, `0x801F6CAC..0x801F6CE0`), Power Up's
"Agility increased!", 0945's "All status increased.", Xain's "Xain is saving up
his strength." and the PROT 0955 cell's outcome lines among them. The
[presentation decode](cast-module/port-presentation.md) reads each as a
`HudElement` site with the line's VA and the phase the code after the call
stores, and the engine raises the bar on the pass that leaves the arm that way
(Big Wave leaves Call Wave's arm 0 for arm 4 without the raise). A site whose
exit does not fold (PROT 0953's charge branch, the 0955 cell's conditional
outcomes), and a line empty in the image (a buffer the module composes at run
time), are not raised by the decode.

Two of those buffers are composed by hand: Nighto's and Aluru's result lines,
the victim's name followed by the module's tail ("... has been annihilated.",
"... is confused.", or Nighto's "No effect." alone). Aluru's goes up only on
a kill, on its last arm, and is the window a retail Done band shows under the
magic-level banner; Nighto's goes up on its arm 13 for every outcome. Where
each is composed and raised: [cast-module.md](cast-module/notes-directors.md#instant-kills-records-and-result-lines).
The caption carries its subject's slot rather than the name
(`StealCaption::subject`), and `battle_message_bar` prints the name the
plaques print, twin letter included, ahead of the tail. Both hosts draw it
through `engine-screens`, like every other bar line.

Glare (PROT 0940, body `0x801F69F8`) raises the same element with its own
line: the module image's `0xC1 k` " has turned to stone." for the petrified
party seat's character (`0x801F85E8` / `0x801F8600` / `0x801F8618`, picked
on `0x8007BD10[seat]` at `0x801F70F0..0x801F7170`), or "Nothing happened."
(`0x801F8630`) for a failed roll, a guarded seat or a monster seat, pointed
into record `0x5B`'s content word `0x800774AC` before
`FUN_801D8DE8(0x5B, 0)`. Port: `World::raise_glare_caption`, on the steal
caption's seat (`zora_glare_petrify_post`).

### The battle-intro enemy-name banner

The banner that names the enemies while a battle opens is **not** a placement
record. `FUN_801D9D3C` - the flow-`0x0A` composer, referenced by a single `jal`
at `0x801D0DFC` (sweep `scripts/ghidra-analysis/find-address-word-refs.py`) -
lays its labels out itself and hands each to `FUN_8003541C` with **immediate**
geometry. It reads no field of the placement table, and writes only record 67's
`+0x14` string pointer.

| `FUN_8003541C` argument | Intro name label | Formation line |
|---|---|---|
| id | group index `0..=3` | `4` |
| node kind (`a1`) | `0` | `0` |
| pen | `(laid-out x, 48)` | `(16, 12)` |
| box | measured width x `12` | `288` x `12` |
| frame style (eighth argument) | `3` | `3` |

Frame style `3` is widget record `3` - class 0, tile-set 0, sub-palette 2 - so
the intro wears [the message banner](#the-full-width-message-banner)'s frame. An
ordering-table walk of a live intro frame
([`widget-draw-sweep.py`](../../scripts/mednafen/widget-draw-sweep.py)) shows,
per label: a 4x4 corner pair from texels `(160, 0)` and `(188, 0)`, 24-wide top
and bottom edges from `origin + 4` with the last tile clipped, 4x20 side
columns, every piece on CLUT `(32, 511)`, over the same marbled fill (three
`POLY_GT4` columns for `Moldy Worm`, `(78, 40)` 32 / 32 / 18 wide). Frame
origin is the pen less `(8, 8)` and the right column lands at
`pen.x + width + 4`: `Moldy Worm` on pen `(86, 48)` 66 wide frames `(78, 40)` to
`(159, 67)` with its top edge tiled at x `82` / `106` / `130` and clipped to 2
pixels at `154`. The labels are white glyphs on that fill. None of the border
tiles matches a widget record's own rect, because a class-0 frame's eight quads
come from the tile-set pool at `0x80073A00`.

**One label per monster group.** The composer walks the four monster-slot ids
at `0x8007BD0C` and runs consecutive equal ids together. The first member of a
run copies the actor's display name (`actor+0x1BC`); the second drops that
name's trailing per-instance letter and appends the rodata string `* 2`
(`strlen` / `sb zero` / `strcat` at `0x801D9E34..0x801D9E60`); each further
member increments the appended digit. Three `Killer Bee` actors - the plaque in
the same capture reads `Killer Bee B` - reach the banner as `Killer Bee * 3`.

**The seat is over the enemy.** A group's label is centred on its members'
average battle world X, `actor+0x34` (`lhu a0,0x34(v0)` at `0x801D9E00` /
`0x801D9ED4`): `x = 0xA0 + (avg >> 3) - width / 2`. A relaxation pass then walks
every pair, splits an overlap evenly once the gap between two labels falls
under 20 pixels, clamps each label to `6 <= x <= 0x13A - width`, and repeats
until a whole pass moves nothing.

**A badged name wears its badge.** The label is the group's display name
`+0x1BC` copied into the composer's buffer at `ctx + 0x29 + group * 0x20`
(`jal 0x8003CA78` at `0x801D9DF0`), caret escape and all, and the width
`FUN_80035F04` measures (`0x801D9F7C`) covers the escape and its trailing
space. So an escaped name prints its
[element badge](#the-element-badges-and-their-per-badge-palette) at the pen
and the name `20 + 5` right of it, and the seat law centres the wider label:
retail footage of a Gimard opening shows the fire badge in front of the name,
and a Karisto opening on `Moldy Worm` and `Grude`, neither escaped, shows
none. The commit log's target column is the same string: the commit arm copies
record `0x29`'s string pointer and width into it (`FUN_801D5718`, `+0x14` and
`+0x06`), so a badged target wears its badge there too. So does a composed
message-bar line whose subject is an escaped monster (Nighto's "... has been
annihilated."), since the module copies the name with `FUN_8003CA78`.

**No slide.** The intro labels are spawned at their final seat; this path calls
neither `FUN_801D8DE8` nor the glide `FUN_801DB7B0`. The round HUD that
replaces the banner is spawned from records 68 and 7 at their disc seats and
glides over sixteen frames.

**Lifetime is the intro timer.** The labels live from the `0x0A` edge to the
`0x0B` expiry, where `FUN_800355F0` destroys every text actor in one sweep, so
the banner's span is `ctx[+0x6D6]` - `0x5A` frames, or `0x78` when
`ctx[+0x290]` is set.

**The ids collide with the command chips.** Placement records `0..=5` carry
element ids `0x03` / `0x04`, the same values the intro hands out, and
`FUN_8003541C` *reuses* a node whose id already exists. Nothing overlaps only
because the expiry sweep empties the list before the round prompt builds
`Begin` / `Run` at the `0x14` edge.

**The formation line is record 67's content without record 67.** The
`ctx[+0x290]` arm at `0x801DA234` stores the chosen line into record 67's
`+0x14` and then draws it with immediates that reproduce that record - pen
`(16, 12)`, `288` wide, style `3` - under id `4`. Record 67 itself is opened
afterwards by the post-intro sub-draw, which re-raises the same string under
id `0x2B`, the record's `+0x01`. See
[the formation banner](battle-command-flow.md#the-formation-banner).

**Evolved Cort opens with no banner.** The `0x0A` arm compares monster-slot 0's
id (`0x8007BD0C`) against `0xB5` and on a match skips the composer
(`li v0,0xb5` / `beq` at `0x801D0DF0`), arming the same `0x5A` timer but
setting `ctx[+0x06] = 0x0C` instead of `0x0B`. `0x0C` is a value the
[state chain](battle-command-flow.md#the-state-chain)'s `beq` ladder has no arm
for, so the menu SM idles on it. Driving `cort_evolved_pre_battle` forward
shows flow `0x0A` at the intro edge, then flow `0x0C` with the timer at 90 and
the text-actor list empty. What carries the fight from there is
[the boss stage module's baton](battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton).

**Capture.** `scripts/pcsx-redux/autorun_battle_intro_banner.lua` breakpoints
`FUN_8003541C` and `FUN_800355F0` and walks the live text-actor list
(`gp[+0x148] = 0x8007B460`) every vsync. No catalogued save state sits at flow
`0x0A` or `0x0B`, so both pins are live runs:

| Run | Spawns | Hold | Teardown |
|---|---|---|---|
| `rim_elm_queen_bee_battle` (ambush, `ctx[+0x290] = 1`) | `Queen Bee` `(176, 48)` 55 wide and `Killer Bee * 3` `(78, 48)` 79 wide from `$ra = 0x801DA220`; `Ambushed!` `(16, 12)` 288 wide from `0x801DA31C` | 120 frames | `$ra = 0x801D0E84` |
| `karisto_sol_pre_encounter` into a random encounter (`ctx[+0x290] = 0`) | `Moldy Worm` `(86, 48)` 66 wide, `Acid Slime` `(171, 48)` 59 wide, both from `0x801DA220`; no id-`4` line | 90 frames | `$ra = 0x801D0EBC` |

Every spawn is node kind 0, style 3. After the second run's teardown the round
prompt builds `Begin` / `Run` on ids `3` and `4`.

**Port.** `engine-battle-hud::battle_intro_names` builds the labels (the
grouping and run suffix of `target_picker::enemy_menu_rows`, the layout of
`target_picker::layout_enemy_menu_rows`), measured with the host's
`legaia-font` and reading `+0x34` off the live actor position, with the
group's badge (`MonsterDef::plaque_badge`) in front of the name and in the
measured width (`battle_hud::INTRO_BADGE_LEAD`). The commit log carries the
target's badge as `CommitLogRow::target_badge`, the message bar its subject's
as `battle_hud::battle_message_bar_badge`.
`engine-core::world::battle::intro_names` owns the `ctx[+0x6D6]` timer, armed
beside the formation banner and drained by the frame step. `engine-ui`'s HUD
builder draws each label on the class-0 frame
(`battle_hud_chrome::class0_frame_draws_at`, fill included) at `(x, 48)`. Both
hosts pass the labels through `BattleHudFrame::intro_names`, and the builder
drops them once any command surface past the round prompt is open.

Two port differences: the engine does not hold the round prompt back for the
span, so the prompt opens with the labels still up; and the engine's monster
names carry no instance letter, so the port gives each member of a seated
duplicate group one (`A`, `B`, ...) before the composer runs.

The first difference stops at the round's hand-off. Retail's `0x0B` leaves
only on the pass its timer expires (`bgtz` at `0x801D0E58`), to `0x14` or -
when `ctx[+0x290]` reads `1` - straight to the execute arm `0xFE`, and sweeps
the text actors on that pass (`jal 0x800355F0` at `0x801D0E7C` /
`0x801D0EB4`), so no prompt or action ever runs under the names. The port holds
the first round start on the same span (`BattleState::battle_open_held`,
[the open's timeline](battle-command-flow.md#the-opens-timeline)).

<a id="the-battle-item-window-0x3c---packet-pinned"></a>
## The battle item window (`0x3C`)

What state `0x3C` puts on screen, read out of its own display list. The
`battle_item_window` / `battle_item_window_cursor1` captures
(`scripts/pcsx-redux/autorun_battle_item_window_capture.lua`, pad-walked from
`cort_evolved_battle_first_menu`) hold the window open one Down press apart:

| Piece | Pin |
|---|---|
| item-list window | system-UI window-skin tile grid (widget page `(896, 256)`, CLUT row 511 sub-palette 2), spanning x `166..=313`, y `28..=164` |
| description window | same skin, x `8..=167`, y `122..=164`; shows the highlighted item's info-window description in ink 7 on placement record `0x17`'s pen `(16, 132 - 2)`, a second line one `0xE` pitch down |
| hand cursor | 16x16 pointing-finger `POLY_FT4` (CLUT row 511 sub-palette 7), the [list kernel's](field-menu/submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) `FUN_8002B994(0, browsing, WX - 6, row_y)`: `x = 168` plus the bob table's `-2..2` (`167` on this capture), `y = 45 + 14*row` - row pitch 14; the quad's 15 texels put the body one pixel right of the call ([field-menu.md](field-menu.md#status-satellite-windows)) |
| rows | eight per page on the list kernel's node `(WX, WY, w, h) = (174, 36, 131, 120)` (read off the live node in the state; placement record `0x16`'s content box `(174, 38)`): name at `WX + 0xC` on the hand's own `row_y`, ink from `y = 47`; the bag count in the three-cell number field at `WX + 0x6C`; ink 7, ink 0 for a disabled row - its enable bit, not the hand |
| header | the kernel's `PAGE` tag and digits at `WY - 2`, as on a shop list (`battle_item_window_gaza2_retail`: tag at `(249, 34)`, digits at x `279`, `293`, `299`); the page triangles at `(WX + w + 4, WY + h/2 - 3)` = `(309, 93)` and `(WX - 0xC, ..)` = `(162, 93)` blink on the frame word |
| breadcrumbs | the HUD's [trail](#the-actor-name-plaque): `Begin` tab (record 1), the plaque behind it (record `0x1A`), the `Item` tab (record `0x0C`) |

**Row enable.** Which rows are selectable is the SCUS list builder's call
(`FUN_80030628`), and it branches on the menu context word `gp+0x85C`. The field
list (`0`) enables a field-usable row only when the relevance check
`FUN_8003043C` finds a member it would help (`0x800309A4`). The battle list
(`1`) enables a row on the descriptor's battle-usable bit alone
(`0x800309C8..0x800309E4`). A Healing Leaf with the whole party at full HP is
therefore pickable in a fight and greyed in the pause menu.

**Rows are bag slots.** The list is the builder's content id 3 in the battle
context: one row per occupied slot of the active window, never one per id.
Battle-usable rows keep slot order; the rest (equipment, battle-unusable items,
then the effect-flag-`0x8` group) follow, greyed. An id held in two slots is
two rows with their own counts. The commit names the row's slot
(`_DAT_8007BB88`, read at `0x801D187C`), stores its id in the actor's
`+0x1DF`, and the copy comes off through `FUN_80042310(id, 1)` - the first
window slot holding the id, not necessarily the row's.

Two stacks of one id meet only in one place: Vahn's and Noa's halves of the bag
once both are in the party. Retail closes that case at the join itself, which
[normalizes the bag](inventory.md#a-list-rows-payload-is-a-slot-and-the-bag-is-not-compacted-first),
so the pair's Caruban fight lists one Healing Leaf stack.

**Cursor.** The window is a kind-4 list, so the
[list kernel](field-menu/submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) drives
it: the hand rests on greyed rows too (a Confirm there buzzes), Up / Down wrap
inside the eight-row page, and Left / Right flip pages. Down on a page's last
row returns to that page's top; it never scrolls onto the next page.

**Description lines.** The disc description breaks its lines with the MES
`0x7C` token, and the string primitive `FUN_80036888` takes it as "x back to
the pen, y down `0xE`" (`0x80036924..0x80036934`). Nothing else wraps or clips:
every named item's description fits the box by the measurer's advance, with
one retail exception, item `0xAB`, whose line runs two pixels into the frame.

**Row names.** Every held id gets a row, unusable ones included, and its name
is the static [item-name table](../formats/item-table.md)'s, which names all
256 ids. The port's item catalog carries only the usable items, so the battle
builder (`World::build_battle_item_session`) installs the table's names on the
session (`InventoryUseSession::item_names`, through `World::item_display_name`)
ahead of the catalog's; a weapon or key item otherwise falls through to its raw
id. The field VM's dialog escapes `0xC2` / `0xC4` and the spoils window's drop
line resolve through the same lookup.

### Target confirm (`0x64`)

State `0x64` is packet-pinned the same way (`battle_item_target` /
`battle_item_target_cursor1`,
`scripts/pcsx-redux/autorun_battle_item_target_capture.lua`, one RIGHT press
apart). The item windows **close**, the third breadcrumb becomes the selected
item's name (`Begin | Vahn | Healing Leaf`), and the surface is a single
full-width **target strip** at the screen's foot:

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
[active-actor bar](#the-party-status-readout), and the sub-draw step the menu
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

The name tag over the strip is the [target-select plaque](#the-target-select-plaque-record-0x29),
record `0x29`, which the step opens for the pointed member: `Vahn` at plate
x `211` on `battle_item_target_gaza2_retail`.

Known divergences, disclosed in the module doc:

- the strip capture starts the HP maximum at `146` where the ring capture's
  three-digit maximum starts at `154`; the bar draws the ring's right-align to
  `178`, under which `146` is where a four-digit maximum starts;
- the target-camera re-frame is not drawn.

## The battle magic window (`0x46`)

The magic window is the item window's frame with spell content. A PCSX-Redux
film of `cort_evolved_battle_first_menu` walked one RIGHT press into the ring
(`scripts/pcsx-redux/autorun_film.lua`, pad `60:LEFT,150:RIGHT`) shows:

| Piece | Pin (screenshot-read) |
|---|---|
| list window | the item list's rect, x `166..=313`, y `28..=164`, `PAGE n/m` header |
| description window | the item description's rect, x `8..=167`, y `122..=164`; two lines, the spell's name then its scope (`Inferno` / `Attack all enemies.`), pitch 14 |
| hand cursor | the item window's seat and pitch |
| rows | eight per page; a leading element icon at the item rows' pen, the name 25 px right of it (32 px past the wider winged Ra-Seru icon) |
| `Lv` / `MP` tabs | two gold tab plates top right, x `188..=247` and `250..=313`, y `8..=28`: the highlighted spell's level and MP cost |
| breadcrumbs | `Begin` \| member \| the Ra-Seru arm's label - the HUD's trail (record `0x0E`), not the window's |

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
([field-menu.md](field-menu.md#magic-screen)): the plate at the row pen, the
name `20 + 5` or `28 + 5` px on (the screenshot read of `32` behind the
winged plate is one pixel short of the table width). Disc-gated oracle:
`battle_spell_plate_disc`. The target step's `All` plate is the target
plaque's (`engine-battle-hud::battle_target_select_plate`, the preset label
records `0x3D` / `0x3E` at `0x801D4404..0x801D443C`), and a target step the
plaque covers draws no port text line.

## Screen-element placement table `0x80076C10` and its copy helpers

A **24-byte-stride array based at `0x80076C10`** in `SCUS_942.54`, 103
initialised records, indexed directly by `FUN_801D8DE8`'s record argument. It
is one table that three subsystems name differently
([`memory-map/cells.md`](../reference/memory-map/cells.md#0x80076c10---one-table-three-names));
"pose-slot table" is not it - that name belongs to the actor's animation-pose
index in [`battle.md`](battle.md). Parser `legaia_ui_formats::screen_elements`.

<a id="what-each-halfword-is-read-off-the-draw-site"></a>
### Placement record layout

Each record is one element's **pair of seats** plus a shared content box.
`FUN_801D8DE8`'s walker unpacks it field by field into `FUN_8003541C`, with one
arm per seat: seat A from `0x801D92E8` (`mode & 1 == 0`), seat B from
`0x801D935C` (`mode & 1 == 1`).

| Offset | Type | Field | Read at |
|---|---|---|---|
| `+0x00` | u8 | element id, seat A | `lbu a0, 0(rec)` |
| `+0x01` | u8 | element id, seat B | `lbu a0, 1(rec)` |
| `+0x02` / `+0x04` | i16 | seat A `x` / `y` | seat A arm |
| `+0x06` | i16 | content width | `lh v0, 6(rec)` at `0x801D92FC` / `0x801D9370` |
| `+0x08` | i16 | box height | `lh v0, 8(rec)` at `0x801D9308` / `0x801D937C` |
| `+0x0A` / `+0x0C` | i16 | seat B `x` / `y` | seat B arm |
| `+0x0E` | u8 | frame style, seat A | `0x801D9288` |
| `+0x0F` | u8 | frame style, seat B - used when `mode & 3 == 1`, else `+0x0E` | `0x801D92A8` |
| `+0x10` | u8 | default **node kind** | `lbu s4, 0x10(rec)` at `0x801D8E8C`, once per call before the seat branch |
| `+0x11`..`+0x13` | - | zero in every record; no image reads them | - |
| `+0x14` | u32 | content **string** pointer | `lw a2, 0x14(rec)` at `0x801D9314` / `0x801D9388`; the guard at `0x801D92C4` nulls it when its first byte is `0` |

Both arms subtract 2 from the seat's y before passing it (`0x801D92F4` /
`0x801D9368`) - the `pen = (x, y - 2)` law. Each arm then arms the glide at the
seat it did **not** spawn from: `FUN_801DB7B0` takes the target as arguments,
`(+0x0A, +0x0C - 2)` on the A path (`0x801D9344`) and `(+0x02, +0x04 - 2)` on
the B path (`0x801D93B8`). The glide's own `+0x08` / `+0x0A` start fields are
read off the *spawned text actor*, not the placement record:
`0x801DB7F4..0x801DB818` dereferences `ctx[+0x1074 + slot*4]` first.

**`+0x14` is the string being drawn.** `FUN_80035F04` is the rendered-width
measurement every name banner runs on, and its callers store the return in
`+0x06`. The SCUS site at `0x8004AF44..0x8004AF88` shows the idiom in the
clear: it measures one string, writes `0xA0 - width/2` into both seats' x of
records 76 and 77, and writes the string pointer into both records' `+0x14`.
The label's glyphs stand with their top row at `150`. A summon module that
prints its own line at the label's place calls `FUN_8003541C` itself with
`y = 0x96` (PROT 0923, `0x801F7240..0x801F7270`), and its glyphs stand two
rows lower, top row `152` (`gimard_burning_attack`'s `Burning Attack`,
Gilium's `Space Cannon`); the port draws that line two rows under the label
(`BattleHudFrame::move_name_module_line`).

**Which seat is the parked one is per record.** Record 68, the actor-name
plaque, ships `(16, -24)` at A against `(16, 14)` at B, and record 8, a command
chip, ships `372` against `204`. Record 42 ships the mirror (`200` at A, `328`
at B) so it can slide the other way. The two seats are an element's from / to.

<a id="0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind"></a>
#### Frame style (`+0x0E` / `+0x0F`) and node kind (`+0x10`)

Both follow from the spawner's argument order.
`FUN_8003541C(key, kind, str, x, y, w, h, style)` stores `a1` as the node's kind
byte (`sb s6,0x1c` at `0x80035594`) and the eighth argument as the node's
`+0x1D` (`sb v0,0x1d` at `0x800355C0`). The walker passes the record's
`+0x0E` / `+0x0F` byte as that **eighth** argument (`sw a2,0x1c(sp)` at
`0x801D930C` / `0x801D9380`), while `a1` comes from `$s4`, loaded once from
`+0x10`.

The node's `+0x1D` selects the window **frame style**. The per-frame walker's
shared tail writes it into `gp+0x14C` (`0x800323E0`), and the frame emitter
`FUN_8002C69C` opens by comparing that cell against `0x31`, `0x33`, `0x34` and
`0x35`, each arm calling a different chrome builder
(`0x8002C6E4..0x8002C768`); every other value falls through to the plain frame
drawn from that [widget record](#record-layout). So a record whose style byte
is outside that set draws the ordinary framed box - the battle tutorial box's
`0x44 - waits` (`0x44` or `0x43`) wears the reading box's own chrome either
way.

The initialised table agrees:

- `+0x0E` / `+0x0F` spread over `1..0x44`. The `0x03` / `0x07` / `0x44` values
  quoted against the framed-window and roster-panel rows are frame styles.
- `+0x10` takes only two values across all 103 records, `0` (85 records) and
  `13` (18) - the two kinds the per-frame draw dispatcher `FUN_80031D00` has
  arms for at `0x80010DC0`. The disc sets `13` on the framed-window and
  roster-panel rows and `0` on the plate run.
- A taint scan for a materialised `0x80076C10` plus a runtime index, over
  `SCUS_942.54` and 83 mapped overlay images, finds accesses at `+0x00` /
  `+0x01` / `+0x02` / `+0x04` / `+0x06` / `+0x08` / `+0x0A` / `+0x0C` / `+0x0E` /
  `+0x0F` / `+0x10` / `+0x14` and none at `+0x11` / `+0x12` / `+0x13`.

Some jump-table arms of `FUN_801D8DE8` override the loaded kind before the seat
branch (`addiu s4, s2, -0x13` at `0x801D8FAC`; the literal `6` / `7` / `9` /
`0x1E` stores at `0x801D9504`..`0x801D95F8`), so `+0x10` is the record's
**default** kind.

Evidence grade: **Confirmed** for every field, for the movers below and for
their call sites - disassembled from PROT entry 0898 at base `0x801CE818` and
cross-read against the table's initialised bytes in `SCUS_942.54`.

### The three movers

Three overlay leaves copy records inside the table. All take
`(dst_index, src_index)`, address `0x80076C10 + index * 0x18` by the
`(i*2 + i) << 3` idiom, and return nothing.

| Function | Role | Fields written into `dst` |
|---|---|---|
| `FUN_801D5718` | **lands** an element: both seats become the source's seat B, so nothing is left to glide | `+0x02 <- src+0x0A`, `+0x04 <- src+0x0C`, `+0x06`, `+0x0A <- src+0x0A`, `+0x14` |
| `FUN_801D57E8` | **adopts** a source's whole geometry into a row that keeps its identity | `+0x02`, `+0x04`, `+0x06`, `+0x0A`, `+0x0C`, `+0x14` - a straight clone |
| `FUN_801D5778` | **launches** it: seat A becomes the source's seat B, seat B that point minus one display width | `+0x02 <- src+0x0A`, `+0x04 <- src+0x0C`, `+0x06`, `+0x0A <- src+0x0A - 0x140`, `+0x0C <- src+0x0C`, `+0x14` |

None of the three writes `+0x00`, `+0x08`, `+0x0E`, `+0x10` or `+0x12`, so a
destination keeps its own id, box height and frame; only geometry and content
move. The literal `0x140` is 320, the PSX display width, so a launched element
glides a screen to the left.

Call sites inside the battle animation dispatcher
[`FUN_801D388C`](../reference/functions.md):

- `FUN_801D57E8(0x29, 0x3D)` at `0x801D4414` and `FUN_801D57E8(0x29, 0x3E)` at
  `0x801D4434`, each immediately after `FUN_801D5854(0, 4)` / `(0, 5)`. Records
  61 and 62 are the two fixed target-scope labels - `+0x14` points at the
  `All` / `All Allies` strings and their widths are already filled in - so the
  pair swaps the plaque's content from a measured actor name to a preset label.
- `FUN_801D5778` in two identical loops (`0x801D50A0`, `0x801D50F8`) over `i` in
  `0..3*ctx[+0x1F]`, copying record `0x2B + i` into `0x35 + i` and arming each
  with `FUN_801D8DE8(0x35 + i, ...)` on the same pass. Each unit is three
  consecutive records; with a three-member party the loop writes `0x35..0x3D`,
  and `0x3D` is the straight copy's source.
- `FUN_801D5718(0x2B + 3n, 0x1A)` at `0x801D4458`, with `n = ctx[+0x1F]` - the
  landing counterpart at the end of the same run.

### The record-41/42 shift inside `FUN_801D5854`

The per-actor pose driver
[`FUN_801D5854`](battle-action-helpers.md#fun_801d5854---per-actor-pose-driver)
shifts between the adjacent records at `0x80076C10 + 0x3D8` and `+ 0x3F0` (41
and 42) on two of its arms (`0x801D5B08..0x801D5BAC` and
`0x801D5C58..0x801D5CE4`; the `0x29` target arm ends at `0x801D5CDC`). This
fixes the 24-byte stride independently of the movers, and it is how
[the target-select plaque](#the-target-select-plaque-record-0x29) is seated:

```text
rec42[+0x14] = rec41[+0x14]         ; the outgoing plaque's string,
rec42[+0x06] = rec41[+0x06]         ; its measured width
rec42[+0x02] = rec41[+0x0A]         ; and its rest x, as rec42's seat A
rec41[+0x14] = actor + 0x1BC        ; the incoming actor's display name
w = FUN_80035F04(actor + 0x1BC)     ; measured, not looked up
rec41[+0x06] = w
rec41[+0x0A] = (0xE8 + w/2 < 0x131) ? 0xE8 - w/2 : 0x130 - w
rec41[+0x02] = max(rec41[+0x0A] + 0x80, 0x148)
```

The content box is **centred on x = 232** while it fits and right-aligned at
`x + w = 304` when it does not. Seat A is parked at least 8 pixels past the
right edge of the 320-wide display, so the plaque slides in from the right.
The two arms differ only in whose name it is: one resolves the actor through
the 8-slot table at `0x801C9370` by `actor[+0x1DD]`, the other takes the actor
it was handed.

Record 42's seat B stays the disc's `x = 328` (the arm writes its seat A
alone, `sh a0,0x3f2(s1)` at `0x801D5B24`), so a mode-`0` open walks the
outgoing name off the right edge.

The initialised bytes agree that 41 and 42 are a current / previous pair: their
seats are mirror images (41 is `328` at A and `200` at B, 42 is `200` at A and
`328` at B) and their id pairs are each other's byte swap (`0x150F` /
`0x0F15`).

## Arts announcement banner (`FUN_801E2524` / `FUN_801E2650`)

The pair that draws **`NEW ARTS!!` / `HYPER ARTS!!` / `MIRACLE ARTS!!` /
`SUPER ARTS!!`**. Not a full-screen flash ramp: the texel rows the emitter
addresses are the banner words, and the clock is the banner's slide.

`FUN_801E2524` runs once per frame off the battle context and reads two bytes:

| Byte | Meaning |
|---|---|
| `ctx[+0x28B]` | banner stage: `0` idle, `1..=4` live, `5..=8` a cancel that clears the byte and draws nothing, `>= 9` inert without clearing |
| `ctx[+0x28C]` | slide clock, walked by `DAT_1F800393 << 3`, saturating at `0xF0` |

A live frame emits four layers through `FUN_801E2650`. All share `stage - 1` as
the position selector, but each has its own clock `offset`
(`0x30 / 0x20 / 0x10 / 0x00`) and brightness percent (`5 / 10 / 20 / 50`, only
the last opaque). The four are the same banner at four points of its own
travel - a ghost trail behind the sliding word, gated off at clock
`0xF0 / 0xE0 / 0xD0` as the banner lands.

`FUN_801E2650` emits **two** textured `POLY_FT4`s per layer, both at texpage
`0x27` = `(448, 0)` under CBA `0x7703` - the value-readout sheet's page and
sub-palette. The second quad's texel rect is fixed (the sheet's single shared
`ARTS!!`); the first is position-selected. Sheet layout:
[`formats/effect.md`](../formats/effect.md#the-battle-value-readouts-glyph-sheet-lives-here-too).

Geometry, per layer:

- travel `t = min(ctx[+0x28C] - offset + 0x30, 0xF0) * 2`;
- quad 1 spans screen X `t - bias` to `seam`, quad 2 spans `seam` to `far - t`,
  so the halves march toward the seam as the clock runs;
- both share the vertical band `0x90 - h` to `0xB2 + h`,
  `h = (0x1E0 - t) * 7 / 20`.

| Position (`stage - 1`) | `bias` | `seam` | `far` | Quad-1 word |
|---|---|---|---|---|
| `0` | `0x198` | `0x90` | `0x2D8` | `NEW` |
| `1` | `0x1AC` | `0xA4` | `0x2EC` | `HYPER` |
| `2` | `0x1B4` | `0xAC` | `0x2F4` | `MIRACLE` |
| `3` | `0x1AC` | `0xA4` | `0x2EC` | `SUPER` |

The switch has **no default arm**, so a position `>= 4` reaches the CLUT /
tpage writes and `AddPrim` with whatever X the recycled packet held.

<a id="the-raiser-and-why-its-three-writes-are-not-alternatives"></a>
### The raiser

`ctx[+0x28B]` has five writers disc-wide (byte scan of `SCUS_942.54` and every
overlay image for `sb ..,0x28b(..)`). Four are in the SCUS-resident anim commit
`FUN_8004AD80` (see `ghidra/scripts/funcs/8004ad80.txt`). The fifth is the
tick's own clear - `sb zero,0x28b(v0)` at `0x801E263C` in `FUN_801E2524`
(PROT 0898), the `5..=8` cancel arm - the only write in the battle overlay and
the only one that stores zero.

The commit reaches the banner block only for a **party** actor
(`actor[+0x5A] < 3`, `0x8004B6F4`) whose staged id `actor[+0x1DA]` is the
SpecialStarter `0x1A` (`0x8004B6E8` bounds out anything below `0x10`,
`0x8004B720` selects the id) - the same arm that freezes every actor's `+0x21D`
animation rate. Inside it three writes run **in sequence and the later one
wins**; they are not an `if / else if / else`:

| Site | Condition | Banner |
|---|---|---|
| `0x8004B774` | the per-seat flag `ctx[+0x28D + slot]`, raised by the queue builder `FUN_801EED1C` at `0x801EF5A8` | `3` `MIRACLE` |
| `0x8004B80C` | the queue-builder side-array word `0x801F6990 + (ctx[+0x15] - 1) * 4` is non-zero | that word's low byte |
| `0x8004B87C` | the byte is *still* `0` | `2` `HYPER` |

Whichever wins, `0x8004BB44` clears the slide clock `+0x28C`, so a raise
restarts the slide rather than resuming it.

The middle row closes the banner space: the side array's two marks are the two
remaining stages. The build loop's `1` is `NEW` (`0x801EF788`) and the Super
tail-replace's `4` is `SUPER` (`0x801EFBA8`). Each mark *is* its banner's stage
byte, which the draw turns into the position index as `stage - 1`.

The fourth site is the commit **prologue** (`0x8004ADBC..0x8004ADE8`), ahead of
every other write in the routine: a commit that lands on the actor the context
is already running (`actor[+0x5A] == ctx[+0x13]`) while a banner is live writes
`banner + 4` and clears the clock, asking the next frame to retire the banner
through the `5..=8` band.

**Fanfare.** The raises queue the per-character Arts fanfare through
`jal 0x8004FCC8`, not all on one cue:

| Raise | Cue |
|---|---|
| `MIRACLE` (`0x8004B7D0`) and side-array (`0x8004B840..0x8004B868`) | fixed `0x101` / `0x111` / `0x121`, selected through `0x8007BD10 + ctx[+0x13]`; a commit that hits both fires two |
| `HYPER` default (`0x8004B87C`) | reads the art byte `actor[+0x1DF + ctx[+0x15]]` (`0x8004B8E0`), matches it against `0x1C` / `0x1D` / `0x1E` and picks a cue with a coin flip (`FUN_80056798`, `0x8004B91C`); any other art byte fires none |
| prologue retire | none |

The cue bank is documented in `legaia_art::hyper_fanfare`.

**Port.** `engine-battle-vm::battle_action::flash_ramp` (`step_flash_ramp` +
`flash_quads`), with the raiser and the cancel as `banner_on_starter_commit` /
`banner_cancel_on_commit`, called from the engine's own commit
(`World::commit_staged_battle_anim_at_boundary`, beside the slow-motion arms -
see [Arts presentation](battle-actor-rendering.md#arts-presentation-slow-motion-and-after-image-ghosts)).
`World::tick_arts_banner` steps the clock once per battle frame, by that frame's
step, as the draw tick does (`jal 0x801E2524` at `0x80048140` in `FUN_800480D8`,
gated to the first body drawn), and `World::battle_arts_banner_quads` is the read
both hosts draw through (`legaia_engine_ui::battle_numerals::arts_banner_prims`).
Walked by the frame step on every vsync instead, the slide ran three times retail's
speed on a step-`3` frame: the arts films' banner pixels landed in a dozen vsyncs
where retail's take forty, and the Hyper Art films rise on the fix (Tornado Flame
`.809` to `.838`, Thunder Punch `.849` to `.883`, Frost Breath `.880` to `.913`).
Grade `disassembly` (the call site) and `capture` (the films).

The emitter draws every layer before it walks the clock (`0x801E2560..0x801E25FC`, then
`0x801E2600..0x801E2630`), and the draw tick runs behind every node tick of its pass
(`jal 0x801E2524` at `0x80048140`, after the cast tick at `0x80048130`). The pass whose
node tick raised the banner, through the SpecialStarter commit that clears the clock,
therefore draws it at `0` and walks it by that pass's own step. Thunder Punch's
`--retail-parts` recording raises on a step-`3` pass at vsync `6` and reads `24`, `56`, `88`
on the passes after, `32` a step-`4` pass.

On retail's cadence the port steps the clock in the pass's draw, behind the cast tick
(`World::tick_battle_anim_pass`), and draws the clock that draw read before its walk
(`BattleState::arts_banner_drawn_level`). Stepped ahead of the node ticks, the raise
pass walked nothing and the draw read the clock past the next walk: `32`, `64`, `96`
where retail drew `24`, `56`, `88`, a raise step's `8` units (`16` pixels of travel) ahead
for the whole slide. Drawing the pre-walk clock alone, without the raise pass's walk,
put the draw a whole walk behind and scored worse still. The Hyper and Super Arts films
rise by `.013` to `.022` (Thunder Punch `.952` to `.974`, Frost Breath `.958` to `.977`,
Dragon Fangs `.899` to `.915`). Grade `disassembly` (the call order) and `capture` (the
clock words and the films).

<a id="battle-hud-model"></a>
## Engine port: the battle HUD model

[`engine-battle-hud`](../../crates/engine-battle-hud/src/lib.rs) is the
renderer-agnostic UI state for the in-battle screen: per-slot HP / MP / AP and
status state plus a queue of damage popups and battle-event log lines.
`engine-ui::battle_hud::battle_hud_draws_for` turns one `BattleHudFrame` into
draw lists. The native window folds the live actor table into the model each
tick in `engine-shell`'s `window/battle.rs::sync_battle_hud_rows`; the browser
play page runs the same fold in `web-play`'s `play_battle.rs`.

The HUD is fed by `World` events:

- `BattleEvent::ApplyArtStrike` → `push_damage` / `push_heal` (per-strike popup
  with a fade timer). In retail a restore throws no numeral: an item heal, MP
  restore or revive, the HP After / MP After ticks, the Lost Grail's Final
  Heal, the companion's heal and the healing modules (PROT 0905, 0911, 0919)
  push nothing, as retail's applier `FUN_800402F4` and those modules push
  nothing onto the ring, and the HP figure rolls up on the readout word alone
  ([battle round loop](battle-round-loop.md)). The port throws the
  `push_heal` numeral for every one of them under the **heal numerals**
  enhancement (`WorldToggles::heal_numerals`, off by default and turned on
  by `--heal-numerals`; always off under `pin_retail`, `--retail` and the page's No enhancements), through the
  one gate `World::push_heal_numeral`, which the spell-catalog fold
  (`World::fold_spell_outcome`) takes too. The figure is the damage sheet's
  own digits under a green modulation word
  (`engine-ui::battle_numerals::HEAL_READOUT_COLOUR`; the font fallback's
  `HEAL_READOUT_FALLBACK_COLOR`), so it does not read as a hit: the layout
  flags a run as a heal only while the enhancement is on
  (`engine-screens::battle_value_readout::ValueRun`), so with it off every
  numeral keeps the sheet's colours. The fatal-decision full heal is
  retail's own push (`FUN_801F44A0` at `0x801F8084`) and throws its numeral
  either way.
- the round-open Venom / Toxic tick → its damage numeral over the poisoned
  body, as retail's ticker pushes it.
- `StatusEvent::TickDamage` / `Cleared` → `sync_status` (replaces the slot's
  status set from the `StatusEffectTracker`).
- the round boundary → `sync_slot` (refreshes HP / MP / AP per round).

Damage popups carry a 60-frame default lifetime and an `alpha()` helper for
fade-out. The log column rings the most recent N entries (default 6).

Slot indices are **absolute actor-table indices** - party ordinals below
`party_count`, monsters above - and stay absolute through the draw list. The
builder derives monster-row Y and popup anchors from the slice position, so a
host must not hand it a compacted "active slots only" list. Inactive slots are
passed through as empty-name rows, which the builder skips while still
consuming their Y.

MP has no ceiling on the battle actor: `World::tables.character_max_mp`, keyed
by battle ordinal, is the only source, so monster rows carry `mp_max = 0` and
the builder draws them no MP field.

The model also carries one line retail does not have. Retail's field-to-battle
edge draws no banner, so the port's "ENCOUNTER!" head line
(`encounter_banner_label`) is off by default: `encounter_banner_enabled`
answers through the same `LEGAIA_DIAG_HUD` switch as the diagnostic HUD rows,
which keeps both hosts on one answer.

### The drawn surface

`battle_hud_draws_for` returns two lists (`BattleHudDraws`): `text` samples the
dialog-font atlas (glyphs plus the solid-texel rects) and `sprites` samples the
resident system-UI atlas. Both hosts composite `sprites` under `text` in the
slot they already use for dialog and menu chrome.

**Seats.** Seats, sub-palettes and the 3-slice plate law are pinned in
`engine-ui::battle_chrome`. Name-pen anchors read the kernels directly
(`engine-vm`'s `battle_party_panel::panel_anchors`, falling back to
`battle_chrome::panel_seats` plus the pinned text inset for the seats retail
writes no anchor for); the panel backgrounds carry a local seat mirror, and
`engine-shell`'s HUD tests hold the drawn output to the packet-pinned seats.
`battle_hud::battle_active_actor` picks the plaque's actor.

**The surface samples the disc's own cells.** The 102x48 marbled panel plate,
the blue plate 3-slice, the 8x16 `/` separator and the 8x12 numerals are baked
into the shared sprite atlas and drawn 1:1 - the first three off the system-UI
sheet (sub-palettes 0 / 4 / 5), the numerals off the menu-glyph atlas once per
ink-staging id, through sub-palettes 6..15 (`save_menu_atlas::atlas_rect_hud_digits_ink`;
13 is the normal tier). Source rects live in
[`title_pak`](../../crates/ui-formats/src/title_pak.rs) as
`OVERLAY_SYSTEM_UI_BATTLE_*`; atlas seats in
[`save_menu_atlas`](../../crates/engine-menus/src/save_menu_atlas.rs) as
`ATLAS_RECT_BATTLE_*`, all at their natural sheet coordinates except the
numeral strip, whose own row the filigree tile holds.

**Fallback without an atlas.** Plates degrade to a solid interior with a 1-px
rim, the labels and the `/` to tinted text, and the numerals to font glyphs
centred on the same 8-px cells - the fallback changes letterforms, never
layout. Filled rects need no dedicated pipeline: `font_solid_src` locates a
solid-white texel in the dialog-font atlas and every rect is a `TextDraw`
stretching that 1x1 source under a colour tint.

**Parked means not drawn.** The port emits no panel draws while retail parks
the cluster. The engine stage is 240 lines against retail's 228-line display
window, so retail's park row would still be visible.

**Colour laws.** Both are fed the **displayed** (ramping) HP -
`BattleActor::hp_display`, retail actor `+0x172`, walked by the quarter-step
ramp `FUN_80047430` so damage drains over frames:

- **Numerals** take the whole-gauge law below: `FUN_80046A20` stores the tier
  into the digit widgets `0x801C8FA0` names (`0x80046C10..0x80046CB0`), so a
  status (`+0x16E != 0`) turns both a member's HP and MP to tier `3`, CLUT
  `(144, 510)`, at any fill (`battle_teien_berserker_strike`'s Rotted Noa). The death arm reads the displayed HP too,
  not the live: a member a hit downs keeps its per-bar tiers while the readout
  drains. A retail RAM image of Neo Star Slash's arm 6 holds Noa at live HP `0`,
  displayed `1`, `+0x16E = 0`, and the frame draws her HP in the low tier and her
  full MP in the normal ink; both take the dead tier with the readout's last step.
  The readout pair `FUN_800349EC` / `FUN_80035EA8` (`hp_bar_color_index` /
  `mp_bar_color_index`) has no battle caller; it tints the menus and the field
  party HUD, where a status folds into the caution tier instead.
- **A hidden readout keeps its spawn ink.** The widgets the re-ink reaches are
  the four number records the readout spawner `FUN_801D8DE8` stores into a
  row of `0x801C8FA0`: row `seat + 1` for a panel (`0x801D95BC..0x801D9660`),
  row `0` for the bar (`0x801D9854..0x801D98CC`, which follows the seat in
  `gp+0xA49`). Terra's readout (character id `4`)
  registers its kind-`5` `?` records in ink `7` and stores no cell pointer
  (`0x801D9664..0x801D9714`, `0x801D98D0..0x801D9974`), so her `?` cells stay
  in the normal ink whatever her gauge reads. Port:
  `battle_chrome::readout_records_inked`, which both hosts ink the figures from
  every frame.
- **A restore counts up from the figure it found.** The applier's seed is an
  assignment of `-delta` to `+0x10` with `+0x172` untouched, and `+0x172` is
  seeded at battle load, so the ramp climbs from the pre-restore figure: a
  retail capture of a Healing Leaf on Gala at `300` reads `350`, `388`,
  `416`, `437`, `453`, `465`, `474`, `481` .. `500`. The port's readout is an
  `Option` armed by the first hit, so `BattleActor::assign_hp_bar` arms an
  unarmed one at live HP less the restore before seeding it.
- **The tier is the frame's opening value's.** The frame driver stores it before the
  actor walk's ramp step moves `+0x172`, so a heal's digits count up a frame in the old
  tier: the `0x83` film's retail frame shows `138 / 221` in the caution tier, the first
  step up from `110` (`BattleHud::latch_gauge_tiers`).
- **The `/` separator takes no tier.** Retail draws it off the system-UI
  sheet through its fixed sub-palette 5 (CLUT `(80, 511)`, colour word
  `0x808080`) whatever the numerals either side read; the numerals' tier is
  a CLUT switch to `(16 * (tier + 6), 510)`. Pinned off the display lists of
  unpatched retail states with tinted readouts, on every tier: the dead
  tier's `(128, 510)` and the danger tier's `(240, 510)` beside each other in
  `cort_mystic_circle_mid_cast`, the caution tier's `(192, 510)` in the
  `super_queue_replace_*` captures, `(144, 510)` in `zora_glare_petrify_post`,
  and danger digits on the `arts_bar_*` captures. Every separator `SPRT` in
  them reads `(80, 511)` at `0x808080`.
- **Bar fills** take the whole-gauge law (`engine-battle-vm::battle_gauge::gauge_colors`,
  port of `FUN_80046A20`): death greys the whole track, an active status forces
  both fills to the override colour, otherwise each bar bands independently on
  its floored half / quarter thresholds. Only the diagnostic rows draw bars.

`gauge_fill_color` maps a tier index to RGB. Retail resolves a tier by
selecting a whole font CLUT - palette byte `tier + 6`, at VRAM
`(16 * (tier + 6), 510)` - and the port's colours are that CLUT's entry 15,
read out of a retail battle frame's VRAM.

**Diagnostic surface** (`LEGAIA_DIAG_HUD` set to anything but `0` / empty).
Engine additions retail does not draw: monster rows with HP numerals and thin
gauge bars, the K.O. tag, the per-slot LV / AP tail, and the "ENCOUNTER!"
transition banner. Off by default on both hosts; the toggle is read from the
environment, and on wasm the variable never exists.
