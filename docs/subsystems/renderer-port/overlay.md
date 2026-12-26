# Port renderer: the screen-space overlay pass

Part of [the port's wgpu renderer](../renderer-port.md): how the composited screen primitives, text and sprites draw over the scene.

There is one stage for every window size. Every 2D draw and the 3D pass's viewport
(`scene_viewport_for`) use the 320x240 stage that `pause_menu::stage_transform` centres
at the largest integer scale the surface fits, up to `BOOT_UI_STAGE_MAX_SCALE` (16x).
The frame around it is therefore under one stage step on each axis: a 960x720 window on
a 2x HiDPI desktop (1920x1440) is the stage at 6x with no border, and a 1.5x one
(1440x1080) is 4x inside an 80 / 60 px frame.

The tint is retail's 5-bit one. The text / sprite shader tints every quad through
`ui_tint`, WGSL generated from `legaia_render_kernels::ui_tint`, the same kernel the
browser page tints its atlas copies with. The texel is truncated to 5 bits, multiplied
by the colour, and truncated again (`(T5 * C) >> 7`). A font drop shadow under a known
ink is drawn as that ink's own CLUT entry, not as a multiply of the fill
([dialog font](../../formats/dialog-font.md)). The truncation is the
pipeline-overridable `UI_QUANTIZE`; the renderer keeps both pipeline sets and
`Renderer::set_ui_psx_tint` picks one, retail by default.

[`screen_overlay`](../../../crates/engine-render/src/screen_overlay.rs) implements
`RenderTarget::ScreenOverlay`. A `ScreenPrim` is either a textured `POLY_FT4`
(`ScreenQuad`: four screen corners + UV/CLUT/texpage + a 24-bit modulation colour) or a
solid/blended `FlatQuad`, each with an OT `ot_index`. `order_primitives` reproduces the
retail `AddPrim`/`DrawOTag` walk: farthest bucket first, later-submitted-first within a
bucket (the same convention as `psx_blend::sort_blend_list`). `build_geometry` emits a
flat NDC vertex/index buffer plus a run list coalesced by blend class, which the
renderer uploads once per frame and draws one indexed run at a time (opaque pipeline or
the matching per-ABR blend pipeline).

Semi-transparency is per texel, as on the GPU. A semi run draws twice: its textured
prims' STP-clear texels solid through `fs_semi_opaque`, and then the STP-set texels plus
every pixel of its untextured prims through the blend pipeline. The play page's
screen-prim pass (`u_stp_pass`) and the CPU version `screen_prim_raster` apply the same
rule. Blending every texel instead is visible: the fishing HUD draws an additive `m`
glyph under its LINE plate, which retail's all-STP-clear palette hides and a whole-quad
blend shows through the digits.

`build_geometry` then merges runs where the picture allows (`batch_runs`). A quad takes
the first run of its class at or after the run of every earlier quad it overlaps (the
run after it, where the two may not share one), so quads that cover no common pixel no
longer cost a draw each. A semi-transparent run moves as a whole, since its two passes
group its quads, and two semi runs that overlap never merge. Every pixel sees its
primitives in the same order and pass grouping as unmerged; only the draw count falls.
The merge exists for the battle-entry shatter: each tile's four blended and six opaque
faces sort among every other tile's. Unmerged, that is a run or two per quad (1,242 GL
draw calls in one frame at 4:3, 2,385 at 16:9 with the margin columns); merged, it is
about a hundred runs.

The corner projection is ported in
[`billboard`](../../../crates/render-kernels/src/billboard.rs) (`FUN_800195a8`).
`project_billboard` transforms a center point to view space under the ambient camera
(MVMVA, low-halfword wrap), adds the four ±half-size corners, optionally spins them
in-plane (`Rz` from the 12-bit PSX angle space), and perspective-divides each (RTPT×3 +
RTPS). It returns the screen corners in the exact order the retail `POLY_FT4` packet
consumes, plus the OT-bucket depth. The divide is the GTE's UNR reciprocal and each
stored corner is saturated to the SXY FIFO's signed 11 bits, both through the same
kernels the `Camera::transform` COP2 oracle is pinned against. A behind-camera corner
therefore takes the hardware's `0x1FFFF`-quotient smear, not a sentinel.
`afterimage:: project_streak_corners` reproduces the streak caller's invocation
(`+0x120` Y push, dynamic half-width, half-height `0x100`). `psx_sin` / `psx_cos`
reproduce the retail `RotMatrix*` trig LUT, `trunc(4096·sin(2π·a/4096))`, pinned
entry-for-entry by the disc-gated `gte_sin_lut_real` oracle in `engine-shell`.

A `ScreenQuad` also has an optional per-vertex `gouraud` array, which makes it a
`POLY_GT4` instead of a `POLY_FT4`. The transition styles need it: a built transition
quad has separate top-edge and bottom-edge colours, and the visible effect is the
gradient between them.

Two render targets use the pass. `RenderTarget::ScreenOverlay` is the whole-frame form:
it clears and draws nothing but quads. `RenderTarget::SceneWithScreenPrims` is the
compositing form, which draws the ordered quads on top of a `Scene` in the same frame.
The game needs the second form, since a streak over a battle scene or a transition strip
over a field scene cannot be expressed by the first. The split is specific to the port:
in retail, 3D primitives and screen-space packets share one ordering table and one
`DrawOTag` walk.

<a id="a-casts-frames-build-on-earlier-ones"></a>

A cast's frames build on earlier ones. A retail battle frame's farthest bucket normally
contains an opaque black rect. An arm that arms the wash puts the subtractive quad there
instead, so that frame's additive layers sum over the frames before
([cast modules](../cast-module/port-presentation.md)). The quad's colour is the armed
one times the frame's step, each channel clamped to `0xFF` (`FUN_80046978`,
`0x80046994..0x800469EC`): Ozma's `0x101010` subtracts `(64, 64, 64)` on a step-`4`
frame and `(48, 48, 48)` on a step-`3` one (`World::cast_armed_wash_prim`).

`Renderer::set_frame_persist` reproduces this on the native target, the one target that
is kept from frame to frame. While `World::cast_frame_persists` is true, each frame
loads an earlier frame instead of clearing, and a capture seeds from the same one.
Retail's earlier frame is the same display page two game frames back. The renderer
therefore keeps a ring of presented frames and reads the one two battle frames back
(`World::cast_frame_persist_vsyncs`, `Renderer::set_frame_persist_depth`); building on
the last frame instead fills the buffer eight times too fast. Two frames are twice the
running frame's span: eight vsyncs at the step `4` a heavy arm runs at, ten when a
streaming clip runs each pass a vsync past its step. Genocidal Cannon's arm 6 runs at
that span. Read at a fixed eight, its white decayed off a page one frame newer than
retail's, a frame ahead of the recording: the mid-cast film's arm 6 reads `.975` at
eight and `.993` at two spans.

The page flips once a battle frame, however many vsyncs the frame spans. The frame-end
pass `FUN_80016B6C` waits its `VSync` (`0x800171C0`), puts the display and draw
environments of page `gp+0x434` (`PutDispEnv` at `0x80017230`, `PutDrawEnv` at
`0x80017254`), toggles the page (`0x8001727C..0x80017284`) and draws the table
(`0x80017288`). The page two back is therefore found by the frames' own starts
(`BattleState::frame_start_ticks`), not by twice the running frame's span. Under the
span rule a frame after an overrun runs a vsync shorter than the one before, and twice
its own span read the frame before last on its closing vsync. Thunder Storm's arms 4 to
6 showed the previous frame's white burst there
(`battle_chitei2_gilium_thunder_storm_mid_cast` `.849` with the span rule and priced
frames, `.960` read by the starts, `.965` by default). Grade `disassembly` for the flip,
`capture` for the films. The frame step is
[a table read off a recording](../battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is),
not a measurement of the running frame's cost.

The ring is kept from the moment a cast module is resident, not from the first
persisting frame (`Renderer::set_frame_ring_keep`, `World::cast_module_resident`). An
arm that arms the wash does so from its own body, a pass after the arm before it set the
phase, so the run's first persisting frame reads a page two passes back that predates
the run. When it was seeded from the last frame instead, it read the run's own first
frame: Thunder Storm's arm 4 drew its second pass on its first pass's white, where
retail's other page still had the dark frame before the arm (luma `231` against `144` on
the left edge). With the ring kept, the two pages differ as retail's do and arm 4 reads
`.862` against `.839` on `noaru_gilium_lv2_thunder_storm`.

<a id="a-super-arts-frames-build-on-earlier-ones"></a>

A Super Art's frames do the same, because the cast modules are not the only code that
arms the wash. The tint pass `FUN_80050120` ends by arming its own
(`0x80050840..0x800508B4`). It calls `FUN_8004695C(0x141414)` when the backdrop pair's
weight `+0x78` reads the full `0x1000`, the pass has just skipped its colour stores (bit
3 of `0x1F800394` clear, the ambient on its floor) and `ctx[+0x243] == 2`. The latch
reads `2` under a Super or Miracle Art's solo clip, so once the stage has faded to black
each frame builds on the page two frames back, darkened by `0x141414` times the step
(`World::tick_battle_ambient` sets `BattleState::art_wash_armed`;
`World::cast_armed_wash` returns it after a resident module's own).

Tri-Somersault's finisher shows it: retail keeps the previous pages' pink flare and its
numeral on screen, fading, so two `419`s are stacked where a cleared frame draws one.
The ring fills while the latch reads `2` (`World::battle_frame_ring_keep`, which both
hosts' ring-keep reads), since the latch rises at the solo commit, long before the
backdrop is out. `LEGAIA_DIAG_NO_ART_WASH=1` leaves it unarmed (a probe). On the arts
films' `--retail-steps` replays the wash raises Tri-Somersault (its state `0x1F` most),
Dragon Fangs and Super Ironhead. Grade `disassembly` for the arm, `capture` for the
films.

The play page does the same under PSX rasterisation. `LegaiaPsxTarget`
([`webgl-psx-target.js`](../../../site/js/webgl-psx-target.js)) keeps the same ring.
`renderAssembled` asks it for the picture at the scene's clear (after the frame's ticks,
through `play_cast_frame_persists`) and reads it as deep as
`play_cast_frame_persist_depth` says, and `play_cast_module_resident` keeps the ring
filling while one may be asked for. The ring's size, the depth's clamp and the slot a
read uses come from the shared kernel (`render_kernels::frame_persist`), which the
native ring reads too. Bloom turns the persistence off on both hosts, since it reads the
frame it adds to.

The page's text layer is a separate canvas, so a name plaque's letters do not enter the
ring as the window's do. The window's own target and the browser's clean-rasterisation
canvas still clear: there the additive arms draw dimmer than retail. Both hosts advance
the ring once per drawn frame, which is a vsync only on a 60 Hz display.

**Backdrops draw first.** A screen primitive whose four corners are at the far plane
(`ScreenPrim::is_backdrop`) is one that retail links into the farthest bucket: PROT
0898's cast colour wash (`ot + 0x3FFC`) and the overworld sky band. Composited after the
3D pass, a far-plane depth test keeps it off opaque geometry but not off a blended
primitive, which writes no depth, so a wash drawn there erases every additive effect
over the sky. Both hosts split the under list (`screen_prim::split_backdrop`) and draw
the backdrops in the scene pass after the clear and before the first 3D draw: the native
renderer's `draw_screen_overlay_backdrop_runs`, the play page's `preSceneHook` on
`renderAssembled` (`play_screen_prim_backdrop_run_end` names the span).

The primitives are authored in the **PSX display space** (320x240), not the
window: every retail emitter clamps against `0x140`/`0xF0`, so the renderer
hands `build_geometry` that space and the overlay stretches over the whole
surface.

Fixed-point GTE math helpers (`q3.12` rotation, `q19.12` translation) are in
[`gte`](../../../crates/render-kernels/src/gte.rs), wgpu-free in `legaia-render-kernels`
so the browser play page links the same arithmetic. Production rendering still uses f32
wgpu math; the module is the reference for retail-correct fixed-point arithmetic when
re-targeting captured GTE traces.
