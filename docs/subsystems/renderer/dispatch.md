# Renderer: the TMD dispatch tables

Part of [the renderer](../renderer.md): the per-mode descriptor table, the per-prim dispatch table with its winding test, and the per-primitive helpers.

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
- The quad bit `(flags >> 1) & 1` picks tri or quad, so each row's second `flags` pair is its quad form.
- Byte1 says whether the prim carries a leading **colour** block: rows 4/5
  (`flags 0x20..=0x27`, `byte1 = 3`) do, rows 0-3 (`byte1 = 0`) do not.
- Rows 0/1 are the **light-source** textured rows: the texture block starts at
  prim offset 0 and normal indices trail the vertex indices.

The full per-mode record layout is in [`formats/tmd.md`](../../formats/tmd.md).

## Per-prim dispatch table (`FUN_80043390`)

`FUN_80043390` draws the primitives of a TMD group. It works out what kind of primitive the group holds and calls the routine that draws that kind. The routine is called a *leaf* on these pages. For each primitive a leaf does the same five things:

1. Project the corners (`RTPT`, and `RTPS` for a quad's fourth).
2. Drop the primitive if it faces away ([winding test](#winding-test)).
3. Work out its depth (`AVSZ3` / `AVSZ4`).
4. Compute its colours, if the kind has a colour operation.
5. Write a GPU packet and link it into the ordering table. The table is drawn later by `DrawOTag`; a leaf sends nothing to the GPU itself.

The leaf is looked up in a table of 20 kinds by 4 banks. The table is at `0x8007657C`, or at `0x801F8968` when the world-map overlay is loaded (`_DAT_1F800394 & 1`).

**Kind** (`0..19`) is `flags >> 1` of the TMD group (`srl s5,s7,0x11` at `0x800435A4`). Even kinds are triangles and odd kinds quads.

**Bank** selects a variant of the leaf. The dispatcher computes it from its colour argument and stores it as an offset in `_DAT_1F800028` (`0x800434D8..0x80043500`):

| Bank | Offset | Selected by |
|---:|---|---|
| 0 | `0x00` | a cue weight of `0` (`beq zero,a2` at `0x80043494`) |
| 1 | `0x50` | any other weight; a non-zero top byte of the colour word raises it to at least `1` |
| 2 | `0xA0` | bit `0x04000000` |
| 3 | `0xF0` | bit `0x20000000` (`0x800434EC`) |

A bank is not a blend equation. The equation is `((a1 >> 24) & 3) << 21`, stored separately in `0x1F800030`.

### The leaves

| Kind | Bank 0 (opaque) | Banks 1-3 (depth-cued) | Shape | Colour operation |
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

- **Kinds 8 to 11** are the only ones with a light source, and are the same in every bank. The field's [light-source rows](lighting.md#the-light-source-rows) use them.
- **Kinds 12 to 19** draw almost everything else. Bank 0 writes the colours as they are stored; banks 1 to 3 add the depth cue (`DPCS` / `DPCT`). GTE sampling of a summon or a battle finds kinds 16 (bank 1, `0x80044C14`) and 18 and 19 (bank 2, `0x800457C4` / `0x80045988`).
- **Bank 2** has leaves of its own for kinds 18 and 19 only, which write one flat colour a packet. Its untextured kinds are bank 1's, so a near-camera ghost's `G4` keeps its four corner colours (the table of `spirit_gala` holds one, code `0x3A`).
- **Kind 19 in bank 3** is the one leaf that writes more than one packet a primitive. It splits a quad into sixteen triangles, which reduces the texture warp ([the tessellating quad leaf](tessellating-quad.md)).

On the world map, the terrain path uses eight replacements for kinds 12 to 19 from the overlay (`0x801F7644..0x801F8690`, PROT 0901). The kingdom overworlds never enter the SCUS leaves, so a search limited to SCUS misses them.

### Winding test

`NCLIP` gives twice the signed area of a projected triangle: positive when it faces the camera, negative when it faces away, and `0` when it is seen edge-on. A leaf first masks the area with the dispatcher's word. The mask is `0xFFFFFFFF`, or `0x7FFFFFFF` for a double-sided colour word (bit `0x08000000`), which makes every area non-negative.

A quad has two halves, and the leaves differ in how many they test and in what they do with an area of `0`:

| Leaves | First half | Second half | A quad with an edge-on half |
|---|---|---|---|
| Triangles | drop if `< 0` (`bltz`) | - | an edge-on triangle is linked |
| Lit quads (kinds 9, 11) | drop if `< 0` (`bltz` at `0x8004430C`, `0x80044668`) | not tested | linked when the first half is edge-on |
| Quads of kinds 13, 15, 17 | keep if `> 0` (`blez`) | keep if `< 0` (`bgez`) | linked only when the other half faces the camera |
| Kind 19, banks 0 to 2 | keep if `>= 0` (`bltz`) | keep if `<= 0` (`bgtz`) | always linked |
| Kind 19, bank 3 | drop if `< 0` (`0x80045C54`) | not tested | linked when the first half is edge-on |

The second half's corners run the other way round, so its facing sign is reversed. Its test only runs when the first half did not decide. The branch pairs are at `0x80045634` / `0x80045668` (kind 19, bank 1), `0x80045A38` / `0x80045A6C` (bank 2) and `0x80044E78` / `0x80044EAC` (kind 17, `FUN_80044DC8`).

Two consequences are visible on screen:

- **Both sides of a two-faced sheet.** A mesh that needs two sides holds each quad twice, wound both ways. When one half of a kind-19 quad projects to a line, both copies pass and the sheet is drawn twice, which shows on a blended surface. The port does the same in PSX mode (`gt4_half_edge_on`).
- **Flat quads under the double-sided mask.** For kinds 13, 15 and 17 the masked second half can never be negative, so a double-sided quad whose first half is edge-on is dropped whole. For kind 19 the first test always passes, and a quad with no area at all is linked and fills nothing.

### Off-screen reject

`FUN_80044798` is not in the table. It is a helper between the lit and the cued leaves that reads the four projected corners (`SXY0..2` and the first corner, saved in `s3`) and returns `1` when all four are past the same edge of the screen: every `y < 0`, every `y >= 0xF0`, every `x <= 0` or every `x >= 0x140`. A quad that crosses an edge is kept.

Who calls it depends on the leaf. Bank 0's never do. In the depth-cued banks kinds 14 to 18 call it on every colour word (kind 16 at `0x80044D80`), kind 19 only when the word's top byte has bit `0x40` (`lbu -0x2D1(t2)` / `andi 0x40`; bank 1 at `0x800456EC..0x80045704`), and kinds 12 and 13 never do. A triangle passes its last corner twice (`mfc2 s3, SXY2` at `0x80044D78`).

Only the left-edge test can remove something a player would see: a packet with a corner
on column `0` and none to its right is dropped, where the bottom, right and top tests
only drop packets that cover no pixel.

### Port

`legaia_render_kernels::prim_dispatch` models the table: `slot_to_kind` (the shape, as `PolyKind`), `slot_lit` (`NccMode` for kinds 8 to 11) and `RenderMode::applies_depth_cue` (the cued banks). The `NCCS` / `NCCT` kernels are `legaia_render_kernels::gte::lighting`, checked by the `gte_trace` parity oracle.

The table's computed `jr` cannot be resolved statically. The map above was read from the SCUS PSX-EXE (`t_addr = 0x80010000`, file offset = `VA - 0x80010000 + 0x800`).

### Case notes

<a id="the-backdrops-mirrored-copy"></a>

**The backdrop's mirrored copy.** It is drawn under the double-sided mask (colour word `0x48000000`), so retail links each of its quads once, whichever way it faces. The port draws the copy as a pair of opposite windings, each quad beside its own reversed twin (`backdrop_shell_mesh`), and two rules follow from that.

Both twins carry the pair bit of the `CBA` word (`0x8000`, `CBA_DOUBLE_SIDED_BIT`), and the shaders keep one of the two. Without the bit, a kind-19 quad with an edge-on half would draw both, one blended row too many (`noaru_slippery_v2_pre_big_wave`, 59 pixels of row 90, where retail's table holds one packet for `(87, 90)`, `(52, 90)`, `(111, 90)`, `(79, 91)`).

A flat textured quad of the copy whose first half is edge-on is dropped, in the vertex stage ([the masked flat quad](#the-masked-flat-quad)). In Cross Beam's close-up (`balden_verial_pre_cross_beam`, Capture 3) two of the far quads, `(199, 18)`, `(177, 18)`, `(231, 18)`, `(198, 19)` and its neighbour, are missing from retail's table for this reason.

**Slivers of a crown.** The draw-kind-4 nodes' word `0xC9000000` carries the double-sided bit and the `0x40` off-screen test. Of a crown's thirty-two extrapolated sliver quads retail links the few that reach the screen. The port draws all of them and shows the same pixels.

**Quads that cross the screen edge.** Horn's arm-9 fan spikes run off every side of retail's frame, because a quad that straddles an edge is kept.

**Terra's sheet.** In Terra's summon (`0x9F`) two copies of one quad, `(248, 81)`, `(248, 81)`, `(205, 118)`, `(209, 109)`, are both in retail's table with the first half edge-on. Culling the copy whose other half faces away left about a hundred pixels of the blended sheet dark.

## The masked flat quad

`FUN_80044DC8` drops a flat textured quad drawn under the double-sided mask when its
first half has no area on screen ([the winding test](#winding-test)). The area is taken
on the packet's whole-pixel corners, so the set of dropped quads changes with the camera
and cannot be cut when the mesh is built.

The port marks such a quad in the corner-count word that both hosts' vertex stages read
(`prim_c0.w`). The word is `0`, `3` or `4` over the primitive's ordinal fraction, and
`5` on a quad drawn both sides. The value `5` still passes every `> 3.5` test and leaves
the fraction's precision as it is.
`legaia_render_kernels::prim_near_reject::mark_masked_quads` recognises the mirrored
copy's quads from the indices and positions, by the reversed twin beside each. The
vertex stage then rejects a marked `POLY_FT4` (`TSB_FLAT_QUAD_BIT` without
`TSB_GOURAUD_BIT`) whose first half has no area on the snapped corners
(`masked_flat_quad_dropped` in `prim_reject.rs`, `maskedFlatQuadDropped` in
`webgl-shaders.js`). The parity test `a_masked_flat_quad_edge_on_drops_on_both_hosts`
runs both.

The rule applies in PSX mode only. A clean frame draws at a resolution where the
quad still has height, and dropping it would open a gap in the picture. The
backdrop's untextured quads are outside the rule. Its spinning slot `1` is not
marked either: its mirrored copy is a draw of its own under a both-sided `NCLIP` word, with no twin beside each quad. No recording shows
one of its quads edge-on.

An effect node's mesh is tested on the CPU, on its projected corners, so it takes the same drop
there under a double-sided colour word (`leaf_links` in `effect_draws.rs`, both hosts).

## Per-primitive TMD render helpers (`FUN_8002735C` family)

Three helpers belong to the table-driven renderer `FUN_8002735C`. None is ported as a
routine, because the port projects and rasterises through wgpu. The one visible effect
of the clip, the object-effect slab, is reproduced on the CPU for a raised battle body
in PSX mode and as a fragment discard elsewhere
([effect of `+0x42`](mesh-leaf.md#what-a-raised-0x42-draws)).

- **`FUN_80027C6C`** - the per-primitive GTE emitter. Loads a group's
  vertices (`lwc2`), runs `RTPT` (`cop2 0x280030`), and dispatches on the low
  2 bits of the group mode byte (`F` / `FT` / `G` / `GT`) to pack the matching
  `POLY_*` packet into the primitive cursor `_DAT_1F8003A0`. See
  `ghidra/scripts/funcs/80027c6c.txt`.
- **`FUN_80027F00`** - the vertex clip loop. For each edge with an endpoint outside the
  bound at `[0x1F800314]+0x6C`, it computes the crossing fraction
  `((bound - a) << 12) / (b - a)` and calls the interpolator to synthesise a clipped
  vertex before handing the group to `FUN_80027C6C`. It makes one pass in ring order,
  not a clip per bound. A corner past a bound is replaced by the crossing on the edge
  from the corner before it, then by the crossing on the edge to the corner after it.
  Each crossing is made only when that neighbour lies strictly inside, so a corner on
  the bound makes no duplicate. Port: `engine-effects::object_effect::far_arm_mesh`, in
  that order, in `f32` (its corners arrive scaled). The `far_arm_clip` differential
  checks that it matches retail within the integer rounding. See
  `ghidra/scripts/funcs/80027f00.txt`.
- **`FUN_80029724`** - the interpolation kernel the clip loop calls. Given an
  output slot, two vertices and a q12 fraction `a3`, it lerps X/Y/Z
  (`out = b + ((a-b)*frac >> 12)`) and, by flag word `a2`, the packed
  attributes: bit `0x1` the UV pair at `+0x18/0x19`, bit `0x2` the RGB triple
  at `+0x14..0x16`, bit `0x800` selects the trailing endpoint. Ported as
  `legaia_render_kernels::gte::raster`'s clipped-vertex lerp, `REPLACED-BY`
  the graphics backend's own clipper. See
  `ghidra/scripts/funcs/80029724.txt`.
