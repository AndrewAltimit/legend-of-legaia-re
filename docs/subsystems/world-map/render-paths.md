# World map: terrain renderers and the actor dispatcher

Part of [the world map subsystem](../world-map.md): the eight overlay renderers that add haze and
curvature to overworld meshes, the routine that ticks each actor list, and the dispatcher that
draws each actor.

<a id="top-view-bulk-terrain-render-path-overlay-replaced-per-prim-renderers"></a>

## Overworld mesh renderers

The overworld has no terrain renderer of its own. The map display's terrain (game mode `0x0D`),
the walk view's decoration cells and the landmark actors are all ordinary TMD meshes drawn through
`FUN_80043390`, the SCUS per-prim renderer. On the world map its dispatch **switches** to overlay
versions of its leaf renderers, which add the distance haze and the curvature.

```mermaid
flowchart TD
    A["FUN_8001ADA4 case 5<br/>mesh chain at actor +0x44"] --> Q{"actor +0x42 set?"}
    C["FUN_801F69D8<br/>cell sweep"] --> D
    Q -- yes --> T["FUN_8002735C<br/>table-driven TMD"]
    Q -- no --> E{"actor +0x7A set?"}
    E -- yes --> V["FUN_80029888<br/>environment-mapped"]
    E -- no --> D["FUN_80043390<br/>per-prim dispatch"]
    D --> F{"_DAT_1F800394 bit 0"}
    F -- clear --> S["SCUS table 0x8007657C<br/>4 alpha rows"]
    F -- set --> O["Overlay table 0x801F8968<br/>1 row, PROT 0901"]
    O --> L["Slots 12..19<br/>leaves with depth cue"]
```

`FUN_80043390` selects one of two function-pointer tables on
`_DAT_1F800394 & 1`:

| Flag | Table base | Rows | Where it lives |
|---|---|---|---|
| clear | `0x8007657C` | 4 (alpha 0/50/A0/F0) | SCUS_942.54 |
| set | `0x801F8968` | 1 (alpha 0 only) | world-map overlay |

The overlay branch does not add the alpha offset `_DAT_1F800028`, so only its
first row is meaningful. `0x801F8968` is the base the dispatcher materialises
(`lui s4,0x8020` / `addiu s4,s4,-0x7698` at `0x800435F4..F8`), not the first
populated word: slots `0..7` are eight zero words and the twelve live entries
begin at `0x801F8988`. The SCUS table has the same shape. The index is the
prim group's flag halfword `>> 1` (`srl s5,s7,0x11` at `0x800435A4`,
`sll s5,s5,2` at `0x800435C4`, selection at `0x80043614`;
`legaia_tmd::descriptor` decodes the same field).

Slots 8..11 are the lit rows and share SCUS's low-mode dispatchers
(`0x8004409C, 0x8004423C, 0x80044434, 0x800445B0`). Slots 12..15 are the untextured flat / gouraud
shapes and 16..19 the textured ones, all overlay-resident. A shape's `olen` is its GPU packet
length, and each leaf's GTE sequence agrees (`RTPT` alone for three vertices, `RTPT` + `RTPS` for
four; `dpct` where the packet carries three colour words):

| Slot | Address | Shape (group `flags`, `olen`) | GTE cue |
|---|---|---|---|
| 12 | `0x801F7644` | `F3` untextured flat triangle (`0x19`, 4) | `dpcs` `0x801F7764` |
| 13 | `0x801F7838` | `F4` untextured flat quad (`0x1B`, 5) | `dpcs` `0x801F7A50` |
| 14 | `0x801F7F78` | `G3` untextured gouraud triangle (`0x1D`, 6) | `dpct` `0x801F80A4` |
| 15 | `0x801F8198` | `G4` untextured gouraud quad (`0x1F`, 8) | `dpct` `0x801F8330` + `dpcs` `0x801F83F4` |
| 16 | `0x801F7AA4` | `FT3` textured flat triangle (`0x21`, 7) | `dpcs` `0x801F7BD0` |
| 17 | `0x801F7CCC` | `FT4` textured flat quad (`0x23`, 9) | `dpcs` `0x801F7E64` |
| 18 | `0x801F8454` | `GT3` textured gouraud triangle (`0x24`/`0x25`, 9) | `dpct` `0x801F8590` |
| 19 | `0x801F8690` | `GT4` textured gouraud quad (`0x26`/`0x27`, 12) | `dpct` `0x801F890C` + `dpcs` `0x801F8928` |

Each leaf loads vertex indices from the TMD prim body, looks vertices up in the actor's vertex
pool (`a2`), runs them through the GTE, and emits one GPU packet into the chain at
`_DAT_1F8003A0`. The source meshes are the kingdom slot-1 TMD pack plus the runtime-positioned
character / NPC mesh chains in `_DAT_8007C354` and siblings.

A static `addprim` scan does not find these leaves (nor `FUN_8002735C`), because the prim command
byte is read from the per-mode descriptor table `DAT_8007326C` and not built with `lui` / `li`
immediates. It finds only direct emitters such as the ripple, the HUD sprite batch `FUN_8002C69C`
and the screen tint. The dynamic probe
[`scripts/pcsx-redux/autorun_prim_pool_writers.lua`](../../../scripts/pcsx-redux/autorun_prim_pool_writers.lua)
has its top PC hits in `0x801F7344..0x801F8DBC`.

`mednafen-state prim-dispatch-table <save>` decodes both tables out of a save
state's main RAM; `--overlay-targets-only` emits the eight addresses for a
Ghidra `dump_funcs.py` `TARGETS` list
([`psx_ram_image::prim_dispatch`](../../../crates/ram-image/src/prim_dispatch.rs)).

<a id="per-slot-delta-vs-scus-sibling"></a>

### Haze and curvature pass

Every overlay leaf is its SCUS sibling plus a **distance-cue pass** between the GTE projection and
the OT packet write:

1. `Z_far = max(z1,z2,z3) >> shift`.
2. Load `IR0` and `RGBC`, then `dpcs` / `dpct`. The gouraud shapes (slots 14, 15, 18, 19) cue
   three colours with `dpct` (the quads add a `dpcs` for the fourth); the flat shapes (12, 13, 16,
   17) cue one colour with `dpcs`. The untextured leaves run the pass too.
3. Add a per-Z LUT value into the packet's vertex screen coordinates.

The parameters are at GP-relative offsets in the per-frame render context:

| GP offset | Role |
|---|---|
| `-0x2e0` | Word OR'd into the value written to `RGBC` (cop2 data reg 6) at `0x801F774C..0x801F7758`. |
| `-0x2dc` | Loaded by `lwc2 t0` into cop2 data reg **8 = `IR0`**, the depth-cue interpolation factor - *not* a fog colour. |
| `-0x2d1` | Flags byte; bit `0x10` selects the OT-bucket index source (`max(SZ) >> shift` vs `AVSZ`/`OTZ`), with the cue path running either way. |
| `-0x2bc` | Pointer to a per-Z LUT (2-byte entries, indexed by `Z >> 5`) whose entry is shifted **left by 16** and added to each vertex `SXY` word - i.e. a per-vertex **screen-Y nudge**, not an RGB tint (`0x801F776C..0x801F7794`). |
| `+0x90`  | Z shift exponent (controls how aggressively far-plane Z compresses). |

The `-0x2bc` table is the curvature buffer `FUN_800271A8` builds
([renderer](../renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8)), not a
fog ramp. How the walk view feeds `IR0` is under
[ground texturing](ground-texturing.md#ground-texturing); the world-overview page's stand-in for
that cue is in [`world-overview-viewer.md`](../world-overview-viewer.md#distance-haze).

### Comparison with the port

`retail-exec`'s `world_map_prim_leaves` runs all eight leaves through `FUN_80043390` with the overworld bit set and the GTE initialised, and compares every linked packet with the kernels used by the hosts' PSX-mode mesh stages:

- **Curvature.** Each corner's `SY` is bent by the entry its own `SZ` indexes
  (`curvature_closed_form`).
- **Colour.** The depth cue is applied to every packet colour at the GTE's precision (`dpcs_channel`; `DPCT` on the
  gouraud corners, `DPCS` on the first). The level is loaded into `IR0` unclamped: `0x1000` under
  a non-zero mode byte is `0x1001`, one unit past the far colour on a channel above it.
- **Near and off-screen tests.** The near reject uses the unbent `AVSZ` or, under the word's
  `0x10`, the farthest corner. The off-screen test `FUN_80044798` uses the bent corners, for kinds
  `14..19` only.
- **Winding.** The test reads the **unbent** corners, masked by the dispatcher's double-sided
  word. A triangle is kept on `NCLIP >= 0`; quads 13, 15 and 17 on a first half `> 0` or a second
  half `< 0` (`blez` / `bgez`, kind 17 at `0x801F7D7C` / `0x801F7DB0`); quad 19 on `>= 0` or
  `<= 0` (`bltz` / `bgtz` at `0x801F8740` / `0x801F8774`), so an edge-on first half keeps a
  kind-19 quad and drops the others.

**Winding in the hosts.** With the bent corners, about one random primitive in twenty has the opposite winding, so a host that culled the triangle it rasterises would drop or keep the wrong ones. The hosts test the unbent corners instead. Under the world-map object pass's
`NCLIP` (`camera_frame::world_map_object_nclip`, the native window's world-map draw marks and the
play page's `play_world_map_object_nclip`) and an overworld bend, the vertex stage projects each
corner without the bend (`overworld_unbent_winding` in `engine-render`'s mesh shaders,
`overworldUnbentWinding` on the play page), rejects a triangle that faces away and a quad whose
halves (`[0,1,2]`, `[1,3,2]`) both do, and tells the fragment stage to keep the rest regardless of their bent winding. For an edge-on half the rasteriser's winding decides.

**Ground cells.** `FUN_801F89B8` draws the ground and has rules of its own
(`overworld_ground_link`):

- It bends `SXY` *before* its `NCLIP`, so a cell's winding is the bent corners'.
- It drops a cell whose `(x + 1, z)` corner is nearer than `SZ = 0x40` or whose halves both face
  away (`NCLIP` over `(x+1,z)`, `(x+1,z+1)`, `(x,z+1)` above zero and over `(x+1,z)`, `(x,z)`,
  `(x,z+1)` below it, `0x801F8CFC..0x801F8D78`).
- Its off-screen test (every corner below row 240, left of column 0 or right of column 320) is the
  rasteriser's own clip.

Both hosts' vertex stages apply the near and winding drops per ground cell on the overworld
(`overworld_ground_dropped`, `overworldGroundDropped`); `retail-exec`'s `view_window` compares the
emitter's linked cells, corners, colours and table entries with the port.

<a id="per-frame-render-pass-iterator---fun_8002519c"></a>

## Actor-list iterator `FUN_8002519C`

Each frame ticks the game's actors in five passes, one per linked list. `FUN_80016444` invokes the
iterator `FUN_8002519c` (328 bytes) five times, against the list heads at
`_DAT_8007C34C..._DAT_8007C36C`:

```c
for (node = *(list_head); node != NULL; node = node->next) {
    if (node->flags & 0x8) {
        if (node->flags & 0x200) {
            // already-emitted path: skip the heavy work
        } else if (node->fn == &FUN_80021df4) {
            // standard per-frame actor tick
            ...
        }
    } else {
        ((void (*)(void *))node->fn)(node);   // jalr node->fn
    }
    // mark `flags |= 0x200` to dedupe in case the list is walked again
}
```

Per-actor record fields the iterator reads:

| Offset | Type | Role |
|---|---|---|
| `+0x00` | `actor *` | Next pointer (singly linked list, `NULL` terminates). |
| `+0x0C` | `void (*)(actor *)` | Tick function (the entry point `jalr` calls). |
| `+0x10` | `u32` | Flags; bit `0x8` selects the early-return path, bit `0x200` is the "already-emitted this frame" guard. |
| `+0x14` | `u32` | Saved next-pc copy used by the early-return path. |
| `+0x18` | `u16` | Halfword count exposed at `+0x20` for the early-return path. |
| `+0x44` | `chain *` | Optional prim-chain head; freed via `FUN_80017b94` when bit `0x800` is set. |
| `+0x48` | `u8 *` | Move-VM bytecode base (for actors whose tick is `FUN_80021df4`). |
| `+0x70` | `u16` | Move-VM PC in halfword units; the actual byte offset is `2 * actor[+0x70]`. |

Tick functions seen in the world-map passes:

| Tick function | Role |
|---|---|
| `FUN_80021DF4` (SCUS) | Steps the move VM via `FUN_80023070(actor)`. The effect nodes on list `_DAT_8007C350` use it. |
| `FUN_8003BC08` (SCUS) | Calls the motion VM (`FUN_8003774C`), move-buffer setup (`FUN_800204F8`) and the field overlay's visibility cull `FUN_801D79E8` ([motion-vm.md](../motion-vm.md)). The placed / scripted actors on list `_DAT_8007C354` use it. |
| `FUN_801D1344` (PROT 0897) | Player master frame handler. |
| `FUN_801DA51C` (PROT 0897) | Entity / encounter SM. |
| `FUN_801E76D4` (PROT 0897) | Top-view debug controller; returns immediately when top view is off. |

<a id="per-actor-render-dispatcher---fun_8001ada4"></a>

## Actor render dispatcher `FUN_8001ADA4`

`FUN_8001ADA4` (2456 bytes) draws each actor according to its render mode. The same frame issues
six render calls into the stack-swap wrapper `FUN_8001D140`, which forwards into it. It walks the
same lists and switches on `actor[+0x56]` (render mode `1..0xB`). The only skips are node flags
`& 0xA` and the draw-kind range; there is no mode or overworld test.

- **Case 4** (effect nodes), on `actor[+0x9E]` flags
  (`0x8001B060..0x8001B160`), followed by the ordinary model draw:
  - bit `0x4000` -> `FUN_8002A5A4` (SCUS, `8002a5a4.txt`, 183 instructions), the **sprite
    arm**. Builds one billboard quad into the actor's prim group: four corner
    vertices from the source record's half-dims (`+0x18` / `+0x1A`, `z = 0`),
    orientation from `param_2 & 3` (0 / 90 / 180 degrees). The primitive is a
    textured-gouraud `POLY_GT4` (GP0 `0x26`, 9-word stride, `tpage` / `clut`
    `0x3C` / `0x9`) when `(param_2 >> 3) & 7 == 0`, otherwise a shorter
    semi-transparent gouraud quad (GP0 `0x22`, 6-word stride, `0x2C`); colour
    from record `+0xC..+0x12`. Ends by zeroing a `0x14`-word tail. Port:
    `engine-effects::effect_sprite_arm::sprite_arm_draws` (the `PORT:` tag sits
    on `engine-minigames::baka_impact_fx`).
  - bit `0x2000` -> `FUN_801CFA48`, a function entry (`addiu sp,sp,-0x70`) in
    the **battle-action** overlay PROT 0898 and in no other image. It is the
    lightning effect-ribbon emitter the PROT 0973 dev harness labels
    `THERNDER1`, so the arm resolves only while the battle overlay is
    resident ([`battle-action-helpers.md`](../battle-action-helpers.md#overlay-local-prng-fun_801d0290)).
  - else -> `FUN_80028158` (SCUS, `80028158.txt`, 1395 instructions; distinct from the motion
    VM `FUN_80038158`). The multi-primitive default shape: walks the source
    record and emits a batch of gouraud / textured `POLY` packets
    (`0x24`-word stride). Port: `engine-effects::effect_default_arm`.
- **Case 5** (full TMD). Iterates the mesh chain at `actor[+0x44]`
  (`[0]` = count, `[1..n]` = mesh pointers, each `pool_tmd + 0xC + obj*0x1C`)
  and per entry calls one of:
  - `FUN_8002735C` - the 60-GTE table-driven TMD renderer, when
    `actor[+0x42] != 0` (`bne $s7` at `0x8001B454`). No sampled state's drawn
    actor has that word set, though the disc ships writers of it
    ([renderer.md](../renderer/mesh-leaf.md#the-disc-does-ship-writers-of-0x42)).
  - `FUN_80029888` - environment-mapped TMD, when `+0x42 == 0` and
    `actor[+0x7A] != 0`. Also unentered in every sampled state.
  - `FUN_80043390(mesh, color, tpage)` - the fall-through, and the leaf every
    measured overworld landmark draws through
    ([renderer.md](../renderer.md#which-mesh-leaf-a-frame-actually-enters)).
- **Cases 1, 2, 3, 6, 7, 8** - distance-LOD / particle / sprite-billboard
  branches calling `FUN_8001B73C`, `FUN_8001B964`, `FUN_800480D8`,
  `FUN_8002B944/94C/954`, `FUN_8001C204`.
- **Case `0xB`** - the [CLUT-walk stepper](ground-texturing.md#water-and-clut-animation).

<a id="case-4-on-the-overworld-the-ridge-puffs"></a>

### White band over `map01`'s ridges

Retail shows a white band above the ridges of `map01`. It is a column of cloud sheets drawn by
kind-4 effect nodes. The state `keikoku_chest_preload` holds seven live ones on list
`_DAT_8007C350`, all move-VM ticked (`FUN_80021DF4`) with bit `0x4000` set, in a column at
`x = 9152`.

**Spawner.** A spawner record moves itself to `(9152, -320 + rand % 160, 10432)` (ext op
`0x2F 0x05` rewrites op `0x07`'s Y operand), spawns child `0x26`, waits `24 + rand % 32`, spawns
child `0x27`, waits 64, and loops while story flag `0x2FA` stays clear (`2F 14 02FA`). One child
stays at the spawn point; the other sets a Z velocity of `-4 << 3` with op `0x00` and drifts down
the column. The capture holds four of the first (`z = 10432`) and three of the second
(`z = 9216 / 9624 / 10068`).

**Sheet.** Each puff is a `1024 x 256` sheet (`+0xB4 / +0xB6`) on texture page `0x26` (VRAM
`(384, 0)`, ABR `1` additive), texels `(0, 0x40)..(0x3F, 0x5F)` through CLUT `0x774A`
(`(160, 477)`, a grey ramp with `STP` set). The sprite arm scales the sheet by the render scale
`+0x72`, which the spawner `FUN_80021B04` stores from its fourth argument (`0x80021DAC`, before
the first move-VM run); the ambient install `FUN_800252EC` and op `0x25`'s child spawn both pass
`0x1000`. A part spawned with `+0x72 = 0` collapses every corner onto the node.

**Eight sheets per node.** Both children run move-VM op `0x3C` with a count of `8` after their
sprite op. It sets the model list's count word to `8`, switches the node to the keyframe-mesh mode
`+0x5A = 6`, and stores an eight-part keyframe pose behind `+0x4C`. Op `0x3D` gives every part a
target and the cursor rate `+0xD0 = 0x0C`, which the part tick adds to the blend cursor `+0x22`
each frame ([move-vm.md](../move-vm.md#keyframe-pose-ops-0x3c--0x3d)). Case 4 points all eight
slots of the list at the one built quad (`0x8001B08C..0x8001B0B4`) and, at `0x8001B160`, passes a
`+0x5A == 6` node to the animated renderer `FUN_8001B964` with `+0x4C` as a one-frame clip, so
slot `i` is the quad translated by part `i`'s blended keyframe. The keyframes are pure X / Z
translations: the sheets open out from about `+-256` to `+-1280` units either side of the node
over a puff's life.

**Packets in the capture.** The walked OT holds 52 page-`0x26` packets: seven nodes with a pose
block (two more hold none and draw nothing), eight slots each, less four off screen. Their colours
(`0x7F`, `0x5C`, `0x1F`) are the depth cue of each node's fade level `+0x78`. Later opaque terrain
in the OT paints over the lower part of the band, so what remains is along the far ridge, most of
it under the party HUD.

**Port.** Both hosts draw the kind-4 list on the overworld
(`World::active_effect_kind4_draws`), one quad per posed part
(`engine-effects::effect_sprite_arm::sprite_arm_draws`). The ambient tick runs the part
tick's motion block (`engine-effects::part_motion`, `FUN_80021DF4`
`0x800228A0..0x80022B90`), which reproduces the population: six to eight live sprite-arm
nodes, half of them drifting. The test
`crates/engine-core/tests/overworld_puff_column_disc.rs` pins this. The hosts' other FX
passes (effect-pool billboards, effect models, summon and stager parts) stay off on the
overworld. The dispatcher has no such restriction in retail. The port keeps it until an
overworld state with one of those effects is measured.

<a id="case-4-on-the-overworld-the-genesis-trees-revival-rings"></a>

### Rings at the Genesis Tree's revival

When the tree is revived, seen from the overworld, rings of light spread from four points across
the continent. `map01` `P2[31]` draws them with default-arm nodes
([effect-vm](../effect-vm.md#the-default-arms-draw)).

**Nodes.** The state `map01_tree_revival_cutscene` holds 25 live ones on list `_DAT_8007C350`, all
mode `0x0001` (shape `0`, the ring laid on the XZ plane, texture mode `0`: the fixed `0x7F84`
patch), `32` columns, equal inner and outer radius, heights `-240` / `-40`. Each is a wall `200`
units tall, black at the top and `0x605440` at the foot, drawn additive (`0x3E` packets, ABR `1`).

**Emitters.** Four emitters each spawn one at a point every `81` vsyncs at a steady step (stager
records `0x3AE` / `0x3CA` / `0x3EE` spawned by `0x350`, and `0x300`'s pair round `(12352, 3008)`
every `102`), and each wall's radius grows by its `+0xC0` / `+0xC2` rate. `0x3AE`'s and `0x3CA`'s
are open arcs (`+0xC8` phase `16` / `10` of `32`). The camera is inside `0x3CA`'s ring round
`(9536, 7744)`, whose wall sweeps the bottom of the frame about seven rows a pass.

**Draw order.** The node links at its mean `SZ` like any mesh part, ahead of the ground cells'
`(max SZ >> 5) + 14` bucket, so retail paints the wall over the near ridge. The port draws them
through `World::active_effect_kind4_draws` on both hosts.
