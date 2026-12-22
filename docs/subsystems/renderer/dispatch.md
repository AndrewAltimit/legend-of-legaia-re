# Renderer: the TMD dispatch tables

Part of [the renderer](../renderer.md): the per-mode descriptor table, the per-prim dispatch table and the per-primitive helpers.

## Per-mode descriptor table

The table-driven renderers read an 8-byte-stride table at `0x8007326C` as a
packed `{u32 first; u32 second}` per row. The row is
`((flags >> 1) - 8) >> 1`, **byte3 = `first >> 24`** is the shape selector and
**byte4 = `second & 0xFF`** is the base vertex-index offset in u16 units.
Because the row index shifts twice, each row covers four `flags` values - a
tri pair and a quad pair - and the legal span is `flags 0x10..=0x27`
(`flags >> 1` in `8..=0x13`):

| flags (tri / quad) | row | raw 8 bytes               | byte3 (shape) | byte4 (vtx off) |
|--------------------|-----|---------------------------|---------------|-----------------|
| 0x10/11 · 0x12/13  | 0   | `04 00 00 05 07 00 00 00` | 0x05          | 0x07            |
| 0x14/15 · 0x16/17  | 1   | `09 00 00 07 06 00 00 00` | 0x07          | 0x06            |
| 0x18/19 · 0x1A/1B  | 2   | `04 00 00 00 02 00 00 00` | 0x00          | 0x02            |
| 0x1C/1D · 0x1E/1F  | 3   | `06 00 00 02 06 00 00 00` | 0x02          | 0x06            |
| 0x20/21 · 0x22/23  | 4   | `07 03 00 01 07 00 00 00` | 0x01          | 0x07            |
| 0x24/25 · 0x26/27  | 5   | `09 03 00 03 0B 00 00 00` | 0x03          | 0x0B            |

- The low 2 bits of byte3 select the packet shape: `0` flat untextured, `1`
  flat textured, `2` gouraud untextured, `3` gouraud textured.
- The quad bit `(flags >> 1) & 1` picks tri or quad, which is why each row's
  second `flags` pair is its quad form.
- Byte1 says whether the prim carries a leading **colour** block: rows 4/5
  (`flags 0x20..=0x27`, `byte1 = 3`) do, rows 0-3 (`byte1 = 0`) do not.
- Rows 0/1 are the **light-source** textured rows: the texture block starts at
  prim offset 0 and normal indices trail the vertex indices.

The full per-mode record layout is in [`formats/tmd.md`](../../formats/tmd.md).

## Per-prim dispatch table (`FUN_80043390`)

`FUN_80043390` is the per-prim dispatcher, and the leaf retail geometry comes
out of. It decodes a primitive kind (`0..19`, `flags >> 1` - `srl s5,s7,0x11`
at `0x800435A4`) and a count, then tail-calls a **20-slot x 4 alpha-bank jump
table**: `0x8007657C` on the SCUS path, `0x801F8968` when the world-map overlay
is paged in (`_DAT_1F800394 & 1`). Each handler runs `RTPT` / `RTPS`, an
`NCLIP` back-face cull, `AVSZ3` / `AVSZ4` for depth, and writes a packet into
the ordering table (deferred `DrawOTag`; no direct GPU DMA).

The alpha bank is the `_DAT_1F800028` offset the dispatcher itself writes:
`0x00` with no blend argument, else `0x50`, raised to `0xA0` by tint bit
`0x04000000` and to `0xF0` by bit `0x20000000` (`0x800434D8..0x80043500`). The
bank is not the blend equation: that is `((a1 >> 24) & 3) << 21`, stored
separately to `0x1F800030`.

| kind | bank 0 (opaque) | banks 1-3 (depth-cued) | topo | colour op |
|---:|---|---|---|---|
| 0-7 | - | - | - | none (NULL in every bank) |
| 8 | `0x8004409C` | (shared) | tri | **NCCS** (lit) |
| 9 | `0x8004423C` | (shared) | quad | **NCCS** (lit) |
| 10 | `0x80044434` | (shared) | tri | **NCCT** (lit) |
| 11 | `0x800445B0` | (shared) | quad | **NCCT+NCCS** (lit) |
| 12 | `0x80043658` | `0x800448B0` | tri | DPCS (cued banks) |
| 13 | `0x80043768` | `0x80044A3C` | quad | DPCS |
| 14 | `0x80043B58` | `0x80044FDC` | tri | DPCT |
| 15 | `0x80043C6C` | `0x80045194` | quad | DPCT+DPCS |
| 16 | `0x800438B8` | `0x80044C14` | tri | DPCS |
| 17 | `0x800439E4` | `0x80044DC8` | quad | DPCS |
| 18 | `0x80043DD4` | `0x800453BC` (b2 `0x800457C4`) | tri | DPCT/DPCS |
| 19 | `0x80043F10` | `0x80045584` (b2 `0x80045988`, b3 `0x80045BB4`) | quad | DPCT/DPCS |

Structural facts, read from the raw table:

- **Kinds 8-11 are bank-invariant** and the only handlers carrying a light
  source. Their consumer is the field's
  [light-source rows](lighting.md#the-light-source-rows).
- **Kinds 12-19 are bank-dependent**: bank 0 is opaque with no colour op,
  banks 1/2/3 add the `DPCS` / `DPCT` depth cue. These are the hot path:
  runtime GTE sampling of a summon / battle catches kinds 16 (bank 1,
  `0x80044C14`) and 18/19 (bank 2, `0x800457C4` / `0x80045988`).
- **Topology is parity-based** (from `AVSZ3` vs `AVSZ4`): even kinds are
  triangles, odd kinds quads.
- **Bank 3** (offset `0xF0`) is a depth-cued handler set like banks 1 and 2,
  not a blend mode. It is the only bank that selects `0x80045BB4` for kind
  19, a tessellating quad leaf: it averages the four corners into a centre,
  fans four triangles from it over the rim and splits each at its edge
  midpoints, emitting sixteen `POLY_GT3` (code `0x34`, `0x80045DE4`) per
  quad, each vertex depth-cued by `DPCT`. The colours are the corners'
  interpolation; what changes on screen is the affine texture map, which
  follows the perspective far more closely over sixteen small triangles.
  The mode-word bit `0x20000000` selects the bank (`0x800434EC`). No
  world-map capture sets it
  ([`world-map-overlay.md`](../../formats/world-map-overlay.md) has the per-bank
  counts); PROT 0903's fire tunnel does (mode byte `0xE9`), and
  `gimard_burning_attack`'s ordering table holds its rings as `GT3`s only.
  Port: `render_kernels::sprite_arm::subdivide_quad`, which the draw-kind-4
  default emitter (`effect_default_arm::vram_mesh`) applies when the colour
  word carries the bit; both hosts draw that emitter's mesh. A mesh part's
  model draw takes the same bank, so `World::part_draw_vram_mesh` splits the
  part's kind-19 quads (group flags `>> 1`) on such a word and leaves its other
  kinds whole (`summon::split_bank3_quads`). Each `GT3` is then its own
  primitive to the near reject and the size limit, and maps its texels affinely
  on its own: V-Windhash's trail (`0x801F79B8` / `0x801F79DC`, word `0xE9`) is
  four quads that run from the blade's edge to tips past the screen, and drawn
  as two triangles each its texture smeared across the frame (the pairs seat on the
  pass's drained focus,
  [cast module](../cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)). Against a
  retail table of the arm, the split's sub-triangle corners and colours (corners `0` /
  `0x80` cued by the level) match packet for packet.
  The leaf lists each `GT3`'s corners in the reverse of the port's order
  (staged index bytes `0x50 0x30 0x00` and siblings at `0x80045BB4..0x80045BE0`),
  and in that order the rim triangles `(1, 3, 4)` / `(2, 4, 5)` of every edge wind
  against the quad. The port turns each such triangle to the parent quad's winding
  (`sprite_arm::subdivide_quad_quad_wound`) for the host's face cull, and a `GT3`
  rasterises the same either way: culled per triangle in the leaf's order, a
  single-sided split quad drew as its inner diamond (PROT 0922's card on Puera's
  arms 4 and 5, colour word `0x60000000`). **A back-facing quad derails it.** The
  winding reject (`bltz` at `0x80045C54`) loops back without the `addiu a1,a1,0x24`
  the drawn path takes at `0x80045C5C`, so every remaining prim of the group
  re-reads the culled one and the group walk resumes `0x24` bytes past it, off
  its next header. Only a single-sided word reaches the reject. PROT 0903's fire
  tunnel (`0xE9`) carries the double-sided bit `0x08`; PROT 0922's card
  (`0x60000000`) does not. The differential `quad_split` runs the leaf through the
  dispatcher against the port with the GTE seeded.
  The leaf rejects whole quads before it splits. `RTPT` over corners
  `0..=2` and `NCLIP`, masked by the dispatcher's word (`0x7FFFFFFF` for a word
  carrying `0x08`, so a double-sided word never culls), drops a back-facing
  quad (`0x80045C30..0x80045C54`); `RTPS` over corner `3` and `FUN_80044798`
  then drop a quad whose four `SXY` all lie off one edge of the frame (every
  `SY < 0`, every `SY >= 240`, every `SX <= 0` or every `SX >= 320`). The sixteen
  `GT3`s of a kept quad take no winding test of their own, only the near reject.
  Port: `prim_near_reject::bank3_quad_rejected` over the corners' GTE
  projection (`gte_sxy`, `QuadView`), applied ahead of the split by
  `effect_draws::part_seen_mesh` on both hosts; the group derail on a culled
  quad is not ported, since no shipped word reaches it. The same differential
  holds the reject against the leaf on quads scattered round and past the
  frame. For a quad wholly in front of the eye the edge test drops only what
  lies off screen, so it moves nothing a projection draws: on V-Windhash's
  films it drops the trail quads that sweep above the frame and every film
  scores as it did.
  Each `GT3` links on its own `AVSZ3` (`cop2 0x158002D` at `0x80046000`,
  `andi v0,v0,0xFFFC` at `0x80046020`), so a sheet at one depth links a shade
  nearer through this leaf than through a quad's `AVSZ4`: `ZSF3 = 0x555` is
  under a third. On a retail table of PROT 0921's arm 5, two discs on one plane
  at `SZ 0x2000` hold the opaque quads in bucket `2048` and the additive `GT3`s
  in `2046`, and the additive disc paints over the opaque one everywhere. The
  port's depth buffer has no bucket to tie on, and two model matrices round
  apart, so the sheets would cross along a line. A kernel keeps the links' order
  instead: `effect_draws` scales a node on this bank about the eye by
  `1 - TESSELLATED_LINK_NEARER_SHARE`, on both hosts, so each vertex comes a
  `256`th of its depth nearer along its own view ray and lands on the pixel it
  had. The share is the port's, not retail's. The port's depth is a 32-bit
  float `1 - near / z`, whose step grows with the depth, and those two discs
  stand `0x2000` draw units out, where two model matrices a turn about the view
  axis apart round further apart than a two-unit offset: on whole passes the
  additive disc failed the depth test against the opaque disc's texels and
  showed only through that disc's holes, hard-edged patches where retail's
  frame holds a smooth sheet. Hiding the opaque record with
  `LEGAIA_DIAG_CAST_HIDE` is what showed the sheet whole. An offset along the
  view axis large enough to clear the rounding moves a far sheet across the
  screen, which the Juggernaut film reads.
- `0x80044798` is not a table entry. It sits between the lit set and the
  cued banks and is the leaves' off-screen reject: a transform-free read of
  the four projected corners (`SXY0..2` plus the first corner saved in
  `s3`) that returns `1` only when all four sit past one screen edge - every
  `y < 0`, every `y >= 0xF0`, every `x <= 0` or every `x >= 0x140`. A quad
  that straddles an edge is kept, so Horn's arm-9 fan spikes run off every
  side of retail's frame. The quad leaves call it only when the colour
  word's top byte carries `0x40` (`lbu -0x2D1(t2)` / `andi 0x40`, kind 19
  bank 1 at `0x800456EC..0x80045704`). The cued bodies for kinds 12..19 are
  full per-kind handlers past it, running to about `0x80045BB4`.
- A double-sided word culls nothing by winding, not even a degenerate
  quad. The quad leaves `and` the `NCLIP` area with the dispatcher's mask
  and branch on its sign (kind 19 bank 1: `bltz` at `0x80045634` for the
  first triangle, `bgtz` at `0x80045668` for the second, run only when the
  first is negative). With the double-sided bit `0x08000000` the mask is
  `0x7FFFFFFF`, the first area is never negative and the second test never
  runs, so a zero-area quad is drawn (and rasterises nothing). The
  draw-kind-4 nodes' word `0xC9000000` carries both that bit and the `0x40`
  off-screen test: of a crown's thirty-two extrapolated sliver quads retail
  links the few that reach the screen, and the port, which draws all of
  them, shows the same pixels. A flat group's `FT4` leaf `FUN_80044DC8`
  branches the other way on a tie: `blez` on the masked first area
  (`0x80044E78`), then `bgez` on the masked second (`0x80044EAC`). Under the
  double-sided mask the second can never pass, so a quad whose first half has
  no area is dropped whole. The backdrop's mirrored copy is drawn under that
  mask. In Cross Beam's close-up (`balden_verial_pre_cross_beam`, Capture 3)
  two of its far quads, `(199, 18)`, `(177, 18)`, `(231, 18)`, `(198, 19)` and
  its neighbour, are missing from retail's table. The port keeps the half that
  faces the eye and fills one row, some `80` pixels a frame. Not ported.
  Which quads go depends on whole screen units, so the set moves with the
  camera and cannot be cut at mesh build. No new vertex field is needed: the
  corner-count word both hosts' vertex stages already read (`prim_c0.w`) holds
  `0`, `3` or `4` over its ordinal fraction, and `5` keeps every `> 3.5` test
  and the fraction's precision. The shared record builder
  (`prim_near_reject::prim_corner_refs`) can set it from the positions, since
  `backdrop_shell_mesh` writes each mirrored quad beside its reversed twin. The
  stages then reject such a primitive when its first half's area on the snapped
  corners is zero, and the boxed-quad test's `< 4.5` widens to `< 5.5`.
- The world map swaps the handlers. The bulk-terrain path uses eight
  overlay-resident replacements for kinds 12..19 (`0x801F7644..0x801F8690`,
  PROT 0901), so a sweep bounded to the SCUS span misses them, and on a
  kingdom overworld the SCUS family is not entered at all.

Provenance: the table's computed `jr` is not statically resolvable, so the
map is read from the SCUS PSX-EXE directly (`t_addr = 0x80010000`, file
offset = `VA - 0x80010000 + 0x800`).

Port: `legaia_render_kernels::prim_dispatch` models the table - `slot_to_kind`
(topology-correct `PolyKind`), `slot_lit` (`NccMode` for slots 8-11) and
`RenderMode::applies_depth_cue` (the cued banks). The `NCCS` / `NCCT` kernels
are `legaia_render_kernels::gte::lighting`, exercised by the `gte_trace` parity
oracle.

## Per-primitive TMD render helpers (`FUN_8002735C` family)

Three helpers hang off the table-driven renderer `FUN_8002735C`. None is
ported as a routine: the port projects and rasterises through wgpu, and the
one visible effect of the clip - the object-effect slab - is reproduced on the
CPU for a raised battle body in PSX mode and as a fragment discard elsewhere ([effect of `+0x42`](mesh-leaf.md#what-a-raised-0x42-draws)).

- **`FUN_80027C6C`** - the per-primitive GTE emitter. Loads a group's
  vertices (`lwc2`), runs `RTPT` (`cop2 0x280030`), and dispatches on the low
  2 bits of the group mode byte (`F` / `FT` / `G` / `GT`) to pack the matching
  `POLY_*` packet into the primitive cursor `_DAT_1F8003A0`. See
  `ghidra/scripts/funcs/80027c6c.txt`.
- **`FUN_80027F00`** - the vertex clip loop. For each edge with an endpoint
  outside the bound at `[0x1F800314]+0x6C`, it computes the crossing fraction
  `((bound - a) << 12) / (b - a)` and calls the interpolator to synthesise a
  clipped vertex before handing the group to `FUN_80027C6C`. It is one pass in
  ring order, not a clip per bound: a corner past a bound gives way to the
  crossing on the edge from the corner before it, then on the edge to the
  corner after it, each made only when that neighbour lies strictly inside, so
  a corner on the bound makes no duplicate. Port:
  `engine-effects::object_effect::far_arm_mesh`, in that order, in `f32` (its
  corners arrive scaled); the `far_arm_clip` differential holds it to retail
  within the integer rounding. See `ghidra/scripts/funcs/80027f00.txt`.
- **`FUN_80029724`** - the interpolation kernel the clip loop calls. Given an
  output slot, two vertices and a q12 fraction `a3`, it lerps X/Y/Z
  (`out = b + ((a-b)*frac >> 12)`) and, by flag word `a2`, the packed
  attributes: bit `0x1` the UV pair at `+0x18/0x19`, bit `0x2` the RGB triple
  at `+0x14..0x16`, bit `0x800` selects the trailing endpoint. Ported as
  `legaia_render_kernels::gte::raster`'s clipped-vertex lerp, `REPLACED-BY`
  the graphics backend's own clipper. See
  `ghidra/scripts/funcs/80029724.txt`.
