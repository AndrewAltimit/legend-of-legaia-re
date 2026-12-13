# World map: the walk-view camera

Part of [the world map subsystem](../world-map.md): the walk-view camera, its captured trajectories, the scene system script and boot seeding.

## Walk-view camera (retail model, RAM-pinned)

The walk camera is the **field zone camera**
([`camera_zone`](../../../crates/engine-field/src/camera_zone.rs)): the kingdom
MAN's section-3 camera-region record loaded into the parameter block at
`0x8007B606`, composed by `FUN_801DAB90` into the staging descriptor at
`0x801F3580`, and eased into the live globals by `FUN_801DB510`. On all three
resident overworld states the live words equal the staging descriptor:

| State | pitch | yaw | eye trio `0x800840B8` | `H` |
|---|---|---|---|---|
| `keikoku_chest_preload` (`map01`) | 370 | 0 | `(-69, 776, 8875)` | 368 |
| `sebucus_overworld_resident` (`map02`) | 360 | 0 | `(-71, 536, 9139)` | 368 |
| `karisto_overworld_resident` (`map03`) | 476 | 0 | `(-86, 406, 11041)` | 368 |

The eye X on each is the composer's `-(depth >> 7)`, the block's `H` word is
`0x170` = 368, and the staging focus is the player. The composition is the
field one:

```
screen = H * (R * (S*(v - focus)) + TR) / Ze     R = Rx(pitch) * Ry(yaw)
```

- `S`: the base matrix `DAT_8007BF10` holds `24576 * I` - a **6.0x uniform
  world scale** (the battle sibling holds `16384 * I` = 4x).
- `focus`: the player's world X/Z - `_DAT_80089118/20` hold its negation;
  focus Y (`_DAT_8008911C`) = 0.
- `TR`: the eye trio, carrying the per-region pitch, depth and the
  floor-height compensation of eye Y.

It is not a single pose sliding on a zoom: the Sebucus and Karisto rows above
are two region records' compositions.

**Port.** The engine runs the zone camera in both walkable modes
(`camera::zone_camera_scene`).
[`camera_view::resolve_field_camera`](../../../crates/engine-world-views/src/camera_view.rs)'s
world-map arm hands both hosts the pose as `FieldCameraFrame::WorldMapWalk`
(the eye trio in retail GTE units, the 6x scale applied as a world transform
about the focus globals `0x80089118/20`). The scale rides retail's rotation
matrix, so the view builder's MVMVA of `-focus` scales the world about the
focus, not the player: the two coincide on a plain walk and part where a
record moves the focus off the player, as the credits' `map01` walk-away
does. `camera_frame::world_map_walk_view` is the fallback pose for
a world with no field terrain loaded. Oracle:
`crates/parity/tests/world_map_zone_camera_oracle.rs` enters each
library overworld state's scene, seats the player on the state's position and
asserts the live pose and resolved frame equal retail's words.

### Captured walk-camera trajectories

The state-poll probe streams the camera tuple on the overworld (`wmcam` rows:
rotation trio + H + the TR low halves, on change; `diff_wmcam` in
`scripts/pcsx-redux/autorun_state_poll.lua`,
[pcsx-redux-automation.md](../../tooling/pcsx-redux-automation.md)). Whole-game
runs across all three kingdoms show these regimes (roll is `0` in every row):

**Steady walk** (`H = 368`, yaw `0`). The camera holds a per-kingdom,
per-region pose:

| Scene | pitch | ty | tz | rows sampled |
|---|---|---|---|---|
| `map01` | 370 | 159..797 | two bands, about 7557..7600 and 8500..8900 | 501 |
| `map01` | 550 | 360..775 | 9013..9188 | 83 |
| `map02` | 360 | 334..536 | 9097..9139 | 153 |
| `map03` | 386 / 428 / 447 | 301..819 | 11009..11150 | 3 |

At a held pitch, `ty` tracks the terrain under the focus and `tz` is
region-dependent. `tz` is not a function of pitch. The Karisto state in the
table above (pitch 476, tz 11041) shares the `map03` tz band with a pitch
above the walked samples.

**Pose eases.** Crossing a region boundary runs a smooth ease (about 150
ticks, decelerating tail) between two region records - e.g. `map01`
`(370, ty 584, tz 8835)` -> `(550, 482, 9071)`. Two eases captured far apart
replay byte-identical TR trajectories, so the path is position-keyed. Eases
run with no pad input; the captures show no player zoom input. Longer drifts
hold pitch while TR slides across a walked leg (`map02` pitch 300: ty
2342->1762, tz 8033->11713; pitch 400: tz 9064->11624).

**Entry swoop.** (Re)entering a kingdom animates `H` itself (336..892 against
the walk value 368), with yaw sweeping (-5467..3811, multi-turn) and pitch
transiently negative (-287). First arrivals also run survey pans at `H = 368`
outside the walk band (`map01` pitch up to 700 with ty down to -2470; the
`map03` arrival sweeps yaw -540..180).

**Straight-down far view** (`map03`, between the taiku and son story beats):
pitch 1024, `tx = ty = 0`, tz easing 32767->21854 with `H` animating
760->543, then a held `(H 768, yaw 1540, pitch 240, tz 27424)` pose. A
scripted cinematic regime; its mechanism is not attributed.

Retail never yaws or rolls the walk camera in steady walk.

## The scene system script runs on the overworld

Each kingdom MAN carries a scene system script (`P1[0]`, field-VM context
`0xFB`), stepped on the overworld as in a town. `map01`'s sets the visible
tile window to `(-18, -12, 18, 32)` (`46 24 EE F4 12 20`, the window every
library `map01` state holds) and raises the ambient-particle gate (`4C 30`),
which puts fog over the continent
([`field-ambient-fx.md`](../field-ambient-fx.md#the-pool-on-the-kingdom-overworld));
`map02` and `map03` raise and clear the gate behind flag fences. The engine's
world-map frame arm steps the same slice the field arm does
(`World::step_field_frame_slice`).

## Boot-path seeding

The overworld shares game mode `0x03` with towns, so retail distinguishes it
by the loaded scene; the engine uses
[`is_world_map_scene`](../../../crates/engine-scene/src/scene.rs) (the three
kingdom `mapNN` labels). When a scene transition resolves to an overworld
scene, [`SceneHost::tick`](../../../crates/engine-scene-host/src/scene_host.rs) routes it
through `SceneHost::enter_world_map_scene`: `enter_field_scene` (resources,
walkability grid, player), then the region-keyed encounter table from the
scene's MAN, the typed entities, and the switch into `SceneMode::WorldMap`.
The `--world-map` window flag and `enter_world_map_live` call the same
routine.
