# Field locomotion: the engine port

Part of [field locomotion](../field-locomotion.md): the port's grid, shared controller, geometry, entry script, encounters, input locks and the movement compass.

Each topic page names the port routine beside each retail one. This page covers what the port needs around them: loading the grid, the scene-entry script, encounters, and the camera-relative pad.

## Base grid

`SceneHost::enter_field_scene` resolves the `.MAP` entry via `Scene::field_map_index` - the scene's retail block's **first entry** (extraction `define - 2`; CDNAME defines are raw-TOC indices, see [cdname.md](../../formats/cdname.md#numbering-space)), identified by its extended on-disc footprint of exactly `0x12000` bytes - and copies its `+0x4000..+0x8000` region into `World::terrain.collision_grid` (`World::load_field_collision_grid`). The byte format matches the runtime 1:1, so it copies verbatim, and the `0x4C` nibble-7 hook layers deltas on top as the scene's scripts run.

- The rule mirrors the runtime resolution (`FUN_8003e8a8`'s `toc[idx+2]`) and is universal: the live `keikoku` field buffer matches PROT 0109 (`define 111 - 2`) with zero diffs while the neighbouring `0x12000` candidate (0118) differs by thousands, and `koin3` matches 0559 exactly. The **next** scene's map is a wrong pick that adjacent Rim Elm variants mask, because town01 / town0b / town0c share one byte-identical map (PROT 0001 / 0010 / 0019; 0028 is `izumi`'s).
- **Footprint caveat.** The TOC-indexed payload of the `.MAP` entry is only the first `0x4000` bytes (the object-record region); everything past it lives in the entry's trailing-gap sectors, so the engine reads `ProtIndex::entry_bytes_extended`, not `SceneEntry::bytes`. Verified byte-exact: `town01`'s `entry10[0x4000..0x8000]` equals the live collision grid in a town01 save state (1297 wall tiles, zero diff).

Disc-gated: `crates/engine-scene-host/tests/field_locomotion_disc.rs` (base grid non-empty on `town01` + `map03`, and the player stops at a real base wall).

<a id="town-and-overworld-share-the-controller"></a>

## Shared controller

The controller is selected by **game mode**: mode `0x03` loads the field overlay, which contains the single controller. It is runtime-pinned on `map03`; Rim Elm (`town01`) also runs at mode `0x03` (`scripts/scenarios.toml`, the `v0_1_pre_battle_tetsu` anchor). The scene-entry init `FUN_8003aeb0` has an explicit `town_mode` debug-string branch and configures the same player actor (speed `+0x72 = 0x1000`, `+0x6a = 8`) for both. The world-map-walk overlay's locomotion is the same `FUN_801d01b0` over the same grid format; see [`world-map.md`](../world-map/walking.md#overworld-collision--walkability).

## Environment geometry

A field / town scene's environment meshes are Legaia TMDs packed inside **LZS streams of the scene_asset_table** PROT entry (`town01` = entry 4: 121 meshes, about 8041 vertices). The `SceneResources` TMD pass scans each entry's LZS-decompressed sections as well as its raw bytes (`tmd_scan::scan_entry`); the `scene_tmd_stream` skip still drops battle-character meshes in field mode. The field build uses `SceneLoadKind::Field` with `upload_all_tims`, matching retail's field loader, which DMA-uploads every TIM - the environment meshes sample texture pages across the whole atlas.

Per-mesh world placement is the [object-record table](object-records.md#object-record-format-0x0000-0x20-byte-stride). Per-tile world Y = `-floorHeightLUT[tile_nibble] + y_off`, the LUT being 16 `s16` at the MAN header `+0x02` (`Scene::field_floor_height_lut`). `resolve_field_placement_draws` pairs each placement with its uploaded pack mesh and world transform and draws them in `SceneMode::Field`.

## Scene-entry script

On entry the engine runs the scene's **scene-entry system script** (context channel `0xFB`), not event-script record 0, which is a trigger / dispatch table that halts the VM at pc 0.

The retail per-frame driver `FUN_8003ab2c` builds the system script from the MAN's partition 1, first record; `Scene::field_man_entry_script` mirrors that (`legaia_scene_formats::man_section::ManFile::scene_entry_script` -> `(start, pc0)`), and `SceneHost::enter_field_scene` loads the MAN slice from `start` with the VM PC at `pc0` (`World::load_field_script_at`). Slicing from the script start keeps the VM's 16-bit-wrapping relative jumps anchored at the slice base, as retail's `buffer_base = script_start` does.

Every field / town scene carries its MAN in a [`scene_asset_table`](../../formats/scene-bundles.md): kingdom-bundle scenes use the `count = 7` form, and the early standalone towns (`town01`, `town0c`, ...) a `count = 6` form in their block's 2nd PROT entry (`town01` = entry 4, MAN at descriptor 1). `find_bundle` resolves both. The MAN source is pinned by a runtime write-watchpoint on `_DAT_8007B898`: the dispatcher `FUN_8001F05C` case 3 mallocs the buffer and LZS-decodes it from the table descriptor. Disc-gated coverage asserts the field VM advances past pc 0 (`town01`: 65, `map03`: 61 distinct PCs, settling into a per-frame loop).

### Story-conditional wall deltas (map03)

`map03`'s entry script tests flag `0x6C2` (script offset `0x2c`) into a sub-1 "block all" paint over tile (col 66, row 102), and flag `0x378` (at `0x4f`) into a three-paint cluster (sub-0 "clear walls" at `0x56` / `0x5c` / `0x62`). At a fresh boot both are clear and the grid stays at its disc base. The flag-bank base is `0x80085758` (= SC offset `0x1618`). Disc-gated: `crates/engine-scene-host/tests/map03_conditional_walls_disc.rs`.

## Encounters

The MAN's section 0 carries the scene's **random-encounter table** (`FUN_8003AEB0` installs it into `_DAT_801C6EA4 + 0x20`; [`encounter.md`](../../formats/encounter.md)). `engine-scene-host::disc_readers::encounter_man::field_man_encounter_table` decodes it via `scene_encounter_from_man`, and `SceneHost::enter_field_scene` installs it (`World::install_man_encounter`): the per-formation rows become `EncounterEntry`s keyed by row index, and the matching `FormationDef`s are merged into the formation table.

The MAN carries monster ids but not stat blocks, so the host installs the stat catalog separately; scenes whose bundle has no MAN keep the synthetic `EncounterRegistry` fallback. Towns carry encounters too: `town01`'s section declares **7 formations** at a low mean trigger rate (`6/256`), gated by its region records. Disc-gated: `crates/engine-scene-host/tests/field_man_encounter_disc.rs`.

With `World::toggles.live_gameplay_loop` set, `World::live_field_tick` treats the player crossing into a new 128-unit tile (`pos >> 7`) as one *step* and drives a single `World::on_field_step` roll, mirroring retail's per-step counter. A successful roll transitions `Field -> Battle`; on victory the field actor table is restored. See [`battle.md`](../battle.md#live-gameplay-loop---field--battle-in-tick).

## Input locks

`World::step_field_locomotion` is gated on `current_dialog`, an active tile board, the movement-disabled flag (`move_state.flags & 0x0008_0000`), and an active cutscene timeline (`World::cutscene_timeline_active`) - during the `town01` opening's establishing sweep the [timeline](../cutscene.md) drives the lead actor through its own MoveTo ops. Control returns the frame the timeline drops.

## Movement compass and precise movement

The held d-pad goes through the eight-entry ring retail's remap walks, rotated by the [authored octant](per-frame-flow.md#gp0x2d8-is-authored-not-computed) under the retail follow view and otherwise by `World::locomotion.camera_azimuth` rounded to the nearest 45-degree step. The azimuth feed is `Camera::compass_azimuth_units()`: scripted yaw + the user's `manual_orbit` (the play-window's drag-orbit) + the follow camera's base yaw in the compass sense, pushed into the world each `BootSession::tick`.

All three default to 0, so headless hosts keep the identity remap. A host that renders the retail follow view sets `render_yaw_bias`; while the zone-driven follow camera composes that view the base term is the negation of the live yaw it eased (`Camera::zone_follow_yaw_units`), so the compass turns with the scene's authored camera. The follow camera itself is documented with its record format in [`encounter.md`](../../formats/encounter.md#man-section-3-the-camera-region-table) and ported in `camera_zone`.

Two non-retail knobs (play-window keybinds, persisted in `legaia-options.toml`):

- **Camera distance** (`Camera::distance`, presets retail / far / farther; `T` cycles) - a framing scale on the follow camera's eye-back depth that never feeds the simulation. The engine-core default stays `retail` so oracle / replay paths are bit-identical; the windowed host defaults to `far`.
- **Free-angle movement** (`World::locomotion.precise_movement`; `R` toggles) - on by default on both play hosts (`OptionsState::precise_movement`), off in the `World` default, so headless sessions, the oracles, walk films, the full-game ladder and `retail-compare` keep the retail decode, and `--retail` / `pin_retail` force it off for a session.
  It swaps the quantised remap for a continuous decode (`decode_field_direction_precise`): the azimuth rotates the screen vector at full angular resolution, key diagonals walk true 45-degree vectors at normalised speed (no x0.75 cut), and a deflected analog stick (`InputState::lstick`) passes its angle through. The step still routes through the same 2-unit per-axis collision probes (`advance_with_collision_vector`, Z before X per sub-step), with a sub-step remainder carried across frames.
  Before the step the vector goes through the wall-slide resolver (`World::resolve_field_slide_vector`), split by the eight-way decode's own boundary. A vector within 22.5 degrees of an axis is that cardinal's press: clear, it walks as it is; blocked with a slide side, it turns onto the diagonal of the axis and the side `FUN_80046494`'s sweep picked, whichever way it leaned, and the heading turns into the skid as retail's does. Any other vector is a diagonal press, which retail never resolves: the per-axis step slides it along a wall by committing the free axis alone.
  A press that slid keeps to its bare axis while its lean points back at the side it left, until it is `128` units past the wall (`World::resolve_field_slide_press`). Walked again at once, the lean met the wall, the next frame slid off it, and the player and the camera shook for as long as the press was held.
  The step runs the walk's own probes, so the resolve only picks among moves the collision allows. So a press into a corner the retail walk skids past skids in the port too (`town01` sub-cell `(59, 59)`, due west). Disc-gated: `engine-shell/tests/precise_wall_slide_disc.rs` (that corner, and a sweep of headings into walls from wall-adjacent seats in four scenes under both decodes, never standing on a wall sub-cell; presses leaning `4` to `20` degrees off an axis, never stepping back and forth).
  The action button's facing probe takes the compass point nearest the free heading (`World::facing_probe_sector`). Retail truncates, `(+0x26 & 0xFFF) >> 9` at `0x801D081C..0x801D0828` in `FUN_801d01b0`, which makes no difference for the retail walk's `0x200`-step headings. A free heading a few degrees east of an axis, though, truncates onto the diagonal beside it, and that probe point misses the person straight ahead: walking up to Tetsu from the south faces `1945`. The retail decode keeps the truncation.
