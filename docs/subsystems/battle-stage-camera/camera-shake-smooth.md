# Battle camera: screen shake, the smooth camera and world scale

Part of [battle stage and camera](../battle-stage-camera.md): screen shake, the smooth battle camera enhancement and the 4x world scale.

## Screen shake

A screen shake moves the camera by a small random offset each frame. `FUN_801D9D30` jitters the
translation pair `0x800840B8/BC` by two LCG samples masked to `0xFFFFFF >> (0x15 − amplitude)`,
where the amplitude is `_DAT_8007B630`. That global has one retail non-zero writer: field-VM
opcode `0x4C` outer-nibble `8` sub-`4` (`[4C, 84, amplitude]`, arm `0x801E2134`, jump-table slot
`0x801CEF58`); the scene reset `FUN_8003A024` zeroes it. `FUN_801D9D30`'s only callers are the
field-family overlay's per-frame camera updaters (`0x801D1344` and siblings), so in retail the
shake is a field effect and no caller is resident during a fight.

The port models the opcode (`FieldCameraMotionHost::set_shake_amplitude` ->
`World::camera.shake_amplitude`) and steps the kernel from the shared battle camera, which holds
the same translation pair. The offset is kept beside the framing pose and not inside it, so a live
shake cannot stall a rate-clamped glide.

<a id="the-smooth-battle-camera-enhancement"></a>
## Smooth battle camera (enhancement)

The port draws the battle on every vsync by default. Retail's battle pass runs once a battle frame
and the frame then waits out its step ([the frame step](frame-step.md)), so the walker
`FUN_8002149C` moves the camera, and the anim tick `FUN_80047430` moves every body and its parts,
two to four vsyncs at a time: an entry sweep or a summon's fly-round draws 15 to 30 poses a second
and holds between them.

The setting is `WorldToggles::smooth_camera`, the same knob as the field's [smooth
camera](../cutscene/timeline-model.md#the-smooth-camera-enhancement); off under `pin_retail` /
`--retail`, and on the per-vsync battle cadence, where nothing holds. Both halves affect the
picture only, and one switch turns both off.

The battle draw runs **one battle frame behind** the simulation. A field glide knows its next pose
in advance, so the field draw leads. A battle camera does not: every pass re-arms its tween from
the live actor records ([the ease-out tween](camera-framing.md#the-tween-is-an-ease-out)),
so there is no pose to lead to.

### How a vsync is drawn

- `World::observe_battle_present`, at the end of every `World::tick`, keeps the state the last
  battle frame closed on beside the live one: the camera pose without its shake, each body's root
  (position and facing), each body's pose (`pose_frame`, translation and rotation per part), and
  each live effect node: every move-VM scene part (the summon creature's scene, the move-FX and
  action-FX scenes, the Mystic shield's, a stage module's) and every effect-pool child, by
  position and rotation.
- Each vsync draws the share of the frame already shown, `phase = (vsync -
  frame open) / span`, of the way from the old state to the live one. The vsync
  a frame opens on draws the frame before, whole; the live frame lands on the
  next frame's open. Angles move the short way round the 12-bit turn.
- The camera, every body's root and parts, and every effect node move on the one phase. A body the
  camera frames therefore holds still on screen as it does in retail, and an effect riding a body
  stays on it. The ground shadows, the weapon trails, the ghost push, the value readout's anchor,
  the grid cull and the screen-FX projection draw through the same drawn camera and roots. The
  shake stays the live one, at full strength.
- A party body that the camera passes through is left out of those vsyncs while a command is open
  (`World::battle_body_on_lens`; [example](case-notes.md#camera-through-a-party-member)).

### Parts that follow a body

The passes that hang off a body read the body's drawn state, not its live one, so each moves with
the body vsync by vsync:
- The **ground shadow** sits off the drawn root by the centroid of the pose the body draws, turned
  by the drawn facing (`World::battle_draw_shadow_offset`). Retail's draw takes the centroid of
  the pose it has just decoded, the one it draws (`FUN_80048A08` `0x80049034..0x8004914C`).
- The **value readout's anchor** is the readout trio carried back toward the frame before's
  (`World::battle_draw_readout_trio`). Retail anchors a numeral on the trio the previous pass
  stored, a frame behind its body; the carried trio keeps that frame's distance from the drawn
  body.
- The **numeral's rise** is carried back too. A numeral climbs its timer's step once a frame
  (`FUN_801DF6B8`), and the climb into the current draw (`DamagePopup::rise_step`, the step of the
  draw before) is taken back by the share of the frame still to show (`World::battle_draw_lag`),
  so it rises in a line. A numeral on its first draw has no climb and stands where it spawned. The
  square grows on the same phase: its half-extent and the minimum width the timer sets both read
  the carried timer (`battle_numerals::popup_value_cells_carried`), and the anchor keeps the drawn
  trio's fraction (the halved `Y` included) and the carried rise's own. On the frame whose own run
  reaches the resting row (the renderer's clamp at `0x801DFADC`) the carried anchor would rise
  through the clamp in the frame's first vsyncs and stand on the row for the rest, so that frame
  moves on a straight line from where it began to the row instead, between the anchors of its two ends
  (`battle_numerals::popup_value_cells_drawn`): retail, drawing once a frame, puts the numeral on
  the row in one frame and never short of it.
- Each **after-image ghost** is its ring slot carried back toward the slot one frame further back
  (`World::battle_ghost_carry`), so a ghost `depth` frames behind the live body trails the drawn
  one at the same distance. A ghost whose pose has a limb that jumped draws its slot's pose at the
  carried position; a ghost placed rather than moved draws its slot, and so do a body's ghosts on
  a frame the body lands (`World::battle_draw_landed`). Both hosts turn a ghost by its body's
  drawn facing.

The disc-gated `engine-session` test `art_end_jitter_disc` holds all three: it fights a card
save's formations with every member typing an art and checks every battle vsync for a shadow off
the drawn body, a numeral or ghost that jumps for one vsync (a track starts over where its body
lands, and a numeral reaching its resting row ends a climb), and an effect still carried on a
vsync every body lands with a cut. The jitter that the live state causes is described in the [case
notes](case-notes.md#art-end-jitter).

### Command surfaces

The round prompt and the command surfaces slide their pieces in and out by one step a battle pass
(`FUN_801D9BBC`), up to forty pixels at a time. `engine-ui::hud_present::HudPresent` carries each
piece of the placed HUD lists back toward the pass before by the same phase, plate and words
together, so it moves every vsync. Pieces are matched by the key byte of their draw runs. One that
opens, closes, changes its text length or jumps further than a glide steps draws where it is
stored, so a menu opens and a cursor moves on the vsync the pad asks for it; the slide itself ends
one battle frame later than stored. The action's own plates and the results windows carry the
phase in their seats instead (`battle_action_plaque_dy`).

### Effects

- An effect node is known by a handle the draw lists carry
  (`SummonPartDraw::node` / `RibbonDraw::node`: the part's index under its
  scene's key, `present::fx_node`; `EffectSprite::slot`: the pool slot). A
  node born this frame draws where it spawned; a node whose age falls under
  the same handle (a new child in a reused slot, a new scene in a reused
  list place) or whose identity changed draws live, and a node gone from the
  live frame is gone from the draw, so nothing lingers past retail's frame.
- A looping node draws its wrap at once. A spark that rises and drops back to its emitter steps
  steadily one way and then jumps the other, and drawn on the line between it would sweep back
  across its own path for a frame. A step that turns against the node's step the frame before and
  is at least twice as long plus `32` units is that jump (`present::is_wrap`), so the node lands;
  a bounce keeps its speed and still steps.
- The streak ribbon's anchors ride the same phase: each point of a cast arm's ribbon ring and of a
  landed projectile's bolts (`BattleState::cast_ribbons` / `flight_ribbons`, the trios
  `FUN_801E1D98` is handed) is a node of its own (`World::battle_ribbon_point_shift`), so a ribbon
  on a moving body or projectile stays on it. A ring whose trail or point count changed is a new
  ring and draws live. The move-FX streak's launch point and the clip-tag ribbon's seat are fixed
  for the effect's life, so the drawn camera alone carries them.

### Cuts and placements

- A cut draws its landing at once: a change of camera owner (the phase camera, a stage module's
  camera), a formation recentre, or a change of shot. Retail moves the camera with one routine,
  the walker `FUN_8002149C`, over the tween `FUN_801D829C` built: a cut is a tween that lands on
  its first pass, a glide one that leaves the rest of its way to go. `present::is_shot_change`
  therefore reads what the tween has left (`BattleCamera::tween_end`) beside the step's size. A cut
  lands every body with the camera, pose and all, and every effect node:
  the new shot opens on the bodies where they stand, with what rides them.
- A step of `480` angle units, `1800` TR units or `480` focus units (`present::CUT_*`) is a cut
  unless the tween still runs the same way for at least a quarter of the step: the camera's return
  from a wide summon shot opens on steps of `3900` TR units and glides.
- A step from half that size (`256`, `900`, `240`; `present::LANDED_CUT_*`) is a cut when it lands
  its tween and does not carry on the step before it. Anything smaller glides. A stage module's
  camera has no tween to read and goes by size alone. The sizes come from retail's camera
  recordings ([case notes](case-notes.md#cut-sizes)).
- A body moved `1024` units or turned `1024` in a frame was placed, not moved, and lands, pose and
  all; so does a body with any part that moved `512` units, root and pose together. The first
  frames of a battle draw live.
- The formation recentre is a cut. The action seed's `FUN_801EFE44` puts an Attack's target on the
  stage origin, adds one vector to every combatant in one pass (`867` units on map02's
  three-on-one) and adds the same shift onto the camera's focus pair, so the picture holds its
  composition while the world under it moves ([the seed
  recentre](../battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)). A
  step of at least `64` units that two bodies share to the unit is that recentre
  (`present::formation_shift`), and the camera and every body land on it.

### Rotations

- A part's rotation steps along the short arc between the two orientations
  (`present::slerp_pose_back`: quaternion interpolation of the `Rz·Ry·Rx` turn, written back on
  the 12-bit grid); its translation steps on the line. Only a part turned `1792` units or more
  (near a half turn, where the short arc may not be the turn the clip meant) draws its landed
  orientation, alone; its translation and the rest of the body still step.
- The short arc needs no Euler bookkeeping. `(x, y, z)` and `(x + 0x800, 0x800 - y, z + 0x800)`
  are the same turn, and the pose decoder's Euler-flip retry (`FUN_8004998C`, `battle_pose_blend`)
  crosses from one form to the other inside a blend, so a part can read half a turn on two axes
  between two frames while it has turned a few degrees. The turns that a per-axis step gets wrong
  are in the [case notes](case-notes.md#part-turns).

### What the draw leaves unchanged

- The draw-side reads are `World::battle_draw_pose`, `battle_draw_root`, `battle_draw_shift`,
  `battle_draw_root_i16`, `battle_draw_pose_frame`, `battle_draw_shadow_offset`,
  `battle_draw_readout_trio`, `battle_draw_lag`, `battle_ghost_carry`, `battle_fx_shift`,
  `battle_sprite_shift` and `battle_ribbon_point_shift`, and only the two hosts' draw paths and
  the shared draw kernels' `_drawn` entries take them (`effect_model_draws_drawn`,
  `weapon_trail_prims_drawn`, `cast_ribbon_prims_drawn`, `battle_ghost_draws`).
- The frame census counts what retail links from the live entries (`effect_model_draws`,
  `weapon_trail_prims`, `cast_ribbon_prims`, `battle_ghost_draws_live`): a ghost carried off its
  slot culls differently, and counted from the drawn list it re-dealt the frame steps and so the
  fight.
- The camera ghost pass, the tint pass's latch, the cast ribbon's `rand` deal and every rule keep
  `World::battle_cam_pose` and the actor records, so the fight, the frame cost and the `rand()`
  stream are unchanged. Off, every accessor returns the live value, bit for bit.

The measured effect on a Tactical Art is in the [case
notes](case-notes.md#smoothness-over-an-art).

### Delay

The 3D scene is shown a battle frame late, two to four vsyncs; the menus, the cursors and the pad
are not delayed. The action phase's plates (the actor and target plaques, the active-actor readout
bar, and their closing glides) and the results windows' rise are position glides and do not answer
the pad, so they draw on the same phase as the bodies they name (`LogLaunch::seat_dy_carried`,
`ActionHudClose::offset_carried`: each record keeps the `elapsed` before its last step) and land a
frame later than stored; carry `0` is the stored arithmetic.

A press shows in the menus on the vsync the faithful draw shows it; the camera's answer to it (the
framing turning to the next member as the ring opens) starts moving one vsync after the faithful
draw's jump and arrives one battle frame after it.

The near-camera ghost (a body drawn see-through as the camera closes on it) is decided on the live
pose: the decision is a simulation state the frame census counts, so it can turn a body to a ghost
up to a frame before the drawn camera reaches it.

<a id="the-4-world-scale"></a>
## 4× world scale

Battle bodies draw at four times their model size. The battle's base matrix `DAT_8007BF10` holds
`16384 * I` (GTE `4096` = 1.0, so a **4.0× uniform scale**) in every catalogued battle savestate
at every orbit angle. It is a base, not the composed rotation; the composed view matrix lives in
GTE scratch `0x1F8003C8`. The actor render `FUN_80048A08` multiplies that camera matrix per actor
(`FUN_8005B3A8(&DAT_1f8003c8, ...)` with the actor's `+0x24` rotation trio, GTE TR from the
actor's `+0x2C` view-translation trio). The actors and their stage translations therefore draw at
4× under the same camera. That is what makes the small battle meshes (party 134–284 units,
monsters 77–368) read at retail size against the deep translation: `256 * 4*370 / 7680` ≈ 49 px
for a 370-unit monster.

The 4× comes from the base matrix, not from the actor field `+0x78`, which
`FUN_8001ADA4` passes as `FUN_80043390`'s IR0 depth-cue argument
([`renderer.md`](../renderer.md)).

The port applies the scale to every battle draw class. The backdrop is registered as an ordinary
background actor (`FUN_800513F0` -> `FUN_80020de0` alloc), so the port lifts the arena and the
ground grid with the same `BATTLE_WORLD_SCALE = 4.0` (`PlayWindowApp::battle_stage_model`
natively, `BattleMesh::stage_positions` in the browser upload). The camera's translation trio is
authored in this scaled space: the far framing's `TR.z = 7680` is the eye distance to a formation
whose seats are `±800` before the scale. A draw class left at 1× would orbit at four times the
intended radius and sit `3 × seat` away from its actors, a fault invisible on a centred formation
at the far framing. Guard: `the_ground_under_an_actor_projects_under_the_actor` projects each
retail seat through both classes at every framing and requires the same pixel.

The scale belongs to the mode and not to the stage. `DAT_8007BF10` is a per-mode base matrix
([`renderer.md`](../renderer.md)), and the backdrop is one more actor drawn through it, so a fight
whose stage stream does not resolve still draws its actors and effects at 4× under the phase
camera. Both play hosts take the scale from one decision,
`legaia_engine_session::battle_fx::battle_world_scale`, and draw every battle through the phase
camera; a `SIM_PAIRS` row of the [host-drift gate](../../tooling/host-drift.md) pins the effect
layers to it.

The grid's `DPCS` ramp window is **not** scaled: it is keyed on view depth
`SZ`, and the scale is a model transform under a camera whose translation is
already in view units
([near colour and depth cue](background.md#near-colour-and-depth-cue)).
