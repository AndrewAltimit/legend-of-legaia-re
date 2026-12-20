# Battle stage and camera

A battle has no arena file of its own. It is fought on a **stage** built from
three things: a procedural flat ground grid, a half-bowl backdrop shell drawn
twice (the scene's own `scene_tmd_stream` mesh), and the combatants. Over that
stage runs a **phase-scripted camera**: one dispatcher, `FUN_801D5854`, picks
one of ten framings per frame, and a tween builder eases the live pose toward
it. This page covers the stage geometry and its colour, the camera from the
battle-entry sweep to the post-strike shots, and the field-to-battle intro
transition that precedes both. Each part has its own pages under
`docs/subsystems/battle-stage-camera/`, listed under the section stubs below.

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
- [Frame step: the per-fight offset](battle-stage-camera/frame-cost-fight-offset.md) - why a fight's frames are priced high or low as a whole, the ends of battles, and the regrounded price. Case notes of an open question.
- [Frame step: the party arts' films](battle-stage-camera/frame-cost-arts-films.md) - the passes of the arts films that miss retail's step, and what each pricing term adds.
- [Frame step: summon frames](battle-stage-camera/frame-cost-summon-films.md) - a full party's cost on a summon, a summon's opening on Mednafen, and frames that outlast their step.
- [Frame cost: case notes](battle-stage-camera/frame-cost-case-notes.md) - the recordings, film scores and trials behind the frame-cost pages.
- [Battle camera: films against retail](battle-stage-camera/camera-film-notes.md) - the camera's error by film set, and the casts that had a cause of their own.
- [Battle camera: screen shake, the smooth camera and world scale](battle-stage-camera/camera-shake-smooth.md) - screen shake, the smooth battle camera enhancement and the 4x world scale.

## Field-to-battle intro presentation

The transition between leaving the field and the battle is its own overlay, PROT 0979 `field_battle_intro`, with five visual styles; both halves are live on both hosts.

- [Field-to-battle intro presentation](battle-stage-camera/intro.md) - the PROT 0979 transition overlay, its five styles and the battle load.
- [Battle stage and camera: case notes](battle-stage-camera/case-notes.md) - measurements of individual films and save states, grouped by the rule they support.

