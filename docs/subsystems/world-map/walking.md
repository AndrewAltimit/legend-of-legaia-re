# World map: walking

Part of [the world map subsystem](../world-map.md): movement and encounters, walk speed and the
player's size, collision, the two halves of the first kingdom, and the direction conventions.

<a id="overworld-player-movement--region-keyed-encounters"></a>

## Movement and encounters

`tick_world_map` walks the player from the held d-pad (`World::step_world_map_locomotion`,
camera-relative, at the field controller's [speed](#overworld-walk-speed-and-clip)). On each
128-unit tile crossed (`World::live_world_map_tick`) it rolls the scene's region-keyed encounter
table (`World::set_world_map_regions`), the port of `FUN_801D9E1C`
([`region_encounter`](../../formats/encounter.md#engine-port-region-keyed-roll)): the player's
tile selects the first region whose AABB contains it, the region's rate increment depletes a step
counter, and a `<= 0` counter rolls a formation from the region's `[base, base + count)` slice.
The latched formation (`WorldMapState::pending_encounter`) resolves in the same tick into a
`SceneMode::WorldMap -> SceneMode::Battle` transition that returns to the overworld.

### Effects of each step

Walking has the same side effects on the overworld as in a town, because the frame driver
`FUN_801D1344` calls the field overlay's walk tick `FUN_801D0B90` (`jal` at `0x801D16EC`) there
too:

- The walk-regen passives restore.
- The **Incense** window (`_DAT_8007B600`) drains. While it is open the region roll is skipped
  (the Incense test at `0x801DA174`; the step counter does not move), and reaching zero shows the
  wear-off notice.

The tick, the driver, the region roll and the notice handler are byte-identical to the PROT 0897
image in the `sebucus_overworld_resident` state. Port: `World::tick_world_map` runs the same fill
(`walk_regen_steps`, incremented on a committed step), `World::tick_field_walk_regen`,
`World::tick_incense_notice` and the Incense gate in `World::live_world_map_tick`
([field-menu.md](../field-menu/items.md#command-sub-flows-use--throw-out--arrange)).

### Diagonal movement

A diagonal walks the full step on each axis, so it is faster than a straight walk. The field
controller's diagonal cut (`speed -= speed >> 2`) is gated on the camera block's mode nibble
(`0x8007B607 >> 4 == 4`, `0x801D05EC..0x801D0614`), and every kingdom camera record holds mode `1`
(`0x8007B607 = 0x10` on the `map01`, `map02` and `map03` library states). A retail `map01` walk
film with Up+Right held steps `(+10, +10)` every three vsyncs. `step_world_map_locomotion` reads
the same published mode byte as the field walk (`CameraWorld::set_camera_mode_byte`), and runs the
controller's terrain slow too (`0x801D05B8..0x801D05E8`). It records the heading into the actor's
`render_26` field, the same field the field path stores.

### Cutscene camera

While a cutscene timeline that set op-`0x45` camera params is running on the overworld, the walk
cameras are off and the hosts render the cutscene GTE camera that the field prologue scenes use
(`compute_scene_camera`'s cutscene branch;
[`cutscene/timeline-port.md`](../cutscene/timeline-port.md)). The player / entity marker overlay
is hidden while it runs. A record with no camera ops keeps the walk camera. The first use is the
[flight over Rim Elm](case-notes.md#flight-over-rim-elm).

<a id="overworld-walk-speed-and-clip"></a>

## Walk speed and player size

On the overworld the player walks more slowly than in a town and is drawn at three quarters of the
town size. The frame pump `FUN_801D1344` and pad controller `FUN_801D01B0` are the field
overlay's, and two inputs differ:

- **`+0x72 = 0xC00`.** Each kingdom's entry script (`P1[0]`) opens with `CC F8 40 00 0C 00 00`, op
  `4C` nibble-4 sub-0 aimed at the player. The word is both the speed multiplier the pad step uses
  and the render scale the animated renderer `FUN_8001B964` applies (`0x8001BA6C..0x8001BAA4`).
  Every retail overworld state holds `0xC00`; a town holds `0x1000`.
- **`_DAT_8007B6A8 = 1`.** The per-scene MAN flag (the save-allow byte) is set on the three
  kingdom maps only. The pad step's base-step selector then uses the slow step `5` and skips the
  run test.

The same flag selects the walk animation. While a direction is held the pad step stores the
scene-sentinel clip base `99`, which the settle `FUN_801D1BA0` turns into clip `leader + 1` bound
from the **scene** bank: body `leader` of the kingdom's own ANM bundle
([`world-map-overlay.md`](../../formats/world-map-overlay.md#per-kingdom-clip-inventory)).
Standing stores the idle base `2`, the party-bank idle.

The step is `(5 * 0xC00) >> 12 = 3` units times the frame's own step `DAT_1F800393`
(`0x801D0564..0x801D05C4`). At step `3` the 2-unit stepper rounds the `9` up to `10`: captured tile
crossings on `map01` are `130` units every `39` vsyncs, against a town's `128` every `16`. On an
open stretch where the frame fits two vsyncs the player walks `6` units a frame, a tenth slower
(`map01` north of the izumi spring on Mednafen: `30` units every `10` vsyncs).

### Port of the walk

The world-map tick runs the controller's pieces: the base-step selector (`World::field_base_step`,
reading `_DAT_8007B6A8` as `World::party.scene_save_allowed`), the clip-base store, the settle's
clip tail, the system channel's idle store and the clip advance into the player's `pose_frame`.
Both hosts draw the player at `World::player_render_scale`. Pin:
`engine-scene-host/tests/world_map_player_anim_disc.rs` (130 units over 39 ticks).

The port ticks once per vsync. At `dt = 1` the 3-unit step would round up to `4` every tick, 20%
faster than retail's `10` every three vsyncs. The overworld walk therefore computes the step for
one retail frame at `dt = 3` (`WORLD_MAP_FRAME_STEP`), rounds it to whole 2-unit sub-steps, and
spreads it over three ticks through a carry (`WorldMapState::walk_carry`, cleared on release):
`2, 4, 4` units. A town needs no carry (`8` walk, `12` run at `0x1000` are whole sub-steps). The
walk clip needs no correction, because `FUN_800204F8` multiplies its cursor step by the same
`DAT_1F800393`.

The port spreads the step by default (`WorldToggles::smooth_walk`). The retail-faithful
mode commits the whole step on the first tick of the frame, for the vsyncs that frame runs (`6`
units at two, `10` at three), as retail does, so the
player has taken the frame's full step when he stops on a trigger tile or rolls an
encounter (`map01` walk films: the vozz crossing at `z 11654`, a fight rolled at
`z 3328`, both on retail's vsync). In that mode the press that starts a walk also
reaches the controller two vsyncs late
([field-locomotion](../field-locomotion/frame-law.md#when-the-game-sees-a-press)).

### Hiding and resizing the player

Cutscenes hide the player with the same word: `FUN_8001B964` returns before drawing an
actor whose `+0x72` is `0` (`0x8001B9A0`). The branch goes to the routine's shadow tail,
so a hidden actor still casts its drop shadow. The disc's cutscene and talk scripts use
`CC F8 40 00 00 00 00` to hide the player and `CC F8 40 00 10 00 00` to restore him. A
few use tick-counted ramps (`CC F8 40 00 10 64 00`, back to full size over 100 frames).

`FUN_8003C83C` resolves `0xF8` to the live player whichever script issues the op; the port routes
it the same way from every runner (`field_step_routed`). A tick-counted form installs a kind-2
slot of the generic ramp pool (`FUN_8003C5F0`), which `World::tick_player_scale_ramp` interpolates
each frame; scene entry clears it. A `0` word is `World::player_hidden` and `player_render_scale`
is `0.0`: the posed mesh collapses on both hosts and the drop shadow stays.

<a id="overworld-collision--walkability"></a>

## Collision

The overworld uses the field's wall grid. The controller is the field locomotion integrator
`FUN_801D01B0`, colliding through `FUN_801CFE4C` against the per-scene walkability grid at
`*(_DAT_1F8003EC) + 0x4000` ([`field-locomotion.md`](../field-locomotion.md)). The kingdom scenes
carry real wall data there: the `.MAP`'s `+0x4000..+0x8000` region holds thousands of wall
sub-cells (high-nibble bits: `map01` about 7968, `map02` about 2283, `map03` about 3837). The
engine loads it through [`Scene::field_collision_grid`](../../../crates/engine-scene/src/scene.rs)
and steps the player through `World::advance_with_collision`, as in the field.

The world-map capture's copy of `FUN_801CFE4C` matches the field overlay's across all 217
instructions (`overlay_0897_801cfe4c.txt`, `overlay_world_map_top_801cfe4c.txt`), and the probe
offset tables it indexes (`DAT_801F21B4`, `DAT_801F2214`) are overlay 0897 data. `FUN_801D01B0`
commits its axis steps in **2-unit** increments (`addiu v0, v0, 0x2` / `-0x2` on the actor's
`+0x14` / `+0x18`; `overlay_world_map_walk_801d01b0.txt`), so a faster walk takes more sub-steps
per frame, each probing again at the same 47-48 unit reach.

### Sliding along walls

A direction held into a wall slides the player along it. The controller runs the remapped pad mask
through the wall-slide resolver `FUN_80046494` before anything reads it (`jal 0x80046494` at
`0x801D03EC` in `overlay_world_map_walk_801d01b0.txt`), on the overworld as in the field ([wall
slide](../field-locomotion/per-frame-flow.md#wall-slide-resolution-fun_80046494)): a cardinal held
into a wall gains the perpendicular bit of the open side. `World::step_world_map_locomotion`
resolves the mask the same way.

In a retail film of `map03_field_door_hop` with Left held into a ridge, the player
slides down-left for two frames (`x -20`, `z -20`) and walks on west. The engine's film
stays within two units of retail's path on both legs of a Left-then-Down walk.

<a id="the-overworld-is-not-one-walk-component"></a>

## Two halves of the first kingdom

`map01`'s walls split the kingdom into **two** separate walkable areas, joined only through the
scene `suimon`. Flooding the grid from Rim Elm's arrival tile `(96, 25)` reaches roughly 850 tiles
and none of the six `keikoku` (Ravine) mouths. At least four 64-unit wall sub-cells separate the
areas everywhere, the thinnest crossing near world `(7584, 7584..7776)`.

`map01` `P2[18]`, fired by the kind-1 gate-1 trigger tiles `(55, 62)` and `(56, 61)` on the
northern side, changes scene to `suimon`. `suimon`'s records `0`/`1` return to `map01` tile
`(54, 61)` on the northern side; its record `2` returns to `map01` tile `(59, 61)` on the
**southern** one. Every `keikoku` mouth (`map01` `P2[21/23/25/27]`, tiles `(53, 93)`, `(53, 94)`,
`(64, 68)`, `(77, 69)`, `(81, 82)`, `(81, 83)`) is on the southern side. The chapter-1 route to
the Ravine is therefore `map01 -> suimon -> map01 -> keikoku`.

Neither `suimon` record has a spawn condition. The `keikoku` records are gated
`C1 = 0x193` (blocked *after* the Ravine is cleared), and the mist-wall records
`34`/`35`/`36` are gated `C1 = 0x482`.

### Flag `0x27B` and the sluice gates

`suimon` is a sluice-gate puzzle, and its state decides which of its chambers the
crossing enters. `map01` `P2[18]` has two `0x3F` ops: a `SysFlag.Test 0x27B` at bytecode
`+0x0E` branches to `+0x2D` when the flag is set, and the two branches name the same
scene at different entry tiles:

| `0x27B` | Entry tile | Reach inside `suimon` |
|---|---|---|
| clear | `(0x44, 0x2C)` = `(68, 44)` | a few thousand sub-cells, and none of record `2`'s twenty southern-door tiles |
| set | `(0x15, 0x54)` = `(21, 84)` | the whole scene and all twenty |

With `0x27B` clear the crossing is a dead end. `suimon`'s own entry script `P1[0]` sets the flag.

[`man_field_scripts::partition2_scene_changes`](../../../crates/engine-field/src/man_field_scripts/scene_triggers.rs)
recovers the second branch. It treats two branches as different when any part of the
destination differs, not only the name. A post-event variant differs by name (`dolk` ->
`dolk2`), and a passage with two ends names one scene twice with different arrival
tiles.

<a id="camera-relative-movement-remap"></a>

## Pad directions and the camera

The held d-pad is remapped through the camera so "screen up" walks toward the
top of the screen. Retail's remap is `FUN_800467E8`
([axis convention](#overworld-axis-convention)).
`World::world_map_camera_relative_bits(azimuth, sx, sy)` rotates the screen
delta into world space. The native `play-window` feeds one controller azimuth
to both the camera and the remap.

The kingdom pack is drawn at raw retail Y-down coordinates, and the world-map cameras compose a
single world Y-negation (the field render's frame). The top-view debug camera
([`window::world_map_camera_mvp`](../../../crates/engine-render/src/window.rs),
`eye = center + (d cos a, +0.7d, d sin a)`) frames the negated Y range from positive Y.

<a id="overworld-axis-convention"></a>

## Axis convention

In retail, Up walks world `Z+` and Right walks world `X+` at rotation `0`. Two routines fix this.

### Pad remap

`FUN_800467E8`, the pad remap, rotates by whole 45-degree steps around a compass turning from `+Z`
toward `+X`; it uses no trigonometry. It looks the held direction nibble (`pad & 0xF000`) up in
the eight-entry table at `DAT_800766FC`, adds the integer octant count at `gp + 0x2D8`, masks to
`& 7`, and writes the ring entry back over the pad's direction bits. A rotation count of `0` is
the identity.

| ring index | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| pad bits | `0x1000` | `0x3000` | `0x2000` | `0x6000` | `0x4000` | `0xC000` | `0x8000` | `0x9000` |
| world dir | Z+ | Z+X+ | X+ | X+Z− | Z− | Z−X− | X− | X−Z+ |

### Step per direction

`FUN_801D01B0` consumes the remapped bits and steps one axis per bit, each arm gated on
`FUN_801CFE4C(dir)`:

| bit | probe `dir` | store | world |
|---|---|---|---|
| `0x1000` | `2` | `actor[+0x18] += 2` | Z+ |
| `0x4000` | `0` | `actor[+0x18] -= 2` | Z− |
| `0x2000` | `3` | `actor[+0x14] += 2` | X+ |
| `0x8000` | `1` | `actor[+0x14] -= 2` | X− |

Those are the raw PSX d-pad bit positions, and `World::advance_with_collision` is the port of this
table. The routine also writes the facing angle `actor[+0x26]` from the ring index as
`((index + 4) & 7) * 0x200`, so retail's heading `0` is world **Z-**. The engine's `render_26`
puts `0` at world **Z+** and compensates at the animation-sector lookup
(`(render_26 + 0x800) & 0xFFF`).

### Port

Retail's yaw-`0` walk camera is a GTE `Rx(pitch)` frame looking down `+Z`, so screen-up is `+Z`
and screen-right is `+X`, and the port uses the same frame. `world_map_camera_relative_bits` at
azimuth `0` is the identity, and non-zero azimuths apply a plain rotation (screen-up -> world
`(-sin a, cos a)`, screen-right -> `(cos a, sin a)`, determinant `+1`).

Locomotion never runs under the top-view debug camera
(`step_world_map_locomotion` early-returns in top view), which frames azimuth
`0` from `+X` with a reflected screen frame; a mover under that camera would
need its own remap.

Two tests pin this. `crates/engine-shell/tests/world_map_camera_remap.rs` projects the chosen
world direction through the walk-view composition for every azimuth, and fails on a single-axis
sign flip because a reflection and a rotation project differently.
`crates/engine-core/tests/world_map_axis_convention.rs` pins the bit-to-axis table above, that the
mover follows the remap, and the frame's handedness (`Up x Right = -1` in world XZ at every
azimuth).
