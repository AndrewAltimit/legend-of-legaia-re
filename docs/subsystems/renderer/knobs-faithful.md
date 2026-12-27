# Renderer: the faithful knobs

Part of [the renderer](../renderer.md): `set_psx_mode`, affine UV interpolation and `set_semi_blend`.

Simulation is faithful, with no opt-out. Shading defaults to retail; rasterisation
defaults to clean. A knob's default is not always its faithful setting, so the table
states both:

| Knob | Renderer default | Play hosts | Which side is retail | Gates |
|---|---|---|---|---|
| `Renderer::set_psx_mode` | off | off (`--psx-render`, `LEGAIA_PSX_RENDER=1`, the page's "PlayStation pixel look" box) | *on* | vertex snap, the GTE's register limits and whole units, the GPU's integer interpolation, field and battle draw order by ordering-table link, 5-bit blends and 15-bit dither only |
| `Renderer::set_semi_blend` | on | on | *on* | ABE semi-transparency; independent of `psx_mode` |
| `Renderer::set_dynamic_lighting` | off | on (`I`, `--no-dynamic-lighting`, the page's "Enhanced lighting" box) | *off*, pixel-identical | enhanced lighting: mood, point lights, emissives, glow |
| `Renderer::set_dyn_shadows` | on | on (`Y`, `--no-dyn-shadows`, "Lamp shadows") | inert while dynamic lighting is off | the point-light shadow maps only |
| `Renderer::set_occlusion_fade` | off | on (`F4`, `--no-occlusion-fade`, "See-through walls") | *off*, pixel-identical | the camera-occlusion fade |
| `Renderer::set_fog_volume` | nothing staged | off while the look matures (`F9`, `--no-volumetric-fog`, the page's "Ground fog" box; persisted) | nothing staged, pixel-identical | the [volumetric ground fog](ground-fog.md) |

Replays and `retail-compare` captures force the enhancements off, so recorded
sessions and the parity oracles stay on the faithful render.

Two points about this table:

- **Lighting is not a `psx_mode` knob, and the default is already faithful.** The game's
  meshes go through the VRAM-mesh and vertex-colour pipelines, which draw the TMD's
  baked colour words, and the light-source rows through retail's own GTE light
  ([Lighting](lighting.md)). The only non-retail light on a game path is
  [enhanced lighting](enhanced-lighting.md).
- **Affine UVs have no knob; they are always on**
  ([below](#affine-uv-interpolation-always-on)). `psx_mode` produces exactly one value,
  `snap`, which drives the vertex snap and is shared as the dither enable.

## `set_psx_mode` - GTE limits, vertex snap + dither

`Renderer::set_psx_mode(true)` enables the strict-PS1 rasterisation
artefacts that are off by default: the GTE's register limits
([the GTE's register limits](limits.md#the-gtes-register-limits)) and the two below.

- **Sub-pixel vertex snap ("vertex jitter").** Clip-space `x` / `y` are snapped to
  integer pixel positions in the vertex shader (NDC to pixel grid and back), reproducing
  the GTE's per-vertex truncation shimmer on slowly moving geometry.
- **15-bit ordered dithering.** When packing the 24-bit shaded colour into
  the 15-bit (BGR555) framebuffer, the PSX GPU adds a signed 4x4
  ordered-dither offset per pixel before truncating each channel to 5 bits.
  The shader helper `PSX_DITHER_WGSL` (prepended to every shaded 3D shader)
  reproduces it and mirrors the unit-tested CPU `psx_dither` module; the
  composed shader sources are naga-validated in the engine-render test suite.

<a id="retails-dither-law-stated-separately-from-the-ports-default"></a>

### Dithering

<a id="retail-dither-is-on-at-boot-and-script-controlled"></a>

#### Dithering in retail

The GPU's `dtd` bit is stored in the DRAWENV byte at `+0x2A` of each of the two draw
environments the frame-begin driver swaps. Dither is on at boot, and scripts can change
it. Four sites write or load it, read off the disassembly:

| Site | Instruction | Effect |
|---|---|---|
| `0x8002004C` | `sb zero, 0x2a(a0)` | DRAWENV pair initialiser (`FUN_80020038`) stamps `dtd = 0` |
| `0x80017208` / `0x80017210` | `lbu v1, -0x459a(v1)` / `sb v1, 0x2a(v0)` | frame-begin driver `FUN_80016B6C` **re-stamps** `dtd` from `_DAT_8007BA66` every frame, indexing the pair by `gp+0x434` at stride `0x74` |
| `0x8001D520` | `sh s2, -0x459a(at)`, `s2 = 1` | boot (`FUN_8001D424`) writes `1` to `_DAT_8007BA66` |
| `0x801E350C` | `lbu v1, 0x1(s6)` / `sh v1, -0x459a(v0)` | field-VM opcode takes a one-byte script operand into `_DAT_8007BA66`, then advances the VM PC by 3 |

The initialiser's `dtd = 0` never survives a frame: the per-frame refresh
overwrites it from the global, the global boots at `1`, and a scene script
can flip it. `FUN_80026CE4` reads the same global as an `lh` and passes it to
the mode-`0x15` STR packet submit, so the FMV blit path honours the same bit.

<a id="port-off-by-default-by-choice"></a>

#### Dithering in the port

The port draws without dither by default. That is a project decision about the default
look; turning `set_psx_mode` on reproduces the retail bit.

## Affine UV interpolation (always on)

Per-vertex UVs interpolate linearly in screen space, with no perspective-correct
division, on every path in every mode. This causes the texture warp on retail surfaces
with steep depth gradients: the GP0(0x24)-class triangle commands transmit only `(u, v)`
per vertex and the rasteriser does not divide by `1/w`.

- **Native:** WGSL `@interpolate(linear)`, a static qualifier on the vertex-output
  struct, not a uniform-driven branch. The baked per-prim colour has the same qualifier,
  because PSX gouraud interpolation is affine too, on the VRAM mesh and on the
  untextured colour mesh alike. A perspective-correct colour darkens the Baka duel's
  additive floor glow, a fan on the floor plane, toward the camera.
- **Browser:** GLSL ES 3.00 lacks `noperspective`, so the vertex shader in
  `site/js/webgl-shaders.js` writes the UV and the gouraud colour
  premultiplied by clip `w`, alongside `w`, and the fragment shader divides.
  Perspective-correct interpolation of `a * w` over `w` is the screen-linear
  interpolation of `a`.
- **Android:** the same identity in WGSL. The Adreno 830's `NoPerspective` interpolation
  scrambles the PSX look's textures (skin as green speckle, floor texels smeared in
  rows) while the geometry stays correct. The Android build therefore leaves
  `uv_affine`, `prim_color` and `prim_bary` to perspective interpolation, writes each
  times clip `w`, and multiplies the interpolated `1 / w` (`@builtin(position).w`) back
  in at the fragment entries (`shaders::with_affine_emulation`, applied where the module
  is made). Every entry that reads one of the three has to open on `affine_inputs`. That
  includes the ambient-occlusion pre-pass, which cuts the same clear texels out of
  plants and railings as the opaque pass. On the desktop the emulated build draws the
  same picture to within a handful of pixels a frame; the desktop and browser builds
  compile the source as written. A saturated colour per primitive with ground texels
  smeared along rows is a fault of the widened stage, not of the driver
  ([renderer-port.md](../renderer-port.md#widescreen-enhancement-not-retail)). With the
  shaders built per picture mode (the next item) the Adreno 830 draws the same battle
  and field frames with the emulation and without it, so the oversized shader caused the
  scrambling. The emulation stays on for the drivers nobody has measured.
- **Android, the Adreno vertex-stage miscompile:** given the VRAM-mesh shader whole,
  including the branches that imitate PCSX-Redux, the Adreno 830's compiler
  (`E031.47.18.30`) returns a vertex stage that loses the colour attribute on some
  corners. A fight's ground shadows, discs fanned from a centre, come out as black
  wedges, faces and clothes as bright or black triangles, and a blended layer can go
  missing. The clip positions are right. Any edit to the stage changes which corners
  fail, and so does turning wgpu's runtime checks on or off, so rearranging the source
  does not fix it. Built for one picture mode at a time (`renderer/look.rs`, on every
  platform) the stage is small enough. Battle and field frames then match the desktop's
  to under 0.01% of pixels at every guard level, and a pipeline takes that compiler 0.8
  to 1.6 s instead of 5 to 10 s. The stage-effect shaders (`renderer/stage_links.rs`),
  which draw the shadows, are built for the clean picture alone.
- **Android, a reject inside a branch:** in PSX mode the same compiler dropped
  primitives that no reject test drops, a summon's light beam among them, where
  `vs_main` moved the vertex inside `if near_rejected(..) || masked(..)`. Each test now
  sets a value and one `select` at the end moves the vertex (`vram_mesh.rs`,
  `PRIM_REJECTED_CLIP`). The desktop's picture is the same either way.
- **Android, two constant tables in one stage:** the same compiler reads one
  function-local `array` of constants through another of the same size. PSX mode's
  dither used the PCSX-Redux offsets in place of the console's, and was half a 5-bit
  step too bright. The matrices are packed into words and shifted out
  (`psx_dither_cell`).
- **Android, the Adreno 730 compiler crash:** on an Adreno 730 (driver `0615.98`)
  creating the VRAM-mesh pipeline kills the process inside the driver's compiler
  (`SIGSEGV` under `CreateQGLCShader`, in `vkCreateGraphicsPipelines`), before the first
  frame; the textured-mesh pipeline from the same prelude compiles. (wgpu's Vulkan
  backend compacts each stage's SPIR-V to its entry's call tree, so the module's many
  entry points are not the cause.)

  The pipeline probe (`renderer/pipeline_probe.rs`, `run_pipeline_probe`) finds the
  trigger on the device. It names each pipeline it creates in a marker file first, so a
  launch that dies leaves the name for the next to record. It replays one plan over the
  record: the full pipeline, the same without wgpu's runtime checks, each stage alone
  against a minimal partner, then a binary search over each crashing stage's helpers in
  call order. The search finds the function whose own body the crash needs, because
  stubbing every helper from some point on removes the crash exactly when that point is
  at or before it. The finished plan's workaround (runtime checks off, or the culprits
  stubbed) applies to the VRAM-mesh modules the game then creates. An Android build runs
  it only when made with `LEGAIA_DIAG_PIPELINE_PROBE` set or with the system property
  `debug.legaia.pipeline_probe` at `1` (`reset` starts over). On that phone the
  GPU-driver guard's level 2 (no matrix passed by value) clears the crash and the field
  renders; level 1 (runtime checks off) dies at the same fault address as the modules as
  written.
- **Android, the GPU-driver guard:** every Android build names each pipeline in a marker
  file under the pipeline-cache directory while it creates it (`renderer/gpu_guard.rs`).
  A marker left at start-up means that the last launch died in the driver while creating
  that pipeline, and raises the guard for every module created after it. Level 1 turns
  wgpu's runtime checks off (no index clamps, no loop bounding). Level 2 also rewrites
  every helper that took the projection matrix by value to read `u.mvp` itself, as Dawn
  does for every Qualcomm driver.

  The level never falls on the same driver, a death at the top level is logged rather
  than escalated, and a new driver starts over, so the guard cannot loop. Each level
  draws the same picture as the one below, so a launch the user killed mid-build costs
  nothing visible. (A desktop PSX town and battle frame are identical at all three, and
  `every_gpu_guard_level_draws_level_zeros_picture` checks that the VRAM-mesh cells'
  colour and depth stay bit-identical.) The launcher shows one line while a level is in
  force; `LEGAIA_DIAG_GPU_GUARD` forces a level on any host. Builds under way when the
  app leaves the foreground drop their markers, so a process ended in the background is
  not counted as a crash. A phone whose driver never crashed, such as the Adreno 830,
  builds the modules as written.
- **The guard's driver key:** the guard keeps the adapter's pipeline-cache
  key (`name vendor:device driver driver_info`) folded to one line, every
  run of whitespace one space (`driver_key`). An Adreno's `driver_info`
  spans four lines, the last an empty `Driver Branch:` field, and the
  record is line-based, so an unfolded key would never match the adapter
  again. A record without the `format 2` line names the same driver when its
  key is a whole-word prefix of the folded one.
- **How the guard climbs, by GPU family:** most GPUs go up one level per launch that
  died. An Adreno 7xx goes from level 0 straight to level 2, since the Adreno 730
  crashes at level 1 at the same fault address as at level 0. An Adreno 8xx goes to
  level 1 on any death, but on to level 2 only when a pipeline that raised it to level 1
  ends a launch again at level 1 (`raised-by` in the record). The matrix rewrite changes
  the vertex stage that GPU's compiler once miscompiled, and a compiler crash repeats on
  its pipeline where an unrelated end of the process does not.
- Texture page (`tsb`) and CLUT base address (`cba`) stay
  `@interpolate(flat)`: they are per-primitive in retail.

## `set_semi_blend` - semi-transparency blend modes

`set_semi_blend` turns on PSX per-prim blending on the VRAM-mesh (textured) and
colour-mesh (untextured) paths, staged into `MeshUniforms.flags[1]`. It is independent
of `psx_mode` and on by default: retail's GPU always blends ABE prims, so field water
(the Hunter's Spring fountain), glass and additive effects composite correctly in the
clean render too. Off draws every ABE prim opaque. The four equations and the per-texel
STP rule are [`shading.md` step 6](../shading.md#step-6-semi-transparency); this section
describes how the port implements them.

### Which prims blend

A prim is semi-transparent when its packet ABE bit is
set (the TMD group mode byte's bit 1). The `legaia_tmd::mesh` builders pack
that bit into bit 15 of the per-vertex TSB attribute (unused by the TMD TSB
encoding). The equation comes from texpage ABR (TSB bits 5..=6).

### Textured prims: two passes

With one fixed blend state per pipeline, the
per-texel split needs two passes. The opaque pass draws every triangle and
discards STP texels of semi-transparent prims; a blend pass re-draws only
the semi-transparent triangles (a per-ABR-mode index tail appended at upload
time), discarding everything except STP texels. The blend pass applies the
same `NCLIP` winding rejection as the opaque pass (`blend_pass_color`):
retail's prim leaves cull a semi-transparent prim's back face too, and
without it an open translucent strand blends twice.

**Untextured (`F*` / `G*`) prims** have no per-texel gate: an ABE prim
blends all its pixels. The colour-mesh vertex format carries a per-vertex
blend word (ABE bit 15 + ABR bits 5..=6, `psx_blend::pack_blend_word`) via
`Renderer::upload_color_mesh_blended`. With semi-blend on, the opaque colour
pass discards ABE prims and a per-ABR-mode blend pass
(`psx_blend::append_semi_tail_words`) re-draws them with the prim colour as
`F`. Untextured TMD prims carry no texpage: the GPU blends them in the ABR its
texpage register holds, which the last `E1` or the last textured polygon set
([renderer-port](../renderer-port/psx-rendering.md#the-gpu-carries-its-draw-mode)). For every
untextured semi prim the port draws that is mode 0. `upload_color_mesh`
without blend words keeps every prim opaque.

### Pipelines

There is one blend pipeline per mode, per path, each with its own fragment entry
(`psx_blend::blend_entry`). The foreground is added with a factor of one, and the entry
writes the foreground term. Off PSX mode that is `F` scaled by the mode's factor (`0.5`
for mode 0, over a background factor of `0.5` from the blend constant; `0.25` for mode
3), with mode 2 via reverse-subtract. Blend draws depth-test `LessEqual` without writing
depth and run after all opaque scene draws.

<a id="psx-mode-blends-at-the-gpus-5-bit-precision"></a>

### Blending at 5-bit precision

The GPU blends on 5-bit channels and truncates
([shading](../shading.md#step-6-semi-transparency)); a float blend over the same two
pixels keeps the half step mode 0 drops and the fraction mode 3's `F / 4` drops. A
fixed-function blend cannot floor, but it does not need to. Every PSX-mode write leaves
a channel `v` whose 5-bit value is `v >> 3` (the dither's `(c5 << 3) | (c5 >> 2)`, a
texel's `c5 * 255 / 31`), so a blend only has to put its result in the right 8-wide bin.
In PSX mode each blend entry writes the term that does that, and the background adds its
own low bits:

| ABR | console | term written | PCSX-Redux instrument |
|---|---|---|---|
| 0 | `(B + F) >> 1` | `4 * F` over `0.4985 * B` | untextured flat `8 * (F >> 1)`; Gouraud `4 * ((m >> 1) + d) / 4` |
| 1 | `min(B + F, 31)` | `8 * F` | Gouraud `8 * ((m + d) >> 3)` |
| 2 | `max(B - F, 0)` | `8 * F` | Gouraud `8 * ceil((m - d) / 8)` |
| 3 | `min(B + (F >> 2), 31)` | `8 * (F >> 2)` | Gouraud `8 * (((m >> 2) + d) >> 3)` |

`m` is the 8-bit foreground and `d` the dither offset `0..7` of the
PCSX-Redux software GPU, which sums a Gouraud foreground with the background
in 8 bits before its dither. A flat textured polygon it walks in pixel pairs
(`getTextureTransColShade32`): mode 0 is then the console's average,
`(128 * B + t5 * c8) >> 8`, and mode 3 quarters the texel before the
modulate, `((t5 >> 2) * c8) >> 7`.

Neither of its textured paths saturates the modulate before the blend: it clamps only
the sum. A packet colour above `0x80` therefore reaches that emulator's blend at up to
twice the texel (`m` up to `(31 * 255) >> 4 = 494`, `psx_blend::PCSX_MODULATE_MAX`),
where the console saturates the foreground at `31` first. Viguro's arm-12 ground ring (a
mode-3 `0x3E` at colour `(8, 246, 8)` over texel `G = 21..28`) is an example. It adds
`10..13` levels of green in a PCSX-Redux recording's frame, not the `7` a saturated
foreground allows, and that frame's ordering table, walked over its VRAM, reproduces the
pixel only unsaturated. The port's PCSX-Redux rule therefore blends the raw modulate on
both paths.

The halving `(B >> 1) + (F >> 1)` applies to that emulator's untextured flat polygon
(`getShadeTransCol`) and its sprite (`getTextureTransColShadeSemi`); the text pass uses
it, and the 3D and screen-primitive passes use the polygon's. Mode 0's background factor
is slightly under one half (`psx_blend::MODE0_PSX_BLEND_CONSTANT`) so a background at
the top of an odd bin does not round into the next one. The unit tests run every level
of every bin through each mode's blend state with an 8-bit target's rounding against
`psx_blend::gpu_blend5`, `psx_blend::pcsx_blend5` and `psx_blend::pcsx_dithered5`.

The rule is passed in `psx_params.z` on the mesh passes (`2` the console, `3` the
PCSX-Redux texel rule), in a flag bit the renderer adds to each screen-overlay vertex at
staging, and in a pipeline constant on the text pass (`Renderer::psx_blend_rule`). A
blended channel can be anywhere in its bin, so the native target's present and capture
read the frame as the 15-bit framebuffer it models (`fs_scanout15`,
`psx_blend::scanout15`) unless an enhancement pass (SSAO, bloom, spatial
post-processing, the volumetric fog) has drawn a smooth term over it. The play page's
blend passes write the console's terms (`semi_out` in `webgl-shaders.js`, the
screen-primitive pass in `play-app.js`, `TmdRenderer._setSemiBlend`); it presents its
blended bins as they are.

<a id="ordering-is-per-primitive-mirroring-the-ordering-table"></a>

#### Ordering per primitive

Each semi prim's depth key is its model-space centroid's clip-space `w` under the draw
MVP (`psx_blend::prim_depth_key`). By MVP linearity this equals the average of its
vertices' clip `w`, which is the GTE avg-Z the OT bins on. All semi prims across all of
a scene's draws (textured + untextured in one list) blend far to near regardless of draw
boundaries. Keys are snapped to a whole `SZ` (`psx_blend::snap_depth_key`), because
retail's `OTZ` is an integer while the port's key is an `f32` that two matrix chains can
compute a thousandth apart. Equal keys form one bucket and draw later-submitted-first,
the retail LIFO bucket order. Per-prim metadata (`psx_blend::SemiPrim`) is recorded once
at mesh upload; the per-frame ordering list reuses one renderer-owned buffer, and
contiguous same-draw, same-mode tail runs coalesce into single indexed draws
(`psx_blend::coalesce_sorted`).

The `psx_blend` module holds the pure mapping - ABR extraction, blend-word
packing, blend-state selection, index partition, ordering list, and the CPU
reference `blend_apply` - unit-tested against the PSX equations.
