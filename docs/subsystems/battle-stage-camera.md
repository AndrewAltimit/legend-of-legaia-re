# Battle stage and camera

A battle has no arena file of its own. It is fought on a **stage** built from
three things: a procedural flat ground grid, a half-bowl backdrop shell drawn
twice (the scene's own `scene_tmd_stream` mesh), and the combatants. Over that
stage runs a **phase-scripted camera**: one dispatcher, `FUN_801D5854`, picks
one of ten framings per frame, and a tween builder eases the live pose toward
it. This page covers the stage geometry and its colour, the camera from the
battle-entry sweep to the post-strike shots, and the field-to-battle intro
transition that precedes both.

Terms used below: **GTE** is the PlayStation's geometry coprocessor, **CLUT** a
colour look-up table (palette) in VRAM, **PROT** the disc's main archive
(`PROT.DAT`), an **overlay** a code image loaded into RAM at `0x801C0000+`,
`ctx` the battle context struct ([`battle.md`](battle.md)), and **TR** the
camera's eye-space translation trio. Angles are 12-bit: `4096` is a full turn.

## At a glance

| What | Retail | Port |
|---|---|---|
| Ground grid emitter | `func_0x801d02c0` (battle overlay), the sole draw call of the mode-`0x15` render `FUN_80026F50` | `legaia_scene_formats::battle_backdrop`, `battle_ground_grid` |
| Stage colour / depth-cue pass | `FUN_80050120` (ambient `0x8007B7B0`, far colour `0x8007BB48`) | `battle_ground_grid::ambient_base_step` / `backdrop_cue_step`, `World::tick_battle_ambient` |
| Stage stream selection | chunk walker `FUN_8001FE70` -> `_DAT_8007B864` | `ProtIndex::battle_stage_entry_for_scene` |
| Shell registration + second copy | `FUN_800513F0`; tables `DAT_80078B50` (mirror) and `DAT_80078C1C` (outdoor) | `battle_backdrop::MirrorXTable`, `SecondCopy`, `drawn_objects_tmd` |
| View matrix | `FUN_80026CE4` -> `FUN_80026F50`, Euler kernel `FUN_80026988` | `battle_cam_script::battle_vp`, `psx_camera` |
| Framing dispatcher | `FUN_801D5854`, jump table `0x801CEA00` (PROT 0898 file `0x1E8`) | `battle_cam_script` (phases, poses, glides) |
| Tween builder / walker | `FUN_801D829C` / `FUN_8002149C` | `battle_camera`, `Glide::chase` |
| Per-art attack camera | `FUN_801D71B8` | `battle_attack_camera` |
| Entry sweep | SCUS frame driver `FUN_80046A20`, counter `gp+0x330` | `BattleCamera::start_entry_sweep` |
| Frame step | `FUN_80016B6C` -> `DAT_1F800393` | `BattleFrameClock` |
| Intro transition | `FUN_801CF5BC`, PROT 0979 `field_battle_intro` | `battle_intro_transition`, `battle_intro_*`, `render-kernels::battle_intro` |

The VM-side modules live in `crates/engine-battle-vm`. Camera inputs and the per-frame step are
`engine-core::battle_cam_inputs` (`World::tick_battle_camera`,
`World::battle_cam_pose`). Both hosts - the native `play-window`
(`crates/engine-shell/src/window/`) and the browser play page
(`crates/web-play/src/play_battle_render.rs`) - only read the pose.

Camera globals:

| Address | Meaning |
|---|---|
| `_DAT_8007B790` / `92` / `94` | rotation trio: pitch / yaw / roll, shared by the field and battle cameras |
| `_DAT_800840B8` / `_DAT_800840BC` / `_DAT_800840C0` | translation trio TR (x / y / z) |
| `_DAT_8007B6F4` | projection distance `H` (`256`), written to the GTE by `FUN_8003D254` |
| `_DAT_80089118` / `20` | negated focus (look-at) word pair |
| `DAT_8007BF10` | battle base matrix, `16384 * I` |
| `DAT_1F800393` | frame step |
| `ctx[+0x118C]` | tween step table |
| `ctx[+0x6D0]` | action depth, derived by `FUN_801F0348` from the framed monster's size class |
| `ctx[+0x6DA]` | per-action yaw counter |
| `ctx[+0xD]` | per-action camera style variant |
| `ctx[+0x26E]` / `ctx[+0x270]` | close-up ramp / death ramp |
| `_DAT_800846C0` | Battle Camera option (Close `0` / Normal `1` / Far `2`) |

## Battle background

The environment where the encounter triggered stays resident and renders as the backdrop: a flat ground grid and, on the overworld, the map's `scene_tmd_stream` dome.

- [Battle background: the ground grid](battle-stage-camera/background.md) - the procedural ground grid: emitter constants, tile source, sorting, culls, near colour and depth cue.
- [Battle background: stage streams and the backdrop shell](battle-stage-camera/background-backdrop.md) - stage stream selection, the backdrop shell, its mirror and outdoor tables and the object-1 drop.

## Battle camera

One dispatcher, `FUN_801D5854`, picks one of ten framings per frame and a tween builder eases the live pose toward it; every per-frame path scales by the frame step `DAT_1F800393`, whose cost model has its own pages.

- [Battle camera: projection, framing cases and the tween](battle-stage-camera/camera-framing.md) - the projection, how a frame's camera is chosen, the framing cases, the ease-out tween, the idle orbit and the entry sweep.
- [Battle camera: the opening and the menu framings](battle-stage-camera/camera-opening.md) - the opening's `rand()` order, the battle-entry fade and the menu framings (cases 9, 0, 1, 3).
- [Battle camera: action and post-strike shots](battle-stage-camera/camera-action-shots.md) - the action framing (case 6), post-strike shots (cases 7 and 8), the Done band, the per-art camera, the cast clip clock and the Battle Camera option.
- [Battle camera: the frame step](battle-stage-camera/frame-step.md) - how the frame driver rebuilds the step byte, a frame's span and what a frame's work links.
- [Frame step: the census and the derived pricing](battle-stage-camera/frame-cost-census.md) - the window's primitive census, the effect walker's price, the derived table and the derived pricing.
- [Frame step: the leaves' rules and the fitted prices](battle-stage-camera/frame-cost-leaves.md) - the leaves' rules, unit pricing, the backdrop share, the walker's cycles, the second blank and what the fitted prices trade.
- [Frame step: the grounded table](battle-stage-camera/frame-cost-grounded.md) - the grounded table, Frog's strike, the strikes against the runner and the polls' share.
- [Frame step: the HUD, weapon trails and the derived price's errors](battle-stage-camera/frame-cost-hud.md) - the HUD a frame shows, the list walk, weapon trails, a line's offset, the knife edge and where the derived price errs.
- [Frame step: lead-ins, slow frames and the ring](battle-stage-camera/frame-cost-lead-in.md) - a film's lead-in, where a slow frame's vsyncs go, the port's per-vsync tick and what the ring holds.
- [Frame step: a real console's frame cost](battle-stage-camera/frame-cost-console.md) - what a real console's frame costs, the console clock and the console twin.
- [Frame step: the CD's share](battle-stage-camera/frame-cost-cd.md) - the CD stop watch, a line's clamp, an arts shout's seek, read and window, the polls' law, ring builds and the CD timing machine.
- [Frame step: the GPU wait and a frame's draw load](battle-stage-camera/frame-cost-gpu.md) - the GPU frame-step source, the GPU wait on the census's packets, draw load, keyframe decodes, ghosts and heavy hit frames.
- [Frame step: the arm step table and the action SM's cadence](battle-stage-camera/arm-step-table.md) - the per-arm step table, how arms read as a cost on two emulators, and the action SM's cadence.

### Screen shake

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

### The smooth battle camera (enhancement)

The battle pass runs once a battle frame and the frame then waits out its step
([the frame step](battle-stage-camera/frame-step.md)), so the walker `FUN_8002149C` moves the
camera, and the anim tick `FUN_80047430` moves every body and its parts, two to
four vsyncs at a time: an entry sweep or a summon's fly-round draws 15 to 30
poses a second and holds between them. The port's default draws every vsync
(`WorldToggles::smooth_camera`, the same knob as the field's
[smooth camera](cutscene.md#the-smooth-camera-enhancement); off under
`pin_retail` / `--retail`, and on the per-vsync battle cadence, where nothing
holds). It is one knob rather than a battle twin because it makes one promise,
a camera drawn every vsync along the path retail steps, and both halves are
presentation-only with retail one switch away; the battle half's delay is a
property of how it keeps that promise, not a separate choice to make.

A field glide knows its next pose in advance, so the field draw leads. A battle
camera does not: every pass re-arms its tween from the live actor records
([the tween is an ease-out](battle-stage-camera/camera-framing.md#the-tween-is-an-ease-out)), so there is no pose to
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
  ([the seed recentre](battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)).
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

### The 4× world scale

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
([`renderer.md`](renderer.md)).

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
per-mode base matrix ([`renderer.md`](renderer.md)), and the backdrop is one
more actor drawn through it, so a fight whose stage stream does not resolve
still draws its actors and effects at 4× under the phase camera. Both play
hosts take the scale from one decision,
`legaia_engine_session::battle_fx::battle_world_scale`, and draw every battle
through the phase camera; a `SIM_PAIRS` row of the
[host-drift gate](../tooling/host-drift.md) pins the effect layers to it.

The grid's `DPCS` ramp window is **not** scaled: it is keyed on view depth
`SZ`, and the scale is a model transform under a camera whose translation is
already in view units
([near colour and depth cue](battle-stage-camera/background.md#near-colour-and-depth-cue)).

## Field-to-battle intro presentation

The transition between leaving the field and the battle scene coming up is its
own overlay, PROT 0979 `field_battle_intro`. It sequences the battle handoff
and drives one of five visual styles. Both halves are live on both hosts.

```mermaid
sequenceDiagram
    participant W as World
    participant T as "Transition entity"
    participant I as BattleIntro
    participant H as Host
    W->>T: "arm session Transition phase"
    H->>I: "one-shot field frame capture"
    loop "each frame until clock > total and ready == 3"
        W->>T: tick_transition
        T->>I: "clock sync"
        I->>H: "ScreenPrims over the scene"
    end
    T->>W: "enter battle"
```

### Handoff

`FUN_801CF5BC` is ported as `battle_intro_transition::tick_transition` and
driven once per frame by `World::tick_battle_intro` while the encounter session
sits in its `Transition` phase. Phase 7 is terminal: it raises `ready` bit 1
and stops advancing, and bit 0 comes from the post-switch spin test, so
`ready == 3` is the completion state.

Every battle entry rides this phase, as in retail: the field step roll, a
scripted carrier fight (the op-`0x3E FF` / dialogue-engage path,
`World::begin_field_carrier_battle`), and a world-map contact
(`World::begin_world_map_encounter`). A scene with no session of its own
(towns, the overworld) gets a bare bracket installed on demand
(`World::install_encounter_bracket`). A post-battle `Grace` window never
swallows a story fight (it is reset before arming). The drain into the actual
entry runs in every relevant mode: `live_field_tick` under the live loop, a
live-loop-off arm of the `Field` tick (`--no-live-loop` gates the roll, never
an armed fight), and the `WorldMap` tick (which drains into
`World::enter_world_map_battle`).

**Duration.** The session's `Transition` length is the intro's own
`DAT_801D2458`: 132 display frames, 252 for the swirl
(`battle_intro_styles::intro_duration_frames`,
[`cutscene.md`](cutscene.md#how-long-a-transition-runs-dat_801d2458)). The
entity clock counts up to the number the session counts down from. The session
arms before the style is known, so `World::tick_battle_intro` resolves the style
on the transition's first frame (`World::battle_intro_style_inputs`, the same
resolver both hosts arm their emitters through) and rebases the countdown onto
its length (`EncounterSession::set_transition_length`); a caller that set its
own length keeps it. Both clocks count display frames: the entity adds the
frame step `0x1F800393` per tick (`0x801D19F0..0x801D19FC` in the swirl,
`0x801D0E24..0x801D0E34` in the shatter), and one world tick is one display
frame, so the swirl runs 4.2 s and every other style 2.2 s. Every fade
ramp is a lead before it, and the tile shatter's records hold at their seeded
pose until `delay < elapsed * 0x3C` with `delay = rand() % 5000`, so the grid
needs ~84 frames just to finish starting.

### The five styles

| Style | Retail tick | Simulation port | Packet builder port |
|---|---|---|---|
| Scatter particles | `FUN_801CFDA0` | `battle_intro_styles::tick_particle_field` (`PARTICLE_TICK_A`) | `battle_intro::emit_particle_field` |
| Scatter with spin-up | `FUN_801D0370` (+ ring tail `FUN_801D1CFC`) | same, `PARTICLE_TICK_B` | same + `emit_spinup_ring` |
| Tile shatter | `FUN_801D0D24` | `battle_intro_tiles::tick_tile_grid` | `battle_intro::emit_tile` |
| Swirl fan | `FUN_801D1888` / `FUN_801D1A20` | `battle_intro_swirl::tick_swirl` | `battle_intro::emit_swirl_band` |
| Screen-strip curtain | `FUN_801D11D0` | `battle_intro_styles::tick_curtain` | `battle_intro::intro_quad_to_screen` |

The simulation kernels are in `crates/engine-battle-vm`. The packet builders
are `render-kernels::battle_intro` (`crates/render-kernels/src/battle_intro.rs`). `BattleIntro`
holds the style's working set between frames and synchronises its clock from
the live transition entity. The one-shot field frame capture lands the drawn
field in the texture pages each style's packets name (`Renderer::capture_scene_rgba`
-> `land_capture_rgba` on the native window, `gl.readPixels` ->
`play_intro_land_capture` on the page). The emitted `ScreenPrim`s composite
over the scene: through `RenderTarget::SceneWithScreenPrims` natively, through
the page's screen-prim pass in the browser. The hosts differ only in how the
captured frame is read back
([`host-drift.md`](../tooling/host-drift.md#screen-space-psx-primitives-across-the-two-hosts)).

### What the capture holds

Retail's intro copies the displayed framebuffer, so the capture is the frame
the player was looking at, not a re-render of the field geometry alone. Both
hosts capture their **finished** frame on the tick the emitter arms: the 3D
pass with every enhancement it runs (enhanced lighting under the chosen time
of day, the volumetric ground fog, the occlusion fade, the glow sprites) and
both screen-primitive lists (the fog-pool particles, the actor drop shadows,
the attached-light pools, the fades). Only the transition's own layer is left
out - its backdrop and strips sample the capture rather than belong to it.
The native window composes its screen layers a second time without the
transition list and reads that target back (`render_scene_frame`); the page
composes the arming tick without the transition list (`tick_battle_intro`)
and reads its frame back after the last screen-prim pass. With every
enhancement off the capture is the faithful frame the window presents on that
tick. A capture of the bare scene - the 3D pass alone - dropped all of the
screen layers, retail's fog-pool particles and drop shadows among them, and
on the page also the volumetric fog, which draws after the 3D pass.
`LEGAIA_DIAG_INTRO_CAPTURE=<png>` writes the native capture out, and
`LEGAIA_BATTLE_ARM_TICK=<n>` holds a `--battle` arm until world tick `n` so
the capture follows frames the window has already drawn.

### Where the capture lands in the page

Retail's field draws a `224`-row area starting at VRAM row `4`
(`FUN_8001DAF8(0x140)` installs both draw environments at `y = 4` and
`y = 0xF4`), and the transition init (`FUN_801CE8CC`) copies `0xE8` display
rows from row `0` - `MoveImage` at `0x801CEBC8`, `StoreImage`, the mask-bit
loop, `LoadImage(320, 256, 320, 232)` at `0x801CEC4C` - then clears three rects
to `0x0000`: `(320, 256, 320, 4)`, `(320, 484, 320, 28)` and
`(640, 256, 16, 256)`. So drawn row `d` sits at page `v = d + 4`, and every
style's texel coordinates are authored against that: the particle grids
seed `v` from `4`, and the tile grid's projection puts its top edge four
rows above the screen. A live shatter state's VRAM shows the layout exactly
(`v 0..=3` and `v >= 228` zero, `v 4..=227` all mask-set;
`scripts/pcsx-redux/autorun_tile_shatter_page.lua`).

The port lands its frame at the same offset (`vram_capture::FIELD_CAPTURE_LAND`)
and clears the same rects around it (`FIELD_CAPTURE_CLEARS`), except that it
lands all `240` rows it draws (`v 4..=243`) where retail lands `224`. Two
consequences follow from the console's layout:

- The tile shatter and the particle styles start on the field as it was;
  landing at `v = 0` put their first frame four rows high.
- The curtain's column record (descriptor `2`, `v0 = 0`, `h = 240`) samples
  from `v = 0`, so its identity frame is the field four rows *down* over four
  black rows, on the console as in the port.

The bottom tile row is the one place the port departs from the stored bytes.
The seeder stores `v = (y + 0x800) >> 4` with `sb` (`0x801D0AC0`), so the
grid's bottom edge (`v = 0x100`) wraps to `0` and a bottom-row tile maps
`v = 240` down to `0` - a squashed, inverted copy of the page. On the console
that row starts on screen row `236`, under the `224`-row draw area, so it is
never seen at rest. The port's frame is `240` rows tall, and the wrap showed
as a band of garbage across its last rows on every shatter frame;
`battle_intro::emit_tile` reads a wrapped bottom edge as `0xFF`
(`unwrap_bottom_edge_v`).

Per-style packet detail - what each emitter builds, the dispatcher flag decode,
and the two nuances the port leaves un-carried - is on
[`cutscene.md`](cutscene.md#per-style-emitters-render-track-gtegpu).
`crates/engine-render/src/tests/battle_intro_emitter.rs` pins per-style packet
counts, geometry and OT linkage, and
`crates/render-kernels/tests/battle_intro_chain.rs` the working-set arithmetic.

<a id="the-curtain-is-a-render-to-texture-and-only-its-row-pass-is-on-screen"></a>

### The curtain: a render-to-texture

`FUN_801D11D0` draws two passes to two different places. Between them it links
draw-environment packets into the ordering table; a higher OT bucket draws
first:

| OT bucket | Packet |
|---|---|
| `0x1F4` | `SetDrawOffset(0, 0)` + `SetDrawArea(320, 0, 320, 240)` |
| `0x1EA` | `FUN_801D1D9C(0x1EA, 2, 0x808080)`, the mid-pass emitter |
| `0x1C2` | the column strips |
| `0x190` | `SetDrawArea(0, y, 320, h)` + `SetDrawOffset(0, y)`, the back buffer |
| `0x12C` | the row strips |

The column pass runs with the draw area on VRAM `(320, 0)` and its offset at
zero, so its primitive coordinates are absolute VRAM. `CURTAIN_COL_DRAW_BIAS`
(`0x1E0`) makes that fit: a column that passes the visibility test (which
re-centres on `0xA0`) lands at `x` in `320..640`. That rect is what the row
pass's texture pages `0x105` / `0x108` decode to, so **the row pass samples
what the column pass just drew**. The image is warped horizontally into an
intermediate, then sliced vertically out of it; only the second slice reaches
the display.

Retail never clears, and the effect rides on two decays:

- **Display side.** `FUN_801D11D0` re-arms the screen wash
  `FUN_8004695C(0x80808)` at the top of every frame
  (`0x801D1228..0x801D1230`), so a scanline decays by 8 per channel behind the
  ones drawn after it - ~31 frames to black.
- **Intermediate side.** The mid-pass emitter `FUN_801D1D9C`
  (`ghidra/scripts/funcs/overlay_field_battle_intro_801d1d9c.txt`) is
  `FUN_80024EE4`'s shape pointed one screen right: a five-word `0x2B`
  semi-transparent quad over `x 0x140..0x140+W, y -4..H` (the display halfwords
  `_DAT_1F80038C` / `_DAT_1F80038E` biased by `0x140`) behind a
  `SetDrawMode((abr << 5) | 0xE)` packet at the same layer. With the curtain's
  arguments it subtracts `0x80` per channel from the whole intermediate each
  frame, between the draw-area install and the column strips, so a culled
  column ghosts out over two frames.

Port:

- The one-shot field capture goes in the *columns* rect only
  (`capture_rects_for`); the rows rect is the intermediate, overwritten every
  frame.
- `battle_intro::compose_curtain_intermediate` rasterises the column pass on
  the CPU, because a screen-space quad list has no render-to-VRAM target. The
  intermediate persists across frames and decays by one mid-pass step.
- A CPU model of the display buffer - seeded from the same field capture
  retail's init lands in both display buffers, decayed one wash step per frame,
  overdrawn with each frame's row strips - is uploaded into a spare VRAM rect
  and drawn as textured backdrop quads behind the live strips
  (`battle_intro::CURTAIN_TRAIL_RECT` + siblings), so the gaps between
  departing rows show the fading trail.

Two disclosed approximations: the wash drain (`FUN_80046978`) scales its
constant by the scratchpad brightness byte, taken at full brightness; and
retail's display is double-buffered, so its per-buffer trail may interleave at
half this rate. The second is an inference; settling it needs a retail frame
capture of one of the three curtain formations.

<a id="the-battle-load"></a>
### The battle load

The screen stays black for about `160` vsyncs between the intro's last frame and the
fight's first picture. `autorun_battle_entry_timeline.lua` reads it in two stretches no
pacer pass runs in:

- **The opening**, `37` vsyncs on every entry: mode `0x14`'s init works for `8`, stores mode
  `0x15` and reads the first monster species' `0x14000`-byte block (PROT 0867).
- **The stage loader's pass.** The sweep then runs its opening passes
  ([`entry_stage_load_pass`](battle-stage-camera/camera-framing.md#the-battle-entry-sweep)), and the last calls `FUN_800513F0`,
  which keeps that pass for `95` to `125`: the party's assembly (`19` for Vahn alone, `43` to
  `48` for three), a block for each further species, two sectors of the sound index (PROT 0888) and the
  region's stage stream.

| Fight | Party | Species | Stage sectors | Loader, retail / port |
|---|---|---|---|---|
| `map03` | 3 | 2 | 40 | `125` / `122` |
| `town0c`'s Queen Bee | 1 | 2 | 40 | `96` / `96` |
| `noaru` | 3 | 1 | 47 | `95` / `92` |
| `kor` | 3 | 2 | 39 | `123` / `122` |
| `tower` | 3 | 2 | 37 | `116` / `121` |
| `retona` | 3 | 2 | 28 | `118` / `117` |

On Mednafen, whose drive seeks, a `map01` fight with one species reads `51` from mode `0x14` to the
first pass (the intro's last frame included) and `99` for the loader; the port prices `47` and `99`
([the drive's law](../tooling/emulator-timing.md#data-reads)).

The retail-faithful mode holds both (`legaia_engine_battle_vm::battle_load`,
`World::arm_battle_load`): the world stands still, draws no `rand()` and drains no cue,
and the battle theme plays on over the black as retail's does. With the load pauses
skipped, the default, the fight opens on the tick after the intro.

### The transition owns the whole frame

Retail's transition init writes game mode `9`, and the field renderer does not
run again until the completion arm hands over (details, including the capture
chain and the per-style fade blend modes, on
[`cutscene.md`](cutscene.md#the-transition-owns-the-whole-frame)). The port has
no such mode: it composites the transition's primitives over a live scene.

`battle_intro::backdrop_prim` stands in for the absent mode: an opaque
display-rect quad at the farthest OT bucket, emitted on every frame of the
window as `prims[0]`, including frames a style draws nothing on. It keeps a
rest-pose patch from drawing additively over a live copy of itself, and keeps
the live field hidden once the last particle expires.

The dry stretch is retail's own. `FUN_801D0370` decays a moving particle's
colour by `-0x50505` per frame, and the tick's top-byte test masks it for good
once that underflows. Run a clock unit a frame the field would expire around a
third of the way in, before the fade ramp starts at `total - 0x18`; at the
step-`3` pace retail's spin-up frames keep, about two thirds of the grid still
draws on the completion frame ([the opening's `rand()` order](battle-stage-camera/camera-opening.md#the-openings-rand-order)). Retail spends the gap on
the CD: phase 5 issues the battle-data read and phases 3 and 6 sit in
`FUN_8003DE7C`'s "READ WAIT" poll. Because the completion arm needs
`clock > total` **and** `ready == 3`, the 132 frames are a floor rather than a
length. The intro's own reads end inside the floor on every filmed entry, so the
floor is the whole window and the gap draws as black. Guard: `every_transition_frame_covers_the_screen` in
`crates/engine-render/src/tests/battle_intro_emitter.rs`.
