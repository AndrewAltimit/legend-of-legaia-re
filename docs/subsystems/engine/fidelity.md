# Engine: what retail-faithful means

Part of [the engine reimplementation](../engine.md): the one definition of retail-faithful, patcher features, the crop and cull under a scripted shot, leavable minigames.

## One definition of retail-faithful

The knobs below live in three places: the persisted options
(`OptionsState`), the world's toggles (`WorldToggles`) and the native
window's launch flags. Each has one function that sets its share to retail and
one that reads back what is off it:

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
`WorldToggles::retail_deviations` once the launch has landed, and under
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

The disc patcher's fixes and gameplay options graduate into engine switches, so the port offers them without a patched disc. The carried ones are one `GameplayTweaks` value in the session switch set both hosts apply (the rows above from `shiny_seru` to the battle tuning sliders). Every patcher feature is classified on [gameplay tweaks](../gameplay-tweaks.md#classification): retail defects the port avoids by construction (the approach park, the Conkram freeze, the charm victory freeze, the arts banner width), switches carried or still open, and the disc-content randomizers and mods, which stay with the patcher because the engine plays their output as data.

## The visible-tile crop follows the framing

Retail never draws a field scene's whole map: the render library walks only the cells the camera's visible tile window reaches, and each region record sizes that window for retail's own frustum. The window does two jobs. It bounds the ground to what the frame shows, and it leaves out what retail's camera was never meant to see: scenery between the lens and the player past the window's near edge, and the placed objects of another walk region.

The policy (`field_view_window::crop_framing`) has three arms:

- **Retail framing** (the `Retail` preset with the knobs at identity, or a scripted shot): retail's window, as retail crops it. Every `retail-compare` capture is in this arm.
- **A distance preset alone** (`Far` / `Farther`, knobs at identity): the camera keeps retail's angles from further back, so the frame covers retail's ground scaled about the focus. The crop walks the window grown by the preset's scale plus one tile (`engine-scene::field_view_window::widened_window`), and the actor cull tests the same grown window. The far edge then reaches past the frame and no black edge opens, while the near edge still keeps out what hangs at the lens.
- **A re-aimed view** (drag, tilt, wheel zoom, `F3`): the window says nothing about what the frame covers, so it is lifted (`field_view_window::REGION_ONLY_WINDOW`) and the latched walk region alone bounds the crop.

The middle arm is the default view, and lifting the crop there drew what retail's window exists to leave out. In `rikuroa`'s cave (Mt. Rikuroa, the stretch Noa walks alone) a stalactite of terrain cell `(65, 104)`, fifteen rows toward the lens from the first rockfall's tile, filled the frame while that rockfall's record held the player, and the mountain's sky shell, the placed object anchored at `(68, 77)` in the outdoor region, showed as a grey sheet across the cave path. A retail film of the same walk shows neither.

The second cave, entered through the cliff opening at tile `(117, 80)`, showed the same failure larger: the eye pulled back past the mountain's cliff backdrop panel (placed object at `(13376, 12608)`, outside the cave's walk region `[86, 104, 126, 125]`), and the frame was a wall of cliff texture with the player behind it. Retail's actor cull drops that panel while the cave's box is latched, and so does the widened crop. Both cases are pinned by `engine-session/tests/rikuroa_cave_far_crop_disc.rs`.

The walk region holds in every arm because retail tests it apart from the window: the decoration pass checks each cell against the latched box (`0x1F800384..87`) before the window (`FUN_801F7088`, `0x801F74DC..0x801F7540`), the pass prologue clamps the ground emitter's window to the box, and the actor cull `FUN_801D79E8` drops an actor outside it. A `.MAP` grid keeps a scene's sub-areas side by side, so a free view that drew the map whole showed rooms retail never draws from where the player stands: in `uru` the three coloured ring-tunnel sub-areas (regions `3`, `4` and `7`) ringed the village's region `9`. Pinned by `engine-session/tests/uru_free_view_region_crop_disc.rs`.

The placed-object near reject follows the vantage the same way (`field_view_window::retail_vantage`, which also counts a scripted shot and a battle frame as retail's): it drops a whole placed object by its origin's depth, and under a swung, tilted or zoomed follow camera that origin can sit behind the lens while a ground slab fills the view ([renderer.md](../renderer/culling.md#the-placed-object-near-reject)). The per-primitive near reject and the GPU span limit stay armed off the retail vantage.

## A scripted shot keeps the follow knobs out

The distance preset, the orbit, the tilt and the wheel zoom shape the follow camera only. A shot a script stages (op `0x45`) is a framing the record authored, so the knobs stand down while any script that holds the player has one staged (`World::scripted_shot_holds_camera`): a timeline, a spawned helper record, or an ordinary talk on the inline dialogue runner. The talk case is `suimon`'s Water Gate Controller, whose key-use shots (`H` 744 and 872) took the `Far` preset's depth as follow frames and pulled back past the scene's edge; a retail capture of the beat frames the gate towers edge to edge. Pinned by `engine-shell/tests/water_gate_issues.rs`.

The knobs come back with the follow camera, and the follow camera comes back when the record lets the player go, whether or not it handed the shot back. Retail's ease never asks whether a shot is staged, so a talk or door that ends on its own shot leaves it standing until the player walks, then eases off it. The port does the same: `Camera::release_unheld_shot` drops its focus latch when the record lets go, since a latch that outlives the record freezes the follow camera on the shot for the rest of the scene ([script-vm.md](../script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths)).

The distance preset comes back gradually. Released at full reach on the first free frame, a `Far` preset jumped the frame by its own scaling the moment a talk ended (about 1100 units of eye travel in one frame after `koin4`'s P1[1]). `Camera::knob_blend` holds the preset at identity while a shot is held and brings it back one step per pass the follow ease runs, on the ease's own shift law, so the pull-back rides the same ease that walks the camera off the shot. The orbit, the tilt and the wheel zoom are direct manipulation and are not blended. At the retail preset the blend scales identity, so the faithful frame is unchanged (`engine-session/tests/shot_hand_back_knob_ease_disc.rs`).

The follow camera also keeps up through a touch or a walk-on record the walk itself sets off. Retail's field tick reads the player's lock once, before the walk, for the follow ease, so the frame the player brushes a door or steps onto a stand-and-press tile is eased like any other; the port latches the lock at its walk gate for the same reason ([encounter.md](../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).

The pause menu freezes the field camera too. Retail swaps the field overlay out for the menu's, so the follow ease, the edge clamp `FUN_801DAA50` and the anchor store `FUN_801DBE9C` do not run until it closes, and `Camera::tick_globals` writes nothing in `SceneMode::Menu`. Letting the non-zone writeback run there pinned the focus on the raw player for the wipe, which drops the edge clamp: at `suimon`'s seat the field jumped about 770 units sideways into the void past the map's edge (`web-play/tests/water_gate_menu_wipe.rs`).

## The crop and the cull hold under a scripted shot

The crop and the field actor cull both read the cull view the follow camera publishes (focus, region box, visible tile window; `engine-field::camera::event_routing`). Retail's cull `FUN_801D79E8` runs every frame against the scratchpad globals whatever wrote them, so the view is published while the zone follow camera composes and while a script owns the shot. The one gap is a free-roam frame before the follow camera's first compose, whose focus is not yet the one retail's globals would hold. The region box in the view is the world's latch (scratchpad `0x1F800384..87`, written at every re-centre), which a beat's scripted player moves keep current while the follow tick is not running.

Publishing it only while the follow camera was active left any beat that takes the camera first with no crop and no cull for its whole length: `rikuroa`'s summit beat (`P2[48]`) reached on the arrival tick drew scenery from the slopes below the summit around the Genesis Tree and every scripted actor wherever it stood, and a glide staged while a hand-back snap was pending dropped the view mid-beat. `web-play/tests/rikuroa_summit_page.rs` pins the crop over the whole beat.

A shot is cropped by the window its record wrote, so a window written by the entry script after the record was the wrong one: `town01`'s establishing pan hid most of Rim Elm until the entry script's install slice was moved ahead of the arrival record ([cutscene.md](../cutscene/opening.md#the-entry-scripts-install-slice-runs-before-an-arrival-record)).

A scripted shot crops even when its focus leaves the latched box. The follow camera lifts the crop there, because a port-side seat can leave its focus where retail's box would not be; a shot has no such seat, and retail's cell passes and cull test the box it stands on. The New Game opening opens on that case: `opdeene` `P2[18]` aims its first shot at focus tile `(84, 95)`, past the box `(33, 0)..(73, 67)` its player moves latched, and the record's window reaches no cell the box holds.
Retail draws only the crawl until the `+0x2B8` shot re-aims at the player (a per-vsync film from `title_attract` through New Game, and the box, window and focus of a state saved in the shot). Lifted, the crop drew pack mesh `37`'s panels from the map's far side as the opening fade lifted. Pinned by `engine-session/tests/opdeene_first_shot_crop_disc.rs`.

A seat no door wrote latches the region box at its tile: `World::debug_seat_player` (the page's debug seat, `LEGAIA_SEAT`), `World::seat_player_at_tile_rescued` (`LEGAIA_START_TILE`) and `World::seat_player_at_tile` (the drivers' and tests' mid-scene seat). Only a door arrival, `World::seat_player_on_arrival_tile`, keeps the box its destination's entry latched. A seat that kept the entry's box left the focus outside it, which lifts the crop, so a reproduction through either drew the whole map.

`CameraDistance::Far` is the interactive `play-window` default (1.35x retail's eye-back distance); `CameraDistance::Retail` is the pinned retail framing and the type's own `Default`. The wheel zoom and drag tilt pivot the pose about the **character's body** (`camera_frame::FOLLOW_PIVOT_LIFT` above the feet), not about retail's floor-level focus - which sits a tier under the feet in `town01` and would walk the character out of frame. The tilt clamp is widened to include the scene's own pitch, and both knobs at identity return the retail pose bit for bit.

## Every minigame must be leavable

A mode the player can enter has to be one the player can leave, on every host, or reaching it is a softlock. `SceneHost::drain_minigame_warp` states that invariant for its failure arms ("a script that armed a warp must never be left in a mode with no exit"), and it holds for the successful ones too.

Retail does not have one exit to port. Each of the five minigames quits through its own overlay's state machine: the slot cabinet's exit menu row, the duel's decided-match confirm, the arena's give-up arm. Some of those arms are ported - the cabinet's Triangle / Select cash-out picker and its quit row, and the duel cabinet's PAY OUT choice after a decided match, both end the visit through the return warp on both hosts - but each is a different control in a different state, and not every game's own exit is ported.

`World::poll_minigame_escape` is therefore an engine affordance rather than a port. Start leaves whichever minigame is live, through that game's own `exit_*` (so the cash-out / leg report / point bank match a deliberate exit), except on the Baka Fighter attract card, which reads Start as its own begin edge. It closes the mode-24 round trip (`World::minigame_return_warp`) when the entry came through a door warp. It lives in `World::tick`, so both hosts inherit it. Pinned by `engine-shell/tests/casino_floor_softlock.rs`, which enters each of the five the way the door warp does and asserts a pad press gets back out.
