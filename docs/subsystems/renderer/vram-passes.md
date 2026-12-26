# Renderer: captured frames, the screen-space pass and the grade

Part of [the renderer](../renderer.md): capturing a drawn frame, the screen-space ordering-table pass, the transition emitter, the texture window, the colour grade and colour space.

## Capturing a drawn frame into VRAM

On the console the framebuffer **is** VRAM: the display area is a rect inside the same
1024x512 page textures are read from, so a primitive can sample pixels the GPU drew
moments earlier. The field-to-battle transitions depend on it. The curtain style, for
example, slices a captured field frame into 240 row strips and 320 column strips, each
an ordinary textured quad whose texture page is the capture.

The port draws through wgpu into a colour attachment unrelated to `psx_tim::Vram`:
`Renderer::upload_vram` copies the software page to the GPU, and nothing is copied back.
The shared `vram_capture` kernel (`crates/render-kernels`) adds the missing direction,
and `Renderer::capture_into_vram` is `capture_rgba` plus that blit.

**The position of retail's capture in VRAM** follows from the curtain's texture-page
words. `0x105` / `0x108` decode to 15-bpp pages at VRAM `(320, 0)` and `(512, 0)`; the
column pass' `0x115` / `0x118` to `(320, 256)` and `(512, 256)`. The row pass draws a
`0xC0`-wide strip from the first page followed by a `0x80`-wide strip from the second.
`0xC0 + 0x80 = 0x140`, one 320-pixel scanline spanning VRAM columns `320..=639`. The
capture is therefore a 320x240 15-bpp image at `(320, 0)` with a second copy at
`(320, 256)`, to the right of the two display buffers at `(0, 0)` and `(0, 240)`.

- **The quantisation is exact.** The last stage of every 3D shader expands a
  5-bit channel as `(c5 << 3) | (c5 >> 2)`, so `byte >> 3` recovers `c5` for
  all 32 values and a dithered frame round-trips bit for bit; an undithered
  one takes the same 24-to-15-bit truncation the GPU applies on store.
- **The resample is the one deviation.** Retail captures at native 320x240; the port
  renders at the window size, so the blit point-samples down. At 320x240 the map is the
  identity.
- **The caller chooses the mask bit.** A 15-bpp texel of `0x0000` is transparent when
  sampled, and black framebuffer pixels are exactly `0x0000`. Setting bit 15 (the
  default) makes a captured black pixel opaque; clearing it reproduces "black reads as a
  hole", at the cost of making the capture indistinguishable from an unwritten region.

The blit writes to the **CPU-side** page, so a capture is visible to `Vram::move_image`,
`region_has_data` and the VRAM parity oracle. That costs a full readback per capture, so
it is only suitable for transition frames.

## Screen-space ordering-table pass

This pass is the 2D half of the renderer: PSX `POLY_FT4` / `POLY_GT4` quads plus flat
quads, drawn back to front by ordering-table bucket with per-ABR semi-transparency,
sampling the shared VRAM through the same CLUT decode the 3D path uses.
`order_primitives` reproduces `AddPrim` + `DrawOTag` exactly: descending OT index, LIFO
within a bucket.

**The shared kernel is `screen_prim`** (`render-kernels`). It has the primitive record
(`ScreenPrim` / `ScreenQuad` / `FlatQuad`), the ABR extraction, the ordering-table sort,
and `build_geometry`, the only public route from a primitive list to something drawable.
`engine-render`'s `screen_overlay` adds the wgpu wiring plus the afterimage packet
builder; the browser play page links the same module and uploads the same three arrays
to WebGL2. A host receives only `build_geometry`'s output (a vertex buffer, an index
buffer, a run table). The OT order is already fixed in that output, so the two hosts
cannot sort differently.

- **It composites.** `RenderTarget::ScreenOverlay` is a whole-frame mode (clears and
  draws nothing but quads). `RenderTarget::SceneWithScreenPrims` draws a `Scene` and
  then the quad list in the same frame. A vertex without `FLAG_DEPTH_TESTED` is at the
  reversed-Z near plane and passes against any scene depth; one with it has its own
  scene depth (the drop shadow, the fog sheets). Retail has no such split: 3D primitives
  and screen-space packets share one ordering table.
- **Its coordinate space is the PSX display, not the window.** Every retail screen-space
  emitter authors in 320x240 and clamps against it, so the staging pass maps that space
  across the whole surface, the same mapping the shell's `screen_fx` meshes get from
  `orthographic_rh(0, 320, 240, 0)`.
- **Colours.** A quad has one flat modulation colour (`POLY_FT4`) or four per-vertex
  colours (`POLY_GT4`); a transition quad's descriptor has separate top-edge and
  bottom-edge colours.

Both hosts draw this list - the page's WebGL2 pass runs the same fragment
decode and the same four ABR equations as its 3D blend pass - and both
produce it from the shared emitters. See
[`host-drift.md`](../../tooling/host-drift/decisions-field-render.md#screen-space-psx-primitives-across-the-two-hosts).

### Field fog sheets (`FUN_8003F348`)

Retail emits this draw list from inside the field render pass. All its other
draw lists come from actors.
When the game mode is `3` and the script gate `_DAT_8007B854`
is set, `FUN_80026CE4` stages the four UV rows at `0x8007322C` into
scratchpad `0x1F8002D0` and calls `FUN_8003F348`. It walks the 80-record fog
pool at `_DAT_8007B7E0` and, per live record, ages, drifts, colours and emits
two `POLY_FT4` halves (command `0x2E`, page `0x27`, CLUT `0x7640`, OT bucket
`SZ >> 5`) through `FUN_8003F86C`. Each half is a view-space billboard at the
particle's depth, not a world-space quad
([`field-ambient-fx.md`](../field-ambient-fx.md#the-sheet-is-a-view-space-billboard)).
The records come from the ambient emitter's spawner `FUN_801D629C`
([`field-ambient-fx.md`](../field-ambient-fx.md#the-fog-pool-spawner-records-render-pass)).

The pass uses the frame's own matrices, so the sheets move with a scripted shot. The
port steps the fog once per tick but moves the shot once per redraw. While a record owns
the camera, `BootSession::step_field_fog` therefore projects through the shot the host
last drew (`field_fog_shot`), one frame old. A headless driver does not interpolate the
shot and keeps the follow frame.

The pass runs once per **game frame**, not once per VSync, and its `dt` is
the frame step (grade: disassembly). The per-frame mode handler
`FUN_80025EEC` runs `FUN_8001698C`, then the frame body `FUN_80016444(1)`,
then the pacer `FUN_80016B6C`. The frame body reaches `FUN_8001D058` at
exactly one of two sites (`0x80016688` when the game mode word `gp+0x524` is
`0x15`, `0x80016784` otherwise), which calls `FUN_80026CE4` when
`0x1F800394` bit 3 is set, and its fog stage calls `FUN_8003F348` once
(`0x80026F24`). The pacer measures the VSyncs the frame took and stores
them at `0x1F800393` (`0x80017068`, `0x80017164`), and each record's age
advances by `rate * [0x1F800393]` (`0x8003F628..0x8003F648`), so a 30 Hz
field frame ages the pool by two VSyncs' worth in one step. The pass does not
call `rand()`. Its only PRNG is `FUN_8003F838` over scratchpad `0x1F8002A8`,
and what that adds to the half-width is always zero. The draws on the world
`rand()` stream are made by the spawner, in the emitter on the actor pass.

Port: `engine-field::fog_particles` is the pool and the pass's arithmetic,
`World::fog_render_step` is the render pass's step, which both hosts call once
per sim tick through `BootSession::step_field_fog` with the follow camera. One
`World::tick` is one vsync, and a `dt` (the frame step) is added only on the
tick the actor pass runs on. On a tick between passes the step does nothing and
keeps the last pass's quads, just as retail's screen keeps the last frame.
In a film from a retail state each record's age goes up by `rate * 2` on the
pass vsync and does not change on the one between,
and a record the pass aged past its
fade-out is freed on the next pass, not on the vsync after. The quads join this pass through
`screen_prim::fog_puff_prim`. The retail comparison's capture frame is the
one frame that steps twice: it installs the retail state's records and
re-runs the frame's step over them (`BootSession::seat_field_fog`), because
records installed after the tick's step would not be drawn.
Each quad has a scene depth and is depth-tested,
so nearer geometry covers a sheet as retail's shared ordering
table does: the particle's own `SZ` on the field, the bucket depth on the
overworld, where ridges cover the fog behind them.

A depth test covers a sheet with nearer opaque geometry, not with nearer
semi-transparent geometry, which writes no depth. A field sheet therefore also sorts
among the scene's blended primitives at its `SZ` (`FogQuad::scene_key`, the drop
shadows' route), and a semi-transparent primitive linked nearer blends over it, as it
does in retail's table. `conc3_ceremony_mist_monsters` shows it. The light shaft over
the fountain (CLUT `0x7F84`, page `0x1F`, ABR `0`, bucket `151`) averages the sheets
behind it (buckets `156..261`). When the sheets were composited after the 3D pass, each
one covered the shaft at full strength, a white haze that retail does not have. The
overworld keeps its own bucket rule.

## The field-to-battle transition emitter

`battle_intro` draws the transitions, and is the module the capture and the screen-prim
pass exist for. It owns the per-frame, per-style working set, between the transition
state machine (`engine-core`, driven by `World::tick_encounter`) and the ordering table.
It seeds the selected style's working set, advances it off the transition entity's own
`+0x1A` clock, and emits `ScreenPrim`s plus the per-style fade. It is wgpu-free
(`render-kernels`).

**All five styles draw**, each through its own retail packet builder, so
every battle opens with the transition retail gives it
([`cutscene/battle-intro.md`](../cutscene/battle-intro.md#which-style-a-battle-gets) has the selection):

| Style | Retail builder | Shape |
|---|---|---|
| Curtain | `FUN_801CF1B0` | Screen-space corners with texture page, CLUT, UVs and a top / bottom colour pair; `0x14`-stride descriptor table in PROT 0979; no projection step |
| Tile shatter | `FUN_801D0E54` | Synthetic Legaia-TMD objects for the per-prim dispatcher |
| Swirl | `FUN_801D1A20` | Same, dispatched double-sided via flag bit 27, which lets its x-mirrored half draw |
| Two particle fields | `FUN_801CFDA0` / `FUN_801D0370` | `POLY_FT4` patches of the captured frame straight into the ordering table; the spin-up style adds the expanding-ring tail `FUN_801D1CFC` |

The four non-curtain styles end in the GTE projection the module reproduces
(the FT4 handler's NCLIP-pair / `AVSZ4` / near-cutoff accept chain).

Each host owns only the readback that puts the captured field frame into VRAM. The
native window re-renders the scene offscreen and writes it through
`battle_intro::update_field_capture`. The browser page reads back its own drawn frame
(`gl.readPixels`, rows bottom-up; the emitter's blit flips them) and re-uploads its
single VRAM texture with the captured clone for the length of the window. The page's
field meshes sample the same texture the capture rects are written to, but the emitter's
opaque backdrop covers the display from the first frame of the transition.

## Texture-window register

`Renderer::set_texture_window(mask_x, mask_y, off_x, off_y)` maps to GP0(0xE2): four
5-bit values in 8-pixel steps that wrap texture-coordinate sampling to a smaller window
inside the texture page. The fragment shader applies
`coord = (coord & ~(mask*8)) | ((offset & mask)*8)` per pixel, before the texture-page
lookup. The default is all-zero (a no-op), and retail leaves the register at zero almost
everywhere; the API exists so a `LoadImage` / DMA trace replay can reproduce the
register state.

## Full-scene colour grade

Three grade paths exist; every scene but the opening prologue renders with
all of them off, bit-identical to the ungraded pipeline. Text and UI overlays
use separate shaders and are never graded.

- **Multiply grade.** `Renderer::set_color_grade(gold, strength)` stages
  `(gold_rgb, strength)` into every field `MeshUniforms`; `apply_grade`
  cross-fades each shaded pixel toward `rgb * gold` by `strength`
  (`strength = 0` is a no-op).
- **Palette-collapse mode** (`Renderer::set_palette_grade`). The prologue's gold sepia
  (`opdeene` / `opstati` / `opurud`) uses it. Retail applies the grade to the *loaded
  assets*: four CLUT-cell cyclers rewrite the CLUT rects `(0, 473, 320, 2)` and
  `(0, 476, 320, 34)` to `L = max(r, g, b) -> (L, (L*247) >> 8, L >> 1)`, and every
  resident TMD colour word is rewritten by the scripts' two `4C E6` HSV ops to
  `(V, V*246 >> 8, V*112 >> 8)`, `V = min(max(rgb), 0xF8) - 30`. The port's shaders
  apply the same formulas per decoded texel / packet colour (`palette_law_word`,
  `prologue_sepia_word`), the texel formula only for a 4/8bpp prim whose CLUT base is
  inside those rects (`palette_law_reaches`), with runtime-neutral `0x80` words kept
  neutral. The gold coefficients have no effect in this mode.
- **Depth-cue ramp.** Retail's per-render-node depth cue also crushes
  far-field blue (`B/R` down to about `0.13`).
  `Renderer::set_depth_cue_ramp(far, near_z, far_z, max_ir0)` stages it as a
  view-depth `IR0` ramp (`cue_ramp` in `MeshUniforms`, `cue_ramp_ir0` in the
  shader prelude): `ir0 = clamp((z - near_z) / (far_z - near_z), 0, 1) *
  max_ir0`, blended in retail's order - the cue runs on the packet colour
  before the texel multiply. It is inert in palette-collapse mode and cleared
  (`clear_depth_cue_ramp`) on every other scene.
  What palette-collapse mode does keep is the raised low bit: `FUN_80043390`
  raises the weight of an object whose colour word has a bit in its top byte
  to `1` (`0x800433C0..0x800433CC`), and that applies to the rewritten words
  too. `opstati`'s light beams (`+0x74` = `0x10808080`) hold `0xDAD15F` in the
  TMD and `0xD9D05F` in the packet. PSX mode cues them the same way.

Drivers: [`World::scene_color_grade`](../../../crates/engine-core/src/world/narration.rs)
and [`World::scene_depth_cue`](../../../crates/engine-core/src/world/narration.rs)
on the prologue gate, with the calibration in
[`fade::DepthCueRamp`](../../../crates/engine-system/src/fade.rs). Captures,
calibration and the per-node residual:
[`cutscene/tint-sepia.md`](../cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look).

The field-VM op `0x4C 0x12` tint is **not** staged here: its one reader
disc-wide is the fog particle update `FUN_8003F3FC`, so it never multiplies
the frame
([`cutscene/tint-sepia.md`](../cutscene/tint-sepia.md#the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0)).

## Colour space: PSX framebuffer values

Every colour in the engine (texels, CLUT entries, vertex colours, menu inks, grade
coefficients) is a **PSX framebuffer value**: display-referred, exactly what the console
clocks out. Nothing on the path converts colour spaces:

- The swapchain is presented through a **UNORM** view
  (`choose_surface_format`), never sRGB. An sRGB attachment would treat
  shader output as linear and lift every midtone on store - retail's mid-grey
  (5-bit `16`, byte `132`) would present as `190`.
- Sampled RGBA textures (TIM-decoded uploads, the font atlas) are
  `Rgba8Unorm`: an sRGB source would be decoded to linear on sample and
  written verbatim, darkening instead.
- The last stage of every 3D shader is `psx_dither`, which quantises to 5
  bits and expands with `(c5 << 3) | (c5 >> 2)`; that survives only if the
  attachment stores the byte unmodified.
- `psx_blend` blends raw 5-bit values as retail does, so the fixed-function
  blend runs in the same space.

Pinned by `tests::color_space` (engine-render): the attachment is never sRGB
for any surface the adapter might offer, and a known BGR555 texel presents at
the byte retail puts on the wire.
