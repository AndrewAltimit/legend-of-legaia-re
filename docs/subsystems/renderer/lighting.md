# Renderer: lighting

Part of [the renderer](../renderer.md): what issues a colour op, the light-source rows, the baked colour word and depth cue, and the same shading in a `.glb`.

<a id="retail-has-no-general-light-source"></a>

## Light sources in retail

Nearly every primitive is shaded by a colour word baked into its TMD, run through the
GTE depth cue and multiplied into the texel by the GPU (`out = texel * colour / 128`).
The one exception is the [light-source rows](#the-light-source-rows) (TMD group flags
`0x10..=0x17`), which have no colour word and take their colour from the GTE light
against their normals. The port does both by default on both hosts. The full pixel chain
(palette, colour word, depth cue, blend, dither) is [`shading.md`](../shading.md); this
section has the renderer-side evidence.

A new draw path can easily get this wrong. An unbound colour attribute defaults to
white, and white is `texel * 255/128`, so a missing colour stream reads as "too bright",
not as "unlit". A synthetic Lambert exists only in two viewer aids, the asset-viewer's
bare-geometry `MESH_SHADER_SRC` and the site bestiary's opt-in "lit preview" toggle, and
neither is a claim about retail. The bestiary itself defaults to the retail path: each
face's baked colour word (`monster_mesh_colors`) multiplies its texel. It falls back to
the lit look only when the wasm bundle has no colour stream, because the default white
would be too bright.

<a id="what-issues-a-colour-op"></a>

## Colour operations

- **The two table-driven renderers issue one.** `FUN_8002735C` and its light-source
  sibling `FUN_80029888` between them issue exactly one GTE colour op: `DPCS`
  (`cop2 0x780010`; command `0x10`, `sf = 1`), the depth cue. Neither issues `NCDS` /
  `NCDT` / `NCS` / `NCT` / `NCCS` / `NCCT` / `CDP` / `CC`.
- **The light matrices are populated anyway.** `FUN_8005B648` (`SetLightMatrix`) fills
  `L` (cr8-12) and `FUN_8005B678` (`SetColorMatrix`) fills `LC` (cr16-20).
- **Four handlers consume them.** A disc-wide `cop2` census
  (`scripts/ghidra-analysis/find-gte-light-consumers.py`, over `SCUS_942.54`
  plus every statically based overlay image) finds five light-matrix consumer
  sites, all in SCUS, all inside dispatch kinds 8..11 (`FUN_8004409C` /
  `FUN_8004423C` / `FUN_80044434` / `FUN_800445B0`): `NCCS` at `0x800441C8`,
  `0x800443C8` and `0x80044750`, `NCCT` at `0x80044540` and `0x80044724`. No
  overlay contains one, and `NCS` / `NCT` / `NCDS` / `NCDT` occur nowhere.
- **Nothing else uses `L`.** `MVMVA` can select the light matrix through its `mx` field,
  and disc-wide none does: 29 select the rotation matrix, one the colour matrix. The
  sweep covers 238 GTE command words over roughly two megabytes of code.

The census searches for opcodes because the GTE's own normal-colour commands read the
light matrix implicitly, so an xref query does not find the readers. A GTE command word
is four unrelocated bytes, so it also occurs in data (`"ATK "` in a menu string, words
of PROT 0899's and 0895's data segments). The sweep keeps a hit only when it is among
several **distinct** `lwc2` / `mtc2` / `mfc2` / `swc2` neighbours. Real commands have
five to eight, data hits zero or one. This rejects 37 GTE-shaped words.

Two limits of the instruments matter when re-measuring. The static recomp's `gte_ring`
records only `RTPS` / `RTPT` (`0x01` / `0x30`) and `INTPL` (`0x11`), so "zero NCC in a
GTE-ring dump" proves nothing. A scene with a white back colour (`town01`, op `4C 8A`)
draws its few lit rows at or above neutral, where a frame cannot tell them from baked
ones; `cave01`'s dark walls show the difference.

## The light-source rows

The field object and decoration passes emit through `FUN_80043390`, and flags
`0x10..=0x17` are its kinds `8..=11`, the `NCCS` / `NCCT` handlers. Those are
descriptor-table rows 0 / 1: textured rows with a normal index per prim or per
corner and no colour word ([`tmd.md`](../../formats/tmd.md)). Most scene packs
hold few or none; `cave01`'s rock columns consist only of them.

A lit-row corner's colour is the GTE's `NCCS` / `NCCT` (`sf = 1`, `lm = 1`):

```text
IR   = clamp0(L * n >> 12)                  L: light matrix, n: TMD normal
IR'  = clamp0((BK << 12) + LC * IR >> 12)   BK: back colour, LC: colour matrix
out  = RGBC * IR' >> 12                     saturated to 0..255 per channel
```

Every input is disc data or a retail global:

| Input | Source |
|---|---|
| `RGBC` | The dispatcher's colour argument times the object's `+0x18` colour word, `>> 7` per channel (`0x80043404..0x8004347C`, staged only for an object with normals). Both field sweeps pass `0x808080` (`_DAT_8007BB48` for the decoration pass, the actor's `+0x74` for a placed object), and `cave01`'s lit objects carry `0x808080`. |
| `BK` | `_DAT_8007B788`'s three low bytes, each `<< 4` (`0x80043418..0x8004346C`). |
| `LC` | The static block `0x800704EC` (`FUN_8001DCF8` uploads it with `SetColorMatrix`): every row `(4096, 0, 0)`, so all three channels follow the first light alone. |
| `L` | The world light matrix `FUN_800172C0` builds each frame into `0x1F8003A8` from the angle trio `_DAT_8007B780..84` with `0x800` added to the first (`FUN_80026988`, `Rx * Ry * Rz`), folded with the draw's rotation before `SetLightMatrix`. |

The fold differs per pass: the placed-object draw `FUN_8001ADA4` takes
`L * Rot(angles)` (`0x8001B2F4..0x8001B368`), and the decoration pass
`FUN_801F7088` turns the matrix through `Rz`, `Ry`, `Rx`
(`0x801F781C..0x801F7870`). A corner's intensity is therefore the light
against its **world** normal.

Every scene load resets the trio to `(0x994, 0x9CC, -0x62C)` and the back
colour to `0x202020` (`FUN_8003AEB0` at `0x8003B4B4..0x8003B4D8`). Field-VM op
`4C 8A` sets all four: `town01`'s `P1[0]` sets a white back colour, `koin3`'s
cutscene records set black and `0x582020`. Under the load default a face
turned from the light keeps `0x80 * 0x200 >> 12 = 0x10` - an eighth of its
texel - and a face square to it takes `0x90`.

Evidence:

- The `cave01_attached_light` state holds exactly the scene-load trio, back
  colour and matrix (`render-kernels::field_light`'s test pins the matrix element
  for element). Shaded this way, the port's frame of that state matches
  retail's to within the image channel's noise.
- Exec breakpoints (`autorun_w4d_light_kind_hits.lua`,
  `LEGAIA_WARP_BTN=NONE`) on that state count 882 kind-8 and 200 kind-9
  entries in 60 vsyncs, every one returning to `0x801F78D4` - the decoration
  pass's `jal 0x80043390` - with the depth-cue control group live beside
  them.

### Port

Both hosts run one kernel,
[`field_lit_mesh`](../../../crates/engine-field/src/field_lit_mesh.rs)
(`engine-field`), over the light state in
[`render-kernels::field_light`](../../../crates/render-kernels/src/field_light.rs). The
mesh builder keeps each lit vertex's normal and object colour
(`legaia_tmd::mesh::LitVertex`). Because the intensity depends on the draw's
rotation, a lit mesh gets one shaded copy per `(mesh, rotation)`:
`play-window` keys its copies by the draw matrix, the play page by the record
angles (`field_mesh_lit`), and the site's field-scene viewer the same way
(`field_scene_mesh_posed_lit`). A live op `4C 8A` re-shades them.

A posed placed prop (a door, a windmill - most of `town01`'s and `bylon`'s
lit rows sit on them) shades its frame-0 rest pose with each normal turned by
its bone (`tmd_to_vram_mesh_posed_rot_lit`) before the draw's rotation folds
in. `play-window` re-shades a prop off its rest pose every frame; the two
browser pages re-pose positions only and keep the frame-0 colours. The
kingdom overworld packs have no light-source rows, so the world-overview page has
nothing to shade. The scenes of the opening prologue shade like any other; their dim
ambient is the scene-load back colour.

### Light-source rows in battle

One battle model has light-source rows: Gala's weapon `0x19`, two objects of flags
`0x11`. No other equipment record of the four player files has one, and no monster mesh
does.

The body draw `FUN_80048A08` sends those objects to `FUN_8004409C` and loads no light
matrix. The GTE still has the last matrix loaded during the switch into the battle:

| Step | Routine | Light matrix |
|---|---|---|
| The mode switch | `FUN_8001DCF8` | stores the trio `(0x994, 0x8B4, -0x62C)` and back colour `0x202020`, and loads the trio's matrix (`0x8001E0F4`) |
| While the fight loads | `FUN_800172C0` | rebuilds it with the half turn on X, as in the field (`0x800172F8`) |
| Every battle frame | `FUN_80026F50` | loads none |

Every fight therefore shades under one fixed matrix, and no bone or facing is folded in.
The light is applied to the object's own normal, and a face keeps its shade through
every pose. `RGBC` is the body's colour word `+0x74` (a rotted limb's quartered word)
times the object's colour. The leaf issues no `DPCS`, so the body's distance fade
`+0x78` does not reach these faces.

Evidence: `autorun_battle_light_matrix.lua` logs each load and each lit leaf
entry in order, over a switch from `karisto_sol_pre_encounter` and over
`battle_jou_party_gala_back_punch_x3_open`, whose leaves all read the same
registers. Control registers `8..12` hold the same five words in all `429`
battle save states of the PCSX-Redux library. Shaded this way the weapon's
frames in that film match retail's to the pixel.

Port: `engine-world-views::battle_draws::shade_battle_lit_rows`, on both hosts,
for the live body and its after-images.

#### The lit effect model

Entry 2 of the effect-model library (`etmd.dat`, flags `0x12`) is also a
light-source model. `FUN_8001ADA4` loads a matrix folded with the part's
rotation for it (`0x8001B36C`), which would then stay for Gala's weapon. The
port draws the model at its neutral colour and leaves the battle's matrix
alone. No shipped action draws it, so no frame of the game shows the
difference:

| Way to spawn a part | What the disc holds |
|---|---|
| Prototype table `0x801F6324` | codes `0x25..=0x28` are the only ones whose record names model `2` |
| Clip effect scripts | none of those codes, over every monster's, party member's and summoned creature's clips (`actor-formats/tests/effect_script_codes_real.rs`) |
| Cue groups `0x801F6470` | none of those codes |
| Cast and summon modules' own spawn records | none on model `2` |
| Move-power records | record 3 names `0x27` and `0x28` |

Record 3 belongs to action `0x06`. The map `0x801F4E63` is `0x80` bytes long, so the
byte `3` that ids `0xCC` and `0xEC` would read is in the table behind it, past the end
of the spell table as well. No monster's spell list has an id under `0x25`, the AI's own
picks (`FUN_801E9FD4`) store other literals, and a party member casts ids from `0x81`
up. Action `0x06` therefore occurs only when it is written into memory by hand. Grade
`disassembly` + disc bytes.

## The baked colour word and the depth cue

Every other primitive carries a colour word `[R][G][B][GP0 code]`. The code
byte is one of `0x20` (`F3`), `0x24` (`FT3`), `0x28` (`F4`), `0x2C` (`FT4`),
`0x30` (`G3`), `0x34` (`GT3`), `0x38` (`G4`), `0x3C` (`GT4`), each optionally
`| 2` for the semi-transparent variant. A flat prim stores one word; a
gouraud prim one per corner, and only the leading word carries the command
byte. The renderer loads the word into the GTE's `RGBC`, runs `DPCS`, and
hands the result to the GPU as the packet colour. What the GPU does with it
is [`shading.md` step 4](../shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter).

Across the field scenes' environment packs about 79% of colour components are below
`0x80`, 12% at it and 10% above, so retail's field has more contrast than a render
without the colour stream.

`DPCS` blends the colour toward the far colour (`RFC` / `GFC` / `BFC`,
cr21-23) by `IR0`. Both are staged per drawn object: `FUN_80029888` writes
the far colour from its `param_2` (each byte `<< 4`) and `IR0` from
`param_3`, and `FUN_80043390` does the same and also stages the back colour
(`RBK` / `GBK` / `BBK`, cr13-15), which only the `NC*` ops consume. An
unfogged field scene passes `IR0 = 0`, making the cue the identity: a retail
`town0c` capture's GTE register file shows `RGB.Raw8 = 30 30 30 34` (a `GT3`
prim) and an `RGB_FIFO` of `0x30, 0x60, 0x30` - the prim's three baked corner
colours, out of the op unchanged.

### Port

`legaia_tmd::legaia_prims::Prim::colors` is populated for every
prim (the lit rows get `MODULATION_NEUTRAL` and are shaded by the kernel
above). It flows through `legaia_tmd::mesh::VramMesh::colors` to a per-vertex
attribute on the VRAM-mesh pipeline and into `psx_modulate` /
`psx_depth_cue` in the shader prelude, mirrored on the CPU by
`legaia_engine_render::psx_light` and pinned by its tests. The far colour and
`IR0` are set with `Renderer::set_depth_cue` (default `IR0 = 0`); the opening
prologue's per-node pull is a view-depth `IR0` ramp
(`Renderer::set_depth_cue_ramp`, see
[the grade section](vram-passes.md#full-scene-colour-grade)).

<a id="the-same-shading-in-an-exported-glb"></a>

## Vertex colours in `.glb` files

An exported model has to keep the packet colour too. The three exporters
(`legaia_actor_formats::monster_gltf` / `scene_gltf` / `character_gltf`) store it as a
**`COLOR_0` vertex attribute** under the one convention in
`legaia_actor_formats::gltf_color`:

| prim | attribute | over |
|---|---|---|
| textured | `srgb_to_linear(colour / 128)` | `baseColorTexture` (the atlas) |
| untextured | `srgb_to_linear(colour / 255)` | a white base (the fill) |

- **The divisor differs between the halves.** Using one divisor for both halves a
  textured model or doubles an untextured one.
- **The ratio goes through the sRGB EOTF.** Retail (and the site's WebGL canvas)
  multiplies in display space; a glTF viewer multiplies in linear light after
  sRGB-decoding the texture. The raw ratio would render `texel * (colour/128)^(1/2.2)`,
  washing dark packet words toward gray (dark clothing at about x0.79 instead of x0.59).
  The linearized factor cancels the viewer's round trip: exactly for untextured fills,
  to within a few 8-bit steps for textured prims.
- **The accessors are float.** A faithful factor exceeds 1.0
  (`0xFF / 128 = 1.99` display, about 4.9 linear), which normalized integer
  `COLOR_0` cannot express. The PSX clamps the *product* at 255, and an LDR
  renderer clamps its output at the same point. An unclamped float is therefore
  at least as close to the canvas as one clamped in advance.
- **Materials declare `KHR_materials_unlit`** in `extensionsUsed`, never
  `extensionsRequired`, so a viewer's lights do not re-introduce a synthetic
  Lambert and non-supporting viewers fall back to the material's PBR fields.

`crates/web-viewer/tests/glb_packet_colour_real.rs` re-reads a summon `.glb`
and compares its `COLOR_0` accessors against the stream the canvas uploads.

<a id="no-handler-in-the-lit-set-executes-on-a-kingdom-overworld"></a>

## Lit handlers and the overworld

The lit kinds 8..11 run for field light-source rows and for the one
[battle weapon](#light-source-rows-in-battle) that has them. Other battle, summon and
`map01` samples never catch them. The `map01`-class world map dispatches through its own
jump table (`0x801F8968` to the 0901 overlay's emit leaves), so it never reaches the
SCUS handlers. The kingdom slot-4 "landmark meshes" are not a source either: slot 4 is
an ANM animation bank with no geometry
([`world-map-overlay.md`](../../formats/world-map-overlay.md)).

Exec breakpoints confirm this, since they cannot miss an execution.
`scripts/pcsx-redux/autorun_w4d_light_kind_hits.lua` arms one on each of `0x8004409C` /
`0x8004423C` / `0x80044434` / `0x800445B0` and walks the pad:

| Run | What it covers | Lit hits (8/9/10/11) |
|---|---|---|
| `sol_to_karisto_worldmap` | warp in, then walk `map03` for 1111 field frames | 0 / 0 / 0 / 0 |
| `octam_to_sebucus_worldmap` | `map02` for 347 frames, then the `ropeway` field scene | 0 / 0 / 0 / 0 |
| `karisto_sol_pre_encounter` | rolls straight into a random encounter; about 1160 battle frames | 0 / 0 / 0 / 0 |

A zero count means something only if other breakpoints fire in the same run, and **those
control breakpoints have to change with the scene**. In the town window the SCUS bank-0
handlers for kinds 12..19 plus kind 16 bank 1 fire (eight of nine inside the first
frame). On the overworld that same list reads zero over 1111 frames, because the terrain
renders through PROT 0901's replacements. Re-armed on those (`0x801F7644` / `7838` /
`7AA4` / `7CCC` / `7F78` / `8198` / `8454` / `8690`), all eight fire on `map03` at vsync
276 of the run that reads zero on the lit set.
