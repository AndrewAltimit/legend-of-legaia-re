# World map: walk camera

Part of [the world map subsystem](../world-map.md): how the overworld's walk camera is composed,
the poses recorded on retail, the scene script that runs alongside it, and how the engine enters
an overworld scene.

<a id="walk-view-camera-retail-model-ram-pinned"></a>

## Walk camera

The overworld's walk camera is the **field zone camera**
([`camera_zone`](../../../crates/engine-field/src/camera_zone.rs)) with the kingdom's own region
records. The kingdom MAN's section-3 camera-region record is loaded into the parameter block at
`0x8007B606`, composed by `FUN_801DAB90` into the staging descriptor at `0x801F3580`, and eased
into the live globals by `FUN_801DB510`. On all three resident overworld states the live words
equal the staging descriptor:

| State | pitch | yaw | eye trio `0x800840B8` | `H` |
|---|---|---|---|---|
| `keikoku_chest_preload` (`map01`) | 370 | 0 | `(-69, 776, 8875)` | 368 |
| `sebucus_overworld_resident` (`map02`) | 360 | 0 | `(-71, 536, 9139)` | 368 |
| `karisto_overworld_resident` (`map03`) | 476 | 0 | `(-86, 406, 11041)` | 368 |

On each state the eye X is the composer's `-(depth >> 7)`, the block's `H` word is `0x170` = 368,
and the staging focus is the player. The composition is the field one:

```
screen = H * (R * (S*(v - focus)) + TR) / Ze     R = Rx(pitch) * Ry(yaw)
```

- `S`: the base matrix `DAT_8007BF10` is `24576 * I`, a **6.0x uniform world scale**
  (the battle sibling is `16384 * I` = 4x).
- `focus`: the player's world X/Z, stored negated in `_DAT_80089118/20`; focus Y
  (`_DAT_8008911C`) = 0.
- `TR`: the eye trio, which includes the per-region pitch, depth and the floor-height
  compensation of eye Y.

The camera has a separate pose for each region; it does not zoom a single pose. The
Sebucus and Karisto rows above are the compositions of two region records.

### Port

The engine runs the zone camera in both walkable modes (`camera::zone_camera_scene`). The
world-map arm of
[`camera_view::resolve_field_camera`](../../../crates/engine-world-views/src/camera_view.rs) gives
both hosts the pose as `FieldCameraFrame::WorldMapWalk` (the eye trio in retail GTE units, the 6x
scale applied as a world transform about the focus globals `0x80089118/20`).

Retail applies the scale in its rotation matrix, so the view builder's MVMVA of `-focus` scales
the world about the focus and not the player. The two coincide on a plain walk and differ where a
record moves the focus off the player, as the credits' `map01` walk-away does.

`camera_frame::world_map_walk_view` is the fallback pose for a world with no field terrain loaded.
Oracle: `crates/parity/tests/world_map_zone_camera_oracle.rs` enters each library overworld
state's scene, puts the player at the state's position and asserts the live pose and resolved
frame equal retail's words.

<a id="captured-walk-camera-trajectories"></a>

## Recorded camera poses

A state-poll probe recorded the camera over whole-game runs across all three kingdoms (`wmcam`
rows: rotation trio + H + the TR low halves, on change; `diff_wmcam` in
`scripts/pcsx-redux/autorun_state_poll.lua`,
[pcsx-redux-automation.md](../../tooling/pcsx-redux-automation.md)). Roll is `0` in every row, and
retail never yaws or rolls the camera in steady walk.

### Steady walk

With `H = 368` and yaw `0` the camera keeps one pose per kingdom and region:

| Scene | pitch | ty | tz | rows sampled |
|---|---|---|---|---|
| `map01` | 370 | 159..797 | two bands, about 7557..7600 and 8500..8900 | 501 |
| `map01` | 550 | 360..775 | 9013..9188 | 83 |
| `map02` | 360 | 334..536 | 9097..9139 | 153 |
| `map03` | 386 / 428 / 447 | 301..819 | 11009..11150 | 3 |

While pitch is constant, `ty` tracks the terrain under the focus and `tz` depends on the
region and not on the pitch. The Karisto state in the table above (pitch 476, tz 11041)
shares the `map03` tz band with a pitch above the walked samples.

### Changes between regions

Crossing a region boundary eases smoothly between two region records (about 150 ticks,
decelerating tail), e.g. `map01` `(370, ty 584, tz 8835)` -> `(550, 482, 9071)`. Two eases
captured far apart replay byte-identical TR trajectories, so the path depends on position. Eases
run with no pad input, and the captures show no player zoom input. Longer drifts hold pitch while
TR slides across a walked leg (`map02` pitch 300: ty 2342->1762, tz 8033->11713; pitch 400: tz
9064->11624).

### Entering a kingdom

Entering a kingdom animates `H` itself (336..892 against the walk value 368), with yaw
sweeping (-5467..3811, multi-turn) and pitch briefly negative (-287). The first arrival
in a kingdom also runs survey pans at `H = 368` outside the walk band (`map01` pitch up
to 700 with ty down to -2470; the `map03` arrival sweeps yaw -540..180).

On `map03`, between the Taiku and Son parts of the story, the camera looks straight down
from far away and closes in. The shot is the scene's own record `P2[9]`, the cruise after
the escape from Taiku, in three steps of op `0x45`:

| Site | Shot | Units |
|---|---|---|
| `+0xA7` | pitch `1024`, tz `32767`, `H` `760` | cut |
| `+0x185` | tz `3487`, `H` `176`, same pitch | eased over `950` |
| `+0x1A9` | yaw `1540`, pitch `240`, tz `27424`, `H` `768` | cut, then a drift over `240` |

A capture taken during the second step reads values between the two ends (tz `21854` with
`H` `543`).

<a id="the-scene-system-script-runs-on-the-overworld"></a>

## Scene script on the overworld

Each kingdom has a scene system script that runs every frame, as a town does (`P1[0]` of the MAN,
field-VM context `0xFB`). `map01`'s sets the visible tile window to `(-18, -12, 18, 32)`
(`46 24 EE F4 12 20`, the window every library `map01` state holds) and raises the
ambient-particle gate (`4C 30`), which puts fog over the continent
([`field-ambient-fx.md`](../field-ambient-fx.md#the-pool-on-the-kingdom-overworld)); `map02` and
`map03` raise and clear the gate on story flags. The engine's world-map frame arm steps the same
slice the field arm does (`World::step_field_frame_slice`).

<a id="boot-path-seeding"></a>

## Entering an overworld scene in the port

The engine recognises the overworld by its scene label, because it shares game mode `0x03` with
towns: [`is_world_map_scene`](../../../crates/engine-scene/src/scene.rs) accepts the three kingdom
`mapNN` labels. When a scene transition resolves to one,
[`SceneHost::tick`](../../../crates/engine-scene-host/src/scene_host.rs) routes it through
`SceneHost::enter_world_map_scene`: `enter_field_scene` (resources, walkability grid, player),
then the region-keyed encounter table from the scene's MAN, the typed entities, and the switch
into `SceneMode::WorldMap`. The `--world-map` window flag and `enter_world_map_live` call the same
routine.
