# The port's wgpu renderer

How [`legaia-engine-render`](../../crates/engine-render/README.md) draws a frame: the PSX-mode rasterisation switch, the enhancement passes, the screen-space overlay, the VRAM capture path, the battle HUD and menu pipelines, the frame profiler and the retail draw-decision kernels kept as reference ports. Retail's own renderer is [`renderer.md`](renderer.md); how a pixel gets its colour is [`shading.md`](shading.md).

## PSX-style rendering

- [Port renderer: PSX-style rendering and semi-transparency](renderer-port/psx-rendering.md) - the PSX rasterisation traits, the semi-transparency passes, the GPU's draw mode and dither parity.
- [Port renderer: the native target](renderer-port/native-target.md) - drawing every pass at the display's own 320 x 240 and magnifying it.
- [Port renderer: lines, interpolation and register rounding](renderer-port/gpu-rules.md) - the line walk, the GPU's interpolation, far-arm fans, floored registers, flagged colour words and what each mode still leaves.
- [Port renderer: integer placement of bodies](renderer-port/posed-bodies.md) - battle bodies and other battle placements on the GTE's integer path.
- [Port renderer: draw order by ordering-table link](renderer-port/link-order.md) - the field's and the battle's per-primitive link order.

Anchors kept for inbound links:

- <a id="the-native-target"></a>[The native target](renderer-port/native-target.md)
- <a id="the-field-sorts-by-each-primitives-link"></a>[Draw order on the field](renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)
- <a id="the-battle-sorts-by-each-primitives-link"></a>[Draw order in battle](renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)

<a id="enhanced-lighting-enhancement-not-retail"></a>

## Enhanced lighting (enhancement)

- [Port renderer: enhanced lighting, occlusion fade, fog and bloom](renderer-port/enhancements-lighting.md#enhanced-lighting-enhancement-not-retail) - the lighting, camera-occlusion fade, ground fog and bloom enhancements.

<a id="camera-occlusion-fade-enhancement-not-retail"></a>

## Camera-occlusion fade (enhancement)

See [Port renderer: enhanced lighting, occlusion fade, fog and bloom](renderer-port/enhancements-lighting.md#camera-occlusion-fade-enhancement-not-retail).

<a id="volumetric-ground-fog-enhancement-not-retail"></a>

## Volumetric ground fog (enhancement)

See [Port renderer: enhanced lighting, occlusion fade, fog and bloom](renderer-port/enhancements-lighting.md#volumetric-ground-fog-enhancement-not-retail).

<a id="bloom-enhancement-not-retail"></a>

## Bloom (enhancement)

See [Port renderer: enhanced lighting, occlusion fade, fog and bloom](renderer-port/enhancements-lighting.md#bloom-enhancement-not-retail).

<a id="temporal-anti-aliasing-and-upscaling-enhancement-not-retail"></a>

## Temporal anti-aliasing and upscaling (enhancement)

- [Port renderer: anti-aliasing, upscaling and spatial post-processing](renderer-port/enhancements-aa.md#temporal-anti-aliasing-and-upscaling-enhancement-not-retail) - temporal AA, DLSS, SMAA / FXAA, sharpening and the colour grade.

<a id="spatial-post-processing-enhancement-not-retail"></a>

## Spatial post-processing (enhancement)

See [Port renderer: anti-aliasing, upscaling and spatial post-processing](renderer-port/enhancements-aa.md#spatial-post-processing-enhancement-not-retail).

<a id="display-filter-enhancement-not-retail"></a>

## Display filter (enhancement)

- [Port renderer: display filter, texture filtering and SSAO](renderer-port/enhancements-filters.md#display-filter-enhancement-not-retail) - the CRT / scanline / LCD display filter, texture filtering and screen-space ambient occlusion.

<a id="texture-filtering-enhancement-not-retail"></a>

## Texture filtering (enhancement)

See [Port renderer: display filter, texture filtering and SSAO](renderer-port/enhancements-filters.md#texture-filtering-enhancement-not-retail).

<a id="screen-space-ambient-occlusion-enhancement-not-retail"></a>

## Screen-space ambient occlusion (enhancement)

See [Port renderer: display filter, texture filtering and SSAO](renderer-port/enhancements-filters.md#screen-space-ambient-occlusion-enhancement-not-retail).

<a id="widescreen-enhancement-not-retail"></a>

## Widescreen (enhancement)

- [Port renderer: widescreen](renderer-port/widescreen.md) - horizontal-plus widescreen, the cull widening and the window framing.
- [Port renderer: UI layout presets](renderer-port/ui-layout-presets.md) - the data-driven presets that place the HUD, windows and menus in a widescreen picture, and the `ui_layout.toml` a modder can write.
- [Port renderer: UI layout internals](renderer-port/ui-layout-internals.md) - how the presets follow windows, slides and glides.

## Screen-space overlay pass

- [Port renderer: the screen-space overlay pass](renderer-port/overlay.md) - how the composited screen primitives, text and sprites draw over the scene.

<a id="landing-a-drawn-frame-back-in-vram"></a>

## Copying a frame into VRAM

On the console the framebuffer *is* VRAM: the display area is a rect inside the same
1024x512 halfword page textures are read from, so a primitive can sample pixels the GPU
drew moments earlier. The renderer otherwise only copies the software page *to* the GPU;
[`vram_capture`](../../crates/render-kernels/src/vram_capture.rs) (wgpu-free, in
`legaia-render-kernels`) adds the missing direction. `blit_rgba_into_vram` quantises an
RGBA8 readback to BGR555 and writes it into a `psx_tim::Vram` rect, and
`Renderer::capture_into_vram` connects that to `capture_rgba`. The write goes to the
CPU-side page, so `move_image`, `region_has_data` and the VRAM parity oracle all see the
capture.

The quantisation is exact: the shaders' last stage expands a 5-bit channel as
`(c5 << 3) | (c5 >> 2)`, so `byte >> 3` recovers `c5` for all 32 values. A capture at
the native 320x240 is not resampled; a window-sized frame is point-sampled down.

`FIELD_CAPTURE_ROWS` / `FIELD_CAPTURE_COLS` name the two 15-bpp rects the transition's
texture-page words decode to, each spanning VRAM columns `320..=639` on its own row.
Only **`FIELD_CAPTURE_COLS` is a capture destination**: the rows rect is the
intermediate the curtain's column pass renders into every frame, and no style samples it
from the capture. Inside the columns page the frame is written four rows down
(`FIELD_CAPTURE_LAND`, retail's drawn-row-to-`v` offset), and the rows around it are
cleared to transparent (`FIELD_CAPTURE_CLEARS`), as the transition init does
([where the capture is written](battle-stage-camera/intro.md#where-the-capture-lands-in-the-page)).

## The field ripple

`FUN_801D7EA0` (PROT 0897) is a frame-buffer effect and builds no geometry. For each
display row `i` in `4 .. 0xE4` it copies row `i` of the frame just drawn to the scratch
row `(0, 1)` with a `MoveImage`, clears the row near-black with a `LINE_F2`, and draws
the copy back as two one-row `POLY_FT4`s: `u 0 .. 255` over `x_a .. x_b` and
`u 255 .. 319` over `x_b .. x_c`. All of this goes in the OT layer the script names (`2`
at every site), so it warps whatever sorts deeper and leaves the text over it alone. The
extents follow the sine table
([world-map.md](world-map/render-dispatch.md#gate-arm-chain---fun_801d1344---fun_801d8258),
`world_map_horizon::emit_horizon`). Three scenes have scripts that raise it: `ropeway`,
`rugi` and `uru`.

The port draws it as a separate pass, `renderer/field_ripple.rs`.
`Renderer::set_field_ripple` takes the frame's rows (`World::field_ripple_rows`), and
the 3D half is then drawn into an offscreen input. One fullscreen draw writes each pixel
of the first 224 display rows from its own row of that input, at the column the band
maps it to, and black outside `x_a .. x_c`. The output goes to the spatial post chain's
input or to the presented frame. In a widened view the band's two slopes continue to the
view's edges, so the margins sway with the column and nothing inside the view is
cleared. The screen layers and the text draw after it.

On the PSX native target a display pixel is a target pixel and the column is the GPU's
truncated `u`; a larger clean frame applies the same map through the stage's scale. The
page's `webgl-field-ripple.js` is the same pass over a blit of its frame
(`play_field_ripple_rows`). A frame with no rows takes no extra pass, so every other
scene's picture is unchanged.

## Field-to-battle transition emitter

`battle_intro` owns the per-frame, per-style working set, between the transition state
machine in `engine-core` and the ordering table above. It seeds the selected style's
working set, advances it off the transition entity's own clock, and emits `ScreenPrim`s
plus the per-style fade. The emitter is wgpu-free and is in
[`legaia-render-kernels`](../../crates/render-kernels/src/battle_intro.rs), and both
hosts use it. [`src/battle_intro.rs`](../../crates/engine-render/src/battle_intro.rs)
here has the one renderer-bound wrapper, `update_field_capture`, which turns
`Renderer::capture_scene_rgba` output into the emitter's `land_capture_rgba` /
`refresh_captured_page` calls. The caller supplies the target it reads back: the play
window passes the frame it presents, screen layers and enhancement passes included, less
the transition's own primitives
([field capture](battle-stage-camera/intro.md#what-the-capture-holds)).

All five styles tick and all five emit: `emit_particle_field` (both particle
arms) plus `emit_spinup_ring`, `emit_tile`, `emit_swirl_band`, and
`intro_quad_to_screen` for the curtain.

The curtain has a second output. Its packet builder produces screen-space corners, so it
needs no projection step, but retail draws its two passes into two different places. The
column pass runs under a `SetDrawArea(320, 0, 320, 240)` that the row pass then samples
as texture pages `0x105` / `0x108`, so the effect is a render-to-texture and only the
row pass is on screen. `compose_curtain_intermediate` rasterises the column quads into
that rect on the CPU each frame (there is no render-to-VRAM target for a screen-space
quad list), and the one-shot field capture goes into the *columns* rect only.

The tile shatter, the default random-encounter style, also has all of its inputs traced.
The ten-face packet is `engine-vm`'s `tile_face_quads`. The projection and accept chain
is the FT4 handler's (`emit_tile`, with `euler_rot_psx` as the `FUN_80026988` port). The
4bpp shade page its side faces sample is `field_char_textures` entry 0, written again
into the transition's cloned page at capture time.

Two retail details are not reproduced. One is the dispatcher's depth-cue bank, for which
the screen overlay has no channel. The other is the frame-to-frame **accumulation**
every style uses: retail subtracts a small constant from the display buffer instead of
clearing, so its strips leave fading trails where the port's leave black.

## GTE register-transfer + memory ops

Beyond the cop2 instruction set the [`gte`](../../crates/render-kernels/src/gte.rs)
module has the four MIPS register-transfer ops (`MFC2` / `MTC2` / `CFC2` / `CTC2`) and
the two memory ops (`LWC2` / `SWC2`), so engines can replay a captured GTE trace without
re-deriving the cop2 register layout. `read_data` / `write_data` map the 32 cop2 data
registers (V0..V2 packed pairs, RGBC, OTZ, IR0..IR3, SXY-FIFO push slot `SXYP`, SZ-FIFO
entries, RGB-FIFO entries, MAC0..MAC3, packed `IRGB` / `ORGB`, `LZCS` / `LZCR`) to typed
register fields; `read_ctrl` / `write_ctrl` handle the 32 control registers. LWC2 / SWC2
go through a `Cop2Mem` trait: `VecMem` replays against captured RAM snapshots, and
`NullMem` is the default for tests that don't exercise memory.

## Battle HUD pipeline

`battle_hud_draws_for(font, frame, pen)` produces a `BattleHudDraws` for the in-battle
HUD: a `text` list sampling the dialog-font atlas and a `sprites` list sampling the
resident system-UI atlas. The view types `HudSlotView` / `HudPopupView` / `HudLogView`
keep the renderer independent of engine-core / engine-vm types, as `ShopRow` /
`level_up_draws_for` do.

The default surface is retail's, from the packet-pinned `engine-ui::battle_chrome`. At
rest it shows per-member roster panels (102x48 at `y 164`). For the acting member these
are replaced by the full-width active-actor bar at `(8, 188)`. Each shows the name, the
`HP` label, `cur` right-aligned with `max` running forward, and the same pair for `MP`,
with **no gauge bar**. A top-left plaque names the actor the frame belongs to. Retail
draws no monster gauge, so the plaque is also the port's whole monster readout.

Popups sit at slot_y - 16 (heal = green, crit = yellow, plain damage = cyan), and the
fade alpha multiplies into the text colour's alpha channel. The heal colour is used for
the fatal-decision restore, which retail pushes, and for every other restore under the
heal-numerals enhancement, for which retail shows no numeral. Monster rows, the LV / AP
tail and the "ENCOUNTER!" banner are diagnostic-only, behind `LEGAIA_DIAG_HUD`. Geometry
provenance, including which retail table the measurement falsified, is on
[`docs/subsystems/battle.md`](battle.md#the-drawn-surface).

HP and MP readouts are tinted by retail's **four-tier colour rule**
(`hp_bar_color_index` / `mp_bar_color_index`, ports of FUN_800349EC / FUN_80035EA8):
danger at `cur <= max >> 2`, caution at `cur <= max >> 1` or any active status flag,
normal above that, and, for HP only, a K.O. tier at zero. The native window uses it:
`engine-shell/.../window/hud.rs` calls this builder for every battle frame from the
`BattleHud` model that `window/battle.rs::sync_battle_hud_rows` refreshes.

Column offsets are measured: the bar's and the panel's from the display-list walk, the
diagnostic row's from retail-dialog-font advances. A disc-gated test walks all three
sets against the real font and catches a field that overruns the next column.

## Menu chrome

`menu_window_chrome_draws_for(rects, dst_rect, origin, scale)` is the reusable 9-slice
bordered-window primitive shared by every faithful menu panel. It composes the interior
fill and border of an arbitrary `(x, y, w, h)` stage rect from the resident system-UI
atlas tiles (`SaveMenuAtlasRects`, the same `PROT.DAT[0x018E0]` sprite sheet the save
screen builds). `scale_stage_text_draws(draws, origin, scale)` does the same for text:
it maps a menu's glyphs, laid out in 320×240 stage pixels, into surface coordinates, so
text and frame stay aligned at any window size. The field pause menu and its sub-screens
(status / spells / items / equip / arts) use both, framed by the play-window at the
placement rects documented in [`docs/subsystems/field-menu.md`](field-menu.md).

## Frame profiler

`profile` is an opt-in per-frame timing breakdown for `play-window`. It is off by
default. Every entry point then returns on one cached `bool`, so the instrumented call
sites cost a predicted branch per frame. Enable it with `LEGAIA_PROFILE=1`; a rolling
one-second summary goes to stderr:

```text
[profile] 1052.7 fps over 629 frames | frame avg  0.93ms p50  0.82 p99  3.49 \
  | draws 288+92 | tick 0.00 pose:actor 0.25 pose:prop 0.11 pose 0.01 \
    drawlist 0.02 acquire 0.08 uniforms 0.02 encode 0.33 submit 0.07 present 0.03
```

The stages divide the frame into `tick` (world sim), `pose:*` (per-frame mesh skinning +
upload), `drawlist` (building the scene draw list), then the renderer's own `acquire`
(swapchain wait), `uniforms` (per-draw uniform staging), `encode`, `submit` and
`present`. `draws N+M` is the scene's textured + untextured draw-call count, so the
`encode` cost can be attributed per draw. With SSAO on, `ssao` records the time to
encode its pre-pass and passes, which `encode` then excludes.

These variables make it a repeatable benchmark:

| Env var | Effect |
|---|---|
| `LEGAIA_PROFILE=1` | Enable the breakdown. |
| `LEGAIA_PROFILE_FRAMES=N` | Print a final summary and exit after `N` frames. |
| `LEGAIA_VSYNC=off` | Configure the surface with an uncapped present mode. |
| `LEGAIA_GPU=low` | Ask for the integrated graphics card where a machine has two; the default is the fast one. |
| `LEGAIA_PROFILE_SKIP=N` | Leave the first `N` frames out of the closing `[bench]` line. |

`scripts/ci/frame-bench.py` runs these over a fixed scene set
([`frame-bench.md`](../tooling/frame-bench.md)).

The stages are the main thread's. Setting `LEGAIA_DIAG_GPU_TIME=1` as well times the
graphics card: every render pass stamps its begin and end, and the run ends on a `[gpu]`
line of JSON with the milliseconds a frame by pass
([`gpu_time`](../../crates/engine-render/src/renderer/gpu_time.rs)). Each frame is read
back before the next, so the frame rate of such a run means nothing.

`LEGAIA_VSYNC=off` matters for measurement. With the default `AutoVsync` the frame time
is pinned to the display refresh interval and the whole cost of a frame falls in
`acquire`, so a vsync'd run measures the refresh rate, not the engine's own headroom.

<a id="frame-rate"></a>

**The most frames a second.** The window draws one frame per refresh of the display, because
presenting waits for it. There are cases where it does not wait: a graphics driver set to
ignore vertical sync, or a display server without a refresh. The loop would then draw as many
frames as the card can. `FramePace`
([`frame_pace.rs`](../../crates/engine-shell/src/window/frame_pace.rs)) sleeps after a
frame so that the average stays within 2% of the display's reported rate, or at 240 when the
system reports none. A frame that comes early after a late one is not held, so the wait is zero wherever the display
sets the rate. A minimised window draws nothing and ticks 60 times a second; a game paused by
*Pause when not focused* draws 30 frames a second, on the play page too. Captures, benchmarks and `LEGAIA_VSYNC=off`
are not held. The [*Frame rate limit*](engine/knobs-picture.md#frame-rate-limit) row holds the
window to 120 or 60 frames a second where that is below the display's rate, and
[*Low latency*](engine/knobs-picture.md#low-latency) sets how many finished pictures wait for the display.

Skinned actors are memoised, not rebuilt. A field NPC's ANM clip is a
short loop over a fixed set of poses, so the skinned mesh for a given
`(placement slot, clip frame)` is a constant. `play-window` skins and
uploads it on the first visit to that frame and reuses the GPU buffers
afterwards; the playhead still advances every frame, so the animation is
unchanged. Rebuilding it per frame instead - re-deriving identical vertex
bytes into freshly allocated GPU buffers - dominates the field frame in a
populated town. `LEGAIA_POSE_CACHE_VERIFY=1` re-checks the memo against the
live pose on every cache hit and logs any mismatch, which shows that the `(slot, frame)` key does not alias.

A rebuilt mesh writes over last frame's buffers. A posed body, a live prop and a morph
are rebuilt into a mesh of the same size per frame. A buffer dropped within two frames
of its creation goes back to a pool
([`buffer_pool`](../../crates/engine-render/src/renderer/buffer_pool.rs)), and the next
mesh of its exact size takes it. A long-lived mesh frees its buffers as usual.

A re-placed body also writes over its own buffers, in one staged write. A mesh of which
only the vertices change every frame (a PSX-mode GTE placement) keeps its buffers:
`Renderer::rewrite_vram_mesh_positions` / `rewrite_color_mesh_positions` pack its new
vertex bytes into one frame-wide staging buffer, written once and copied into each mesh
on the frame's first encoder. A queue write per mesh would cost the driver a fresh
staging allocation each time.

The shadow stage draws only what each light reaches. A draw whose box lies
wholly outside a lamp's frustum writes no depth into that lamp's layer, so leaving
it out moves no shadow.

## Retail draw-decision kernels (reference ports)

Several modules port SCUS passes that *decide* what the draw path does without emitting
geometry. Each is pure and unit-tested, and no host calls any of them. Each has a
`REPLACED-BY` tag naming the engine mechanism that does the routine's job (or, for
`battle_on_screen`, saying that nothing on the disc references it).

- [`actor_bind`](../../crates/engine-scene/src/actor_bind.rs) (`FUN_80020f88`) - resolves an actor's
  mesh-pool index off its `.MAP` placement record (`rec[+0x10] + prefix`,
  the rule [`renderer.md`](renderer.md) records as
  replacing the falsified positional one) and reports whether a `0x9C`-byte
  render node must be allocated.
- [`battle_on_screen`](../../crates/render-kernels/src/battle_on_screen.rs) (`FUN_8005126C`) - re-anchors
  a battle sprite on its seat actor and tests the projected box's horizontal
  span against `[0, 0x140]`. Horizontal only: retail reads the X of two corners and no
  Y. The rectangle probe `FUN_8001B73C` tests both.
- [`mode_transition`](../../crates/engine-mode/src/mode_transition.rs) (`FUN_80016230`) - the
  mode-entry prologue: frame-pacing reset, the RAM-cached-overlay word-sum
  verdict, and the field snapshot a battle / cutscene / minigame mode is
  entered behind.
- [`contact_candidates`](../../crates/engine-field/src/contact_candidates.rs)
  (`FUN_801CF754`) - the field actor-contact **broad phase**, not a render cull. It
  builds the per-frame candidate list that the contact probe `FUN_801CFC40` reads: a
  `+/-0x180` window around the player, capped at `0x20`, falling back to the full actor
  walk when full. `REPLACED-BY` the engine's contact probes, which test every candidate
  directly; the module stays as the reference for retail's numbering.

[`gte_trace`](../../crates/engine-render/src/gte_trace.rs) is a test harness, not a
kernel: a deterministic record of the cop2 register state before and after each op, so a
captured GTE trace can be replayed against the `gte` module's arithmetic.
