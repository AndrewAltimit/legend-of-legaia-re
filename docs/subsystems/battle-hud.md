# Battle HUD and screen chrome

The battle HUD is everything the battle screen draws around the fight: the actor-name plaque, the party status readout, the command chips, message and intro banners, status and element badges, the item window and the Arts announcement banner.

Retail does not draw it per frame from game state. It keeps a list of retained text actors, rebuilds that list from **disc data** at every state transition, and frames each actor with sprites looked up in two static `SCUS_942.54` tables. Those two tables, the screen-element placement table and the widget-class table, give every position, plate and palette below. A **record** on these pages is one entry of the placement table, and a **glide** is the sixteen-vsync slide that moves a record between its two positions, seat A and seat B.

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
rows. The plaque and the message banner share one seat, the lower list key on top where they cross, and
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
  style, node kind and string ([layout](battle-hud/placement-arts-banner.md#placement-record-layout)).
- The **frame style** byte is an index into the **widget-class table**, which
  supplies the sprites, palette and seat bias ([layout](battle-hud/widget-table.md#record-layout)).
- The **sub-draw script** decides which records are up in which phase
  ([per-phase rule](battle-hud/round-glides.md)).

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

- [Battle HUD: the screen chrome](battle-hud/chrome.md) - the sheet and its palettes, the plates, the name plaque, the party readout, the status element, the command chips and the target plaques.
- [Battle HUD: the per-phase rule and the round's glides](battle-hud/round-glides.md) - what the sub-draw script builds each phase, and the glides that open and close a round.
- [Battle HUD: every step's glide and the round boundary](battle-hud/step-glides.md) - each stepper step's glide, the flow byte, the film against retail and the closing glides.
- [Battle HUD: action-phase records](battle-hud/action-phase.md) - the action-phase openers, the action-phase records and the HP / MP seed.

## The widget-class table

- [Battle HUD: the widget-class table](battle-hud/widget-table.md) - the record layout, packed CLUT addresses, chains, classes and the badge sheet.

## Message and intro banners

- [Battle HUD: message and intro banners](battle-hud/banners.md) - the full-width message banner, the bottom message bar and the intro enemy-name banner.

## The battle item window (`0x3C`)

- [Battle HUD: the item and magic windows](battle-hud/item-magic-windows.md#the-battle-item-window-0x3c) - the battle item window, its target confirm and the battle magic window.

## The battle magic window (`0x46`)

See [Battle HUD: the item and magic windows](battle-hud/item-magic-windows.md#the-battle-magic-window-0x46).

## Screen-element placement table `0x80076C10` and its copy helpers

- [Battle HUD: the placement table and the Arts banner](battle-hud/placement-arts-banner.md#screen-element-placement-table-0x80076c10-and-its-copy-helpers) - the screen-element placement table, its movers and the Arts announcement banner.

## Arts announcement banner (`FUN_801E2524` / `FUN_801E2650`)

See [Battle HUD: the placement table and the Arts banner](battle-hud/placement-arts-banner.md#arts-announcement-banner-fun_801e2524--fun_801e2650).

## Engine port: the battle HUD model

- [Battle HUD: the engine port](battle-hud/port.md) - the port's battle HUD model and the surface it draws.

