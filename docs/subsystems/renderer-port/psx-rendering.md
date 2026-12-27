# Port renderer: PSX-style rendering and semi-transparency

Part of [the port's wgpu renderer](../renderer-port.md): the PSX rasterisation traits, the semi-transparency passes, the GPU's draw mode and dither parity.

The console draws triangles in ways a modern GPU does not: it bends textures, moves vertices onto whole pixels, dithers to 15-bit colour and blends in four fixed modes. The port reproduces each of these. Some are always on, and some only in PSX mode:

| Trait | When | Switch |
|---|---|---|
| Affine texture mapping | always | - |
| One texture page and palette per primitive | always | - |
| Texture times packet colour | always | - |
| Semi-transparency modes | on by default | `Renderer::set_semi_blend` |
| GTE register limits | PSX mode | `Renderer::set_psx_mode(true)`, off by default |
| Vertex snap and the scanline's texel row | PSX mode | the same |
| 15-bit dithering and 5-bit blending | PSX mode | the same |
| [Draw order by ordering-table link](link-order.md#the-field-sorts-by-each-primitives-link) | PSX mode | the same |

The hosts run PSX mode on the [native target](native-target.md), the frame drawn at the display's own `320 x 240`. In `legaia-engine play-window` it is opt-in (`--psx-render`, the launcher's PSX rendering row, or `LEGAIA_PSX_RENDER=1`) and turns on the native target with it. The play page's "PSX rasterisation" box is the same switch.

## Rasterisation traits

**Affine texture mapping.** UVs interpolate linearly in screen space, with no perspective division, which gives the texture warp of the original on surfaces with a steep depth gradient. In WGSL the UV is `@interpolate(linear)` on every path.

**The GTE's registers.** Ahead of the snap, a corner goes where `RTPS` wrote it: whole eye-space units, the table-driven `H / SZ` quotient, the screen point floored, and the `IR` / `SZ` / `SX` / `SY` limits ([renderer](../renderer/limits.md#whole-units-inside-the-limits)). The function is `gte_place_prim`, from `camera_frame::gte_saturation`'s `H` and `sz_per_w`, on the field, the overworld and in battle.

**Vertex snap.** Clip-space `x` and `y` are truncated onto the 320 x 240 stage's pixel grid (rows top-down), whatever scale the host draws the stage at. The GTE's `SX` / `SY` are an arithmetic-shift floor ([renderer](../renderer.md)). This gives the shimmer of slowly moving geometry and puts each edge on retail's pixel boundary.
The floor reads `PSX_SNAP_TIE_BIAS`, a 1024th of a pixel, past the exact position on both hosts. A corner that the engine places on a whole pixel (a sprite-arm quad's, at retail's integer screen offset) then keeps that pixel whichever side each host's float error lands ([host drift](../../tooling/host-drift.md#open-differences)).

**The scanline's texel row.** The GPU takes a scanline's texels at the row itself, while the host rasteriser samples the pixel centre. In PSX mode the texel lookup therefore moves up half a stage row (`psx_sample_uv`, the page's `uv_dy` term). Along the scanline the two already agree.
The move stops `1/64` stage row inside the fragment's own triangle, because retail's row point is always a point the primitive covers. Each vertex carries a one-hot weight for its corner of the primitive record, so the fragment has its barycentric weights and their row step. The [case notes](#case-notes) show what an unbounded move draws.

**15-bit ordered dithering.** The shaded colour is dithered with the GPU's 4x4 offset matrix and cut to 5 bits a channel (BGR555). A dithered textured draw blends at the GPU's precision first, `(t5 * colour) >> 4` (`psx_modulate_gpu`; [shading](../shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)). The WGSL helper (`PSX_DITHER_WGSL`) mirrors the unit-tested CPU `psx_dither` module, and the composed shaders are naga-validated in the test suite. [Dither parity](#dither-parity) has the rule for each kind of primitive.

**Flat page and palette.** Texture page and CLUT base (TSB / CBA) are `@interpolate(flat)`, so each triangle samples from one page and palette, matching `GP0(0x24)`.

**Texture times colour.** Retail runs no light source on the field path. Its two TMD renderers issue one kind of GTE colour operation between them (`DPCS`, the depth cue) and never an `NC*` one. The shading is baked into each primitive's colour word, and the GPU applies it as `texel * colour / 128`: `0x80` is neutral, below darkens, above brightens up to about 2x.
The mesh shaders do the same. Each vertex has the baked colour, `psx_modulate` applies
the blend, and `psx_depth_cue` applies `DPCS` (identity at the field's `IR0 = 0`; set
with `Renderer::set_depth_cue`). The `psx_light` module mirrors both on the CPU and pins
them. No path that has real colour data draws a synthetic Lambert.

## Semi-transparency

A primitive is semi-transparent when its ABE bit is set, and its ABR field picks one of four equations, with `B` the background and `F` the foreground:

| ABR | Result |
|---:|---|
| 0 | `0.5*B + 0.5*F` |
| 1 | `B + F` |
| 2 | `B - F` |
| 3 | `B + 0.25*F` |

The code is the `psx_blend` module. The TMD mode byte's ABE bit is bit 15 of the
per-vertex TSB attribute (packed by the `legaia_tmd::mesh` builders), and ABR is TSB
bits 5..=6.

### Two passes

In a textured primitive the decision is made for each texel: bit 15 of the texel's BGR555 word (STP) picks blended or opaque. The mesh is therefore drawn twice:

1. The opaque pass draws everything except the STP texels of semi-transparent primitives.
2. The blend pass draws only the semi-transparent triangles and keeps only their STP texels. They are an index tail for each ABR mode, appended at upload by `psx_blend::append_semi_tail`.

The blend pass uses one fixed-function pipeline for each mode, each with its own fragment entry (`psx_blend::blend_entry`) that writes the mode's foreground term:

- off PSX mode, `F` times the mode's factor: `0.5` over a `0.5` background constant for mode 0, `0.25` for mode 3, reverse-subtract for mode 2;
- in PSX mode, the term that gives the GPU's truncating 5-bit result
  ([renderer](../renderer/knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)).

Blend draws depth-test (`LessEqual`) without writing depth, and run after all opaque scene draws. `blend_apply` is the CPU mirror that the blend-state mapping is unit-tested against.

### Untextured primitives

An untextured (`F*` / `G*`) semi-transparent primitive has no texel to decide by, so it
blends all its pixels. `upload_color_mesh_blended` stores the state in a per-vertex
blend word with the same ABE and ABR bit positions (`psx_blend::pack_blend_word`). With
semi-blend on, the opaque colour pass discards these primitives, and the colour-mesh
blend pipelines draw their index tail for each mode
(`psx_blend::append_semi_tail_words`) with the primitive colour as `F`.

Untextured TMD primitives have no texture page. The GPU blends them in the ABR its
texpage register holds when it reaches them ([below](#the-gpu-carries-its-draw-mode)).
That is mode 0 for the untextured semi primitives the port draws, except in battle
bodies, so the caller packs `0`. Plain `upload_color_mesh` keeps every primitive opaque.

### Order

Retail bins primitives in an ordering table by average depth and draws it from far to near. The port sorts the same way, for each primitive. Every semi primitive of every draw, textured and untextured in one sequence, is keyed by the clip-space `w` of its model-space centroid under the draw's MVP (`psx_blend::prim_depth_key`). The MVP is linear, so this equals the average of the vertices' clip `w`, which is the GTE average the table bins on. The whole list blends far to near regardless of draw boundaries (`psx_blend::sort_blend_list`), so primitives of overlapping draws interleave correctly.

Equal keys form one bucket and draw later-submitted first, which is retail's order: `AddPrim` prepends to a bucket's list and `DrawOTag` walks it from the head. A key is first snapped to a whole `SZ` (`psx_blend::snap_depth_key`), because retail's `OTZ` is an integer.

The metadata of each primitive (`psx_blend::SemiPrim`: its corners, ABR mode and tail
location) is recorded once at upload by the tail builders. The per-frame list uses a
reused buffer, and contiguous runs of one draw and mode join into single indexed draws
(`psx_blend::coalesce_sorted`).

### Forced semi-transparency

A draw can force semi-transparency on every primitive. Retail's dispatcher `FUN_80043390` reads the top byte of the actor's colour word (`+0x74`) as primitive flags and ORs them into every packet it builds:

- bit 31 into the command's semi-transparency bit (`0x80043510..0x8004351C`);
- bits 24..=25 into each textured packet's texpage ABR (`0x80043504..0x8004350C`, OR'd at e.g. `0x80044D44`).

Field-VM `4C D6` writes that byte ([`script-vm-menuctrl.md`](../script-vm-menuctrl.md)).

The port passes it as `DrawCue::blend` (`Some(abr)`). The draw's uniform raises
`flags.y` to `2.0`, which every opaque entry (and the SSAO pre-pass) reads as each
primitive's ABE set. The blend pass then draws the mesh's whole opaque index range as
one run in that mode (`psx_blend::push_forced_draw`), in place of its own semi tail. The
textured blend entry's STP rule blends the texels retail does. The browser page does the
same with `u_force_semi` and a placement's `forceSemi`.

There are two approximations, and nothing on the disc triggers either. The run is keyed
at the mesh's bounds centre and not for each primitive. A primitive whose own texpage
has a non-zero ABR blends in the forced mode instead of the OR of the two; the one
forced mode on the disc, `3`, absorbs any OR.

<a id="the-gpu-carries-its-draw-mode"></a>

## Draw mode of untextured primitives

The GPU keeps one draw mode across the packet stream, and a packet that does not set a field draws with what the stream left in it. The register holds the texture page, ABR, colour depth and the dither bit:

| Packet | Writes |
|---|---|
| The DRAWENV's `E1` word, sent ahead of the table by `PutDrawEnv` | everything; the frame's starting value |
| An `E1` (DR_MODE) in the table | everything |
| A textured polygon | bits `0..8` and `11`, through its page halfword; the dither bit stays (PCSX-Redux `SoftRenderer::texturePage`, called from every textured polygon) |

| Packet | Reads |
|---|---|
| An untextured polygon or line | ABR |
| A textured sprite (`0x60..0x7F`) | ABR and page |
| Every polygon | the dither bit |

An untextured semi primitive drawn after a textured one therefore blends in that primitive's ABR, not in the last `E1`'s.

**Where this matters.**
[`ot_draw_state.py`](../../../scripts/pcsx-redux/ot_draw_state.py) walks each drawn
table of the retail save-state library and tracks that state. Across `1215` tables, `65`
of the `1385` untextured semi primitives draw in an ABR the last `E1` does not name.
All of them are among a battle body's own packets while its colour word forces
semi-transparency (the near-camera pass `0x83000000`, the capture fade). The body's
textured primitives have the monster's TMD ABR `1` ORed with the word's, and the
untextured groups follow in that mode
([the untextured half](#untextured-half-of-a-battle-body)).
A weapon trail's `0x3B` bands blend by the carried mode too, as films of the arts show ([weapon trail](../battle-actor-rendering.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)).

An after-image ghost's untextured faces blend by it too: they subtract where the packet before them is a ground shadow's.

The overworld map pointer's facets follow whatever the map links around them, so some are added or
subtracted ([pointer blending](../world-map/map-display.md#pointer-blending)). Every other
untextured semi primitive of the field and the overworld follows an `E1` of its own, or stands in
a scene load's half-built table. The dispatcher never writes ABR into an untextured packet
(`apply_render_state_color` in `summon/part_draw.rs`). No effect part inherits a mode, because no effect
model of PROT `0871` or `0898..=1100` has an untextured face.

**Other state words.** `E2` (texture window) and `E6` (mask bits) occur in no table. A field table's `E3` / `E4` pair narrows the drawing area and puts it back before any packet draws.

**Table length.** A field or overworld ordering table is `2048` buckets long and a
battle one `4096` (the length word at scratchpad `0x1F8003A6`). The two buffers' tables
are back to back, so a walk that assumes `4096` on a field starts in the other buffer's
table and never reaches this one's far buckets.

## Dither parity

Whether a primitive is dithered depends on its kind and on the dither bit it is drawn under:

| Primitive | Dither bit up | Dither bit down |
|---|---|---|
| Gouraud fill | dithered to 5 bits | truncated |
| Texture-blended polygon, flat or Gouraud | dithered | truncated |
| Foreground of a semi-transparent one, ahead of the blend | dithered | truncated |
| Flat untextured polygon, sprite | truncated | truncated |

Truncation is `psx_write5` on both hosts. The clean frame's textured blend pass truncates its foreground too (`psx_blend_foreground`) ([shading](../shading.md#step-6-semi-transparency)). In PSX mode the blend itself is the GPU's 5-bit arithmetic as well.

**Two rules.** The table is the console's. PCSX-Redux writes every flat quad undithered
(`drawPoly3Gi` through `getShadeTransColDither`, `drawPoly3TGEx4i` through
`getTextureTransColShadeXDither`, both under the draw mode's dither bit). Under the
PCSX-Redux texel rule, a setting used only to compare against that emulator's captures,
the dither and the Gouraud blend foreground take its table instead
([retail-compare](../../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)).
Only the window has this instrument, because the page scores no PCSX-Redux capture.

**Where the bit is down.** An `E1` that lowers it comes ahead of the 2D chrome (the
HUD's buckets `0..1`, the menu and shop windows). On the overworld it is in the farthest
bucket of all: the sky band
[`FUN_801F73E4`](../world-map/terrain-placing.md#sky-band-fun_801f73e4) links its
draw-mode packet there with `dtd` clear, so every overworld frame draws undithered from
its first primitive. `World::frame_dither` returns false while the overworld shows.

**The pause wipe draws undithered.** Its bands have their own draw-mode word
(`0xE100005E`, `FUN_8003479C`), whose dither bit is clear, so the curtain is truncated
although it is a blended Gouraud fill. The port marks those quads
`screen_prim::ABR_DITHER_DOWN`.

**The chrome's draw-mode packet comes at the head of the HUD's run**, not at the head of
bucket `1`. A packet linked into the bucket after the HUD draws ahead of it, with the
dither still up. The battle damage popup is one (`FUN_801DF6B8` links its digits at
`ot + 4` after the HUD). The console dithers those digits, so the port marks them
(`screen_prim::TPAGE_DITHER_UP`, set by `battle_numerals` on a quad at `POPUP_OT`), and
they take the blended-polygon dither that the bucket rule (`CHROME_OT_BUCKETS`) keeps
off the rest of the chrome.

**Screen-space primitives.** The GPU dithers a `POLY_G4` and a `POLY_GT4` as it writes them, opaque or not, and the overlay's opaque entries do the same (`opaque_out` in the screen-overlay shader). The flags are one decision that both hosts read (`screen_prim::psx_rule_flags`, with `dithers_opaque_write` naming the quads that take it):

| Flag | Set on | Effect |
|---|---|---|
| `screen_prim::FLAG_GOURAUD` | a Gouraud quad | dithered on the console's table or the instrument's |
| `screen_prim::FLAG_BLENDED_POLY` | a flat textured quad linked behind the 2D chrome, such as a fog sheet | dithered on the console's table only |
| `screen_prim::FLAG_CHROME` | a Gouraud quad linked with the 2D chrome, behind the packet that lowers the bit | dithered on neither |

The native staging stamps the flags on its geometry. The play page's stream leaves the engine with them (`OverlayGeometry::vertex_bytes_with_flags`) for `FS_SCREEN_PRIM`'s `opaqueOut`, which reads the console's table under the game's dither word. A test evaluates both shaders over every cell of the matrix (`both_hosts_dither_a_gouraud_screen_quads_opaque_write_alike`).

**A Gouraud fill whose corners agree.** The GPU dithers a `POLY_G3` / `POLY_G4` whatever
its corners are, but one with equal corners looks flat to the shaders' derivative test.
The kind is therefore stored in bit 12 of a field actor's fill blend word
(`legaia_tmd::mesh::BLEND_GOURAUD_BIT`). The builders of both meshes write it: the
window's colour mesh (`tmd_to_color_mesh`) and the one mesh that contains a model's
textured and untextured halves (`tmd_to_vram_mesh_field_hybrid`), which the page and the
minigame scenes draw.

**The dialogue window's fill.** `FUN_8002C69C` raises the bit again: it links its own draw mode with dither on (`SetDrawMode(p, 0, 1, 0x1E)`, the `jal` at `0x8002FEE4`) ahead of two identical mode-0 `POLY_G4`s, then lowers it for the border (`0x8002FF44`). Two dithered halvings on 5-bit channels come to `(B + 3F) >> 2`.
In PSX mode both hosts draw the fill a row at a time (`ui_tint::set_fill_rows`) and do
that sum in a shader: the window in the text shader's `dialog_fill`, the page in
`ScreenPrimPass.drawDialogFill`. The page's dialogue is on a 2D canvas over the GL one,
which cannot read the frame it covers. `play_dialog_draws_json` returns the rows
separately (`fill`), and they go into the GL frame under the canvas, which keeps the
border and the text. The clean picture draws one sprite at alpha `191` on both, the same
blend at 8 bits.

**Blended Gouraud under a lowered bit.** In PCSX-Redux such a polygon has its own
routine. Every pixel goes through `getTextureTransColShadeX`, which works on the packed
15-bit word: green and blue keep the fractions red drops, so a mode-2 subtrahend rounds
up on those two channels, and mode 0 halves the texel ahead of the modulate. A flat
polygon takes it only on a span's odd last pixel. The port applies this only under the
PCSX-Redux rule (`pcsx_odd_pixel_foreground` in `blend_pass_color`). The console table,
which the browser page draws under, does not read it. Plasma Strike's vortex is an
example.

## 15-bit readout

The native target presents and captures the frame as the 15-bit framebuffer it models
(`fs_scanout15`). The play page's PSX target copies its frame to the canvas through the
same readout, on the same condition: no SSAO, no bloom, no spatial post-processing, no
fog drawn over the frame. Read raw, a blended pixel keeps the background's low bits and
is up to seven levels off the window's.

The page samples the frame through a `highp` sampler and takes each channel back to its
whole byte before the cut. A fragment shader's `sampler2D` defaults to `lowp`, and a
driver that uses half precision for that returns `136 / 255` as `0.5332`, which a cut by
eight took for 5-bit `16`. Every fade on the page then ran one level dark at 5-bit `17`,
`21`, `25` and `29`, where the window's `f32` read is exact.

## Untextured half of a battle body

The body draw `FUN_80048A08` hands every group of the body's TMD to the primitive dispatcher, the `F*` / `G*` ones to its untextured leaves. The port's textured builders (`tmd_to_vram_mesh_posed_rot`, the rest mesh) skip a primitive with no UVs. Both hosts therefore draw the untextured groups as a second mesh of the same body, under the same word, cue, NCLIP word and floor clip:

- `battle_draws::battle_body_color_mesh` and its posed twin;
- natively, `build_battle_body_color_meshes`;
- on the page, a companion scene mesh posed by its own object ids from the `play_battle_actor_color_*` streams.

Each blend word has the ABR that the body's textured packets leave in the register
(`legaia_tmd::mesh::textured_abr`, `1` on every monster that has such groups), and the
colour word's ABE and ABR OR over it (`BattleActorDrawPlan::apply_body_blend_color`).
The opaque body keeps the groups opaque.

That is the mode of the body's own packets. The register can have another by the time
the group draws, because any textured packet linked between them rewrites it. On a frame
of `geremi_kabuki_rat_steal` a subtracting ray (page word `0x5F`, ABR `2`) is just ahead
of the Kabuki Rat's grey `G4`, and retail subtracts the `G4`.

While such a body's colour word blends, `engine-scene-host::draw_mode_walk` therefore
walks the frame's textured links in table order and names the mode ahead of each
untextured primitive (`BattleState::body_draw_modes`). Both hosts write it into the
half's blend words after the colour word's (`battle_draws::carry_body_draw_modes`),
since the word's ABR reaches a textured page and never an untextured packet. A body
under the table renderer or its clip keeps one mode, and so does the clean picture,
whose census runs no retail walk. Grade `capture`: the film reads pixel-identical with
the walk.

The walk has to drop what retail drops. Scale Lizard's rocks draw under the word
`0x48000000`, whose `0x40` byte turns the quad leaves' off-screen test on
(`ColourWord::quads_off_screen`), so a rock quad wholly above the screen is never linked
and leaves no mode behind. A node drawn near (`+0x10 & 0x80800000`) is ten entries
nearer in the walk, as in the table (`0x8001B204..0x8001B21C`). With both,
`map03_scale_lizard_earthquake` and `geremi_kabuki_rat_steal` are identical to retail on
every compared frame.

Songi, Tetsu, the Ogres, Spoon, Jette and Cort have untextured groups (`4` to `20`
triangles each), and so does a party form. The grey `G4`s that retail draws under the
near-camera pass beside a faded Kabuki Rat are the rat's own (monster `107`, two quads).
A header walk skips a body with no untextured group, and a body with one costs a
`20`-triangle build a frame (about `35` µs for Songi).

An after-image ghost draws its untextured half too, because the walk `FUN_80049348` re-runs the body's whole draw. Both hosts pose the half with the ghost, raise ABE and ABR 1 on every blend word and take the colour to the ghost's (`battle_draws::battle_ghost_color_mesh`, the page's `play_battle_actor_ghost_color_*`). A shattering body's untextured half is not modelled.

## Case notes

**Unbounded texel rows** (`ending_vignette_fullscreen`). The host also covers pixels
whose row point is outside the primitive: the top sub-rows of every primitive, and all
of a sliver thinner than a stage row, which the snap makes of an edge-on leaf card. A
sliver's UV row step is huge, so an unbounded half row reads far outside its texels and
drew lines of a neighbouring card's leaves across the sky. The `1/64` margin keeps an
edge sample off the row above: float interpolation comes out slightly to either side of
the edge's exact `V`, and truncating the outside value takes the next card's last row.

**A caption drawn under its shadow** (`opdeene`). The caption is two camera-locked sprite-arm quads at view depth `792`. One depth reached through two model matrices came out a thousandth apart in `f32`, the subtractive shadow keyed `791.999`, and it drew over the additive face until the keys were snapped to whole `SZ`.

**The damage popup's dither.** `battle_menu_rugi_barra_retail`'s table opens bucket `1` with the three digit `POLY_FT4`s, then `0xE100001E`. It shows only on a Mednafen capture, since PCSX-Redux leaves a flat textured polygon undithered (`battle_gimard_tail_fire_a` / `_b`).

**The band wash of PROT 0898.** Two opaque `POLY_G4` a band are behind every band-mode
cast. Undithered, its dim colours fell to the bin below (`(10, 5, 10)` drew
`(8, 0, 8)`), and Big Wave's whole upper frame read `3..4` luma under retail.

**The slot machine's rules page** needs `FLAG_CHROME`: its window is `POLY_GT4` marble
tiles in bucket `1` behind `0xE100001E`.

**The PCSX-Redux dialogue stills** read about `.88` of their pixels identical with the fill drawn as one sprite, and `.97` to `.99` with the rows.

**The page's readout, measured on the host pair.** On the `cast` scene at a 4-level threshold the share of pixels apart is under 3% through the readout, against about 17% read raw. With the exact cut, under `--mode retail` at a zero threshold:

| Scene | Before | After |
|---|---:|---:|
| `cast` | `4.34%` (worst frame `50.49%`) | `0.07%` (`0.66%`) |
| `cave_walk` | `0.92%` | `0.01%` |
| `lamp_walk` | `0.82%` | `0.05%` |

**Vahn's one-colour trousers.** Without the Gouraud tag the page wrote them truncated where the window dithers them, one 5-bit level on every other pixel of a posed party body. With it the two walks read `0.00%` of pixels apart at a zero threshold (`lamp_walk`'s worst frame `0.02%`, `cave_walk`'s `0.01%`).

**The untextured halves are small.** On the battle stills the image channel does not
change, and the largest difference is `152` pixels of
`battle_map03_scale_lizard_earthquake_mid_cast`, which move to retail's values. On a
film of Songi's Hyper Attack (`battle_retona_approach_m136_0a070708`) retail adds
exactly `0x50/0x50/0x30` and `0x40/0x40/0x20` there, his two ghosts' colours with no
texel.

**The dark disc in Call Wave's film** (`garmel_zeto_pre_call_wave__55`) is a pacing difference and not a draw-mode one. Retail draws the disc behind Zeto as a textured `GT4` (`0x3E`, page `0x3F`, the default arm's patch at ABR `1`), the port draws the same packets the same way, and on the pairs where both hold the same ring radii the frames agree.
Every ring (`0x801F7928`, `0x801F79C0`, `0x801F7A08`) closes in from `2048` at its
record's channel rates, `-512` a pass at the step's `8`ths, and the caller `0x801F78CC`
spawns a set every eleven vsyncs, so a ring's radius is the frame step's sum. Retail's
step falls from `4` to `3` at vsync `531`, the pass after its frame cost leaves the XA
stream's clamp (`700` from vsync `37`, `494` vsyncs for clip `10`'s `479`).
Held at its arm table's `4` to the capture-3 opening, `519` ticks, the rings would run a step long for about forty vsyncs. The arm prices its own work once the line's read ends, and the step falls within four vsyncs of retail's (the film `.970`, `.941` held at the table, [end of a module line's load](../battle-stage-camera/frame-cost-cd.md#where-a-lines-clamp-ends)).
