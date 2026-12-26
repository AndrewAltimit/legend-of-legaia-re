# Renderer: the tessellating quad leaf

Part of [the renderer](../renderer.md): `FUN_80045BB4`, the leaf that splits a textured quad into sixteen triangles.

The PlayStation maps a texture affinely, without perspective, so a large quad seen at an angle shows its texture bent along the diagonal. The error shrinks with the size of the primitive. For effects that show it badly, a colour word with bit `0x20000000` selects bank 3 of the [dispatch table](dispatch.md#per-prim-dispatch-table-fun_80043390), and kind 19 of that bank is this leaf. No other kind or bank uses it.

## The split

The leaf averages the four corners into a centre, makes four triangles from the centre to the edges, and splits each of those at the midpoints of its sides. A quad becomes sixteen `POLY_GT3` packets (code `0x34`, `0x80045DE4`). Each vertex is depth-cued by `DPCT`, and its colour is interpolated from the corners, so only the texture mapping changes on screen.

Each `GT3` is a primitive of its own: it takes its own near reject and size limit, maps its texture on its own, and links on its own depth.

## Quads it drops

Before it splits a quad, the leaf tests it as a whole:

1. **Facing.** `RTPT` over corners `0..=2` and `NCLIP`, masked by the dispatcher's word, drop a back-facing quad (`0x80045C30..0x80045C54`). A double-sided word (`0x08`, mask `0x7FFFFFFF`) never culls.
2. **Off screen.** `RTPS` over corner `3` and [`FUN_80044798`](dispatch.md#off-screen-reject) drop a quad whose four `SXY` are all past one edge of the frame (every `SY < 0`, every `SY >= 240`, every `SX <= 0` or every `SX >= 320`).

The sixteen triangles take no winding test, only the near reject.

**A back-facing quad breaks the rest of its group.** The reject (`bltz` at `0x80045C54`) loops back without the `addiu a1,a1,0x24` that the drawing path runs at `0x80045C5C`. Every remaining primitive of the group then reads the culled one again, and the walk continues `0x24` bytes past it, away from its next header. Only a single-sided word can reach the reject.

## Depth

Each `GT3` links on its own `AVSZ3` (`cop2 0x158002D` at `0x80046000`, `andi v0,v0,0xFFFC` at `0x80046020`). `ZSF3 = 0x555` is slightly under a third, so at the same depth a triangle links a little nearer than a quad, which uses `AVSZ4`. On a retail table of PROT 0921's arm 5, two discs on one plane at `SZ 0x2000` hold the opaque quads in bucket `2048` and the additive `GT3`s in `2046`, and the additive disc is drawn over the opaque one everywhere.

## Which effects use it

| Effect | Colour word | Double-sided |
|---|---|---|
| Gimard's fire tunnel (PROT 0903) | mode byte `0xE9` | yes |
| V-Windhash's trail (PROT 0947, `0x801F79B8` / `0x801F79DC`) | `0xE9` | yes |
| Puera's card, arms 4 and 5 (PROT 0922) | `0x60000000` | no |

In `gimard_burning_attack`'s ordering table the rings are `GT3`s only. No world-map capture sets the bit ([`world-map-overlay.md`](../../formats/world-map-overlay.md) has the counts for each bank).

## Port

- **Split.** `render_kernels::sprite_arm::subdivide_quad`. The draw-kind-4 default emitter (`effect_default_arm::vram_mesh`) applies it when the colour word carries the bit, and both hosts draw that emitter's mesh. A mesh part's model draw takes the same bank, so `World::part_draw_vram_mesh` splits the part's kind-19 quads (group flags `>> 1`) on such a word and leaves its other kinds whole (`summon::split_bank3_quads`).
- **Corner order.** The leaf lists each `GT3`'s corners in the reverse of the port's
  order (staged index bytes `0x50 0x30 0x00` and siblings at `0x80045BB4..0x80045BE0`).
  In that order the rim triangles `(1, 3, 4)` / `(2, 4, 5)` of every edge are wound the
  opposite way to the quad. The port turns each such triangle to the parent quad's
  winding (`sprite_arm::subdivide_quad_quad_wound`) for the host's face cull. A `GT3`
  rasterises the same either way.
- **Whole-quad rejects.** `prim_near_reject::bank3_quad_rejected` over the corners' GTE projection (`gte_sxy`, `QuadView`), applied ahead of the split by `effect_draws::part_seen_mesh` on both hosts. The broken group walk behind a culled quad is not ported, since no shipped word reaches it.
- **Link order.** The port's depth buffer has no bucket to tie on, so `effect_draws`
  scales a node on this bank about the eye by `1 - TESSELLATED_LINK_NEARER_SHARE`, on
  both hosts. Each vertex comes a `256`th of its depth nearer along its own view ray and
  still projects to the same pixel. The share is the port's own value, not one from
  retail.

The differential `quad_split` runs the leaf through the dispatcher against the port with the GTE seeded: the split, and the rejects on quads scattered round and past the frame.

## Case notes

**V-Windhash's trail.** The trail is four quads that run from the blade's edge to tips
past the screen. Drawn as two triangles each, its texture smeared across the frame. The
pairs are placed on the pass's drained focus
([cast module](../cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)).
Against a retail table of the arm, the split's sub-triangle corners and colours (corners
`0` / `0x80` cued by the level) match packet for packet. For a quad wholly in front of
the eye the off-screen test drops only quads that are off screen. On V-Windhash's films
it drops the trail quads that sweep above the frame, and every film's score is
unchanged.

**Puera's card.** Culled per triangle in the leaf's corner order, a single-sided split quad drew as its inner diamond.

**Two sheets at one depth.** The port's depth is a 32-bit float `1 - near / z`, whose
step grows with the depth. The two discs of PROT 0921's arm 5 are `0x2000` draw units
away. Their model matrices differ by a turn about the view axis, and at that distance
the two round further apart than a two-unit offset. On whole passes the additive disc
failed the depth test against the opaque disc's texels and showed only through that
disc's holes, as hard-edged patches where retail's frame has a smooth sheet. Hiding the
opaque record with `LEGAIA_DIAG_CAST_HIDE` showed the sheet whole. An offset along the
view axis large enough to clear the rounding moves a far sheet across the screen, and
the Juggernaut film's score shows it; the scaling about the eye does not.
