# Renderer: which mesh leaf a frame enters

Part of [the renderer](../renderer.md): the mesh leaves, the `+0x42` writers and what a raised `+0x42` draws.

Each site that walks an actor's mesh chain makes the same **three-way** choice of leaf,
starting with the same test. `FUN_8002735C` has exactly three `jal` sites in
`SCUS_942.54` (and one in the dev image PROT 0973). Each is taken when the drawn actor's
`+0x42` halfword is non-zero. These pages call that branch the *far arm*, and the branch
for zero the *near arm*:

| Bracket | Gate | Far arm (`+0x42 != 0`) | Near arm |
|---|---|---|---|
| `FUN_8001ADA4` | `lh $s7,0x42($s0)` at `0x8001B220`, `bne` at `0x8001B454` | `jal 0x8002735C` at `0x8001B594` | `+0x7A != 0` &rarr; `FUN_80029888`, else `FUN_80043390` |
| `FUN_8001B964` | `lhu $s2,0x42($s0)` at `0x8001B9E0` (copied to `$s7` at `0x8001BB00`), `bne` at `0x8001BC64` | `jal 0x8002735C` at `0x8001BD88` | same |
| `FUN_80048A08` | `lh $v0,0x42($s0)` at `0x80048E9C`, `bne` at `0x80048EA4` | `jal 0x8002735C` at `0x80048FE4` | same |

```mermaid
flowchart TD
    A["Actor draw bracket<br/>8001ADA4 / 8001B964 / 80048A08"] --> B{"actor +0x42 != 0"}
    B -- yes --> C["FUN_8001C204<br/>object-effect transform + clip bound"]
    C --> D["FUN_8002735C<br/>table-driven renderer"]
    B -- no --> E{"actor +0x7A != 0"}
    E -- yes --> F["FUN_80029888<br/>light-source sibling"]
    E -- no --> G["FUN_80043390<br/>per-prim dispatcher"]
    G --> H["20 kinds x 4 alpha banks<br/>RTPT, NCLIP, AVSZ, packet"]
    D --> I["Ordering table"]
    F --> I
    H --> I
```

The test is on the actor, not on the game mode. In ordinary play the near arm's
dispatcher is the leaf used. `scripts/pcsx-redux/autorun_w4c_mesh_path_census.lua` taps
the three renderer entries and the three tests over four save states, 180 vsyncs each -
a `town01` battle (mode `21`), a `map03` world map (mode `3`), a `nilboa` in-engine
cutscene (mode `3`) and the casino slot machine (mode `3` &rarr; `24`):

- `FUN_8002735C` entries: **0** of 720 vsyncs; `FUN_80029888` entries: **0**.
- Gate hits: 5089 actor draws, every one with `+0x42 == 0` (and so
  `+0x7A == 0`).
- `FUN_80043390` entries: 10621.

The battle state enters none of the three brackets (zero gate hits, 1710 `FUN_80043390`
entries), because it is at the command menu. The arts after-image renderer
`FUN_80049348` draws each motion-trail ghost through the third bracket `FUN_80048A08`,
so a swing would exercise it. On `map03` the world map's case-5 landmark test ran 756
times in 180 vsyncs and took the near arm every time
([`world-map.md`](../world-map.md)).

<a id="the-disc-does-ship-writers-of-0x42"></a>

## Writers of `+0x42`

The census describes the sampled states only. On the disc, four groups of writers put a
non-zero value in that halfword:

- **The actor allocator** (dev-reachable only). `FUN_80020DE0` clears `+0x42` at
  `0x80020EAC` and, when `_DAT_8007B6D0 & 2`, writes `2` at `0x80020EC0`
  (`lui v1,0x8008` / `lw v1,-0x4930(v1)` at `0x80020E88..0x80020E8C`, `andi 2` / `beq`
  at `0x80020EB0..0x80020EB4`). The global is the dev counter: `sw zero,0x3b8(gp)` at
  `0x80015F64` boots it clear, and its only non-zero writers disc-wide are the debug
  menu's store at `0x801CED54` (PROT 0971) and the pad-driven 12-bit ring at
  `0x801EA00C` / `0x801EA030` in the field overlay (increments on pad bit `0x2000`,
  decrements on `0x8000`).
- **A move program.** Move-VM opcode `0x10` writes its u16 operand straight
  into the field: `lhu $v0,2($s0)` / `sh $v0,0x42($s2)` at
  `0x80023420..0x8002342C` ([`move-vm.md`](../move-vm.md)). A cast or summon
  record that issues it non-zero raises the gate for its own actor.
- **A field script.** Field-VM `4C C2 <b>` stores its operand byte into the executing
  (or `0x80`-prefix targeted) actor's `+0x42`: `lbu v0,0x1(s6)` / `sh v0,0x42(s5)` at
  `0x801E26F0..0x801E26FC` in `FUN_801DE840`, `s5` being the actor the prologue resolved
  (`0x801DE898..0x801DE8B0`). The disc-wide
  [field-op census](../../tooling/field-op-census.md) finds 50 clean occurrences in nine
  scenes - `garmel`, `rikuroa`, `station`, `uru`, `uru2`, `kor5`, `jou`, `rugi`, `noaru` -
  every operand `0` or `1`, set and cleared around a scripted event; several targets are
  the player (`F8`). Placed field actors are drawn by `FUN_8001ADA4` / `FUN_8001B964`,
  so these actors are drawn through the far arm while the byte is set.
- **The battle defeat sink.** The defeat fade of the tint SM `FUN_80050120` sinks a
  killed monster (`+0x36 += (record[+0x1F] * step) >> 2`) while its node word `+0x74` is
  not black as last drawn (`0x80050368..0x8005037C`), and stores `1` into its render
  node's `+0x42` beside the height (`sh s4,0x42(a0)` at `0x800504AC`,
  `a0 = actor[+0x22C]`). The per-actor battle draw `FUN_80048A08` then takes its far arm
  for every object of the body, under row 0 as battle setup seeds it (`lo = -0x7FFF`,
  `hi = 0`). That row keeps the half space at and above the stage floor, so the body
  goes down through the floor and leaves no packet once it is under it
  (`player_steal_skeleton_banner`, skeleton `183` down). Port:
  `engine-world-views::battle_draws::battle_actor_floor_clip`, staged as a per-draw clip
  on both hosts.

The `sh $v0, 0x42(...)` pairs inside the brackets themselves (`0x8001B4C8`,
`0x80048F24`) are not writers: their base register is the scratchpad packet
block at `0x1F80xxxx`, a different struct that reuses the displacement.

<a id="what-a-raised-0x42-draws"></a>

## Effect of `+0x42`

The far arm does more than call a different leaf. `FUN_8001ADA4` zeroes two scratch
triples at `0x1F8002C0` (`0x8001B570..0x8001B588`), calls `FUN_8001C204`, and only then
hands the object to `FUN_8002735C`.

`FUN_8001C204` reads `+0x42 - 1` as a row of the **object-effect parameter
table** at `0x80083FF8` (stride `0x14`). It saves the GTE rotation, loads the
base matrix, rotates it by the row's three angles (`+4`, `+2`, `+0`),
transforms the actor's position through that, folds in the actor's own Euler
`+0x24..+0x28`, and stores the working transform at `0x1F800314` with its
translation at `0x1F800328..0x1F800330`. It also copies the row's `+0x10` /
`+0x12` to `0x1F800380` / `0x1F800382` - the bound `FUN_80027F00`'s clip loop
reads as `[0x1F800314]+0x6C`, a word nothing else reads disc-wide besides a
store in the dev image PROT 0973.

A non-zero ("raised") `+0x42` therefore gives the actor a group rotation about the row's
frame plus a per-actor clip bound. The row is written by move-VM ext sub-ops
`0x17..0x1A`
([`move-vm-overlay-ext.md`](../move-vm-overlay-ext.md#0x170x1a-write-the-object-effect-parameter-table))
and seeded at boot as angles `0` with clip words `(-100, -20)`.

Every shipped `4C C2` writes `1`, so every field use selects row 0, and each of the nine
scenes' prescripts writes row 0 through ext `0x17` / `0x18` / `0x1A`. The clip keeps the
slab `lo <= y_eff <= hi`: `FUN_80027F00` drops a vertex below `[0x1F800314]+0x6C` (`lo`)
or above `+0x6E` (`hi`) and synthesises the crossing on each edge. The effect point is
`s * Rrow * (Ractor * v + pos)`, world space turned by the row, because the base
`FUN_8001ADA4` stores at `0x1F8002F4` is the identity (`FUN_8003D178`,
`0x8001B230..0x8001B238`). A zero-angle row (`garmel`'s `0x17`, `lo = -4096`, `hi = 0`)
keeps an actor above the floor plane. The yaw written by `0x1A` (`+4 = 0x400`) turns the
slab into a vertical plane, so the actor appears as it steps through a doorway. `rugi`
and `noaru` place theirs a few units in front of the two NPCs that their scene raises.

In PSX mode the native window clips the raised field player's halves on the CPU in the table
renderer's integers, as it does a sinking battle body (`battle_draws::field_player_table_clip`),
and each piece keeps its primitive's place in the body's link order. A fragment discard against
the plane keeps nearly the same pixels but not the shades: on
`rugi_p2_72_flyin_crossing_displayed`, Vahn half through the slab, it left `302` differing pixels
and the clip leaves `46`. The browser page and the raised NPCs still discard. Grade `capture`.

<a id="the-table-renderers-take-the-cue-level-as-it-stands"></a>

### Depth-cue level

The dispatcher raises the low bit of the cue level it is handed whenever the
colour word's top byte is non-zero (`ori a2,a2,1` at `0x800433CC`), so a node at
level `0` is cued at `IR0 = 1`, and toward a darker far colour the op's floor
takes a whole unit off every baked channel
([shading](../shading.md)). Neither table renderer does that. `FUN_8002735C`
stores its level argument and loads `IR0` from the store (`sw a2,0x160(sp)` at
`0x80027390`, `lwc2` at `0x80027564` and `0x80027934`), and `FUN_80029888`, the
leaf for a node with a deformation weight `+0x7A`, does the same (`0x800298CC`,
`0x80029B90`). The model draw passes both the node's `+0x78` (`lhu a2,0x78(s0)`
at `0x8001B590` and `0x8001B540`).

A node with a raised `+0x42`, or with `+0x7A` set, therefore draws its baked colours
uncued at level `0`, regardless of its mode byte. Kemaro's cave floor (PROT 0918's
record `0x801F8C40`, `+0x42 = 1`, word `0x68000000`, level `0`) is an example. A retail
ordering table has its rows at `0x30`, `0x44`, `0x58`, `0x6C` and `0x80`. When the port
raised the level, each drew a unit low, and dither spread that over an eighth of the
floor's pixels.

A battle body is the same: `FUN_80048A08` hands the tint pass's word and weight to
whichever leaf the node's `+0x42` / `+0x7A` select (`lw a1,0x9d8(gp)` /
`lw a2,0x9dc(gp)` at `0x80048FD0..0x80048FD8`), so a floor-clipped creature or a
shattering body cues at the unmodified weight (`BattleActorDrawPlan::cue_ir0_gte`). The
port's `ColourWord::of` leaves the level unraised for both kinds of node: the `0x90`
film reads `exact` `.9993` with `220` frames identical, and Freed's four crystals
(`0x8A`, arms 3 and 4) `.999`. Grade `disassembly` + `capture`.

<a id="the-clip-reads-the-posed-vertex"></a>

### Clip test

`FUN_8002735C` copies each prim's
object-local vertices to the stack and `MVMVA`s them through `0x1F800314`
(`0x800275A8..0x800275D0`); what that transform holds depends on the bracket:

| Bracket | Actors | Effect point |
|---|---|---|
| `FUN_8001ADA4` | static: placed objects, unanimated props | `s * Rrow * (Ractor * v + pos)` - the keyframe triples at `0x1F8002C0` / `0x1F8002C8` are zeroed |
| `FUN_8001B964` | animated: NPCs, the player | `s * Rrow * (Ractor * (Rkey * v + Tkey) + pos)` - the posed vertex |

For the animated bracket `FUN_8001C204` runs per object after `FUN_8001BE80`
has left that object's interpolated keyframe translation at `0x1F8002C0` and
its angles at `0x1F8002C8..0x1F8002CC`. It transforms the translation through
`Rrow * Ractor` (`FUN_8003D344` at `0x8001C2B8`), adds the transformed actor
position (`0x8001C2C8..0x8001C300`), and turns the matrix by the keyframe's
`RotZ` / `RotY` / `RotX` (`0x8001C2FC..0x8001C328`).

### Port

`engine-effects::object_effect` holds the table (boot seed, battle
re-seed, the four ext writes through the field `MoveHost`) and the clip
math. `World::object_effect_clips` lists every raised context and
`World::object_effect_mesh_clip` turns one into a mesh-space slab for a
draw's model matrix. Both hosts discard outside that slab per draw: the
native mesh shaders through `EFFECT_CLIP_WGSL` (three half-float lanes of the
draw's uniform, staged by `Renderer::set_draw_clips`), the play page through
`u_eclip_m` / `u_eclip_b` (`play_effect_clip`). Since each draw clips in its own
mesh space - the posed mesh for an animated actor - both brackets keep the
same side of the slab as retail.

A fragment discard does not keep retail's texels, though. Retail's clip writes new
corners. Each crossing is the inside end moved toward the outside one by the q12
fraction `((y_other - bound) << 12) / (y_other - y_here)` (`div`, toward zero). Its
object-local vertex halfwords, texel bytes and colour bytes are each stepped by
`((here - other) * t) >> 12` (`FUN_80029724`), and the corner is then projected as a
vertex of the object.

The colours it steps are already cued: `FUN_8002735C` runs `DPCS` on every corner
(`0x80027654..0x800277D0`) before it calls the clip (`0x80027878`). If a colour is
stepped first and cued after, the crossing floors to another unit (`122` where retail's
packet has `121`), which on Dark Eclipse's half-raised creature is one 5-bit step over
much of the body. The port steps between the cued corners and hands the draw the packet
colour its cue takes there (`BattleTableClip::cued_by`).

The GPU maps each kept triangle by its own corners, so on a clipped primitive the texels
move by the rounding of the new corner, and the clip edge is where the whole-unit vertex
projects, not on the plane. Under PSX mode both hosts therefore clip a raised battle
body on the CPU in those integers, its textured half and its untextured one
(`battle_draws::table_clip_vram_mesh` and `table_clip_color_mesh` over
`render_kernels::gte::EffectTransform` and `clip_ring`). The steps are `FUN_8001C204`'s
effect transform per object, the corners' effect `Y`, the ring walk, the fan from the
first corner, and every corner placed through the object's GTE state. The play page
uploads the clipped corners as the body's companion meshes for the frame
(`play_battle_clip_build`). The shader clip then draws a body off PSX mode only, and the
window's `LEGAIA_DIAG_TABLE_CLIP_SHADER=1` puts both halves back on it.
Juggernaut's emergence (`s99`, row 1's slab `-0x300..0`) reads `exact` `.9998` on
retail's steps and words. In a `--gte-at 0x80048E60` recording every object's draw `RT`
/ `TR` equals the port's through arms 11..14, and a RAM image of arm 14 drawn by
`ot-soft` shows the dome's triangles cut to new corners (`(174,63)` / `(145,1)` /
`(176,1)`, texel `V` `93` where the uncut corner reads `95`). Grade `disassembly` +
`capture`.

<a id="a-raised-actors-quads-are-two-triangles-from-the-first-corner"></a>

### Quad split

The renderer hands every quad to the clip as the ring `(v0, v1, v3, v2)` (`a0 = 4` at
`0x80027864`), and the packet call `FUN_80027C6C` turns what the clip keeps into a fan
from its first corner: one `GT3` (or `FT3`) per triangle, each linked at its own `AVSZ3`
(`jal 0x80027C6C` at `0x80027894`; the packet stores at `0x80027CD8` / `0x80027E68`). A
kept quad is therefore cut along `v0 - v3`, where the dispatcher's leaves link a `GT4`
that the GPU cuts along `v1 - v2`.

A `--watch` on a packet of Ozma's (`0xA0`) creature finds both stores under
`0x8002789C`, and that frame's table, drawn by `ot-soft`, reproduces retail's frame to
the pixel. `169` of the creature's quads are `GT3` pairs on `v0 - v3`, in buckets of
their own, and so are all `46` kept quads of Gola Gola's (`0x8C`) flat quads.

A raised battle body (`battle_draws::battle_actor_table_rendered`, the creature of a
cast that raises `+0x42` and a body the defeat fade sinks) is re-cut that way on both
hosts (`legaia_tmd::mesh::fan_quads_from_first_corner`). The second triangle has corners
of its own, so the per-primitive plan treats each as its own primitive. When the quads
were cut along `v1 - v2`, every one mapped its texels over the other pair of triangles.
The field's raised actors are not re-cut yet.

### Winding test of a raised body

`FUN_8002735C` runs `NCLIP` once for each primitive, on its first three corners and
ahead of the clip, and drops the primitive on a negative area (`bltz` at `0x8002755C`
for a quad, `0x8002792C` for a triangle). The call that links the
fanned triangles, `FUN_80027C6C`, has no winding test. Two things follow for a quad
whose halves face opposite ways. If the first three corners face the camera, both
triangles are drawn, including the one that faces away. If they do not, both are
dropped.

PSX mode does the same on both hosts: `table_clip_vram_mesh` and `table_clip_color_mesh`
judge each primitive on the screen words the GTE writes for it
(`ActorGtePlace::battle_screen_point`), and the host draws the result both-sided. When
the port judged each triangle separately, Koru's body under Thunder Needle drew halves
that are not in retail's table and lost others; the strict film
`nilboa_koru_pre_thunder_needle__A3` reads `1.0000` by the primitive and `.9990` by the
triangle. Grade `disassembly` + `capture`.

<a id="a-raised-effect-part"></a>

### Effect parts with `+0x42` set

Move-VM op `0x10` sets `+0x42` on an effect part as well, and the far arm then changes
more than the clip. `FUN_8002735C` runs `NCLIP` on a quad's first three corners and
drops it on a negative area (`0x80027548..0x8002755C`). There is no double-sided mask,
so the word's `0x08000000` is ignored, and the second triangle is never tested. A quad
whose `v0` and `v2` coincide therefore has an area of exactly zero and stays while the
planar quads around it are dropped. The colour word's `0x20000000` does not reach the
sixteen-way leaf either.

PROT 0946's arm 6 raises the sheet `0x801F7A50` (word `0xC9000000`, mode `0x300`) and
its sibling. Of `20 x 4` packets the far arm links only the innermost band, the fan
whose corners meet at the centre, and the floor row cuts that to the half above the
stage. `autorun_cast_sequence.lua`'s `LEGAIA_PRIM_CALLS` shows neither record entering
the dispatcher, and in its `parts.csv` only those two have `+0x42 = 1`.

The area is taken on the whole pixels `RTPT` writes. A quad seen all but edge-on can
face the camera there and away from it on the exact projection, so in PSX mode a
GTE-placed part or node is judged on its own registers' screen words
(`FxPlacement::screen_point`). The pillars of Neo Star Slash have such quads: an ordering table of
`gaza2_card_pre_neo_star_slash__A6` holds six slivers of one pillar that the float
projection dropped, and lacks one it kept, and `39` of the film's `689` drawn frames
differed by such pixels. The
sixteen-way leaf's test on a whole quad reads the same words. Grade `disassembly` +
`capture`.

The far arm cues each corner's packet colour (`DPCS`, `0x80027654..0x800277D0`) before
it clips the ring (`jal 0x80027F00` at `0x80027878`), so a crossing's colour is stepped
between two cued colours. Cued afterwards it can come out a unit low: the foot of Guilty
Cross's beam reads `0x58` in retail's packets, and one unit less moves the dither of up
to `22` pixels a frame. Grade `disassembly` + `capture`.

Port: `engine-effects::object_effect::far_arm_mesh`, a CPU clip of the node's mesh
through `engine-world-views::effect_draws`, so both hosts read one list. When the camera
is not retail's, no face is dropped.

A `4C C2` aimed at the player (`CC F8 C2`, five of the 50 sites, in `uru2`,
`rugi` and `noaru`) runs on the same player stand-in context the `CC F8 40`
scale op uses (`field_step_routed`) and lands in
`FieldVmState::player_field_42`, so the player's draws clip on both hosts
too. Disc-gated test: `crates/engine-scene-host/tests/object_effect_row_disc.rs`.

One known difference: the effect transform leaves out the side buffer's look
turn (`4C 45`,
[`script-vm-menuctrl.md`](../script-vm-menuctrl.md#4c-45-the-11-byte-form)).
`FUN_8001B964` applies it to the drawn object (`0x8001BB40..0x8001BB88`) but
`FUN_8001C204` never reads `+0x94..+0x9A`, so retail clips the unturned head
and the port clips the turned one. It shows only on an actor carrying both
at once.
