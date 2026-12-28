# Renderer: the shatter renderer

Part of [the renderer](../renderer.md): `FUN_80029888` and `FUN_80029DD8`, the screen shatter.

A body whose `+0x7A` word is non-zero is not drawn by the per-prim dispatcher but by
`FUN_80029888` (field: `FUN_8001ADA4` case 5 and `FUN_8001B964`; battle: `FUN_80048A08`,
which copies the actor's `+0x1BA` into the node's `+0x7A` through `FUN_80047430` at
`0x800480A4`). The routine breaks the mesh into its own triangles and moves each one
separately. It does not spin the whole model.

The caller passes `a3 = (row[+8] << 16) | +0x7A`, where `row` is the 12-byte
record at `0x8007BE60 + node[+0x6D] * 12`: three halfwords `off`, a fourth
halfword `h3`, and the flag word. Call the low half `v`.

`FUN_80029888` prepares the shared state once per object:

- it moves every vertex by `off` (`0x80029B3C..0x80029B88`) and moves the
  object's translation by `-M * off` (`FUN_8003D344` at `0x800298E4`), so
  `-off` is the burst centre;
- it builds `F = RotMatrix(v << 4, 0, v << 4)` into the scratchpad matrix
  `0x1F800314` (`FUN_80026988` at `0x80029958`; skipped under flag `0x10000`)
  and scales it by `0x1000 - v` under flag `0x40000` (`FUN_8005B4E8` at
  `0x8002998C`);
- it stores `a3` at `0x1F8003FC` for the emitter, and resets that word to
  `0x00FFFFFF` on exit.

`FUN_80029DD8` then handles one primitive at a time. It averages the
primitive's vertices into a centroid `c` (`x * 0x555 >> 12` is `/ 3`), loads a
per-primitive matrix, and transforms each vertex about `c` with `MVMVA`
(`cop2 0x480012`) before the ordinary `RTPT` through the restored object
matrix:

```text
vertex' = F * (vertex + off - c) + c + c * v / 128      (flags & 0x3A0000 == 0)
```

Every triangle therefore spins about its own centre while the triangles fly apart,
`v / 128` of their distance from the burst centre per unit. At `v = 0x1000` a triangle
is 33 times as far out as it started.

Each shard then passes a depth window before it links: `AVSZ3` over its three `SZ`,
`OTZ` stored (`swc2 $7` at `0x8002A4D0`) and the packet skipped unless
`OTZ - 0xA1 < 0x3F5F` unsigned (`0x8002A4DC..0x8002A4E4`). Nothing on this path stages
`ZSF3`. The per-prim dispatcher sets `0x555 >> s` on entry and restores the saved word
on exit (`0x80043554..0x8004357C`), and that word is `0x155` in the GTE control file of
every catalogued battle and field state. A shard therefore links only while
`0x155 * sum SZ >> 12` is in `0xA1..0x4000`: a mean depth of about `645` in battle, ten
times the plain near floor.

Palma's (PROT 0928) arm 6 is an example. The four shell nodes it breaks on the zero row
fly toward the lens, and from `v = 48` retail's frame shows none of the near ones.
Without the window they paint an orange sheet across half the screen; with it the film
reads `.999`.

A quad is two triangles, `(v0, v1, v2)` and `(v1, v2, v3)`, each with its own
centroid (the quad's second centroid is summed at `0x80029E4C..0x80029EC4`
and swapped in at `0x8002A550`). The routine runs `RTPT`, `AVSZ3` and the
`0xA1..0x4000` depth window but no `NCLIP`, so a shattering body draws both
sides of every triangle. Its colours are the packet's colour word through
`DPCS` against the caller's far colour and `IR0`, the same cue the plain
dispatcher takes.

| Flag (in `row[+8] << 16`) | Effect |
|---|---|
| `0x10000` | No spin (`F` is the identity) |
| `0x40000` | Each triangle shrinks with `0x1000 - v` |
| `0x20000` | No outward push: triangles spin and shrink in place (`0x80029FD4`) |
| `0x100000` / `0x80000` / `0x200000` | Sweep along view X / Y / Z: a front at `h3 - v` (or `h3 + v` when `h3 <= 0`) moves across the body; only triangles past it come apart, each by its own distance past the front (spin `(d << 4, d << 2, d << 4)`, push `d / 128`, shrink `0x1000 - d * 8` floored at `0`). The rest draw intact with the identity (`0x8002A030..0x8002A1B8`). |

The sweep measures each centroid in **view** space. `FUN_8003D344` at `0x8002A000` runs
`MVMVA` with the translation, through the object's own GTE matrix (`M`, `T - M * off`),
and subtracts the node's view translation `+0x2C..+0x34`, which the caller stages at
`0x1F8003BC`. The front therefore crosses the body along a camera axis, measured from
the actor's origin. A past-the-front triangle under `0x10000` does not rebuild the
matrix: it scales whatever the previous triangle left in `0x1F800314`.

Of the field's flag words only `0xC` (`jagaroom`) sweeps. In battle PROT 0912 (Freed)
writes the same `0xC` into row 1 with `h3 = -0x400` and re-forms its creature under it,
the front climbing from the floor as `+0x1BA` falls, and PROT 0916 (Aluru) writes it
with `h3 = -0x800` for its own creature's assembly. The object matrix includes the
battle world scale (base matrix `16384 * I`), so a triangle's measure is four times its
body-space height.

The field's `43 07` script op writes the row and ramps `+0x7A` from `0` to `0x1000`
([`script-vm/opcodes-actor-ctrl.md`](../script-vm/opcodes-actor-ctrl.md#0x43-sub-7--8---the-spin-and-shrink-deformation)).
In battle the writers are the cast modules: six summons raise their own creature's
`+0x1BA` (seat 7) to break it up or assemble it, and Zenoir and Jedo raise it on
monsters
([`cast-module.md`](../cast-module/notes-directors.md#the-shatter-effect-on-monsters)).

Effect parts can shatter too. `FUN_8001ADA4`'s model loop tests a part's `+0x7A` while
its `+0x42` is zero (`0x8001B454..0x8001B464`), for a library mesh and for the
draw-kind-4 emitters' scratch model alike, and move-VM op `0x11` sets the per-tick rate
the part tick ramps it by. Zenoir's summoning mound, Nighto's crystal and Vera's two
arm-5 glows burst this way (`engine-effects::part_shatter`; the ribbon takes the same
test). A shattered default-arm node is built without handler bank 3's sixteen-way quad
split, which only the per-prim dispatcher applies.

A shard's corner is rounded down twice. `FUN_80029888` folds the row's burst offset out
of the object's translation, `T - M * off` (`0x800298E4..0x80029918`), and
`FUN_80029DD8` hands `RTPT` the corner with `off` added, so the corner may be a unit
away from `M * v + T`. A sweep row measures its front through the same loaded matrix.
PSX mode places an effect part's shards by both (`FxPlacement::bursting_from`,
`sweep_frame`); otherwise Zenoir's burning curtain in arm 5 of the `0x9A` film is a
pixel off at about one corner in six. Grade `disassembly` + `capture`.

An effect part's draw reads the row its own `+0x6D` names, from the same global table
move-VM op `0x21` writes (`0x8002377C..0x800237D4`). Terio Punch's planet (PROT 0953
record `0x801F7A3C`, a textured default-arm disc on Xain's side-band page) sets row 3 to
flags `7` before its `+0x7A` ramp: no spin, no push, a shrink of `0x1000 - v`, so the
disc stays whole on screen. Drawn on the zero row it burst into spinning wedges with the
backdrop showing through them (`battle_tunnelc_xain_terio_punch_mid_cast`'s arm 6). PROT
0959 has the same pair of writes. Port: `SummonScene::part_draws_with`,
`default_arm_draws_with`, `sprite_arm_draws_with` and `ribbon_draws_with`, which `World`
hands `World::shatter_row`. Grade `disassembly` + `capture`.

Module code writes the table too. Palma's (PROT 0928) arm 0 writes row 1: offset
`(0, 0, -0x200)`, front `h3 = -0x600`, flags `0xC`, a sweep along view Y with the shrink
(`0x801F6BBC..0x801F6BE0`). Arm 4 selects that row for its crystal `0x801F9260` when it
places it (`sb v1,0x6d(v0)`, `v1 = 1`, in the delay slot at `0x801F74A4`). When the port
drew the crystal on the zero row, it burst whole, with spinning shards spread over the
screen on the frame its `+0x7A` ramp began. On its own row the front climbs the crystal
from below and its first shards stay on the sphere's rim, as in retail's table
(`summon_body_writes::apply_palma_writes`, `capture_spawn_pokes`).

## Blend mode of a shard

A shard keeps its primitive's texture page and depth and loses its blend mode:
`FUN_80029DD8` masks the page word with `0x19F` (`0x8002A3F4`, `0x8002A4C0`). The mode it
adds back is the actor's draw word's, `(+0x74 >> 24 & 3) << 5` when bit 31 is up, and `0`
otherwise (`0x80029A14..0x80029AB0`). The additive light on `rugi`'s warp pads therefore
turns half transparent on the pass it breaks up. Port: `shatter::shard_tpage`, applied to
field characters and placed objects. Battle bodies and effect parts still keep the
primitive's own mode. Grade `disassembly` + `capture` (`warp_vortex`).

## Port

`legaia_render_kernels::shatter` (`crates/render-kernels/src/shatter.rs`):
`ShatterObject::new` is the prologue, `ShatterObject::triangle` the
per-triangle half, integer like the GTE (q12 `RotMatrix`, the `* 0x555 >> 12`
centroid, the halfword stores). `shatter_local_triangles` runs it over an
object-local mesh in index order, a fresh object state per TMD object, and
returns one corner per index: the shards share no vertex, so a host draws
them de-indexed, both sides (`SHATTER_NCLIP`). Every host keeps its plain
path untouched while the word is zero.

| Host | Battle body | Field NPC |
|---|---|---|
| Native `play-window` | `shattered_battle_mesh` (`redraw_passes.rs`) re-uploads the posed body when `BattleActorDrawPlan::shatter` is up | `shatter_npc_meshes` (`redraw_stage.rs`) builds both halves at the live clip pose when `World::field_npc_shatter` is up |
| Browser play page | `play_battle_actor_shatter`, posed and drawn from a de-indexed companion mesh (`LegaiaFieldActors.shardMesh`) | `play_npc_shatter_states` / `play_npc_shatter` in `field-actors.js`, the map viewer's `field_scene_npc_*` twins too |

The battle hosts hand the kernel each object's sweep frame through
`shatter::bone_sweep_frame`: the object's pose under the body-to-view map
`engine-world-views::battle_draws::battle_shatter_view` (world scale, camera `Rx(pitch) * Ry(yaw)`, the
body's facing), measured from the body root.

Under PSX mode the native window places a battle body's shards as retail's `RTPT` does.
`FUN_80029DD8` hands each moved vertex, a halfword in the object's own frame, to `RTPT`
under the object's matrix, so the corner is `M * v + T` with the GTE's truncation, the
same eye point as a whole body's corner (`ActorGtePlace::battle`, `ActorGteBone`). The
window builds each object's GTE state for the drawn pose, measures the sweep through it
(`shatter::gte_sweep_frame`, with the node's eye translation) and puts every corner on
`shatter::shard_eye_point` (`shatter::shatter_vram_mesh_placed`); the body then draws
through the camera alone, as a placed body does. An `f32` pose over the local shard puts
corners a pixel away from the packets.

A shattering body's ghosts are placed the same way about their own ring position, and
cue at the walk's stored weight `0x1000`: the low bit `FUN_80043390` raises under a mode
byte is not in `FUN_80029888`. The browser page keeps the `f32` pose for its ghosts.

The render scale `+0x72` is applied after the shatter, not before it: the shatter
renderer moves the halfwords of the mesh, and the node's matrix has the scale
(`0x8001B240..0x8001B2C4`). A draw-kind-4 ring node's mesh is built in its own
halfwords, shattered, and only then scaled
(`effect_default_arm::default_arm_draw_row_in`), as a part's is
(`SummonPartDraw::apply_render_state`). Scaled first, each corner rounds a second time
ahead of a push that multiplies the centroid (`c * v >> 7`, six times over at
`v = 640`). Freed's assembly (`0x8A`, PROT 0912 arms 8 and 9) is fourteen such ring
nodes at scale `0xE00` falling `0x100` a pass: its arm 8 reads `.9997` a pair and arm 9
`.9962`, the film `.9979`.

A battle effect part's sweep is measured the same way
(`effect_draws::part_shatter_sweep`: the camera, the node's `Rx * Ry * Rz` and its
render scale, from the node's origin). A shattered part, draw-kind-4 node or battle body
keeps only the shards inside the depth window (`shatter::shard_in_depth_window`, on both
hosts), drawn both sides.

A field NPC takes both through the frame's retail camera (`shatter::FieldShardPlace`):
the sweep measures each centroid through the object's GTE matrix, so `jagaroom`'s `0xC`
front crosses the body along view Y, and a shard outside the window is not drawn. A host
with its own viewpoint (the map viewer, a free camera) measures along the object's axes
and drops no shard.

Two things are not modelled: a draw-kind-4 node's sweep frame (its own axes), and the
`DPCS` colour of the lit rows `0x10..0x17`, whose shards keep the mesh's own colours.

For looking at the renderer, `LEGAIA_DEBUG_SHATTER=<v>` (with
`LEGAIA_DEBUG_SHATTER_FLAGS` for the field row) stamps a value onto every monster and
placed NPC in the native window, and the play page's `debug_shatter(value, flags)` does
the same.
