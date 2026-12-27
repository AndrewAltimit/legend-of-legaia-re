# Renderer: frame setup and present

Part of [the renderer](../renderer.md): the overworld curvature table, the battle backdrop builders and the 320x224 projection screen.

## The overworld curvature table (`FUN_800271A8`)

`FUN_800271A8` is the overworld's scratch init and builds the **screen-Y
curvature table**. It is gated on the overworld byte `_DAT_8007B6A8`; the MAN
installer `FUN_8003AEB0` calls it as `(0x28, 0x2AB980)` (`0x8003AF90..9C`,
the low half in the delay slot). It:

1. sets the overworld bit `_DAT_1F800394 & 1`;
2. allocates two `0x8000`-byte buffers (`FUN_80017888`, each
   first-use-guarded) into `0x8007BB04` / `0x8007BB08`;
3. fills the second with a `0x4000`-entry quadratic drop (`ramp[k] = s0 >>
   18`, `s0` stepping by a running sum of `0x28`);
4. sets `H = 0x3C0` (`FUN_8003D254`) and the base matrix (`FUN_8003D1A4`),
   then `RTPS`es `(0, ramp[3n / 2], 2000)` to fill the first buffer with
   `SY - 0x78`, two iterations behind the transform.

The result is a `0x2000`-entry `i16` table, flat near the eye and growing
with depth, that consumers index at `(SZ >> 5) + 1` and add to a vertex's
`SY`:

- The overworld mesh dispatch hands it to its prim leaves (`FUN_80043390`,
  `0x800435E8..0x80043600`). The leaves bend **per vertex**: after the
  `NCLIP` and the OT depth, each corner's `SY` takes the entry its own `SZ`
  indexes (`0x801F7770..0x801F77E4` in the world-map leaf at `0x801F7644`).
  Only the eight overlay leaves (kinds `12..19`) read the pointer; the four
  SCUS lit kinds (`8..11`) never bend.
- The fog emitter `FUN_8003F86C` and the drop-shadow emitter `FUN_8001C394`
  add it themselves.

No TMD in the three kingdom bundles' scene entries or in the party pack PROT
0874 carries a `flags 0x10..=0x17` group, so no overworld draw reaches the
lit kinds and every overworld mesh the disc ships bends. See
`ghidra/scripts/funcs/800271a8.txt`.

<a id="the-table-carries-the-ofy-of-the-frame-that-built-it"></a>

### `OFY` in the table

The builder sets `H` and the matrix but not the screen offset, and stores `SY - 0x78`,
so every entry is offset by the `OFY` in the GTE at the time of the call, less `120`.
Two routines set `OFY` (`SetGeomOffset`, `FUN_8005B7F8`, has two callers disc-wide): the
frame-begin pass `FUN_8001698C` sets half the draw height (`0x1F80038E >> 1`,
`0x80016A3C..0x80016A50`), `114` on the field's `228`-row area, and the display-env
setup `FUN_8001DAF8` ends on `(160, 0x78)` (`0x8001DCD0`). Three calls build the table
disc-wide:

| Call | Site | `OFY` | Entry `0` |
|---|---|---|---|
| MAN installer `FUN_8003AEB0` | `0x8003AF98`; its one caller, the field init `FUN_801D6704` (`0x801D6DA8`), runs `FUN_8001DAF8(0x140)` first (`0x801D6954`) | `120` | `0` |
| map display mode `1`, flat `(0, 0)` | PROT 0981 `0x801CE958` | `114` | `-6` |
| map display mode `3`, saved coefficients | PROT 0981 `0x801CEB88` | `114` | `-6` |

The map display runs inside a mode-`0x0D` frame, after the frame-begin pass, so opening
it lifts every bent overworld draw six rows. The lift affects the display's own frame,
and the walk frame after it until the next scene load rebuilds the table. Every
overworld state in the retail comparison corpus has an unbiased table except
`sebucus_overworld_resident`, whose entry `0` is `-6`: its player had opened the map
since the kingdom loaded.

### Port

The port is `render-kernels::overworld_curvature`, pinned entry for entry against the
`keikoku_chest_preload` capture. The fog sheets and the drop shadow add it on the CPU.
The continent, its landmarks, the player mesh and the overworld markers bend in the
hosts' mesh shaders, which evaluate the table in closed form (`OVERWORLD_CURVE_WGSL`,
the page's `overworldCurve`, both pinned by `curvature_closed_form`).

A per-frame scale (`frame_curve_scale`) adjusts the depth the shaders use: `1` under the
walk camera, whose matrix includes the 6x world scale; `6` under a `1x` scripted shot;
`0` under the top-view debug camera.

The build offset is `World::overworld_curve_bias`: `0` from the scene load,
`REBUILD_BIAS` from the display's mode `1`. Every consumer adds it at any scale. The fog
sheets and the drop shadow add it beside the entry. The native renderer adds it as a
constant row offset folded into each scene draw's clip matrix
(`Renderer::set_overworld_curve_bias`), and the play page as the GLSL `u_curve_bias`. A
PSX-mode frame under the GTE's whole registers adds it to the integer `SY` in the vertex
stage instead (`overworld_table_rows`), as retail's leaves do after the divide. Folded
into the matrix, it moved the `y` row off whole q3.12 entries, and far corners of
`sebucus_overworld_resident` were drawn a row low.

<a id="fun_8003daa8-is-a-cd-driver-not-a-present-driver"></a>

## `FUN_8003DAA8`

Despite the counters it advances, `FUN_8003DAA8` does not present frames. It is the CD
load-kick / completion driver the asset queue drains through. The four routines it calls
are **libcd**, not libgpu: `FUN_8005C42C` is the LBA to BCD-MSF conversion,
`FUN_8005C034` the `CdControl` retry wrapper over `FUN_8005CF80`, and `FUN_8005BEE4` /
`FUN_8005BECC` the ready / sync callback installers. The `gp+0x8E8` / `gp+0x964` pair
are load counters, and `_DAT_8007B876 & 1` is the read-in-progress flag, not a display
mode. Full contract in [`boot.md`](../boot.md) § the CD-read API; the `FUN_8005C034`
identity is in
[`re-settled-threads.md`](../../reference/re-settled-threads/audio.md#fun_80018db0-is-a-rumble-cadence-not-an-audio-one).
See `ghidra/scripts/funcs/8003daa8.txt`.

<a id="the-battle-backdrop-is-built-by-a-different-mesh-builder-on-each-host"></a>

## Battle backdrop mesh builders

The two hosts build the backdrop from the same TMD and the same second-copy transform,
but through different builders:

| | native `play-window` | browser play page |
|---|---|---|
| Textured half | `tmd_to_vram_mesh` | `tmd_to_vram_mesh_field_hybrid` |
| Untextured `F*`/`G*` half | `tmd_to_color_mesh`, uploaded through `upload_color_mesh_blended` with its per-prim `blend` channel, drawn on the colour pipeline | folded into the same mesh, surfaced as a per-vertex RGBA `flat` channel (alpha `0` = untextured) |
| Draws per frame | two (one textured, one colour) | one |

Both hosts append the second copy at build time (`VramMesh::append_scaled`
under `SecondCopy`), so neither draws it as a second `SceneDraw`; the single
`draws.push` in the battle branch is not evidence that the shell is drawn
once. Retail draws it twice, and which transform the copy takes is per stage
(`legaia_scene_formats::battle_backdrop`).

The host-drift gate cannot see this split, because both hosts do reach a backdrop
builder. The shading is the same: both builders keep the same per-vertex colours and the
same ABE bit, and both of `site/js/webgl-shaders.js`'s paths are retail (the untextured
branch draws the packet colour, the textured branch applies `texel * colour / 128`). If
the browser's sky and mountain arc show repeating lighter vertical bands, suspect a
Lambert off the screen-space normal in the fragment shader, not the builder: a sky
dome's panels cover every azimuth ([`host-drift.md`](../../tooling/host-drift.md)).

Reproducing a backdrop on the browser host needs no encounter roll:
`play_battle/session_exports.rs` exports a wasm `debug_force_battle(row)` mirroring native
`--battle <ROW>`. Town stages roll no encounters and are otherwise
unreachable in the browser.

<a id="the-screen-the-gte-projects-onto-is-320x224-not-320x240"></a>

## Screen dimensions

| Quantity | Retail value | Where it is read |
|---|---|---|
| `OFX` | `160` (`160 << 16` in the control word) | GTE control file, save state |
| `OFY` | `114` (`114 << 16`) | GTE control file, save state |
| Drawing area | `320 x 224` | GPU `ClipX0/Y0/X1/Y1` |
| Draw offset | `(0, 4)` / `(0, 244)` | GPU `OffsX/OffsY`, alternating buffers |
| Display window | `320` x **228** scanlines | GPU `DisplayFB_*` + `DisplayVStart/End` = `(28, 256)` |

All five are constant across a nine-state corpus spanning field, battle, battle load and
the dance minigame, on both halves of the double buffer. `H` does vary, because it is
written per phase (`256` in battle, `512` in the field), so the method can detect a
change and the constancy of the five is a real result. Oracle:
`crates/mednafen/tests/gte_projection_real.rs` for the control file,
`mednafen-state vram-dump --regs` for the GPU registers.

`OFY = 114` is `228 / 2`, the exact centre of the display window and two rows below the
centre of the 224-row drawing area. It looks like "six pixels above centre" only against
a 240-row frame, which retail never draws. `SetGeomOffset` writes
`(width / 2, height / 2)`, and Legaia's height is 228.

### Port

Both hosts keep a 320x**240** logical screen, because every 2D rect the port draws is a
retail draw-area coordinate copied verbatim (HUD panels, dialog boxes, menu windows),
authored in the same space as `OFY = 114`. The projection puts the GTE origin on row 114
of the port's frame as well, as a constant `w`-scaled term on clip `y`,
`GTE_OFY_NDC_BIAS = (120 - OFY) / 120`, which survives the perspective divide:
`legaia_engine_camera::projection::battle_vp` (shared by the play page) and
`psx_camera_mvp` (native window). The test
`the_projected_origin_lands_on_the_retail_screen_centre` reads the expected row from
`GTE_OFY`, so a projection rebuilt on `240 / 2` fails it.

The frame height still differs. Retail's picture occupies `224 / 240` of the port's
vertical extent, so everything looks about 7% smaller relative to the window, and the
bottom 16 rows are frame the hardware never shows. Closing the difference would move
every pinned 2D rect, because it changes the screen convention and not the projection.

A packet retail ends on its literal bottom row `0xE0` leaves those 16 rows black, a bar
under the picture, unless its emitter runs on to the port's stage. The shutter bars
(`cinematic_bar_prims`), the fade curtain (`curtain_prims`) and the cast colour wash
(`cast_colour_wash::band_prims`, `scanline_prims`) take the stage height for that. The
wash's textured rows past `0xDF` mirror the ones above them, so they show nothing of the
picture retail does not.
