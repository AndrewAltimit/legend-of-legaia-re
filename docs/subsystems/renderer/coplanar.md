# Renderer: coplanar surfaces

Part of [the renderer](../renderer.md): retail's ordering model and the port's depth policy for coplanar surfaces.

Retail has **no depth buffer**. Every primitive goes into the ordering table by its mean
GTE Z and the table is drawn back to front. The assets use coplanar surfaces freely, and
drawing order decides which one is visible:

- a small decal on a large base usually goes into a **nearer bucket**, so it paints
  after the base and stays on top. Its mean Z is local, while the base's averages a span
  that reaches deeper;
- prims in the **same** bucket resolve by insertion order (`AddPrim` is a
  head insertion, so the earliest-emitted prim draws last, on top);
- **double-sided prims** - one triangle authored once per visible side with
  opposite winding - never conflict, because the per-prim `NCLIP` rejects the copy that faces away from the camera.

In a depth-tested port each of these becomes per-pixel z-fighting. A disc census over
`town01` / `rikuroa` / `jou` finds about 200 double-sided pairs per cave or town
environment pack (about half differing per side in UVs), dozens of exactly coplanar
decal prims inside single meshes, and hundreds of cross-draw pairs where terrain tiles
overlap each other or a placed slab.

The port resolves each class where it occurs, shared by the native renderer
and the site's WebGL viewers:

| Class | Kernel | Rule |
|---|---|---|
| Double-sided pairs | `legaia_tmd::mesh::mark_double_sided_pairs` | flag both copies; the shader discards the away-facing one |
| Intra-mesh decals | `legaia_tmd::mesh::separate_coplanar_prims` | nudge each overlapping layer half a unit toward its visible side |
| Cross-draw overlaps | `legaia_engine_scene::coplanar_draws` | lift the smaller / later draw `DRAW_NUDGE` per rank (in depth only) |
| Walk-ground vs floor art | `coplanar_draws::GROUND_SINK` | sink the ground layer `0.4` units at render sites |
| Depth precision | reversed-Z (native), scaled near plane (WebGL) | keeps sub-unit offsets resolvable at any distance |

## Double-sided pairs

`mark_double_sided_pairs` is an opt-in post-pass the
scene-assembly consumers run (preservation / export builders stay
byte-faithful). It flags both copies in bit 15 of the per-vertex CBA
attribute, unused by the PSX CBA encoding, and the fragment shaders discard
the away-facing copy of flagged prims only. Outside the field pass this is
the only `NCLIP` the port applies; the field pass also runs the
[global back-face cull](culling.md#the-field-pass-culls-back-faces). Which facing is
"away" depends on the view chain's reflection parity. Every chain that draws
a model with retail's handedness shares one parity: the native field frame,
the native orbit cameras (`orbit_camera_mvp` ends in a Z flip that undoes the
callers' Y-only flip), the site's assembled views (Y flip plus screen-X
mirror) and the site's single-mesh `buildMvp` (X and Y flipped together, a
half turn about Z). A Y-only flip draws the mirror image - Noa's Ra-Seru on
the wrong forearm against the retail battle frame - and inverts the facing.
The WebGL shader takes the parity as the `u_pair_front` uniform (`0` on those
chains; a single-mesh matrix is read for its own, `mvpTurnsWinding`); the
native shader's is fixed by its field frame. The minigame venues run the pass in
the clean frame (`venue_link::mark_twins`).

## Intra-mesh decals

`separate_coplanar_prims` nudges each successive
overlapping layer half a unit toward its visible side (the negative
cross-product side of the emitted winding), with ranks assigned by greedy
graph colouring so chains of edge-adjacent prims alternate 0/1 instead of
accumulating. Retail art authors about 1-unit offsets for the decals it
separates explicitly, so the nudge stays inside authored practice.

Both passes run over the **hybrid** of a TMD's textured and untextured halves as one
stream (`legaia_tmd::mesh::resolve_hybrid`), because baked floor shadows and wall
paintings are untextured `F*` / `G*` prims lying on textured bases. The kernel merges
the halves, runs both passes, then splits positions back to their owning half. A flagged
colour vertex stores the pair bit in blend bit 14 (`BLEND_DOUBLE_SIDED_BIT`): the
colour-mesh shader's facing discard reads it natively, and the web merge moves it to the
merged CBA bit 15. Both hosts call the one kernel (native `assets.rs` static-env +
posed-placement builds; web `build_hybrid_env_mesh(_posed)`).

## Cross-draw overlaps

`coplanar_draws` detects coplanar overlap clusters across a scene's resolved `EnvDraw`
list (terrain + placed layers) and returns a per-draw world offset. The largest surface
in a cluster stays put, and each overlapping smaller / later draw lifts `DRAW_NUDGE` per
rank toward the surface's visible side. This reproduces the usual result of mean-Z
bucketing, where the small decal is on top.

Equal planes rank by emission order. They share a bucket, and a bucket draws its
last-linked packet first, so the draw emitted first lifts. The hosts give the kernel the
placed objects ahead of the terrain cells (`coplanar_draws::emission_order`), because
the field frame body `FUN_80016444` runs the actor render passes (`FUN_8001D140`,
`0x800166A4..0x80016738`) before the decoration pass (`FUN_8001D058` at `0x80016784`).
`koin1`'s prize-counter banner, a placed additive sign on its terrain cell's brick
panel, is such a tie. Retail's display list has the banner's packets at lower addresses
than the panel's and draws them after the panel. Ranked terrain-first, the panel would
lift over the banner and hide it.

A lift never points down. A plane visible from below (a fallen log's underside) moves
up, because a downward lift can sink it past the ground heightfield's `GROUND_SINK`
(`vell`'s log). All three hosts that assemble field scenes apply the same map: the
native play-window in its placement / posed-prop resolvers, and the browser play page
and the field-scene viewer in their placement / terrain position exporters. The drift
gate's sim-pair rows pin all three call sites.

<a id="the-lift-is-taken-in-depth"></a>

## Depth lift

A lift moves the draw's whole surface, and most lifted ground tiles also meet a
neighbour they do not overlap. There the lift opens a step. Seen from some angles the
step is a crack that shows the space behind it, a dashed line along the tile seam. The
ledge where `rayman`'s collapse scene leaves the party shows one. Retail, with no lift
and no depth buffer, never draws it.

The native play-window therefore keeps the lift beside each baked field draw
(`FieldDrawLifts`) and draws the tile at its authored position. It tests the tile's
depth as a point nearer the eye by the lift's length, taken at the view depth of the
draw's origin (`coplanar_draws::depth_lifted_camera`, a constant added to the depth row
of the draw's camera; under PSX mode's per-primitive order the same constant moves the
link depth the shader keys). The tile still draws over its coplanar neighbour, and its
edges still meet the adjacent tiles.

The browser play page does the same. `field_terrain_lifts` / `field_placement_lifts`
give it each draw's lift beside the lifted positions. The scene pass takes the lift back
out of the model (`_liftedModel`) and stages its length as `u_depth_lift`. The vertex
stage divides that length by the draw origin's `w` and pulls the clip depth and the
log-depth `w` nearer by the result (`_stageDepthLift`). This applies in both modes on
both hosts.

The pull is a length, not a fixed fraction of view depth. A fraction small
enough to stay inside one ordering-table bucket far from the eye pulls a near
draw less than its coplanar partner already stands apart: `conc3`'s lab draws
one ring tile twice, as terrain cells `241` and `245` (retail links both
`0x3C` quads in bucket `2174` and draws cell `241`'s last), and with the lift
at `1 / 4096` of view depth cell `245`'s copy, a tenth of a unit nearer at a
depth of `426`, painted over the lifted one.

Two planes are candidates when they share a bucket of quantized plane (normal and
distance), and the order in which the buckets are met decides the offsets. The buckets
are not built: a decorated map has millions of them, nearly all with one plane.
`coplanar_draws::PairSearch` finds the same pairs by where the planes lie. It bins them by
coarse normal and by the 256-unit squares each covers in its own plane, compares the planes of a
bin, and computes for every pair the first bucket the two share. Sorting the pairs by that
bucket gives the order of the bucket walk, so the offsets are the same (the
`binned_walk_matches_the_bucket_walk_*` tests pin it, one of them on every field scene of
the disc).

Five properties of the kernel each prevent a z-fight that appears only from some view
angles:

- **Normal families.** Conflicts are partitioned by normal (clustered by
  angle, never by quantizing the normal into a hash key); each family gets
  its own colouring and lift component, and the components sum. One rank per
  draw resolves only the largest conflict - a draw lifted along Z for its
  floor tie keeps fighting a wall on X.
- **`DRAW_NUDGE = 0.75` is not commensurate** with the intra-mesh `0.5`
  nudge or retail's 1-unit decal lattice. A whole-draw lift of exactly `1.0`
  maps a mesh's authored offset layer onto the neighbouring draw's base
  plane.
- **Rank capacity is 16**, above the largest mutual-overlap clique in the corpus
  (`taiku`'s plaza stacks six-plus instances of one slab on a single plane). With a low
  clamp, the draws past the limit would all share one lift.
- Plane distance is measured point-through-plane, never `d - d`. Two
  matching sloped clusters carry representative normals that differ by float
  noise, and at world coordinates that scales into tens of units of spurious
  `d` difference (the bucket walk computes its distance key against the
  bucket's own quantized normal for the same reason).
- **A final repair pass** re-measures every detected pair under the summed
  offsets and bumps any still-coincident pair apart; per-family lifts of a
  pair that conflicts in many families can otherwise sum back into
  coincidence.

## The walk-ground heightfield

The `.MAP` walkable base grid is a fourth surface layer. Indoors and in towns the env
pack lays authored floor art on the same plane with a different tessellation (`koin6`:
the whole 972-triangle ground grid and the env floor slabs at `y = 0`), which z-fights
as wedge streaks along the grid's cell diagonals. The port sinks the ground layer
`coplanar_draws::GROUND_SINK` (`0.4`) units below its authored height at every
**render** site (native `heightfield_to_vram_mesh`, the play page / field-scene viewer /
kingdom-walk position exporters, the dance stage). The authored art is then on top, and
the ground still draws where nothing covers it. The heightfield struct keeps its
authored heights, because the `.glb` exporter and the fishing shore-anchor height
queries must not shift.

## Depth precision

The native renderer runs **reversed-Z**
(`renderer/depth.rs::reverse_z`: clip `z' = w - z`, depth cleared to 0,
compares mirrored to Greater / GreaterEqual, applied at the two MVP upload
sites so every camera inherits it). With the `Depth32Float` target, depth
resolution stays proportional to view depth (about `z * 2^-23`), so the
sub-unit nudges and the assets' 1-unit authored offsets resolve at every
distance up to `SCENE_FAR`. The clip `w` row is untouched, so CPU blend-order
keys and the shaders' `clip_pos.w` depth-cue reads are unaffected. WebGL2 has
no clip control and keeps a fixed-function 24-bit buffer, so its single-mesh
projection scales the near plane with the framing distance (`buildMvp`).

**Oracle and known residual.**
`engine-scene/tests/coplanar_residual_disc.rs` rebuilds a scene's final
world-space triangle soup as the hosts draw it (hybrid passes, yaw-instanced
draws, lifts applied, ground sunk) and scans for surviving coplanar
overlapping pairs; `DIAG_ALL=1` sweeps the whole field corpus. It tolerates
two residuals:

- **Same-position stacks of curved shells** (`jouine`'s flesh walls), which
  no translation can separate everywhere.
- **Slivers the lift itself makes.** `koin4`'s one survivor is two decoration meshes
  from its env pack (extraction PROT entry 571, offsets `0x5770` and `0x9AC8`, both
  placed unrotated) sharing two planes: `z = 12288`, where their wall faces coincide,
  and `x = 13056`, where they meet edge to edge with no authored overlap. The lift that
  clears the first is `[0, -0.75, -0.75]`, and both components lie inside the second
  plane, so it turns the shared edge into an overlapping strip exactly `DRAW_NUDGE` wide
  (94.56 units of overlap, against 0 at authored positions). The lift cannot be dropped:
  without its Z component 8 pairs / 32 604 units fight on the real plane. Both planes
  are far above `MIN_PLANE_AREA`; the kernel declines the pair because `aabb_overlaps`
  correctly reports edge-adjacent at authored positions, and the strip is half the
  kernel's `1.5`-unit adjacency margin. No retail display list of `koin4` is in the save
  library to compare against; the nearest, a `koin3` field run, shows 4
  screen-coincident groups above 16 px out of 1471 packets, each a different texture
  family with a stable winner.
