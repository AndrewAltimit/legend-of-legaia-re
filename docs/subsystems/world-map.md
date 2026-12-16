# World Map Subsystem

The world map is the overworld you walk between towns and dungeons: three
kingdom scenes (`map01` Drake, `map02` Sebucus, `map03` Karisto). In retail it
is **not a separate engine mode**. A kingdom map is an ordinary field scene
(game mode `0x03`) that runs the field overlay (PROT 0897) with a few inputs
changed: a smaller, slower player, a heightfield ground with per-cell textures,
a sky band, region-keyed random encounters, and town entrances carried by
walk-on triggers. What *is* world-map-specific is small: the top-down map
display with its place labels (PROT 0981), a debug top-view toggle with a
developer menu, and the PROT 0901 draw kernels.

This page covers the retail routines (addresses, tables, formulas) and how the
Rust port implements each. The static-site WebGL viewer of the same data is a
separate page, [`world-overview-viewer.md`](world-overview-viewer.md). The
function directory for this subsystem is
[`reference/functions/world-map.md`](../reference/functions/world-map.md).

Terms used throughout: **PROT** = an entry of the disc's `PROT.DAT` archive;
**overlay** = a code image loaded from PROT into RAM at `0x801C0000+`;
**MAN** = a scene's script / placement file (partitions `P0` object binds,
`P1` actor placements, `P2` event records); **`.MAP`** = a scene's
`0x12000`-byte grid file ([`field-map.md`](../formats/field-map.md));
**GTE** = the PSX geometry coprocessor; **CLUT** = a 16-colour palette row in
VRAM; **OT** = the GPU ordering table.

## At a glance

| Piece | Retail | Port |
|---|---|---|
| Walk frame | Field chain `FUN_801D1344` -> `FUN_801D01B0`, collision `FUN_801CFE4C` | `World::tick_world_map`, `step_world_map_locomotion`, `advance_with_collision` |
| Walk camera | Field zone camera (`FUN_801DAB90` / `FUN_801DB510`) | `camera::zone_camera_scene`, `FieldCameraFrame::WorldMapWalk` |
| Random encounters | Region roll `FUN_801D9E1C` | `World::live_world_map_tick`, `set_world_map_regions` |
| Entity / encounter SM | `FUN_801DA51C` | `legaia_engine_field::world_map_entity::step` |
| Town / dungeon entrances | `.MAP` walk-on trigger -> MAN `P2` record -> field-VM `0x3F` | `OverworldPortal` entities, `overworld_portal_sites` |
| Ground | `FUN_801F89B8` (PROT 0901), heights via `FUN_80019278` | `Scene::walk_heightfield`, `build_ground_heightfield` |
| Decorations / landmarks | `FUN_801F69D8` cell sweep; `FUN_8003A55C` placed actors | `parse_walk_decorations`, `walk_object_placements` |
| Sky band | `FUN_801F73E4` | `world_map_sky`, `screen_prim::sky_band_prims` |
| Water shimmer | Kingdom-bundle slot-5 CLUT-walk table, `FUN_8001ADA4` case `0xB` | `clut_walk_anim::ClutWalkAnim` |
| Horizon plane | `FUN_801D7EA0` | `world_map_horizon::emit_horizon` |
| Map display (L1) | Fade ramp `FUN_800196A4`, modes 12 / 13, PROT 0981 (`FUN_801CE850`) | `WorldMapEntryFade`, `map_display::MapDisplay`, `world_map_labels` |
| Top-view debug + dev menu | `FUN_801E76D4`, `FUN_801EAD98` | `WorldMapController`, `DevMenuSession` (opt-in) |
| Pause / panel actors | `FUN_801ED308` and five siblings | `world_map_panel_actors`, `PanelActorHost` |

Both play hosts (native `play-window` and the browser play page) walk the
overworld, enter and leave towns, roll encounters, and draw ground, landmarks,
sky, water shimmer and the distance cue through shared kernels, and L1 opens
the map display with its place labels and the player's pointer. Retail's
top-view *debug* camera is not there - the port's debug top view uses a
synthetic framing.

## Contents

The topic pages under `docs/subsystems/world-map/`:

| Page | Covers |
|---|---|
| [Frame order and overlay](world-map/frame.md) | The order of calls in an overworld frame, how the map display is entered, and which overlay holds the code. |
| [Map display and top-view camera](world-map/map-display.md) | The top-down map the player opens with L1, its labels and pointer, and the debug top view. |
| [Debug menu and panel windows](world-map/debug-menu.md) | The developer menu and the window routines it shares with the panel actors. |
| [Panel actors and the party HUD](world-map/panel-actors.md) | The actors behind the pause-menu entry, dialogs and fades, and the HP / MP readout. |
| [Sub-panels and light pools](world-map/panel-subpanels.md) | The equipment rows, the save-screen hand-off, the dev menu's value editors and script-placed lights. |
| [Entity tick and encounters](world-map/entity-tick.md) | How an encounter becomes a battle, how the port runs overworld entities, and entering or talking. |
| [Entrance conditions and NPC text](world-map/entrance-gating.md) | The story conditions on an entrance, and where an NPC's text comes from. |
| [Walking](world-map/walking.md) | Movement and encounters, walk speed and player size, collision, and the direction conventions. |
| [Walk camera](world-map/walk-camera.md) | How the walk camera is composed, the poses recorded on retail, and entering an overworld scene. |
| [Placements and scene destinations](world-map/scenes.md) | Actor placement records, scene destinations, the trip from Rim Elm to the first cave, and chapter-1 flags. |
| [Chapter-1 hub and Uru Mais](world-map/hub-sweep.md) | Every scene reachable from the Drake overworld, and the exits stored in the `.PCH` sidecar. |
| [Loading the kingdom geometry](world-map/terrain-load.md) | The layers of the walk view, the mesh pool, the `.MAP` entry and placed landmarks. |
| [Placing the terrain](world-map/terrain-placing.md) | Ground height, the decoration sweep, the sky band and the visible window. |
| [Ground texturing and water](world-map/ground-texturing.md) | Ground tiles and haze, the water's palette animation, and two debug overlays. |
| [Render dispatch and the ripple effect](world-map/render-dispatch.md) | The frame handlers, the render tick, and the full-screen ripple of three scenes. |
| [Terrain renderers and the actor dispatcher](world-map/render-paths.md) | The overlay's mesh renderers, the actor-list iterator and the per-actor draw dispatcher. |
| [Case notes](world-map/case-notes.md) | Single records, places and recordings behind the rules on these pages. |

## How a world-map frame runs

- [World map: frame order and overlay](world-map/frame.md) - the order of calls in an overworld frame, how the map display is entered, and which overlay holds the code.

## Overlay structure

- [World map: frame order and overlay](world-map/frame.md) - the order of calls in an overworld frame, how the map display is entered, and which overlay holds the code.

## Key functions

- [World map: map display and top-view camera](world-map/map-display.md) - the top-down map the player opens with L1, its labels and pointer, and the debug top view.
- [World map: debug menu and panel windows](world-map/debug-menu.md) - the developer menu and the window routines it shares with the panel actors.
- [World map: panel actors and the party HUD](world-map/panel-actors.md) - the actors behind the pause-menu entry, dialogs and fades, and the HP / MP readout.
- [World map: sub-panels and light pools](world-map/panel-subpanels.md) - the equipment rows, the save-screen hand-off, the dev menu's value editors and script-placed lights.

## Entity tick and encounters

- [World map: entity tick and encounters](world-map/entity-tick.md) - how an encounter becomes a battle, how the port runs overworld entities, and entering or talking.
- [World map: entrance conditions and NPC text](world-map/entrance-gating.md) - the story conditions on an entrance, and where an NPC's text comes from.

## Walking the overworld

- [World map: walking](world-map/walking.md) - movement and encounters, walk speed and player size, collision, and the direction conventions.
- [World map: walk camera](world-map/walk-camera.md) - how the walk camera is composed, the poses recorded on retail, and entering an overworld scene.

## Scenes and entrances

- [World map: placements and scene destinations](world-map/scenes.md) - actor placement records, scene destinations, the trip from Rim Elm to the first cave, and chapter-1 flags.
- [World map: chapter-1 hub and Uru Mais](world-map/hub-sweep.md) - every scene reachable from the Drake overworld, and the exits stored in the `.PCH` sidecar.

## Terrain and geometry

- [World map: loading the kingdom geometry](world-map/terrain-load.md) - the layers of the walk view, the mesh pool, the `.MAP` entry and placed landmarks.
- [World map: placing the terrain](world-map/terrain-placing.md) - ground height, the decoration sweep, the sky band and the visible window.
- [World map: ground texturing and water](world-map/ground-texturing.md) - ground tiles and haze, the water's palette animation, and two debug overlays.

## Render pipeline

- [World map: render dispatch and the ripple effect](world-map/render-dispatch.md) - the frame handlers, the render tick, and the full-screen ripple of three scenes.
- [World map: terrain renderers and the actor dispatcher](world-map/render-paths.md) - the overlay's mesh renderers, the actor-list iterator and the per-actor draw dispatcher.

## Globals used

| Address | Role |
|---|---|
| `DAT_801F2B94` | View-mode flag of `FUN_801E76D4`: `0` = walk, `1` = top-view debug. Past the 192 KB capture window. |
| `DAT_801F2B95` | Top-view bitfield: `& 1` enables the screen-dim pass, `& 2` is a second flag. |
| `_DAT_8007B98C` | Debug flag gating the top-view toggle; clear in retail. |
| `_DAT_8007BAF4` | Map-display fade ramp (`FUN_800196A4`). |
| `_DAT_8007B6A8` | Per-scene MAN byte, set on the three kingdom maps: forces the slow step, arms the L1 map display, allows saving. |
| `_DAT_80089120` | Camera **Z** translation: the negated focus Z (`_DAT_80089120 = -(int)*(short *)(actor + 0x18)`; `overlay_dance_801cf470.txt:1143`, `overlay_slot_machine_801db8ec.txt:115`). Top-view scroll moves it by 8 per frame. |
| `_DAT_80089118` | Camera **X** translation: the negated focus X (`-(int)*(short *)(actor + 0x14)`; `overlay_dance_801cf470.txt:1142`, `overlay_slot_machine_801db8ec.txt:114,118`). Top-view scroll moves it by 8 per frame. |
| `_DAT_8007B794` | Top-view azimuth (`+-0x14` per frame). |
| `_DAT_8007B6F4` | Shared word. On the world map: projection `H` / top-view zoom (`+-4` per frame; walk view loads `0x0170`). Elsewhere it doubles as a camera-mode flag (the "Small Maps" debug toggle in [`builds.md`](../reference/builds.md) / [`cheats.md`](../reference/cheats.md); walk-in-field states load `0x0002`). |
| `_DAT_8007B606` | Follow-camera switch (dev-menu `CAMERA` row); head of the zone-camera parameter block. |
| `_DAT_8007B868` | Dev flag: swaps `MAP CHANGE` / `CARD OPTION` to `CLOSED`, bypasses the place-label discovery gate, hides the party HUD, selects the dev-host file loader. `0` in retail. |
| `_DAT_8007B6B8` | Collision candidate count (cap `0x20`) for the list at `DAT_801C93C8`. |
| `_DAT_80083808` | World-map entity activation gate. |
| `_DAT_8007BA90` | World-map selector: `FUN_80026CE4` picks `FUN_801F69D8` (PROT 0901) when set, `FUN_801F7088` (PROT 0900) otherwise. |
| `_DAT_8007BC3C` | Submode register. `FUN_80016444` gates its `jal 0x801D7EA0` on `2`. |
| `_DAT_801F351C` | One-shot gate for the horizon emitter. `FUN_801D8258` sets it; `FUN_801D7EA0` clears it. |
| `_DAT_801F3518` | Running horizon angle. Advanced by `DAT_1F800393 * _DAT_801F3524` per call; masked to 4096 entries when indexing the sine table behind `0x8007B81C`. |
| `_DAT_801F3520` | Horizon scale / range, from `FUN_801D8258`'s `param_2`. Used as `local_3c` and `local_3c / 5`. |
| `_DAT_801F3524` | Horizon angle step per frame tick, from `param_3`. |
| `_DAT_801F3528` | Horizon OT layer / draw priority, from `param_4`. |
| `_DAT_8007BCD0..D8` | Three contiguous `u32` globals `FUN_801D1344` forwards as scale / step / OT layer (`a1` / `a2` / `a3`). |
| `_DAT_8007C34C..0x36C` | Seven actor-list heads (`C34C` / `C350` / `C354` / `C358` / `C35C` / `C360` / `C36C`): the five passes `FUN_80016444` issues per frame plus two scratch heads. |
| `0x800840B8` | Eye-space `TR` trio of the walk camera. |
| `DAT_8007C018` | Global TMD pointer table; `DAT_8007B6F8` is the scene pack's base index (`5`). |

## World-overview viewer

The `/world-overview/` page of the static site renders each kingdom from a
disc image in WebGL: layout of unplaced slot-1 TMDs, the distance-cue pass,
the bulk-terrain placement resolver, per-kingdom fog colour, the ocean tile
and its CLUT animation, camera anchors. It is documented on
[`world-overview-viewer.md`](world-overview-viewer.md).

## See also

[World-overview viewer](world-overview-viewer.md) ·
[Function directory](../reference/functions/world-map.md) ·
[Field locomotion](field-locomotion.md) ·
[Field ambient FX](field-ambient-fx.md) ·
[Motion VM](motion-vm.md) ·
[Encounter record](../formats/encounter.md) ·
[World-map overlay (slot 4)](../formats/world-map-overlay.md) ·
[Field map](../formats/field-map.md) ·
[Place names](../formats/place-names.md)
