# Engine: what retail-faithful means

Part of [the engine reimplementation](../engine.md): the one definition of retail-faithful, patcher features, the crop and cull under a scripted shot, leavable minigames.

<a id="one-definition-of-retail-faithful"></a>

## Selecting retail-faithful mode

The knobs below live in three places: the persisted options
(`OptionsState`), the world's toggles (`WorldToggles`) and the native
window's launch flags. Each has one function that sets its values to retail and
one that reports which values differ from retail:

| Where | Pin | Reading |
|---|---|---|
| persisted options | `OptionsState::pin_retail` | `OptionsState::retail_deviations` |
| world toggles | `WorldToggles::pin_retail` | `WorldToggles::retail_deviations` |
| `play-window` launch | `--retail` (`LaunchFidelity::retail`) | - |

`--retail` turns every enhancement off and applies both pins for the session,
writing nothing back: the options pin, and the world pin through the
session switch set both hosts share
(`legaia_engine_session::session_switches::SessionSwitches::apply`, which the
browser's retail mode calls too). Both hosts also take it live: the page's
No enhancements box and the window's `F12` *No enhancements* row pin or
release the options and re-apply the launch's switch set with `retail`
flipped; the page's tweak boxes and the window's tweak rows re-apply it with
the switch changed. Released, the set gives back what the pin lowered - the launch
switches their launch values, the two port guards no switch carries (the hop
landing guard, the off-axis battle entry) the engine default
(`retail_released_returns_every_switch_it_lowered`). The window logs
`WorldToggles::retail_deviations` once the launch has finished, and under
`--retail` the list is empty. It is what the retail-compare image child
runs under, so a new enhancement that is added to `LaunchFidelity::retail`
is off in the comparison without anyone remembering a `--no-*` flag.

The engine crates read no process environment for a gameplay switch: a
`wasm32` build has none, so a switch read there is one the browser can never
throw. A native session raises its environment switches onto `WorldToggles`
in one place (`legaia_engine_session::native::apply_env_world_toggles`, on
every native session open); the play page has a setter for each player-facing
one (`set_battle_frame_cadence`, `set_arts_saved_list`, `set_smart_monsters`,
`set_world_map_markers`). The frame-cost measurement switches
(`LEGAIA_BATTLE_FRAME_SPAN`, `LEGAIA_BATTLE_POLY_COST`,
`LEGAIA_BATTLE_PARTY_STEP`, `LEGAIA_BATTLE_GPU_COST`,
`LEGAIA_BATTLE_POLY_SOURCE`, `LEGAIA_BATTLE_CD_TIMING`,
`LEGAIA_FIELD_FRAME_COST`, `LEGAIA_FISHING_FRAME_COST`) have no page setter: the page runs each at its
`WorldToggles::new` value. Tier 15
of the [host-drift gate](../../tooling/host-drift.md#tier-15---engine-environment-reads)
fails on a new read.

A bare `World` is **not** retail-pinned: `WorldToggles::new` holds every
`World::toggles` knob below at its listed default - the photosensitivity slew,
the entry pulse, the load-hold skip, the immediate pad, the smooth walk and map
display and the default-on tweaks among them - so a host that never plumbs
options is safe by default. A headless comparison against retail calls
`pin_retail`.

## Patcher features and the engine

The disc patcher's fixes and gameplay options graduate into engine switches, so the port offers them without a patched disc. The carried ones are one `GameplayTweaks` value in the session switch set both hosts apply (the rows above from `shiny_seru` to the battle tuning sliders). Every patcher feature is classified on [gameplay tweaks](../gameplay-tweaks.md#classification): retail defects that cannot occur in the port (the approach park, the Conkram freeze, the charm victory freeze, the arts banner width), switches carried or still open, and the disc-content randomizers and mods, which stay with the patcher because the engine plays their output as data.

<a id="the-visible-tile-crop-follows-the-framing"></a>

## Visible-tile crop and framing

Retail never draws a field scene's whole map: the render library walks only the cells the camera's visible tile window reaches, and each region record sizes that window for retail's own frustum. The window does two jobs. It bounds the ground to what the frame shows, and it leaves out what retail's camera was never meant to see: scenery between the lens and the player past the window's near edge, and the placed objects of another walk region.

The rule (`field_view_window::crop_framing`) has three cases:

- **Retail framing** (the `Retail` preset with the knobs at identity, or a scripted shot): retail's window, cropped as in retail. Every `retail-compare` capture falls in this case.
- **A distance preset alone** (`Far` / `Farther`, knobs at identity): the camera keeps retail's angles from further back, so the frame covers retail's ground scaled about the focus. The crop walks the window grown by the preset's scale plus one tile (`engine-scene::field_view_window::widened_window`), and the actor cull tests the same grown window. The far edge then reaches past the frame and no black edge opens, while the near edge still keeps out what hangs at the lens.
- **A re-aimed view** (drag, tilt, wheel zoom, `F3`): the window says nothing about what the frame covers, so it is lifted (`field_view_window::REGION_ONLY_WINDOW`) and the latched walk region alone bounds the crop.

A widescreen view grows the window the same way, a scripted shot's included (`crop_framing_at`). An edge grows only outward: a near edge at or past the focus tile, or a far edge short of it, holds where the record put it. `town01` `P2[20]`, the shot of Mei's house after her father is brought home, sets `[-10, 3, 8, 15]`; its near edge, three rows past the focus, keeps the ground before the door and the two people on it in view, and keeps out the tree the camera stands in. The ground mesh alone runs on past a held edge (`widened_ground_window`, `floor_view_cells_under`), since a wider view sees more floor there.

The middle arm is the default view, and the crop there still leaves out what retail's window exists to leave out: in `rikuroa`'s caves, a stalactite of terrain cell `(65, 104)` near the lens, the mountain's sky shell anchored at `(68, 77)` in the outdoor region, and the cliff backdrop panel at `(13376, 12608)` outside the second cave's walk region `[86, 104, 126, 125]`, none of which a retail film of the walk shows (`engine-session/tests/rikuroa_cave_far_crop_disc.rs`).

The walk region holds in every arm because retail tests it apart from the window: the decoration pass checks each cell against the latched box (`0x1F800384..87`) before the window (`FUN_801F7088`, `0x801F74DC..0x801F7540`), the pass prologue clamps the ground emitter's window to the box, and the actor cull `FUN_801D79E8` drops an actor outside it. A `.MAP` grid keeps a scene's sub-areas side by side, so a free view that drew the map whole would show rooms retail never draws from where the player stands (in `uru`, the three ring-tunnel sub-areas, regions `3`, `4` and `7`, around the village's region `9`). Pinned by `engine-session/tests/uru_free_view_region_crop_disc.rs`.

The placed-object near reject follows the vantage the same way (`field_view_window::retail_vantage`, which also counts a scripted shot and a battle frame as retail's): it drops a whole placed object by its origin's depth, and under a swung, tilted or zoomed follow camera that origin can sit behind the lens while a ground slab fills the view ([renderer.md](../renderer/culling.md#the-placed-object-near-reject)). The per-primitive near reject and the GPU span limit stay armed off the retail vantage.

<a id="a-scripted-shot-keeps-the-follow-knobs-out"></a>

## Follow settings during a scripted shot

The distance preset, the orbit, the tilt and the wheel zoom shape the follow camera only. A shot a script stages (op `0x45`) is a framing the record authored, so the knobs stand down while any script that holds the player has one staged (`World::scripted_shot_holds_camera`): a timeline, a spawned helper record, or an ordinary talk or a placed object's record on the inline dialogue runner. The talk case is `suimon`'s Water Gate Controller, whose key-use shots (`H` 744 and 872) frame the gate towers edge to edge on retail. Pinned by `engine-shell/tests/water_gate_issues.rs`.

The knobs come back with the follow camera, and the follow camera comes back when the record lets the player go, whether or not it handed the shot back. Retail's ease does not check whether a shot is staged. After a talk or door that ends on its own shot, that shot stays until the player walks, and then the camera eases off it. The port does the same: `Camera::release_unheld_shot` drops its focus latch when the record lets go, since a latch that outlives the record freezes the follow camera on the shot for the rest of the scene ([script-vm.md](../script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths)).

The settings leave the picture and come back over `KNOB_EASE_FRAMES` (48) display frames. Retail often glides from the follow camera to a shot and back, or changes to a shot at the follow pose, and there the settings must not add a jump of their own. `Camera::knob_blend` is their share, and it scales all four: the distance, the orbit, the tilt and the zoom.

The time does not depend on the follow ease. The ease takes its shift from the camera zone, and the zones of small rooms have shift `0`, which copies the target pose in one pass. In Vahn's house (`town01`), the shots of the measuring (`P2[5]`) and of the father's evening talk (`P1[32]`) glide back to the follow pose before the player can walk. Settings that returned at the ease's rate came back in one frame there, on the first step.

Where the shot cuts, the settings change with the cut (`knob_blend::picture_move` against the size of the settings' own change). The smooth camera draws a cut over a few vsyncs, and the settings then change over the same vsyncs. They stay as they are under the pause menu and between a fight's request and its start. A shot the script let go without handing it back keeps its framing until the follow camera moves.

The tilt and the zoom turn and scale the view about the player's feet. When a script moves the player while the camera stays, that point moves to the new place over several frames (`Camera::knob_pivot`), and it stays inside the picture when the player leaves it.

At the retail settings the share scales nothing, so the retail picture is unchanged. Pinned by `engine-shell/tests/camera_settings_step_disc.rs`, which draws every frame with the player's settings and with retail's and compares the two frame by frame. Its ignored test plays every record on the disc that stages a shot.

The preset also gives way to scenery. It moves the eye back along its own sight line, through whatever stands behind the point retail placed the lens at, and in retail that scenery is not visible because it is behind the camera. Down `koin6`'s stairwell it is the next flight of stairs, whose underside would fill half the frame; in `koin3` it is a street lamp and a passer-by.

`engine-world-views::preset_room::settle` measures the stretch once a displayed frame, on both hosts: it casts a grid of rays from the pulled-back eye through retail's part of the picture to retail's lens, against the static scenery the frame draws. The preset takes the largest share of its pull-back that leaves the rays clear, less a small allowance for a post or a roof corner. The eye comes in within a few frames, goes back out once the way has stayed clear (`Camera::settle_preset_room`), and lands at once on a cut or a scene entry.

An open scene keeps the whole preset. The `Retail` preset skips this measurement. Pinned by `engine-shell/tests/preset_room_disc.rs`.

The follow camera also keeps up through a touch or a walk-on record the walk itself sets off. Retail's field tick reads the player's lock once, before the walk, for the follow ease, so the frame the player brushes a door or steps onto a stand-and-press tile is eased like any other; the port latches the lock at its walk gate for the same reason ([encounter.md](../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).

The pause menu freezes the field camera too. Retail swaps the field overlay out for the menu's, so the follow ease, the edge clamp `FUN_801DAA50` and the anchor store `FUN_801DBE9C` do not run until it closes, and `Camera::tick_globals` writes nothing in `SceneMode::Menu`; the non-zone writeback there would pin the focus on the raw player without the edge clamp (`web-play/tests/water_gate_menu_wipe.rs`, at `suimon`'s seat).

<a id="the-crop-and-the-cull-hold-under-a-scripted-shot"></a>

## Crop and cull under a scripted shot

The crop and the field actor cull both read the cull view the follow camera publishes (focus, region box, visible tile window; `engine-field::camera::event_routing`). Retail's cull `FUN_801D79E8` runs every frame on the scratchpad globals, no matter which code wrote them. The port therefore publishes the view both while the zone follow camera runs and while a script controls the shot. The one gap is a free-roam frame before the follow camera's first compose, because its focus is not yet the one in retail's globals. The region box in the view is the world's latch (scratchpad `0x1F800384..87`, written at every re-centre), which a beat's scripted player moves keep current while the follow tick is not running.

A beat that takes the camera before the follow camera runs is cropped and culled for its whole length: `web-play/tests/rikuroa_summit_page.rs` pins the crop over `rikuroa`'s summit beat (`P2[48]`), reached on the arrival tick.

A shot is cropped by the window its record wrote, so the entry script's install slice has to run before the arrival record ([cutscene.md](../cutscene/opening.md#the-entry-scripts-install-slice-runs-before-an-arrival-record); `town01`'s establishing pan).

A scripted shot crops even when its focus leaves the latched box. The follow camera lifts the crop there, because a port-side seat can leave its focus where retail's box would not be; a shot has no such seat, and retail's cell passes and cull test the box it stands on. The New Game opening opens on that case: `opdeene` `P2[18]` aims its first shot at focus tile `(84, 95)`, outside the box `(33, 0)..(73, 67)` that its player moves stored, and no cell in the box is within the record's window.
Retail draws only the crawl until the `+0x2B8` shot re-aims at the player (a per-vsync film from `title_attract` through New Game, and the box, window and focus of a state saved in the shot); lifted, the crop would draw pack mesh `37`'s panels from the map's far side. Pinned by `engine-session/tests/opdeene_first_shot_crop_disc.rs`.

A seat no door wrote latches the region box at its tile: `World::debug_seat_player` (the page's debug seat, `LEGAIA_SEAT`), `World::seat_player_at_tile_rescued` (`LEGAIA_START_TILE`) and `World::seat_player_at_tile` (the drivers' and tests' mid-scene seat). Only a door arrival, `World::seat_player_on_arrival_tile`, keeps the box its destination's entry latched; a seat that kept it would leave the focus outside the box and lift the crop.

`CameraDistance::Far` is the interactive `play-window` default (1.35x retail's eye-back distance); `CameraDistance::Retail` is the pinned retail framing and the type's own `Default`. The wheel zoom and drag tilt pivot the pose about the **character's body** (`camera_frame::FOLLOW_PIVOT_LIFT` above the feet), not about retail's floor-level focus - which sits a tier under the feet in `town01` and would walk the character out of frame. The tilt clamp is widened to include the scene's own pitch, and both knobs at identity return the retail pose bit for bit.

<a id="every-minigame-must-be-leavable"></a>

## Leaving a minigame

Every mode the player can enter needs an exit on every host. Without one, the player is stuck in it. `SceneHost::drain_minigame_warp` covers the failure cases, where a script armed a warp that could not be entered.

In retail, each of the five minigames quits through its own overlay's state machine: the slot cabinet's exit menu row, the duel's decided-match confirm, the arena's give-up arm. Some of these are ported on both hosts (the cabinet's Triangle / Select cash-out picker and its quit row, and the duel cabinet's PAY OUT choice after a decided match), and each ends the visit through the return warp. Not every game's own exit is ported.

The engine therefore adds one of its own, `World::poll_minigame_escape`. Start leaves whichever minigame is live, through that game's own `exit_*` (so the cash-out / leg report / point bank match a deliberate exit), except on the Baka Fighter attract card, which reads Start as its own begin edge. It closes the mode-24 round trip (`World::minigame_return_warp`) when the entry came through a door warp. It runs in `World::tick`, so both hosts have it. Pinned by `engine-shell/tests/casino_floor_softlock.rs`, which enters each of the five the way the door warp does and asserts a pad press gets back out.
