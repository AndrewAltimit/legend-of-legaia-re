# Battle camera: screen shake, the smooth camera and world scale

Part of [battle stage and camera](../battle-stage-camera.md): screen shake, the smooth battle camera enhancement and the 4x world scale.

## Screen shake

`FUN_801D9D30` jitters the translation pair `0x800840B8/BC` by two LCG samples
masked to `0xFFFFFF >> (0x15 − amplitude)`, where the amplitude is
`_DAT_8007B630`. That global has one retail non-zero writer: field-VM opcode
`0x4C` outer-nibble `8` sub-`4` (`[4C, 84, amplitude]`, arm `0x801E2134`,
jump-table slot `0x801CEF58`); the scene reset `FUN_8003A024` zeroes it.
`FUN_801D9D30`'s only callers are the field-family overlay's per-frame camera
updaters (`0x801D1344` and siblings), so in retail the shake is a field effect
and no caller is resident during a fight.

The port models the opcode (`FieldCameraMotionHost::set_shake_amplitude` ->
`World::camera.shake_amplitude`) and steps the kernel from the shared battle
camera, which owns the same translation pair. The offset is held beside the
framing pose rather than inside it, so a live shake cannot stall a rate-clamped
glide.

## The smooth battle camera (enhancement)

The battle pass runs once a battle frame and the frame then waits out its step
([the frame step](frame-step.md)), so the walker `FUN_8002149C` moves the
camera, and the anim tick `FUN_80047430` moves every body and its parts, two to
four vsyncs at a time: an entry sweep or a summon's fly-round draws 15 to 30
poses a second and holds between them. The port's default draws every vsync
(`WorldToggles::smooth_camera`, the same knob as the field's
[smooth camera](../cutscene/timeline-model.md#the-smooth-camera-enhancement); off under
`pin_retail` / `--retail`, and on the per-vsync battle cadence, where nothing
holds). It is one knob rather than a battle twin because it makes one promise,
a camera drawn every vsync along the path retail steps, and both halves are
presentation-only with retail one switch away; the battle half's delay is a
property of how it keeps that promise, not a separate choice to make.

A field glide knows its next pose in advance, so the field draw leads. A battle
camera does not: every pass re-arms its tween from the live actor records
([the tween is an ease-out](camera-framing.md#the-tween-is-an-ease-out)), so there is no pose to
lead to. The battle draw therefore runs **one battle frame behind**:

- `World::observe_battle_present`, at the end of every `World::tick`, keeps the
  state the last battle frame closed on beside the live one: the camera pose
  without its shake, each body's root (position and facing), each body's pose
  (`pose_frame`, translation and rotation per part), and each live effect
  node: every move-VM scene part (the summon creature's scene, the move-FX and
  action-FX scenes, the Mystic shield's, a stage module's) and every
  effect-pool child, by position and rotation.
- Each vsync draws the share of the frame already shown, `phase = (vsync -
  frame open) / span`, of the way from the old state to the live one. The vsync
  a frame opens on draws the frame before, whole; the live frame lands on the
  next frame's open. Angles move the short way round the 12-bit turn.
- The camera, every body's root and parts, and every effect node move on the
  one phase, so a body the camera frames holds still on screen as it does in
  retail, and an effect riding a body stays on it: a summon's invoke burst
  holds on the caster's raised fist, where with the effects drawn live its
  rays' centre slid off the fist by up to a frame of the camera's dolly. The
  ground shadows, the weapon trails, the ghost push, the value readout's
  anchor, the grid cull and the screen-FX projection draw through the same
  drawn camera and roots. The shake stays the live one, so it keeps its bite.
- A party body the carried lens passes through is left out of those vsyncs
  while a command is open (`World::battle_body_on_lens`). Confirming a spell
  that asks for a target turns the command shot half round in four battle
  frames, and the line between the two shots crosses the seat beside the
  caster. Retail takes the same turn and draws only its stored poses, none of
  them inside the body (filmed from `gaza2_card_first_menu`: yaw `2288`,
  `2741`, `3194`, `3647`, `4096`).
- The passes that hang off a body read the body's drawn state, not its live
  one, so each moves with the body vsync by vsync. Read live, each stood
  still for a frame and jumped while the body glided, and at the end of an
  art, where the last strike's reaction, the numerals, the after-images and
  the return all move at once, that read as the meshes and the damage number
  jittering:
  - The **ground shadow** sits off the drawn root by the centroid of the pose
    the body draws, turned by the drawn facing
    (`World::battle_draw_shadow_offset`). Retail's draw takes the centroid of
    the pose it has just decoded, the one it draws (`FUN_80048A08`
    `0x80049034..0x8004914C`). Off the live pose, a clip that re-centres its
    body on the node (a knocked-down monster standing up: the root steps one
    way and the centroid the other while the body stays put) threw the disc
    off the body by the whole step on the vsync the frame opened, and walked
    it back across the frame.
  - The **value readout's anchor** is the readout trio carried back toward
    the frame before's (`World::battle_draw_readout_trio`). Retail anchors a
    numeral on the trio the previous pass stored, a frame behind its body; the
    carried trio keeps that frame's distance from the drawn body. Its height
    is the pose centroid's, so a hit reaction bobbed a numeral by up to `160`
    units in one vsync and held it there for the frame.
  - The **numeral's rise** is carried back too: a numeral climbs its timer's
    step once a frame (`FUN_801DF6B8`), and the climb into the current draw
    (`DamagePopup::rise_step`, the step of the draw before) is taken back by
    the share of the frame still to show (`World::battle_draw_lag`), so it
    rises in a line rather than in stairs. A numeral on its first draw has no
    climb and stands where it spawned. The square grows on the same phase:
    its half-extent and the minimum width the timer sets both read the
    carried timer (`battle_numerals::popup_value_cells_carried`), and the
    anchor keeps the drawn trio's fraction (the halved `Y` included) and the
    carried rise's own: rounded to whole view units, a fast-moving body's
    numeral stepped `1`, `3`, `1` pixels where it glides at `2`. On the
    frame whose own run reaches the resting row (the renderer's clamp at
    `0x801DFADC`) the carried anchor would rise through the clamp in the
    frame's first vsyncs and stand on the row for the rest, so that frame
    moves on a straight line from where it began to the row instead
    (`battle_numerals::popup_value_cells_drawn`): retail, drawing once a
    frame, puts the numeral on the row in one frame and never short of it.
  - Each **after-image ghost** is its ring slot carried back toward the slot
    one frame further back (`World::battle_ghost_carry`), so a ghost `depth`
    frames behind the live body trails the drawn one at the same distance. A
    ghost whose pose has a limb that jumped draws its slot's pose at the
    carried position; a ghost placed rather than moved draws its slot, and
    so do a body's ghosts on a frame the body lands
    (`World::battle_draw_landed`). Both hosts turn a ghost by its body's
    drawn facing.

  The disc-gated `engine-session` test `art_end_jitter_disc` holds all
  three: it fights a card save's formations with every member typing an
  art and checks every battle vsync for a shadow off the drawn body, a
  numeral or ghost that jumps for one vsync (a track starts over where its
  body lands, and a numeral reaching its resting row ends a climb), and an
  effect still carried on a vsync every body lands with a cut.
- An effect node is known by a handle the draw lists carry
  (`SummonPartDraw::node` / `RibbonDraw::node`: the part's index under its
  scene's key, `present::fx_node`; `EffectSprite::slot`: the pool slot). A
  node born this frame draws where it spawned; a node whose age falls under
  the same handle (a new child in a reused slot, a new scene in a reused
  list place) or whose identity changed draws live, and a node gone from the
  live frame is gone from the draw, so nothing lingers past retail's frame.
- A looping node draws its wrap at once. A spark that rises and drops back to
  its emitter steps steadily one way and then jumps the other, and drawn on
  the line between it would sweep back across its own path for a frame. A
  step that turns against the node's step the frame before and is at least
  twice as long plus `32` units is that jump (`present::is_wrap`), so the
  node lands; a bounce keeps its speed and still steps.
- The streak ribbon's anchors ride the same phase: each point of a cast
  arm's ribbon ring and of a landed projectile's bolts
  (`BattleState::cast_ribbons` / `flight_ribbons`, the trios `FUN_801E1D98`
  is handed) is a node of its own (`World::battle_ribbon_point_shift`), so a
  ribbon on a moving body or projectile stays on it. A ring whose trail or
  point count changed is a new ring and draws live. The move-FX streak's
  launch point and the clip-tag ribbon's seat are fixed for the effect's
  life, so the drawn camera alone carries them.
- A cut draws its landing at once: a change of camera owner (the phase camera,
  a stage module's camera), or a step of `480` angle units, `1800` TR units or
  `480` focus units in one frame (`present::CUT_*`). Across the film sets the
  ease-out's opening steps run under about `450` angle units, and the cast
  modules' cuts from `512` up. A cut lands every body with the camera, pose
  and all, and every effect node: the new shot opens on the bodies where
  they stand, with what rides them.
- A step under those sizes glides. The retail film set's camera recordings
  bear this out: of `133` retail steps between half and all of the cut
  size, `122` carry on as a glide on the next pass (same direction, at
  least a third the length); in arts fights the engine's own such steps
  are all ease-out openings or a linear walk's steps, none a jump to a
  camera at rest. The `11` retail steps that stop dead after them cannot
  be told from a glide's first step on the pass they are drawn, so they
  glide for a frame.
- A body moved `1024` units or turned `1024` in a frame was placed, not
  moved, and lands, pose and all; so does a body with any part that moved
  `512` units, root and pose together. The first frames of a battle draw
  live.
- The formation recentre is a cut. The action seed's `FUN_801EFE44` puts
  an Attack's target on the stage origin, adds one vector to every
  combatant in one pass (`867` units on map02's three-on-one) and adds the
  same shift onto the camera's focus pair, so the picture holds its
  composition while the world under it moves
  ([the seed recentre](../battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)).
  A step of at least `64` units that two bodies share to the unit is that
  recentre (`present::formation_shift`), and the camera and every body land
  on it. Drawn on the line, the formation slid across the floor for a frame
  while the camera stepped on the line between two focuses `800` units
  apart; landing the bodies alone drew the new ground under the old camera,
  the attacker off the edge of the shot.
- A part's rotation steps along the short arc between the two orientations
  (`present::slerp_pose_back`: quaternion interpolation of the `Rz·Ry·Rx`
  turn, written back on the 12-bit grid); its translation steps on the line.
  An art chain throws the body through a quarter turn between one clip's last
  frame and the next clip's first (Vahn's root part turns about `1100` units
  from clip `15` to clip `14`), and spin kicks turn a hand up to `1730` units
  a frame inside a clip. Stepped per Euler axis, every such turn past `1024`
  landed the whole body while its root still stepped, so the drawn body was
  the new pose at the old spot for a vsync, `130` units off the place
  either frame stood. Only a part turned `1792` units or more (near a half
  turn, where the short arc may not be the turn the clip meant) draws its
  landed orientation, alone; its translation and the rest of the body still
  step.
- The short arc needs no Euler bookkeeping. `(x, y, z)` and `(x + 0x800,
  0x800 - y, z + 0x800)` are the same turn, and the pose decoder's Euler-flip
  retry (`FUN_8004998C`, `battle_pose_blend`) crosses from one form to the
  other inside a blend, so a part can read half a turn on two axes between two
  frames while it has turned a few degrees. Read per axis, Vahn's flinch
  (clip `2`) crossed the snap on one part every keyframe: that part drew its
  landing for a vsync while the body trailed a frame behind, a jerk of
  up to `67` degrees in one vsync followed by a hold.
- It is presentation-only. The draw-side reads are `World::battle_draw_pose`,
  `battle_draw_root`, `battle_draw_shift`, `battle_draw_root_i16`,
  `battle_draw_pose_frame`, `battle_draw_shadow_offset`,
  `battle_draw_readout_trio`, `battle_draw_lag`, `battle_ghost_carry`,
  `battle_fx_shift`, `battle_sprite_shift` and `battle_ribbon_point_shift`,
  and only the two hosts' draw paths and the shared draw kernels' `_drawn`
  entries take them (`effect_model_draws_drawn`, `weapon_trail_prims_drawn`,
  `cast_ribbon_prims_drawn`, `battle_ghost_draws`). The frame census counts
  what retail links from the live entries (`effect_model_draws`,
  `weapon_trail_prims`, `cast_ribbon_prims`, `battle_ghost_draws_live`): a
  ghost carried off its slot culls differently, and counted from the drawn
  list it re-dealt the frame steps and so the fight. The camera ghost pass,
  the tint pass's latch, the
  cast ribbon's `rand` deal and every rule keep `World::battle_cam_pose` and
  the actor records, so the fight, the frame cost and the `rand()` stream are
  unchanged. Off, every accessor returns the live value, bit for bit.

Measured over a Tactical Art (`engine-session`'s disc-gated
`battle_art_walk_smooth_disc`: each body's parts posed into world-space probe
points every vsync, the jitter the mean length of their per-vsync second
difference while the body moves through states `0x14..0x28`, cuts and
placements left out), the stored poses read `26` to `40`; the drawn bodies
read `8.5` to `12`, with the 95th percentile at `35` to `50` against the
stored `124` to `169`. On the 320x240 screen, through the camera each vsync
draws with, the stepped draw reads `7` to `10` pixels (95th percentile `24`
to `33`) and the drawn bodies `0.7` to `1.7` (`3` to `8`). What remains is the clips' own motion: a strike's
keyframes change speed from one frame to the next, and a frame the cost model
stretches past its step (a span of `5` to `9` vsyncs on a heavy frame) draws
its step over more vsyncs. The chain's clip boundaries are a property of the
stored motion too: Vahn's body moves about `100` units back across clip `15`'s
end into clip `14` in the stored poses, and the draw spreads that over the
frame rather than removing it.

The price is a battle frame of display delay on the 3D scene, two to four
vsyncs; the menus, the cursors and the pad are not delayed. The action
phase's plates (the actor and target plaques, the active-actor readout bar,
and their closing glides) and the results windows' rise are position
glides, not answers to the pad, so
they draw on the same phase as the bodies they name
(`LogLaunch::seat_dy_carried`, `ActionHudClose::offset_carried`: each
record keeps the `elapsed` before its last step) and land a frame later
than stored; carry `0` is the stored arithmetic. A press shows in the
menus on the vsync the faithful draw shows it; the camera's answer to it
(the framing turning to the next member as the ring opens) starts moving
one vsync after the faithful draw's jump and arrives one battle frame
after it. The near-camera ghost
(a body drawn see-through as the camera closes on it) is decided on the live
pose: the decision is a simulation state the frame census counts, so it can
turn a body to a ghost up to a frame before the drawn camera reaches it.

## The 4× world scale

The battle base matrix `DAT_8007BF10` holds `16384 * I` (GTE `4096` = 1.0, so a
**4.0× uniform scale**) in every catalogued battle savestate at every orbit
angle. It is a base, not the composed rotation; the composed view matrix lives
in GTE scratch `0x1F8003C8`. The actor render `FUN_80048A08` multiplies that
camera matrix per actor (`FUN_8005B3A8(&DAT_1f8003c8, ...)` with the actor's
`+0x24` rotation trio, GTE TR from the actor's `+0x2C` view-translation trio).
The actors and their stage translations therefore draw at 4× under the same
camera. That is what makes the small battle meshes (party 134–284 units,
monsters 77–368) read at retail size against the deep translation:
`256 * 4*370 / 7680` ≈ 49 px for a 370-unit monster.

The 4× comes from the base matrix, not from the actor field `+0x78`, which
`FUN_8001ADA4` passes as `FUN_80043390`'s IR0 depth-cue argument
([`renderer.md`](../renderer.md)).

**Every battle draw class rides the scale in the port.** The backdrop is
registered as an ordinary background actor (`FUN_800513F0` -> `FUN_80020de0`
alloc), so the port lifts the arena and the ground grid with the same
`BATTLE_WORLD_SCALE = 4.0` (`PlayWindowApp::battle_stage_model` natively,
`BattleMesh::stage_positions` in the browser upload). The camera's translation
trio is authored in this scaled space: the far framing's `TR.z = 7680` is the
eye distance to a formation whose seats are `±800` before the scale. A draw
class left at 1× would orbit at four times the intended radius and sit
`3 × seat` away from its actors, a fault invisible on a centred formation at
the far framing. Guard: `the_ground_under_an_actor_projects_under_the_actor`
projects each retail seat through both classes at every framing and requires
the same pixel.

**The scale belongs to the mode, not to the stage.** `DAT_8007BF10` is a
per-mode base matrix ([`renderer.md`](../renderer.md)), and the backdrop is one
more actor drawn through it, so a fight whose stage stream does not resolve
still draws its actors and effects at 4× under the phase camera. Both play
hosts take the scale from one decision,
`legaia_engine_session::battle_fx::battle_world_scale`, and draw every battle
through the phase camera; a `SIM_PAIRS` row of the
[host-drift gate](../../tooling/host-drift.md) pins the effect layers to it.

The grid's `DPCS` ramp window is **not** scaled: it is keyed on view depth
`SZ`, and the scale is a model transform under a camera whose translation is
already in view units
([near colour and depth cue](background.md#near-colour-and-depth-cue)).
