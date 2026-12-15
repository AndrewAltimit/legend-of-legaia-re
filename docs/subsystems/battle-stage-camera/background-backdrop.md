# Battle background: stage streams and the backdrop shell

Part of [battle stage and camera](../battle-stage-camera.md): stage stream selection, the backdrop shell, its mirror and outdoor tables and the object-1 drop.

## Stage stream selection

A scene bundle is a fixed slot array: `.MAP`, v12 table, event scripts, asset
table, texture pack, then **one `scene_tmd_stream` per sub-area**. The battle
backdrop is whichever stream the type-`0x01` chunk walker `FUN_8001FE70` last
recorded in `_DAT_8007B864` (its sole writer, at `0x8001FEC0`). The choice is
scene data, not a code table, and it is not uniformly the block's first stream:

| Scene | Bundle slot | Extraction entry | Dome shape | Pinned from |
|---|---|---|---|---|
| `map01` (overworld) | 5 | 88 | 4 objects, 340 verts | the four camera-orbit angle saves |
| `town01` (Rim Elm) | 6 | 7 | 2 objects, 341 verts | the three Tetsu tutorial anchors |
| Muscle Dome leg (field `koin1`) | `other6` slot 5 | 1225 | 2 objects, 367 verts | the three retail dome leg captures |

Rim Elm's bundle carries four sub-area backdrops (entries 6..9); the Tetsu
sparring match is fought in the second. Each row is pinned by reading
`_DAT_8007B864` in a battle save state, taking object 0's live vertex pool, and
byte-matching it back to a PROT entry.

When scanning a block for the resident dome, reject hits beyond an entry's
unique length `(next_lba - lba) * 0x800`. An over-reading extraction of entry 6
also contains the Rim Elm dome, at offset `0x16038`, past entry 6's own
`0x14000`. Entries 7 and 8 share a vertex count, so only the bytes separate
them.

The block is the map id word's, `_DAT_80084540`, which is the loaded scene's
define unless a fight start rewrote it: the Muscle Dome's `FUN_801D1510`
stores `0x4C6` (`other6`) while the field under the fight stays `koin1`
([arena backdrop](../minigame-muscle-dome.md#arena-backdrop-extraction-1225)).

Inside a block the stage is `map + (_DAT_8007BD60 & 0x7F)` (`0x80051A08..0x80051A3C`), the variant the region reader `FUN_801D9E1C` stores for the tile a fight starts on. Every retail entry runs that reader first: a walked roll stores the setup before it rolls, and the scripted entry op `0x3E` calls `FUN_801D9E1C(player, 0)` at `0x801E0710`. Rim Elm shows it: the retail Killer Bee and Queen Bee fights in `town01` read `_DAT_8007BD60 = 3` and fight on extraction 9, the village, while the Tetsu spar reads `1` (extraction 7). The port's debug fight starters (`--battle`, the `F12` Tools row, the page's battle button) go through `World::force_encounter_at_player`, which runs the same setup; the slot table above is only the fallback for a fight no region has staged.

Port: `ProtIndex::battle_stage_entry_for_scene`, consumed by the one stage
resolver both hosts run on the battle edge
(`engine-session::battle_stage::resolve_battle_stage`). Tests
`crates/engine-scene-host/tests/battle_stage_entries_real.rs` (disc) and
`crates/parity/tests/battle_stage_live.rs` (save library).

<a id="backdrop-shell---two-copies-of-one-mesh"></a>

## Backdrop shell

The sky hemisphere, distant mountain ring and far ground ring come from the
scene's `scene_tmd_stream` entry (PROT `88` for `map01`) as `POLY_GT3` prims,
116 of them on screen in the angle-a capture. The entry lands contiguously in
battle RAM (base `0x800A8B34` for PROT 88, byte-matched across the four angle
saves; TMD magic `0x80000002` at file `+4`, uncompressed). PROT 88/89/90 share
identical geometry and differ only in texture payload.

The shell is authored as **half** a bowl. Across all 182 entries object 0 puts
at most 8 % of its X or Z extent past `X = 0` / `Z = 0`, and every object
satisfies `vert_top + n_vert * 8 == normal_top` exactly, so the half is the
real shape and not a truncated parse. A second draw of the same mesh closes the
circle.

| Constant | Value |
|---|---|
| Mesh registration | once, `80051a60 jal 0x80026b4c`; slot at descriptor `0x8007680c + 4` = `DAT_80076810` |
| Actors | two `actor_alloc` (`FUN_80020DE0`) calls, `80051a7c` / `80051aa8` |
| Actor pointers | `ctx + 0x106C` (copy A), `ctx + 0x1070` (copy B) |
| Part table | own `0x9C`-byte table per actor at `+0x44` |
| Draw mode `+0x56` | `3` = case 3 of `FUN_8001ADA4` (table `0x8001042C`); `0` = not drawn |
| Depth-cue weight `+0x78` | `0..0x800` indoor, `0..0xC00` outdoor, `0x1000` forced |
| Copy B default | `+0x26 = 0x800`, half turn about world Y |
| Copy B exception | `+0x5A = 2`, X scale `-1` (stage id in `DAT_80078B50`) |
| Mirror table | `DAT_80078B50`, `SCUS_942.54` file `0x69350`, zero-terminated `u16`, 99 slots / 98 stages |
| Outdoor table | `DAT_80078C1C`, 13 ids, flag byte `0x8007BDA8` |
| Stage id | `word[0x80084540] + byte[0x8007BD60] & 0x7F`; id + 3 = PROT extraction index |
| Object-1 drop | `80051ad4..80051bac`, gated on `DAT_8007B64B == 0` |

### Texture classes

About a fifth of a shell by primitive count is `F*` / `G*` flat or gouraud
panels with a baked colour word and no UVs: the sky band, painted wall faces,
flat water. `town01`'s Tetsu arena is 325 textured triangles and 79 untextured;
`map01`'s dome is 336 and 78. Retail draws them together: `FUN_8001ADA4` case 3
walks the whole group chain.

The port builds them from two paths, because `tmd_to_vram_mesh` drops any prim
with no UVs. The native window pairs it with `tmd_to_color_mesh` on the
untextured pipeline; the browser page uses the single
`tmd_to_vram_mesh_field_hybrid` mesh with a per-vertex textured flag. Both
halves take the same second-copy transform (`ColorMesh::append_scaled` mirrors
the textured builder's, winding reversal included). Guard:
`the_backdrop_shells_untextured_half_is_a_double_digit_share` in
`crates/engine-scene-host/tests/battle_stage_entries_real.rs`.

### Shared VRAM across a bundle's stage streams

A bundle's stage streams are not allocated disjoint VRAM. Rim Elm's four
(extraction entries 6..=9) each declare the same two 4bpp pages, `(768, 0)` and
`(832, 0)`, under the same two CLUT rows, `473` and `479`; the field texture
pack puts a page at `(768, 0)` as well. Retail never arbitrates, because only
the stream recorded in `_DAT_8007B864` is resident.

The port's battle resource build uploads every TIM in the bundle
(`BuildOptions::upload_all_tims`), which leaves the last-written sibling
holding the address. `town01`'s semi-transparent cloud band (`(768, 0)` at `v`
191..254, palette `1` of row 473, a greyscale + STP ramp) would then draw
through a sibling's rainbow CLUT-cycling ramp as flat green rectangles.
`engine-scene::scene::upload_battle_stage_tims_into_vram` re-uploads the
selected entry's own TIMs last, from the shared `resolve_battle_stage`.
Sweeps: `rim_elms_four_stage_streams_all_claim_the_same_vram` and
`the_selected_stage_entry_owns_its_vram_after_the_reupload`.

<a id="two-actors-one-registered-mesh"></a>

### Two actors, one registered mesh

`FUN_800513F0` registers the TMD once and allocates two actors from the same
descriptor (addresses in the table above). Both are ordinary battle actors on
the normal draw path, walked pointer-indirect, which is why `DAT_80076810` has
no resolved reader. They are two genuine draw entries: each gets its own part
table, zeroed in `actor_alloc` (`80020f04`) and allocated in the link pass
(`80021184`), and live battle states read two distinct table pointers.

`FUN_80050120` drives the pair in lockstep: the `+0x78` ramp and the `+0x56`
selector are written to both on the same path (`80050848..80050880`). `+0x56`
is read at `8001ae60 lhu v0,0x56(s0)`; the pair draws through `FUN_8001ADA4`,
not `FUN_80048A08`.

Copy A draws at raw coordinates. Copy B gets one of two transforms:

| Selector | Written by | Effect | Determinant |
|---|---|---|---|
| `+0x26 = 0x800` (default) | `80051bc0` / `80051bc4` | half turn about world Y | `+1` |
| `+0x5A = 2` (exception) | `80051cc4`..`80051ce4` | X scale `-1`, reflection in the YZ plane | `-1` |

`+0x26` is the second of the three half-words `FUN_80026988` reads at
`actor + 0x24`; that kernel writes `sin` of it into matrix element `[0][2]` and
`cos` into `[2][2]`, a Y rotation, and `0x800` of the `0x1000` turn is 180
degrees. The exception routes through `FUN_8001ADA4` case 3, which turns
`+0x5A & 2` into `_DAT_1F800348 = -0x1000` (`8001af28`..`8001af34`) and calls
`FUN_8005B4E8` (`ScaleMatrix`, column scaling, so the reflection is in model
space under the rotation). The predicate `+0x5A & 0xE` (`8001afd8`) negates the
per-object rotation argument and swaps the draw-call mode word from
`0x40000000` to `0x48000000`.

That mode-word swap disables culling rather than flipping a winding. The word
is ORed into the node's `+0x74` and handed to the prim dispatcher
`FUN_80043390` as its colour argument (`0x8001B014..0x8001B024`). The
dispatcher reads bit `0x08000000` as "both sides": the NCLIP mask it stores at
`-0x2D8(t2)` is `0xFFFFFFFF` without it and `0x7FFFFFFF` with it
(`0x80043520..0x80043540`), and every prim leaf ANDs the signed area with that
mask before its sign test (`and s2,s2,s3` / `bltz` at `0x80043E78` in the GT3
leaf `FUN_80043DD4`). So copy A, and copy B under the half turn, are back-face
culled; the mirrored copy B draws both sides. The two backdrop nodes of
`nivora_duel_pre_megaton_press` read `+0x74 = 0`, one with `+0x5A = 2`.

The port draws every battle mesh both-sided (`camera_frame::nclip_cull_mode` is
`0` in battle). On that capture the difference is invisible: the shell's
`0x7640` additive group, which no retail packet of the frame carries, covers no
pixel of the port's frame either.

### What the second copy covers

Projecting `map01`'s drawn objects through the camera of each angle capture
(yaw `_DAT_8007B792`, pitch `32`, `TR = (0, 1280, 7680)`, `H = 256`, read from
the save state) and counting the 320 screen columns the mountain ring covers:

| Capture | Camera yaw | One copy | Two copies | Retail pixels |
|---|---|---|---|---|
| a | 19.7° | 100.0 % | 100.0 % | 98.1 % |
| b | 334.7° | **71.9 %** | 100.0 % | **100.0 %** |
| c | 275.6° | 100.0 % | 100.0 % | 100.0 % |
| d | 231.3° | 99.7 % | 100.0 % | 100.0 % |

Capture **b** separates the models: one copy leaves columns `0..89` empty, and
the retail framebuffer has a mountain band in 90 of those 90 columns (mean
thickness 15.3 px).

### The per-stage mirror table (`DAT_80078B50`)

The table is walked at `80051bc8`..`80051c18` against the stage id. A hit takes
the mirror; a miss takes the half turn. Every one of the 98 distinct ids
resolves to a `scene_tmd_stream` entry under the `+3` offset.

The table respects one geometric constraint. A shell whose open side faces `-Z`
is symmetric about `X = 0`, so a YZ reflection reproduces it in place and only
a half turn closes it. Of the 49 `-Z`-open shells in the corpus none is on the
mirror list; of the 133 X-open shells, 98 are. Sweep:
`no_z_open_shell_takes_the_mirror_transform` in
`crates/disc-audit/tests/battle_backdrop_real.rs`.

`0007_town01` (stage id 4) is on the list: the Tetsu arena is completed by a
reflection. A half turn there plants a second village wall across the open sea
side (see
[`re-do-not-re-walk.md`](../../reference/re-do-not-re-walk/containers.md#the-backdrop-shell-is-drawn-once-so-no-completion-exists)).

Beyond that constraint the table is hand-maintained per-stage data and cannot
be inferred from the mesh. 39 backdrop meshes are carried byte for byte by more
than one PROT entry, and the table splits **12** of those groups across the two
transforms:

- `0730_concend` and `0736_conc3` are identical files (`concend` carries
  `conc3`'s three stage meshes in reverse slot order). The table names
  `conc3`'s variants and none of `concend`'s, so the same mesh is half-turned
  in one scene and mirrored in the other, and the colonnade and stairs sit
  differently around the ring. `conc` and `conc2` take the mirror alongside
  `conc3`; `urudre2` takes the half turn alongside `concend`.
- `0321_balden2` is mirrored and `0322_balden2` is half-turned on identical
  bytes, inside a single scene, which rules out a per-scene rule as well as a
  per-mesh one. That shell's cut section is symmetric in `z`, so the two draws
  are indistinguishable.

Sweep: `the_second_copy_transform_is_not_a_function_of_the_mesh`.

### The outdoor table (`DAT_80078C1C`)

`80051c1c`..`80051c6c` scans a second zero-terminated `u16` table against the
same stage id and sets the byte flag `0x8007BDA8` (`gp + 0xA90`,
`gp = 0x8007B318`). Its 13 ids are the outdoor stages: the three variants of
each kingdom overworld (`map01` / `map02` / `map03`) plus `retona`, `deene`,
`kor5` and `rikuroa`. The 7 four-object shells are all inside the overworld
nine.

It is a depth-cue selector, not geometry. `FUN_80050120` reads the flag twice:

- `800505b8`..`800505c8` picks the `+0x78` ramp ceiling: `0x800` clear, `0xC00`
  set.
- `800507fc`..`80050834` picks how the far colour `0x8007BB48` derives from
  `ctx+0x890`: `>> 1` clear, `(c - 0x010101) * 2` set.

So it brightens the far-fog ramp on wide-open stages. Across 15 battle save
states the flag is `1` in exactly the captures whose stage id is in the table.

<a id="object-1-is-dropped"></a>

### Object 1 drop

After allocating the pair, `80051ad4`..`80051bac` decrements each actor's
object count at `**(actor + 0x44)` and left-shifts the pointer array by one
from index 1 (`A[i] = B[i+1]`, `B[i] = B[i+1]`, `i >= 1`). The surviving draw
list is objects `0, 2, 3, ...`; object 1 stays resident, unreferenced. The 175
two-object stages draw object 0 alone, and the 7 four-object overworld shells
draw 0, 2 and 3. For `map01`: obj0 = sky (`Y` to `-10522`), obj2 = mountains
(`Y` to `-2257`), obj3 = flat far ground (`Y = 0`, inner radius `2889`), obj1 =
a near-detail prop that never appears.

The block is gated on `DAT_8007B64B == 0` (`80051abc` / `80051acc`). That byte
is bit 5 of byte `+8` of the field scene's encounter-region record
(`801DA09C`..`801DA0AC` in the field battle-intro overlay), the same byte whose
low 5 bits pick the stage variant. Set, it keeps object 1.

**Slot 1 of the draw list turns.** `FUN_8001ADA4`'s backdrop arm (draw
kind 3, `0x8001AF04`) post-rotates the composed matrix about Y ahead of each
object's prim walk, through `FUN_8004629C`, by a per-**slot** angle from the
table at `0x800891C8` (`lh a0,0x2(s1)` at `0x8001AFEC` / `0x8001B004`, `s1`
stepping `8` a slot; a reflected copy negates the angle first, `0x8001AFF4`).
The table has two references on the whole disc: that read, and one store in
the battle frame driver. On every pass, while the keep byte `0x8007B64B` is
up, `FUN_80046A20` adds half the frame step to slot 1's angle
(`0x800891D2 += *0x1F800393 >> 1`, `0x80046D34..0x80046D5C`). Nothing resets
it.

So the object a region keeps is the object that turns. On `nilboa`'s stage
(`638`, extraction 641) object 1 is twelve additive quads (group flags
`0x22`, the flat-textured leaf `FUN_80044DC8`; tpage `0x2D`, CLUT `0x77C1`) -
an arc of horizon mist, radius about `2330..2580`, height `614` - and it
drifts round the arena at one 4096th of a turn a frame. Where the band
stands in a capture is the angle its RAM holds: `nivora_duel_pre_megaton_press`
reads `1494`, `nivora_duel_pre_plasma_strike` `6867` (the draw masks it to
`0xFFF`). Drawn at the authored angle the arc sits on the far side of the
ring, a third the height and half missing; turned by the captured angle it
lands on retail's packets. A stage that drops object 1 never winds the angle
but still draws whatever sits in slot 1 - object 2 of a four-object dome -
at the angle the last keeping fight left.

A capture's RAM holds the angle after its newest pass, while the display scans out the
frame built two passes earlier, so a still is drawn at the RAM's angle less those two
passes' winding, each pass at half **its own** step (`RetailBattle::displayed_backdrop_slot_1_yaw`,
off `display_pass_steps`). A cast's passes often run longer than the history's rung:
`battle_korb2_aluru_cannon_mid_cast` holds `393` after two step-`4` passes where the rung
reads `3`; wound back by the rung its mist band stood at `391` and the still read `.9629`,
at `389` it reads `.9995`.

The ribbon needs no special place in the ordering table. Its quads are
linked at their own mean depth like every other backdrop packet, and a
depth-tested mesh draws the same band once the arc stands where retail's
does - except across a large shell quad, whose own mean decides the whole
quad. `battle_korb2_warhalf_strike`'s older table links a band quad at bucket
`776` and the wall quad `0x7640` at `775`, so the wall paints over the band
where its pixels stand behind it. In PSX mode both hosts draw the shell and
the spun slot at each prim's corner mean (`DRAW_WORD_MEAN_DEPTH`,
`prim_mean_depth`; the page's `meanDepth` placement,
[renderer-port](../renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).

**Which side of the ribbon draws.** The backdrop arm hands the prim
dispatcher `FUN_80043390` the node's colour word ORed with `0x40000000` for
copy A and with `0x48000000` for a copy whose `+0x5A` reflection bits are up
(`lui a1,0x4000` at `0x8001B014`, `lui a1,0x4800` at `0x8001AFFC`). Bit
`0x08000000` lowers the winding mask `0x1F80003C` to `0x7FFFFFFF`
(`0x80043520..0x80043540`), which the flat-textured quad leaf's two-half
`NCLIP` test (`FUN_80044DC8`, `0x80044E68..0x80044EAC`) can then no longer
fail. So the mirrored copy draws both sides and every other copy only its
front faces. The ribbon faces the arena's centre and the battle camera stands
outside its ring, so copy A's near quads - those between the camera and the
combatants - face away and drop out
(`legaia_engine_scene_host::scene_host::backdrop_copy_nclip`, both hosts'
per-draw NCLIP word on the spun draws).

The word is per copy, not per slot, so the fixed objects follow the same
rule. `nilboa`'s object 0 carries additive ice crystals (tpage `0x2C`, ABR
`1`) on both sides of the arena's seam behind the monster row. The mirrored
copy's crystal draws its front and back faces, two additive layers, and copy
A's only the faces turned to the camera, so retail's two crystals differ in
brightness (`koru_strip_forced`: the copy-A crystal reads a mean of about
`58 / 66 / 100` against the mirrored one's `110 / 123 / 153`). Both hosts
bake the fixed shell as one mesh that carries a both-sided copy B twice,
once per winding, and draw it under copy A's word
(`scene_host::backdrop_shell_mesh` / `backdrop_shell_nclip`): of each
reversed pair exactly one triangle survives the cull. Drawn without a cull,
the copy-A crystal comes out as bright as the mirrored one (`image` `.976` with the cull against
`.945` without). The untextured `F*` / `G*` prims take the same rule on both hosts: the
browser page's hybrid mesh carries them inside the one cull, and the native
window builds its colour-pipeline half the same way
(`backdrop_shell_color_mesh`) and draws it under the same word
(`Renderer::set_color_draw_nclip`), the spun slot's untextured half
included.

The spin is `World::tick_battle_backdrop_spin` (once a battle frame) and
`legaia_engine_scene_host::scene_host::backdrop_slot_1_basis`; both play hosts draw
slot 1 as one unbaked copy, twice a frame, under that basis
(`SceneHost::battle_stage_layers`).

### Port

`legaia_scene_formats::battle_backdrop` is the shared kernel: `MirrorXTable::from_scus`
parses the table, `drawn_objects_tmd` applies the object-1 drop, and
`SecondCopy::scale` / `flips_winding` give the second copy's transform (exact
integer diagonals). `Mesh::append_scaled` / `VramMesh::append_scaled` in
`legaia_tmd::mesh` append the transformed copy and reverse triangle winding
when the determinant is negative. The asset-viewer PROT browser and the browser
entry viewer both place backdrops this way and label them from the resolved
transform.

The play hosts add a black clear (`engine-ui::battle_stage_clear`): the draw
environments' background colour is `(0, 0, 0)` in every battle capture, so a
shell with no sky panel (a cave, a castle hall) shows black above it. Every
actor turns by its live facing `+0x46` (`f / 4096 * TAU` about Y) over a mesh
that rests facing `+Z`: a seated monster's `0x800` is the half turn that faces
the party, and the same rule turns an approaching attacker toward its target
and a fleeing party away from the fight. Actors and stage draw at the retail
[4× world scale](camera-shake-smooth.md#the-4-world-scale).

<a id="battle-camera-exact"></a>
