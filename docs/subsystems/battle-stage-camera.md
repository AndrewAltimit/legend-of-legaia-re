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
- [Battle camera: screen shake, the smooth camera and world scale](battle-stage-camera/camera-shake-smooth.md) - screen shake, the smooth battle camera enhancement and the 4x world scale.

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
