# Port renderer: UI layout presets

Part of [the port's wgpu renderer](../renderer-port.md): the data-driven presets that place the HUD, windows and menus in a widescreen picture.

The game lays its interface out on a 4:3 stage, `320` by `240` pixels. In a wider picture there is room beside that stage, and a *layout preset* decides whether the interface uses it:

| Preset | Placement | Size |
|---|---|---|
| **Original** | Retail's layout in the middle 4:3 column | the stage's scale |
| **Wide** | Anchored to the frame's edges | the stage's scale |
| **Wide Large** (default) | Anchored to the frame's edges | an eighth larger, where it fits |

The setting is `OptionsState::ui_layout`: `--ui-layout`, and the *UI layout* row on the launcher, the `F12` panel and the play page.

The layer is `legaia_engine_ui::ui_layout`. It moves finished draw lists and changes no builder, so every retail position stays where it was traced, and Original is the builders' output untouched. This page covers what the presets do and how to write one. How windows, slides and glides are followed is on [the internals page](ui-layout-internals.md).

## How a placement is made

1. **Elements.** The texts and sprites of one screen are joined into elements, so a window's border and its text move as one.
2. **Rules.** Each element is claimed by the first rule whose stage region holds the element's centre. A rule can also ask for a minimum size.
3. **Place.** The rule moves and scales the element.
4. **Safe margin.** Anything the rule pushed outside the frame is nudged back in.

A preset is a `LayoutSpec`. For each group of surfaces (`UiGroup`) it holds an ordered list of `LayoutRule`s. A rule places its elements by:

- an anchor: the stage's left, centre or right edge, and its top, middle or bottom row;
- a pull toward the frame's edge, as a fraction of the extra width;
- an offset;
- a scale about the anchor.

Anchors belong to the stage and not to the rule's region, so elements whose rules share an anchor keep their relative placement exactly.

## Placement by screen

### Battle

| Rule | Elements | Placed |
|---|---|---|
| `top-left` | Breadcrumb trail, the acting member's plaque | top left |
| `top-right` | Target plaque | top right |
| `panel-left`, `panel-right` | Outer roster panels | the frame's sides, growing from the middle row, level with the middle panel |
| `centre` | Middle panel, active-member bar and its AP plate, command ring and round prompt, item and magic windows, intro names | scaled about the stage centre as one composition |
| `banner` | Message banner across the top row (a Seru absorbed, a magic level up: `0x59`, `0x65`) | whole, about the stage's top centre |
| `prompt` | A sparring tutorial prompt on the top row | the frame's top left margin |
| `spell-window` | Magic window with its `Lv` / `MP` tabs | larger where the rows above the stage have room for the tabs, else at the stage's scale, as on a 720-line frame (`LayoutRule::fit`) |
| `prompted-items` | Item window while a sparring prompt is up | as `spell-window` |
| `arts-list` | Arts list | the stage's scale at every size, because it fills the rows between the trail and the command bar |

The item window's description box sits on the panels. Its gradient is made of 1-pixel rows in 32-pixel tiles, which only one shared anchor keeps together, so the middle of the screen is a single composition.

### Field and messages

- **Party readout.** Its plates spread like the roster panels.
- **Message windows** (dialogue, choices, notices, the post-battle report) stay centred. They grow from the nearer edge: down from the top in the top half, up from the bottom in the bottom half. A box and its choice window therefore keep their spacing. They then snap to a 6-pixel margin from that edge, which clears the middle of the picture.

Message windows keep retail's width under every preset. No retail text surface wraps, so
every line break in a dialogue is authored (a `0x7C` or a new `0x1F` line,
[dialog-font](../../formats/dialog-font.md#line-width-and-wrapping)), and the pager
reveals and pages by those rows. A wider box would show the same rows beside empty
space. To use the width, the layer would have to break the text again: rejoin rows
across `0x7C` while keeping the name and item substitutions, the ink codes and the
typewriter's per-row cap. It does not do that.

### Pause menu and shops

- The two columns (command list, tabs and small panels on the left; lists, party column and status page on the right) part toward the frame's edges by `0.45` of the extra width.
- A window that spans most of the stage keeps the centre: a frame at least 250 stage pixels wide, such as the Equip page's main window and the options list. The Status page's main window (234 wide) belongs to the right column.
- Under Wide Large the columns are an eighth larger and part fully to the edges, so that they clear each other.
- The arts chain editor, one large window, keeps the centre and takes the menu's scale where it fits.
- The Items and Magic lists can show [two columns](#wider-list-windows).

### Save and Load

The save select's slot pills, hand, block grid and slot panel point at each other across the stage, so the screen is its own group (`save`) and is not parted. Wide leaves it alone. Wide Large scales it whole about the stage centre where it fits. The title's Continue screen is the same composition under the same rule, and the title art behind it keeps the stage.

### Surfaces that are left alone

- **World-anchored overlays**: the damage numerals, the passive badges over the player, the value readout's font fallback.
- **The overworld map display's place labels and compass letters.** They share the field message layer with the message windows, so the hosts leave that layer as drawn while the display is up (`field_messages::layout_leaves`). Each label is a box on its place's projected point, and each letter stands on a plate drawn by the screen-primitive pass.
- **Title cards.** A title card is the dialogue pager's box at a position and in a frame
  style its script names (op `0x4F`, `DialogBoxRegister::is_caption`). It is text
  composed on the picture: placed as a message window, the opening's card moved from
  mid-screen to the frame's top edge.
- **The title screen, the minigames and the `F12` panel.**

## Sizes and margins

**When a group keeps the smaller size.** A group marked `fit_height` takes the larger scale only where the surface is tall enough for the whole screen inside the safe margin. Otherwise it drops the scale whole and takes its unscaled pull. The test counts a full page's height (`MENU_SCREEN_ROWS`) whatever is open, so the shorter root list never stands larger than the pages it opens. At 1080 lines every menu screen is an eighth larger, and at 720 and 1440 none is. The battle HUD, the menu, the shops and the save screen are also marked `fit_width`: they drop the scale on a picture too narrow for the whole stage at that size, such as an upright window or phone, where the scaled columns would overlap.

**Scale steps.** A rule's scale becomes a number of surface pixels per stage pixel (`step_scale`). It is a whole number where one lies within 4 % of the scale asked for, so that glyphs stay crisp: an eighth larger is exactly 7 at stage scale 6 and 9 at 8. Otherwise it is the nearest half: 4.5 at stage scale 4 (the 1080-line class) and 3.5 at 3 (the 720-line one). A tie goes back to the stage's scale, so stage scale 2 keeps 2. Wide Large is an eighth larger because a quarter ran the larger windows into each other and, on a 720-line screen, against the frame's edge.

**Safe margin.** Each rule's elements are kept `SAFE_MARGIN` (4 stage pixels) in from every edge of the frame, where an overscanning television or a rounded phone corner cannot cut them.

**The frame.** The frame is the 3D view's current width. On the window that includes the pillarbox ease; the page takes the 4:3 column while its bars hold. On a frame less than 16 stage pixels wider than 4:3, every preset is the original.

## Wider list windows

Where the frame has room, the Items and Magic list windows (ids 15 and 18) grow a second column. `MenuRects::with_list_columns` widens the descriptor rect by one list content width (`LIST_COLUMN_STRIDE`, 132) for each column. Each column draws one of the list kernel's 12-row pages, so a page shows 24 rows (`items_screen_model_paged`, `magic_screen_model_paged`).

Navigation is the kernel's own. Up and Down wrap within a column, which is a kernel page, and Left and Right step a column.

A host asks `MenuRects::fitting_list_columns` how many columns fit. Both screens, laid out by the menu's rules with the list grown (`ui_layout::windows_fit`), must stay inside the safe margin with no two windows overlapping. That gives a second column at 21:9. A 16:9 or 16:10 frame has no room for one beside the left column, and Original never widens.

## Layout files

A `LayoutFile` (`ui_layout.toml`) lets a modder replace the rules. Under `[wide]` and `[wide_large]`, each group it names replaces that group's shipped rules, and a group it leaves out keeps them. The groups are `battle`, `field_hud`, `dialogue`, `menu`, `shop` and `save`. Each has `join`, `fit_height`, `fit_width` and its `[[...rules]]`. Original has no entry.

```toml
# The battle HUD down the left edge, a quarter larger, in Wide Large.
[wide_large.battle]
join = "overlap"
[[wide_large.battle.rules]]
name = "everything-left"
h = "left"
v = "middle"
scale = 1.25
```

An unknown preset or group is refused (`LayoutFile` and `SpecPatch` deny unknown fields). An unknown key inside a group or a rule is ignored, and `LayoutFile::ignored_keys` names it as a warning in the load log and the pack validator (`ui_layout_keys`).

`--ui-layout-file FILE` and the page's `set_ui_layout_file` install a file for the
session. An active expansion pack's `assets/ui_layout.toml` is laid over it
(`sync_pack_layout`, keyed by the pack, so a reload swaps it). The file is in the pack's
`assets/` like any other, so the pack format is unchanged.

## The pickers

`preset_thumbnail` draws a schematic of each preset: a dialogue window over the three roster panels on a 16:9 frame. It runs the preset's own rules on stand-in quads, so the picture always agrees with the layout. The launcher's help box, the `F12` panel's help band and the play page's row (`LegaiaRuntime::ui_layout_previews_json`) draw it.

## When the preset is Original

- `pin_retail` pins Original. The preset is pinned together with widescreen.
- A scripted run draws Original unless `--ui-layout` names a preset.
- An automated browser holds the page at Original unless its URL names `?ui-layout=` (`set_ui_layout_session`, not persisted).
- The retail comparison corpus runs PSX mode at 4:3, where every preset is the original.

## Tests

| Test | Checks |
|---|---|
| `tests/ui_layout_fit.rs` in `engine-ui` | The battle HUD, the field readout, the dialogue box, every pause screen and the gold shop at 16:9, 21:9 and 16:10 from 720 to 2160 lines: every window inside the margin, and no two windows overlapping that stand apart in the retail layout |
| `tests/side_slides.rs` in `engine-ui` | Every slide past the stage's sides pass by pass, from 16:10 to 32:9, under both presets and a layout file |
| `battle_side_slides_disc` in `engine-session` | A whole command round: no piece off the stage stands in the picture on any frame |
| `crates/engine-shell/tests/window_integrity_disc.rs` | The placement check below, on played screens |

`ui_layout::audit` compares a frame's draws before and after the layout, index for index, and names no window. Quads drawn edge to edge must still share the edge. The glyphs of a line must keep their spacing. A glyph must stand on the plate it stood on. Windows that stood apart must not overlap, and what was on the stage must be in the picture.

`window_integrity_disc.rs` runs it over the sparring tutorial with every refused choice, full battles with sealed arms and no MP, the pause menu, the shops, the minigames and the field's windows on random presses. Every new screen is checked under both presets at thirteen surface sizes from 21:9 to upright, and every sliding frame at one of them. The test also looks for seams, a gap under a stage pixel between pieces drawn edge to edge.
