# Do not re-walk: World map / kingdom bundles

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Kingdom bundles and the slot-4 animation bank.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [Slot 4 is a GTE vertex pool walked by an unpinned "cluster-A command stream"](#slot-4-is-a-gte-vertex-pool-walked-by-an-unpinned-cluster-a-command-stream)
- [The world-map slot-4 landmark meshes are the consumer of the lit prim handlers](#the-world-map-slot-4-landmark-meshes-are-the-consumer-of-the-lit-prim-handlers)
- [Op `4C 12` is the scene-entry screen fade](#op-4c-12-is-the-scene-entry-screen-fade)
- [The field runs no hardware light source](#the-field-runs-no-hardware-light-source)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The monotone 2048-entry ramp at SCUS file `0x5FCC0` is the world-map fog LUT | falsified (it is the arctan table) | Plausible: a content scan for "starts at zero, climbs to `0x1FF`, 2048 halfwords" matched it, and the overlay leaves do index a 2-byte table by `Z >> 5`. But that table is the curvature buffer behind `gp-0x2BC`, allocated at run time by `FUN_800271A8`, and the leaves add it to `SY`. From file `0x5FCC8` the SCUS ramp is `round(atan(k / 2048) * 2048 / pi)` to within 1 for all 2049 entries: the arctan LUT `FUN_80019B28` (atan2) reads at `0x8006F4C8`. A "fog" mix keyed on it stays under 4%, so it reads as inert ([world-overview-viewer.md](../../subsystems/world-overview-viewer.md#distance-haze)). |
| `FUN_801E3E00` is a world-map atmospheric fog-RGB actor tick whose `+0x74` is the per-kingdom haze | falsified (it is the attached light's keyframe script) | Plausible: the word sat in an overworld actor's tick slot in one capture and `+0x74` holds a colour. Its only reference is a `jal` at `0x801E450C` inside `FUN_801E4470`, the tick of the op-`0x34` sub-1 attached light; `+0x74` / `+0x88` are the light pool's two colours, and 0 of 98 states hold the word in RAM. The port's `field_actor_billboard::attached_sprite_script_tick` is that tick. |
| The overworld ground's far colour comes from `0x1F800398` or a script | falsified (a literal `0x100` per channel) | Plausible: the emitter reads its colour from that scratch word and sets no far colour itself. `0x1F800398` is `RGBC`, rewritten per frame from `0x8007B7B0`; the far colour is `SetFarColor(0x100, 0x100, 0x100)` at `0x801F729C`. The fitted value near `0xEF` was low because a bucket is keyed on the cell's farthest corner while `IR0` reads corner `(x1, z0)` (inference). |
| The overworld walk camera is its own pose, sliding between two zoom anchors | falsified (it is the field zone camera) | Plausible: two resident overworld states held two different pitch / depth pairs, and the top-view controller has a zoom input. The overworld is a mode-`0x03` field-run scene; on all three resident overworld states the live camera words equal the zone composer `FUN_801DAB90`'s staging descriptor at `0x801F3580`, and the two "anchors" are two region records' compositions ([`world-map.md`](../../subsystems/world-map.md#walk-view-camera-retail-model-ram-pinned)). |
| A kingdom scene reaches `ClutWalkAnim::Ocean` | falsified (it is the arm for a bundle whose slot-5 CLUT-walk table fails to parse) | Plausible: the arm is named for the ocean and lives on the kingdom path. All three retail kingdoms ship a slot-5 table and install the CLUT walker; only a modified or damaged disc reaches the fallback. |
| Slot-4 → cluster-A converter site | falsified | There is no converter. The cluster-A pool (`DAT_8007C018`) is filled only by `FUN_80026B4C`, reached only from `FUN_8001f05c` case `0x02` (TMD pack) and case `0x09` (bare TMD). Slot 4's type byte is `0x05`, whose case only allocates the MOVE buffer `_DAT_8007B888`. The kingdom's `DAT_8007C018` entries are the scene's own type-`0x02` TMD pack(s), installed by the `FUN_80020224` descriptor walk. |
| World-map outline / coastline reading | falsified | Visual inspection and the slot-4 record semantics refute the "outlines / coastline wireframe" reading, and the "small object-local 3D meshes" one: slot 4 is the scene's animation bank (below). Treat any "kingdom border lines" claim with suspicion. |
| Walk-view decoration layer = walk-bit (`0x1000`) cells plus a `FLAG_MESH_DRAWN` test | falsified (the gate is `0x2000` alone) | Plausible: every tree / prop cell carries both bits, and the one family a walk-bit sweep wrongly admits (record 408, a wall down every river) lacks flag `0x2`, so a flag test appears to fix it. The resident kernel (`FUN_801F69D8`, PROT 0901, `andi 0x2000` at `0x801F6ECC`) tests only the draw bit, never `+0x12 & 0x2`; the big enterable mountains sit on cells with `0x2000` and no `0x1000` (the mesh is the ground there), so a walk-bit sweep draws every tree and drops every mountain ([world-map.md](../../subsystems/world-map.md#placing-the-continent-terrain-engine-port)). |
| `FUN_80024E08` performs the `0xF0` model-id split | falsified (the split is in its callers) | Plausible: the resolver is the routine that turns a model id into a pool pointer, so the id space's one discontinuity looks like its business. It does no splitting. Two callers do - `0x800393B8`, and `0x8003A2DC` inside the placement installer `FUN_8003A1E4` - each picking `DAT_8007B824` or the scene base `DAT_8007B6F8` before the call. |
| `FUN_80026B4C` is the TMD pointer table's only writer | falsified (PROT 0976 writes it directly) | Plausible: every install path goes through the registrar, so "only writer" and "only installer" agree wherever an install happens. `0x801CF1E0` in PROT 0976 stores a zero into a slot without it, so a liveness rule that enumerates the registrar's calls misses a cleared slot. |

### Slot 4 is a GTE vertex pool walked by an unpinned "cluster-A command stream"

*Falsified by disassembly, with a live state agreeing.*

The reading: each 8-byte slot-4 record is a vertex `(i16 x, y, z, attr)` in
an object-local pool, indexed by a command stream nobody could find, drawn
in place by the world-map render library; `attr` render-unused.

Why it looked right: `FUN_80044C14`, a real per-kind primitive handler, does
load two words into the GTE vertex registers exactly that way, and a capture
showed the slot-4 window read in place with GTE-shaped return addresses.

What is true: there is no stream. `_DAT_8007B888` (the type-`0x05` buffer)
has six references image-wide, none in a render path; the entry's field
boundaries fall on nibbles (three 12-bit translations, three 8-bit angles);
`attr` is the Y / Z rotation, read every frame; and the capture's return
addresses sit inside the animated-mesh renderer `FUN_8001B964`, not a prim
handler. See
[`re-settled-threads.md`](../re-settled-threads/world-map.md#kingdom-slot-4---per-record-semantic).

### The world-map slot-4 landmark meshes are the consumer of the lit prim handlers

*Falsified twice over.*

The renderer's kinds 8..11 are the only handlers with an `NCC*` light op, and
the presumed consumer was the kingdom bundles' slot-4 "landmark meshes". Slot
4 is the scene's animation bank, not a mesh library; and exec breakpoints on
all four handlers over two kingdom overworlds, a field scene and a battle
return zero while the overworld's real handlers (PROT 0901's eight
replacements) fire in the same run. A kingdom overworld never enters the SCUS
prim-dispatch family at all. See
[`re-settled-threads.md`](../re-settled-threads/battle.md).

### Op `4C 12` is the scene-entry screen fade

*Falsified by a reference scan.*

Every scene's arrival arm drops the op's word to `0` and ramps it back, which
reads like a fade from black over the whole field frame. Its one reader disc-wide is the fog particle update
`FUN_8003F3FC`; `retona_field_card_boot` holds the word at `27` over a
full-brightness frame. See
[`cutscene/tint-sepia.md`](../../subsystems/cutscene/tint-sepia.md#the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0).

### The field runs no hardware light source

*Falsified by a frame.*

The reading rests on a `town01` sweep that samples only the kind-11 body and
a GTE-opcode census that finds the light handlers but not who reaches them. The dispatcher selects by `flags >> 1`, so every TMD group with
flags `0x10..=0x17` goes through `NCCS` / `NCCT`; `cave01`'s walls are all such
groups, and its retail frame is the light's. A white back colour (`town01`'s
op `4C 8A`) makes the town's lit rows look baked. See
[`renderer.md`](../../subsystems/renderer/lighting.md#the-light-source-rows).
