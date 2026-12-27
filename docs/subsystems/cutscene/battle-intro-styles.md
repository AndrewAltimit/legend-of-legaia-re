# Cutscene: what the transition styles draw

Part of [cutscenes](../cutscene.md): the per-style draws and style 2's emitter.

<a id="what-the-styles-actually-draw"></a>
## Per-style draws

### Styles 0 and 1 - particle fields

Styles 0 and 1 cut the captured screen into 8x8-pixel patches that fly apart. Both walk `0x488` of
the seeder's 1280 records (the last 120 are seeded and never visited) and read the record the same
way:

| Record offset | Meaning |
|---|---|
| `+0x04` | colour; a **non-zero top byte skips the particle entirely** |
| `+0x08..+0x0C` | Euler angles (into `FUN_80026988`, the rotation) |
| `+0x10..+0x14` | position (through `FUN_8003D344` into the translation slot) |
| `+0x18..+0x1C` | position velocity: radial drift + the fall rate on z, which flies the patch toward the camera |
| `+0x1E` | spawn delay, measured against the scaled entity clock |
| `+0x20..+0x24` | angular rate |
| `+0x28`, `+0x2A` | source patch `u` (low 6 bits) + page (`>> 6`), and `v` |

The pose of each particle comes from the per-record chain at `0x801CFF08..0x801CFF3C` /
`0x801D04E8..0x801D0524`: `SetRotMatrix(view)` → `FUN_8003D344(rec+0x10)` →
`FUN_80026988(rec+0x08)`. Style 1 also ramps each particle's position velocity by `1.375x` per
frame, decays its colour by `-0x50505`, pre-divides the position by 8 before the transform, and
links a moved particle one OT word nearer (`OT+396` vs the shared `OT+400`).

Each particle is one 10-word `POLY_FT4` (`0x801CFEA4..0x801CFF08` / `0x801D0440..0x801D04EC`):
colour code `0x2C` from the record tint, `|= 2` (semi-transparent; the page's ABR is 1, additive)
once the delay has expired, texture page `(rec[+0x28] >> 6) + 0x135` with `u = rec[+0x28] & 0x3F`,
`v = rec[+0x2A]`, corners `(u,v)..(u+8,v+8)`. Pages `0x135..=0x139` are 15bpp pages at
`(320+64k, 256)` - the captured field frame.

The frame in those pages is `224` rows tall. The init clears `(320, 484, 320, 28)` behind its
capture (`0x801CECA0`), from drawn row `224` down, so the part of a tile or patch cut from below the
picture is a hole. The port draws `240` rows and keeps them in the default look; PSX mode clears them
as the init does (`vram_capture::FIELD_CAPTURE_UNDRAWN`).

At the seeded rest pose the projection (`FUN_8005BAC8`, whose return is `SZ3 >> 2`) maps every
cell back onto its own patch. The ticks stop at `0x488` for that reason: 40 columns x 29 rows of
8px cover the 320x240 frame, and the unvisited 3 rows would sample below it.

Style 0 also washes the screen with `0x101010` (`FUN_8004695C`) on every frame after the first.
Both styles latch the packet fields **before** the integration block, so a particle draws its
frame-entry pose and colour.

Style 1 has a sub-emitter, `FUN_801D1CFC`, which draws an expanding shockwave ring behind the
confetti. It runs after the particle loop with the pre-increment clock. For `clock * 0xA0` in
`1..=0x1000` it builds an annulus via the SCUS procedural mesh generator
`FUN_80028158(scratch, 0, 0x60, params)` - case-0 parameters: 96 segments, inner rim radius
`clock * 0xA0` at z 0, outer rim `+2` at z `0xC8`, x/y scale `0xE00`, colour `0x303030` - staged
at view translation `(0, 0, 0x800)`, and dispatches it with flag word `0x89000000` and
`a2 = phase`. The ring fades out as it grows (the depth-cue bank against the flag word's zero
ambient).

### Style 2 - tile shatter

The screen breaks into a `16 x 16` grid of tiles cut from a jittered
`17 x 17` corner lattice (only interior vertices are jittered, so the outline stays a clean
rectangle). A tile record carries eight `SVECTOR` corners - a front face at z `-0x80` and a back
face at z `+0x80` - and packs its velocities into **five of those vectors' pad halfwords**:

| Record offset | Meaning |
|---|---|
| `+0x02` | `tpage` |
| `+0x04` | **world position** (seeded with the tile's grid `(x, y, 0x880)`; `0x880 = GRID_Z + 0x80` puts the front face on the grid plane) |
| `+0x0C` | **Euler angle triple** |
| `+0x14` | the eight corner vectors |
| `+0x1A`, `+0x22`, `+0x2A` | linear velocities (in the corner pads) |
| `+0x3A`, `+0x42` | angular rates (in the corner pads) |
| `+0x54..+0x5B` | UVs, corner `k` at `+0x54 + 2k` |

The fields at `+0x04` and `+0x0C` are the position and the rotation, in that order. The tick's
per-tile call order at `0x801D0DA0..0x801D0DD8` shows it: load the view matrix from `0x1F8003C8`,
push `rec+0x04` through `MVMVA` (`cop2 0x480012`, rotation / `V0` / `+TR`) into `0x1F800348`, then
run `RotMatrix` on `rec+0x0C` into `0x1F800334`. `0x1F800348` is `0x1F800334 + 0x14`, which is
`MATRIX.t[0]`. The integration arithmetic looks correct with the two swapped, and only an emitter
that uses the values shows the error. `battle_intro_tiles` names the fields `pos` / `angles` and
pins both directions in `record_semantics`.

A tile's radial drift accelerates geometrically, because `FUN_801D0E54` doubles `+0x1A` / `+0x22`
every frame. `FUN_801D081C` writes `sin >> 5` / `cos >> 5` into `+0x1A` / `+0x22` and then
immediately zeroes both (`801d0bac` / `801d0bb0`), so only the `DAT_801D2464 == 2` sub-style
carries them at all.

### Style 3 - curtain

The curtain slices the screen twice, first into rows and then into columns:

- `0xF0` horizontal strips, each drawn in two halves (`0xC0 + 0x80 == 0x140`) at
  `y = (row - 120) * (clock + 28) / 28 + 120` - a vertical stretch about the screen centre.
- `0x140` vertical strips, each warped the same way horizontally, culled when the warp pushes them
  off-screen, and stretched vertically by `(|col - 160| * clock) >> 5`.

Both passes **patch the shared descriptor record in place** before every `FUN_801CF1B0` call and
carry no per-strip records.

### Style 4 - swirl

The swirl is a radial fan of the captured screen in 16 bands. Each band samples the trig tables at
stride `0x80`, one entry every 64 units of a 4096-entry table, so `0x21` columns span exactly half
a turn. The other half is written as an x-negated mirror, so a band is `2 * 99` vertices
and not `65 * 3`. A band carries an inner radius `4 + b * 0x10` and an outer `0x14 + b * 0x10`;
the products are clamped to `+-0xA00` (x) and `+-0x760` (y), so the outer bands stop being
circular and become the screen rectangle.

- The band scalar at `+0x08` is a view depth. `FUN_801D1888` stages each band as identity rotation
  (`FUN_80026988` over a zero triple) with translation `(0, 0, scalar)`
  (`0x801D1904..0x801D195C`), and the `> 0x80` draw gate is a near-plane test. The alternating
  rate signs (`((band & 1) ? .. : -..) * 0x1400 + 0xA00`) fly alternating bands toward and away
  from the camera.
- A band half is 64 `POLY_FT4` quads. `FUN_801D1A20` uses the tile shatter's mechanism: a
  synthetic Legaia-TMD object at `_DAT_8007B85C + 0x5DC00` (group header `count = 0x40`,
  `flags = 0x22` - dispatch kind 17 - `ilen = 6`, `mode = 0x2C`), whose 32-iteration loop writes
  **two quads per column pair**: the ring quad `(p, p+1, p+3, p+4)` at colour `0x2C808080` and the
  darker wall quad `(p+2, p, p+5, p+3)` - the far-z copies joined to the near rim - at
  `0x2C404040`, texture page `0x117` (primary, the capture's right 320-column half) or `0x115`
  (mirrored, the left half).
- Before frame `0x5A` the submit goes to `FUN_80043390` with flag word `0x1880_8080`: bit 27
  selects the **double-sided** NCLIP mask (`0x7FFFFFFF`, the dispatcher's `0x80043520..0x80043540`
  decode), without which the x-mirrored half's reversed winding would cull, though an edge-on quad
  (`NCLIP` `0`) still drops. The flag word's non-zero top byte ORs `1` into the dispatcher's third
  argument (`0x800433C0..0x800433CC`), which selects the depth-cue bank: its byte `0x10` links
  each quad at its largest corner `SZ` instead of `AVSZ4`, a quad wholly off the screen drops
  (`FUN_80044798`), and `DPCS` toward the grey far colour at `IR0 = 1` leaves the colours as they
  are; the `0x808080` low bytes multiply nothing because the descriptor's `+0xC` word is zero.
- From `0x5A` on the submit goes to the light-source TMD renderer,
  `FUN_80029888(desc, 0x8180_8080, 0, (clock - 0x3C) * 4)`, which stages a mid-grey far colour
  (`param_2`'s three bytes each `<< 4` into GTE control registers `21`/`22`/`23` at
  `0x800299EC..0x800299F4`) and builds an extra Euler rotation from the fourth argument. The
  rotation is **two axes**: `a3 << 4` goes into the X and Z angle halfwords and Y is zeroed
  (`sh v0,0x58(sp)` / `sh zero,0x5a(sp)` / `sh v0,0x5c(sp)` at `0x80029930..0x80029940`), and bit
  `0x10000` of `a3` zeroes all three. Before that it calls `FUN_8003D20C` to save GTE control regs
  `0..7` to `0x1F800334` and `FUN_8003D190`, whose three instructions are `ctc2 zero, cr5/cr6/cr7`
  - the **translation vector**, which makes the extra rotation act about the origin. Nothing in
  the routine writes a light register (`cr8..cr20`).
- The tick also washes the screen `0x101010` once the *previous* frame's clock has passed the
  bound.
- Inbound bands are cut by the GPU and not by a clip. The prim leaves hand the GPU the GTE's
  saturated `SXY`, and the GPU skips either triangle of a quad whose corners lie more than `1023`
  pixels apart across or `511` down
  ([renderer](../renderer/limits.md#the-gpu-polygon-size-limit)). A band flying at the lens
  carries the clamped screen-rectangle corners, so its quads saturate and vanish on the console
  well before the `> 0x80` gate drops the band. The port applies the same per-triangle rule to
  every intro quad (`battle_intro::gpu_span_cut`, shared with the tile shatter); short of it, the
  captured frame painted the screen at many times its size. A band in the last few hundred units
  before that cut still magnifies the capture several-fold, which is the console's behaviour too.
- The two texture pages pin the trig tables' phase: the primary half's `u = (x >> 4) + 0x20` and
  the mirrored half's `-0x61 - (x >> 4)` stay inside their capture halves only when x is
  non-negative over the sampled half turn, so `_DAT_8007B81C` (the x lane) is sine-phased and
  `_DAT_8007B7F8` cosine-phased - the transpose of the convention the particle-seeder port assumes
  for the same pair.

<a id="what-style-2s-emitter-builds"></a>
## Tile-shatter packets

`FUN_801D0E54`, style 2's emitter, builds packet descriptors and leaves the drawing to the generic
per-prim dispatcher. It contains **zero** coprocessor instructions and one `jal`, to `0x80043390`.
It assembles a synthetic Legaia TMD object in the scratch block at `_DAT_8007B85C + 0x5DC00` and
hands that over. All projection, culling, depth cue and OT linking happen inside the SCUS dispatch
handler, which the engine already models (`render-kernels::prim_dispatch` +
`render-kernels::gte`). The emitter never writes the tile record; the integration in the same
function does.

The object has 8 vertices (the record's `+0x14` corner array), 10 primitives at `0x18` stride,
group header `count = 10`, `flags = 0x22` (dispatch kind `0x22 >> 1 = 17`, TMD descriptor row 4 -
a **flat textured quad**, emitted as `POLY_FT4`, tag `0x09000000`, 10 words), `ilen = 6`,
`mode = 0x2C`. Ten words past the body are zeroed - the group-chain terminator, since the
dispatcher re-reads a header at `body_end + 0x18` and bails on `count == 0`.

The six box faces become ten primitives because the four sides are emitted twice, once opaque with
the tile's own UVs and once semi-transparent over a fixed 64x64 shade page. The semi-transparent
set links last, so it lands on top within its OT bucket. Corner indices are byte offsets into the
8-vector array, packed two per word at `+0x10` / `+0x14`:

| # | corners | code | rgb | UV source |
|---:|---|---|---|---|
| 0-3 | `1,5,3,7` / `4,0,6,2` / `4,5,0,1` / `2,3,6,7` | `0x2E` | `0x60` / `0x40` / `0x30` / `0x20` | shade page |
| 4 | `0,1,2,3` (front) | `0x2C` | `0x80` | record |
| 5-8 | the four sides again | `0x2C` | `0x60` | record |
| 9 | `6,7,4,5` (back) | `0x2C` | `0x20` | record |

Record UVs come from `+0x54..+0x5B`, `tpage` from `+0x02`, `clut` `0`. The shade set is three
literals: `uv0 = (0,0)` .. `uv3 = (0x40,0x40)`, `tpage 0x0027`, `clut 0x7641`.

For each primitive the dispatcher runs `RTPT` on corners 0-2, `NCLIP`, `RTPS` on corner 3, `NCLIP`
again - accepting unless `nclip1 <= 0 && nclip2 >= 0` - a near cutoff against `0x1F80037E`, and
`AVSZ4` for a per-primitive OT slot.

The accept rule is **single-sided**: a planar quad's two strip triangles wind oppositely, so the
straight orientation passes and the reversed one rejects. The packet's back face
therefore reverses its corner order relative to the front (each culls exactly when it
faces away).

A port needs four inputs, all of them pinned:

| Input | Value | Pinned by |
|---|---|---|
| Corner table `0x801CE8BC` | `[0, 1, 17, 18]` | PROT 0979 at `+0xA4`; word 4 is `addiu sp,sp,-0x48`, which bounds it |
| GTE `OFX` / `OFY` | `160` / **`114`**, in 16.16 | the GTE control file of nine save states, across field, battle, load and minigame |
| GTE `H` | `0x80` | `0x801D0D30`: `li a0,0x80` into `FUN_8003D254` |
| The `(448, 0)` shade page | `field_char_textures` entry 0 (below) | mid-transition capture (`autorun_tile_shatter_page.lua`) |

`OFY = 114` is not `240 / 2`. A port that assumes the naive centre puts every screen-space
primitive six pixels low. Oracle: `crates/mednafen/tests/gte_projection_real.rs`.

<a id="the-shade-page-is-disc-data-the-engine-already-parses"></a>
### Shade page

The 4bpp page at VRAM `(448, 0)` that the four semi-transparent side faces stretch over is the
top-left `64 x 64` texel corner of the **field-character texture pack's entry 0**
(`legaia_actor_formats::field_char_textures`, PROT 0874 section 2): a `256 x 256` 4bpp TIM whose
declared destination is `(448, 0)`, uploaded at field init and resident for the whole field
session. `clut 0x7641` decodes to `(16, 473)` - CLUT index 1 of that entry's 16-CLUT block, which
the field uploader lands as a `256 x 1` strip on row 473: a 16-entry black-to-bright ramp (dark
half black, bright half a blue-tinted grey ladder), every entry STP-set in the TIM itself. Since
`tpage 0x0027` carries ABR mode 1, the side faces **add** those ramped texels over their opaque
siblings. The glint comes from the resident player-texture page; the transition has no texture of
its own for it.

A scripted mid-transition capture (`scripts/pcsx-redux/autorun_tile_shatter_page.lua`: breakpoint
on `FUN_801D0D24`, save states on shatter frames 1 / 8 / 24, LoadImage/MoveImage rect log)
confirms the page and the remaining inputs:

- The rect and CLUT row are byte-identical to the pack entry before the encounter, mid-shatter,
  and across two different field scenes, and **no upload touches them during the transition**.
  The page is resident whenever a field scene is (a *battle*-load state lays those VRAM columns
  out differently).
- The scratch view matrix `0x1F8003C8` the per-tile loop loads is identity rotation with zero
  translation from the second shatter frame on, so the per-tile GTE translation is the record's
  position verbatim. On frame one it still holds the field camera's last value, which puts every
  tile behind the near plane, so retail's first shatter frame draws no tiles. `_DAT_8007B6CC`
  (`elapsed != 0`) is the same "not the first frame" signal.
- The FT4 handler's near cutoff reads scratch `0x1F80037E = 0x10`, applied to the `AVSZ4`
  result.
- `ZSF4` is `0x400 >> s` with `s` the scratch byte `0x1F8003A4`. That byte is `4` through the
  whole transition (game mode `9`), where the field holds `3` and the fight `2`; two walk films read
  it at the entry of `FUN_80043390` and `FUN_80044DC8` over the scatter, spin-up, curtain and swirl.
  A primitive's OT depth is therefore its four-corner SZ average over `16`, and the near cutoff
  drops every quad whose average is under `0x100`. The packet links at `OTZ & 0xFFFC` of the
  table's bytes, a whole word.

### Port

`battle_intro::tile_projection` holds the shift (`INTRO_OT_SHIFT`), the scale it gives and the
link rule for every style. PCSX-Redux's software GPU drops a quad wider than the draw limit whole,
where the console drops it a triangle at a time; the port keeps the console's rule and takes the
emulator's only under the PCSX-Redux instrument.

In retail mode `BattleIntro::draw_pass` draws one pass per game frame at the clock it finds and
leaves that frame's step on it. The first pass belongs to the init's own frame and draws nothing,
so the clock runs `0, 2, 5, 8` from a field at step `2`. With smooth motion on,
`BattleIntro::advance_to` draws every vsync.

`battle_intro_tiles::tile_face_quads` is the ten-primitive packet,
`render-kernels::battle_intro::emit_tile` the projection + accept chain (with `euler_rot_psx` as
the `FUN_80026988` port), and the capture path re-lands pack entry 0 in the transition's cloned
VRAM page.

A tile whose record has left progress `0` goes through the depth-cue bank. Slot 17 is then
`FUN_80044DC8`, which drops a quad wholly off the screen (`FUN_80044798`) and runs `DPCS` toward
the zeroed far colour with `IR0 = progress` (`0x80044F5C..0x80044F74`), so a flying tile dims as
it goes; `emit_tile` does the same.
