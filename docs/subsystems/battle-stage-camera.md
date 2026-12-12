# Battle stage and camera

A battle has no arena file of its own. It is fought on a **stage** built from
three things: a procedural flat ground grid, a half-bowl backdrop shell drawn
twice (the scene's own `scene_tmd_stream` mesh), and the combatants. Over that
stage runs a **phase-scripted camera**: one dispatcher, `FUN_801D5854`, picks
one of ten framings per frame, and a tween builder eases the live pose toward
it. This page covers the stage geometry and its colour, the camera from the
battle-entry sweep to the post-strike shots, and the field-to-battle intro
transition that precedes both.

Terms used below: **GTE** is the PlayStation's geometry coprocessor, **CLUT** a
colour look-up table (palette) in VRAM, **PROT** the disc's main archive
(`PROT.DAT`), an **overlay** a code image loaded into RAM at `0x801C0000+`,
`ctx` the battle context struct ([`battle.md`](battle.md)), and **TR** the
camera's eye-space translation trio. Angles are 12-bit: `4096` is a full turn.

## At a glance

| What | Retail | Port |
|---|---|---|
| Ground grid emitter | `func_0x801d02c0` (battle overlay), the sole draw call of the mode-`0x15` render `FUN_80026F50` | `legaia_scene_formats::battle_backdrop`, `battle_ground_grid` |
| Stage colour / depth-cue pass | `FUN_80050120` (ambient `0x8007B7B0`, far colour `0x8007BB48`) | `battle_ground_grid::ambient_base_step` / `backdrop_cue_step`, `World::tick_battle_ambient` |
| Stage stream selection | chunk walker `FUN_8001FE70` -> `_DAT_8007B864` | `ProtIndex::battle_stage_entry_for_scene` |
| Shell registration + second copy | `FUN_800513F0`; tables `DAT_80078B50` (mirror) and `DAT_80078C1C` (outdoor) | `battle_backdrop::MirrorXTable`, `SecondCopy`, `drawn_objects_tmd` |
| View matrix | `FUN_80026CE4` -> `FUN_80026F50`, Euler kernel `FUN_80026988` | `battle_cam_script::battle_vp`, `psx_camera` |
| Framing dispatcher | `FUN_801D5854`, jump table `0x801CEA00` (PROT 0898 file `0x1E8`) | `battle_cam_script` (phases, poses, glides) |
| Tween builder / walker | `FUN_801D829C` / `FUN_8002149C` | `battle_camera`, `Glide::chase` |
| Per-art attack camera | `FUN_801D71B8` | `battle_attack_camera` |
| Entry sweep | SCUS frame driver `FUN_80046A20`, counter `gp+0x330` | `BattleCamera::start_entry_sweep` |
| Frame step | `FUN_80016B6C` -> `DAT_1F800393` | `BattleFrameClock` |
| Intro transition | `FUN_801CF5BC`, PROT 0979 `field_battle_intro` | `battle_intro_transition`, `battle_intro_*`, `render-kernels::battle_intro` |

The VM-side modules live in `crates/engine-battle-vm`. Camera inputs and the per-frame step are
`engine-core::battle_cam_inputs` (`World::tick_battle_camera`,
`World::battle_cam_pose`). Both hosts - the native `play-window`
(`crates/engine-shell/src/window/`) and the browser play page
(`crates/web-play/src/play_battle_render.rs`) - only read the pose.

Camera globals:

| Address | Meaning |
|---|---|
| `_DAT_8007B790` / `92` / `94` | rotation trio: pitch / yaw / roll, shared by the field and battle cameras |
| `_DAT_800840B8` / `_DAT_800840BC` / `_DAT_800840C0` | translation trio TR (x / y / z) |
| `_DAT_8007B6F4` | projection distance `H` (`256`), written to the GTE by `FUN_8003D254` |
| `_DAT_80089118` / `20` | negated focus (look-at) word pair |
| `DAT_8007BF10` | battle base matrix, `16384 * I` |
| `DAT_1F800393` | frame step |
| `ctx[+0x118C]` | tween step table |
| `ctx[+0x6D0]` | action depth, derived by `FUN_801F0348` from the framed monster's size class |
| `ctx[+0x6DA]` | per-action yaw counter |
| `ctx[+0xD]` | per-action camera style variant |
| `ctx[+0x26E]` / `ctx[+0x270]` | close-up ramp / death ramp |
| `_DAT_800846C0` | Battle Camera option (Close `0` / Normal `1` / Far `2`) |

## Battle background

The environment where the encounter triggered stays resident and renders as a
full 3D backdrop. The battle swaps the camera and overlays the actors and HUD.
For an overworld encounter the backdrop is two layers: the flat ground grid
and the map's `scene_tmd_stream` dome (sky and distant mountains). Both are
pinned from the four-angle capture set `overworld_battle_bg_angle_a..d` (one
Vahn-vs-Gobu-Gobu battle paused on the Begin/Run menu while the camera orbits).

<a id="backdrop-ground---a-procedural-flat-grid-func_0x801d02c0"></a>

### Ground grid (`func_0x801d02c0`)

The floor is not geometry from a file. `func_0x801d02c0` is a GTE rasteriser
that emits a flat tiled grid each frame
(`ghidra/scripts/dump/dump_battle_backdrop_draw.py`; see also
[`functions/battle.md`](../reference/functions/battle.md#801d02c0)).

| Property | Value |
|---|---|
| Grid size | `_DAT_1f8003f8 × _DAT_1f8003fa` cells (28×28 live), on a `Y ≈ 0` plane |
| Cell pitch / sub-step | `0x200` / `0x100` |
| Origin | `x0 = -((w >> 1) << 9)`, `z0 = -((h >> 1) << 9) - 0x200` (`0x801d03b4..0x801d03d8`) |
| Span at 28×28 | `x ∈ [-7168, +7168]`, `z ∈ [-7680, +6656]` - one extra cell of `z` bias |
| Visibility buffer | `0x1000` bytes at `_DAT_8007b814` (up to ~64×64 cells) |
| Primitive | `POLY_GT4` (GP0 `0x0C000000`), four per visible cell |
| Texture page | 4bpp at framebuffer `(832, 0)`, tpage attr `0x000D` |
| CLUT | `(0, 479)`, CBA `0x77C0` |
| UV window | `(192..255)²`, one 64² window stretched over one cell |

**Two passes.** Pass 1 transforms each grid point and writes a per-cell
visibility byte into the buffer. Pass 2 transforms the corners of each visible
cell and emits its quads into the ordering table. The emit loop runs 2×2 times
per cell, so the sub-tile is `sub_row * 2 + sub_col`. The routine contains no
RNG and mirrors no corner: the tiling is deterministic. (A random corner mirror
does exist, in the effect-VM walker `FUN_801E0080` - `rand() % 4` gives two
mirror bits per child billboard.) These tiles are the 619 `POLY_GT4` in the
live primitive pool of the capture set. The grid is a full plane centred on the
actors, so it fills the ground at every orbit angle.

<a id="the-grid-follows-the-focus"></a>

**The grid follows the focus a cell at a time.** The frame's render pass
`FUN_80026F50` sets the grid's matrix itself before its `jal 0x801D02C0`
(`0x80027064..0x80027110`): the camera rotation (`FUN_80026988`) times the
`4x` base `0x8007BF10` (`FUN_8005B3A8`), the eye trio `0x800840B8` as its
translation, then the stored focus words `0x80089118` / `0x80089120` (the
focus negated) masked to their low nine bits (`(word - 0x8000) & 0x1FF`)
rotated into that translation (`MVMVA` with `TR`, `FUN_8003D344`, stored by
`FUN_8005B6A8`). The rotated vector's Y is zero (`sh zero,0x66(s1)` at
`0x800270CC`): the focus height word `0x8008911C` never reaches the grid.
Every other battle draw carries the focus whole, so the grid stands at its
cells plus the focus rounded up to a whole cell along X and Z, and at the
focus height along Y (`battle_ground_grid::grid_focus_shift`, an `(x, y, z)`
shift): a camera that lifts its focus moves the bodies on the screen and
leaves the floor where it was. The texture is the same at any
focus, but the lattice words stay grid-local, so the plane's implied `VY`
(`0` for a non-negative X word, `-1` for a negative one) splits along the
grid's own centre line, which moves with the cells. The two load-window
states hold the words `35` / `-63` and `0x1F80030C` reads `35, 0, 449`: one
cell along Z. Both hosts draw the grid on that plane
(`build_ground_grid_rgbc_retail_plane`, linked into the far bucket, so no
coplanar ring needs a one-unit push) under the shift
(`World::battle_ground_grid_shift`), and cull the shifted cells
(`World::battle_ground_cell_mask`, over `cell_mask_shifted`); on
`rim_elm_gimard_victory_load_window_late` the right half of the floor stood a
row low without it. The Done band's camera eases its focus height to `0`
from wherever a cast left it, and with the grid on the world plane instead of
the focus height the near rows sampled other texels for that whole ease:
`s90`'s level-up close-up read `.75` a pair until the focus reached `0`, and
`1.000` with the grid at the focus height. The interpreter run of the render
pass (`psx-retail-exec`'s `ground_grid`) holds the translation on all three
axes over random focus words. The page places its grid draw at the shift
(`play_battle_ground_shift_x` / `_y` / `_z`), so a shift re-sends no
vertices.

The cells the grid's walk prices are the shifted ones too. `FUN_801D02C0`
loads no matrix of its own (no `ctc2` in its body): pass 1's `MVMVA` on each
cell's probe point (`cop2 0x480012`, `0x801D0430`) and pass 2's `RTPT` on the
outer corners (`cop2 0x280030`, `0x801D0504`) both run under the matrix
`FUN_80026F50` set just before the call, the one carrying the focus shift
(between them only `VSync(1)`, `0x800270F8`). So the frame-cost census
(`grid_walk`) counts the cells standing at
`grid_focus_shift(focus)` under the live pose.

The packets are Gouraud ones whose four corners are cued off one `RGBC`, and the
port's built grid holds that one colour on every corner. A shader that tells a
flat-shaded draw by the colour's derivative reads such a quad as flat, and the
PCSX-Redux capture rule does not dither a flat-shaded textured draw: the grid's
vertices carry the Gouraud tag (`GROUND_PACKET_TSB`) so the instrument dithers
the floor as that emulator does. It shows under a summon's dark ambient, where
the floor is smooth enough for the dither table to read off a frame.

The grid is not the world-map continent heightfield: the `prim-trace`
"3715 hits in `0x80190000`" that suggested one were 3 degenerate `clut=0`
`POLY_FT4` prims flooding that window. The capture filed under the `0896` label
shows this same renderer and `_DAT_8007b814` buffer; it is battle-overlay code
seen through a mislabeled slot-A window image, and PROT 0896 itself is neither
the battle background nor an overlay that loads here.

<a id="the-grids-own-constants-read-off-the-emitter"></a>

#### Emitter constants

The sub-tile UVs are sixteen literal words the prologue builds into scratchpad
`0x1f800034` (`0x801d0304..0x801d03a0`). The emit loop reads back one group per
quad, advancing `0x10` each time (`0x801d0660` / `0x801d06c8`), and copies the
four UVs into the packet verbatim. Decoded as `POLY_GT4` UV words they are four
fixed 32×32 blocks of the `(192..=255)²` window:

| Quad | Words | `u` | `v` |
|---:|---|---|---|
| 0 | `77c0c0c0 000dc0df 0000dfc0 0000dfdf` | `0xC0..=0xDF` | `0xC0..=0xDF` |
| 1 | `77c0c0e0 000dc0ff 0000dfe0 0000dfff` | `0xE0..=0xFF` | `0xC0..=0xDF` |
| 2 | `77c0e0c0 000de0df 0000ffc0 0000ffdf` | `0xC0..=0xDF` | `0xE0..=0xFF` |
| 3 | `77c0e0e0 000de0ff 0000ffe0 0000ffff` | `0xE0..=0xFF` | `0xE0..=0xFF` |

The `clut` half of word 0 and the `tpage` half of word 1 carry the `0x77C0` /
`0x000D` address. The GT4 packets in the live prim pool of the Tetsu battle
states confirm them.

#### Where the tile comes from

The two addresses are constant for the whole game; the pixels behind them are
per stage. Each `scene_tmd_stream` entry carries its own TIM at framebuffer
`(832, 0)` with a palette at `(0, 479)` (`town01` is warm sandy pebbles). 178
of the 182 backdrop entries carry that pair, and no entry fills that page under
a different palette. The four that carry neither draw no floor: an untextured
grid would be a flat slab across the stage.
`battle_backdrop::ground_grid_drawable` is that decision, shared by every
viewer; the sweep is
`the_ground_tile_is_addressed_by_the_emitters_own_constants`.

#### Where the grid sorts

Every grid quad goes into one ordering-table entry: the prologue forms
`*(0x1F8003F4) + ((0x3FEC >> otshift) << 2)` (`ori t3,zero,0x3fec`, `srav`,
`sll`, `add` at `0x801D02D4..0x801D02E0`) and links each packet there, the
far end of the table. The floor is therefore painted before anything else on
the frame and hides nothing drawn after it, including geometry that reaches
below the floor plane.

The port seats the grid the same way on both hosts. Every grid fragment
takes one depth just in front of the clear and behind everything else on the
frame, so the grid still covers the cleared background but loses every depth
test, in either draw order. On the native renderer that is
`legaia_engine_render::pin_to_far_bucket`, which folds a constant depth into
the draw's matrix (`FAR_BUCKET_DEPTH`) and leaves the screen position and `w`
alone. The play page sets the same constant in the fragment shader for a
`farBucket` placement (`u_far_slice`). The depth must be a constant: a slice
scaled by the fragment's own depth (as the field ground's sloped far-bucket
cells use) is a difference that `f32` rounds away under reversed-Z, and
the grid then fails the clear test on whole frames.

PROT 0946's Call Wave rays show the difference. `zeto_call_wave_mid_cast`
holds sixteen ray parts (record `0x801F7970`, `+0x52 = 0x380`, so each is a
screen-aligned billboard rolled by `+0x28`). Retail's frame fans them all the
way round Zeto over the floor, which a depth-tested grid cut to the half
pointing up.

Retail's grid hides nothing, so engine geometry a depth-tested floor
would cover shows. `rim_elm_gimard_seru_capture_before` showed this at the
Gimard's feet: a bright patch was eight live effect-pool dust puffs.
The replay then reached the capture with the Gimard still on its knockdown
(the drive now waits for its get-up,
[retail-compare](../tooling/retail-compare.md#divergence-shapes)).
Retail's body is fourteen keyframes into the get-up, and its pool holds no
live child (master 0 spent, all eight records). The capture harness seats
an empty pool too
([retail-compare](../tooling/retail-compare/battle-effects.md#the-effect-pools-billboards-are-stream-history)).

The other battle captures that score lower with the grid seated far are in
the same position. The geometry that now shows below the floor plane sits
somewhere retail's does not:

- `battle_vahn_tri_somersault_super`: the arts after-image ghosts. Pushed
  past their body about the eye, they keep their screen footprint, and that
  footprint trails lower-left of retail's.
- `delilas_gi_spirit_artifact`: the two VDF-morphed Spirit aura cones, which
  stand on the floor at the body's position with their lower halves under it.

In both, the floor had been hiding a placement difference rather than
reproducing retail.

#### The two culls

| Cull | Where | Rule |
|---|---|---|
| Depth | pass 1, per cell centre (`cop2 0x0480012` = `MVMVA` rotation / `V0` / `+TR` / `sf=1`, reading `IR3`) | `-1` when `z + 0x200 <= 0`, `0` when `z > 0x6500`, else `1` |
| Screen rect | pass 2 (`0x801d052c..0x801d05e8`) | drop when all four outer corners fall past the same edge of the `0x140 × 0xF0` display |

Only `1` emits: pass 2 skips on both the `bltz` and the `beq zero`
(`0x801d04b0` / `0x801d04b8`). Pass 1 has no screen-space test.

Under PSX mode both hosts run the two culls every frame under the live
camera: `battle_ground_grid::cell_mask` projects each cell's probe point and
outer lattice corners at retail's `320 x 240` framing, through the GTE's
register limits, and returns the cells pass 2 would emit. The native window
re-uploads the grid with the dropped cells' indices left out
(`masked_indices`) when the set moves, and skips the draw when every cell is
dropped; the play page reads one byte a cell (`play_battle_ground_cull_key` /
`play_battle_ground_cull_mask`) and collapses each dropped cell of the
positions it holds to a point. Clean rendering draws the whole plane.

The culls are near enough to neutral at the corpus's framings. Every kept
cell covers the floor the frame shows; a dropped cell is past the far
bracket, under the backdrop shell, or off the screen. Across the battle
captures the image score moves at no state, and the mean error moves on
three, all under `0.07`. The grid was also not the cause of
`battle_vell_lippian_strike`'s `.001` drop when the capture child's span
rule was corrected: that is a ghosted near-lens prim of monster seat 4
(retail order `1360`, a `POLY_FT4` on tpage `0x76`, ABR `3`), which the
emulator draws and the port draws too, a little brighter.

<a id="the-grids-near-colour-and-cue-depth"></a>

#### Near colour and depth cue

Each lattice vertex is depth-cued by the GTE `DPCS` op from the `RGBC`
register. The emitter loads `RGBC` from scratch `0x1F800398`
(`lwc2 a2, 0x84(t9)` at `0x801d05f4`, `t9 = 0x1F800314`) and never writes it.
`FUN_80026CE4` rewrites that word every frame from the ambient word
`0x8007B7B0`.

**Ambient = stage base + `0x404040`.** The backdrop pass `FUN_80050120` stores
the ambient beside the far colour on every stage class
(`0x800507E0..0x800507F0`). The base is `ctx+0x890`, a packed `10:10:10` colour
(channel `c` at bits `2 + 10c`) that the pass ramps every frame on the latch
`ctx+0x243`:

| `ctx+0x243` | Ramp per lane | Per 8-bit channel per vsync | Limit | Code |
|---|---|---|---|---|
| set (`0x80050608`) | `- step * 0x20` | `-8` | floor `0x08020080` (base `0x20`) | `0x80050670..0x800506A4` |
| clear | `+ step * 8` | `+2` | ceiling `0x20080200` (base `0x80`) | `0x80050724..0x8005075C` |

`step` is the frame step `0x1F800393`. Settled, the base is `0x808080`, so the
floor's **near** colour is `0xC0` per channel: the texel is lifted by half
before the cue blends it toward the far colour. Every catalogued battle capture
outside a cast holds `0x8007B7B0 = 0xC0C0C0`. The stage loader `FUN_800513F0`
seeds the floor value (`0x80051C84`), so every fight's floor fades in over 48
vsyncs from the stage load. The frame driver calls that loader on its first
pass at entry counter `gp+0x330 >= 0x84` (`0x80046F04`, `jal 0x800513F0` at
`0x80046F74`), four units into the [entry sweep](#the-battle-entry-sweep),
and runs `FUN_80050120` later in the same pass, so the load pass already
ramps once: `s5_tetsu_battle`, at counter `0xAF`, holds base `0x76` - 43 units
of ramp - and near colour `0xB6`. The port holds the floor until its sweep
counter reaches `0x84` (`World::tick_battle_ambient`). A
cast pulls the near colour from `0xC0` toward `0x60`. The far colour
`0x8007BB48` derives from the same word (`0x800507FC..0x80050834`).

**Who drives the latch.** The summon close-up (`FUN_801DC0A0` case `0x12`,
`sb v0,0x243(v1)` at `0x801DCCFC`) sets `ctx+0x243 = 1` on every `0x33` /
`0x34` pass. Two action-SM arms raise it once on the way into their band:
the cast begin's capture route (`0x801E44FC`, behind the `ctx[7] = 0x6E`
store), so the stage dims through a capture-class cast, and the Spirit /
Item pre-arm `0x3C` (`0x801E3B6C`). The anim commit `FUN_8004E13C` stores a
committed clip's non-zero header byte there too (`0x8004E2C0`).
`nivora_duel_mid_blazing_slash`, parked in `0x6E`, reads the latch up and the
base ten steps down. The summon band's `0x37` exit (`0x801E4E8C..0x801E4EA4`) and the
capture band's `0x71` exit (`0x801E5214..0x801E5248`) clear it together with
`ctx+0x278` and re-seed the base at `0x08421084` (`0x21` a channel), so the
floor climbs back from dark after the creature leaves.

**The store can freeze.** Once the base sits on the floor value, the pass skips
both colour stores when `ctx+0x278` bit 0 is set or `ctx+0x243 == 2`
(`0x80050790..0x800507D4`). It also clears bit 3 of `0x1F800394`, the gate on
`FUN_8001D058`'s call to `FUN_80026CE4`, whose `FUN_80026F50` is the grid's
only draw: a storing pass sets the bit again (`0x800507F4..0x80050808`), so
the grid is on the screen exactly while the pass stores. A cast module that
holds `ctx+0x278` bit 0 (PROT 0927's `3`) therefore plays on a black floor. The summon band sets `ctx+0x278 = 1`
at `0x32 -> 0x33` (`0x801E49F8`) and clears it at the `0x34` exit
(`0x801E4B14`), so through the close-up the grid holds its last pre-floor
ambient. The catalogued summon states agree: the `0x34` captures hold
`0x686868..0x787878` with the live base already at `0x20`, a `0x33` capture
still mid-ramp holds its live base plus `0x404040`, and every `0x35` capture
(stores resumed) holds `0x606060`. The frozen value varies with the frame step.

**The stage meshes do not ride the ambient.** The backdrop pair
(`ctx+0x106C` / `+0x1070`) has a parallel ramp in the same pass
(`0x800505B0..0x80050714`). Their `+0x78` depth-cue weight rises by
`step << 6` while `ctx+0x243` is set and falls back to `0` while it is clear.
The ceiling is `0x800` (indoor), `0xC00` (outdoor), or `0x1000` when
`ctx+0x278 > 1` or `ctx+0x243 > 1`. `FUN_8001ADA4` case 3 hands that weight and
the record's `+0x74` colour word (`0` from battle init) to `FUN_80043390`. A
weight of `0x1000` switches `+0x56` to `0`, which drops the pair from that
dispatcher entirely (`0x80050848..0x80050880`). The battle bodies are not lit
from the ambient either; `ctx+0x243` reaches them only through the tint pass's
plain arm ([the distance fade](battle-actor-rendering.md#the-distance-fade)).

**Cue depth.** `IR0` is `SZ >> 2` on the vertex's own screen depth, with no
battle world scale folded in. The `map01` Gobu Gobu capture's grid packets
(`mednafen-state display-list`, the `77C0/000D` family) climb from `0xCC` per
channel at the bottom edge through `0xE9` at mid-ground to the `0xFF` clamp at
the horizon. The bottom edge sits roughly `0xC00` deep under the far framing,
and `0xC0 + (0xFE - 0xC0) * SZ / 0x4000` lands there only with `SZ` unscaled.

**Port.** `battle_ground_grid::ambient_base_step` is the ramp,
`BattleActionCtx::ambient_base` the word, and `World::tick_battle_ambient`
runs it once a vsync, after the action SM (the frame driver calls
`FUN_801E295C` at `0x80047048` and `FUN_80050120` at `0x8004712C`), with the
store-skip test over the band's and the slot-B module's copies of
`ctx+0x278`. Run ahead of the SM, the ramp trailed the close-up accumulator
the same pass advances by a frame: `theeder_summon_mid_cast` holds base
`0x38` at accumulator `72`, the ramp's drop equal to the accumulator. `battle_ground_grid::backdrop_cue_step` is the
pair's `+0x78` ramp, stepped in the same tick; the same pass carries the grid's draw gate out as
`World::battle_ground_grid_drawn`, which both hosts gate their grid draw on; `BattleState::stage_outdoor`
(set by the host that resolved the stage) picks its ceiling. Both hosts build
the grid with `battle_backdrop::build_ground_grid_rgbc` over
`World::battle_ambient_base` (`build_battle_ground_grid` in `play-window`) and
cue it over the unscaled `grid_cue_far_z`. The native window re-uploads the
grid mesh when the ambient moves and re-derives the far colour every frame; the
play page re-reads the packet colours and the cue on the
`play_battle_ground_ambient_key` change key. Both hosts read the pair's weight
through `World::battle_backdrop_cue`: a flat per-draw cue toward black on the
stage draw, and no stage draw at all at full weight. A summon module drives
that by storing `2` or `3` into `ctx+0x278` (PROT 0903's arms 4 and 6), so
Gimard's attack plays inside its fire tunnel with nothing of the stage behind
it (`gimard_burning_attack` reads both records at `+0x78 = 0x1000`).

**At rest the cue is not zero.** The backdrop arm hands `FUN_80043390` the colour word with `0x40` or `0x48` in its top byte, and the dispatcher raises the low bit of the weight whenever that byte is non-zero (`ori a2,a2,0x1` at `0x800433CC`) before storing it as the leaves' `IR0` (`0x800433F0`, the flat-textured leaf's `lwc2` / `DPCS` at `0x80044F5C..0x80044F74`). The `DPCS` floors its sum, so `IR0 = 1` toward the black far colour takes one unit off every channel: the `map02` sky's `POLY_FT4` packets carry `0x7F7F7F` over TMD words of `0x808080` (PROT 0247 object 0, group flags `0x23`), its mountains `0x777F7F` over `0x788080`.
Under the GPU's modulate `(t5 * 0x7F) >> 7` that is a whole 5-bit step under the texel: a retail sky pixel reads the texel less `7.4` per channel (median over the packets of one table, against the state's VRAM).
The port cues the backdrop at `weight | 1` (`battle_ground_grid::backdrop_draw_ir0`) and, in PSX mode, runs the cue at the GTE's precision on the textured and the untextured paths alike (`psx_cue_colour_gte` / `psx_fill_cue_gte`, each with the play page's twin), where a continuous blend reads the words as `0x80` and draws every overworld battle's sky about `7` per channel too bright (`battle_map02_poisonous_worm_strike` `image` `.949`, against `.867` on the continuous blend).

#### Viewers

The asset-viewer PROT browser and the browser entry viewer both draw the grid
under a backdrop. The grid is appended **after** the shell's second copy: it is
world-fixed, and handing it to the copy transform would draw it twice, once
flipped in `Z`. The browser viewer's VRAM upload is targeted at the blocks the
TMD's own primitives sample, so the grid's page is added to that request by
name (`ground_page_rect` / `ground_clut_rect`); without it the floor draws
untextured.

<a id="which-stage-stream-a-scene-fights-in"></a>

### Stage stream selection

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
([arena backdrop](minigame-muscle-dome.md#arena-backdrop-extraction-1225)).

Port: `ProtIndex::battle_stage_entry_for_scene`, consumed by the one stage
resolver both hosts run on the battle edge
(`engine-session::battle_stage::resolve_battle_stage`). Tests
`crates/engine-scene-host/tests/battle_stage_entries_real.rs` (disc) and
`crates/parity/tests/battle_stage_live.rs` (save library).

<a id="backdrop-shell---two-copies-of-one-mesh"></a>

### Backdrop shell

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

#### Texture classes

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

#### Shared VRAM across a bundle's stage streams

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

#### Two actors, one registered mesh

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

#### What the second copy covers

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

#### The per-stage mirror table (`DAT_80078B50`)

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
[`re-do-not-re-walk.md`](../reference/re-do-not-re-walk.md#the-backdrop-shell-is-drawn-once-so-no-completion-exists)).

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

#### The outdoor table (`DAT_80078C1C`)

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

#### Object 1 drop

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
at `389` it reads `.9995`. Across the battle stills the per-pass winding lifts seventeen,
Cross Beam's three among them (`.96` to `.9994`), and lowers one by `.0001`.

The ribbon needs no special place in the ordering table. Its quads are
linked at their own mean depth like every other backdrop packet, and a
depth-tested mesh draws the same band once the arc stands where retail's
does - except across a large shell quad, whose own mean decides the whole
quad. `battle_korb2_warhalf_strike`'s older table links a band quad at bucket
`776` and the wall quad `0x7640` at `775`, so the wall paints over the band
where its pixels stand behind it. In PSX mode both hosts draw the shell and
the spun slot at each prim's corner mean (`DRAW_WORD_MEAN_DEPTH`,
`prim_mean_depth`; the page's `meanDepth` placement,
[renderer-port](renderer-port.md#the-battle-sorts-by-each-primitives-link)).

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

#### Port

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
[4× world scale](#the-4-world-scale).

<a id="battle-camera-exact"></a>

## Battle camera

### Projection and pose

In game mode `_DAT_8007b83c == 0x15`, `FUN_80026ce4` -> `FUN_80026f50` builds
the view matrix each frame through the Euler kernel `FUN_80026988` (cos table
`DAT_8007b7f8`, sin table `_DAT_8007b81c`), composed with the identity base
matrix `DAT_80010b84` and stored at `DAT_8007bf10`. For a PSX (Y-down) world
vertex `v`:

```
screen = H * (R*v + TR) / Ze          R = Rx(pitch) * Ry(yaw)
```

The far (round prompt) framing is the reference pose: `pitch = 32` (≈2.8°
down-tilt), `roll = 0`, `TR = (0, 1280, 7680)`, `H = 256`, look-at at the world
origin, and `yaw` the free orbit azimuth.
[`scripts/pcsx-redux/autorun_battle_render_capture.lua`](../../scripts/pcsx-redux/autorun_battle_render_capture.lua)
confirms it byte-exact on a `map01` battle save, reading at the
`func_0x801d02c0` breakpoint (at frame 0 the globals hold stale field state):
`mode=0x15 pitch=32 roll=0 TR=(0,1280,7680) H=256`, a 28×28 grid, battle actors
at scale `+0x72 = 0x1000` (1.0), and the dome registered at `DAT_8007C018[2]`.
`H = 256` and the base matrix hold through every phase; only the pose moves.

The port composes this as `Proj_H * T(TR) * R * F` (`F` = the renderer's
Y-flip). `battle_cam_script::battle_vp` is the shared matrix. In `play-window`:

| | `retail_battle_mvp` | `battle_dome_camera_mvp` |
|---|---|---|
| Pose | the fixed `TR = (0, 1280, 7680)` | the live phase-scripted pose |
| Role | camera-RE reference and regression target | every battle draw |
| Reached by | tests only (`#[allow(dead_code)]`) | the play-window battle path |

`retail_battle_mvp` matches the hand-rolled projection and the savestate
framebuffer to 0.0002 px. `battle_dome_camera_mvp` falls back to the far
framing at its minimum depth on the first frame. Both build on
`battle_mvp_with_tr`, which keeps the pinned projection a valid oracle for the
live one.

### How a frame's camera is chosen

Three owners hand the camera on in order: the SCUS frame driver's entry sweep,
the battle tick with its menu driver, and the action state machine. Each calls
`FUN_801D5854(actor, case)`, which builds three tween-target vectors and passes
them to the tween builder `FUN_801D829C`. The walker task `FUN_8002149C` then
moves the live pose.

```mermaid
flowchart TD
    F["Battle frame"] --> E{"Entry counter gp+0x330 parked at 0xFF?"}
    E -- "no" --> SW["Entry sweep: drift, then case 2"]
    E -- "yes" --> A{"Action SM running?"}
    A -- "no, flow byte ctx+6 owns the frame" --> M{"Surface"}
    M -- "Begin/Run 0x1E, confirm 0x6E" --> C9["Case 9 far framing + idle orbit"]
    M -- "ring 0x28, arts 0x50, item/magic" --> C0["Case 0 member close-up"]
    M -- "target cursor" --> C13["Case 1 enemy / case 3 ally"]
    A -- "yes, ctx 7" --> S{"State band"}
    S -- "setup 0x00 0x0A 0x0B" --> OR["Last framing stands, yaw orbits"]
    S -- "seed 0x0C, action 0x14..0x48" --> C6["Case 6 action framing"]
    S -- "strike 0x1E..0x20" --> C78["Case 7 two-shot or case 8"]
    S -- "done 0x50 0x51, gate 0x5A" --> DN["Category fork: 6, 8 or orbit"]
    S -- "0x52 0xFD" --> C8["Case 8"]
    S -- "run 0x64..0x67" --> C9
    C6 --> T["Shared tail"]
    C78 --> T
    C8 --> T
    DN --> T
    C0 --> T
    C13 --> T
    C9 --> T
    SW --> T
    T --> AC{"Option not Far and target index below 8?"}
    AC -- "yes, art has an arm" --> PA["FUN_801D71B8 re-arms a shorter tween"]
    AC -- "no" --> W["FUN_8002149C walks the step table"]
    PA --> W
```

**Between two actors of a round the camera stays on the last shot.** The
end-of-action gate `0x5A` arms the finished actor's framing once more
(`0x801E6428..0x801E6470`): case `8` for an Attack with `ctx[+0x6CE]` still
zero, nothing for a Run, case `6` otherwise. The setup states `0x00`, `0x0A` and
`0x0B` arm nothing: the tween walks on and the yaw turns. In `0x00` / `0x0B` the
prologue's store (`0x801E2A3C..0x801E2A6C`) orbits it by `-2 * step` a pass.
The wait arm `0x0A` forks on the round's turns-begun counter `0x801F69D0`
(`lw v0,0x69d0(v0)` at `0x801E2B9C`; zeroed by `0x00`, raised by each seed). On
the round's first turn it orbits the same way (`0x801E5BE4..0x801E5C04`). Behind
an earlier turn it adds the yaw counter's drift `4 * step / 3` instead
(`0x801E2BC0..`), so the shot that stands turns forward with the counter. The
pass that begins a round orbits twice: it opens in the commit confirm, which the
battle tick `FUN_801D0748` orbits (`0x801D0784..0x801D07CC`), and the commit
runs the action SM in the same frame, whose prologue orbits `0x00` again. The
next actor's seed `0x0C` then tweens from that shot to its own case 6
(`0x801E2D50`).

A round's first actor is the only one that stands on the far framing in those
states, the one the prompt's case `9` left. Over the library's states parked in
`0x0A` with a spent key on `ctx[+0x13]`, every tween table holds the last
actor's endpoints with the walker landed:

| State | Last actor | Shot |
|---|---|---|
| `kor_ghost_knight_pre_v_windhash` | Noa, Spirit, style `2` | case 6: pitch `128`, `TR (0, 1024, 3276)`, focus her seat |
| `noaru_barra_v2_pre_multi_cutter` | a monster's spell | case 6: pitch `0`, `TR (0, 1280, 4915)`, focus its seat |
| `chitei2_kemaro_v2_pre_lava_breath` | a monster's strike on Noa | case 8: pitch `128`, `TR (0, 768, 2457)`, focus her body pair |
| `taiku_topaz_pre_hyper_heal` | none this round | case 9: pitch `32`, `TR (0, 1280, 8712)` |

Port: `battle_cam_script::end_of_action_phase` and
`BattleCamera::set_phase_on_state`, which notes a held wait arm
(`WAIT_ARM_STATE`) so the camera step drifts the yaw there instead of orbiting. Retail's state byte reads `0xFF` through the
command band, and the engine's SM rests on its round's last pass instead (the
Done band's `0x51` as the camera reads it, since the pass that claims `0x5A`
rewrites the byte), so `battle_cam_inputs` hands any action state to the framing
only while the round is executing. Fed the leftover, the Begin / Run prompt and
the commit confirm took the Done band's framing instead of case 9, and the
`Auto` target cursor - which opens under no member surface - its slow case-6
orbit instead of case 1 (`the_command_band_ignores_the_last_rounds_action_state`).

The gate's pass frames the seat it ran on, not the next one. The port's host
can arm the next actor (state `0x00`, a new `ctx[+0x13]`) in the tick the
Done or gate pass ran, before the camera steps on that pass, so the camera
keeps the seat of the pass it frames (`BattleState::sm_ran_actor`,
`battle_cam_inputs::ran_pass_actor`). Framed on the incoming seat instead, the
Done band's case 6 tweened onto that seat for three setup passes and the seed
`0x0C` set out from there: `battle_tunnelc_xain_bloody_horns_mid_cast` then
reached Bloody Horns' walk-in turning down from yaw `1012` through `0`, where
retail's camera turns up onto the same endpoint (RAM at arm 0: yaw `2850`
rising at `68` a vsync). A retail film of an injected Bloody Horns shows the
same hold: through `0x5A`, `0x0A` and `0x0C`'s first vsyncs the table is the
finished actor's (`yaw_end` drifting `+4` a pass with the counter), and the
next end appears with `0x28` (grade `capture`). A film played on from
`dohaty_nova_v2_pre_scythe_wind` (parked in `0x0A` behind a Spirit) reads the
same: `0x0A` and `0x0C` hold the Spirit member's endpoint (yaw `2309`, TR z
`3276`), and the first new one (yaw `2048`, TR z `4915`) is on screen with
`0x28`.

### Framing cases

`FUN_801D5854`'s case argument indexes a ten-entry jump table at `0x801CEA00`
(PROT 0898 file `0x1E8`).

| Case | Entry | Shot | Pitch | Yaw | TR | Focus | Tween `a3` |
|---|---|---|---|---|---|---|---|
| `0` | `0x801D59E0` | member close-up (ring, arts input, pickers) | `32` | `0x8F0 - actor[+0x46]` | `(-512, height[char], 2457)` | the member | `0xC` |
| `1` | `0x801D5A6C` | target cursor on one enemy; submenu-exit swing | `0x100` | `0x800 - bearing(target -> focus)` | `(0, 0x600, prescale(0x800))` | the commanding member | `0xC` |
| `2` | `0x801D5BB0` | menu-driver transition; the entry sweep's close-in | `0` | `0` | `(0, 0x600, 0x700)` | acting actor (the origin in the sweep) | `0xC` |
| `3` | `0x801D5BD4` | menu-driver transition; target cursor on one ally | `32` | `0x900 - ally[+0x46]` | `(0, height, 2457)` | the ally | `0xC` |
| `4` / `5` | `0x801D7138` | none - straight to the shared tail (whole-side cursors) | - | - | - | - | - |
| `6` | `0x801D5CE8` | per-action framing (in-fight arm; the battle-over arm only under `DAT_8007BD71 == 0xFE`) | `0` | `ctx[+0x6DA] - actor[+0x46]` | `(0, 0x500, ctx[+0x6D0])` | acting actor, live position | `0xC` |
| `7` | `0x801D65DC` | post-strike two-shot | `0` | as case 6, then a one-way unwrap | `(0, 0x500, ctx[+0x6D0])` | attacker-target midpoint | `0xC` |
| `8` | `0x801D67D0` | end of action, on the target | by target state | case 7's base `- 0x100` | by target state | the target | `0xC` |
| `9` | `0x801D6EF4` | far framing (round prompt) | `32` | passed through (orbit) | `(0, 1280, max(span * 3, 0x800))` prescaled | formation centre | `0xE` (`0x801D712C`) |

`a3` is a duration in display frames, and a camera step is two frames, so
`0xC` is a 6-step tween and `0xE` a 7-step one. `height[char]` is the
per-character table `0x801F4D2C`; it and the focus trio are detailed under
[case 0](battle-action-helpers.md#case-0---the-submenu-close-up-framing).

A PCSX-Redux camera trace on the `s5_tetsu_battle` anchor (rotation trio
`0x8007B790` and translation trio `0x800840B8` logged every vsync,
cross-checked against the catalogued mednafen Tetsu states) shows the same
cases as one solo fight plays them:

| Phase | pitch | yaw | TR | Motion |
|---|---|---|---|---|
| tutorial dialogue up | 0 | 0 | `(0, 1280, 1638)`, focus the speaking monster's seat `(0, 800)` | held static |
| dialogue dismiss | 0→32, `+6`/step | orbit resumes | z 1638→7680, `+864`/step | rate-clamped glide |
| Begin/Run menu | 32 | free | `(0, 1280, z)` | idle orbit `-4` yaw/step |
| command submenu | 32 | **2288** | `(-512, 1152, 2457)` | 6-step glide in, then held |
| submenu exit | swings 32→256→32 | eases to 0 | via `(0, 1536, 3276)`, back to menu TR | 6-step swing + 7-step return |
| target cursor (cursor `0x5A`) | 256 (enemy) / 32 (ally) | per case 1 / 3 | `(0, 1536, 3276)` / `(0, height, 2457)` | 6-step glide, re-armed per cursor move |
| action executing | 0 (or floor-tilted) | `0x800 − facing`, or `ctx[+0x6DA] − facing` | `(0, height, 0x500)` party / `(0, 0x500, ctx[+0x6D0])` monster | 6-step glide in, 7-step out, then held |

The traced numbers are one fight's instance of the formulas: the submenu yaw
`2288` is `0x8F0 - actor_facing`, and the menu depth lands on `7680` for the
solo Tetsu seats. Per-seat variation lives in the focus trio, which a solo
trace cannot tell from a constant.

### The tween is an ease-out

Every framing is **re-armed each pass**, so the three target vectors are
rebuilt from the live actor record each display frame and `FUN_801D829C`
re-emits the step table. The target is never frozen at the state change. Each
rebuild divides the remaining gap by `a3` again, and `FUN_8002149C` adds
`increment * frame_step` before the next pass. A pass therefore covers about a
sixth of what remains at the 30 Hz tick, and the camera is still closing in
long after the twelfth frame.

The step table at `ctx[+0x118C]` pins this in two captures.
`nivora_duel_mid_blazing_slash` reads yaw / TR z increments `59` / `55` with
`589` / `547` to go; `battle_noa_miracle_art_combo` reads `66` / `86` with
`587` / `772`. Each is exactly `ceil((rem + frame_step * step) / 0xC)`: a table
one pass old with one walk applied. A drifting yaw trails its counter by a few
units while the gap stays under `0xC` - the eight units the `0x19` parks read.

Case 9 is the exception while the round prompt unfolds. The menu SM leaves
before its state arm, which is what re-arms case 9, while any widget glide is
in flight (`0x801D0B2C..0x801D0BA0`), so the prompt's first frames walk the
table the round's opening armed, once, linearly: `gaza2_card_first_menu`,
ten vsyncs into `0x1E`, reads TR z increment `353` with `1050` to go and TR y
`19` with `47`, which is `ceil(gap / 0xE)` of a table armed eleven frames
earlier from the entry sweep's close-up (TR `(0, 0x600, 2867)`), not a
re-arm's `ceil(1050 / 0xE) = 75`.

Port: `BattleCamera::retarget_action_glide` / `retarget_post_action_glide` /
`retarget_menu_glide` are the re-arms, each a `Glide::chase` over the case's
frame count. `retarget_menu_glide` skips only the two segments that are not a
walk to the far framing: the rate-clamped dialogue dismiss and the scripted
submenu-exit swing. The glide-table kernel itself is `battle_camera`
(`FUN_801D829C`).

<a id="the-resting-yaw-is-the-orbit-and-battle-init-zeroes-it"></a>

### Idle orbit and resting yaw

Battle init `FUN_80055B6C` overwrites the shared rotation trio: pitch `0x3C`,
yaw and roll `0` (`sh zero,-0x486e(at)` at `0x80055E84` is the yaw), TR
`(0, 0x500, 0x1C00)` (`0x80055E50..0x80055E90`). From there the yaw is a clock.
The entry sweep leaves it alone, case 9 passes it through, and two writers
decrement it by `DAT_1F800393 * 2`:

| Writer | Code | Gate |
|---|---|---|
| battle tick `FUN_801D0748` | `0x801D07AC..0x801D07CC` | flow byte `ctx[+6]` is `0x1E` / `0x32` / `0x6E` / `0xFE` |
| action SM `FUN_801E295C` | `0x801E2A3C..0x801E2A6C` | `ctx[7]` is `0x00` or `0x0B` |

The two never add up: the action SM does not run while the flow byte owns the
frame. A 240-vsync PCSX-Redux trace parked at `battle_gaza2_prompt`
(`scripts/pcsx-redux/autorun_battle_cam_orbit.lua`, Exec breakpoints on both
stores) counts the tick's store once per battle tick and the SM's never. The
prompt orbits at `-2` per display frame, which is `-4` per camera step (one
step per 2 vsyncs, -120 units/s).

No captured value is *the* resting yaw. Five battle save states at the
identical far framing (`ctx[7] == 0x00`, pitch `32`, `TR (0, 1280, 7680)`,
focus at the origin, `±800` seats) read yaws `224`, `2632`, `3136`, `3808` and
`3882`, because they were taken at five different times.

At yaw `0` the eye looks down the seat axis and the two rows project to the
same screen X. Retail opens every fight there and orbits out of it. **The port
reaches the prompt off that axis**: the far framing's orbit starts on the azimuth
the field camera left, moved off the seat axis by `battle_entry_yaw`. This is a
port judgement, carried by `BattleCamInputs::entry_yaw`, which
`battle_cam_inputs` fills from `World::locomotion.camera_azimuth`. It does not
reach the opening: the [entry sweep](#the-battle-entry-sweep) and the name hold
run on retail's yaw `0`, which is what frames the whole enemy party under the
intro banner, and the hand-over to case 9 swings the yaw out to the set-aside
azimuth over its own glide (`BattleCamera::start_entry_sweep`,
`hand_over_from_entry_sweep`). Opened on the field azimuth instead, the close-in
on the origin left most of the enemy row out of frame. The sparring fight is the exception and
keeps retail's zero: its sweep, its name hold and its caption close-up are
all framed on it. So does every fight in the retail-faithful mode: the
judgement is the toggle `WorldToggles::battle_entry_off_axis`, which
`pin_retail` lowers. Both PCSX-Redux openings (`gaza2_card_battle_init`,
`cort_evolved_card_battle_init`) read yaw `0` under the sweep, and so does a
walked random encounter filmed vsync by vsync from battle init through the
sweep's park and 90 vsyncs past it
(`scripts/pcsx-redux/autorun_battle_intro_rand.lua` from `kor_field_route_walk`).

<a id="the-battle-entry-sweep"></a>

### The battle-entry sweep

The SCUS frame driver `FUN_80046A20` owns the camera before the battle tick
does. Its entry counter `gp+0x330` (`0x8007B648`) counts the load up to `0x80`
and then, advancing by the frame step `0x1F800393` a pass, runs the sweep
(`0x80046EEC..0x8004700C`):

| Counter | Camera |
|---|---|
| `0x80..0xA1` | TR y `+= 0x30 * fs`, TR z `-= 0x40 * fs` from battle init's pose: the camera rises and pulls in |
| `0xA2..=0xC0` | `FUN_801D5854(0, 2)` every pass: case 2 builds its rotation target from the prologue's zeroed words (`0x801D58AC..0x801D58B4`), so it aims at yaw `0` |
| past `0xC0` | parked at `0xFF`; the battle tick `FUN_801D0748` runs from then on |

The step is not the fight's own from the first pass. The game-mode transition
`FUN_80016230` zeroes the frame-time ring (`0x80016234..0x80016274`), so the sweep
opens on the step the transition's last frame left and then on `1` until a pass
long enough to raise it has been pushed, and the stage loader's pass (the first at
`0x84` or more, `0x80046F04`) is the last of those. A walked encounter filmed a
vsync at a time (`autorun_battle_intro_rand.lua`) reads the counter `0x80`, `0x82`,
`0x83`, `0x84`, the loader's pass, `0x85`, and from there `+3` a pass; both
PCSX-Redux openings stand on `0x97` at `TR (0, 2384, 5696)`, a whole number of
steps past `0x85` on a step of `2` and on a step of `3`. Port:
`BattleCamera::entry_sweep_opening_step` (`ENTRY_MEASURED_FROM`); the stage colour
ramp takes the same step on those passes.
The first pass's step is the one the intro's completion frame left in `0x1F800393`:
that frame carries the completion arm's attach of the battle track
(`FUN_8001E54C(5, ..)`, `0x801CF91C..0x801CF930`), whose byte copies of the bundle's
header and score (`FUN_8001A8B0`, `14` cycles a byte) dominate it. The port prices the
frame from the intro's style and the bundle its phase 2 read
(`World::seat_opening_first_step`, `frame_clock::intro_completion_frame_cost`) and
opens the sweep on its step (`BattleCamera::set_entry_first_step`): `2` on the Queen
Bee, `4` on `vozz_genesis_tree_songi` and `1` on the walked random fights, as retail
does. A fight no priced intro led into opens on `ENTRY_FIRST_PASS_STEP` (`2`)
([the opening's `rand()` order](#the-openings-rand-order)).
The pacer prices the sweep's passes and the name hold's as it does every frame: the
ones ahead of the loader read `95..98` hblanks on every filmed opening, and a full
party's first fifteen after it `549..617`, so its ring holds step `3` for about thirty
passes. The port prices them too (`WorldToggles::battle_opening_frame_cost`,
`ENTRY_PRE_LOAD_PASS_COST`), and the passes from the loader to the round start match
retail's count on the Queen Bee, `vozz_genesis_tree_songi` and a walked `noaru` fight.

Two captures of the sparring fight's entry pin it. `v0_1_battle_loading_tetsu`
(counter `0x84`) reads pitch `60`, `TR (0, 1472, 6912)` - four frames of drift
from `(0, 1280, 7168)` - with an empty step table. `s5_tetsu_battle` (`0xAF`)
reads pitch `16`, `TR (0, 2010, 3552)` under a case-2 step table whose
endpoints are `(0, 1536, 2867)`. The camera stays on that close-in, the first
monster in frame, through the battle tick's first passes and the name hold: the
next framing is the `0x14` arm's (`gaza2_card_battle_init` at `+59` vsyncs past the
park shows Gaza under its label). From there the tutorial cuts to its dialogue
close-up and any other fight re-arms case 9.

Port: `BattleCamera::start_entry_sweep`, armed on a fight's first camera frame
(`BattleCamInputs::entry_sweep`), and `BattleCamInputs::open_held` for the stay.
The port's round open waits for it as retail's flow does: no press reaches a
command surface (`BattleState::battle_command_pad_held`) and the HUD projectors
report no handle (`battle_hud_phase` is `Idle`, `battle_command_chips` is `None`),
so `Begin | Run` and its status windows open, and unfold, after the sweep and the
[entry fade](#the-battle-entry-fade) it overlaps. The enemy-name labels and their
`ctx[+0x6D6]` hold belong to the battle tick's flow `0x0A` / `0x0B`, which the frame
driver reaches only past the sweep (`0x80046EF8` / `0x80047014`), so the port neither
shows nor drains them until the sweep is over
(`BattleState::battle_entry_sweeping`).

Every fight keeps retail's order: the flow reaches `0x14` only past the sweep
and the name hold, so the port holds the first round start - and the battle
loop with it - until both are done (`BattleState::battle_open_held`,
[the open's timeline](battle-command-flow.md#the-opens-timeline)). The sparring
fight's side-band arms Tetsu's caption on that `0x14`: `s5_tetsu_battle`, caught
under the sweep at flow `0x00`, shows the bare arena, and
`v0_1_battle_start_tetsu`, at `0x14`, the caption over the close-up.

### The opening's `rand()` order

Three parts of the order come from the disassembly, and the engine runs them (`WorldToggles::battle_opening_rand_order`, on):

- the stage loader `FUN_800513F0` runs on the frame driver's first pass at entry counter `0x84` or more (`sltiu v0,a0,0x84` at `0x80046F04`, `jal 0x800513f0` at `0x80046F74`), behind that pass's discarded draw (`0x80046D2C`), so the idle phases and the formation roll take the words after every opening pass's discard;
- the initiative seeder `FUN_801DA780` runs from the flow's round start (state `0x14`, `jal 0x801da780` at `0x801D0ED8`), behind the sweep and the name hold, not at battle entry;
- a back attack's round starts on the pass its intro timer expires (state `0x0B`'s `ctx[+0x290] == 1` arm, `0x801D0E78..0x801D0E8C`), where a plain open stores `0x14` and seeds a pass later.

How many discards precede the loader is the step of the sweep's first pass: `5` on a step of `1`, `4` on `2`, `2` on `4` (`entry_stage_load_pass`). That step is the one the intro's completion frame leaves in `0x1F800393`. The intro tick stores mode `0x14` on that frame and, for a sound set of `0` or more, attaches the bundle its phase 2 read (`FUN_8001E54C(5, ..)` and `FUN_80026478`, `0x801CF8FC..0x801CF930`); the game-mode transition `FUN_80016230` then zeroes the cost ring and leaves the step byte alone. The attach walks the bundle's chunk chain and copies its header and score chunks a byte at a time (`FUN_8001A8B0`, six instructions and two accesses a byte, `14` PCSX-Redux cycles), and the bodies go to the SPU by DMA.
On the retail interpreter (`crates/retail-exec`, resumed from `noaru_field_card_walk` on its walked pad), the completion frame of the `noaru` random fight reads `224` hblanks: `126.9` in the completion arm, `117.2` of them the copies of bundle `0x36F`'s `17964` header and score bytes, and the rest the intro's own work, as its last whole frame reads `108`. PCSX-Redux reads `233` and `110`. Grade `disassembly` + `capture`.

The tile shatter's own work on that frame is its records. Every frame the tile tick `FUN_801D0D24` walks all `256` records through `FUN_801D0E54`, which returns at once for a record whose progress `+0x00` has reached `0x1000` (`slti v0,v0,0x1000` at `0x801D0E84`) and otherwise builds a ten-primitive object and hands it to the dispatcher `FUN_80043390`.
On the retail interpreter (the walked `noaru` fight) a drawn record costs `2343..2350` PCSX-Redux cycles on every step-`1` frame (`1013` the build, `1336` the dispatch) and a retired one `48`; every step-`1` intro frame less its records reads `53.7..54.9` hblanks.
Which records still draw is the seeder's delays: a record starts on the first clock past `delay / 60` and retires `64` clock units later, and the completion arm runs on the first frame whose clock is past `DAT_801D2458` (`slt` at `0x801CF8C8`), clock `133` on the shatter's step-`1` tail.
Replayed off the seeder's stream word (`0xF811322C`), the kernel's walk draws `35` records at clock `133`, the interpreter's count, and on retail's own clock sequence its last dozen frames' counts match as well. Grade `disassembly` + `capture`.

The engine prices the frame as the attach (`frame_clock::battle_bundle_attach_cost`, the copied bytes of each battle bundle pinned against the disc) plus the intro's own work: for the shatter its base, its records at the emitter's cost and the vblank interrupt the frame spans (`frame_clock::shatter_completion_work`, the drawn count from `battle_intro_tiles::shatter_live_at_completion` off `BattleState::intro_rand_state`), for the spin-up a capture constant (`frame_clock::intro_completion_work`). It opens the sweep on the step the frame reads (`World::seat_opening_first_step`):

| Entry | Intro style | Bundle | Retail frame | Engine price | First step |
|---|---|---|---|---|---|
| `rim_elm_queen_bee_battle` | tile shatter, sub-style `2` (`96` records) | `0x36F + 4` | `437` | `394` | `2` |
| `vozz_genesis_tree_songi` | spin-up | `0x370` | the clamp | `753` | `4` |
| `noaru_field_card_walk` (random fight) | tile shatter, sub-style `0` (`35` records) | `0x36F` | `233` | `236` | `1` |
| `karisto_fight` (random fight) | tile shatter | `0x36F` | `237`, `238` | by its records | `1` |
| a `map01` random fight | tile shatter | `0x36F` | `239` | by its records | `1` |

With the step and the three parts in, the Queen Bee's `--rand-callers` recording draws site for site from the species order (vsync `233`) through the round start (`545`) and its first round's picks to vsync `615` (`167` draws, `9` with the parts lowered), where a later, unrelated draw parts; the walk film's rand ratchet reads `8` of `10` (`4`). The `noaru` fight deals its five discards, the loader's five words and the round start's three initiative rolls to retail's sites, in retail's order. The opening's passes are priced by `World::stage_pass_frame_cost`, and the passes from the loader to the round start match retail's count on all three. Grade `disassembly` + `capture`.

What is left moves no step:

- The Queen Bee's completion frame reads `43` hblanks over its price (`437` against `394`), and most of it is one interrupt. A PCSX-Redux profile (`autorun_field_frame_profile.lua` on `FUN_801CF5BC`, `FUN_801D0D24`, `FUN_8001E54C` and `FUN_80026478`) puts `39.8` hblanks of that frame in the exception handler, `37.3` of them in one vblank: the first after the attach, whose sequencer tick plays the new score's opening events, where an ordinary vblank takes `12` and a shatter frame under `263` takes none. The attach itself is `223.7` of its own work against `220` priced, and the shatter `163` beside `9` for the frame around it. The step holds either way: `394` and `437` both read `2`. Grade `capture`.
- The spin-up's work is measured, not priced: `575` (Songi alone, whose frame clamps). So are the scatter's (`464`, `512` and `589` by sub-style), the curtain's (`202`) and the swirl's (the ring's clamp), on one walked `map03` fight whose init was handed another first monster: they open the fight on steps `3`, `2` and `4`. Grade `capture` (poked input).
- A shatter fight whose records keep the frame past the `0xF0` rung opens on step `2`, as retail's would: sub-style `0`'s delays run to `rand() % 5000`, so a fight with many late-starting records draws more than the walked fights' `35`. Sub-style `1` (`rand() % 4000`) retires every record by clock `131` and prices `71` with the attach beside it.
- The Queen Bee's sound set is `4`: its ambush record, `town0c` `P1[21]`, runs `35 04 00 07` (op `0x35` sub-op `7`, the set's only script writer, `0x801E01DC..0x801E0208`) and then `50 00` and `3E FF 03`, and the intro's phase 2 reads the set after it. The library's in-battle `battle_town01_queen_bee_strike` holds `0` because it is another path to the same monsters: a `town01` region row the battle harvest forced (`autorun_battle_harvest.lua` `LEGAIA_WANT`), on which no record ran after the scene entry zeroed the set (`0x8003B4F8`). Grade `disassembly`.
- `vozz_genesis_tree_songi` draws site for site from the trigger through its round start: an op-`3E` entry stores mode `8` on the frame after its arm, as a walked roll does, since the arm only points the SYSTEM entity at the row and the entity SM's state-`1` arm stores the mode (`0x801DA724`), and the field walks its lists on that frame (the Genesis tree's ambient emitter draws its `84` words at vsync `1852..1854`). The engine takes that lead for an op-`3E` entry and runs the field's lists through it (`EncounterState::scripted_store_lead`, `World::battle_intro_owns_frame`). Grade `disassembly` + `capture`.
- With the load pauses kept the fight stands on the battle load as retail's does, `37` vsyncs ahead of the first pass and `95` to `125` inside the stage loader's ([the battle load](#the-battle-load)), within `5` vsyncs of six filmed entries. The party's assembly is a count of its members, not a decode of their own files. Grade `capture`.

The spin-up's completion frame is its emitter's walk. `FUN_801D0370` builds a packet and its rotation for every one of its `0x488` records each frame (`slti v0,s8,0x488` at `0x801D077C`) and tests the colour word's top byte only after (`0x801D052C..0x801D0534`); an expired record skips the projection, a live one runs `FUN_8005BAC8` and links. A moving record's colour falls `0x50505` a frame (`0x801D0564..0x801D0570`) and expires on its twenty-sixth, so at the step-`3` pace its own frames keep most of the grid still draws when the clock passes `DAT_801D2458`.
On PCSX-Redux (`autorun_field_frame_profile.lua` through `vozz_genesis_tree_songi`'s trigger, recordings in `captures/film-retail/_w76-s4c/`) the walk costs `394..482` hblanks a frame and `413.5` on the completion frame, beside the attach's `179.7` and about `157` for the rest of the frame driver's work, which is the `575` the engine prices the spin-up's work at. The retail interpreter run on the seeder's own grid at that pace (`intro_particles::the_spin_up_walk_prices_its_completion_frame`) reads the same rise and fall and `431..433` on the completion frame over four seeds, about a third of the records expired: the walk does not move with the fight's draws, so one constant prices it. Grade `disassembly` + `capture`.

### The battle-entry fade

Every fight comes up through a full-screen fade, and it is not the
transition's. Battle init `FUN_80055B6C` spawns a fade actor holding the
screen (`0x80055F2C..0x80055F8C`: duration `1`, `0xFF` held, hold `-1`,
id `1`) and keeps its pointer at `gp+0xA28` (`0x8007BD40`). On the frame
driver's stage-load pass (counter `>= 0x84`, above) the driver kills it
(`lw v0,0xa28(gp)` / `ori v1,v1,0x8` at `0x80046F50..0x80046F64`) and the
stage loader spawns its replacement (`0x80051C98..0x80051D2C`): a `0x14`-frame
ramp from `0xFF` to `0`, hold `1`, id `1`.

Both templates take their kind from `_DAT_8007B8FC`: `1` when it is set,
else `2`. The intro overlay's init stores it beside each style's seeder
(jump table `0x801CE840`): set on the spin-up and swirl arms and on the
scatter arm when `DAT_801D2464 >= 2` (`0x801CF114`), cleared on the others
(`0x801CED70`, `0x801CEFE8`) - exactly the styles whose
[tail ramp](cutscene.md#the-fades-second-argument-is-a-blend-mode-not-a-depth)
is additive. Kind `1` is `B + F` and kind `2` `B - F`, so a fight after a
white-out holds white and fades in from white, and every other fight does
the same from black. The loader clears the word after its spawn
(`0x80051D44`).

The new fade first ticks on the pass after its spawn. Both PCSX-Redux openings
(`gaza2_card_battle_init` at frame step `3`, `cort_evolved_card_battle_init`
at `2`) hold the block 18 units into its ramp at counter `0x97` - level `25`
in RAM, `102` and `76` on the displayed frame two passes older - which is the
passes from `0x85` alone, six on a step of `3` and nine on a step of `2`: the
loader's own pass leaves the counter at `0x85` and the fade unstepped.

Port: `World::battle_entry_fade_draw`, which `World::screen_fade_draws` leads
with, so both hosts draw it. The held fade is the stage load still pending;
the loader's ramp is `BattleState::entry_fade`, spawned in
`World::run_battle_stage_load` and stepped with the other fade actors from the next pass.
`legaia_render_kernels::battle_intro_styles::intro_leaves_white` is the
`_DAT_8007B8FC` store, latched when the transition resolves its style.

The same loader pass hides the evolved Cort: for formation `0xB5` it blanks
actor-table slot 3 (`0x801C937C`), colour word `+0x04 = 0` and
`+0x21C = 0xFF` (`0x80051990..0x800519BC`), the hide
[PROT 0968](battle-command-flow.md#what-the-two-boss-stage-modules-do-overlays-968--969)'s phase 1 lifts.

### Menu framings (cases 9, 0, 1, 3)

"A battle menu is open" does not select the close-up. The menu driver
`FUN_801D388C` arms both cases: `0x801D475C` / `0x801D53B8` pass `a1 = 0`,
`0x801D4908` / `0x801D5688` pass `a1 = 9`, and the battle tick arms case `9`
itself at `0x801D0E98`. The library's battle captures, keyed on the
command-flow byte `ctx[+0x06]`, show which surface takes which:

| `ctx[+0x06]` | Surface | Framing |
|---|---|---|
| `0x1E` | the round's Begin / Run prompt | case 9, both rows in frame |
| `0x28` | the member's command ring | case 0 on the member |
| `0x50` | the member's arts input | case 0, the same pose |
| `0x6E` | the commit confirm | case 9 again, after the submenu-exit swing |

**Case 9 follows the formation.** `FUN_801D0748` re-arms it per tick, so
`max(span * 3, 0x800)` and the bounding-box centre are rebuilt from the live
actor table. An attacker walks most of the way to its target during the
approach, collapsing the span onto the `0x800` floor; the depth has to recover
when it walks back.

**Case 0 is the member's.** The captures span Vahn, Noa, Gala and two Delilas
fighters on seats 0, 1 and 2, each on its own per-character height (`1152`,
`960`, `1408`) and its own seat as focus. The close-up holds from the ring
through the pickers it opens (the item and magic windows `0x3C` / `0x46`). A
commit lands on the next member's ring (`0x28`) or on the confirm (`0x6E`),
never on the round prompt, so between two members the camera stays in case 0.
The menu driver re-arms it with `a0 = ctx[+0x13]`, the member now commanding
(`lbu a0,0x2(s4)` with `s4 = ctx + 0x11`, at `0x801D4758` and `0x801D53B4`).
Port: `battle_cam_inputs`'s `member_surface_open` keys the phase on the ring
session as well as the submenu sessions, and `BattleCamera::set_actor` re-arms
the close-up when the actor changes under it. The item window carries no member
of its own and frames the member whose ring opened it.

**The target cursor is cases 1 and 3.** The menu driver re-arms `FUN_801D5854`
on every cursor step against the cursor's scope. The Attack command's
cursor steps `0x0C` / `0x2D` / `0x30` (the arts entry's confirm, the prompt's
`Auto`, and the ring's Attack arm under the `Automatic` option) jump to `0x801D43C0`, case `1` on
the commanding member. The `Auto | Command` prompt `0x78` itself is case 0:
its opening step `0x2A` (`0x801D3980`) and the arts entry's cancel `0x2F`
take the shared tail without a framing call, leaving the ring's close-up, and
the cursor's cancel `0x2E` (`0x801D4758`) re-arms case 0 on the member
(step table `0x801CE880`; `arts_input_start_gala_nail`). The item /
magic cursor steps switch on their scope argument: one enemy takes case `1`,
one party member case `3` on that member (`lbu a0,0x1dd` at `0x801D43F0`), and
a whole side cases `4` / `5`, which leave the framing as it stands.

Run step by step off the disc in the retail-exec interpreter, with every call but
`FUN_801D5854` stubbed, the driver's fifty steps arm these framings (`m` = the
commanding member `ctx[+0x13]`, `t` = its cursor target `actor[m][+0x1DD]`):

| Steps | Framing |
|---|---|
| `0x00`, `0x02`, `0x20`, `0x22`, `0x23` | case 9 (selector `0`) |
| `0x01`, `0x0E..=0x11`, `0x13`, `0x15`, `0x17`, `0x1A`, `0x1C`, `0x1E`, `0x21`, `0x26`, `0x2E`, `0x31` | case 0 on `m` |
| `0x0C`, `0x0D`, `0x14`, `0x2D`, `0x30` | case 1 on `m` |
| `0x18` | case 3 on `t` |
| `0x12`, `0x16`, `0x1D` | by scope: `0` case 1 on `m`, `1` case 4, `2` case 3 on `t`, `3` case 5, past it none |
| `0x19`, `0x1B`, `0x1F` | by scope: `0` case 1 on `m`, `1` case 3 on `t`, `2` case 4, `3` case 5, past it none |
| `0x03..=0x0B`, `0x24`, `0x25`, `0x27..=0x2C`, `0x2F` | none |

The two scope-switched groups read the scope's `1` and `2` the other way round.

- Case 1 (`0x801D5A6C..0x801D5B04`) takes its bearing from the cursor's target
  to the camera's current focus word `-_DAT_80089118/20`. With the target dead
  ahead on the seat axis that is yaw `0` - the "submenu exit" swing in the
  trace table.
- Case 3 (`0x801D5BD4..0x801D5C54`) is case 0 turned onto the ally: `TR.x = 0`,
  yaw base `0x900`.

Port: `BattleCamPhase::TargetEnemy` / `TargetAlly` over
`battle_cam_script::CursorFraming`, filled by `engine-core::battle_cam_inputs`
from the live picker for both hosts. No library save state is parked on the
cursor, so this framing rests on the disassembly and the trace's swing pose.

### The action framing (case 6)

The action SM arms case 6 before anything else in states `0x0C`,
`0x14`..`0x19`, `0x32`, `0x37`, `0x3C`..`0x40`, `0x46` and `0x47`. Because it
is re-armed every pass, the framing chases the actor: `0x14` stages the
approach walk and `0x19` runs it, and a party member crosses most of the gap to
its target before the swing. (At the close-up depth `prescale(0x500)` = 2048 a
focus pinned to the vacated seat would frame bare ground.)

Case 6 forks on `DAT_8007BD71 == 0xFE && slot < 3`
(`0x801D5CEC..0x801D5CFC`). `DAT_8007BD71` is the **battle-end signal**
([battle-action.md](battle-action.md#state-table)): the `0x5A` wipe scans and
the `0x66` escape teardown raise `0xFE`, SCUS `0x80056014` zeroes it at battle
init, and it reads `0xFF` for the whole of a running fight. Twelve battle save
states (five Begin/Run prompts, two mid-strike frames, three mid-approach
parks, the arts-input close-up and the tutorial open) all carry `0xFF`.

**In-fight arm (`0x801D64C4`)** - every action, party or monster, while a fight
runs. It frames the live position `actor[+0x34/+0x38]` with the focus height
left at the stage floor, on the case-table pose. The style byte `ctx[+0xD]`
selects three tweaks, and character id `4` overrides the whole translation.
Three PCSX-Redux captures parked in `ctx[7] == 0x19` with Gaza acting pin it
byte-exact: `TR (0, 1280, 5324)` from `ctx[+0x6D0] = 0xD00`, the focus trio the
negated `+0x34/+0x38` pair, the `ctx[+0xD] == 2` capture at pitch `0x80` over
`TR.y = 0x400`, and the live yaw eight units behind the counter.

**Battle-over arm (`0x801D5CFC`)** - the end-of-battle framing. It frames from
behind the actor (`yaw = 0x800 − actor[+0x46]`) at a height of
`−5 × actor[+0x3E]`, floored at `0x280`, with a quarter of the shortfall added
to the pitch so the camera tilts down instead of sinking (`0x801D6494`).
Between the base pose and that floor runs a per-character script dispatched at
`0x801D5D50` (`0x801D5DAC` / `0x801D5FC0` / `0x801D61E8` / `0x801D6440`,
rejoining at `0x801D645C`), which reads `actor[+0x1DB]` over the win-pose band
`0x11..=0x18` (bias `-0x11`, bound `8`). The port carries it behind
`ActionFraming::battle_over`, raised only by the battle-end sequence
([the victory camera](battle-round-loop.md#the-victory-camera)). `0xFE` is not
the in-battle state; see
[re-do-not-re-walk.md](../reference/re-do-not-re-walk.md#the-case-6-party-arm-is-the-battle-over-framing).

**The yaw counter `ctx[+0x6DA]` is a per-action ladder:**

| Event | Value | Code |
|---|---|---|
| `0x00` round-begin arm | `0` | `0x801E2B40` |
| `0x0C` seed arm | `0x800` | `0x801E2CF8` |
| seed's Attack branch entering `0x14` | `0x200` | `0x801E2F20` |
| party attacker's first swing-clip commit | `(rand() % 2) × 0x800 + 0x280`, and `ctx[+0xD] = 0` | `FUN_8004E13C` `0x8004E288..0x8004E2B4` |
| every SM pass | `+= max(1, 4 × frame_step / 3)` | `0x801E29E4..0x801E2A24` |

The swing-clip re-seed is reached from the anim commit `FUN_8004AD80` at
`0x8004BE28`, gated on the clip header byte `+0x87 == 2`, the previous commit's
not being `2`, and `ctx[+0x13] < 3`. So a monster's melee is filmed from the
`0x200` base and a party member's from `0x280` or `0xA80` - a three-quarter
view with both combatants in frame - while a spell or item keeps the seed's
`0x800`. The drift is about one unit per display frame; the
`battle_melee_hit_spark` capture reads `0x298`, `0x280` plus 24 frames.

A cast module's arm is inside the switch too: its framing calls read the pass's
drifted counter (`BattleCamera::action_yaw_in_pass`), and a word it stores stands
that pass undrifted (`store_action_yaw_in_pass`). Read a drift short, the walk-in
of Koru's three casts eased its yaw two units off wherever the gap was a multiple
of `12`.

The prologue's drift runs ahead of the state switch, so a rung an arm stores
overwrites its own pass's drift: the pass that runs `0x0C` ends on `0x800`
exactly, and the next pass adds the first drift. Every enemy cast film reads
`2048` on its `0x28` frames; a rung stored on the edge into `0x0C` and drifted
after reads `2052` there. Where a framing's endpoint sits a half turn from the
live yaw, those units pick the arc. Zeto's Poisonous Bubbles opens its `0x29`
turn at yaw `1205` with the endpoint `0x800 + 2 - facing`, `0x800` away, and the
tween builder adds the full turn only past `0x800` (`build_camera_angle_tween`),
so retail turns the positive way. The `2` is the `0x28` pass's drift at step
`2`: the garmel fight's frames cost about `355` hblanks there, under the
full-party rows of [the frame step](#the-frame-step), and a pass at step `3`
adds `4` and turns the camera the other way.

Port: `BattleCamera::observe_action_state` applies the state-edge rungs. It
sees the state the newest pass ran (`World::battle_camera_state`), so a store
of that pass's own arm (round begin, the seed) lands after the pass's drift
(`pending_yaw_seed`), and the Attack entry's `0x200`, which the earlier `0x0C`
pass stored, lands before it. The
swing-clip re-seed is drawn by the world at the clip commit
(`crates/engine-core/src/world/actors/battle_anim.rs`, which also zeroes
`battle_ctx.camera_variant`) and applied by
`BattleCamera::observe_swing_reseed`. Both hosts get the style byte through
`battle_cam_inputs::battle_action_framing`, which reads
`World::battle_ctx.camera_variant` into `ActionFraming::style`. The action SM
writes the byte at its seed and narrows it per category arm, per
[`ctx[+0xD]`](battle-action.md#ctx0xd---the-per-action-camera-angle-variant).

### Post-strike shots (cases 7 and 8)

**Case 7** is the only framing that orbits both combatants. Its base
(`0x801D65DC..0x801D6694`) is the case-6 pose with the focus at the midpoint of
the acting actor and its target (`actor[+0x1DD]` through the actor table
`0x801C9370`), each component `(a + b) >> 1` and negated. Then:

- the shared `ctx[+0xD]` style fork: `1` / `3` add half a turn, `2` / `3` drop
  `TR.y` to `0x400` and tilt the pitch by `0x80`;
- a **one-way** yaw unwrap at `0x801D6700`: `yaw = (yaw - 0x700) & 0xFFF`, plus
  a full turn when that lands below the live `_DAT_8007B792`, so the swing
  never takes the short arc back;
- a pull-in at `0x801D6780` (pitch levelled, `TR.y += 0x40`, `TR.z = 3z/5`),
  gated on `_DAT_800846C0 == 0` and then per seat: a party member on the art
  slot `+0x1D9 == 0x11`, a monster on `ctx[+0x243]`, the solo byte `+0x87` of
  its committed clip (`0x801D6738..0x801D6778`). The commit stores that byte
  after its pass's arm, so the pull-in opens one pass later. The latch stands
  until `FUN_801E93C8` clears it, which the strike band's tail runs on nearly
  every pass and which a monster's `+0x87` holds shut for as long as its seat
  sits on that clip (`0x801E9458..0x801E94A4`). The arm reads the latch before
  that tail runs (`jal 0x801D5854` inside the state body, the tail at
  `0x801E5F64`), so the pass whose tail drops it still frames pulled in and the
  release opens a pass later. The port's camera runs after the whole pass, so
  the SM keeps the byte its strike arm read (`BattleActionCtx::strike_arm_latch`)
  and case 7 tests that copy. Read live, a monster's two-shot let go of the
  pull-in a pass early on every strike film that pulls in: TR z `3440` on
  `chitei2_kemaro_lv2_strike`'s first `0x20` pass where retail holds `2948`, and
  Gi Delilas' `0x1E` release `3561` against `3066`. Grade `disassembly` for the
  order, `capture` for the films.

**Case 8** is the same shape aimed at the target alone: an extra `-0x100` on
the yaw base, `focus.y` forced to the stage floor, a `-0x600` unwrap, and a
focus fork that falls back to the acting actor when `actor[+0x1DD] >= 8` or the
target's node is dead (`0x801D6870`). The focus fork tests the target's node
word `+0x4` (`0x801D682C`), not its HP, so a target killed but still drawn
stays framed. Both cases read the body pair `+0x3C` / `+0x40` for X / Z (the
live `+0x36` for case 7's Y), not the live pair case 6 reads.

**Which states arm them** is `FUN_801E295C`'s own fork:

| State | Entry | Case |
|---|---|---|
| `0x1E` strike loop | `0x801E35F0` | `7` every pass (`li a1,0x7` at `0x801E36EC`) |
| `0x1F` recovery wait | `0x801E3A88` | `7`; `8` when the target's anim `+0x1D9` is its knockdown `+0x1F1` or non-zero get-up `+0x1F2` |
| `0x20` return | `0x801E54EC`, fork `0x801E5660..0x801E56C0` | as `0x1F`; also `8` when a party slot faces a target in a death clip (anim `7` / `8`) |
| `0x52` / `0xFD` | `0x801E5F74` | `8` unconditionally |

States `0x1E` and `0x1F` arm the framing before they re-face the attacker
(`jal 0x801D5854` at `0x801E36E8` / `0x801E3AC8`, the new heading stored at
`0x801E371C` / `0x801E3AFC`), so the case-7 / case-8 yaw, and the per-art
attack camera's seed in the same call, subtract the heading the pass before
stored. The port ticks its camera after the action SM, so the SM keeps that
heading as `BattleActor::strike_arm_facing` and the camera inputs read it for
the acting seat while the camera frames `0x1E` / `0x1F`
(`ropeway_party_gala_flying_knee_mid`: `camera` `.985`, `image` `.952`;
without the kept heading, `.981` and `.910`).
The approach poll `0x19` has the same order: its case 6 (`jal 0x801D5854` at
`0x801E3560`) precedes the re-face (`sh v0,0x46(s3)` at `0x801E3588`) and the
range poll that stores `0x1E`. On the arrival pass the camera therefore frames
on the walk's heading, not the turn onto the target the pass then makes, and
the port keeps that heading the same way while it frames `0x19` and the
arrival's `0x1E`. `battle_nilboa_lu_delilas_strike` arms yaw `564` on counter
`564` over the walk's `2048` where the RAM holds `2080` (`camera` `1.000`,
`.992` without the kept heading), with `battle_cave01_theeder_strike` and
`battle_jou_slippery_forced_strike` (`1.000`, against `.998` / `.993`).

Put together, case 7's yaw endpoint is `ctx[+0x6DA] + 0x900 - heading`, half a
turn on for an odd style, where `heading` is what the pass before stored. PCSX-Redux
films of three party strikes read it exactly on every pass: Gala's chain on the
jou stage arms `2821` on counter `646` over a stored `129` while the pass stores
`157`, Vahn's on `3185` over `3857`, and the stored heading is the bearing from
the attacker's live pair onto the target's body pair on that pass. A strike's
re-face turns the attacker up to `28` units a pass (Gala's swing, the target
knocked back), so the endpoint moves by the counter's drift plus that turn
between two arms. Grade `capture`.

The pass on which `0x20` lets go arms nothing: it stores `0x50` (`0x801E5590`)
and jumps to the state tail at `0x801E5F64` before the fork, so the walker steps
the increments the last held pass armed, and case 8 is armed by the Done arm a
pass later. An Attack's Done band therefore opens with one un-re-armed step of
whatever the last held pass armed between the two framings.

The fork reads the target's clip inside the state arm, ahead of the pass's node
ticks, so the last held pass sees the get-up still playing and arms case 8 even
when that pass's anim tick ends it. Read after the tick, the last held
pass arms case 7, the exit pass steps case 7's increments, and the Done band's
live-target arm (a monster not animating keeps the live `TR.y` and pitch) holds
the stepped height for the rest of the band: `battle_garmel_party_vahn_hyper_elbow_mid`
stands at `TR.y 832`, `TR.z 3809` on the Done arm's pass where retail's film holds
`768` / `3440` throughout. The SM pass records the two clip tests as it leaves
the target (`BattleState::sm_ran_target_clip`), and `battle_done_band` reads them
for the seat that pass ran on, on retail's cadence. Over the arts films the Done
band's camera reads retail's to the unit, and the films read Sonic Javelin
`.881` (`.832` with the clip read after the tick), Hyper Elbow `.852` (`.820`), Lizard Tail `.909` (`.882`), Noa's
chain `.886` (`.874`). Grade `capture`: the films' target clip
and camera rows, beside the same read order the cast driver's case `0xA` shows
([the clip clock](#the-cast-drivers-clip-clock)).

That pass is also the one on which the change that ended the return happened:
the target's get-up finished, or its defeat fade reached black (the `0x20`
arm's own exit test reads the node's colour word, `0x801E5530..0x801E5544`).
The engine's camera reads the target after the pass's anim and tint ticks, so
re-arming there framed the new state a pass early: on the Flying Knee that
kills the Killer Bee, the stand-off arm for the gone node pulled the pitch from
`84` to `63` on the exit pass, where retail's film holds `84` and moves on the
Done arm's pass. The port holds the framing for that pass
(`BattleCamInputs::return_exit_pass`, `BattleCamera::observe_return_exit_pass`:
the newest pass ran `0x20` and stored `0x50`), stepping only the tween that
stands. Over the party-strike films the Done band's first pair reads `.980`
with the hold against `.668` without (Gala's Flying Knee), `.824` against `.677` (Vahn's chain) and `.729`
against `.713` (Noa's Lizard Tail). Grade `disassembly` for the exit pass, `capture`
for the films.

The Spirit / Item band's exit frames the patient. `0x3F` and `0x40` arm case 6 on the
stacked target (`lw a0,0x20(sp)` at `0x801E40D8` / `0x801E4148`), and `0x40`'s head arms
it on the pass that leaves as well: the exit stores `0x50` (`0x801E4270`) and jumps to the
state tail, so the Done band's case 6 on the caster (`lbu a0,0x2(s5)` at `0x801E5EEC`) is
armed a pass later. The port read the framed seat off the live state byte, which already
reads `0x50` on that pass, and turned to the caster a pass early: on
`ropeway_orb_pre_heal`'s recording steps the Done band's camera ran one pass ahead of
retail's from `0x50` to the band's end. `battle_cam_inputs::spirit_band_framed_slot` keeps
the patient for the pass that ran `0x40` and stored `0x50`. Grade `disassembly` + `capture`.

#### An all-target item frames the group

`0x3F` and `0x40` pass the target byte through unchecked, so an all-ally or all-enemy item
hands `FUN_801D5854` a group code. The routine's guard turns case 6 on an actor `>= 8` into
case 9 (`0x801D58C8..0x801D58F0`), and case 9 sends the codes `8` and `9` to an arm of
their own (`0x801D6EF4..0x801D6F60`):

- the focus is the row's centroid off `FUN_801DCEAC`;
- TR y is `0x300` and raw TR z three times the row's extent (floored at `0x400`);
- pitch is `0x20`, yaw `0x800` less the acting seat's facing;
- the tween runs `0xE` frames, case 9's length, not case 6's `0xC`.

The port is `battle_cam_script::GroupFraming`, held to the retail code by
`the_group_framing_is_retails` in
[`battle_framing.rs`](../../crates/retail-exec/tests/battle_framing.rs). Grade
`disassembly`, with the Healing Bloom film of
[`item.txt`](../../scripts/ci/film-sets/item.txt) as its capture.

`player_steal_skeleton_pre` (`0x1E`) reads case 7's tween targets;
`player_steal_skeleton_banner` (`0x20`, the skeleton on its knockdown at HP
`0`) reads case 8's death re-frame at the ramp cap.

#### Case 8 on a dead target

Case 8's tail from `0x801D69A8` forks on the framed target's live-HP halfword
`+0x14C`. The dead arm (`0x801D6A20`) lands three literals unconditionally at
`0x801D6AF8` - `TR.y = 0x300`, `pitch = 0x140`, `TR.z = ctx[+0x6D0]` - and
zeroes the yaw ladder beside them (`sh zero,0x4(t0)`, `t0 = ctx + 0x6D6`, so
the store is `ctx[+0x6DA]`): a death shot does not inherit the swing's orbit.
It then forks on the target's anchor height `+0x36` (`lh v0,0x36(v0)` at
`0x801D6B38`):

| target `+0x36` | Pose | `ctx[+0x270]` |
|---|---|---|
| `0` (body on the stage floor) | the three literals, unchanged | re-zeroed (`sb zero,0x270(a0)`, `0x801D6B4C`) |
| non-zero (still falling) | `TR.z = ctx[+0x6D0] - 4r`, `TR.y = 0x300 - r`, `pitch = 0x180 - (3r >> 1)` | left to ramp |

`r` is `ctx[+0x270]`, a byte ramp `FUN_801D5854`'s prologue advances beside
`ctx[+0x26E]` on every call: `8 x frame_step` per call, ceiling `0xC8`
(`0x801D5960..0x801D59B8`), no per-action reset, so a fight's second death
reads a ramp already at the cap. At the cap the re-frame is `TR.z - 0x320`,
`TR.y = 0x238`, `pitch = 0x54`: the camera drops, levels off and pushes in on
the falling body, then snaps to the flat pose the frame the body lands.

The lone-monster defeat fork above it (`ctx[+0x287]` / `ctx[+0x288]` /
`_DAT_8007BD0D` at `0x801D6AC8..0x801D6AF0`; `+0x288` is the
[defeat-fade latch](battle-action-helpers.md#ctx0x287-is-the-scripted-fight-flag-and-0x288-is-the-lone-monster-defeat-latch))
sends a scripted fight's lone monster, dying in place, to the same stand-off
arm as a gone node.

The falling arm opens two passes after the death arm, on retail and on the
engine alike. A `--watch` on Thunder Punch's killed target
(`battle_garmel_party_gala_thunder_punch_open`) reads the death arm's
`+0x21C = 2` at `0x8004B66C` inside the knockdown's natural-end commit, the
first sink (`+0x36 = 13`, `0x800504A8`) on the next pass, since
`FUN_80050120` runs ahead of the node ticks in the frame, and the camera's first
falling pose on the pass after that, since the state arm frames ahead of the
sink. The engine's death arm, sink and re-frame land on three consecutive passes
the same way. Where a film opens the ramp a pass early the knockdown ended a pass
early: Thunder Punch's replay kept a step-`4` frame where retail's dropped to `3`
(`into` 124), its knockdown cursor ran `8` ahead, and the clip ended a pass
sooner. Slash Kick's lead is one vsync of pass phase, left by two such step-`4`
frames, and its ramp opens on the pass after the killing hit as retail's does.
Both are the frame step's cost, not the fade's order.

Port: `battle_cam_script::apply_death_reframe`, applied by
`BattleCamera::action_end_pose` whenever the post-action target reads dead; the
ramp is `battle_attack_camera::AttackCamCtx::death_ramp`, and the lone-defeat
fork is `PostActionTarget::lone_defeat`.

#### Case 8 on a live target (`0x801D6BFC`)

A target still standing takes a re-aim sized by how it stands:

| Target | `TR.z` (raw) | `TR.y` | Floor |
|---|---|---|---|
| party seat, animating (`+0x1D9 != 0`) | `0x600` | `-4y` level, `-7y/2` tilted | `0x280` |
| party seat, idle | `0x600` | `height[char] - 0x140` level, `- 0xC0` tilted | `0x280` |
| monster, animating (or `_DAT_8007BD84` set) | by formation id: `0xB4` `9z/10`, `0xA2` / `0xA7` `z`, `0x1F..=0x21` `8z/10`, else `7z/10` | `-7y/2` level, `-3y` tilted | `0x300` |
| monster, idle | as above | the live camera's `TR.y` and pitch, held | - |

`y` is the target's display height `+0x3E`, `z` is `ctx[+0x6D0]`, "tilted" is a
non-zero staged pitch (the style-2/3 tweak), and a floor raises `TR.y` to
itself while adding a quarter of the shortfall to the pitch. The
`battle_melee_hit_spark` capture (a swing on a monster held on its knockdown)
reads tween target `TR.z` `prescale(0x866)` = `3440` exactly and `TR.y` within
a few units of `-7y/2`.

Port: `battle_cam_script::apply_live_target_reframe`; `recover_framing` /
`action_end_framing` are the two cases, armed by the `Recover` / `ActionEnd`
phases, and `post_strike_phase` runs the fork on `World::battle_on_knockdown` /
`battle_current_anim`.

<a id="a-modules-call-into-case-8"></a>

**A module's call into case 8.** A cast module's settle arm calls
`FUN_801D5854(ctx[+0x13], 8)` on every pass (Water Column's arm 7, `jal` at `0x801F7614`).
Each call builds the table over case 8's `0xC` display frames, `ceil(|gap| / 12)` a frame,
and the walker `FUN_8002149C` adds `increment * step` a pass: a step-`4` pass covers
`4 * ceil(gap / 12)`, not the `ceil(gap / 3)` of a glide over three passes.
`vozz_gizam_water_column` reads TR z increments `615`, `410`, `273` on gaps of `7373`, `4913`,
`3273`. The action SM's prologue drifts `ctx[+0x6DA]` ahead of the state switch that calls the
module, so the table's yaw endpoint is built on the pass's own counter (`2219` on the pass the
counter stands at `2699`). Port: `BattleCamera::arm_module_end_frame`, on the module shots'
walker and built again on the camera step, after the pass's drift. Grade `disassembly` +
`capture`.

### The Done band (`0x50..=0x52`)

The `0x50` arm seeds a tail timer `ctx[+0x6D8] = 0x3C` and leaves for `0x5A`
when the frame step drives it negative, so the per-action framing survives ~60
display frames past the strike. A non-zero `ctx[+0x15]` raises the seed to
`0x96` (150 frames) at `0x801E5F2C..0x801E5F3C`.

The framing forks on the action category, in the `0x50` arm
(`0x801E5E90..0x801E5EF4`) and identically in the `0x51` arm
(`0x801E5FC0..0x801E6018`):

| Condition | Framing |
|---|---|
| `actor[+0x1DE] == 5` (Run) | no framing call; the yaw orbit runs |
| `actor[+0x1DE] == 3` (Attack) | case `8` (`li a1,0x8`) |
| the target is a party seat whose live HP `+0x14C` is zero | case `8` |
| everything else | case `6` (`li a1,0x6`) |

The seat test reads the spill `sp+0x20`, which the prologue fills from
`lbu t2,0x1dd(s3)` (`0x801E29B0`): the **target** index, beside `s8`, the
target actor - not the acting seat `ctx[+0x13]`. A party caster whose spell
killed a monster therefore keeps case 6 on itself through the tail
(`shiny_refactor_gimard_levelup`: target slot `3` at `0` HP, step-table
endpoints case 6's; a patched-disc capture - the `shiny-seru` build also
rewrites PROT 0898 - so it illustrates the disassembly's reading rather than
grounding it). `zora_glare_petrify_post` (`ctx[7] == 0x51` after a
monster's spell) reads pitch `0`, `TR (0, 1275, 4820)` - one tween step short
of case 6's `(0, 0x500, prescale(0xC00) = 4915)` - with the focus on the
caster's own seat and the yaw `ctx[+0x6DA] − actor[+0x46]`.

The other bands, for reference: the setup band (`0x00`, `0x0A`, `0x0B`) arms
nothing and runs the orbit over the last framing; the Run band (`0x64..=0x67`) arms case `9` plus the orbit.

Port: `battle_cam_script::done_band_phase` over `DoneBandInputs`, which both
hosts fill from the acting actor; the Done band films per category and the tail
is bounded by the same `0x3C`-frame timer. Note the far framing at a collapsed
formation's `0x800` floor (`z = 3276`) is a closer shot than the in-fight arm's
`4915`. Guards: `the_done_band_owns_the_action_framing_until_end_of_action`,
`a_monster_spell_done_tail_reads_the_zora_capture` and
`a_real_turn_films_its_done_tail_and_hands_back_at_end_of_action`.

### The per-art attack camera (`FUN_801D71B8`)

`FUN_801D71B8` is an override, not part of case 6. Its only call site is
`FUN_801D5854`'s shared tail (`0x801D7180`), after whichever case has handed
its pose to the tween builder, gated on `_DAT_800846C0 != 2` and the acting
actor's `+0x1DD < 8` (`0x801D7138..0x801D7178`). It therefore overrides cases 7
and 8 as well as case 6, which matters because the strike loop, where most art
swings are filmed, is case 7. Its first test is the target's live HP
(`0x801D71E8..0x801D7208`), so a death re-frame is never overridden.

The routine seeds a **fresh** pose from the actor - pitch `0`, yaw
`−actor[+0x46]`, `TR = (0, 0x400, 0x400)` (`0x600` height for character `3`),
look-at the negated actor position - runs a per-character / per-art arm over
the second band `0x1A..=0x2D`, and calls the same tween builder again with a
much shorter duration (`1`, `3` or `6` display frames). The last call owns the
step table that frame. An art id with no arm returns without arming anything,
and the case's framing stands. Both the seed depth and the arms' folds make the
swing close-up tighter than case 6's `0x500`, ramping as `ctx[+0x26E]` climbs.

The arm offsets come from the disc table
[`battle-attack-camera-table.md`](../formats/battle-attack-camera-table.md),
whose two columns are a per-action coin flip rather than two swing phases; that
page carries the row map, the ramp counters and the `actor[+0x1DB]` id space.

Port: `battle_attack_camera` runs the thirteen arm bodies and owns the ramp
quartet; `battle_cam_script`'s Action phase steps the live pose toward whatever
the arms produce, each frame, on the arm's own duration. Both hosts feed it the
same three per-actor channels: `actor[+0x1DB]` as `BattleActor::latched_anim`,
`actor[+0x21B]` (the clip's loop counter: the Hyper Art arms fork their shots on the
loops still to run, read off the animation player's window budget), and `actor[+0x22C][+0x68]` as the battle
animation player's cursor in retail's own sixteenths, sub-keyframe bits included
(`cursor_sixteenths`). The cast driver's case `0xA` reads the same word
([below](#the-cast-drivers-clip-clock)).

### The cast driver's clip clock

`FUN_801DC0A0`'s case `0xA` aims its yaw at `node[+0x68] * 2 + 0x700 - facing`
(`0x801DC8B8..0x801DC8CC`) on every pass of the magic band, so the endpoint climbs
with the clip: `24` units a pass at the usual cursor step of `12`. The arm reads the
word before the pass's anim tick, so a table holds the cursor of the ring's slot `1`,
one step behind the live word. `battle_noaru_slippery_v2_poisonous_breath_mid_cast`
holds endpoint `3368` under cursor `72`, and `3368` is `60 * 2 + 0x700 - 2640`.
Rounding the cursor down to a keyframe aims up to `30` units short
(`battle_rugi_slippery_poisonous_breath_mid_cast`).

The driver's shots are re-armed like every other framing: each pass of the magic
band rebuilds the table from the live pose, and the walker adds
`ceil(gap / frames) * frame_step` a pass, clamping on the endpoint. So a six-frame
shot covers two thirds of its gap on a step-`4` pass, not all of it, and a group
shot that takes over from case `0xA` walks in over several passes.
Caruban's Fire Breath on a full party shows it: case `0xA` hands on to the group
shot `0xB` on the first hit, on step `4`, and retail's table reads yaw `26` and TR z
`825` a vsync over gaps of `156` and `4950`, the camera landing four passes later
(`battle_rugi_caruban_2_fire_breath_mid_cast`'s film). Port:
`BattleCamera`'s magic-band arm steps the shot as a `Glide::chase`; stepped as a
glide over `frames / step` passes, the step-`4` pass halved six frames to one step
and cut straight to the group shot.

### The Battle Camera option

The options screen's Battle Camera row (Close / Normal / Far, config word
`_DAT_800846C0`, [field-menu](field-menu.md)) is not a distance. Retail reads
it in four places, each making the action shots calmer as it rises:

| Site | Close (`0`) | Normal (`1`) | Far (`2`) |
|---|---|---|---|
| action SM prologue `0x801E29D4`: `ctx[+0x6DA]` drift and the setup-band orbit | run | run | skipped |
| case 7 pull-in `0x801D6724` | allowed | - | - |
| case 8 `0x801D6958..0x801D69EC`: yaw | built | built | the live `_DAT_8007B792` |
| case 8's dead- / live-target arms | run | skipped | skipped |
| case 8 yaw at the battle-over signal | built | live `_DAT_8007B792` + `4 * step / 3` | live |
| `FUN_801D71B8` call `0x801D7138` | run | run | skipped |

Case 8 keeps its arms on Normal / Far in a scripted fight (`ctx[+0x287]`) once
the results phase word `_DAT_8007BD2C` is non-zero. A scripted fight off Close
also takes the tail at `0x801D6E84`: at the battle-over signal the shot holds
the live pitch and height over the fixed depth `0x600`.

Port: `World::toggles.battle_camera`, pushed by `engine-core::options::apply_to_world`
on both hosts and read through `BattleCamera::set_camera_option`. One part is
not carried: the skipped setup-band orbit store (the port runs one orbit for
both of retail's writers).

<a id="the-battle-frame-step-is-the-frames-own-cost"></a>

### The frame step

Every per-frame battle path - the camera walker `FUN_8002149C`, the effect
waits, the root-motion term - scales by the frame step `DAT_1F800393`. The
frame driver `FUN_80016B6C` rebuilds that byte every frame from what the frame
cost:

1. The newest frame time (`FUN_800173BC`'s `VSync(1)` hblank count) goes into a
   sixteen-entry ring at `0x80084098`, index `gp+0x440`, clamped to `0x2BC` at
   `0x2D0` or more (`0x80017098..0x800170CC`).
2. The step is the ring's maximum against `0xF1` / `0x1FF` / `0x2D1` - `1` /
   `2` / `3`, else `4` (`0x80017108..0x8001715C`). A frame of `0x2D0` hblanks or
   more is compared **raw**, not as the clamp it stored (`slti v0,a2,0x2d0` /
   `move s0,a2` at `0x800170F8..0x80017104`): raw `0x2D0` reads step `3`, `0x2D1`
   and up step `4`.
3. It is raised to the floor `0x8007B9D8` (`0x80017170..0x80017198`).
4. The frame then waits on `VSync(n)` with the step the frame **before** stored
   (`0x1F800392`; `0` for one vsync while that is under `2`), and only then copies
   the new step there (`0x8001719C..0x800171D8`). A frame therefore spans the step
   its own logic ran on.

Only mode word `gp+0x4CE == 0x10` measures: any other value stores step `1`,
with the cost still pushed. A non-zero `gp+0x5D8` forces the step instead, pushes
nothing and waits on its own value.

Port: `frame_clock::FrameCostRing::frame_end`, compared with the routine store
for store by the [kernel differential](../tooling/retail-kernel-differential.md)
(`frame_pace`). The clamp is why a main-RAM capture cannot always say which step
its newest pass read: an entry of `0x2BC` is a raw `0x2BC`, a raw `0x2D0` or a
longer frame, and only the scratchpad byte tells them apart
(`FrameCostRing::from_entries` takes it as the long frame).

The battle's floor is `1` in every catalogued battle state, so the step is the
load alone, not a property of the game state. Across the battle captures the
ring reads `2` on about three in five. Summon close-ups, module casts, the arts
input and the Spirit-heavy Delilas fights read `3` (`theeder_summon_mid_cast`
peaks at `625`, `gimard_burning_attack` sits at the `700` clamp); two light
casts and the battle-loading frame read `1`.

A battle CD-XA clip loads the frame for its whole read span. On a gate-replay of
the town01 sparring fight every frame from an item use's or a Spirit's cue reads
the ring's clamp (`700`), with the frame spent on the CD interrupt path (the
response dispatcher `FUN_8005DAB0`) and through `CdSync`; the entry comes off at
the clip's span, and the step then runs down over the sixteen-pass ring. A frame's
real span is its cost: `1063` hblanks on the item's clip is a five-vsync pass under
step `4`, `1411`..`1660` on the Spirit's six and seven. That is PCSX-Redux's
[CD stop watch](#the-cd-stop-watch), and a console's frames cost about a sixteenth over their
work. Port, on the default PCSX-Redux timing: `XA_STREAM_FRAME_COST` and `XA_STREAM_SPAN_EXTRA`,
the lightest overrun measured, so Spirit bands run short of that recording; the span law
over the work is on by default ([a frame's span](#a-frames-span)). The load does not start on the cue's own frame: the cue is issued inside it and the
drive has yet to stream. A PCSX-Redux recording of Orb's Heal on a full party
(`ropeway_orb_pre_heal`, `--sfx-callers`) dispatches the clip `0x20C` on the last `0x3D` pass
(from `0x801F3C20`), which costs `621`, and the next pass reads the clamp; Amethyst's Heal on
a lone Vahn (`battle_nilboa_amethyst_heal_mid_cast`) costs `392` on the cue's pass, `507` on
the next, then the clamp. The port charges nothing on the cue's pass, `XA_STREAM_ONSET_COST`
(`122`) over the base on the next, and the stream's cost from the second
(`frame_clock::xa_stream_pass_cost`). Charged from the cue's pass, the two heal stills reached
their gate a step-`4` pass early, at accumulator `48`, with the camera's yaw `206` and `9` off;
with no charge on the pass after it, a full party's Spirit rounds ran a pass at step `3` where
retail's run `4`, and five stills that replay Spirit rounds reached their gates three ticks
early.

A capture-band module's own line takes no such ramp: the port loads the frame from the cue's
pass (`World::emit_battle_xa_cue` clears the cue frame, and an arts shout's spent seek offset with
it, so a line after a shout in the same fight is priced on its own polls). On the funnel's ramp the voiced band
casts film lower: Call Wave `.545` against `.784`, Lapis Wave `.869` against `.919`, Terio Punch `.837`
against `.860`, Bull Charge `.956` against `.968`. Grade `capture`. The line is timed on vsyncs, so it
runs out against the band's wall clock: retail's frames under it run past their step (Bloody
Horns' arms 3 to 5 at seven vsyncs a step-`4` frame), the port's table arms at their step, and
Bloody Horns' arm-2 line `0x158` ends before retail's arm 6 and some `100` ticks into the
port's ([the settled thread](../reference/re-settled-threads/battle.md#xains-frame-at-bloody-horns-band-entry)).

A summon module's own voice clip does not. The module seeks the drive to the
clip's file on an arm ahead of its cue ([CD-seek waits](../tooling/cast-sequence-oracle.md#cd-seek-waits)),
and a `--sfx-callers` recording of Viguro on `party_basic_attack_vs_gobu_gobu`
dispatches the clip (`0x130`, from `0x801F6C28`) and then runs step-`1` frames at
about `220` hblanks and step-`2` arms at `370` to `440` while it plays. Palma's
arms 4 and 5 read the same, and the arms the
[arm table](#what-the-arm-step-table-is) leaves to the ring read the ring's own
step: Palma's settle arm `0xC8` runs `2` and `1` where the clamp held the engine
at `4`, which put its three closing cues `22` to `39` ticks late, and the Done band
of every summon whose clip outlived its arms ran `4` where retail reads `2` or `3`.
A capture-band module has no seek, and Lapis Wave's arms read the clamp for as long
as its clip plays. The engine marks which clip holds the drive
(`AudioState::battle_xa_frame_load`): the cue funnel, the arts voice and a module
with no seek arm load the frame; a summon module's voice
(`World::emit_battle_xa_cue` with the module's drive arms set) does not.

An overrun lengthens the frame, not the step: the camera walker runs once a frame,
scaled by the step (`BattleCamera::sync_step_phase`), so an overrunning frame still
steps it once.

<a id="a-frames-span"></a>

**A frame's span.** `VSync(n)` (`FUN_8005FB84`) waits for the vsync count to reach the
last return's plus `n - 1` (`0x8005FBE8..0x8005FC18`), then for the next vertical blank
(`0x8005FC2C..0x8005FC38`), and only then stores the root counter as the next frame's
base (`0x8005FCA4..0x8005FCB0`); a step under `2` waits `VSync(0)`, the next blank. A
frame still running at its step's last blank therefore runs on to the first blank
after its work, and its span is `max(step, (cost + 6) / 263 + 1)` vsyncs. The `6`
hblanks are what a frame spends past its cost word: the vblank handler and `VSync`'s
return ahead of the base, and the ring update between `FUN_800173BC` and the call
(`0x80017044..0x800171C0`). The recordings' step-`2` frames near the edge bound it: over
every PCSX-Redux battle film's `924` such frames, `2` to `9` read `903` spans right and `20`
only `693`, since retail runs frames of `504..516` in two vsyncs and those of `524` and up
in three; the ten loaded frames of the Flying Knee `--cd-trace` recording bound it to `-4..38`. Grade `disassembly` for the law, `capture` for the
constant.

Under a clip's polls the cost is the frame's work at what the polls leave of the CPU.
The Flying Knee trace (`battle_ropeway_party_gala_flying_knee_mid`) spends `1.63`
hblanks of each poll from the exception vector to the dispatcher's exit and `.92`
outside it, so its loaded frames cost `2.75`..`2.87` times what runs outside the traced
spans. That remainder (`681`..`931` hblanks) is more than the same art's frames cost
unloaded (`620`..`660` before the cue, `707`..`821` after it), so part of each poll
runs outside the span. Read over the unloaded cost, the spans give `3.1`..`3.6` on
that film, `3.1`..`3.9` on a full party's heals (`ropeway_orb_pre_heal` runs its
loaded frames at `9` vsyncs, `deene_garnet_pre_heal` at `8` and `9`,
`taiku_topaz_pre_hyper_heal` at `8`, over the table's `595`) and `3.0`..`4.5` on
Amethyst's on a lone Vahn (`5` and `6` over `345`); the player arts' loaded frames sit at
`8` at the median, and `3.1`, the low end the three share, reads them. The clip's
read window runs past its span: the heals' loaded frames end `10` to `17` vsyncs after
the clip's `261`, Flying Knee's polls `18` after its `90` (`3` of them the seek).

Port: `frame_clock::frame_span`, `xa_loaded_frame_cost` (`XA_POLL_COST_RATIO_MILLI`,
at least the item's measured `1063`) and the read window (`XA_READ_TAIL_VSYNCS`, the
emulator deferring each sector while a poll's interrupt is pending, `cdrom.cc`
`readInterrupt`), behind `WorldToggles::battle_frame_span_law`, on by default
(`LEGAIA_BATTLE_FRAME_SPAN=0` lowers it on a native session, `--engine-env` on a film).
`World::apply_cast_arm_frame_step` re-times each pass's frame by the span its cost
reads. An arm table names its frames' step and no cost, so an arm takes the law only
while a clip loads it. Under a capture-band module's own line the arm's step stays its
table's and its frame spans the census's work under the polls (`xa_polled_work_cost`):
retail's frames under one run from no overrun (Death Game's `425`-vsync line, four vsyncs
a step-`4` frame, some `265` hblanks of work) to eight and more (Kiss of Death, Megaton
Press). A `--cd-trace` recording of Megaton Press (`nivora_duel_pre_megaton_press`) polls
from the line's cue to the end of arm 11, `75527` `GetlocL` / `GetStat` pairs at about
`2050` every twenty vsyncs, and runs its table arms 2 to 4 at `6` vsyncs a frame and 9 to
11 at `7` and `8`; the census's work for those arms reads `6` and `7` to `8`. Run at their
step instead, the port's arms let the line, a span of vsyncs, outlive them, and it loads
arms 13 to 17 on step `4` where retail's run `2`. Over the enemy films the step agreement
reads `.904` against `.892` at the table's step (the capture band `.926` against `.915`, the finalize `0x71` `.777` against
`.630`, the Done band `.885` against `.869`), the image mean `.9476` against `.9474`, and the cues
hold; the arts, strike and Seru sets read the same. Evil Seru Magic's whole cast runs
retail's length (its recording's `0x70` spans `4578` vsyncs), though its arms 23 and 24 run
longer than retail's (`484` and `530` vsyncs against `281` and `386`): their census counts
the gather's effect parts high. The harness's
retail step track and a replay's seeded state run their steps exact. Off, an ordinary
frame runs its step and a loaded one a single vsync past it.

The drive word `0x8007BC20` runs on the same read. A `--watch` recording of Medusa's
Glare (`battle_korb2_medusa_glare_mid_cast`) reads it set to `2` at the clip's start
(`0x8003D65C`) and cleared by the stop `FUN_8003EE00` (`sw zero` at `0x8003EE2C`) `559`
vsyncs on, `20` past the line's `539`; Kiss of Death's clears at `444`. Under the law the
engine holds its drive word and its load window for the span plus that tail
(`XA_READ_TAIL_VSYNCS`), and a capture-band line spans its arms by their census work.

On, the films' wall clock comes to retail's and their game clock holds; the sets, one
binary run both ways:

| Set | Films | Off | On | Cues off | Cues on |
|---|---:|---:|---:|---:|---:|
| Player arts | 17 | `.8718` | `.8677` | `.9976` | `.9976` |
| Enemy casts | 103 | `.9152` | `.9122` | `.9832` | `.9650` |

What falls, by cause:

- **The replay's lead-in.** Medusa's Glare and Lip King's Kiss of Death lose their one cue
  with the cast's own frames all but unchanged (`6` and `10` overrun ticks off and on on
  Glare): the drive that seeds the film reaches the cast `119` and `63` ticks later on the
  longer frames before it, and the cue's roll is dealt again. A harness re-deal, not the
  law's frames. Kiss of Death's arm 4 is the line's own case besides: retail runs it `34`
  passes, `27` at step `4` and the last `7` at `3` once the line's read stops loading the
  frame, which the arm table carries on both clocks
  (`cast_module_frame_step::CAPTURE_ARM_READ_TAILS`).
- **The polls' share over a cheap fight.** Spoon's Hyper Heal (`-.024`) runs its loaded frames at `8`
  where retail's run `5` and `6`: its fight costs some `150` under the table
  ([a heavy fight's hit frames](#a-heavy-fights-hit-frames)), so the share over the table
  overshoots. Aluru's Cannon and Astral Wave read the same way.
- **The item's floor on a line that does not load.** Death Game's frames under its
  `425`-vsync line run their step on retail, where the floor runs every one to five vsyncs
  (`136` overrun ticks off, `347` on).
- **The law on a dear first pass.** Element Change (`-.148`) adds five overrun ticks at a
  step change and pairs a pass off, and Super Ironhead (`-.098`, cues intact at the share
  of `3.1`) runs its close-up accumulator a step out from the load's end on.

So the law stays opt-in. What it needs: the fight's offset in the loaded cost, a per-line
load (Death Game none, Glare five, Kiss of Death eight), and a film seed that does not
re-deal on its lead-in. What the law cannot reach is a frame whose cost the engine does
not hold: the capture band's and the summons' heavy arms, whose PCSX-Redux frames run `5`
to `17` vsyncs with no clip (Water Crystals `13` to `16`, Thunder Storm `6` to `9`), run
their table's step.

<a id="a-frames-work-is-what-it-links"></a>

**A frame's work is what it links.** Every polygon of a battle object goes through the
per-primitive dispatcher `FUN_80043390`, which jumps per group to its handler from the table
at `0x8007657C` (`jr t8` at `0x80043614`); the handler transforms, culls, depth-sorts and
links each primitive. So a frame's CPU work grows with what it links, not with its action
state. The enemy casts' `--cd-trace` recordings give each frame's work (its cost from the
`VSync` return to the CPU-done mark, less the CD interrupt spans,
[`cd-poll-steps.py`](../../scripts/ci/cd-poll-steps.py)); against the polygons the engine's
window links for the same state and arm (`LEGAIA_DIAG_GPU_COST`), over `171` state-and-arm
medians of `32` films:

| Work model | rms (hblanks) | Step read right | Ordinary frames' rms |
|---|---:|---:|---:|
| Action-state table plus draw load | `206` | `.42` | `143` |
| `43 + .184` a linked polygon | `89` | `.78` | `55` |

Fit on half the films and scored on the other, the polygon line reads rms `50` and `114`.
Under a clip's polls the same frames cost `2.78` times that work (tenth to ninetieth
percentile `2.70..2.85` on the fully polled arms), the stop watch's share over the frame's
own work rather than over the table. That reads the per-line loads the table could not:
Death Game's arms do `241..349` hblanks of work and their polled frames fit inside step
`4`, Kiss of Death's arm 4 does `665` and its polled frames span eight vsyncs, Glare's sit
between. Grade `disassembly` for the per-polygon path, `capture` for the coefficients.

The `2.78` divides by the work left between the CD interrupt spans, and that work carries the
exception exits of the polls as well as the frame's own. A `--cd-trace` recording of Death Game
(`battle_jou_puera_v3_death_game_mid_cast`) holds arms whose scene is the same polled and
unpolled: the unpolled arms 4 to 8 cost `241`, the polled arms 2, 3 and 9 leave `264..284` beside
`305..334` polls a frame (the exits about `.08..16` hblanks a poll), and they cost `3.13` to
`3.43` times the unpolled `241`. Over the census's work, which counts no exits, the ratio is
therefore the arts shout's census ratio (`ARTS_SHOUT_CENSUS_RATIO_MILLI`, `3.2`) rather than
`2.78`: on it Death Game's first passes price `803` and run step `4` as retail's do, where
`2.78` prices `717` (step `3`), and the film reads `.965` against `.902` on `2.78`. The module line keeps
`2.78` because the census's own work is off on other module lines: Megaton Press
(`nivora_duel_pre_megaton_press__7A`) reads `.790` on `3.2` against `.943` on `2.78`, its arms' census work
`345` / `445` where retail's work between the interrupt spans is `136` / `650` (arms 5 and 9), so a ratio
change moves its steps and the `rand()` picks behind them. Grade `capture`.

Megaton Press's arms are not mis-counted. A `--gpu-cost` recording of it holds each frame's
GPU table, and the census lands within `3%` of the table's polygons on every arm but two:
arm 5's table holds `694` where the census counts `369` (and arm 6's `335`, the census `332`),
and arm 11's `1399` against `1541`. Arm 5's extra primitives are not the party seat its arms 5
and 6 hide (`+0x21C = 0xFF` on seat 0 from arm 5's first frame on both sides) and cost the
frame about `17` hblanks over arm 6's. The `345` the recorder's `work` reads on arms 5 and 7 is
the arm table's measured base, not the census's. What the census cannot read is arm 15: it is
unpolled and costs `736` where its census work is `385`. It is not a `DrawSync` wait, though a
console's GPU would take some `690` hblanks over its `2331` polygons: RAM images of a
PCSX-Redux recording through arm 15 hold `gp+0x3A8` (the CPU's finish) and `gp+0x3AC` (the
entry, after `DrawSync(0)`) within `0` to `2` hblanks of each other at `505` to `797`, so on
that machine the stretch is CPU work the census does not count. The polled arms 9 to 11
stretch past their census by the polls' share. Both run on the arm table's
step, so neither the GPU wait (`WorldToggles::battle_gpu_cost_step`) nor a poll ratio moves the
film's timing, only the line's wall-clock span: on the census ratio over the leaves' work
Megaton Press reads `.933` against `.943` and Plasma Strike, the same duel, `.906` against `.923`, while
Lapis Wave reads `.997` against `.987`, Zeto's Big Wave `.985` against `.972` and Orb's Heal `.959` against
`.948`. Grade `capture`.

**A module line's frames run shorter than retail's.** Under a capture-band line the polls run at
one rate whatever the arm (a `--cd-trace` recording of Megaton Press holds `102` `GetlocL` /
`GetStat` pairs a vsync on every polled arm, `306` in a three-vsync frame and `922` in a nine), so
a loaded frame's length is its own work at the share the polls leave, as above, and no sector or
callback cadence sets it. Over the enemy films the engine's frames on the arms it loads run `.42`
vsyncs shorter than retail's on the same arm (`138` arms shorter, `46` longer, of `284`), which is
how a line-clamped arm fits more passes under its line's vsyncs. Paired by key ordinal, the
census's work at `2.78` puts `.37` of the loaded arm-table frames on retail's span and runs them
`.82` vsyncs short on the mean; at the arts shouts' census ratio `3.2` it puts `.54` on it. Priced
that way the set still falls (image `.9715` against `.9730`, cues `.9982` against `.9996`, plain step
agreement `.941` against `.942`): Megaton Press's arms 13 to 15 come to retail's lengths and its arms 9
to 11 deal other picks (`.808` against `.954`), Death Game's arm 1 overruns where retail's frames fit
their step (`.896` against `.934`), Call Wave `-.025`, Spore Gas `-.023`, against Lucifer's Cross Beam,
Big Wave, Blazing Slash, Lapis Wave and Ogre's Power Charge `+.010` to `+.015`. The per-arm medians
of the ratio retail's spans need read `2.9` to `4.0` (Water Crystals `6.4`, Mystic Circle's
`0xB7` `6.9`), so what differs is the census's work per arm, not the polls' share. The line keeps
`2.78`. Grade `capture`.

Port: `frame_clock::polygon_frame_work` (`POLY_FRAME_BASE`, `POLY_WORK_MILLI`) and
`xa_polled_work_cost` (`XA_POLL_WORK_RATIO_MILLI`), behind
`WorldToggles::battle_poly_frame_cost` (`LEGAIA_BATTLE_POLY_COST=1`). The count is the
[census](#the-census) of world state every host runs (`World::note_linked_polys`, priced by
`linked_frame_work`); the native window's own count of its drawn table stays a diagnostic
source (`LEGAIA_BATTLE_POLY_SOURCE=window`, priced by `polygon_frame_work`, the line above). A priced
frame's work replaces the state's base and draw load and a capture-band module's line loads it
like the funnel's. Under the window's count a capture arm's table step does not stand in for
its cost (the ring reads the priced cost); under the census every arm table keeps its step
([below](#the-census)). A summon module's arms keep their table: their clips poll on
PCSX-Redux too (`84` to `676` polls a frame from the line's arm on), but the engine's linked
count overshoots retail's work under them, and the Seru films read lower priced. The cast
recorder's `meta.csv` carries each pass's `work`.

<a id="words-the-pricing-passages-use"></a>

**Words the pricing passages use.** The passages from here to the end of the frame-cost
material share a small vocabulary:

- **hblank**: the unit a frame's cost is counted in; `263` to a vsync.
- **rung**: one of the three costs at which the frame step rises, `0xF1`, `0x1FF` and `0x2D1`
  hblanks ([the frame step](#the-battle-frame-step-is-the-frames-own-cost)). A frame priced
  a few hblanks to either side of a rung takes a different step, which is what a *knife
  edge* is.
- **clamp**: a frame of `0x2D0` hblanks or more is stored in retail's ring as `0x2BC`; such a
  frame is *clamped*.
- **census**: the port's count of what retail would link for a frame, taken from world
  state so that every host prices a frame alike.
- **leaves**: the dispatcher's per-primitive routines, which link a primitive, drop it off
  screen or cull it. *The leaves' pricing*, or *the fitted prices*, is the set of per-unit
  constants in `frame_clock::leaf_frame_work`, fitted by least squares against PCSX-Redux
  recordings.
- **derived pricing**: the other price table, which takes every term from the retail
  interpreter's cycle counts and fits nothing.
- **retail interpreter**, or **runner**: `retail-exec`, which runs a retail routine off the
  disc from a save state and counts its cycles.
- **polled frame**: a frame under a streamed voice clip, whose CD polls take a share of
  the CPU and stretch the frame. A *line* is a cast module's voice clip and a *shout* an
  Art's.
- **plain** and **on retail's steps**: a film run on the engine's own pricing, and one run
  on the recording's frame steps (`--retail-steps`), which takes the pricing out of the
  score.

<a id="the-census"></a>

**The census.** The window's count is not retail's, and only the window has one. It
counts its draw lists, not an ordering table: the grid's quads arrive as unpaired
triangles and count twice, every effect billboard twice, the backdrop's off-screen
primitives once each. Against retail's own tables, read out of `62` battle states with
`display-list` (the polygon packets of the chain the frame links), the window counts `1.45`
times retail's. And a headless session, the play page and the window each priced a frame
differently, so a replay seeded headless parted from its windowed recording.

`legaia_engine_scene_host::battle_link_census` counts the frame from world state alone,
in the scene host's tick, which every host runs. The geometry is the disc's, built once a
fight: the backdrop's objects, each party member's battle form, each monster's archive
mesh, the summon creature's, the effect library's meshes the live parts draw. What moves is
read off the world through the kernels the hosts draw with: the battle camera, each body's
placement, pose, drawn objects and draw plan, the ghost walk, the grid's cell culls. The
rules are the dispatcher's:

| Class | What links | Grade |
|---|---|---|
| Every primitive | Not under the near floor (mean corner `SZ` under `64`, `OTZ` `0x10` at shift `2`), no corner behind the eye | disassembly |
| A single-sided draw | Front faces only; a quad is kept when either half faces the eye (`0x80045A38..0x80045A6C`) | disassembly |
| The backdrop pair | Copy A front faces, copy B by its word, slot 1 under the frame's angle; a primitive with every corner past one screen edge is dropped | disassembly (quads), capture (triangles) |
| The ground grid | Four `POLY_GT4` a visible cell (`grid_walk`) | disassembly, capture |
| A drawn body's ground shadow | `24` packets, gated as the disc is | capture |
| The effects | Each part through its library mesh (a bank-3 quad as sixteen `GT3`), each kind-4 node's quads, one `POLY_FT4` a pool sprite, one packet a weapon-trail, streak or ribbon quad | port |

The backdrop's off-screen reject is `FUN_80044798`, which the quad leaves call under a
colour word carrying `0x40` in its top byte, as the backdrop arm's always does. The
retail tables drop the backdrop's off-screen triangles too: on `jou`'s stage the census
reads `105` backdrop primitives with them dropped and `259` without, where retail's table
holds `111`. The shadows are the `0x7F80` CLUT family of every battle table read, always a
multiple of `24`. The HUD and the other 2D layers are not counted; they ride the base.

The census counts the frame a pass leaves, so the pass's close waits for it. Retail
measures a frame from one `VSync` return to the next (`FUN_800173BC` at the flip), the
pass's node ticks and the primitives they link inside it, and the step its cost reads opens
the next pass. The scene host counts after the world's tick, and a close made inside the
tick reads the count of the pass before: on `battle_jou_party_vahn_tri_somersault_super_open`
the slow motion's first lone ghost (retail `685`, step `3` next) is then priced on both ghosts
(`816`), the next pass runs `4`, and Vahn's clip reaches the Super Art's commit a pass early
with Theeder's flinch `24` cursor units short. The world leaves a census-priced pass's
close to the host (`World::close_pass_after_census`), which makes it once its count of the
tick is in; the pass sequence then reads retail's cursor for cursor up to the commit. Grade
`disassembly` for the order, `capture` for the film.

The count is of the frame the pass draws, and that frame is not finished when the world's
tick returns. The effect-script walk (`FUN_801DEA50`, from the anim tick) hands its spawns
to the effect pool and the prototype scene ahead of the battle draw tick `FUN_800480D8`, so
retail's frame links a hit's spark burst on the pass that struck it. The port routes those
spawns, runs the hit bursts and runs the seater of every part the tick seated in the frame
tail (`World::route_battle_effect_spawns`, from `World::step_world_frame_tail`), after the
scene host's tick; counted behind the tick, the
spawn pass is priced on the pass before's effects and its parts reach the ring a pass
late. The scene host therefore closes a pass at the head of the next tick, on the census of
the frame it drew (`SceneHost::tick`), and still counts a held tick behind its own tick.
On `battle_jou_nova_v3_strike` the swing's spark pass (retail over `0x2D0`, step `4` next)
priced `709` on the pass before's census and `728` on its own, and the strike reads `.954`
against `.912` on the pass before's; `battle_nilboa_neo_grude_strike` `.964` against `.928`, `battle_korb2_warhalf_strike`
`.993` against `.985`. The recorder's `cost` column reads the push one tick later than a count behind the tick would.
Grade `disassembly` for the walk's place ahead of the draw, `capture` for the films.

A sinking body costs more than it links. The defeat fade's sink raises the body's `+0x42`
(`0x800504AC`), and `FUN_80048A08` then sends every object of it through `FUN_8001C204` and
the TMD renderer `FUN_8002735C` instead of the dispatcher's leaves
([a raised `+0x42`](renderer.md#what-a-raised-0x42-draws)), which runs its GTE work on every
primitive of the object. A `--gpu-cost` recording of `battle_jou_party_vahn_chain_open`, one
PC sample a vsync, finds the pass inside `0x8002735C..0x80028098` and `0x8001C2xx` through the
target's sink in state `0x20` and nowhere else, its table's polygon count level with the
census's while the frame costs `55` to `75` hblanks over the census line; the same film's `0x51`
frames sit on it. Over the arts films the unloaded `0x20` frames under a sink read `.13` to
`.19` hblanks a primitive of the sinking mesh over their `0x51` frames, so the census prices
the walk at `FLOOR_CLIP_WALK_MILLI` (`.16`) a primitive of the clipped body's drawn objects
(`LinkCount::floor_clip_walk`), outside the link count. Grade `disassembly` for the arm,
`capture` for the price.

That excess is the line's, over a census that still holds the body. The leaves' pricing
(`leaf_frame_work`) drops a sinking body's objects and primitives instead, so it took the walk
for the whole and priced a sink at almost nothing: Gala's Flying Knee on Rogue's bridge
(`ropeway_gala_flying_knee_late`) rose `6` hblanks on the sink's first pass where retail rose
past `0x2D0`, and the arts films' sink passes read `4` to `37` under retail with every clamped
one priced under `0x2D0`. The retail interpreter prices the walk itself: states written inside
three films' sinks (`LEGAIA_RAM_AT`, `retail-exec battle-cost --mode bodies`) put the Killer
Bee's (`17` objects, `293` primitives) at `250k` cycles on the first pass, `164k` once it is
wholly under the floor, against `95k` through the dispatcher before the sink. Against the
census's corners on the paired pass - every corner on the kept side, some, none
(`LinkCount::floor_clip_fates`, the slab `battle_actor_floor_clip` hands the hosts) - the walk
reads `3771` cycles an object (`FUN_8001C204` `1610`, the renderer's set-up `2161`), `436` a
primitive, `251` more for a primitive drawn whole and `556` for one the ring clip `FUN_80027F00`
cuts, rms `3` hblanks over `47` frames of the Bee, a Theeder (`8`, `232`) and Slash Kick's
target (`11`, `384`) (`derived_cost::floor_walk_cycles`). A body under the floor still
costs its transforms. The leaves price the walk on that table
(`WorldToggles::battle_floor_walk_whole`, on; `LEGAIA_BATTLE_FLOOR_WALK=0` keeps the excess),
and the derived pricing takes it for its old mean of `445` and `740`. On the arts films the
step agrees with retail's on `.977` of plain-run frames against `.971` (state `0x20` `.963`
against `.951`), and on retail's own trajectory, clamped frames counted, `.989` against `.980`.
Image and camera do not move (`.9655` / `.9654`, `1.03` px): the films' camera parts from
retail's before their sink. Grade `capture` (runner) for the units, engine geometry for the
fates.

Over the `62` states the census reads `1.04` times retail's polygon count, median error
`174` primitives, correlation `.91` (the window `.906`); what is left is mostly the still's
engine frame standing a pass or an effect away from retail's. On a strike state
(`battle_jou_gimard_v3_strike`) it reads `2505` against retail's `2591`: stage `105` and
`111`, grid `464` and `452`, the bodies `1936` against `1884`. Tail Flare's flight is the
known miss: from the flame's spread on, retail's table holds about `3750` and the census
`3000` to `3400`. Retail's tables at vsyncs `40`, `80` and `140` of the cast (states saved
off the recording's state with nothing pressed) put the difference in the combatants'
own CLUT families: the three party members link `763`, `724` and `651` packets and the
Gimards `658`, where the cast's first frame holds `415`, `562`, `537` and `214`, and every
one of those packets is flat-textured (`FT3` / `FT4`) where the first frame's Vahn was
Gouraud. The grid, the stage and the shadows hold. The engine draws the bodies once each
and the Gimards' two ghosts, about `640` packets short; what retail draws there (a second
pass of each body under the flame's tint, or ghosts on the party) is not traced.

The work line is fitted on retail's unloaded frames (cost under the clamp, frame inside
its step plus one, summon band arms left out) paired with the census on the engine tick
the film scorer pairs them on, half the films to train and the other half to score, over
the four film sets (`165` films):

| Work model | Held-out rms (hblanks) | Step read right |
|---|---:|---:|
| Action-state table (the default) | `137` | `.747` |
| Census, `117 + .200` a primitive (`linked_frame_work`) | `82` | `.798` |
| Window count, `82 + .163` a polygon | `75` | `.887` |

On the strike and arts films the census reads rms `37` to `54` and `.92` to `.95`; the
enemy casts are where it is weakest (rms `119`, `.68`, the table `.52` to `.64`): their
effects are what it counts least well, Tail Flare's flame above all.

Priced from the census, a frame's work keeps the table in two places: every arm an arm
table steps (the capture band's as the summon band's), and the whole summon band
`0x33..=0x36`. Priced there too, the enemy casts' capture band `0x70` agrees with retail on
`.81` of its game time against the table's `.88` (the engine a third of a step over), the
summon opening on `.58` against `.98`, the Seru band's unstepped `0x36` passes on `.965`
against `.994`, and the cues fall as they do under the window's count with the span law:
enemy casts `.9775` against the table's `.9985` (both Kiss of Death films lose their cue), Seru casts `.9754` against
`1.0` (`0x8E` `.286`). So the cue losses seen with the polygon cost on are the
pricing of those arms, not the window's host-bound count.

The effects cost their ticks as well as their links. Every live move-VM part runs its node
tick `FUN_80021DF4` and every live child of the effect pool `_DAT_8007BD30` its walker step,
whatever it links, and the census counts only the link (a spark's one or two primitives).
Priced on its own, the tick is the action-state table's measured load
(`World::battle_frame_tick_cost`: `EFFECT_PART_COST`, `2` hblanks a part, and the effect
walker's own branches, [below](#the-effect-walkers-price)), added over the census line. Against the arts films'
unloaded frames the residual over the line follows the live parts (correlation `.38` in
`0x1E`, `.51` in `0x51`) and no other class. The same work is what a flat `25` hblanks over the line
stands for on a monster's strike frames, which the tick term replaces: its spark bursts
carry it. With the tick term, over the arts films the image mean reads `.9442` against `.9395` without it (Vahn's late chain
`.967` against `.906`, Sonic Javelin `.942` against `.895`), over the strike films `.9843` against `.9831`
(Frog `.964` against `.908`); the step agreement reads `.943` against `.951` on the arts and `.968` against
`.961` on the strikes. Grade `disassembly` for the walks, `capture` for the prices.

<a id="the-effect-walkers-price"></a>

**The effect walker's price.** The flat `1.6` a pool child is a fit to Caruban's flames, and
other children cost retail less: `--retail-parts` recordings read over the census on the
paired engine tick leave Koru's walk-in dust (`nilboa_koru_pre_blade_breath`, `118`
children, step `2`) `86` hblanks under the engine's price on average, a child priced
`1.0` over what retail's frames carry. PCSX-Redux's ring entry is its CPU word alone (the
GPU is free), so the difference is the walker's own work, not the sprites' size or blend.
The walker `FUN_801E0080` runs its first pass once per vsync of the frame step while
anything is live (`lbu v1,0x393(v1)` / `sltu` / `bne` at `0x801E06C0..0x801E06CC`), each
sweep visiting all `32` master and `128` child slots, and its second pass builds, projects
and links one `POLY_FT4` a live child with no cull (`0x801E06D8..0x801E09C0`). A retired
child keeps stepping: retiring zeroes its wait and count but the advance loop tests the
wait alone, so retail reads on through the `efect.dat` bytes after the batch, a motion step
each, until a delay byte reads non-zero shifted into the byte-wide wait
(`EffectCatalog::anim_overrun`).

Run in `retail-exec` beside the port's pool over `3600` random walks at steps `1..=4`,
priced on PCSX-Redux's clock (two cycles an instruction, one more a load or store, the GTE
free, `2172` cycles an hblank), the walker fits its branches to `1.2` hblanks rms
(`the_walker_costs_its_branches`): a live sweep `4243` cycles, an active master `108`, a
spawn record `179`, a child on its countdown `157`, a frame advance `166`, an overrun
advance `149`, a drawn child `652`. The port's pool counts the branches each walk takes
(`Pool::work`, `WalkWork`), and `frame_clock::effect_walk_cost` prices a frame's over the
census line: the first live sweep is in the line's base, and a drawn child's link is in the
census already. Over the same recordings the residual's slope against the child count reads
`.24` hblanks a child on Koru's dust against `-1.0` on the flat price, `.06` against `-.76` on Kemaro's Lava
Breath, `.04` against `-.27` on Slippery's Poisonous Breath and `.34` against `.13` on Thunder Blast.

As a frame step source it moves the films little. Over re-recorded film sets, plain seat,
one build each way, the walker's price against the flat one: enemy casts `.9560` against `.9559` (Blade Breath `.974` against `.928`, Thunder
Needle `.945` against `.936`, Gigaton Press `.925` against `.919`, Thunder Burst `.941` against `.989`),
Seru casts `.9714` both ways, party arts `.9435` against `.9442` (Sonic Javelin `.924` against
`.942`), monster strikes `.9845` against `.9846`, every cue kept. The falls are passes that
cross a step's edge earlier once the dust stops lifting the frames around them. So the
walker's price is an opt-in (`WorldToggles::battle_effect_walk_cost`,
`LEGAIA_BATTLE_WALK_COST=1`) and the census keeps the flat price by default. Grade
`disassembly` for the walker's passes and the overrun, `capture` (an interpreter count on
PCSX-Redux's timing) for the prices.

Weighing the ghosts' flat packets lighter, as a fit on the strike and arts frames suggests,
moves the arts images down: a party ghost priced flat at `PARTY_GHOST_DRAW_COST` under the
census put Vahn's chains at `.876` and `.858` against `.925` and `.906`, their finisher frames
(two ghosts, `716` to `722` on the census) falling under `0x2D0` where retail's run step `4`.
The census counts each ghost primitive once.

**The backdrop's own work.** A frame that draws neither the backdrop pair nor the ground
grid costs less than the line's intercept says. Retail transforms every backdrop primitive
before the quad leaves' off-screen reject (`FUN_80044798`) or the winding test drops it, and
the grid walks its cells to cull them, so the pair costs a near-constant share of the frame
that the linked count does not see. On the black-backdrop close-ups the PCSX-Redux recordings
read it plainly: Final Crisis's arm 6 links some `740` primitives and costs `200` (step `1`),
Fatal Decision's arms 6 and 7 link `540` and cost `183`, where the line gave `265` and `225`
(step `2`). The line is `75` hblanks, `42` more while the backdrop or the grid draws
(`LINKED_BACKDROP_WORK`, `World::battle_backdrop_drawn`), and `.200` a primitive; every
frame that draws the stage keeps its price. Over the cost-carrying recordings of the strike,
arts and enemy sets (state-and-arm medians of the unloaded frames against the census on the
same state and arm) the step read right is `.769` against `.730` without the backdrop's share on the enemy casts, `.898` against
`.893` on the arts, and `.987` either way on the strikes. PROT 0898's scanline wash keeps the share:
it fills the screen where the backdrop stands, its price was read over the line with the
share in it, and Genocidal Cannon's close-ups under it (no stage, some `500` primitives) run
step `4` under the polls on every retail frame; without the share they read `3` and both
films fall `.017`. On the four film sets (image mean, cue mean, step agreement) the enemy
casts read `.9461` / `.9999` / `.892` against `.9446` / `.9995` / `.887` without the share: Final Crisis's film
(`cort_evolved_card_pre_doomsday__B4`) reads `.961` against `.796` and plays all its cues, its
arm 6 on retail's step `1`. The arts read `.9428` against `.9419` (Tri-Somersault `.787` against `.768`),
the strikes, the Seru casts and the Seru casts on full-party fights read the same. The
constant is a plateau, not a point:
intercepts from `45` to `87` (the rest to `117`) read alike. Weighing the classes apart (the
grid, the stage, the bodies, the shadows, the effects) fits the costs no better held out by
film and reads the steps worse (`.53` to `.60` on the enemy casts), so the census still counts
each linked primitive once. Grade `disassembly` for the reject path, `capture` for the price.

The four sets, one default build and the census-priced opt-in (image mean, cue mean, step
agreement over the game time):

| Set | Films | Default | Census priced |
|---|---:|---|---|
| Player arts | 20 | `.9300` / `.9982` / `.837` | `.9295` / `1.0` / `.924` |
| Monster strikes | 65 | `.9816` / `.9996` / `.954` | `.9803` / `.9996` / `.956` |
| Seru casts | 29 | `.9567` / `1.0` / `.993` | `.9567` / `1.0` / `.992` |
| Enemy casts | 110 | `.9347` / `.9985` / `.841` | `.9355` / `.9991` / `.867` |

Over the four sets step agreement reads `.926`, against `.909` on the table. Priced, the arts' strike states
agree with retail on `.90` to `.94` of their game time and Tri-Somersault's arts voice lands
(`1.0`, `.964` on the table); the enemy casts' `0x2B..0x2E` and Done band agree further, and Gimard's
Tail Flare plays all fifteen cues with no window.

<a id="the-derived-table"></a>

**The derived table.** The census's terms are fits to films. `retail-exec` counts what each
unit of a battle frame costs retail on PCSX-Redux's clock, off library states played on
([battle frames by unit](../tooling/retail-frame-cost.md#battle-frames-by-unit)), and the
table it gives (`legaia_engine_battle_loop::derived_cost`, the opt-in
[derived pricing](#the-derived-pricing)) reproduces those states'
ring entries to `7` hblanks rms. Beside the fitted terms (derived in hblanks, interrupts out
unless named):

| Term | Fitted | Derived |
|---|---|---|
| `LINKED_WORK_MILLI` | `.200` a link | `.202`: its own pass `.116`, the rejected primitives beside it `.072`, groups and calls `.014` |
| `LINKED_FRAME_BASE` | `75` | `23.8`, `11.3` a body, `3.4` an idle walk, `11.6` a vblank interrupt the work spans |
| `LINKED_BACKDROP_WORK` | `42` | the stage's unlinked primitives, `17..55` over `.200` a link; the grid `-5` |
| `EFFECT_PART_COST` | `2` a part | its tick `.74` (mean), a kind-4 build `3.0` |
| `effect_pool_cost` | `1.6` a child | a draw `.31`, a step `.07` a sweep, `1.8` a retire |
| `FLOOR_CLIP_WALK_MILLI` | `.16` a primitive | `.21..34` a primitive walked, `.127` through the dispatcher |
| `SCANLINE_WASH_WORK` | `60` | not read: no library state stands under the wash |
| `PARTY_GHOST_DRAW_COST` | `90` a ghost | `70` (Gala), `81` (Noa), `97` (Vahn); a monster's `32..75` |

The slope is the dispatcher's own price: a link, its share of the culled and off-screen
primitives, groups and calls come to the fitted `.200`. The intercept is where the fit
stands in for structure. A body costs about `11.3` hblanks whatever it links (the draw's
fixed part, fifteen objects' matrices at `.32`, the keyframe decode `2.9`, the draw tick,
its share of the base), and the five actor-list walks `FUN_8001ADA4` add `5.3` a frame, so
the derived base runs from about `61` on two bodies at one interrupt to `107` on five at
two, where the census holds `75` for every frame. The backdrop share is the stage: Gobu Gobu's backdrop walks `648` primitives a
frame and links `82`, `55` hblanks against the `16` its links are priced at, while the grid
costs `68` fixed and `.18` a visible cell, `89` hblanks against the `94` its `470` links are
priced at. Grade `capture` (an interpreter count on PCSX-Redux's timing).

**What a pool child costs, by kind.** The walker runs one path for every child: a draw `665`
cycles, a step `150` a sweep (the frame step's), and on the child's retire the overrun, `26`
advances (`3895` cycles) on every batch read but one of `34`. Children differ by how often
they retire. Timed visit by visit, Koru's dust (`koru_pre_blade_breath`) costs `.31` to draw,
`.175` to step and `.146` in overruns, `.63` hblanks a child-frame; Caruban's flames
(`battle_rikuroa_caruban_fire_breath_mid_cast`) `.31`, `.206` and `.201`, `.72`. So the films'
`.68` against `1.8` a child is not the walker: as Caruban's flames rise from `3` to `50` its
frames also draw three more dispatcher objects (the breath's meshes, `19.5` hblanks) and the
caster's ghosts, and a fit by child count carries them. Grade `capture`.

Rock Lizard's Earthquake (`battle_nilboa_rock_lizard_earthquake_mid_cast`, forty frames, the
pool from `0` to `112` children) grows `3.43` hblanks a child: its links `1.57` (`12.7` a
child, the rocks each puff bursts with), the kind-4 mesh builds `.59` (`.16` builds a child
at about `3.7` each), the walker `.81`, the part ticks `.10`, the dispatcher's groups, calls
and culled primitives `.14`. The cast module's own tick does not grow (`.01` a child). Of
these the census prices the links, the walker and the parts; nothing in it prices a kind-4
node's build (`FUN_80028158`, `6386` cycles and `59` a segment), which is the size of the
`.38` a child the engine's Earthquake frames fall short by. Grade `capture` for the costs,
inference for the shortfall's owner.

**Three terms on this clock that the line does not hold.** `WorldToggles::battle_me_decode_cost`
(on by default) prices an art commit's `"ME"` keyframe decode (`FUN_8002B28C`): real CPU
work, `95` to `122` hblanks
on the commit passes of Noa's Frost Breath, Gala's Thunder Punch and Vahn's Slash Kick, at
`2.27` cycles an instruction with its data accesses, which `frame_clock::me_decode_work` charges
(`ME_DECODE_CYCLES_PER_STEP_MILLI`) on PCSX-Redux's battle timing; a console's and Mednafen's run it
out of the instruction cache at `1.165` ([open thread](../reference/open-rev-eng-threads.md#the-me-readers-rate-on-a-consoles-timing)). `battle_effect_walk_cost` (opt-in) prices the
walker's branches: real, the in-frame visits read the random-walk fit within `5%` (a step
`150` against `157` and `166`, an overrun advance `150` against `149`, a draw `665` against
`652`, a sweep `4446` against `4243`), and the flat price it replaces runs about `.9` a child
over these for a child that lives. `frame_clock::CYCLES_PER_HBLANK` (`2172`) is the
video clock's hblank, `1.2%` longer than PCSX-Redux's `2146.3`. `battle_arts_shout_cd` (opt-in) prices
a CD read's polls, whose length is the emulator's CD timing and no instruction count: the
interpreter takes no CD interrupt and cannot read it, so it stays the `--cd-trace`
recordings' measurement. Grade `capture`.

<a id="the-derived-pricing"></a>

**The derived pricing.** `WorldToggles::battle_derived_frame_cost` (`LEGAIA_BATTLE_DERIVED_FRAME_COST=1`,
off by default; the field's own `derived_frame_cost` is on) prices a census-priced battle frame from the derived table instead of the
fitted line. The census counts the frame by the table's units as it counts its links
(`LinkCount::units`, `World::note_derived_units`), and `derived_cost::frame_hblanks` prices
them on PCSX-Redux's clock (`2146.3` cycles an hblank) with the interrupts the frame takes:
its own `10.3` hblanks and `11.6` a vblank the work spans
([the interrupt term](../tooling/retail-frame-cost.md#states-from-inside-a-film)). Where the census has no count of its own the pricing reads one of two stand-ins:

| Unit | Engine count | Source |
|---|---|---|
| A primitive's fate | each census primitive by topology: linked, off-screen (the backdrop's reject), culled by the winding test, culled by the near floor or behind the eye (the longer path) | engine geometry |
| A primitive's leaf | the class mean over the leaves, weighted by how often each ran | measured ratio |
| Groups | `1.92` an object (`13900` groups over `7246` calls) | measured ratio |
| A body's off-screen primitives | linked: the census applies no off-screen test to a body, and the two paths cost within `7%` | engine geometry |
| A body, a ghost | each drawn body and ghost, its drawn objects | engine geometry |
| The grid | its visible cells | engine geometry |
| A shadow | a `24`-segment build and `24` linked quads, one object | engine geometry |
| A kind-4 node | one build a frame, a segment a quad of its mesh, its quads linked | engine geometry, segments approximated |
| A swept band | each packet at a linked triangle's price | engine count |
| A floor-clipped body | its objects, its primitives and their corners' fates on the walk's units (`floor_walk_cycles`) | engine geometry |
| Move-VM parts | each live part's tick at the mean | engine count |
| The walker | the branches its walks took since the last priced pass | engine count |
| An art's `"ME"` decode | `parts * frames * 1162` cycles | engine count |
| The template tick, the actor-list walks | their means a frame | measured |

The measured ratios are the leaf mix, the groups an object and the template tick's and
list walks' means; every other count is the census's own, on every host.

Against the four film sets (the same recordings, one build, the census line against the
derived pricing; camera is the sustained law error in pixels, key rms and step-right the
retail unloaded frames' state-and-phase medians against the engine's priced work):

| Set | Films | Image | Cue | Camera | Step agreement | Key rms | Step right |
|---|---:|---|---|---|---|---|---|
| Party arts | 20 | `.9454` / `.9457` | `.9982` / `1.0` | `1.46` / `1.78` | `.943` / `.948` | `35` / `38` | `.938` / `.953` |
| Enemy casts | 65 | `.9513` / `.9440` | `1.0` / `.9904` | `2.50` / `2.18` | `.915` / `.904` | `116` / `118` | `.767` / `.772` |
| Seru casts | 29 | `.9721` / `.9721` | `1.0` / `1.0` | `5.91` / `5.91` | `.992` / `.992` | `35` / `15` | `1.0` / `1.0` |
| Monster strikes | 65 | `.9847` / `.9830` | `1.0` / `1.0` | `.35` / `.58` | `.969` / `.966` | `29` / `32` | `.981` / `.942` |

Over all sets the key rms reads `80.5` against `81.0` and the step agreement `.960`
against `.956`. The `387` battle stills read the same under both, every state's image to the
last digit: a still prices no frame. The derived bias is a few hblanks under where the line's is `17` over, but
it is not a strict win: the Seru frames come in (`15` hblanks rms against the line's `35`), the strikes and
the enemy films' Done band (`0x51`, `30` hblanks under) go out, and Kor's Gaza's Astral
Slash loses a cue. Zenoir's Fire Claw is the row it fixes: retail's `0x2B` frames cost
`504` (step `2`), the line `529` (step `3`) and the derived pricing `506`. Rogue Wind's
first `0x70` passes keep the arm table's step under both, so neither reaches retail's
`692`. So the derived pricing stays opt-in.

The strikes' and the Done band's shortfall is the census's count, not the table's price.
On Medusa's strike (`battle_korb2_medusa_strike`) the runner reads retail's dispatcher
walking about `2100` linked, `720` off-screen and `1750` culled primitives a frame, where
the census on the same fight counts `1990`, `315` and `2270` (`units.csv` beside a film's
`meta.csv`): some `500` primitives retail transforms whole (linked or dropped off screen,
`210` to `270` cycles) the census drops at the winding or near test (`68` to `92`), about
`40` hblanks on a full-party frame. The actor render's list walks do not follow the live
parts as a fit across states suggests: on Cort's strike fourteen parts read `1.9` hblanks
on one frame and three read `15` on another, so they stay at their mean.

<a id="the-leaves-own-rules"></a>

**The leaves' own rules.** The census's float rules drop about `500` primitives a
full-party frame that retail's dispatcher transforms whole, and never send a body's
primitive to the off-screen test. Under `WorldToggles::battle_census_retail_culls`
(`LEGAIA_CENSUS_RETAIL_CULLS=1`), and always under the derived pricing, the census decides
each primitive as its leaf does, on the GTE's integer corners (`IR1` / `IR2` clamped, `SZ3`
clamped, the `H / SZ` quotient capped at `0x1FFFF`, the screen pair truncated to
`-0x400..=0x3FF`), so a corner at or behind the eye projects as it saturates instead of
dropping the primitive:

| Leaf | Winding | Then |
|---|---|---|
| A triangle, kinds `14`, `16`, `18` | kept on `NCLIP >= 0` | the near floor, then the off-screen test on every word |
| Kind `12` (`0x800448B0`) | kept on `NCLIP >= 0` | the near floor; no off-screen test |
| A quad, kinds `15`, `17` | kept on the first half's `NCLIP > 0`, else the second's `< 0` | the near floor, then the off-screen test on every word |
| Kind `13` (`0x80044A3C`) | as kinds `15` / `17` | the near floor; no off-screen test |
| A kind-`19` quad | kept on the first half's `>= 0`, else the second's `<= 0` | the off-screen test under a word carrying `0x40`, then the near floor |

A double-sided word masks `NCLIP` with `0x7FFFFFFF` before the test, so it never reads
negative and a strict quad still drops a half of zero area. The near floor is `OTZ < 0x10`
on `ZSF3 * sum SZ >> 12` (`0x155`) or `ZSF4 * sum SZ >> 12` (`0x100`) at the battle's shift
`2`; none of the words read on Medusa's strike carries the far-corner bit `0x10` (bodies `0x00` / `0x04`, the
backdrop `0x40`, the shadows `0x8A`). Disassembly: the leaves at `0x80044C14` (`bltz` at
`0x80044CBC`, the near test at `0x80044D68`, `jal 0x80044798` at `0x80044D80`),
`0x80044DC8` (`blez` / `bgez` at `0x80044E78` / `0x80044EAC`, `jal` at `0x80044F48`) and
`0x80045584` (`bltz` / `bgtz` at `0x80045634` / `0x80045668`, the `0x40` test at
`0x800456EC`, the near test at `0x8004570C`).

Held against the runner's per-fate counts (`retail-exec battle-cost --mode fates`) on
twelve monster-strike states, each played on in both and read by action state (the median
frame of each band, the engine's from the film's `units.csv`), summed over the bands:

| Count | Stage linked / off-screen / culled | Bodies linked / off-screen / culled |
|---|---|---|
| Retail | `4938` / `14442` / `13712` | `70218` / `11497` / `63509` |
| The leaves' rules | `4578` / `14406` / `13699` | `70333` / `10558` / `62794` |
| The float rules | `4409` / `11481` / `16802` | `71735` / `0` / `71963` |

On the strike bands themselves (`0x1E..=0x20`) a body's three counts land within a few
primitives of retail's; the Done band moves more, where the engine's and retail's frames
stand on different shots. Grade `disassembly` for the rules, `capture` (runner) for the
counts.

On those counts the four film sets read (image, cue, camera, step-right; the key rms in
hblanks), the census line and the derived pricing each on the float rules and on the
leaves' rules:

| Set | Census, float | Census, leaves | Derived, float | Derived, leaves |
|---|---|---|---|---|
| Party arts | `.9454` `.998` `1.46` `.938` `35` | `.9317` `.998` `2.19` `.875` `51` | `.9457` `1.0` `1.78` `.953` `38` | `.9467` `1.0` `1.91` `.953` `39` |
| Enemy casts | `.9513` `1.0` `2.50` `.767` `116` | `.9431` `1.0` `3.36` `.698` `126` | `.9440` `.990` `2.18` `.772` `118` | `.9518` `1.0` `2.11` `.772` `118` |
| Seru casts | `.9721` `1.0` `5.91` `1.0` `35` | `.9721` `1.0` `5.91` `1.0` `43` | `.9721` `1.0` `5.91` `1.0` `15` | `.9721` `1.0` `5.91` `1.0` `15` |
| Monster strikes | `.9847` `1.0` `.35` `.981` `29` | `.9720` `.999` `.75` `.883` `50` | `.9830` `1.0` `.58` `.942` `32` | `.9808` `.999` `.61` `.942` `33` |

The step agreement over all four reads `.960`, `.935`, `.956` and `.962`. The census line
loses on every set with retail's counts under it: its `.200` a link was fitted on the float
rules' counts, and a one-price refit on the leaves' counts reads no better (arts rms `38`
against `29`): what retail spends is not one price a link. The census therefore prices the
leaves' counts unit by unit ([below](#priced-unit-by-unit)). The derived pricing on them takes the enemy casts (image over
the line's, every cue, camera `2.11` against the line's `2.50`, Kor's Gaza's Astral Slash at `1.0`,
Zenoir's Fire Claw at the line's `.9165`, Rogue Wind's `.9327` against `.9312`), the
arts' image and cues, the Seru frames and the overall step agreement, but not the strikes
(image `.9808` against `.9847`, a cue, camera `.61` against `.35`) or the arts' camera.
Its strike bands read retail's counts, and their frames price within a few percent
either side of the recordings' (Devil Pump's `0x1F` `629` against `643`, Orb's `698`
against `679`, Ironman's `658` against `670`); the Done band (`0x51`) still reads `16`
hblanks under. So it stays opt-in.

<a id="priced-unit-by-unit"></a>

**Priced unit by unit.** On the leaves' rules the census's count is retail's: over
Tri-Somersault's and Gala's Chain's `--gpu-cost` recordings its linked primitives land
within `20` of the GPU table's on every frame, where the float rules run `-55` to `+310`
apart as the shots close in (Tri-Somersault's camera pulls in over frames `1514..1521` and
retail stops drawing some `440` body primitives off screen; the float rules, which send no
body primitive to the off-screen test, keep all but `110`). What the frame costs is then
read per unit: `frame_clock::leaf_frame_work` prices each primitive by fate and topology
(about `.13` hblanks linked or off screen, `.03` to `.05` culled), each dispatcher object
(`.6`), each ghost draw (`.7` over its primitives), each visible grid cell (`.29`), each
swept-band packet (`1.26`) and ground-shadow packet (`.44`), with the effects' tick price
(`World::battle_frame_tick_cost`) scaled by `.43` (`LEAF_TICK_MILLI`), over a base of `34` and `74` more while the ground grid draws
([the share is the grid's walk](#the-backdrop-share-is-the-grids-walk)).
The constants are a least-squares fit on the unpolled census-priced frames of the arts,
strike and enemy film sets against their PCSX-Redux recordings. With each set held out of
the fit in turn, the frame cost reads rms `24` / `14` / `30` hblanks against the one-price
line's `30` / `27` / `39`, and the step right on `.956` / `.982` / `.920` of frames against
`.926` / `.967` / `.905`. Grade `capture`; the per-unit prices are a fit, not instruction
counts (the derived pricing holds those).

Refitted on the census of the frame each pass draws ([the census](#the-census)), the same
units read held-out rms `26.0` / `18.2` / `35.6` against the constants' `24.8` / `17.3` /
`34.8` over the arts, strike and enemy films, and no census unit left out of the line (bodies,
ghost objects, builds, segments, near-floor drops, off-screen stage primitives) correlates
with the residual past `.13`: the constants stand, and the knife-edge frames (Dragon Fangs'
lone-ghost pass `745` against `716`, Caruban's close shot about `20` over, King Frog's ghost
frames over `0x2D0` where retail's sit at `711..719`) are the line's noise, not a missing unit. The derived
pricing on the same census splits them: Caruban's strike reads `.986` against `.939` on the constants and Zeto's
Poisonous Bubbles `.988` against `.904`, Dragon Fangs `.776` against `.893` and King Frog's strike `.888`
against `.926`, so it stays opt-in.

It is what lands the Super Arts' edge frames on retail's step together: Tri-Somersault's
one-ghost frame `1521` prices `707` (retail `692`, the line `721`), Gala's Chain's commit
pass `719` (retail `717`, the line `723`), Dragon Fangs' two-ghost frames `709..717`
(retail `685..707`, the line `724..734`). Port: `WorldToggles::battle_census_retail_culls`,
on by default (`LEGAIA_CENSUS_RETAIL_CULLS=0` restores the float rules and the line). Against the
float rules the film sets read: arts `.9656` against `.9517` (Tri-Somersault `.939` against `.817`, Gala's Chain
`.992` / `.994`, Vahn's Chain `.966` / `.982`, Dragon Fangs `.890` against `.868`), strikes
`.9882` against `.9849` with none down (Kemaro `.970` against `.897`, Mush Mush `.953` against `.897`),
enemy casts `.9634` against `.9620`.

**A short party.** The leaves' constants stand on full parties, so their intercept holds three
members' work that no counted unit carries: each seat's actor pass through the tick walk
`FUN_8002519C`, its share of the frame driver `FUN_80046A20` and its HUD row in the template
tick `FUN_8004DA00`. The retail interpreter reads those at `16231` / `11752` / `6969` cycles
on a lone Vahn (`battle_rikuroa_party_vahn_chain_open`) and `34671` / `18446` / `9484` on a
full party (`battle_jou_party_vahn_chain_open`), `13825` a member. Unpriced, every film of a
one-member party read `11` to `12` hblanks over retail on its unloaded census frames, against
`1.2` on full parties, and the Rikuroa Caruban fight crossed the `0x1FF` rung six passes ahead
of retail's. The leaves take the empty seats off (`frame_clock::leaf_party_shortfall`,
`WorldToggles::battle_leaf_party`, on; `LEGAIA_BATTLE_LEAF_PARTY=0` restores the full-party
intercept). On the films of short parties it trades: the enemy casts' step agrees with
retail's on `.945` of frames against `.929` (Blazing Slash's capture band `.94` against `.78`)
and their camera reads `2.27` px against `2.33`, while the monster strikes read `.969` against
`.996` and Caruban's strike reads `.916` against `.940`: its frames straddle the `0x1FF` rung
(retail `490..540`), and the full-party intercept had held one retail spike's sixteen-frame
step. Image means move `.0005` or less. The walker priced at its own cycles takes that spike back
([below](#the-walker-at-its-own-cycles)). Grade `capture` (runner) for the cycles, `capture`
(films) for the offset.

<a id="the-backdrop-share-is-the-grids-walk"></a>

**The backdrop share is the grid's walk.** In short: the fitted prices add a flat amount to any frame that draws the battle backdrop, and the work that amount pays for belongs to the ground grid alone, so a frame that draws the backdrop without the grid is priced too high. The leaves' `74` hblanks over the base were fitted
on a flag that read "the backdrop pair or the ground grid draws". What the share pays for is the
grid: `FUN_801D02C0`'s first pass transforms every one of its `28 x 28` cells before it culls
any, which the retail interpreter counts at `145452` cycles a frame, `68` hblanks
(`derived_cost::GRID_FIXED_CYCLES`), and `FUN_8001D058` skips the whole routine while bit 3 of
`0x1F800394` is clear. The pair's own primitives are priced by their fates like any other.

The two gates part on a Super Art's slow-motion return: the grid's gate closes with the solo
clip and the pair goes on drawing while its depth cue fades. `--cd-trace` recordings of the
arts films (each engine pass on the recording's step, `--retail-steps`) read those frames
apart from the rest. Over the `356` fully polled frames that draw the grid, retail's frame cost
is `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `3.20` on the
frames that draw neither the grid nor the pair. On the `17` frames of Dragon Fangs, Heaven's
Drop and Super Ironhead that draw the pair without the grid it is `2.78`: the leaves read them
about `50` hblanks over. The derived pricing, which charges the grid's walk to the grid, reads
`3.12` on all three classes.

Port: the leaves charge the share while the grid draws
(`WorldToggles::battle_leaf_grid_walk`, on; `LEGAIA_BATTLE_LEAF_GRID_WALK=0` restores the
flag over both); a frame under a module's scanline wash carries the share either way. Dragon
Fangs' return then runs its polled passes on retail's lengths (`4`, `5`, `5`, `6`, `6`, `6`, `6`,
`7` vsyncs, and the `7`-vsync frames after them, where the flag over both runs each a vsync
long), and the arts films
read `.9834` against `.9817`: Dragon Fangs `.939` against `.923`, Heaven's Drop `.987` against
`.973`, Super Ironhead `.995` against `.985`, none down by more than `.0005`. Grade
`disassembly` for the gate and the walk's cycles (runner), `capture` for the ratios and the
films.

<a id="the-walker-at-its-own-cycles"></a>

**The walker at its own cycles.** The leaves price the effect pool at the flat `1.6` hblanks a live
child, scaled with the move-VM parts by the fitted tick weight (`.426`). A retired child costs
nothing there, and on a breath it is the dearest branch the walker takes: retiring a child zeroes
its wait and count, but the advance loop tests the wait alone, so retail steps on through the
`efect.dat` bytes after the batch ([what a pool child costs](#the-derived-table)). Inside
Caruban's Fire Breath on a lone Vahn (a recording's state at vsync `132`, `retail-exec
battle-cost --mode parts`) `506` overrun advances of seventeen retired children cost `75751`
cycles, `35` hblanks of a `549`-hblank frame, while the census reads the runner's primitives within
a few (`474` / `740` / `1203` triangles against `473` / `735` / `1209`). The flat price reads the
breath's flame frames `30` to `70` under retail's, and the `--retail-steps` film runs step `2` where
retail runs `3` through most of the flame. Under `WorldToggles::battle_leaf_walker`
(`LEGAIA_BATTLE_LEAF_WALKER=0` restores the flat price) the pool is priced by the branches the
walker took since the last priced pass at the retail walker's own cycles
(`frame_clock::leaf_walker_work`, `derived_cost::walker_cycles`), less the call and the one sweep
every frame makes, which the leaves' base holds; the parts keep the fitted weight. These are
instruction counts, not a weight, so nothing is fitted. On the recordings' own steps the model
reads retail's step on the enemy films' passes `.990` against `.987` on the flat price (`45` films; the `0x2B` band `.952`
against `.922`, Caruban's breath `.862` against `.731`, Ironman's Jagged Earth `.977` against `.989`), the monster
strikes' `.998` against `.996` (`65` films; three passes off retail's step against twelve, Caruban's strike
`1.0` against `.973`, Frog's `1.0` against `.914`) and the arts' `.997` against `.996` (Noa's Chain `1.0` against
`.939`, Heaven's Drop `.986` against `.995`). Caruban's strike is the short party's lost pass: its frame
`527` that holds retail's step at `3` for sixteen frames is the walker's overrun advances landing
on a heavy keyframe decode, which the full-party intercept had covered by pricing every frame high.
The films the walker costs are knife edges, and the walker's count is not what parts them.
Run from states inside Ironman's Jagged Earth (`LEGAIA_RAM_AT`, `--hit-trace`), the retail walker
costs `33.4k`, `45.7k`, `41.2k`, `36.8k` and `32.3k` cycles over the cast's last five priced frames
(`0x2B` to `0x2E`) and the port's count prices `34.0k`, `46.3k`, `41.9k`, `37.4k` and `33.0k`. The
pass that parts sits on the `0x1FF` rung: retail's `507`, the port's `512` with the walker, `500`
with the flat price, which the leaves' base had read seven under. Heaven's Drop's `0x20` passes
part the same way at `0x2D1`, where retail's ring clamps (`0x2BC`) and the port prices a few
hblanks past the raw edge, and so does Nighto's Eye Beam (`jou_nighto_v3_eye_beam`, `.921` flat
against `.915` with the walker): a Done-band frame retail ran at `714` prices `720` flat, which
reads step `3` like the clamp, and `724` with the walker, step `4`. All three are the fight's offset ([below](#a-fights-offset-is-the-price)),
read one way by the flat price and the other by the walker's own.

<a id="a-fights-offset-is-the-price"></a>

**A fight's offset is the price, not the count.** On retail's own frame steps (`--retail-steps`,
[the cost model on retail's trajectory](../tooling/cast-sequence-oracle.md#the-cost-model-on-retails-trajectory))
the leaves' pricing reads `34` enemy films' unloaded census frames at rms `13.7` hblanks (each film
weighted alike, Death Game's capture band left out), and that splits into an offset per fight
(rms `8.8`, from `-12` to `+26`) and the frame-to-frame spread inside one (rms `10.4`). No census
unit the leaves leave out reads the offset: the bodies, their objects, the ghosts' objects, the
kind-4 builds, the near-floor drops and the party's size, fitted over the residual with each film
held out in turn, read `14.0`.
Zenoir's Fire Claw is the plainest case. Its opening `0x2B` shot costs `495..510` a frame on retail
and the leaves price it `15` to `22` over, across the `0x1FF` rung. Run from the film's own
state (`battle_garmel_zenoir_fire_claw_mid_cast`, `retail-exec battle-cost --mode parts`), the
dispatcher's counts are the census's within a few primitives: `564` / `216` / `942` triangles linked, off
screen and culled, `828` / `290` / `664` quads, `80` objects and two ghosts against the census's
`568` / `214` / `940`, `827` / `289` / `666`, `80` and two. The runner's frame is `473` hblanks
with interrupts out, `495` with them, retail's. So the offset is the per-unit price on this
fight's mix, and the derived table, retail's own per-unit counts, reads it too (`+18`): its class
means put the primitives `15000` cycles over the runner's leaves here (a kind-`19` bank-`2` quad
links at `207` cycles against the class's `230`), and its fixed terms (the frame base, the body
draws, the template tick) another `26000`. Grade `capture` (runner) for the counts, `capture`
(films) for the offsets.

<a id="the-second-blanks-gap"></a>

**The second blank's gap.** A ring entry counts the hblanks from one `VSync` return to the
frame's end, interrupts in, and a vertical blank's interrupt is a step in it, not a slope.
Over the arts and strike recordings (`87` films, every frame's entry) no frame costs `514`
to `526` hblanks, bar five strays, with five to twenty frames at every value from `480` to
`513` and from `527` up: the second blank lands `514` into the window, `263 * 2` less the
dozen hblanks the blank the frame opened on had already spent before `VSync` stored its
base, and its handler adds the thirteen the gap is wide (`derived_cost::VBLANK_IRQ_CYCLES`
reads the handler alone at `11.6`). The first blank opens a gap of its own: bar five strays
no entry of the arts, strike, enemy and Seru recordings stands in `252..=262`, so it lands
`252` in and its handler takes eleven.

The `0x1FF` rung stands three hblanks under the gap, so the gap moves no step on its own: a
frame of `511..513` is the only step-`3` frame that has taken one interrupt. Frog's strike
(`map01_frog_strike`) is the film that sits on it. Its return frames cost `509`, `509`,
`513`, `532`, `532`, `527`, `512`, `528`: a work of `509..519` with the second interrupt on
the frames past `513`. The census prices them `508..511`, three to eight hblanks under, and
a term worth two hblanks either way decides the step: the HUD term takes two off (the
strike's HUD links `77` packets on the port and the interpreter's template tick costs `67`
packets' worth, both under the level the intercept holds) and the film falls `.022`; the list
walk puts four back over the thirteen live parts of those frames, where the interpreter
reads the walk `FUN_8001ADA4` at `35832` cycles against `4518` with none live, `1.12` hblanks
a part.

Taking the step out of the leaves' line was tried and is not the port's. A line fitted
across the gap holds the interrupt as a slope, so in principle it reads a few hblanks over
just under `514` and under just past `527`; put back as a step through the middle of each
stretch (`263` hblanks a field), the `--retail-steps` films read the strikes' frame rms
`10.6` hblanks against `11.0` and their offsets `6.4` against `6.6`, the arts' `13.4`
against `13.2`, and Frog's frames go six further under the rung (`.940`). The per-fight
offset is larger than the term. Grade `capture`.

<a id="what-a-blanks-handler-adds"></a>

**What a blank's handler adds.** The interrupt time inside a pass is close to fixed. Timed
interrupt by interrupt in the retail interpreter (`retail-exec battle-cost --mode irq`,
[a pass's window and its interrupts](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)),
a blank's handler costs `5.9` hblanks on a sound tick that dispatches nothing and `7` to `24`
on one where the sequencer runs events, and a fight's mean sits at `6.2` to `7.5`. Priced at a
flat `6.0`, six of the `2600` passes of the `65` strike states change step. Against the
PCSX-Redux recordings of the same fights the entry runs a flat level over the interpreter's
(about ten hblanks a blank the pass spans, sd about one a fight), the pad exchange and the DMA
interrupts the interpreter does not take. So neither the sound tick nor the level is the
per-fight offset: the census's work is. Grade `capture`.

<a id="what-the-leaves-fit-holds"></a>

**What the leaves' fit holds.** Two terms retail's own leaf costs name stay out of the leaves'
pricing, because each moves frames the fit has already priced. Each primitive priced
on its own leaf over its class's mean (kind `17`'s quads link at `292` cycles against the class's
`230`, kind `19`'s at `236`) puts the arts films' unloaded frames `10.2` hblanks over retail
on `--retail-steps`, against `6.6` on the class means, and takes Tri-Somersault and Vahn's Chain off retail's step; the
derived table reads the same (`11.6` against `7.9`). Its fixed terms were measured beside the class
means, so a per-leaf price needs them measured again with it. A ghost's kind-`18` / kind-`19`
primitives priced on handler bank 2's leaves (`0x800457C4` / `0x80045988`, a quad `28` cycles under
bank 1's) put the arts' ghost frames `9.5` hblanks under retail, against `3.2` under on bank 1's, where
Zenoir's ghost frames read over: the fitted ghost unit (`.717` a ghost draw) already holds the
difference, and only on the average fight. Grade `capture`.

<a id="retails-per-unit-cycles-against-the-fitted-leaves"></a>

**Retail's per-unit cycles against the fitted leaves.** The fight's offset was the target of a
re-measurement from the runner up. `retail-exec battle-cost --mode parts` over every retail battle
state in the library (`459` states, five whole frames each, `2295` frames, interrupts out) prices
each leaf as `derived_cost::LEAF_COSTS` does, to the cycle. The census counts each primitive by
the leaf that runs it (`PrimTally::leaves`, the `leaves` column of a film's `units.csv`): a kind's
row by its group flags, and bank 2's kind-18 / kind-19 leaves for a body or ghost whose colour word
carries `0x04000000` without `0x20000000`, the dispatcher's bank pick (`0x800434D8..0x800434E8`),
with a shadow's quads on the kind-19 leaf. Many of the kind-18 / kind-19 primitives in the library
run bank 2 (two in five, monsters' bodies among them), so a bank-2 term keyed on ghosts alone is the wrong count.
On Zenoir's Fire Claw the census's per-leaf counts are the runner's within a few primitives.

What it shows:

- Priced at the class means the library's prims sit `4.7` hblanks under their own leaves' cycles
  on the mean, `-13.8` to `+4.6` from the fifth to the ninety-fifth percentile: a real share of the
  per-fight offset, and grounded.
- The rest is not counts. With the runner's own cycles taken for the primitives, the grid, the
  kind-4 builds, the template tick, the walker and the part ticks, the frame's remaining routines
  (the frame driver, the tick walk, the body draws and their keyframe decodes, the dispatcher's
  calls and groups, the list walks) fitted on the runner's own counts and held out by state read
  rms `8.4` hblanks with an offset per state of `7.7`. The tick walk (`FUN_8002519C`, `13.2`
  hblanks a frame, sd `3.4`) and the body draws (`FUN_80048A08`, `20.1`, sd `9.0`) carry most of it.
- On the films' own steps (`--retail-steps`, `22` arts films, `65` strikes and `58` enemy casts;
  each film weighted alike), the leaves' line reads rms `14.0` / `13.3` / `10.4` hblanks on arts,
  enemy casts and strikes, the per-fight offset `9.1` / `8.4` / `5.9`. The runner's leaf prices with
  the remaining terms fitted on the films, held out by film, read `24.4` / `12.9` / `11.1`, offset
  `11.7` / `8.3` / `5.3`; held out by set they read `26.7` / `11.2` / `17.8` (pass-weighted). The
  derived table with the runner's per-leaf prices in place of its class means reads arts `+9.4` /
  `15.0` against the leaves' `+6.6` / `13.3`, its fixed terms having been measured beside the class
  means.

So the census's prices stay the leaves' fitted line: a runner-grounded table beats it on the enemy
casts by a hblank and loses the arts and strikes. The Seru films' census-priced passes are too few
outside their arm tables to read. Grade `capture` (runner) for the cycles and counts, `capture`
(films) for the comparison.

<a id="what-the-fitted-prices-trade"></a>

**What the fitted prices trade.** In short: the fitted prices are right on the average fight because their errors cancel, and a fight whose mix of triangles and quads is unusual keeps the part that does not cancel. That is the per-fight offset. The leaves' constants are one least-squares fit, and its
terms stand in for each other. Set term by term against the retail interpreter's own parts
of the same frame (`retail-exec battle-cost --mode parts`, a film's library state or a
state from inside it, against the census of the paired pass; hblanks, the leaves' price
less the interpreter's):

| Term | Frog, `0x20` | King Frog | Neo Grude | Mush Mush |
|---|---:|---:|---:|---:|
| Triangles (linked / off screen / culled) | `+24.6` | `+31.4` | `+38.6` | `+13.9` |
| Quads (linked / off screen / culled) | `-11.9` | `-10.9` | `-8.7` | `-9.4` |
| Objects, body draws, keyframe decodes | `-11.1` | `-22.6` | `-30.1` | `-21.7` |
| The ground grid | `+21.8` | `+17.9` | `+20.9` | `+19.4` |
| Shadows against their builds | `+20.7` | `+34.5` | `+41.4` | `+27.6` |

The counts agree to a few primitives on every row; the prices do not. A linked triangle is
fitted at `.138` hblanks where its leaves run `.125`, a culled one at `.049` against
`.032`, a culled quad at `.030` against `.043`; an object at `.605` where its dispatcher
call, its groups, its body draw's share and its decode come to `.9`; the grid at `74` and
`.29` a cell where `FUN_801D02C0` costs `68` and `.18`; a shadow at `10.5` hblanks a body
where its ring build costs `3.6`. The over-priced terms pay for the under-priced ones and
for the frame's fixed routines on the average fight, and a fight off the average mix keeps
the difference: the three strike bands that sit off retail's mean step are this. King
Frog's and Neo Grude's frames are triangle-heavy (`2722` and `2464` triangles through the
leaves a frame) and price `7` to `20` hblanks over retail's `711..719`, across `0x2D1`;
Mush Mush's are quad-heavy (`1871` quads against `992` triangles) and price about five
under, where retail's ring clamps.

Neither grounded price is a correction on its own. Each primitive priced at the
interpreter's class mean in place of the fitted one, the mean shift taken out, reads the
`--retail-steps` films' per-film offsets `8.4` / `8.4` / `11.4` hblanks rms (arts, strikes,
enemy casts; HUD, list walk and builds priced) against the fitted prices' `5.6` / `6.2` /
`10.8`, and at half weight `6.2` / `6.3` / `10.7`; priced leaf by leaf, `8.4` / `7.6` /
`11.2`. The residual follows the price difference at a slope of one half (correlation
`.27`), so half of what the primitives' prices misstate is answered elsewhere in the fit.
The table that takes every term from the interpreter is the
[derived pricing](#the-derived-pricing), which reads those four frames `+7`, `+9`, `+10`
and `0` over retail's. Grade `capture` (runner) for the parts, `capture` (films) for the
offsets.

<a id="the-grounded-table"></a>

**The grounded table.** `WorldToggles::battle_grounded_frame_cost`
(`LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`, off by default) prices a census-priced battle frame as
one additive table of retail's own routines (`legaia_engine_battle_loop::grounded_cost`).
No term is fitted to a film. Each is a cycle count the retail interpreter reads off the
routine over the `195` film states and states written inside six films
([the paths through a leaf](../tooling/retail-frame-cost.md#the-paths-through-a-leaf)),
on the path the frame takes through it, where the [derived table](#the-derived-table)
prices a class at its mean:

| Term | What decides it | Engine count |
|---|---|---|
| A primitive's leaf pass | its leaf and its path: the winding reject, the near reject, off screen or linked, a quad's second half | the census, as it decides the fate |
| The off-screen test `FUN_80044798` | the edge it leaves at and the corner that ends each edge's test | the census, on the integer corners |
| The dispatcher | a call, a group | objects, the meshes' groups |
| A body's or ghost's draw `FUN_80048A08` | its stream's objects, a party seat, each angle of the decoded pose that is not zero | the pose the draw poses |
| Its pose decode `FUN_8004998C` | the objects, and whether the cursor stands on a keyframe | the pose's cursor |
| Its clip morph `FUN_800495C8` / `FUN_80049858` | the entry's lanes, records and vertices | the playing clip's lanes, a monster's or a party member's |
| A shadow's build, an effect node's ring build | the shape and the count | one a body drawn, each kind-4 node |
| A streak ribbon `FUN_801E1D98` | a call and a packet it links, its `rand()` words inside | a cast ring's points, a flight's bolts, the clip-tag ribbon, the streak's ribbon arm |
| The ground grid | its walk and a visible cell | the grid's gate and cells |
| The tick pass, the frame driver | the action state's arm, an actor, a party seat | the world |
| The list walks, the draw ticks, the part ticks | a part's node and its morph stage's calls and vertices, a body, a ghost, a part spawned | the world |
| The template tick `FUN_8004DA00` | a packet it links | the HUD's surfaces and the readout bar's digits |
| The effect walker | its branches | the pool's walk |
| The interrupts | a level, and a step at each vertical blank the frame reaches (`252`, `514`, then every `263` hblanks) | the price itself |
| The GPU DMA's interrupts | the last table's words against the calls that move VRAM rects | the census, the party seats |
| A side-band read's CD interrupts | the applier's stage up | the world |

The first two rows are where a class mean loses a fight. A primitive off the top of the
screen leaves the test after `25` instructions and one off the right edge after `45` to
`63`, so two stages that drop the same count of primitives off screen cost `40` cycles a
primitive apart by where the camera leaves them; a near reject costs twice a winding
reject. The clip morph is a term neither table held: a morphing body costs `1` to `18`
hblanks a frame by its vertex count whatever the lane's weight (Noa's Chain `10.8`,
Caruban `3.3`, Mush Mush `2.9`).

Held against the interpreter's own parts of the same frame (the engine pass paired with the
library state's frame on `--retail-steps`, `151` frames of `22` arts and strike films;
hblanks, engine less interpreter):

| Term | Interpreter | Mean | Rms | Median | Widest films |
|---|---:|---:|---:|---:|---|
| The leaves' passes | `321.2` | `-0.34` | `1.25` | `0.50` | Songi's strike `-3.7` |
| The dispatcher | `15.6` | `+0.02` | `0.06` | `0.03` | none past `.1` |
| The draws | `24.7` | `-0.64` | `1.12` | `0.38` | Heaven's Drop `-3.6`, Super Ironhead `-3.4` |
| Their decodes | `11.8` | `+0.03` | `2.00` | `0.04` | Twin Tomb's strike `+1.1` |
| The ring builds | `16.2` | `+0.49` | `1.50` | `0.00` | Flying Knee `+2.6`, Songi's strike `-2.6` |
| The ground grid | `90.1` | `-0.12` | `1.38` | `0.92` | Lava Face's strike `-2.1` |
| The tick pass and the driver | `21.3` | `+0.05` | `1.57` | `0.55` | Super Ironhead `+4.3` |
| The list walks, draw ticks and parts | `11.2` | `-0.99` | `1.57` | `0.42` | Cort's strike `-4.3`, Flying Knee `-3.3` |
| The walker | `11.8` | `-0.32` | `4.37` | `0.14` | Cort's strike `-11.9`, Songi's `-9.1` |
| The template tick | `6.8` | `+0.05` | `0.39` | `0.24` | Worm's strike `+0.9`, Frog's `+0.7` |
| The handler and the pacer | `4.9` | `+0.01` | `0.65` | `0.38` | none past `.5` |
| The frame's work | `535.6` | `-1.77` | `6.96` | `2.53` | Cort's strike `-17.2`, Songi's `-16.0` |

The primitives, the dispatcher, the draws and their decodes are retail's to a fraction of a
hblank at the median, and half the frames' whole work lands within `2.5`. A sprite-arm
spark's quad is priced with the ring builds and timed under the list walk, so those two
rows trade (`+2.6` against `-3.3` on Flying Knee's twelve sparks). That reading left four
kinds of count, none a price, and each is now held or named:

- **A party member's clip morph.** The lanes are linked at load out of the equipment
  sections ([player battle files](../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08)),
  and the census walks them on a party seat as on a monster's: Gala's Chain, Super Ironhead
  and Heaven's Drop one lane of `38` or `39` vertices on his seat, Noa's Chain two of `65`.
  On `--retail-steps` Noa's Chain's `0x1F` passes read `7.7` hblanks under retail where they
  read `19.8`, Gala's Chain's `0x1E` `5.3` where `10.5`.
- **The effect pool's population.** A film's pool is a seat, and no seat reached it: the
  still's seat lands when the capture's phase is met, which a gate film never meets, so
  every film walked the replay's own pool. Cort's strike holds `128` live children at the
  state, the displayed frame's list `104`, and the replay drew `96`, `88`, `80` on its
  first passes. Songi's held a master too: retail's pool grows `27`, `31`, `35`, `39` past
  the state with no call of the spawn API `FUN_801DFDF0` (`retail-exec battle-cost --mode
  series`), the walker seeding a master's remaining records, and the replay reached the
  gate with no master live and `22` children falling. A `--physical` film now seats the
  RAM's children and masters where it lets go of the drive
  ([a monster's physical attack](../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)):
  Songi's passes draw `31`, `35`, `39`, `38`, `37`, `36`, `32`, retail's count frame for
  frame, and Cort's walk on from `128`. Four of the hundred physical film states hold a
  master.
- **A part on the morph stage.** A move-VM part whose `+0x10 & 0x1000` gate is up is drawn
  through the model draw's morph stage (`FUN_8001C604` an object, `FUN_8005B038` over each
  armed lane's records), which both hosts run (`World::morphed_part_tmd`) and the list walk
  priced at a part's mean. `World::battle_part_morph_work` counts its calls and vertices and
  the term prices them at the field frames' reading of the routine (`320` a call, `22` a
  vertex copied, `61` a vertex blended): Frost Breath's breath meshes, and a hit's parts on
  most arts. Frost Breath's counts are retail's: one call over `72` vertices copied and
  `72` blended through the return (the interpreter's `FUN_8001C604` `1812` cycles of its
  own, `FUN_8005B038` `4402`, against the term's `1904` and `4392`), then one to five calls
  through `0x20` in the interpreter's own mix (`7`, `7`, `4`, `5` frames at one to four;
  `3` at five where the film holds `2`), each blend `61` a vertex.
- **The streak ribbon.** A ribbon is a call of `FUN_801E1D98`, which projects its anchor,
  draws seven `rand()` words with its bottom segment and four with each one above it, and
  links its packets itself; the table priced its packets as linked triangles. The
  interpreter reads a frame's calls at exactly `758` cycles a call and `472` a packet on
  Thunder Blast's bolts (twelve calls over `48`, `40`, `36` packets, eight over `28`) and
  Thunder Burst's (sixteen over `52` and `56`, twelve over `44`), so a twelve-bolt frame
  stood `7.6` hblanks short (`grounded_cost::RIBBON_CYCLES`; the census counts the calls,
  `DerivedUnits::ribbon_calls`).
- **The readout bar's digits.** The packet count is a model, not a draw list: a plate a
  surface and a packet a glyph, the bar's plate fitted on late parties whose member draws
  thirteen or fourteen digits of HP and MP. A first fight's Vahn draws ten, and the
  interpreter's count falls `2.6` packets a digit across the strike states (Frog's strike
  `69` against the model's `77`, Worm's `60` against `68`). The bar takes `23` packets and
  `2` a digit.

The grid has no mean price either. `FUN_801D02C0` pays for every cell by the class its first
pass stores, and a cell in depth range for its lattice's nine transforms whether or not the
four screen tests keep it, so a fixed walk and a visible cell's price read each stage up to
`3` hblanks off (Frog `+0.9`, King Frog `+1.2`). `battle_ground_grid::grid_walk` counts both
passes' paths; its cycles are the interpreter's exactly over random cameras
(`retail-exec`'s `the_ground_grid_emits_what_the_port_kernels_say`) and within `.15` of a
hblank on the film frames.

Inside a film the same holds. States written inside the films (`LEGAIA_RAM_AT`), each
played on in the interpreter and paired with the engine's pass on the recording's step:

| Film, state | Frames | Entry over the interpreter's work | Engine's work less the interpreter's (mean / rms) | Grounded less retail | Fitted less retail |
|---|---:|---:|---|---:|---:|
| Medusa's strike, `0x1E` | `6` | `33.0` | `-0.3` / `3.3` | `+0.0` | `+7.8` |
| Medusa's strike, `0x20` | `13` | `34.4` | `-0.7` / `3.7` | `-1.8` | `+10.5` |
| Medusa's strike, `0x51` | `19` | `36.3` | `-1.4` / `3.8` | `-0.7` | `+7.3` |
| Mad Ogre's strike, `0x20` | `11` | `35.6` | `-0.2` / `3.1` | `-2.5` | `-1.1` |
| Mad Ogre's strike, `0x51` | `16` | `28.2` | `+0.2` / `2.0` | `-4.0` | `-0.1` |
| Frog's strike, `0x20` under `514` | `15` | `18.9` | `+0.4` / `2.8` | `+6.9` | `+1.2` |
| Frog's strike, `0x20` over `526` | `6` | `33.3` | `+3.9` / `7.4` | `+4.0` | `-14.8` |
| Heaven's Drop, `0x20` | `5` | `32.8` | `-1.2` / `2.1` | `-0.6` | `+24.8` |
| Frost Breath, `0x20` | `11` | `33.5` | `-4.6` / `8.4` | `-4.9` | `+3.6` |

The engine's work is the interpreter's within a hblank or two through a strike, its return
and its Done band (Frost Breath's `-4.6` is its breath meshes' nodes, above). What the ring entry holds over that work is the interrupts, and they are
where the table's error now is. The entry runs `33` to `36` hblanks over the interpreter's
work on a two-blank frame, with one frame in four or five `13` to `18` higher still; on a
one-blank frame it runs `19` on Frog's fight and `28` through a Done band, where the turn
pick's side-band read brings CD interrupts (`4.6` a frame at `1.63` hblanks each on the
`--cd-trace` recordings' reading frames). The level under the blanks' steps moves with
what the blank's handler runs, which no count the engine holds reads.

**Frog's strike sits on the second blank.** The two return-state pairs that fall under the
HUD term are frames whose work stands `491` to `499` hblanks on the interpreter, flat, and
whose ring entries read `509`, `509`, `513`, `532`, `532`, `527`, `512`, `528`: with one
blank's interrupts (`12` to `21` on this fight) a frame lands `509..513`, and the frames
that reach `514` take the second blank's handler and land `527..532`. Nothing the census
counts differs between the two kinds of frame; the first blank's interrupt time does. The
HUD count is a hblank over on this fight and the grid's law two, so the grounded work
stands `498..502` and prices every one of them across the blank (`531..535`), where the
fitted leaves price every one short of it (`508..515`). Retail runs four each way. Grade
`capture` (runner and recordings).

On retail's own trajectory (`--retail-steps`, each pass priced beside the recording; the
unloaded census-priced frames of `21` strike films, the `22` arts films and `28` enemy
casts; hblanks, price less retail's entry) the three pricings read:

| Set | Films | Fitted leaves | Derived table | Grounded table |
|---|---:|---|---|---|
| Party arts | `22` | `+7.4` / `13.1` / `10.4` / `.981` | `+8.2` / `13.7` / `9.5` / `.978` | `-4.2` / `9.0` / `4.7` / `.987` |
| Monster strikes | `21` | `+3.4` / `11.0` / `6.3` / `.978` | `+2.4` / `12.1` / `8.3` / `.977` | `-1.5` / `7.6` / `3.8` / `.987` |
| Enemy casts | `28` | `-13.4` / `27.1` / `12.5` / `.984` | `-9.2` / `25.4` / `15.6` / `.986` | `+0.5` / `21.9` / `8.7` / `.984` |

Each cell is the mean, the rms over frames, the rms of the films' own offsets and the share
of census-priced passes whose step the ring law reads as retail's, replayed over the prices.
The per-fight offset the fitted prices and the class means carry falls by a third to a
half. The arts' mean stands under retail's on that reading by the party's morphs and their
parts' morph stage, which this reading does not hold and the table now counts; the enemy casts' frame rms is their capture modules' own work, which no table
counts.

Filmed, one build on the same recordings, the fitted leaves against the grounded table
(image mean of a plain run):

| Set | Films | Fitted | Grounded | Films past `.01` |
|---|---:|---:|---:|---|
| Party arts | `22` | `.9872` | `.9955` | seven up, none down |
| Monster strikes | `65` | `.9955` | `.9950` | one up, three down |
| Enemy casts | `28` | `.9827` | `.9859` | two up, one down |
| Seru casts | `10` | `.9969` | `.9969` | none: their passes run their arm tables |

The step agrees with retail's on more passes on every set, and the arts rise by `.008`:
Dragon Fangs `.999` against `.941`, Flying Knee `.997` against `.962`, Sonic Javelin `.998`
against `.975`, the Ropeway Flying Knees `.984` and `.997` against `.966` and `.980`,
Thunder Punch `.996` against `.982`, Slash Kick `.999` against `.988`, Heaven's Drop's
passes off `6` against `16`. Mush Mush's strike runs `2` passes off against `9`, Cort's
reads `.988` against `.980`, Gilium's `.995` against `.983`, Element Change `.990` against
`.971`, Genocidal Cannon's passes off `28` against `58`, and Caruban's and Killer Wolf's
strikes do not move. Four films fall past `.01`, three strikes and Thunder Blast, so the
table stays opt-in. What each one is:

| Film | Fitted | Grounded | What parts it |
|---|---:|---:|---|
| Frog's strike | `.995` | `.981` | the second blank ([above](#the-grounded-table)): the work stands a few hblanks under `514` and the blank's own interrupts decide the frame |
| Neo Grude's strike | `.952` | `.937` | retail's own frames straddle `0x2D0` (ring entries `699..719` between clamped ones); the fitted price stands over the rung on all of them, the grounded among them |
| King Frog's strike | `.937` | `.921` | the same rung |
| Theeder's Thunder Blast | `.973` | `.959` | the bolt's step: on its own trajectory the film steps `3`, `3`, `3`, `4` across the bolt where retail steps `2`, `3`, `4`, `4`, so its hit and its ribbons' jitter land a vsync off retail's for twenty frames |

<a id="the-three-strikes-against-the-runner"></a>

**The three strikes against the runner.** Three strike films held the grounded table back:
King Frog, Neo Grude and Frog. On retail's own steps each pass that parts the table from
retail stands a few hblanks from a rung, King Frog's and Neo Grude's `715..719` frames on
`0x2D1` and Frog's spark-burst passes, which stop short of the second blank.
Set term by term against the retail runner's parts of the same passes on the recording's own
steps (`retail-exec battle-cost --mode parts --steps`), the pose decodes land on the runner's
to `.2` hblanks rms on all three films, pass for pass, so no cursor stands half a keyframe
off. Run on its own ring, with no interrupts in it, the runner holds step `2` seven passes
longer than Frog's recording, and from there its decodes alternate against the film's.

One term stood on the wrong pass, the effect walker's. The census is taken behind a pass, so
the price a pass pushes holds the last drawn frame's primitives, poses and parts, and the
walker's branches were read at the push, a frame ahead of them; a spark burst caught up in
the tail (`Pool::catch_up_master`) also counted its sweeps beside the frame's own, six where
retail's `FUN_801E0080` sweeps `frame_skip` times once.
`WorldToggles::battle_walker_census_frame` (`LEGAIA_BATTLE_WALKER_CENSUS_FRAME`) reads the
walk off the census's frame at that frame's step, and the walker's rms against the runner
falls from `2.6`, `3.9` and `2.4` hblanks to `.6`, `.1` and `.3` on Frog, Neo Grude and King
Frog.

What was left was the interrupts' level, flat in a fight and different between them: a quiet
two-blank frame's entry ran `31` hblanks over the runner's parts on Frog, `34` on King Frog, `36`
on Neo Grude and `38` on Aluru. It is the GPU's DMA. The frame end hands the GPU the table
as the window opens, and PCSX-Redux's transfer takes a cycle a word. Each party seat's facial animator
(`FUN_8004C7B4`) then moves two VRAM rects through libgpu's queue (`FUN_8005A120`), which holds a
command behind a transfer in flight, for that transfer's one interrupt to drain, and runs it at
once on an idle channel, where its own transfer raises an interrupt. A long table outlasts every
seat's moves and takes two DMA interrupts (Songi), a short one takes eight (Aluru), and a lone
member has one seat's moves to queue.

With the transfer timed and its interrupt taken in the runner
(`retail-exec battle-cost --mode dma`), the recordings' entries stand `15.6` hblanks over it on
two-blank passes whichever the fight (`72` of `74` films inside `13.4..16.9`) and `9.3` on one-blank passes. That rest is the pad
exchange, `5.9` hblanks a blank on PCSX-Redux, flat, and a pass level of about `3.5` that, on Gobu Gobu's state, no routine's work holds
([the pad exchange](../tooling/retail-frame-cost.md#the-pad-exchange)). The table counts the DMA interrupts from the words the last frame linked
(`grounded_cost::table_words`, `dma_irq_cycles`), and no constant belongs to a fight. On retail's
steps King Frog's passes then part from retail's rung once where they parted five times. Grade
`disassembly` for the queue, `capture` (runner and recordings) for the levels.

Filmed plain against the fitted leaves on one build, every set whole:

| Set | Films | Fitted | Grounded | Net | Step agrees with retail's | Past `.01` |
|---|---:|---:|---:|---:|---|---|
| Party arts | `22` | `.9886` | `.9955` | `+.152` | `.993` against `.984` | six up, none down |
| Monster strikes | `65` | `.9942` | `.9939` | `-.024` | `.992` against `.988` | one up, two down |
| Enemy casts | `110` | `.9821` | `.9842` | `+.233` | `.955` against `.950` | eleven up, five down |
| Seru casts | `29` | - | - | `0` | - | none: their passes run their arm tables |

Down past `.01`: Frog's strike `.995` to `.973` and Neo Grude's `.951` to `.936`; Zeto's Poisonous
Bubbles `.913` to `.894`, Caruban's two `rugi` Fire Breaths `.978` to `.959` and `.976` to `.962`,
Rogue's Flame `.992` to `.974` and Thunder `.952` to `.935`. King Frog's strike falls `.008`. No
cue changes, and the table stays opt-in.

The strikes' scores turn on single passes: with one interrupt level for every fight the same set
read `+.030`, Frog up and King Frog down `.019`. That is not a better level. On the runner's own work
for `2331` unpolled passes of the strike and arts recordings, the DMA count puts `12` off
retail's rung and one level `14`, and half of the entries stand within `1.5` hblanks of the first against `1.7`.
What is left in the table is its fixed routines, priced by action state: the list walks and the
tick pass read one to three hblanks under the runner's on these fights.

On the fitted leaves the walker's own frame is no gain: one pass of
Noa's Chain that the early walker lifted over the `0x1FF` rung drops under it and the film
falls `.998` to `.964`, so the toggle is off there and the grounded pricing always reads the
census's frame.

`WorldToggles::battle_burst_spawn_order` (on; `LEGAIA_BATTLE_BURST_SPAWN_ORDER=0` turns it
off) is the other half of the catch-up: it seats a hit's spark burst where the anim tick
does, trigger and burst ahead of the one walk that sweeps it, so the burst's draws come
ahead of the walker's for the older masters. A pass that does both draws as many words
either way; what moves is who takes them. A `--retail-parts` recording of Thunder Punch
holds Gala's lightning child for child until the first hit that lands among it, and the
children seeded on that pass then stood elsewhere. The fitted leaves count the burst's
sweeps as they did behind the walk, so no frame step and no later word moves. Explosive
Fist reads `.993` to `.998` on `--retail-steps`, Lightning Storm `.992` to `.995`.

Three more fell before their counts were held. Noa's Chain (`.969`) read under retail by
her weapon's two morph lanes and ran step `2` for fourteen passes retail ran on `3`; with
the party's lanes linked it reads `.998`. Zenoir's Fire Claw (`.896`) was no price and no
late effect: its save stands on a frame boundary, the film's ring held the gate pass twice,
and the step fell `3` to `2` a pass early
([a save on a frame boundary](../tooling/cast-sequence-oracle.md#a-save-on-a-frame-boundary));
seated, it reads `.997` where the fitted leaves, which never leave step `3` there, read
`.922`. Thunder Burst reads `.993` by the same seat. Theeder's Thunder Blast's bolt is no late
onset: on `--retail-steps` the census links the bolt on retail's own frame (`2253`
primitives where the interpreter links `2268` outside the HUD, then `3138` against
`3154`). Its first frame costs retail `701` and the next ones clamp (`0x2D0` or over),
where the table priced `688`, `712` and `719` with the ribbons at a triangle's price, so
the engine reached step `4` three passes behind; at the ribbon's own law they price `696`,
`720` and `727`. On the film's own trajectory the step comes a pass early instead (the table
above), and the image falls past `.01`. Grade `capture` (interpreter and recordings).

**The polls' share on the grounded work.** On the arts' `--cd-trace` recordings a fully
polled frame costs `3.16` times the grounded price where the grid draws (`356` frames),
`3.17` where neither the grid nor the pair does and `3.14` where the pair draws without the
grid: one ratio across the three classes, where the leaves read `3.11`, `3.18` and `3.20`
([the backdrop share is the grid's walk](#the-backdrop-share-is-the-grids-walk)). The span
it gives lands on retail's vsync count for `.80` of those frames at `3.2`, the leaves' for
`.83` at `3.1`. A module line's polled frames read the one-price line by default under
either pricing, so the two lines keep their lengths: Gigaton Press's arm 4 `297` ticks for
retail's `348` vsyncs, Call Wave's arm 2 `491` for `515`. With the polled-leaf price
(`LEGAIA_BATTLE_POLLED_LEAF=1`) the leaves run them `318` and `528` and the grounded work
`320` and `539`: one share seats neither line on either base, Gigaton's frames `8%` short
and Call Wave's `5%` long, and Call Wave falls (`.955` against `.980`, its arm 3 `.775`
against `.911`) as Gigaton rises (`.996` against `.990`). What parts the two lines is
therefore neither the frame's fixed work nor its primitives' prices, and the polled-leaf
price stays off. Grade `capture`.

Port: `grounded_cost::frame_terms`, from the census's `PrimTally::path_cycles` and
`GroundedCounts` (`battle_link_census`) and the world's `GroundedWorld`. The film recorder
writes the price, its terms and its counts beside the other pricings whichever one the
push takes (`meta.csv` `p_grounded` / `g_terms` / `g_world`, `units.csv` `g_census`).

<a id="the-hud-a-frame-shows"></a>

**The HUD a frame shows.** The battle template's tick `FUN_8004DA00` ends in the retained widget
walk: it calls `FUN_8004CE2C` (`jal` at `0x8004DC4C`), which calls `FUN_80031D00` (`jal` at
`0x8004D9BC`), which links a packet a plate, label and glyph of every HUD surface up. No census unit carries it, so the leaves' intercept
holds one level of it for every frame, and it is not one level. The retail interpreter
(`retail-exec battle-cost --mode reached`, two frames of each of the `195` film states) reads
`FUN_80031D00` at `0` to `171` linked packets a frame, `277` cycles a packet (rms `.5` hblanks;
the term prices it at the menu states' `266`, `TEMPLATE_TICK_PACKET_CYCLES`): an arts frame (the acting and target plaques)
`31`, a monster's strike or a single-target cast (the plaque, the readout bar, the move name) `70`
to `95`, a party-wide cast with the roster panels up `155` to `169`, a Done band with nothing up
`20`. That is `9` hblanks of template tick on a single-target cast's `0x2B` frames and `21` on a
party-wide one's. The battle HUD's own predicates name the surfaces on the same frames
(`battle_panels_visible`, `battle_readout_bar_slot`, the plaques, `battle_move_name`,
`battle_message_bar`), and on the `28` physical film states whose first frame the engine and the
interpreter share, a packet a glyph with each surface's plate fitted (`13` empty, `2` a plaque,
`49` the readout bar at thirteen digits and `2` a digit either side of it, `42` a roster panel) reads the linked count within `3.4` packets rms.

The leaves can price it over the HUD their intercept holds (`frame_clock::hud_template_work`,
`HudSurfaces` from `legaia_engine_battle_hud::battle_hud_surfaces` at the scene host's census;
`WorldToggles::battle_leaf_hud`, an opt-in, `LEGAIA_BATTLE_LEAF_HUD=1`). That
level is the one fitted constant, `LEAF_HUD_PACKETS` (`92`). On the `--retail-steps` films of the
enemy, arts and strike sets, each film's offset is its median residual over its unloaded
census-priced `0x28..0x2E`, Done-band and strike frames; fitted on half the films (`96` packets
there) and scored on the other half, the offsets read:

| Set | Films held out | Offset rms before / after | Mean before / after |
|---|---:|---|---|
| Enemy casts | `35` | `8.8` / `7.2` | `+1.1` / `-0.6` |
| Party arts | `7` | `9.4` / `3.2` | `-8.9` / `-0.8` |
| Monster strikes | `31` | `6.4` / `5.2` | `-3.5` / `-0.7` |

The arts films' standing over-price (`+6.6` hblanks on their unloaded frames, [above](#retails-per-unit-cycles-against-the-fitted-leaves))
is this term: their frames show two plaques where the intercept holds a strike's HUD. Across the
enemy films the residual follows the packets at `.09` hblanks a packet against the `.12` the
interpreter counts. Grade `disassembly` for the walk, `capture` (runner) for the packets,
`capture` (films) for the level.

**The list walk over the parts.** Priced for its HUD, an arts film's frames part by what is
live: on `--retail-steps` they read `+.59` hblanks under retail a live move-VM part (each film's
own frames, the film's level taken out), so Noa's Chain's `0x1F` passes with thirteen parts read
`+10` and its `0x20` passes with none `-12`, and Heaven's Drop's `0x1E` passes with eighteen
`+19`. The damage numerals drawn on those frames are not it: the retail interpreter reads the
per-hit renderer `FUN_801DF6B8` at `474` cycles plus about `470` a digit and the multi readout
`FUN_801E805C` at `111`, under `1.5` hblanks a frame. The actor render's list walk `FUN_8001ADA4`
is: it visits every node of the five actor lists each frame, and over the library's `2754` battle
frames it reads `4777` cycles and `1764` a live part (correlation `.74`; `2298` on the arts
states, `2356` on the strikes'), `.82` hblanks a part that no census unit carries. The leaves'
fitted tick weight holds part of it, and `.3` hblanks a part over it
(`frame_clock::leaf_part_walk_work`, `WorldToggles::battle_leaf_part_walk`, an opt-in,
`LEGAIA_BATTLE_LEAF_PART_WALK=1`) lands the arts films' strike frames: held out by film,
the arts' frame rms reads `7.9` hblanks against `8.2` without it; the strikes' reads `9.6` against `9.4` and their
offset `6.2` against `5.3`, the walk's `.3` being an arts fit. Grade `capture` (runner) for the walk's
cycles, `capture` (films) for the share.

On the four film sets, one build each way (both terms off against both on; image mean, films up /
down by `.005` or more, the worst fall; the cue channel is the same on every film):

| Set | Films | Off | On | Up / down | Worst fall |
|---|---:|---:|---:|---|---|
| Enemy casts | `110` | `.9757` | `.9770` | `7` / `1` | Moldy Breath `-.0065` |
| Party arts | `22` | `.9699` | `.9750` | `5` / `0` | Tri-Somersault `-.0005` |
| Monster strikes | `65` | `.9910` | `.9909` | `1` / `1` | Killer Wolf `-.0116` |
| Seru casts | `29` | `.9895` | `.9895` | `0` / `0` | none |

The party-wide casts' frames and Done bands come up to retail's cost: Zeto's Poisonous Bubbles
(`garmel_zeto_pre_poisonous_bubbles__28`) reads `.980` with the terms against `.908` without, Kemaro's Lava Breath `.997` against
`.977`, Orb's Grand Beam `.990` against `.971`, Rogue's Element Change `.965` against `.946`; the arts come
down to it, Gala's Flying Knee `.988` against `.951` (`.970` against `.950` and `.994` against `.976` on Rogue's
bridge) and Noa's Dragon Fangs `.916` against `.899`, while Heaven's Drop and Noa's Chain, which the HUD
term alone takes to `.886` and `.968`, keep `.950` and `.997` with the list walk beside it. The
plain films' step agrees with retail's on `.985` of the arts frames against `.979`. The
single-target casts the terms barely move (a readout bar is a strike's HUD) keep their offsets:
Zenoir's Fire Claw (`.921`), Nighto's Eye Beam (`.915`) and Nova's Scythe Wind (`.919`) read the
same, Fire Claw's `0x2B` frames still `14` to `18` hblanks over retail.

Both terms stay opt-in: the strikes' mean does not rise and Killer Wolf's strike
(`doman_killer_wolf_strike`, `.982` against `.994`) falls past `.01`.

With the grid's walk and the shout's window priced
([the backdrop share](#the-backdrop-share-is-the-grids-walk), [an arts shout's window](#an-arts-shouts-window))
the trade keeps its shape on another recording of the sets. The arts read `.9878` against
`.9835`, nine films up and none down (Flying Knee `.992` against `.957`, Thunder Punch `.992`
against `.979`, the Ropeway Flying Knees `.986` and `.994` against `.966` and `.976`), and a plain
run's step agrees with retail's on `.985` of their frames against `.980`. Fourteen of the enemy
casts read `.9826` against `.9808` (Element Change `+.019`, Multi Cutter `+.008`, the worst fall
Shadow Break's `-.0014`). The `65` strikes read `.9923` against `.9929` with none up: Frog's
strike (`map01_frog_strike`) falls `.022` under the HUD term and Neo Grude's `.012` under the
list walk, and Killer Wolf's reads `.996` either way. Frog's is the rung itself: retail's return
frames cost `509`, `513` and `531` across `0x1FF`, and the leaves price them `508..511` with or
without the term. Grade `capture`.

The ring builds and a weapon trail's sweep are priced by default
([the ring builds](#the-ring-builds), [a weapon trail's sweep](#a-weapon-trails-sweep)). All
four terms on against all four off, on a third recording of the sets, one build both ways:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9912` | `.979` / `.988` | nine up, none down |
| Monster strikes | `65` | `.9956` | `.9949` | `.988` / `.988` | three down |
| Enemy casts | `28` | `.9808` | `.9817` | `.951` / `.970` | two up, none down |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `55` to `33` of `2710` (Flying Knee `.997`
against `.962`, Frost Breath `.999` against `.982`, the Ropeway Flying Knees `.986` and
`.998` against `.966` and `.980`, Thunder Punch `.996` against `.982`); Element Change reads
`.990` against `.971` and Multi Cutter `.995` against `.986`; over every band of the three
sets the game-clock step agreement reads `.975` against `.963`, the capture band `.975`
against `.949`. The three strikes are Frog's (`-.022`), Neo Grude's (`-.012`) and Caruban's
(`-.006`), none of which the builds and the sweep move on their own, so the HUD and the
list walk stay opt-in. Neither fall is a term priced wrong. Frog's strike sits on the `0x1FF` rung
([the second blank's gap](#the-second-blanks-gap)): with the terms its passes off retail's
step are `2` of `99` against `4`, and on the recording's own steps the film reads `.998`;
what falls is two pairs of its return state, either side of a pass the plain run reaches
one game tick from retail's. Neo Grude's frames price `10` to `20` hblanks over retail's
before either term ([what the fitted prices trade](#what-the-fitted-prices-trade)), and the
list walk adds four over their thirteen parts: `13` of `83` passes off against `10`, where
the HUD term alone reads `6` of `85` and `.969` against `.952`. Scanned on the
`--retail-steps` films, the list walk's share reads the same from `.3` to `.5` hblanks a
part and the HUD's level from `92` to `100` packets (the strikes' frame rms `10.4` to
`10.7`, the arts' `11.2`), so neither constant is what parts them. Grade `capture`.

Each primitive priced on its own leaf over its class's mean on top of the HUD term
(`derived_cost::LEAF_COSTS`, culled primitives at the class price) narrows the held-out offsets
further (enemy casts `6.2`, strikes `4.8`) but loses films the HUD term alone keeps (`63` enemy
films: `.9756` against `.9759`, one up and four down), so the class prices stand. Grade `capture`
(films).

<a id="a-weapon-trails-sweep"></a>

**A weapon trail's sweep.** In short: a weapon trail costs retail far more than its handful of packets suggests, because building it re-poses the swinging body up to sixteen times a frame, and the port prices that work at retail's own cycle counts. The leaves price a weapon trail by its packets, `1.26` hblanks
each, and the trail's work is not its packets. The sweep driver `FUN_80048310` decodes the
swinging body's pose again at every cursor of its capture walk, up to sixteen a frame
(`jal 0x8004998c` at `0x8004836C`, the loop `0x80048348..0x80048408`), before the band
emitter `FUN_800485BC` links two packets a step. The keyframe decode `FUN_8004998C` runs
one of two paths by the cursor's low nibble (`andi v0,v1,0xf` / `beq v0,zero,0x8004a284` at
`0x80049A18`): on a keyframe it unpacks the stream's nine bytes an object, between two it
unpacks both and interpolates every channel. The retail interpreter
(`retail-exec frame-cost --funcs 8004998C --calls`, with `--marks` on the object count and
the nibble) reads `263` calls over the arts and strike film states and three states inside
Tri-Somersault:

| Path | Fixed | An object | Calls | Rms (cycles) |
|---|---:|---:|---:|---:|
| On a keyframe | `406` | `185` | `97` (objects `4..=17`) | `13` |
| Between two | `310` | `564` | `166` (objects `4..=19`) | `445` |

A band call costs `3925..3949` cycles and a captured step `344` outside its decode. Inside
Tri-Somersault's slow motion (`battle_jou_party_vahn_tri_somersault_super_open`, a state
`702` vsyncs in, `LEGAIA_RAM_AT`) Vahn's sixteen-step sweep costs `174481` cycles on a frame
whose cursors alternate on and off a keyframe and `226873` on the next, where none stands
on one: `81` and `106` hblanks for `34` packets the unit prices `43`. The rewind is
`2 * record[+0x78]`, `8` a step, and a step-`3` frame of the slow motion advances the cursor
`12`, so the two kinds of frame alternate, and retail's ring shows it: the recording's
entries run `688`, `714`, `681`, `687`, `659`, `675` from the frame whose cursor first
stands on a keyframe. Those are the frames retail's ring clamps, or holds near the clamp,
that the census prices `636..701` on the packet unit
([the arts thread](../reference/open-rev-eng-threads.md#the-party-arts-frame-cost)): `45`
to `95` hblanks under retail from the pass the trail reaches its second ghost. With the
sweep priced the census reads `753`, `774`, `713`, `685`, `702`, `676` across retail's
`769`, `798`, `725`, `716`, `688`, `714` (the clamped entries read off the `--cd-trace`
recording's cost word), and what is left is one pass: `713` against `725`, across `0x2D1`,
after which the port's cursor stands a pass behind and its alternation runs out of phase.

Port: the census counts each triggered sweep's walk on the two lines and its band calls at
theirs (`derived_cost::trail_sweep_cycles`, `DerivedUnits::trail_sweep_cycles` /
`weapon_trail_packets`, from `battle_draws::battle_weapon_trail_sweep_walks`, which shares
the trigger and the cursor walk with the trail the hosts draw), and the leaves price them in
place of the fitted unit on those packets (`frame_clock::leaf_trail_sweep_work`,
`WorldToggles::battle_leaf_trail_sweep`, `LEGAIA_BATTLE_LEAF_TRAIL_SWEEP`). Nothing is
fitted. A streak's or a ribbon's packets keep the unit. Of the arts films only
Tri-Somersault triggers a sweep (`50` of its `239` passes, `8` to `65` hblanks each over the
unit): the term reads it `.983` against `.982` and its passes off retail's step `4` of
`238` against `7`, and no other film of the four sets carries a sweep. On by default with
the ring builds ([below](#the-ring-builds)); `LEGAIA_BATTLE_LEAF_TRAIL_SWEEP=0` restores the
unit. Grade `disassembly` for the walk and the two paths, `capture` (runner) for the
cycles.

<a id="a-lines-frames-carry-the-offset"></a>

**A module line's frames carry the fight's offset three times over.** Under a capture-band
module's line the frame runs its work over the share the stop watch's polls leave. Held against
fourteen `--cd-trace` recordings of the enemy films' lines (Lapis Wave, Clone, Call Wave, Neo Star
Slash, Death Game, Curse All, Medusa's Glare, Kiss of Death, Thunder Needle, Blazing Slash, Megaton
Press, Rogue Wind, Spore Gas, Gigaton Press; `1645` polled frames), each retail frame's cost (its
`VSync` return to its CPU-done mark, `cd-poll-steps.py`'s window) over the census's work on the
same state and arm reads `3.39` at the median, but `2.94` to `3.80` from film to film and `5.6` on
Thunder Needle. Retail's own ratio, cost over cost less the CD interrupt spans, is `2.7` to `2.9`
on every arm of Blazing Slash, so the spread is the census's work, not the polls: the per-fight
offset ([above](#a-fights-offset-is-the-price)) multiplied by the poll share. The one-price line's
work at the poll ratio reads those frames a median `.49` vsyncs short; the census's work at
`3.39` reads them `.06` short, and as a film change it takes Lapis Wave to `.997` against `.987` and
Blazing Slash to `.942` against `.929` and loses Death Game (`.896` against `.934`, its dice rolling another
arm and a cue lost), Call Wave and Spore Gas (`.952` and `.960` against `.976` and `.984`), so it is not
the port's. Blazing Slash's arm `0x16` is this case: its line is the module's own (`1192` vsyncs,
the `Pause` at retail's vsync `1229`, `14 + 1192 + 23`), the port's earlier arms run under it
`93` vsyncs faster than retail's, and the line's end lands twenty passes into arm `0x16` where
retail's lands four in. Gigaton Press's arm 4 is the same: `349` retail vsyncs, `297` engine
ticks. Grade `capture`.

<a id="the-knife-edge-on-retails-own-code"></a>

**The knife edge on retail's own code.** Dragon Fangs' drift is one frame's step. Run on
the recording's steps everywhere (`--retail-steps`) the film reads `.950`; the same track
with the one frame after the lone-ghost pass set to the port's `4` reads `.905`, and the
port's own steps `.893`. That pass's ring entry is `716` on retail, four hblanks under the
`0x2D1` edge, against the port's `745`. The step law is not what parts them: the frame
driver pushes `FUN_800173BC`'s second `VSync(1)`, taken after `DrawSync(0)` (`gp+0x3AC`,
`0x800174E0..0x800174EC`), and the law reads that raw `716` as `3` on both sides.

The count is not either. A recording that writes states inside the strike
(`LEGAIA_RAM_AT`, [states from inside a film](../tooling/retail-frame-cost.md#states-from-inside-a-film))
lets the retail interpreter run the very pass, and its dispatcher reads `879` / `1108` /
`1127` triangles linked, off screen and culled, `1335` / `148` / `629` quads and `85`
objects where the census counts `881` / `1111` / `1122`, `1345` / `144` / `623` and `85`.
King Frog's strike reads the same way (`1173` / `303` / `1246` triangles against
`1174` / `303` / `1245`). So the residual is the price: the interpreter's own pass costs
`685` with interrupts out and the recording `716`, the leaves' line prices it `745`, and
the derived table, retail's per-unit instruction counts, `728`. On the retail trajectory
(the step track, each pass priced beside it) the line reads the film's unclamped passes at
`+2.7` mean, rms `14.6`, and the derived table at `-2.3`, rms `9.9`: neither is biased,
and a frame four hblanks under the edge is inside both. A census model holds Dragon
Fangs, King Frog (`711..719` on retail, `722..729` on the line) and Neo Grude (`685..719`)
only by chance. Grade `disassembly` for the pushed word, `capture` (runner) for the
counts and the costs.

The pass is not alone in its price. The `--cd-trace` recording's cost word reads the
frames round it, clamped or not: retail's entries run `680`, `815`, `826`, `716`, `621`,
`629` from the last four-body frame through the two-ghost frames, the lone ghost and the
two after it, and the leaves price them `693`, `822`, `829`, `745`, `643`, `644`: `+13`,
`+7`, `+3`, `+29`, `+22`, `+15`. The fight stands `13` to `22` hblanks over retail on
either side of the pass, seven of them the arts frame's HUD
([the HUD a frame shows](#the-hud-a-frame-shows)); with the four opt-in terms the pass
prices `738`. What is left there is the fight's offset
([what the fitted prices trade](#what-the-fitted-prices-trade)): `1111` of the pass's
triangles go to the off-screen test, priced `.132` hblanks each where their leaves run
`.113` to `.118`. Grade `capture`.

The same reading found one count the derived table got wrong. A draw-kind-`4` node is
built by the emitter its `+0x9E` word picks (`FUN_8001ADA4`, `0x8001B0B8..0x8001B15C`):
`0x4000` the sprite arm `FUN_8002A5A4`, `0x2000` the battle overlay's ribbon
`FUN_801CFA48`, neither the ring builder `FUN_80028158`. The census priced every node at
the ring builder's `6386` cycles; Dragon Fangs' twelve sprite-arm sparks cost `472` each
(`12` calls, `5664` cycles), so its frames under them priced `734` where retail's cost
`694..699`. Counted apart (`DerivedUnits::sprite_builds`,
`derived_cost::SPRITE_ARM_CYCLES`), the derived pricing reads Dragon Fangs `.898` against
`.776` uncounted; over the sets it reads arts `.9663`, strikes `.9875` and enemy casts `.9656`
(`85` films) against the line's `.9646`, `.9895` and `.9669` (Neo Grude `-.071`, Death
Game `-.051`, King Frog `-.039`, Nova `-.038`, Caruban `+.047`), so it stays opt-in. The
line takes no build unit and does not move.

**Where the derived price errs, term by term.** Each runner frame is retail's own count of
every unit, so the table priced on it against the runner's cycles reads each term's error
alone, and the runner against the recording reads the interrupts. Over the first frames of
every film's library state and the states inside Dragon Fangs, King Frog, Neo Grude,
Caruban's strike and Death Game (`2090` unclamped frames), two terms carry the films the
pricing loses without them:

| Term | Error without the term | Grounding | Port |
|---|---|---|---|
| The interrupts | `-11` hblanks on every frame: a frame takes `10.3` of its own besides `11.6` a vblank crossed | the runner's work against the recording, rms `4.6` against `12.2` without it | `derived_cost::FRAME_IRQ_CYCLES` |
| A near-floor cull | a culled triangle priced at the two paths' mean (`78`), where the winding reject runs `68` and the near reject `127..152` | each leaf pass's cycles; Death Game's close shot culls `244` of its `320` culled triangles under the floor, `9.5` hblanks under | `PrimTally::near_tris`, `TRI_NEAR_CULLED_CYCLES` |
| The template tick | a fixed `89` packets, where arts frames link `22..44`, strikes `60..86` and enemy casts `0..173` | the runner's packet count of `FUN_8004DA00` (the retained widget walk `FUN_80031D00`) | fixed price kept: the engine keeps no count of retail's widget list |
| A ghost's object | `1159` cycles, where most frames run `550..830` (a few `1200..5400`) | the runner's `GhostDraw` part | fixed price kept |
| The actor tick pass, the list walks | fixed, where `FUN_8002519C` runs `6..18` hblanks a frame by fight and the walks `2..12` | the runner's own cycles of each | fixed price kept |

Under a capture band's line the poll ratio still reads the census line it was fitted over,
not the derived work: priced on the derived work, Death Game's polled frames read `681` and
step `3` where retail's ring clamps (the line's `251` under the ratio reaches it), and the
film reads `.806` against `.902`.

On the retail trajectory (`--retail-steps`, each pass priced beside the recording) the six
films the pricing lost or won by most read per pass, the derived against the line (mean /
rms, hblanks): Death Game `+1.0` / `7.8` against `+5.9` / `10.1` (its step right on `.96` of
passes, against `.17`), Neo Grude `-0.9` / `10.8` against `+2.7` / `11.8`, Nova `+2.4` / `7.2`
against `+6.1` / `9.0`, King Frog `+8.2` / `10.9` against `+6.1` / `8.7`, Dragon Fangs `+7.8` /
`21.2` against `+1.4` / `20.1`, Caruban `+11.1` / `16.2` against `+10.7` / `16.2`. The arts and
strike frames left over are the template tick's: a Super Art's HUD links a third of the
packets the table charges. Against the four film sets, one build, the same recordings (the
line against the derived pricing):

| Set | Films | Line | Derived | Up / down `.005` |
|---|---:|---:|---:|---|
| Party arts | `22` | `.9652` | `.9665` | `5` / `3` |
| Monster strikes | `65` | `.9896` | `.9895` | `1` / `1` |
| Seru casts | `29` | `.9809` | `.9809` | `0` / `0` |
| Enemy casts | `110` | `.9713` | `.9717` | `7` / `4` |

The films the derived pricing loses without the two terms move to it (Neo Grude's strike `.985`, `.965` without them,
Death Game, King Frog and Nova within `.005` of the line); it loses Cort's strike
(`jou_cort_181_strike` `.961` against `.985`, its opening passes priced `727..769` where retail's
cost `692..698`, a count the census and the walker make `65` hblanks over retail's on those
frames), Theeder's Thunder Blast (`-.018`), Noa's Sonic Javelin (`-.018`) and Gola Gola's
Rolling Flare (`-.014`), so it stays opt-in. Grade `capture` (runner and recordings) for the
terms and the leaf paths' cycles, `capture` for each film row.

**What Cort's strike lost.** The census builds the stage's meshes from the objects the
backdrop draws (`SceneHost::battle_stage_object_indices`), and the backdrop draw re-reads that
set every frame. Built once a fight, the census keeps the set the fight's first frame drew. On
`jou_cort_181_strike` the census at the film's gate, the same camera and world state on both
runs, links `8` stage primitives when it is first built at the gate and `104` when it is
built at the fight's entry, which is where it is built in play and whenever the derived pricing
counts the lead-in; retail's dispatcher links `8` on the library state's first frames
(`retail-exec battle-cost --mode parts`, linked triangles and quads `923` / `1148` against the
census's `935` / `1150`). Built once, the opening passes price `769..811` over retail's `692..698`. The
census rebuilds the stage whenever the drawn set changes (`BattleLinkGeometry::stage_objects`):
Cort's strike reads `.9852` under the derived pricing as under the line, and the monster
strikes `.9903` against the line's `.9901`, no other film moving. Grade `capture`.

With the stage rebuilt, the derived pricing reads at or over the line on every set's image
mean (party arts `.9665` / `.9653`, monster strikes `.9903` / `.9901`, Seru casts `.9807` /
`.9804`, enemy casts `.9733` / `.9727`), with the cues the same (off by a tick or more on
`.241`, `.043`, `.088` and `.383` of matched cues on both). It does not win on the step:
frame by frame ([the cost model on retail's trajectory](../tooling/cast-sequence-oracle.md#the-cost-model-on-retails-trajectory))
a plain film reads retail's step on `.968` of the arts frames against the line's `.971` and on
`.990` of the strikes' against `.991`, the enemy casts' on `.943` against `.942` and the Seru films'
on `.983` on both. So it stays opt-in: what
blocks it is the arts' and strikes' step, not Cort's strike. On retail's own trajectory the two
pricings miss the same passes; the plain loss is five films (Tri-Somersault, Heaven's Drop and
Dragon Fangs, Warhalf's and Gilium's strikes) whose step parts from retail's at the same pass on
both and stays apart longer on the derived one.

**The three opt-in terms under the derived pricing.** The `"ME"` decode and the walker's
branches are the derived pricing's own terms (`derived_cost::me_decode_cycles`,
`derived_cost::walker_cycles`) and run under `battle_derived_frame_cost` whatever the two
toggles say; the toggles keep their meaning on the census line. Taken out of the derived
pricing, the decode reads the arts films `.9462` against `.9457`, camera `1.38` against
`1.78`, with a cue lost and the step agreement `.945` against `.948`: the trade the census line
shows. The walker's branches against the flat `1.6` a child, over the thirteen enemy films
whose pools fill: image `.9447` against `.9478`, camera `.87` against `1.14` (Koru's
Blade Breath `.973` against `.934`, Zeto's Poisonous Bubbles `.850` against `.923`). Both
stay folded, retail's costs as the runner counts them. `battle_arts_shout_cd` is a CD
timing and stays a measured term; on with the derived pricing the arts films read
`.9471` against `.9457` and camera `1.68` against `1.78`, so a derived run takes it on. Grade
`capture` for each film row, `capture` (runner) for the census's count against retail's.

**The film's lead-in.** A film replays rounds to reach its state (a physical strike) or the
cast it seeds, and those rounds draw `rand()` on the frame step, so pricing them moves the
round the film reaches its gate on. Ghost Knight's film reaches its gate at tick `15705`
priced against `1786` on the table, the replay's own rounds stand the bystanders elsewhere,
and Gala's near ghost leaves the frame (`.938` against `.998`); Topaz and Warman part the same way,
and Gilium's film records nothing. The rounds before the gate are a harness device, not the
cast under test, so `LEGAIA_LEADIN_TABLE_COST=1` (through `--engine-env`) prices them on the
table and raises the census where the film starts: the capture's gate, or the recorder's cast
begin on a seeded spell. A harness seat. With it the strike films' census falls are gone
(Ghost Knight, Topaz and Warman back on their default reading) and the four sets read, one
build, the default against the census with the seat (image mean, cue mean):

| Set | Films | Default | Census, lead-in on the table |
|---|---:|---|---|
| Monster strikes | 65 | `.9816` / `.9996` | `.9825` / `.9996` |
| Player arts | 20 | `.9300` / `.9982` | `.9295` / `1.0` |
| Seru casts | 29 | `.9556` / `1.0` | `.9557` / `1.0` |
| Enemy casts | 109 | `.9351` / `.9985` | `.9360` / `.9991` |
| Gate | 12 | `.9664` / `.9944` | `.9710` / `1.0` |

The table's lead-in leaves its ring behind, and the film opens on it: a seeded cast in a
light full-party fight opens its `0x28` and `0x6E` passes at step `3` where Ghost Knight's
V-Windhash, Rogue's Element Change and Rogue Wind and Slippery's Big Wave read `2` on their
recordings. The table's rows are not what holds them there. Priced on the census instead (a
shadow ring the lead-in filled and the film opened on), the enemy films' `0x28`, `0x29` and
`0x6E` bands read the same steps: the census prices the lead-in's own frames at `600` and
over (Ghost Knight's idle frame links `2456` primitives, all five bodies in shot), where
retail's frames before the cast cost `450` to `500`. What parts is the frame the engine
stands on before the cast, not the price of a primitive.

The seat also prices the film's first pass on the table: the recorder learns the film has
started only behind the tick that opened it, and the census comes back on the next. Retail's
ring entry for that pass is its own frame's, read inside the pass: the PCSX-Redux
recording of Zeto's Poisonous Bubbles (`garmel_zeto_pre_poisonous_bubbles`) shows `453` on the
`0x28` pass's second vsync and `526` on the first `0x29` pass's third, each before the pass
ends, against the table's `595` on the engine's `0x28` pass. So the seat prices that pass
again once the census has counted it (`World::reprice_opening_pass_on_census`, the push redone
from the ring as it stood before it). A film no gate seeds a ring on (the seeded spells and
the casts filmed from a gate outside the strike loop) runs on from the capture state's own ring
instead of the lead-in's table entries: the driver reads it off the state
(`0x80084098`, cursor `0x8007B758`) as `LEGAIA_FILM_COST_RING`. Zeto's ring holds `353` to `465`,
so its opening passes run retail's step `2` and the film reads `.883` against `.829` on the lead-in's entries; Devil Pump's
holds `529` to `558`, which keeps Multi Cutter's opening on retail's `3`, where standing the
lead-in on the opening frame's census price drops it to `2`. A harness seat.

The span law takes the same seat in the lead-in (`LEGAIA_LEADIN_SPAN_LAW=1`): its longer
frames re-deal the rounds the replay plays to the gate, and under it Gilium's, Warhalf's,
Slippery's and Topaz's strike films recorded nothing (Warhalf's replay won the fight in round
3). Held to the gate, all four record on their default reading. The span law then carries the
CD stop watch's wait into the film: Tri-Somersault's `0x1E` runs `736` vsyncs for retail's
`734` (`589` by default) and Dragon Fangs' `355` for `352`. The vsyncs alone move little,
since a film pairs on the game clock, and the steps the frames read are the census's to fix:
the arts agree with retail's step on `.837` of their game time by default, `.846` under the
law alone and `.947` under the law and the census. One build, both seats held to the gate
(image mean, cue mean):

| Set | Films | Default | Span law | Census and span law |
|---|---:|---|---|---|
| Player arts | 20 | `.9316` / `.9982` | `.9333` / `.9911` | `.9358` / `1.0` |
| Monster strikes | 65 | `.9825` / `.9996` | `.9825` / `.9996` | `.9839` / `.9996` |
| Seru casts | 29 | `.9612` / `1.0` | `.9611` / `1.0` | `.9611` / `1.0` |
| Enemy casts | 109 | `.9374` / `.9985` | `.9347` / `.9939` | `.9366` / `.9972` |

Under the law alone the enemy casts' step agreement falls (`.820` against `.845`), Death Game's
film `.834` against `.928` and Aluru's cannon `.886` against `.952`. Three things stood between the
two together and the default, and each is closed:

- **The scanline wash.** PROT 0898's colour wash in its scanline modes (`ctx[+0x27D]` `1` /
  `2`) builds every screen line on the CPU (`FUN_801F2410`, `0x801F2958..0x801F2D20`: a
  `236`-instruction body with two `div`, two `mult` and a `POLY_FT4` linked per strip
  through `FUN_8003D2C4`, for each of `224` lines), work the census does not count, since
  the wash is a screen layer. About `580` cycles a line on PCSX-Redux is `60` hblanks a
  frame (`SCANLINE_WASH_WORK`). Without it Genocidal Cannon's caster close-ups (arms 6, 7, 9
  and `0x0B`, about `500` primitives) priced `217` on the census, `603` under the line's
  polls, step `3` where every retail frame runs `4`; arm 6's rings then drew on more passes
  per game tick and the black core outgrew retail's. Both Genocidal Cannon films read
  `.991` / `.992` with it and `.936` without, level with the table. Grade `disassembly`
  for the loop, an instruction count for the price.
- **A spent line in the Done band.** The census prices a cast's tail frames under retail's,
  so a voice line covers more of the port's passes than of retail's and loads `0x51` on
  step `4` where retail's runs `3` (Scythe Wind, Water Crystals, Terio Punch). The Done
  band's cut to the line's span on retail's frames
  ([a voice line loads no Done-band frame](#a-voice-line-loads-no-done-band-frame)) runs
  under the law too.
- **The cue tolerance.** A cue's distance on the engine side is counted on its game clock:
  a frame's overrun ticks drain no game time (`Side::live_clock`), as retail's game clock
  spreads a slow frame's step over its vsyncs, so a cue keyed on the next pass of an
  eight-vsync frame does not read a pass late (Astral Wave's `0x2B`). A harness rule.

The stills take both lead-in holds (`battle_run`'s child, and the headless seed runs the
table and the default overrun), so a still's replay reaches its capture on the rounds it
always did: `battle_doman_freed_strike`, `_jou_aluru_v3_strike`, `_jou_freed_v3_strike` and
`_nilboa_lava_face_strike`, which drew no frame under the law, read their default. On that
tree, one build (image mean, cue mean, step agreement):

| Set | Films | Table, one-vsync overrun | Census and span law |
|---|---:|---|---|
| Player arts | 20 | `.9320` / `.9982` / `.837` | `.9357` / `1.0` / `.947` |
| Monster strikes | 65 | `.9825` / `.9996` / `.954` | `.9839` / `.9996` / `.959` |
| Seru casts | 29 | `.9639` / `1.0` / `.990` | `.9639` / `1.0` / `.990` |
| Enemy casts | 109 | `.9386` / `.9985` / `.845` | `.9401` / `.9995` / `.888` |

The `battle_` stills read the same on all `386` (`.9929`). Every set holds or rises and no
cue falls, so both are on by default (`WorldToggles::battle_poly_frame_cost`,
`battle_frame_span_law`; `LEGAIA_BATTLE_POLY_COST=0` / `LEGAIA_BATTLE_FRAME_SPAN=0` lower
them on a native session). Single films still part both ways: Caruban's Fire Breath
`-.042`, Aluru's cannon `-.036`, Super Ironhead `-.037`, Lizard Tail `-.02`; Poisonous
Bubbles `+.080`, Noa's chain `+.055`, Fissure `+.052`, Dragon Fangs `+.040`.

The Seru band's two tail states keep the table under the census like the band
(`0x37` / `0x38`, `World::push_frame_cost`): their own frames' work sits under the step-`2`
edge on every Seru film (retail's `172..370` hblanks), and retail still runs them at `2` and
`3` off the band's frames left in the ring, which the band's arm tables stand in for with their
step alone; priced, `0x38` agrees on `.800` of its game time against the table's `.943`.

It stays opt-in (grade `capture`): the arts' image mean still falls `.0005`, and single films
fall past the noise of two retail runs, all on the cast's own frames with the lead-in held.
Genocidal Cannon (both films, `-.054`) parts in capture phase `6` (`.754` against `.993`) though the
band's arms keep their table; Caruban's Fire Breath (`-.040`) in its Done band `0x51`; King
Frog's strike (`-.025`) and Super Ironhead (`-.026`) sit on the step-`4` edge, where the census
reads retail's frames within a few hblanks of the rung (King Frog's `0x1E` alternates `700` and
`714..719` priced, as retail's does, the table holding `700`), and which pass lands on which
side is the frame-to-frame noise no cost model holds.

Under the window's count, the three cases the table missed come right priced. Tail Flare's flight `0x2B` links some
`3900` polygons on a full party (work near `760`, step `4` from the first frame, as retail's
ring holds it), so its two homing slots land on one frame and the film's cues read `1.0`
against `.933` on the table. Neo Star Slash's capture arms run retail's long frames under the line, the
drive word clears where retail's does, and Noa's death shout plays as the CD clip (`1.0` against
`.957`). Kiss of Death's arm 4 drops from `4` to `3` within two passes of retail's when the
line's read ends, with no per-arm pass count (`CAPTURE_ARM_READ_TAILS` still serves the
unpriced clock). The film sets, one binary run three ways (film mean, then cue mean), with a
persisting cast frame reading its page by the frames' starts
([renderer port](renderer-port.md#a-casts-frames-build-on-earlier-ones)):

| Set | Films | Default | Span law | Law and priced frames |
|---|---:|---:|---:|---:|
| Enemy casts | 107 | `.9183` / `.9982` | `.9151` / `.9935` | `.9190` / `.9844` |
| Seru casts | 29 | `.9234` / `1.0` | `.9234` / `1.0` | `.9225` / `.9754` |
| Player arts | 17 | `.8704` / `.9976` | `.8686` / `.9976` | `.8893` / `.9923` |

Priced, the arts gain most: their strike states run retail's slow frames (Tri-Somersault's
`0x1E` takes `720` ticks for retail's `734` vsyncs, `582` on the table; Vahn's chain `106` for
`121`, `89`), the chain films rise `.03` to `.09` and Super Ironhead reads `.857` against `.796`. Pricing
also takes back what the law alone loses on Element Change (`.954` by default, `.807` under
the law, `.960` priced) and Death Game (`.933`, `.838`, `.935`), and the three Thunder Storm
films sit within `.01` of the default once the page two frames back is read by the frames'
starts (`.85` read by their ends). The film means come out level or higher on the enemy casts and the
arts, but against the default the enemy casts drop six cues and gain two, the Seru casts drop
one and the arts two, so the pricing stays opt-in.

What still loses, by film (grade `capture`):

- **Rolls dealt again.** Astral Slash's arm 4 plays a miss's `0x54` and four `0x27F` in
  retail and a hit's `0x51` and four `0x0C` priced, and Megaton Press's victim reads `880` HP
  priced, `878` by default and `884` on retail: the longer frames reach the casts' rolls on
  other words. `0x8E` (`.286` priced, `1.0` by default) is the film its `--rand-track` seat was built for.
- **Terio Punch's arm 7** (`-.165`, three cues seven ticks late). Its frames cost `3387`
  hblanks on a plain recording as on the `--cd-trace` one, about `1220` of work under the
  polls, steady through the arm; the engine's priced work climbs `450` to `650` through the
  arm and peaks early in arm 8, where retail's falls to `160`. The burst of some sixty records
  is live in both, and what retail spends on it beyond its polygons is not found.
- **Megaton Press's arm 9** (`.459` priced against `.636` at the same game clock): beside the re-dealt
  scatter, the pink ground glow under the strike draws dimmer through the arm priced.
- **Not read further:** Plasma Strike's arm 5 hits and Fatal Decision's three extras in arm 12,
  both in capture arms that overrun priced.

<a id="where-a-slow-frames-vsyncs-go"></a>

**Where a slow frame's vsyncs go.** No battle routine waits on its own: no battle overlay
calls `VSync` (`FUN_8005FB84`) or `DrawSync` (`FUN_80058104`), and the forced step `gp+0x5D8`
and the floor `0x8007B9D8` have no writer that runs in a battle (`jal` scan of every image,
`find-gp-relative-refs.py 0x5d8 --prot` and `--va 0x8007b9d8 --prot`). So a battle frame that
runs past its step does so on its cost alone, and the slow frames the films part on are work
and the CD stop watch, read off `--cd-trace` recordings
([`cd-poll-steps.py`](../../scripts/ci/cd-poll-steps.py)'s frame split):

- **Tri-Somersault's `0x1E`** (`210` vsyncs over its steps). The three arts-voice clips
  (`ReadS` `47`, `208` and `394` vsyncs in, `Pause` at `130`, `284` and `590`) poll `840` to
  `1040` times a frame. Their frames' work is `700` to `940` hblanks, the polls take them to
  `2000`..`2600`, eight to eleven vsyncs a step-`4` frame. Off the law a loaded frame runs one
  vsync past its step (`587` ticks for `734`); under it the state runs `722`.
- **Element Strike's arms 6 and 7** (`battle_rugi_rogue_pre_rogue_flame`). Rogue's line polls
  from arm 1 to the middle of arm 7. Through arms 1 to 5 the frames' work is `225` to `295`
  and they cost `630` to `815`, inside step `4`; the burning bodies of arms 6 and 7 lift the
  work to `780`..`1000`, and the polls take the frames to `2100`..`2800`. The golem's clip
  gains `8` a pass on both sides (rate `4`), and its `56` passes span `483` vsyncs in retail.
  A capture band's line loads the frame at the item's floor by default, so its frames run
  four or five vsyncs; priced from their polygons (opt-in) they load by their work.
- **The Super Arts' slow motion** is [a party member's ghosts](#a-party-members-ghosts): a
  cost the engine prices, on by default.
- **The monster strikes' step-`4` passes** (Neo Grude, Nova, Gel Frog). Their frames sit
  at the clamp, `690` to `720` hblanks, and a pass reads `4` only when its own frame passes
  `0x2D0` raw: a cost within some `30` of the rung, which no table row resolves. The camera
  gains `yaw_inc * step` a pass on both sides.

Grade `disassembly` for the absence of a wait, `capture` for the four splits.

A capture recovers only its newest sixteen frames. `gp+0x480` counts frames and
the libetc vsync count `0x8007A894` counts vsyncs, but the frame counter
restarts somewhere no `SCUS_942.54` store shows (only its increment at
`0x80016BA8` is there) and nothing records the vsync count beside it. Two
captures of one session show how mixed the steps are:
`player_steal_skeleton_pre` to `_banner` is `304` vsyncs over `115` frames.

**Port.** The engine ticks once a vsync, which keeps every per-vsync rate
whatever the step; the step only places the frame boundaries.
`BattleFrameClock` groups the ticks into frames - two vsyncs by default - for
the root-motion carry and the camera (`BattleCamera::set_frame_step`). The
camera keeps every tween's length in display frames: a step fires every `step`
vsyncs, the walker scales each increment by it, a tween armed over `a3` frames
lands in `a3 / step` steps (`frames_to_steps`; `steps_of` for the glides
authored in default-step steps), and the idle orbit turns `2 * step` a step.

Outside a summon band a frame runs the frame driver's own law over a measured cost
([what the ring holds](#what-the-ring-holds)). Inside a band, each module arm runs
on a step read off a retail recording of the cast
(`legaia_engine_cast::cast_module_frame_step`, `World::apply_cast_arm_frame_step`):
a band opens at `1` and its whole-screen arms read `4` on PCSX-Redux, where a voiced arm's
frames carry the [CD stop watch](#the-cd-stop-watch); the players' timing reads the same arms
at a console's CD response time. The table is a measurement
standing in for the frame's cost, not game data and not a model of the cause, and
the [next section](#what-the-arm-step-table-is) says how far it holds.
The capture band reads a second table of the same measurement
(`capture_arm_frame_step`), keyed on the action id because one module's bodies differ,
off harvest-state casts: its arms read `3` or `4` on the emulator's cost model where the
default is `2`, and an arm that seats a record every pass seats half as many at `4`
(V-Windhash's blade trail; [cast-module](cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)).
The enemy cast films add the casts the harvest states never reached, and a cast no
recording names runs its arms past the setup at `4`
([the capture band against the films](#the-capture-band-against-the-films)).
A replay that knows retail's step installs it
while the action SM sits in one state (`World::seed_battle_frame_step`). The pass that leaves
that state hands the frame back to the ordinary step, and the arm tables and the ring own it from
there: a seed on `0x33` once held a summon's whole band on the ordinary step. The
retail-compare drive does so for a replayed cast caught in the summon close-up
`0x33` / `0x34`, where each pass re-arms case `0x12`'s three-frame tween: at
step `3` the walker lands it every pass, at `2` it trails
([retail-compare](../tooling/retail-compare/battle-camera-ease.md)).

<a id="a-pass-runs-on-the-step-the-frames-before-it-left"></a>

**A pass runs on the step the frames before it left.** The frame-end pass
stores the new step to `0x1F800393` (`0x80017130..0x8001715C`, floor at
`0x80017198`), waits `VSync(0x1F800392)` (`0x800171B0..0x800171C0`), and only
then copies the new step into `0x1F800392` (`0x800171D8`). So the frame the
pass just ran is waited out on the step that pass ran at, and the step its own
cost raised belongs to the next pass, which both drains its timers by it and is
waited out on it. A pass's step and its frame's length are one value, read off
the ring through the frame before it. The first frame of an expensive draw
therefore runs on the cheaper step: Caruban's Fire Breath on a full party runs
its `0x29` frames near `450` hblanks (step `2`), its first `0x2B` pass on step
`2`, and the next passes on step `3` once that pass has cost `550`; deeper into
the breath its frames reach the `0x2BC` clamp and the step goes to `4`
(`battle_rugi_caruban_3_fire_breath_mid_cast` and its recording). On a lone
Vahn the same breath costs about `505`, under `0x1FF`, and stays at `2`
(`battle_rikuroa_caruban_fire_breath_mid_cast`). `FrameCostRing::push` keeps
this order: it stores a pass's cost and returns the step of the next one, and the
engine installs that step when the next pass opens its frame
(`BattleState::pending_frame_step`, taken by `World::battle_sm_pass_due` and the
per-pass claims beside it, and only by a claim of a later frame than the one that left
it), so the pass that raised it is still waited out on the step it ran at. The effect
scene graphs claim the pass's own frame in the frame tail, after the pass has run
(`World::summon_fx_pass_vsyncs`, `World::action_fx_pass_vsyncs`); taken there, every new
step re-timed the pass that raised it. An arm table's step is the arm's own frames'
cost and goes through the ring the same way, so a dearer arm's first pass runs on the
step the frames before it left and the arm's own step opens its second pass, as
retail's ramps read: Nova's arm 3 runs `1` then `4`, Vera's arm 4 `2`, `2`, `2` then
`4`, Palma's arm 5 `2` then `4`. A cheaper arm after a dear one runs the ring's step
until the dear entries leave it ([below](#what-the-arm-step-table-is)). Spanning a pass's own frame with the step its push returned shortened
every ring-driven step change by a pass, and spanning it with the step read before
the push (with the pass's timers still on the older step) left the pass's drain a
step behind its frame.

<a id="what-the-ring-holds"></a>

**What the ring holds.** `FUN_800173BC` reads the hblanks since the last vsync
(`VSync(1)`, stored at `gp+0x3A8`), waits on `DrawSync(0)`, and reads them again
(`gp+0x3AC`, the value it returns): an entry is `max(cpu, gpu of the last table)`.
Across the library's PCSX-Redux battle states the two words agree on `.997` of them,
so on that machine the entry is the CPU's time alone and the GPU has no cost. Mednafen
states do show a gap, up to `127` hblanks.

PCSX-Redux's source says why. Its interpreter adds two cycles an instruction
(`Emulator::BIAS`, `src/core/psxinterpreter.cc`) and one more for each data load and
store through the memory map (`src/core/psxmem.cc`), with no cost for a GTE operation;
a GPU ordering-table DMA completes after as many cycles as the chain holds words
(`scheduleGPUDMAIRQ(gpuDmaChainSize(..))`, `src/core/gpu.cc`), and the GPU status word
always reads idle. Fill area, semi-transparency and primitive setup cost nothing, so
`DrawSync(0)` returns at once: a profile of `party_basic_attack_vs_gobu_gobu` puts
`0.1` hblanks of each `326`-hblank frame inside `FUN_80058104`. On Mednafen a field state
can be GPU-bound as a battle can: `keikoku_chest_pre` reads CPU `236` and entry `287`
(the table model `270`), `zenoir_summon_mid_cast` CPU `141` and entry `268`.

<a id="what-a-real-consoles-frame-costs"></a>

**What a real console's frame costs.** The window both words measure opens at the frame
end's `VSync(n)` (`0x800171C0`; libetc's `VSync(1)` counts hblanks since the last call that
waited). Right after it the flip puts the display and draw environments and hands the GPU
the table the pass just built (`DrawOTag` at `0x80017288`). The next pass runs while the
GPU draws that table; at its own end `VSync(1)` (`0x800174CC`) is the CPU's finish,
`DrawSync(0)` (`0x800174D8`) waits for the table, and the second `VSync(1)` (`0x800174E0`) is
the entry. So the entry is `max(cpu, dma + draw of the previous pass's table)`, both counted
from the same vsync.

How each emulator times both halves, from its source, is in
[emulator timing](../tooling/emulator-timing.md). On mednafen the model to use is its own
rules (`gpu_cost.py`'s `med_ot_cost`), which read the GPU-bound entries `0.9` hblanks
under at the median over `303` passes; the DuckStation costs below read `20` over.

The GPU half has a model with no free constant
([`scripts/mednafen/gpu_cost.py`](../../scripts/mednafen/gpu_cost.py), the same in the probe
library's `gpu_cost.lua`). It walks the table and prices each command on the v2 GPU's
measured costs as DuckStation's `gpu.cpp` records them: polygon setup by kind, a cycle a
shaded or textured pixel, half one for a flat one, a per-row term, rectangles by texture
depth, the fill. Each list node costs its DMA header and block (`dma.cpp`). A scanline is
`3413` video cycles, `3413 * 7 / 11` CPU cycles (psx-spx).

Measured frame by frame on mednafen
([`frame-cost-film.py`](../../scripts/mednafen/frame-cost-film.py)) over seven states, the
GPU bounds `384` passes. On them the entry reads the model `8` hblanks under it at the median
(tenth to ninetieth percentile `-28` to `-1`), and `.86` of them land within `25`. Of the
`390` passes the CPU bounds, the model passes the entry by more than `25` on six. Mednafen's
GPU wait is the table's drawing, not an emulator quirk.

On PCSX-Redux, whose GPU is free, the same model goes over the CPU's word mostly on a lone
member. A lone Vahn's strike (`0x20`) reads CPU `342` against GPU `396`, both step `2`. In a
summon band's light arms it reads `175` against `254`, which is step `1` against `2`.

[`frame-cost-agreement.py`](../../scripts/ci/frame-cost-agreement.py) runs the step law over
three costs and scores each against the step the emulator stored. `cpu` is `gp+0x3A8`
alone, `cpu+gpu` is `max(cpu, model)`, and `entry` is the emulator's own ring entry, the
ceiling the pass pairing allows:

| Recording | Emulator | Passes | `cpu` | `cpu+gpu` | `entry` |
|---|---|---:|---:|---:|---:|
| `zenoir_summon_mid_cast` | mednafen | 127 | `.748` | `.991` | `.991` |
| `theeder_summon_mid_cast` | mednafen | 91 | `.800` | `.867` | `.880` |
| `party_battle_gobu_gobu` | mednafen | 102 | `.826` | `.953` | `.988` |
| `cort_guilty_cross_mid_cast` | mednafen | 111 | `.989` | `.989` | `.989` |
| `battle_melee_hit_spark`, `terra_party_battle`, `noa_levelup_fight_pre` | mednafen | 343 | `1.000` | `1.000` | `1.000` |
| `party_basic_attack_vs_gobu_gobu`, Zenoir `0x86` | PCSX-Redux | 547 | `.996` | `.755` | `.996` |
| `party_basic_attack_vs_gobu_gobu`, Theeder `0x82` | PCSX-Redux | 513 | `.998` | `.811` | `.998` |
| `chitei2_cort_pre_guilty_cross`, `0x37` | PCSX-Redux | 296 | `.996` | `.993` | `.996` |
| `battle_tunnelb_gel_frog_strike`, `battle_dolk_drake_ghost_strike` | PCSX-Redux | 199 | `1.000` | `1.000` | `1.000` |

The split between the emulators is the CPU's, not the GPU's. A GPU wait only adds
(`max`), so mednafen reading a frame below PCSX-Redux means its CPU is cheaper. It is: the
CPU word of a full party's action reads `460` to `510` on mednafen against the table's `545`
to `622` (about `.8`). PCSX-Redux charges every instruction two cycles (`BIAS = 2` in its
interpreter), where mednafen models the instruction cache and memory waits. The retail interpreter's
console clock, Mednafen's model with the GTE's latency in, runs a battle pass at `.93` of
PCSX-Redux's cycles (sd `.02` over the strike and arts states;
[a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)), and a
twelfth of a pass is the CPU waiting on the GTE. No hardware document gives the game's own
cycles per instruction, so that half stays open
([open threads](../reference/open-rev-eng-threads.md)).

A CD wait is a third term, and on PCSX-Redux the largest. Guilty Cross's arms 1 to 3 read
`1632` to `1700` hblanks of CPU on PCSX-Redux (step `4`) and `646` to `660` on mednafen (step
`3`), with the GPU near `540` on both. The arms play the cast's voice (`XA22`). What spends
them is the clip's stop watch, below.

<a id="the-consoles-clock"></a>

**The console's clock.** `WorldToggles::battle_console_frame_cost`
(`LEGAIA_BATTLE_CONSOLE_FRAME_COST=0` lowers it, on by default) prices a census-priced frame
on the CPU a console's or Mednafen's timing names. The census's prices are PCSX-Redux's
cycles, and the two machines part by routine, not by one factor
([a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)).
`console_cost` holds each of the grounded table's terms on the console clock, with
eighteen hblanks of interrupts a vertical blank; the pricing in force keeps its level and
takes the frame's own ratio of the two tables (`console_cost::rescale`), and the grounded
pricing reads the console table itself. On Mednafen's timing the clip's polls take `.22` of
the frame and its entry is the larger of that and the drawn table's GPU wait
(`WorldToggles::battle_mednafen_gpu_wait`). A console waits on its GPU too, but pricing the
drawn table keeps a CPU copy of every mesh, so the play hosts leave that half off. The
PCSX-Redux timing reads none of it.

The case is the Evil Medallion's Rage string (`evil_medallion_rage_battle`), five bodies and
two ghosts in view. Seated in the interpreter, its frames under two ghosts cost `745` to
`757` hblanks on PCSX-Redux's clock with interrupts in, about `765` to `777` as a PCSX-Redux
ring reads them, and the census prices them `767` to `775`: it counts retail's bodies and
ghosts and prices them right, on the wrong machine. Mednafen's entries are `714` to `726`,
on either side of the `0x2D1` rung. Over the string's
`0x1E` the port runs `30` frames of `85` on step `4` to the recording's `30` of `86`, where the
PCSX-Redux price runs `60` of `74`. On the steal (`player_steal_skeleton_pre`) the frames
under the shouts price `469`, `443` and `437` where Mednafen reads `469`, `443` and `431`,
and its three strikes span `248` vsyncs to Mednafen's `249`, where the PCSX-Redux price
spans `240`.

Three parts of a Mednafen pass fall elsewhere than at its edges, each read off
`frame-cost-film.py`'s rows, which log the CD controller's own counters beside the frame:

- **A shout loads its own pass.** The clip player's `CdlSetloc` goes out `83` hblanks into the
  steal's commit pass (`20` and the `63` of its `"ME"` decode, the interpreter's clock at
  `FUN_8003D53C`). The sequencer `FUN_8003D764` sends nothing while the `CdlSeekL` runs; it
  completes about `200` hblanks later, `52` of them the sled's travel from `XA1` to `XA2`, and from
  there every command goes out of the last one's interrupt, the read's own as the stop
  watch's after it. The `Pause` goes out `79.5` vsyncs past that point on a `75`-vsync clip. So the
  commit pass costs `484` and `496` hblanks where its own work is `441` and `444`. Port:
  `battle_cd_drive::mednafen_clip_open_cycles` / `mednafen_clip_load_cycles`,
  `World::time_mednafen_shout`.
- **A pass waits on the table before its own.** The GPU draws the last pass's table while this
  one runs. The census prices a pass on the frame drawn last, so the wait beside it is the
  frame's before that (`BattleState::waited_table_cost`). As the steal's ghosts leave, the CPU word
  falls `495`, `416`, `346` and the entry `520`, `516`, `467`.
- **A cue keys where the work ends.** The frame end drains the sound ring before it waits
  ([the drain's vsync](audio.md#a-ring-cue-keys-at-its-frames-end)).

With all three the steal's passes run retail's state, step and vsync through both shouts. Rage's
entries ride the `0x2D1` rung, so its whole-mix row still moves with a hblank of the price (`.71` to
`.85` on two builds a hblank apart).

| `audio-pcm.py` row | PCSX-Redux's price | Mednafen's clock, polls, GPU and drain | On the recording's steps |
|---|---:|---:|---:|
| Rage, `cast_corr` / `cast_core_corr` | `.4228` / `.7129` | `.7137` / `.9903` | `.7466` / `.9769` |
| Steal, `cast_corr` / `cast_core_corr` | `.8002` / `.6530` | `.8367` / `.9040` | `.8367` / `.8967` |

Of the other cast states Mystic Circle's `cast_core_corr` falls `.977` to `.967`, the melee spark's
`cast_corr` `.9996` to `.9970` and Theeder's `.9644` to `.9623`; Final Crisis, Freed, Zenoir and
Slippery rise by up to `.003`. Grade `capture`.

<a id="the-console-twin"></a>

**The console twin.** The rescale keeps the fitted price's level, and on the Rage string that
level is the fitted price's own error, not the frame's. Seated in the interpreter
(`retail-exec battle-cost --frame-image --mode console`), twenty frames of a Mednafen RAM film of
the string read Mednafen's CPU word to about two hblanks at their console cycles plus eighteen a
blank (`740`, `721`, `722`, `714`, ... against the interpreter's `739`, `723`, `724`, `717`). On
PCSX-Redux's clock the grounded table's work matches the interpreter's on the same kinds of
frame (one ghost `732` against `736`, a burst's tail `724` against `721..729`, no ghost `641`
against `638`), and the fitted price stands `6` to `22` hblanks over it, most of it in the frame's
base. Rescaled, the step-edge frames price `720..731` where Mednafen runs `709..719`: the port's
`0x1F` strike ran `16` passes over `62` vsyncs to retail's `17` over `65`, and every cue after it
keys early.

`WorldToggles::battle_console_twin_cost` (`LEGAIA_BATTLE_CONSOLE_TWIN=1`, off by default) prices
a census frame on the console twin `console_cost::frame_hblanks` alone. On the string `0x1F` runs
`17` passes over `64` vsyncs, and held half a second at a time against the cast's core recording
the cues' mean lag falls from `1.29` vsyncs to `.82`. The `cast_corr` row, scored at one offset
for the whole cast, falls `.8493` to `.4558` (`cast_core_corr` `.9922` to `.9904`); no other
`audio-pcm.py` row moves, and PCSX-Redux's timing does not read the toggle, so it stays opt-in.
Grade `capture`.

Where the fitted price's excess sits, on a no-ghost frame of the string's `0x1F` (the port's census,
both pricings; the grid against `FUN_801D02C0`'s own `189812` cycles in the interpreter): the ground
grid's `74 + .29` a cell reads `108.8` hblanks over `120` cells where the walk costs `88`, the primitive
units `432.6` against the leaves' paths `414.5`, and the object units `52.6` against `69.8` of dispatch
calls, body draws and decodes, `+17` in all. These are the fit's allocation, not a missing routine: on
PCSX-Redux's clock the fitted total reads the ring, whose interrupt level on this fight the grounded
table leaves out, so the PCSX-Redux films keep the fitted line ([priced unit by unit](#priced-unit-by-unit)).
The cues' one-vsync-early stretch from the `0x1F` strike on is the frame step's: on Mednafen's own steps
(`cast_steps`) it keys on retail's vsync, while the `0x1E` strike's cues stay two vsyncs late on either
clock. Grade `capture`.

<a id="the-cd-stop-watch"></a>

**The CD stop watch.** The clip player `FUN_8003D53C` hands the drive to the sequencer
`FUN_8003D764`, installed as the CdSync callback, and from the clip's start that callback polls
the head until it passes the clip's end sector (`gp+0x974`). Its state word `gp+0x928` picks the
arm (the jump table at `0x800111C4`): on a command's completion one arm issues `GetlocL`
(`li a0,0x10` at `0x8003D984`, the state up one); the next converts the reply to a sector
(`FUN_8005C42C` at `0x8003D9D0`) and, short of the end, issues `GetStat` and steps the state back
(`0x8003DA10..0x8003DA28`), or past it moves to state `9`, the `Pause`. Every command goes out from
inside the CD interrupt (`FUN_8005DAB0`'s completion callback, `jalr` at `0x8005DB54`), so the
polls run back to back for the whole clip and take whatever share of the CPU the drive's response
time leaves them. The frame's own work runs in the gaps, and the frame stretches by the share.

The cast probe's `--cd-trace` (breakpoint core) logs each libcd command, each CD interrupt from
the exception vector `0x80000080` to the dispatcher's exit, and the frame's `VSync(n)` return
(`0x800171C8`) and CPU-done mark (`0x800174CC`), the window the cost words measure, each with the
CPU cycle. On Freed's cast from the Gobu Gobu opener arms 3 to 17 run `278` to `1204` polls a
frame, `GetStat` and `GetlocL` in turn from `0x8005C10C` with `FUN_8003D764` the completion
callback each time: one every `5390` cycles, `1838` of them from the vector to the dispatcher and
`1480` inside it. PCSX-Redux answers every command `0x800` cycles after it (`cdrom.cc`,
`AddIrqQueue(m_cmd, 0x800)`), so the polls take about two thirds of its CPU, and a voiced frame's
work, its cost less its CD interrupt time, is about a third of what it costs: `403` of arm 4's
`1170` hblanks, `1058` of arm 8's `3073`. The ring law over each frame's traced cost gives the
step the recording stored on `.999` of the band frames of all 29 Seru casts.

A console's `GetStat` answers in `0xC4E1` cycles on average (psx-spx, CDROM response timings;
`0x4A73` to `0x3115B`), twenty-five times PCSX-Redux's. With the same interrupt work a poll the
polls take about `.065` of a console's CPU, so a voiced frame costs its work over `.935`. Mednafen
reads the arms there: on `freed_summon_mid_cast` (another fight, a full party) Freed's arms 3 to 6
cost `384`, `375`, `313` and `341` hblanks, where the work of the same arms on PCSX-Redux is `408`,
`403`, `309` and `326`. Re-read at the console's share, the nine summons the mednafen frame-cost
films cover agree with mednafen's per-arm steps on `.69` of the band's vsyncs, against `.13` for
the PCSX-Redux table, and the agreement does not move for any share from `0` to `.10`. What is
left is mednafen's side: its CD-seek arm 2 reads `3` where PCSX-Redux's reads `1`, and its full
parties' light arms run a step higher. Guilty Cross's arms read `3` at the console's share, as
mednafen's ring does.

Mednafen's CD answers between the two: an argument-free command `20815..23815` cycles
after it, and its polls take `.22` of its CPU, measured on the same frames with the CdSync
callback cleared ([emulator timing](../tooling/emulator-timing.md#cd-response-psxcdccpp)).
So a Mednafen still's image child runs Mednafen's own timing (`CdTiming::Mednafen`) unless
the parent names another, as a PCSX-Redux still's runs PCSX-Redux's whatever the parent
names (`retail_compare_image.rs`). A summon band a Mednafen recording covers end to end
reads that recording's steps (`MEDNAFEN_ARM_STEPS`: Theeder's `3`, `1`, `1`, `2`, `2`,
`3` on arms 5, 7, 8, 9, 12 and 13, between the console table's `2` and PCSX-Redux's `4`);
every other frame prices as a console's. Over the corpus's `62` Mednafen battle stills:

| State | PCSX-Redux's timing | Console's | Mednafen's |
|---|---:|---:|---:|
| `theeder_summon_value_rows_rising` | `.842` | `.804` | `.842` |
| `theeder_summon_value_rows_parked` | `.916` | `.913` | `.916` |
| `cort_guilty_cross_mid_cast` | `.985` | `.989` | `.989` |

and no other channel of any of the `62` moves. Theeder's two frames are not held by the step:
at Mednafen's steps they read as at PCSX-Redux's. What held them was the victims' ground: the
replay knocked two Giliums back a second time from where the capture held them, and seated on
the same cast's `0x33` grounds both read `.999` ([retail-compare](../tooling/retail-compare.md#battle-states)).

The item and Spirit clips run the same stop watch, so the clamp they hold PCSX-Redux's ring at is
the same artifact: `XA_STREAM_FRAME_COST` (`1063`) is a frame of about `370` hblanks of work over
the third of the CPU the polls leave. So the arm tables' whole-screen `4` is, on most voiced arms,
PCSX-Redux's CD timing and not the draw. Grade `disassembly` for the stop watch, `capture` for
both emulators, `docs` for the console.

<a id="where-a-lines-clamp-ends"></a>

**Where a line's clamp ends.** A capture-band module's line loads the frame from its `CdlReadS`
to its `Pause`. The clip player puts the end sector `ceil(span * 2.5)` past the start
(`(span * 150 + 0x95) / 60`, `0x8003D698..0x8003D6D8`), the drive's double speed over the
span's vsyncs; the stop watch converts each `GetlocL` reply to a sector and, once it passes
the end (`slt v1,v1,v0` at `0x8003D9E0`), steps to state `9`, whose arm sends `Pause`
(`li a0,0x9` at `0x8003DA6C`). The module issues `CdlSetloc`, `CdlSeekL`, `CdlSetmode`,
`CdlSetfilter` and `CdlReadS` on the dispatch's own vsync, so the read runs from the cue. On
PCSX-Redux the head runs behind the clock, the emulator deferring a sector while a poll's
interrupt is pending. Twelve `--cd-trace` recordings of the enemy films' lines read the
`Pause` `13` vsyncs plus `13` a thousand of the span past it, each within one vsync of the
fit:

| Line | Span | `CdlReadS` to `Pause` |
|---|---:|---:|
| Death Game's second (`jou_puera_v3_death_game`) | `180` | `195` |
| Thunder Needle (`nilboa_koru_pre_thunder_needle`) | `408` | `427` |
| Death Game's first | `425` | `443` |
| Curse All (`battle_kor_dead_bone_curse_all_mid_cast`) | `447` | `466` |
| Clone (`battle_deroa_jette_clone_mid_cast`) | `473` | `492` |
| Call Wave (`garmel_zeto_pre_call_wave`) | `479` | `498` |
| Spore Gas (`teien_berserker_pre_spore_gas`) | `522` | `542` |
| Medusa's Glare (`battle_korb2_medusa_glare_mid_cast`) | `539` | `559` |
| Neo Star Slash (`gaza2_card_pre_neo_star_slash`) | `849` | `874` |
| Lapis Wave (`battle_deene_lapis_lapis_wave_mid_cast`) | `1061` | `1088` |
| Rogue Wind (`rugi_rogue_pre_rogue_wind`) | `1292` | `1321` |
| Megaton Press (`nivora_duel_pre_megaton_press`) | `1437` | `1469` |

The frame cost ends with the polls: Call Wave's frames read the clamp from vsync `37` to
`530`, three after its `Pause`, and the step falls from `4` to `3` on the next pass, the
clamped entries reading `3` in the ring. Port: `frame_clock::xa_read_tail_vsyncs`, the load
window a capture-band module's line opens (`World::arm_battle_xa_load_window`); the cue
funnel's clips keep [`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch), which counts their seek.

The arm tables do not see the line end. A capture arm's [table step](#what-the-arm-step-table-is)
is what retail's frames ran under it, and where the line ends inside the arm that is the
clamp's `4`; held at the table, Call Wave's arm 2 ran `4` to the end of the arm, forty vsyncs
past retail's drop, and every ring the arm seats ran a step long
([renderer port](renderer-port.md)). An arm whose `4` is the line's alone
(`cast_module_frame_step::CAPTURE_ARM_LINE_CLAMPS`, ten arms read off the enemy films: past
the line retail's frames run `4` on under a tenth of their vsyncs) prices its own work once the
line stops loading (`World::stage_pass_frame_cost`). No pass count holds that edge: the line
is a span of vsyncs, and the two Zeto Call Wave films drop on other passes. The arms a line
ends inside that keep their table are work: Thunder Storm's arm 6 runs `4` on `.98` of its
frames past the line, Chaos Flare's arm 8 on all of them, and priced on the census both fell
(the three Thunder Storm films `-.019` to `-.023`, Chaos Flare `-.019`). Big Wave's arm 7 and
Power Up's arm 2 take the row and still run `4`: the census prices their frames past the line
at `890` and `720`, over retail's. Grade `disassembly` for the end sector and the `Pause`,
`capture` for the tail and the arms.

The same recordings fix two lines. The split body of PROT 0940 calls
`0x141` for Divide and `0x1A9` for any other action (the `li a0,0x1a9` in the branch's delay
slot at `0x801F7994`), and Jette's Clone dispatches `0x1A9` (`473` vsyncs), not the scan's nearest `0x141` (`286`),
so its arm 3 holds step `4` to the Done band on the line, as the port's does. PROT 0962's fork on the head monster sits in the body
Ultra Charge (`0xA5`) runs; Blade Breath, Thunder Needle and Gigaton Press call their own
`0x18B`, `0x18C` and `0x18D`, not the fork's `0x18E` (`702`), and the port calls the same:
Thunder Needle's arm 4 runs `272` vsyncs for retail's `255`
(`battle_cast_cue::forked_head_cue`). Grade `disassembly` and `capture` (`--sfx-callers`).

<a id="an-arts-shouts-seek"></a>

**An arts shout's seek.** Where the polls open depends on where the head stands. The battle
seek-ahead selector `FUN_8004DA00` parks the idle drive on the acting member's long bank
`(char - 1) * 2` for an Attack (`0x8004DAFC`), and re-parks it once each clip's read is done. The
anim commit's voice sites (`FUN_8004AD80` into `FUN_8004C140`, then `FUN_8003D53C`) start a
shout from that bank or from another file. PCSX-Redux answers a `CdlSeekL` to the parked sector in
`21k` cycles and any other seek in `1827k`, whatever its distance: every clip seek of the arts and
enemy `--cd-trace` recordings reads one or the other. So a parked shout loads its own pass from the
start (Frost Breath's `CdlSeekL` lands `47k` cycles into the frame, which runs `8` vsyncs), and a
seeking one leaves its pass to its step and opens the polls part way into the next (Dragon Fangs'
first line: the cue pass runs `3`, `CdlReadS` lands `0.66` vsyncs into the next pass, which runs
`7`). The port times the polls from the cue's pass
(`frame_clock::ARTS_SHOUT_PARKED_POLL_HBLANKS`, `ARTS_SHOUT_SEEK_POLL_HBLANKS`,
`World::time_arts_voice_seek`), the work before the first poll at full speed and the rest under the
polls. With the cue-pass-free onset the other clips keep, the shout's first `0x1F` passes run step
`3` where retail's run `4`, every cursor cut of the per-art attack camera comes a pass late, and the
arts films' sustained camera error reads `8.4` px; timed from the seek it reads `2.2`, Frost Breath
`1.1` against `15.3` and Tornado Flame `0.9` against `15.6`. Grade `capture` for the seek times and the
films, `disassembly` for the parked bank.

<a id="an-arts-shouts-read"></a>

**An arts shout's read.** `--cd-trace` recordings of Gala's Chain
(`jou_gala_chain_open`, span `48`) and Sonic Javelin (`ropeway_noa_sonic_javelin_open`,
span `44`) time the whole read: the cue pass issues `CdlSetloc` and `CdlSeekL`, the seek
answers `3.24` vsyncs later and the next frame issues `CdlSetmode`, `CdlSetloc`,
`CdlSetfilter` and `CdlReadS`, and the stop watch `FUN_8003D764` polls `GetlocL` /
`GetStat` until the `Pause` (`0x09`), `62.3` and `58.2` vsyncs after the read: `14` past
the span both times. [`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch)'s `20` is the drive word's
clear counted from the cue, which runs the port's polls two or three vsyncs past retail's on
a seeking shout. The fully polled frames run eight vsyncs, `1851..1930` hblanks, where the
passes beside the line cost `624..671`: `2.97` over the unloaded work, where the port prices
`2.78`. Cost less the interrupt spans reads `511..577` there, under the unloaded work,
because the exception exits are the poll's too, which is why that measure read the share
low. The cue pass costs its keyframe decode over its neighbours
([an art's keyframe decode](#an-arts-keyframe-decode)): `715` against `629`, `743` against
`628`. Port: `ARTS_SHOUT_READ_TAIL_VSYNCS`, `ARTS_SHOUT_POLL_WORK_RATIO_MILLI` and
`xa_poll_tail_cost`, behind `WorldToggles::battle_arts_shout_cd`
(`LEGAIA_BATTLE_ARTS_SHOUT_CD=1`), off by default: on the arts films the image reads higher
(`.9476` against `.9455`, Slash Kick `.976` against `.911`) and the port's voiced frames read retail's
lengths (Ironhead's clip-`5` frames `7, 7, 7` beside retail's), but the Super Arts' camera
falls (sustained error `1.88` px against `1.46`, Tri-Somersault `12.0` against `7.2`), whose Super
line's frames still run a vsync under retail's `9`. Grade `capture` for the timings,
`disassembly` for the sequencer.

**An arts shout over the census.** By default (the toggle off) a shout's polled frames are
priced over the census's own work of the pass, and that work reads under retail's: what is
left of a polled frame between its CD interrupt spans carries the exception exits too, so
`2.78` over it, the ratio the capture-band lines read on retail's own work, runs the arts'
polled frames a vsync short. Each polled frame of four `--cd-trace` recordings (Flying Knee,
Tri-Somersault, Gala's Chain, Sonic Javelin) over the engine's census work on the paired tick
reads `3.06` to `3.38` by film, and `3.2` puts the frame's span on retail's vsync count for
`35` of the `73` frames where `2.78` puts `21`. Port: `ARTS_SHOUT_CENSUS_RATIO_MILLI`
(`arts_shout_census_cost`), on PCSX-Redux's timing only. The fit holds arts shouts alone, so
every other line keeps `2.78`. Grade `capture`.

Over the whole arts film set (`424` fully polled frames) the ratio that puts the most frames on
retail's length is `3.1` (`.73` of them, against `.68` at `3.2`), but filmed it moves the set's
mean by `+.0007` with Tornado Flame down `.0145`, so the port keeps `3.2`. The census reads these
fights' unloaded frames about `8` hblanks high, and the ratio multiplies that error, so a polled
frame's length near a vsync boundary is decided by the fight's offset
([a fight's offset](#a-fights-offset-is-the-price)).

<a id="an-arts-shouts-window"></a>

**An arts shout's window.** In short: while an Art's voice clip streams, the CD polls slow every frame, and this passage pins when that slowdown ends: at the drive's `Pause`, a little after the clip itself. The `--cd-trace` recordings of the arts films time twenty-six
shouts from `CdlReadS` to the stop watch's `Pause`. The read outlasts the clip's span by `14`
vsyncs on the `44`..`51`-vsync shouts, `15` on the `54`..`90`, `16` on the Super Arts' `180`
and `18` on the Hyper Arts' `323`..`366`: `13.7` vsyncs and `12` a thousand of the span, the law
the module lines' tails read (`xa_read_tail_vsyncs`). A seeking shout issues `CdlReadS` `3.20`
vsyncs after its `CdlSeekL` and a parked one `0.04` after. Counted from the opening of the cue's
pass that is `span * 1.012 + 17.5` vsyncs on a seeking shout and `span * 1.012 + 13.8` on a
parked one (`frame_clock::arts_shout_window_hblanks`), where the default window, the cue's span
plus the drive word's tail (`XA_READ_TAIL_VSYNCS`), is `span + 20` for both. The polls stop
part way into a pass, and that pass runs the rest of its work at full speed
(`xa_poll_tail_cost_hblanks`): Flying Knee's last loaded `0x20` frame runs `5` vsyncs on
both sides, where the default window runs it `9`.

Port: `WorldToggles::battle_arts_shout_window`, on (`LEGAIA_BATTLE_ARTS_SHOUT_WINDOW=0`
restores the cue's span plus the drive word's tail). The image channel pairs frames on the game
clock, so a frame's length shows there only through the passes a window covers, and the arts
films read `.9835` against `.9834` with no film down (Super Ironhead `+.0014`). The wall clock
is where it shows: over the arts films' `65` strike-state segments (`0x1E`..`0x20`) the port's
ticks stand `52` vsyncs from retail's summed film by film, against `123`, and `8936` in all
against retail's `8938`, where the default window runs `9035`. A flat tail of `13.5` vsyncs, the
short shouts' reading, ends the long lines two to four vsyncs early: Tri-Somersault's film reads
`.919` on it.

On retail's trajectory the same recordings put the ratio of a polled frame's cost to the
leaves' work at `3.11`, not `3.2`: the share of the `356` fully polled grid frames whose span
lands on retail's vsync count reads `.67` / `.81` / `.86` / `.83` / `.77` at `3.0` / `3.05` /
`3.1` / `3.15` / `3.2`. A plain run does not follow it
(`WorldToggles::battle_arts_shout_ratio_milli`, `LEGAIA_BATTLE_ARTS_SHOUT_RATIO`, thousandths;
the default stays `3.2`). With the window at `3.11` the arts set reads `.9821`, Tornado Flame
`.978` against `.997` (one more pass costs over `0x2D0` under the line's last vsync) and Dragon
Fangs `.929` against `.939`. Each loaded pass is a knife edge at either ratio: a frame within `25` hblanks of a vsync
boundary (Super Ironhead's `1581`, `1574` and `1565` at `3.2` against the `1558` that parts six
vsyncs from seven) moves every later pass boundary by a vsync, and a `Pause` within a vsync of a
pass boundary decides whether that pass costs over `0x2D0`. Grade `capture`.

<a id="the-polls-share-is-one-law"></a>

**The polls' share is one law.** Each poll is a command, its answer `0x800` cycles on, and the
response dispatcher's work, issued back to back from the CD interrupt, so a polled frame's
share of the CPU does not depend on which clip polls. The `75` enemy `--cd-trace` recordings
read it: over their `7784` fully polled frames (more than `50` polls) a frame costs `2.91`
times its work less the CD interrupt spans (quartiles `2.89` and `2.95`, film medians `2.88` to
`2.99`), one poll every `5440` cycles, and the drive raises almost no data interrupt during a
line (one to four a recording), so the clip's sectors add nothing. What the lines differ in is
the census's work against retail's on those frames: Death Game's polled frames read `1.02`
times the census line, Lapis Wave's `1.11`, Doomsday's `1.12`, Xain's strike `1.43`. The
census's error on the same fights' unloaded frames does not carry over (Lapis Wave's unloaded
frames read `.977` of the census), so the per-fight offset is not what parts the lines, and
taking it out first is not grounded.

What the census misses on those arms is read off the retail frame runner on states written
inside the films (`LEGAIA_RAM_AT`, `retail-exec battle-cost`). Neo Star Slash's arms 5 and 6
cost retail `956` and `1448` hblanks of work where the census priced `680` and `912`. On the
runner, arm 5's frame spends `653k` cycles in `20` calls of the table renderer `FUN_8002735C`
and arm 6's `1.24M` in `33`, and `--mode bodies` puts `20` of them on the caster's seat: PROT
0960 raises the caster's render node `+0x42` as arm 4 hands over (`sh v0,0x42(v1)` at
`0x801F7044`) and clears it in its `0xFF` arm (`0x801F74A4`), so the card draws through the
table renderer under the floor row's clip, as a sinking body does. The port seats the caster as
a floor-clipped body for those arms (`World` capture band, PROT 0960), and the census prices
the walk whole: arm 5 reads `884`, arm 6 `1106`. Arm 6's other `13` calls are an actor-list
draw (`FUN_8001ADA4`, its second list) of an actor with `+0x42` raised that the port does not
seat yet. Doomsday's arms 4 and 5 run unpolled and still read `867` and `859` against the
census's `696` and `690`; the derived pricing reads `776` and `785`, its kind-4 mesh builds
(`38` a frame in arm 3, `177` hblanks on the runner) holding most of the difference, where the
leaves' line charges the pool's children at a flat price. Lapis Wave's arm 1 reads `395` on the
runner against the census's `362`; the rest of its polled frames' `447` is the polls' own
lengthening of the work. Grade `disassembly` for the `+0x42` writes, `capture` (runner) for the
counts.

<a id="the-ring-builds"></a>

**The ring builds.** In short: an effect that is a ring, wall or crown has its mesh rebuilt on the CPU every frame, which the fitted prices do not charge for; the port charges it at retail's own cycle counts. The leaves price a kind-4 effect node's links and its part's tick, not its
mesh build. The ring builder `FUN_80028158` costs one price per mode and count, on a line per
mode: the retail runner (`retail-exec battle-cost --mode builds`, four frames of every film state
and of states inside Call Wave and Neo Star Slash, `3958` calls) reads every call within a few
cycles of it.

| Shape | Texture | Fixed | A count | Counts read |
|---|---|---:|---:|---|
| `0` | none | `786` | `291` | `6..32` (a shadow's `24`: `7768`) |
| `0` | `1` | `1012` | `1580` | `16`, `24` |
| `0` | `2` | `885` | `1466` | `6`, `10`, `12` |
| `0` | `3` | `889` | `1477` | `8`, `16` |
| `1` | | `782` | `989` | `1`, `4`, `10` |
| `3` | | `786` | `983` | `3..32` |

Inside Zeto's Call Wave (`garmel_zeto_pre_call_wave`, states `104`, `404` and `560` vsyncs into
the recording) the builder runs `27` to `38` times a frame for `74` to `107` hblanks, and the
leaves read the runner's work `60` to `100` under on the frames that carry them (arm 3's unloaded
frames `447` against `516`). Priced at the builder's own cycles, unscaled like the walker's
(`frame_clock::leaf_build_work` over the census's `DerivedUnits::effect_build_cycles`, the
shadows' builds left to the shadow unit), the leaves land within about `15` of the runner there,
and Doomsday's arms 4 and 5 (`cort_evolved_card_pre_doomsday__B4`) run `33` and `16` passes for
retail's `32` and `16`, against `40` and `21`. The derived table's build price (`6386` and `59` a
segment) matches the shadow's count alone. Port: `WorldToggles::battle_leaf_builds`
(`LEGAIA_BATTLE_LEAF_BUILDS`, on; `=0` leaves the builds unpriced), a node the list walk
skips (`+0x10 & 0xA`) building nothing.
Grade `capture` (runner).

Under a module line the builds are what the polls' share is missing without them. On the enemy films'
fully polled frames (`6200` on the `79` line-loaded films, each paired with retail's frame by
state and ordinal) `3.2` times the leaves' work puts the frame's span on retail's vsync count for
`.634` of them with the builds and far-arm parts priced, against `.432` without, and the spans
summed run `525` vsyncs under retail's against `4446`: the arts shouts' share is the lines' too.
Filmed with both terms (Rolling Flare's body seating no record,
[cast module](cast-module.md)), the four sets move by `-.0056` summed
over `226` films with no film down past `.01`: the `110` enemy casts `.9774` to `.9773` (Blazing
Slash `-.006`, Neo Grude's Power Up `-.004`, Doomsday `+.0025`), the `22` arts `.9814` to `.9822`
(Frost Breath `+.017`), the Seru films unmoved, the `65` strikes `.9928` to `.9926` (Cort's
strike `-.008`). With the polled-leaf price as well
(`WorldToggles::battle_polled_leaf_cost`), the line-loaded enemy films read `.9797` against
`.9802` (`10` up, `4` down): Blazing Slash `+.030`, Megaton Press `+.015`, Lucifer's Cross Beam
`+.013`, Big Wave `+.013`, Orb's Heal `+.010`; Call Wave `-.046` (lone target) and `-.019`
(whole party), Spore Gas `-.007`, Astral Wave `-.006`. The far-arm parts and the polled
price stay off.

Frost Breath's return (`garmel_noa_frost_breath_open`) is the arts film the builds decide.
Its `0x20` state holds two texture-`1` rings of `24` for nine frames after the shout's polls
end, `38928` cycles each on the runner (a state `396` vsyncs in: six builder calls for
`108928` cycles, four shadows among them, against four for `31072` once the rings are
gone), and the `--cd-trace` recording costs those frames `727..763` and the next `663`.
The leaves price them `711..719` and step `3` where retail runs `4`; with the builds they
price over `0x2D0` and the film reads `.999` against `.982`.

The builds are on by default with the trail's sweep
([a weapon trail's sweep](#a-weapon-trails-sweep)), the far-arm parts and the polled-leaf
price off. The two on against both off, one build on fresh recordings of the sets:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9870` | `.979` / `.983` | Frost Breath `+.017` |
| Monster strikes | `65` | `.9956` | `.9955` | `.988` / `.988` | Cort's strike `-.008` |
| Enemy casts | `28` | `.9808` | `.9807` | `.951` / `.962` | Doomsday `+.0025`, Shadow Break `-.0034` |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `56` to `45` of `2698`. Four strikes carry a
build at all (Cort's, Grude's, Heavy Grude's, Songi's, four to fifteen passes each): Cort's
is the one that moves, with no pass off retail's step either way. Grade `capture`.

What holds the polled price is Call Wave's line end. Its arm 2 runs retail's `58` step-`4`
passes, and the line ends within one pass of retail's (whole party) or four (lone target),
against two short by default; arm 3's image follows the pass the line ends on, a three-pass
cycle of its effect's draws (`.71` and `.79` against `.93` and `.91`). Grade `capture`.

With the builds, the HUD and the list walk under the polled price the two lines part
further. Gigaton Press (`nilboa_koru_pre_gigaton_press`) reads `.996` against `.989`, its
arm 4 `318` ticks for retail's `348` vsyncs against `297`; Call Wave on the whole party
reads `.957` against `.980`, its arm 2 `539` ticks for retail's `515` against `491` and its
arm 3 `.777` against `.911`. So the share at `3.2` runs Gigaton's frames `9%` short and
Call Wave's `5%` long with every counted term in: the lines differ by more than the terms
the census lacked, and Call Wave's arm 3 follows the pass its line ends on either way.
Grade `capture`.

<a id="a-far-arm-part"></a>

**A far-arm part.** Neo Star Slash's arm 6 frame (`state_01253`, inside
`gaza2_card_pre_neo_star_slash`) calls the table renderer `FUN_8002735C` `13` times outside any
body draw, each directly under the actor render's second list (`0x8007C350`, the effect nodes)
and each followed by two ring nodes' builds (counts `6` and `12`): `13` model parts with their
`+0x42` raised, which the model loop sends down its far arm (`bne s7,zero` at `0x8001B454`),
`31k` to `45k` cycles each, `222` hblanks of the frame. PROT 0960's body writes `+0x42` only on
the caster's node (`0x801F7044`, `0x801F74A4`), so the parts' come from their own move-VM state.
The census walks such a part's objects as a floor-clipped body's (`SummonPartDraw::object_effect_kind`,
`WorldToggles::battle_far_arm_parts`, `LEGAIA_BATTLE_FAR_ARM_PARTS`): arm 6 reads `1267..1391`
against the runner's `1349` and the default's `1064..1135`. The film does not move, its arms
being table-stepped. The draw clips such a part as it clips a body
(`World::part_draw_vram_mesh_viewed`) and draws it single-sided. Grade `disassembly` for the arm,
`capture` (runner) for the calls.

<a id="viguros-offset-is-the-hud"></a>

**Viguro's offset is the HUD.** Thunder Burst (`jou_viguro_v3_thunder_burst`) prices its `0x2B`
frames `491..498` where retail's ring reads `503..533`, and the step falls to `2` once the
opening's dear entries leave the ring. On the runner (states `5`, `11` and `17` vsyncs in) the
frames cost `481..487` interrupts out, so retail's are the runner's plus `18..41` of interrupts;
the census's counts match the runner's leaf for leaf, and the derived pricing's `12` hblanks
short of the runner are the template tick: `46562` cycles a frame (`168` packets, the roster
panels up) against the table's `23750`. Under the HUD term (`LEGAIA_BATTLE_LEAF_HUD=1`) the frames
price `500..507`, still under the `0x1FF` rung retail's `513..533` entries cross, and the film
does not move. Grade `capture` (runner).

The module lines price the polled frame at `2.78` times the one-price line, under the census
leaves' work. Priced like an arts shout's, at `3.2` times the leaves' work
(`WorldToggles::battle_polled_leaf_cost`, `LEGAIA_BATTLE_POLLED_LEAF=1`), the enemy films'
fully polled frames land on retail's vsync count on `.491` of `2561` against `.346`, the step
agreement reads `.955` against `.952`, and Neo Star Slash's cues come to `1.0`. Filmed over the `79`
enemy films a line loads, the mean reads `.9782` against `.9773` (`26` up, `21` down): Blazing Slash
`+.037`, Big Wave `+.013`, Lucifer's Cross Beam `+.012`, Orb's Heal `+.010`, but Call Wave on
the whole party falls `.017` (the arm after its line, `.77` against `.91`), Spore Gas `.008` and
Megaton Press `.006`. One drop past `.01` keeps it off by default. The arts films do not move.
Call Wave's fall is not its arm 3's frames: under the toggle they run retail's steps and spans
pass for pass where the default runs its first two passes a step long. It is the arm before:
in both runs the engine's line loads arm 2's last six passes at step `4` and `6` to `8` vsyncs
where retail's line has ended and its frames run `2` to `4` vsyncs at step `3`, so arm 2 ends
`4` game units ahead of retail's, and under the toggle one pass and `5` units ahead. Arm 3 then
reads on another phase of the frame lattice. The line's end, not the share, is what holds it.
The ratio over the line stays a toggle as well (`WorldToggles::battle_module_line_ratio_milli`,
`LEGAIA_BATTLE_MODULE_LINE_RATIO`): at `2.9` the same films read `.9752` against `.9774`
(Megaton Press `-.160`, Death Game `-.055`, Call Wave `-.037`), the arms under Megaton Press's
line running past retail's.
Grade `capture`.

A polled frame's end also runs under the polls: over the `80` fully polled frames of five
recordings (the four above and Vahn's Chain late) the recorded cost reads the frame's vsync
count right on `79` for any frame end from `28` to `40` hblanks, and on `76` at an unloaded
frame's `20`. Priced at `34` on the arts shouts' polled frames, the arts
films move by `.0004` on the mean and none gains (Tornado Flame `.917` against `.924`): the port's
voiced frames already land on retail's lengths through the census ratio, so a polled frame keeps the unloaded end
(`FRAME_END_HBLANKS`).
Grade `capture`.

**Port.** `WorldToggles::battle_cd_timing` (`CdTiming`) picks the machine. `PcsxRedux`, the
engine's default and every harness's, keeps the recordings' tables, the clamp `1063` and the
overrun. `Console` is what players run: both play hosts seat `PLAY_BATTLE_CD_TIMING`
(`play_cd_timing`; `LEGAIA_BATTLE_CD_TIMING=pcsx-redux` on a native session and the play page's
PCSX-Redux battle pacing box restore PCSX-Redux's), and `cast-sequence.py --console-cd` films it. On it the
summon arm table and the capture band's (`CONSOLE_ARM_STEPS`,
`CONSOLE_CAPTURE_ARM_STEPS` in `cast_module_frame_step`) are the PCSX-Redux tables with each arm a
clip spans re-read at the console's share over `--cd-trace` recordings of the same casts
([`cd-poll-steps.py`](../../scripts/ci/cd-poll-steps.py)), and an item's, a Spirit's or an arts
voice's frames from the pass after the cue cost their base over `.935`
(`console_poll_cost`), inside their step. The retail-compare child of a PCSX-Redux capture runs
`PcsxRedux` whatever its parent named, and any other child `PcsxRedux` unless the parent names
one. `Console` is the closer model of a console, so it is the players'; the harnesses keep
PCSX-Redux's because the films and stills are PCSX-Redux recordings, which it scores lower by the
artifact's size, and switching the machine re-deals the full-game ladder. The five enemy casts
that lost cues on it lost them to the deal and the pass lattice, not to a cue test on the step
(below).

Measured with the console's timing against mednafen, which is the nearer machine for this term:

| Instrument | PCSX-Redux timing | Console timing |
|---|---:|---:|
| `audio-pcm.py` cast channel, Guilty Cross | `.8594` | `.9813` |
| `audio-pcm.py` cast channel, Zenoir | `.8549` | `.8296` |
| `retail-compare`, `cort_guilty_cross_mid_cast` image | `.966` | `.988` |
| `retail-compare`, `vera_summon_mid_cast` image | `.986` | `1.000` |

The other eight casts of the PCM channel and the other twenty-nine mednafen mid-cast stills do
not move: the channel's and the stills' seeded step outranks the arm tables on most of them.
Zenoir's fall is the arm the console reading leaves alone: mednafen runs its arm 3 at `3`, where
both tables run `1`.

Against the PCSX-Redux films the console timing is the recordings' artifact taken out, so the
films fall, and that fall is the artifact's size: the Seru films' mean reads `.8658` against `.9065` on the default timing,
the enemy casts' `.8675` against `.8949`, the monster strikes' `.963` on both. The cue channel
holds on the Seru films and the strikes. Of the five enemy casts below, four score lower on it and Glare holds, and none of the five
is a body that emits its cue off a step-dependent test. Run on retail's `rand()` words, the console
timing plays every cue the default timing plays:

| Film | Default | Console | Console, retail's words |
|---|---:|---:|---:|
| `korb2_medusa_glare` | `1.000` | `1.000` | - |
| `retona_lip_king_kiss_of_death` | `1.000` | `0` | `1.000` (`--rand-at 0x70:4`) |
| `nivora_duel_pre_plasma_strike__7B` | `.917` | `.667` | `.917` (`--rand-track`) |
| `cort_evolved_card_pre_doomsday__B4` | `1.000` | `.917` | `1.000` (`--rand-track`) |
| `korb2_aluru_cannon` | `1.000` | `.833` | - |

The longer frames change how many passes draw before an arm's roll, so the roll is dealt again.
Kiss of Death's arm-4 roll comes up odd, the miss that keys no cue (the victim's HP stays
`1133`); Plasma Strike's hits key other cues (`0x4A`, `0x60` and `0x61` where retail keys `0x0C`
and `0x249`); Doomsday keys two more in arm 6 (`0x62`, `0x10`). Aluru Cannon keeps all six cues, and one, `0x56` in
state `0x2C`, lands `7` ticks off retail's where the score allows `6`: a cue on a pass the films
place on PCSX-Redux's lattice. Glare's cue holds its pass. So the cue losses are the deal and
the pass lattice, both the harness's to seat, and not a defect of the timing. On the default
timing each film reads the base engine's score and the cue ratchet passes on all three sets.

<a id="the-engines-gpu-frame-step-source"></a>

**The engine's GPU frame-step source.** `WorldToggles::battle_gpu_cost_step` (off by
default; `LEGAIA_BATTLE_GPU_COST=1` on a native session, `cast-sequence.py --gpu-cost-step`)
pushes `max(cpu, gpu)` into the ring, where `cpu` is the cost the engine pushes anyway (the
PCSX-Redux tables below and the cast arm tables) and `gpu` is the same model priced over the
frame the native window drew last (`legaia_engine_system::gpu_draw_cost`,
`World::note_drawn_table_cost`). The window keeps each upload's CPU streams
(`Renderer::set_keep_cpu_meshes`), projects every textured and untextured draw through its own
view-projection, links a mesh's split quads back as one quad packet, leaves out the faces the
draw's NCLIP word culls and corners on or behind the eye, and adds the screen primitives as
quad packets and the black tile a battle table opens on. The text and sprite overlays are not priced. `LEGAIA_DIAG_GPU_COST=<csv>` logs
the priced frame a tick, whether or not the step reads it.

<a id="the-gpu-wait-on-the-censuss-packets"></a>

**The GPU wait on the census's packets.** The bodies' share of the table is priced on what
retail's leaves link, not on the host's drawn meshes (`WorldToggles::battle_gpu_census_bodies`,
on by default, `LEGAIA_BATTLE_GPU_CENSUS_BODIES=0` lowers it). The leaves branch on the sign of
`NCLIP` and cull a negative area only (`bltz` at `0x80045634`,
[the dispatch table](renderer.md#per-prim-dispatch-table-fun_80043390)), so a face whose corners
land on one pixel or one line is linked and the GPU sets it up and walks it. The host's meshes
leave those faces out: on a Mednafen frame of `player_steal_skeleton_pre` retail links `172`
zero-area packets of `1042` on the bodies, and the host's table held `881` body polygons where
the census counts `1028`. The census (`battle_link_census`) already decides every body
primitive by the leaf's own rules at the GTE's integer corners; each one it links is handed to
the table as its packet (the group's shape, its ABE or the body's draw word's, its page, palette
and UVs, `SceneHost::battle_body_packets`), and the host leaves its own body draws out of the
price. The stage, the grid, the effects and the screen primitives stay the host's.

On that recording the frames after Vahn's first shout are the GPU's (the CPU ends at `495`,
`495` and `416` hblanks; the entries read `546`, `520` and `516` over a table Mednafen's rules
put at `511..512`). The host's meshes priced them `492..495`, under the step-`3` rung `0x1FF`;
the census's packets price them `511..516`, and the cast's sound on the engine's own steps
reads `.837` where it read `.724`, its score on the recording's own steps. Its `cast_core`
reads `.904` where it read `.927`, which is still over the same channel on the recording's
steps (`.897`). No other `audio-pcm` row moves, and none of the `57` Mednafen battle stills
changes a pixel. The PCSX-Redux timing waits on no GPU, so its films and the play hosts read none
of it.

Against the table each Mednafen state holds, priced on Mednafen's rules, the engine's frame reads `-3%` to `+12%` in
the module band `0x35` (Zenoir `264` hblanks against `252`, on `793` packets against `764`; Horn `534` against `551`).
In the close-up (`0x33`, `0x34`) it reads `12%` to `66%` over. The excess is geometry retail never links: the stage
and the bodies the engine draws under the white flash (Swordie, `1096` packets against `580`). A light arm that retail's GPU holds just under `0xF1` (Theeder's arms 1 and 2 at
`228`, Gizam's at `218`, Nighto's at `220`) the engine prices at `242` to `246`, one step up.

Measured as films (`scripts/ci/film-sets/`, engine side only, each film plain and with the
source), against the PCSX-Redux recordings the sets pair:

| Set | Films | Plain | With the GPU source |
|---|---:|---:|---:|
| Seru casts | 29 | `.9048` | `.8935` |
| Enemy casts | 106 | `.8913` | `.8910` |
| Monster strikes | 60 | `.9635` | `.9642` |
| Player arts, chains among them (`--physical --hit-trace --strike-deal`) | 17 | `.8623` | `.8699` |

PCSX-Redux draws for free, so a GPU term can only part the engine from those recordings
where the engine's CPU term is right, and it does so in one place: the Seru films' flash
`0x34`, where twenty-five of twenty-nine lose the segment (`.51` against `.998` on Zenoir and on
Ozma) because the close-up's GPU-bound frames hold step `2` into it where retail drops to
`1`. The module arms barely move (`-.002`
pair-weighted): an arm table's step `4` is a CPU reading, and `max` cannot lower it. Against
mednafen's own per-arm steps (`frame-cost-film.py` over the nine `*_summon_mid_cast` states)
the engine's steps agree on `.28` of the vsyncs plain and `.22` with the source. On
[`audio-pcm.py`](../../scripts/ci/audio-pcm.py)'s cast channel against mednafen's PCM, seven
of nine casts score the same both ways (the channel's seeded step outranks the ring), Theeder
reads `.682` against `.712` and Zenoir `.875` against `.855`. What parts
them is the CPU half: the arms of Freed, Orb, Swordie and Vera that the tables run at `4`
read `230` to `400` hblanks on mednafen (step `1` to `3`), a gap no GPU term can close: it is
PCSX-Redux's [CD stop watch](#the-cd-stop-watch) on the summon's voice, and the source moves the light arms the wrong way through the overcount. Where the
source helps a PCSX-Redux film it stands in for a CPU term that reads low: three arts films
gain on their strike states `0x1E..0x20` (Tri-Somersault `.770` against `.687`, Lizard
Tail `.944` against `.904`, Sonic Javelin `.842` against `.819`), whose effect frames price up to
`720` to `820` hblanks, at or over `0x2D1`, where retail's CPU-bound frames run step `4`. Neither Ozma's film (`.949` against `.955`, all of it
the flash), Water Crystals' arm passes (`.7651` both ways) nor the four chain films (the same
to the fourth place) move with it. Grade `capture`; the stand-in reading of the arts gain is
inference.

The engine ports the law whole and feeds it a table
(`frame_clock::FrameCostRing`, `measured_frame_cost`, `World::push_frame_cost`, raised
by `WorldToggles::battle_party_cost_step`): the median entry per party size and action
state, over the library's states and three whole fights recorded with
[`autorun_fight_pace.lua`](../../scripts/pcsx-redux/autorun_fight_pace.lua). A pass under
an arm table pushes the mid-rung of that arm's step, so what a whole-screen arm cost
holds for the sixteen frames after it, as retail's does. The packet bytes the frame
built (`_DAT_1F8003A0` less the buffer's base) explain no more of the cost than the
party's size does (`R^2` `.46` against `.49`, the step read right on `.84` of the
states either way; both together `.69`), and only the hosts hold the draw lists, so
the table stands in for the frame's work. The summon close-up `0x33` and flash `0x34`
have no ring entry in the library and are read off the step instead: every PCSX-Redux
summon film of a lone caster on `party_basic_attack_vs_gobu_gobu` (thirty-nine of them)
drops from step `2` to `1` forty-two vsyncs into `0x33`, and the six full-party films
(`kor`, `tower`) from `3` to `2` forty-nine vsyncs in. Both place the close-up's entry
under `0xF1` for a lone caster and under `0x1FF` for a full party, and its first six
frames `45` hblanks dearer (`measured_frame_cost_at`): costed flat from its first frame,
a lone caster's close-up dropped at thirty, twelve vsyncs of step-`1` frames where
retail still ran step `2`, and the per-pass `rand()` draw ran three ahead of retail's
by the flash (a film seeded on retail's stream at `0x28`, `--rand-at 0x28:0`, holds
draw for draw through `0x34` only with both the opening and
[the pass order](#a-pass-runs-on-the-step-the-frames-before-it-left)). The
`map01` lone caster drops at fifty-four, so the opening's length is a fit to one
arena. On the step-`2` table the flash-in's white rise ran
at two vsyncs a step where retail's ran at one, and the `0x34` segment of those films
scored `.47`; on the read-off entries it scores `.95`. It measures one emulated machine: Mednafen
reads a full party's action near `490` hblanks, under the `511` that makes step `3`,
where PCSX-Redux reads `594`, and no real hardware has been measured.

| Whole fight (PCSX-Redux) | Vsyncs | Passes | Vsyncs a pass | Retail mean step | Ring over the table | Fixed at `2` |
|---|---:|---:|---:|---:|---:|---:|
| Vahn alone, `rikuroa2` | 3836 | 1821 | 2.11 | 2.04 | 2.00 | 2.00 |
| Vahn and Noa, `rikuroa2` | 4874 | 1892 | 2.58 | 2.43 | 2.32 | 2.00 |
| Full party, `map02` | 3893 | 1084 | 3.59 | 2.89 | 2.83 | 2.00 |

The gap between the vsyncs a pass and the mean step is frames that ran past their
step, a fifth of a full party's fight: its timers still drain one step, so retail's
fight runs that much longer on the wall than its game clock. Retail's span law over the
engine's costs is on by default ([a frame's span](#a-frames-span)); off, the engine runs its
frames on their step, a loaded frame one vsync past it. Run over retail's own sequence of states,
the ring reads each frame's step right on `.97`, `.63` and `.80` of those passes. The
table was read off these same fights, so that is a fit, and no held-out score. The
Vahn and Noa fight stands on a state reached by a door-tile poke from
`rikuroa_post_genesis_tree`, since the library holds no fight of two.

<a id="a-frames-draw-load"></a>

**A frame's draw load.** The table's rows are a state's typical frame, and what lifts
one frame of a state over another is what it draws. The cast-sequence probe logs the
ring's newest entry every vsync (`meta.csv`'s `cost`), and beside `--retail-parts`'
live move-VM parts and `fxpool.csv`'s effect-pool children it reads three loads:

- **Effect parts.** Each live part (tick `FUN_80021DF4` and its sprite or mesh) costs
  about `2` hblanks: each hit's spark burst of some sixteen parts lifts
  `battle_dolk_drake_ghost_strike`'s lone-member frames from `390` to `424`, and the
  cost falls back as the burst's parts retire.
- **Effect-pool children.** Each live child of the effect pool `_DAT_8007BD30` (the 2D
  sprites the effect VM walks and draws: a breath's flames, a burning body's puffs)
  costs about `1.6` on the action-state table. Caruban's Fire Breath on a lone Vahn
  (`rikuroa_caruban_pre_fire_breath`) runs the pool from `0` to `50` children while the
  body and its ghosts stay put, and its frames follow at `1.6` a child (`R^2` `.71`)
  from `503` to `599`. The census line prices the walker instead
  ([the effect walker's price](#the-effect-walkers-price)).
- **After-image ghosts.** The draw tick's walk `FUN_80049348` re-runs the body's whole
  object draw `FUN_80048A08` per ghost (`jal 0x80048A08` at `0x8004950C`, inside the
  loop `0x80049458..0x80049544`), so a ghost costs what the body's mesh does. The same
  breath recording raises Caruban's frames from `348` to `427` and `504` on the two
  frames its ghosts appear, before any part or pool child is live: `78` a ghost on
  `842` triangles, `.092` hblanks a triangle. The strike recordings read `.087` on
  Caruban and `.081` on Frog (`608`); `battle_vell_nighto_49_strike`'s two ghosts read
  `37` and `35` on a `564`-triangle body.

The engine adds all three to the ring's push (`World::battle_frame_load_cost`): the
unfinished parts of every effect scene, the effect pool's live children
(`effect_pool_cost`), and for each ghost `battle_afterimage::plan_ghosts` plans (the
plan both hosts draw) its body's triangles at `.092` (`ghost_draw_cost`; the scene
host reads a monster's count off its archive mesh, `MonsterMesh::triangle_count`). A
party member's ghost costs the objects its seat draws (the model table's drawn set over
the assembled form's triangles, `Actor::battle_object_triangles`, counted at the form's
install), and a body whose count the world does not hold keeps the flat
`GHOST_DRAW_COST` ([a party member's ghosts](#a-party-members-ghosts)). The strike rows
`0x1E..=0x20` of a lone member and a full party are the strike recordings' frames with
no part live (`393` / `389` / `386` and `622` / `596` / `596`); the library's
full-party `700` and `667` held a party strike's load in the base. Nighto's strike is
the case the load decides: two ghosts and a four-hit burst lift a lone Vahn's `0x20`
frames from `392` to `579` in retail, its step goes from `2` to `3` thirty-odd vsyncs
in, and the yaw counter gains `4` a pass from there. On the base rows alone the
engine's ran at `2` throughout and its yaw fell `16` units behind; with the load the
film scores `.728`, against `.729` on retail's own steps (`--retail-steps`).

<a id="a-party-members-ghosts"></a>

<a id="an-arts-keyframe-decode"></a>

**An art's keyframe decode.** A party commit of a staged id `>= 0x10` decodes the bank
record's `"ME"` keyframe stream out of the side-band slot (`jal 0x8002B28C` at `0x8004BCC8`
in `FUN_8004AD80`; the art constants reach it through the name label, a starter or the
SpecialStarter by the `sltiu 0x1B` branch to `0x8004BC4C`). The reader and its codec
`FUN_8002A9CC` run `512` instructions a decoded part-frame: run in the retail interpreter
over every `readef.DAT` entry, each sits within `4%` of that (`retail-exec`'s
`the_archive_reader_costs_its_part_frames`), so a `13`-frame Gala art costs about `106`
hblanks at the reader's `2.275` cycles an instruction (two an instruction and one a data access,
the interpreter's clock over every entry, `the_archive_reader_costs_its_cycles`) and a `28`-frame
Vahn art `228`. Entry
by entry the count follows the codec's selector arms: a literal value costs about `75`
instructions, a delta `82` or `95`, a lone nibble `96` or `97`, so the per-part-frame
figure spreads `495` to `520` with each stream's mix, and a fit on the arms
(`me_archive::reader_steps`) reads every compressed entry within `0.1%`
(`the_archive_reader_costs_its_selector_arms`). The port prices a commit on its own
entry's count, and on the law only for a clip that did not come from a compressed entry.
Gala's two chain arts run `520` and `508` an instruction a part-frame, `107` and `105`
hblanks. A
`--cd-trace` recording of Dragon Fangs puts the first art's commit pass inside the reader
for its first `100` hblanks, ahead of the shout's `CdlSetloc`; the SpecialStarter's voice is
dispatched from the banner block before the decode, which is why Frost Breath's seek lands
`35k` cycles into its frame. The census links nothing for it, so the arts films' art-commit
passes read `60..120` hblanks over their census without the term. Port:
`frame_clock::me_decode_work`, added by `World::commit_staged_battle_anim_at_boundary` and
taken by the pass's push, behind `WorldToggles::battle_me_decode_cost`
(`LEGAIA_BATTLE_ME_DECODE`), on by default.

The term is what keeps a Super Art's camera on retail's. Tri-Somersault's first commit
pass (frame `1510` of `battle_jou_party_vahn_tri_somersault_super_open`'s recording) costs
`818` where its neighbours cost `677` to `701`; the port prices it `816` with the term and
`682` without, which runs the pass at step `3` where retail's runs `4`. A step-`3` pass
moves Vahn's root motion three quarters as far, so he stands `4` units short of retail's
pair for the rest of the art. His heading tracks the bearing from his live pair to the
target's body pair, the per-art attack camera's yaw is that heading's negation, and without the term the
short pair drifts the camera `11` to `34` units behind retail's by the second slow
motion and `120` behind through `0x1F` / `0x20`. With the term the camera reads retail's
through the strike states' ends. Over the arts films the mean reads `.9517` against `.9478` without it:
Tri-Somersault `.817` against `.752`, Super Ironhead `.964` against `.900`, Vahn's Chain `.956` against
`.900` (late) and `.971` against `.926` (open). On the one-price census line three films fall
on a knife edge of its base: Gala's Chain (`.93` against `.99`), whose commit pass prices `723`
where retail's reads `717` and tips to step `4`, Dragon Fangs, whose two-ghost frames price
`724` to `734` against retail's `685` to `707`, and Tornado Flame. On the leaves' counts
priced unit by unit ([below](#priced-unit-by-unit)) the same frames price `719` and `709`
to `717`, retail's step, and the arts read `.9656`.

Tri-Somersault's other edge is a ghost frame: the first frame outside the arts voice's
polls that draws one ghost costs `692` on retail and `721` on the one-price line, its base
`27` over retail's there because the float rules keep the body primitives retail's closing
shot stops drawing; the leaves' counts price it `707`, step `3`, and the film reads `.939`.
The ghosts themselves are priced right on either: the `--ghost-trace` recordings' one-ghost steps (Tri-Somersault,
Vahn's Chain, Dragon Fangs, the frames where only the ghost count changes) cost `91` to
`129` hblanks, `105` on the mean, against the census's `103` to `110` for a party member's
ghost; pricing a party ghost at a flat `90` lifted Tri-Somersault and Dragon Fangs and cost
Vahn's Chain as much. Grade `disassembly` for the call and the instruction count,
`capture` for the films.

**A party member's ghosts.** The Super Arts' slow motion and the chain finishers draw two
ghosts of the acting member. PCSX-Redux recordings of the three Super Arts on a full party
(`battle_jou_party_vahn_tri_somersault_super_open`, `_gala_super_ironhead_super_open`,
`_noa_dragon_fangs_super_open`, `--ghost-trace`) hold five frames that draw exactly one
ghost beside frames that draw none, outside any clip's polls: Vahn's cost `687` and `685`
over `596` to `608`, Gala's `535` and `537` over `442`, Noa's `716` over `620`. A ghost
is `85` to `96` hblanks whichever member draws it, and Gala's body, the lightest of the
three by triangles, costs the most, so the port prices a party ghost flat
(`PARTY_GHOST_DRAW_COST`, `90`) where a monster's follows its mesh. Two of them carry a
full party's `0x1E` frame over `0x2D0` (step `4`) and one leaves it under (step `3`): the
frame that draws the slow motion's first ghost alone costs `692`, and retail's next pass
runs `3`. Priced by the triangles the seat draws (`143` for Vahn) the one-ghost frames
read `4`. Grade `disassembly` for the walk (`FUN_80049348` re-runs `FUN_80048A08` per
ghost), `capture` for the cost.

Not every ghost frame fits one number. Where an art's shot stands close on the member, or
monsters are down, the frame's base falls well under the action-state table's row: Super
Ironhead with one Theeder left alive costs `442` bare and `615` to `647` under both ghosts,
and Sonic Javelin's return frames cost `665` to `714` under both. The census counts what
the shot links, so it holds these frames where the table could not: Super Ironhead's film
runs retail's step on all but `2` of its `223` frames, both within `25` hblanks of an edge
([the party arts' frame cost](../reference/open-rev-eng-threads.md#the-party-arts-frame-cost)).
Grade `capture`.

<a id="a-voice-line-loads-no-done-band-frame"></a>

**A spent voice line loads no Done-band frame.** A clip's polls load every frame of its
read span, and the span is vsyncs. Retail's frames under the polls run six to nine
vsyncs, so a cast's line has run out by the time its action settles: across the film
recordings, `17` of `2144` full-party `0x51` frames read the ring's clamp, and those
sit in a handful of films whose line starts late in the action (both Grude strikes'
settles are loaded throughout, Neo Star Slash's and Astral Slash's in part). The port's default law runs a loaded frame one vsync past its step, the same
line covers more of its passes, and on the enemy casts it reached into the Done band:
the HP-bar settle panned on step `4` where retail's runs `3` or `2`
([the step agreement table](../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

So the port counts a line's span twice. The first count is its own ticks and loads the
frames as before. The second is the same span on retail's frames
(`AudioState::battle_xa_retail_left`): the read tail added, and each loaded pass taking
the vsyncs retail's frame runs, its work under the polls for a clip the cue funnel or
the arts voice starts and the recordings' median of `6` for a capture-band module's own
line. When the action state reaches `0x50` / `0x51` the load is cut to what the second
count has left (`World::close_pass_frame_cost`): a cast's line is spent and the settle
runs its own cost, a line cued a few passes earlier is not and loads it as retail's does.
The drive word keeps the line's own span, and the span law, whose frames run retail's
length, needs no second count. Cutting every line at the Done band instead moves the
replays behind four strike films (`noaru_gilium_lv2_strike` `.871` against `.989`). Grade
`capture`.

The capture band's finalize `0x71` takes the same cut. It sits between the module's last
arm and the Done band, and a module line that outlives its module loads it as it loads the
settle: over the enemy films' PCSX-Redux recordings `2.5%` of retail's `0x71` vsyncs read the
clamp where the port's, uncut, read it on `48%`. Cut there, the state's step agreement over the enemy
set reads `.49` against `.30` uncut and the Done band's `.79` against `.78`, with no film's image
falling by more than `.002`. Most of what is left is the count itself: retail's frames
under a module line run `4.5` to `9` vsyncs from cast to cast against the median's `6`, so
the second count still has vsyncs left at Koru's four casts (`7.2` to `8` a frame), whose
settles stay loaded through `0x51`. Grade `capture`.

Death Game's last line is the case the second count cannot read, because retail's own recordings
of it disagree. The victim's line (clip `27`, span `90`) opens its read in arm 10 a few frames before
the module ends. On three PCSX-Redux recordings of `battle_jou_puera_v3_death_game_mid_cast` with
the film's arguments (the film's own, a plain one and a `--cd-trace` one) the load ends in the `0x71`
frame: arm 10's last seven frames and `0x71` / `0x50` load, and the `0x51` settle runs its own cost
(`585..687`, step `3`). On the traced one the stop watch sends its `Pause` from the CD interrupt (the
`0x8003D764` completion just ahead of it) `44` vsyncs after the `CdlReadS`. On a fourth, a
`--cd-trace` recording with the same state, arguments and outcome, the `Pause` comes `105` vsyncs
after the `ReadS`, the span's `90` plus the read tail, and the settle loads through `0x51`. The engine reads the full span, as the fourth does, so its settle
loads eight passes at step `4` where the film's runs `3`. The stop watch sends `Pause` only once a
`GetlocL` reply passes the clip's end sector, so on three runs of four the head reached that sector
about `60` vsyncs early; the `--cd-trace` log does not keep the replies that would show why. Until
it does, no rule in the port's frame cost holds both readings. Grade `capture`.

<a id="a-frames-cost-is-its-own-node-ticks"></a>

**A frame's cost is its own node ticks and draw.** The frame driver measures a frame from
one `VSync` return to the next (`FUN_800173BC` at the flip), so what a pass's node ticks
change is in that pass's cost: the ring shift that brings a ghost into reach, the parts a
hit spawns. The Tri-Somersault recording draws the first ghost in frames `1549` and
`1550`, the second of them (the first outside the voice line's polls) costs `692`, and
frame `1551` runs step `3`. The port pushes a pass's cost behind its node ticks
(`World::close_pass_frame_cost`, staged by the action SM's step); pushed from the SM, the
draw load is the pass before's and reaches the step a frame late. Over the party arts'
films the mean reads `.9293` with the two changes and the ring id against `.9242` without, on the same
harness seats, and the dealt strike films `.9816` against `.9805` (`retona_king_frog_strike`
`.905` against `.865`). Grade `capture`.

Caruban's Fire Breath is the case the polygon load decides. On a lone Vahn the breath's
`0x2B` frames sit at `504` to `510` with both ghosts up, on the edge of `0x1FF`, and the
first pool children carry them over: retail runs the breath at step `3`. Costed at the flat
`36` a ghost the engine reads `426` and runs it at `2`; costed by the mesh it reads `508`
and the pool's children lift it to `3`, and the film's step agreement with retail reads
`.96` against `.32` on the flat cost (frames `.862` against `.854`). On a full party (`battle_rugi_caruban_2`
and `_3_fire_breath_mid_cast`) the same load takes the breath's frames over `0x2D0` as
the flames peak, retail's step `4`, which the engine reaches on the mesh cost (`.77` against `.47` on the flat one). With
the breath's step the yaw counter gains `4` a pass: the lone Vahn's camera ends the HP-bar
settle `0x51` at yaw `410` against retail's `416` (`338` on the flat cost), so the stage's
horizon mist arc sweeps across the view near the settle's end as retail's does, and the
film's `0x51` segment reads `.74` against `.70`.

A step is not cosmetic. Every tween closes `step / 12` of its gap a pass, so its curve
per vsync differs, and the yaw counter gains `4` a pass at step `3` where step `2`
gains `2`. A full party's films run at `2` stand `4` px of camera from retail, and on
the ring under `.5`.

<a id="a-heavy-fights-hit-frames"></a>

**A heavy fight's hit frames.** A step moves bodies as well as the camera: a reaction
clip's root motion runs `step` times its rate a pass, so a knockback carried on a step-`4`
pass ends further back than on a step-`3` one. `battle_nilboa_neo_grude_strike`'s retail
frames cost `694` to `719` through the strike loop, on the edge of the step-`4` reading,
and two of its hit frames run at `4`; the engine's cost those frames at `659` to `685` and
runs them at `3`. Each hit then leaves Vahn a few units short of retail's (`(-207, -249)`
against `(-212, -268)` after the third swing), the striker's re-face onto his body pair turns
on that, and by the return state `0x20` the striker stands on heading `2620` against retail's
`2602`. Case 7's yaw is `counter - heading`, so the camera sits about `20` units off
retail's for the rest of the action and the backdrop slides some ten pixels across the
frame (film `.879`, `0x1E..0x20` segments `.86` to `.89`), with every clip on retail's cursor
pass for pass.

What the engine under-prices there is the fight, not a per-frame load. Over the 54
full-party strike recordings, each film's strike frames (`0x1E..0x20`, ring entries under
the clamp) sit a steady offset over the table: `+25` on average, `-85` to `+85` from film to
film, and within one film the three states' offsets part by `13` at the median. Neo
Grude's is `+71`, and its frames hold near `700` whether `7` or `44` effect parts are live,
so no part, ghost or pool term reaches it. The offset is not the formation's polygons: the
alive monsters' triangle sum (the engine's `battle body` log) explains none of it (slope
`.02` hblanks a triangle, `r` `.16`, held out no better than a flat offset). Within a film the
cost follows what the frame links: on `rugi2`'s Fire Breath (`--gpu-cost`) the breath's
`0x2B` frames hold `700..712` at `2250` linked polygons, and the frame that crosses `0x2D0`
(vsync `71`, exactly `720`, then `759`, `807`) is the one whose polygons rise to `2518` and
`3622`; a pass early is where the engine's own load crosses. A per-fight term would need the
stage and framing's linked polygons, which only the hosts hold. Grade `capture`.

What a ghost costs inside a full party's frame stays open. Over 61 recorded monster
strikes (the `battle_*_strike` states' cast-sequence recordings, retail's step every vsync) the mesh
cost reads the engine's step agreement `.951` against `.916` on the flat cost (Frog on `map01` `.84` against
`.20`, King Frog `.81` against `.47`, Caruban `.96` against `.35`), and two full-party strikes fall:
`battle_tunnelb_gel_frog_strike` to `.74` against `1.0` and `battle_chitei2_kemaro_lv2_strike`
to `.93` against `1.0`. Recorded with `--retail-parts`, their frames read two ghosts and a
burst at about `+45` over the frames before the ghosts (`605` to `650` on Gel Frog, a
burst of fourteen parts already `28` of that), where the mesh says `112` for the ghosts
alone, so the engine's frames pass `0x2D0` and run `4` where retail's stay at `3`. Their
HP-bar settle `0x51` also reads `520` to `540` against the table's `595`: those stages
cost less than the fights the full-party rows came from.

Recorded with the ghosts counted (`--ghost-trace`, a row per `jal 0x80048A08` at
`0x8004950C`), every ghosting frame of the 61 strike states draws two, and what the pair
adds depends on the party. On a lone member it is the mesh's: Caruban's strike frames with
no part live read `364` without ghosts and `504` with, `70` a ghost. Seven full-party films
have a ghosting monster. Two sit on the `0x2BC` clamp with or without (King Frog, Mush Mush).
The other five read the pair at `626` to `660`, against `582` to `657` on the same film's
strike frames without ghosts:

| Film (full party) | Strike frames, no ghost | Two ghosts | HP-bar settle `0x51` |
|---|---:|---:|---:|
| `battle_tunnelb_gel_frog_strike` | `608` | `626` | `530` |
| `battle_chitei2_kemaro_lv2_strike` | `621` | `647` | `539` |
| `battle_nilboa_lava_face_strike` | `634` | `660` | `607` |
| `battle_taiku_terror_face_strike` | `606` | `630` | `492` |
| `battle_korb2_kemaro_strike` | `657` | `632` | `544` |

So the pair lifts a full party's frame by about `25`, a quarter of the mesh cost, and on one
film the ghosting frames are the cheaper. The walk draws both ghosts whole either way; the
ghosts start with the swing, whose frames differ from the walk-in's in everything else the
frame draws, so the difference of the two medians is not the ghosts' cost alone. Gel Frog
shows it frame by frame: the pair's first four frames read `649` to `665` over a `608` base,
`+45`, and ten frames later, with the same two ghosts up, the frames read `578` to `591`. The
base moved `70` under them. No count the `World` holds reads that move (the formation term
above fails the same way), so the table keeps the mesh cost, and these films stay the ones
it prices a step high.

<a id="the-table-held-out-against-the-films"></a>

**The table held out against the films.** The monster strike and cast films
([cast-sequence oracle](../tooling/cast-sequence-oracle.md#a-monsters-physical-attack))
log retail's step every vsync. The ring over the table, run over each film's own
sequence of action states and pass boundaries, reads retail's step on `.91` of the
held-out strike vsyncs (half the films, split by name). The best single step per film
reads `.918`, so a model that only names a step per fight could gain less than one
vsync in a hundred. What is left moves inside one action state at one load:
- a full party's strike that drops to `2` sixteen passes into the HP-bar settle `0x51`;
- a lone member's strike on four Killer Bees that climbs to `3` on the hit;
- the heaviest formations' `0x1F` / `0x20` frames, which pass `0x2D0` frame by frame
  and run step `4`.

A formation term fails held out. The alive monsters' TMD face count explains more of a
strike capture's newest ring entries than party size alone (`R^2` `.86` against `.76`),
yet a slope fit on one half of the films is `0` and on the other `0.08` hblanks a
face, which costs the first half a point of agreement, so the table carries no
formation term. The
measured cost also moves with the framing, which no `World`-side count reads.

<a id="the-capture-band-against-the-films"></a>

**The capture band against the films.** An enemy cast's module runs in `0x70`, and the
enemy cast films log retail's step and `ctx[+0x279]` every vsync. Read against them, the
harvest-state table named five of the eighteen casts; every other arm ran the ordinary
step (`2` under a replay's pin, `3` for a full party in play) where retail runs `4` on
`.62` of those vsyncs and `3` on `.22`. A row per recorded cast (the step each arm
spends the most vsyncs on), with `4` for every arm past the setup of a cast no recording
names, fit on half the films reads the other half's step
right on `.71` and `.91` of band vsyncs, against `.40` and `.48` for the table without the rows. Steal
is the light one: its dash and item flash run `3`. A recorded cast's gaps are arms too
short to read and keep the ordinary step. The port carries the rows but not the `4`
for unrecorded casts: a still whose gate counts passes lands on another pass at `4`
(`gaza2_card_neo_star_slash_mid_cast` `.739` at `4` against `.999`), so an unrecorded cast keeps the
ordinary step until a film of it reads its arms.

Feeding each arm's step through the ring as a cost instead of installing it, so a cheap
arm after a dear one reads `3` until the ring empties, scores the same within a
thousandth on both the enemy films and the Seru films; the installed step stays. The
Seru table, one fight's reading, holds across fights: over 44 Seru films on
three stages it reads retail's step on `.90` of band vsyncs, and a refit from half of them
gains nothing on the other half.

Run over all 36 films the rows read the step right on `.74` against `.40` without them and leave
the mean `within` level (`.821` against `.820`). Three casts score lower on the rows'
steps: Glare's arm 1 (`.783` against `.815`), Power Charge's arm 1 and Hyper Crush. Run on
retail's own steps (`--retail-steps`) they score as the table does (`.787`, `.957`,
`.665`), so the step is retail's and those bodies are what fall short.

Death Game is held at the ordinary step. Retail runs its dice arms at `1` and `3`, but on
those steps the port's arms 3 and 5 score `.79` and `.78` against `.94` and `.99` on the ordinary step, so its
bodies still count per pass something retail counts per vsync.

The boss casts filmed off their harvest states (Cort's Guilty Cross, Mystic Shield and
Mystic Circle, Zeto's Call Wave, Koru's Blade Breath, Thunder Needle, Gigaton Press and
Ultra Charge) carry rows read the same way. Their whole-screen arms run `4` where the
port's ordinary step is `2` for Koru's lone Vahn and `3` for a full party, and the
cost those arms leave in the ring also carries into the Done band: Koru's `0x51`
tails gain most of the lift. Two arms keep the ordinary step because their reading
loses to it: Guilty Cross's arm 5, which retail splits between `2` and `3`, and Thunder
Needle's hit, mostly `3` in retail but run straight after arm 3's `4`.

<a id="what-the-arm-step-table-is"></a>

**What the arm step table is.** One recording per cast (`party_basic_attack_vs_gobu_gobu`),
the step each arm spends the most vsyncs on. Measured against that and three other fights:

- **It is not the box.** Repeat recordings of Iota, Ozma, Terra and Theeder read the same
  per-arm histograms within a few vsyncs: the cost is the emulated machine's (CPU and
  GPU cost model of PCSX-Redux), not the host's. On a voiced arm that machine's cost is
  mostly its CD response time ([the CD stop watch](#the-cd-stop-watch)); the players' timing runs
  the table re-read at a console's (`CONSOLE_ARM_STEPS`).
- **It holds across fights where the screen is the effect's.** Gimard in `battle_map01`,
  `battle_tower` and `battle_kor` reads arms 3..11 as the table's fight does, within a few
  vsyncs, and Ozma's arms 6..20 and 24 read `4` in `battle_kor` too.
- **It does not where the stage shows.** Gimard's arm 2 reads `1` here and `1` then `2`
  on two of the other stages; arm 12 spends 244 vsyncs at `2` in `battle_kor` and 10 here;
  Zenoir's arm 6 and 7 are mixed `3`/`4` on two stages and nearly all `4` on a third.
- **The step moves inside an arm.** Gimard's arm 6 runs `4` for 64 vsyncs, `3` for 46
  and `1` for 70, as the sixteen-frame ring empties, and the table holds one value. Over
  the 29 recordings the table agrees with the recording on 91% of band vsyncs.
- **A frame's cost moves inside an arm too, and the ring cannot recover that.** Read
  frame by frame off the recordings' `cost` column, Gimard's arm 6 is sixteen clamped
  frames, while its cast line still loads, and then frames under `0xF1`: the ring walks
  `4`, `3`, `1` from those two costs, where one modal `1` ran the arm half again as many
  passes. Ozma's arm 21 costs the clamp for `23` frames and `674`..`712` hblanks for the
  other `55`; Nova's arm 16 and Meta's arm 15 fall as their effect leaves the frame,
  Terra's arm 3 climbs as its vortex fills it, Gimard's arm 4 opens on one frame under the
  clamp, and Barra's arms 6 and 7 sit on a rung's edge and cross it now and then.
  `CAST_ARM_COST_TAILS` carries a row wherever an arm's rung changes
  (`cast_arm_frame_step_on_pass`, the pass counted through the band's two states),
  generated by [`cast-arm-cost-rows.py`](../../scripts/ci/cast-arm-cost-rows.py): on a
  frame's first row the recording's `cost` is the entry that frame's own pass stored, and
  a step of `4` there is a raw cost past the clamp. A frame whose first row is read
  before its own frame end is the one exception, at any step: the counter bump and the
  ring store sit apart in the frame, a vsync read between them holds the frame before's
  entry, and the frame's next row (same frame, same arm, another entry) holds its own,
  which the generator takes. Read at step `1` only, Gilium's `0x95` film reads `.9639`;
  at every step it reads `.9864`, Jedo's `.9570` against `.9560`, and no other Seru film
  moves. Iota's arm 3 and Barra's arm 3 open on such a
  frame (`258` and `522` hblanks where the first row read `171` and `143`); read on the
  stale entry, Iota's arm runs a second step-`1` pass where retail's runs `2`, `43` passes
  for `42`, and the plain film's stream leaves retail's words at arm 4. It is the summon band's reading of
  what `CAPTURE_ARM_READ_TAILS` holds for Kiss of Death, and the same kind of measurement
  as the table: one emulated machine, one fight. With it the engine's arms run retail's
  pass counts through the band (Gimard's arms 2..6 `64`, `1`, `9`, `8`, `99`, as the
  recording), and since each pass draws the frame driver's `rand()`, the plain film's
  stream stays on retail's words as far as the counts hold
  ([the band's pass count](../tooling/cast-sequence-oracle.md#the-bands-pass-count)).
  The table is the generator's whole output over the Seru set's recordings, not a hand
  fit: hand rows that skip the own-entry read stand a pass
  off in a third of the arms (Juggernaut's arm 25 drops to `3` on its `31`st pass where
  the recording drops on its `30`th, Spoon's arm 4 ends on `3` where the recording's last
  frame reads `4`), and each one parts the plain film's step from retail's for the rest
  of the arm. Regenerated, the Seru set's plain image mean reads `.9882` against `.9811` on the hand rows
  (Barra `.982` against `.939`, Palma `.998` against `.961`, Juggernaut `.995` against `.970`, Ozma
  `.983` against `.958`, Spoon `.990` against `.971`), level with the same films on the
  recordings' own steps, and the sustained camera error reads `1.8` pixels against `2.6`.
  Shifting every row a pass later reads `.959`.
- **The capture band reads its arms the same way.** `CAPTURE_ARM_STEPS` holds the step
  each enemy cast's arm spends the most vsyncs on, and the engine pushes it into the
  ring as each frame's cost. The step is the ring's, though: an arm that opens behind
  dear frames and runs cheap reads the dear step, and pushed as a cost it holds the ring
  sixteen passes past the arm. Megaton Press's arm 5 costs `335`..`356` hblanks (rung
  `2`) from its tenth frame under a step of `3`; pushed as `3`, the ring holds `3` sixteen
  passes into arm 6, where retail's drops on its fifth frame, and the stream reaches
  arm 9's rock deal eight words behind. `CAPTURE_ARM_COST_TAILS` takes rows off the
  recordings' `cost` column (`cast-arm-cost-rows.py --capture`): the rung per frame,
  run-length coded, a row where it changes for three frames or more. A cast filmed in
  two fights takes rows only where both films carry the column and read the same rows,
  since an arm that shows the stage costs what that fight draws. The generator
  reproduces Fatal Decision's arm 4 and 6 rows and Evil Seru Magic's arm 24 rows,
  the hand-fitted ones, to within a pass. Over the 29 enemy films whose casts the rows
  reach, the image mean reads `.9427` against `.9322` without them, with every cue held: Megaton Press
  `.933` against `.802`, Mystic Shield `.982` against `.919`, Rogue Thunder `.903` against `.865`,
  Green Slime's Divide `.987` against `.970`, Guilty Cross `.998` against `.985`.
- **The band opens cheap, whatever the party.** The arms no recording reads a step for
  (the page-in pass and the drive's seek) cost `122`..`236` hblanks on the lone-caster
  films and `165`..`221` on a full party's (`kor`, `tower`): the module draws its own
  scene with the party off the frame. They are priced at `SUMMON_BAND_FRAME_COST`, under
  `0xF1`. Priced off the ordinary row, each stores a step-`2` entry (`3` on a full party)
  that holds the band's first arm for sixteen passes: Gimard's arm 2 runs `49` frames where
  retail's runs `64`, one frame-driver `rand()` short on each.
- **A full party costs some arms more, and the tables do not say which.** Six full-party
  recordings (Gimard, Barra and Gizam on `battle_kor_spoon_strike`; Zenoir, Barra and Iota
  on `battle_tower_swordie_strike`) against the lone caster's: every clamped arm reads the
  same, most arms under the clamp `0`..`25` hblanks more, and four `29`..`135` more
  (Barra's arm 3 `338` to `473` and `423`, its arm 4 `231` to `274` and `272`, Gimard's
  arm 6 `182` to `211`, Iota's arm 3 `77` to `110`). Where that crosses a rung the pass
  count parts: Barra's arms 3, 4, 6, 7 and 8 run `25` / `33` / `92` / `79` / `60` engine
  passes for retail's `22` / `29` / `88` / `72` / `52`. A flat lift of the frames on a
  rung's edge would be wrong on Zenoir's arm 7, an edge run that reads `3` on both, and the
  engine's own seats cannot gate it: all three members stand hidden through the band.
- **What the full party adds is its bodies' ticks, stretched by the stop watch.** Hidden
  members still tick. Priced by the retail runner (`retail-exec battle-cost --mode parts`
  and `--mode spans`) on states from inside Barra's arm 3, the lone caster's
  (`party_basic_attack_vs_gobu_gobu`) and Gala's on `battle_kor_spoon_strike` link the same
  primitives and call every routine as often, except inside the actor-list tick
  `FUN_8002519C`. There the battle anim tick `FUN_80047430` runs once a body (`2` calls
  against `5`): about `3700` cycles a monster's, `7600` a party member's, which runs the
  facial animator `FUN_8004C7B4` inside it (`1` call against `3`), whose eye and mouth
  MoveImages queue GPU transfers (`FUN_8005A1C0`, `2` against `6`). Two more members and a
  second monster are `8` to `9` hblanks of interrupt-free work a frame. A voiced arm stretches it: a `--cd-trace` recording of each
  cast reads the stop watch's polls at `.64` to `.67` of every frame of arms 3 to 6 on both
  sides, so the frame's work is about a third of its cost. Read that way, the work runs
  `84` / `95` hblanks a frame on arm 4 (lone / full) and `218` / `224` on arm 6, and the
  costs `235` / `277` and `610` / `630`. The dear arms are the voiced arms whose small
  work term the stretch carries across a rung. Arm 3's first frames add the fight's stage
  besides (the kor walls link `134` primitives on leaf `0x80045584` where `map01`'s sky
  links `42`), which is the stage, not the party. On a console the polls take about `.065`
  of the CPU ([the stop watch](#the-cd-stop-watch)), so there a full party adds about the
  bare work. The engine holds the counts (bodies on the field, party members), but its arm
  tables carry rungs, not costs, so it has no base to add the term to.
- **A longer fight runs an arm past its recording.** Gimard's arm 12 on
  `battle_kor_spoon_strike` runs `173` frames, its tail at step `2` (about `278` hblanks).
  The lone arm closes after `67` frames on one `209`-hblank frame, and that row stands for
  every later pass, so the engine runs the full-party tail at step `1`: `248` passes. Without
  that row the arm runs `165` passes and the film reads `.806` against `.808` (its arm 12 is
  held by the camera and the damage roll, not the count); taking every arm's closing frame off
  the rows costs Gola Gola's lone film (`.955` against `.994`), since the closing entry carries into
  the next arm through the ring, so the rows keep it.
- **A long seek hold loads the frame it ends on.** A module's seek arm waits on the drive
  when the selector's seek is still in flight. One of PCSX-Redux's ordinary `1..4`-vsync
  seeks fits inside the frame's own wait and stores nothing dear
  (`SEEK_HOLD_FREE_VSYNCS`); a longer one is charged its length, on the summon band's
  states, which is where it is measured. The driver stores a duration of `0x2D0` or more as
  `0x2BC` but steps off the raw one (`0x800170F8..0x80017154`), so the pass behind the hold
  runs at `4` and the fifteen behind that at the clamp's `3`. The full-party Zenoir
  recording (`battle_tower_swordie_strike`) spends `11` vsyncs on its seek arm and its
  ring reads `3` for the sixteen frames behind, on arm 3's own `164` hblanks, where the
  full-party Barra recording holds `3` vsyncs and runs on at the close-up's `2`. Without
  the entry the engine ran the tower cast's arm 3 for `103` passes against retail's `76`
  (`84` with it), and the mednafen stills `zenoir_summon_mid_cast` and
  `slippery_summon_mid_cast`, which stand behind such a hold, landed a pass
  off (camera `.991` and `.999`).

The cause is the frame's cost, which a table of arms can only sample. Modelling it would
take a per-frame cost out of the engine's own draw lists through the sixteen-entry ring;
the corpus states hold the ring (`zenoir_summon_mid_cast` reads a clamped frame in arm 3,
where the table says `1`), and those are the data to calibrate one against.

A corpus replay gates on a word and lands on a pass, so a coarser step moves the frame it
lands on. `vera_summon_mid_cast` gates on fade age `70` and arm 3: without the table it
stops at tick 544 on step `2`, with it at tick 546 on arm 4's step `4`, the same fade age
one pass on (`.969` with the table against `1.0`). `gimard_burning_attack`'s gate is the walk yaw in arm 11, and
at step `4` a pass moves it by 192 (`.73` against `.863`). Retail's own ring reads `4` there, so
the table's value is right. That the replay's lattice is what moved is the reading of both
falls, not a measurement of Gimard's; emptying the row restores both.

What Gimard's late arms hang on is the pass count ahead of them, not their own step.
Off retail's pass counts the film (`scripts/ci/cast-sequence.py --spell 0x81 --state party_basic_attack_vs_gobu_gobu`)
reads arms 10, 11 and 12 at `.869`, `.770` and `.946` on the engine's steps and the same on
retail's (`--retail-steps`), with the burn puffs in other places: their jitter is a
`rand()` deal, and the stream reaches the arm on another word. With the invoke state and
the arms ahead running retail's pass counts the film ends every arm on retail's seed
word and reads `.982`, `.984` and `.975`
([settled](../reference/re-settled-threads/battle.md#threads)).

**A cheap arm runs the ring's step until it empties.** The port reads the arm's table
step as its frames' cost through the ring (`World::apply_cast_arm_frame_step`): the step a
pass runs is the ring's after the pass before it. A clamped
frame stores `0x2BC`, which reads `3`, so the sixteen passes after a step-`4` arm run `3`
under a cheaper table. Kiss of Death's recording (`--retail-parts`,
`battle_map01_lippian_kiss_of_death_mid_cast`) holds it: arm 5, the victim alone at `2` by
its table, runs `3` for `45` vsyncs and then `2`; the engine runs one pass of `4` and
fifteen of `3`, and the Kiss films' step agreement with retail reads `.94` against `.89` on the table step alone.
Gimard's arm 6 gains its `3` band (`45` vsyncs against retail's `46`). Over eighteen
recorded casts (twelve enemy casts, six summons) the frame means hold (`.8863` against
`.8861`). What the ring cannot hold is a cost that falls inside an arm. Kiss of Death's
arm 4 runs its last passes at `3` because the frame's cost drops from the clamp to about
`595` (the recording's `cost` column) while no effect part changes: the line's CD-XA read
stops loading the frame, at vsync `445` on this recording and `448` on Lip King's, `444`
after the line's start (the drive word's clear on a `--watch` recording). The table carries
that drop as a pass count inside the arm (`CAPTURE_ARM_READ_TAILS`: `4` for `27` passes,
then `3`), since the default clock runs the loaded frames at their step and so reaches the
read's end in wall time far later than retail's overrunning frames do. Gimard's arm 6 opens
on `64` vsyncs of `4` the same way and keeps its table step.

**The arms read as a cost.** The Seru recordings log the ring's newest entry, so each arm's
frames have a cost as well as a step: the median over the arm's frames, `721` for a frame on the
clamp. Run through the ring law over each recording's own frame sequence, retail's own costs read
its step on `.996` of the band's game time, the arms' median costs on `.88`, and the step table on
`.72`; the cost carries a clamped arm's `4` into the cheaper arm after it for sixteen frames and lets
an arm whose frames sit under the clamp (Ozma's arm 21, Iota's arm 11, `704` and `598`) fall to `3`
as retail's do. In the engine neither form helps the films. Fed through the ring as the frame's cost
over the 29 Seru films, step agreement reads `.889` against the table's `.895` and the frames `.862` against
`.869`; taken as the arm's step (`step_of_cost` of the median, the cost left in the ring) it reads
`.882` and `.864`, and Odd Dimension falls to `.577` against `.710`. The table stays. The opening arms
read `1` on a lone caster where the table leaves the ordinary `2`, which moves the summon's CD-seek
hold, and an arm the cost lowers to `3` re-deals what its passes seat.
Those runs take an arm's step on its own first pass. With the step opening on the pass
after ([above](#a-pass-runs-on-the-step-the-frames-before-it-left)) an entry is read as the
arm's cost, and one entry form differs: an arm one pass long runs on the step the arm
before it left, so its step column names that arm. Those entries take the cost column
instead. Iota's arm 4 costs the clamp where its step column reads `1`, so arm 5 opens on `4`
as retail's does, and the film's arm 5 reads `.633` against `.400`.

**The two emulators price an arm differently.** The ramp is the law's, so both emulators run
it, but how far it reaches depends on what the frames before the arm cost, and that is the
emulated machine's. On PCSX-Redux Cort's Guilty Cross (`chitei2_cort_pre_guilty_cross`) opens
arm 1 at step `3` and runs `4` from its second pass on the clamp; the Mednafen state the PCM
channel replays (`cort_guilty_cross_mid_cast`) holds its arm-1 ring at `626..668`, step `3`.
Zenoir's arm 5 opens `1`, `3`, then `4` on PCSX-Redux (`party_basic_attack_vs_gobu_gobu`),
where the Mednafen state already reads step `3` in arm 3, which runs `1` on PCSX-Redux. The arm
table is the PCSX-Redux reading, so a replay of a Mednafen state takes the ramp from the wrong
machine's costs, and the PCM channel's cast windows, recorded on Mednafen, part from it by about
two vsyncs on both casts. Taking an arm's step on its own first pass hides that by accident.

A replay's stretched frame (`World::stretch_battle_frame`) keeps its step for the pass after it:
the ring's pending step waits for the stretch to settle. Taken on that pass, it undoes the
stretch, the drive stretches again every pass, and Guilty Cross's replay runs frames of `2`, `3`
and `4` vsyncs in turn until its gate.

Neither Ozma (`.635`) nor Odd Dimension (`.710`) loses its film to the step. On retail's own steps
(`--retail-steps`) they score `.632` and `.724`. Ozma's arms 6 to 20 already match retail's step on
every game-clock vsync, its slow frames are paired by the game clock, and its arms 7 to 9 score
`.35` to `.46` on what they draw; Odd Dimension's low arms 5 to 7 (`.41` to `.54`) run no slow frame
at all.

**The action SM's cadence.** Retail runs `FUN_801E295C` once a battle frame.
The battle frame driver `FUN_80046A20` calls it (`jal 0x801E295C` at
`0x80047048`, then the separation pass `jal 0x80051078`), and that driver is an
actor node the master frame driver's `FUN_8002519C` passes tick once per
main-loop pass. The frame-end pass `FUN_80016B6C` paces the loop: it stores
the step to `0x1F800392` and calls libetc `VSync(step)` (`jal 0x8005FB84` at
`0x800171C0`, `VSync(0)` for a step below `2`). So one SM pass spans `step`
vsyncs, and every timer the SM drains by `DAT_1F800393` drains a whole frame's
worth per pass. A one-pass state such as the action seed `0x0C` therefore
lives for a frame. Its case-6 arm on the `0x800` rung walks one camera step
before `0x14` re-arms on `0x200`, which is the pass the `super_queue_replace_*`
captures hold.

The engine runs retail's cadence by default
(`WorldToggles::battle_sm_frame_cadence`, `World::battle_sm_pass_due`; a
native session lowers it with `LEGAIA_BATTLE_FRAME_CADENCE=0`, the play page
with its "Retail battle cadence" box, and the SM then runs every vsync with
timers draining by one). On it the whole battle pass runs on the first tick
of each `BattleFrameClock` frame, a frame step of vsyncs at once, and every
tick between holds:

- **The order inside the pass.** The frame driver's work comes first: the
  SM with `frame_dt` the step, the separation pass, the stage colour pass
  `FUN_80050120` at `dt` the step, and the camera. The actors' anim tick
  `FUN_80047430` follows (`World::tick_battle_anim_pass`): the cursor advance
  scaled by the step (`(dt * rate * clip_rate) >> 1`, `0x80047730..0x8004775C`),
  the root motion, the hit walk with its event-path cut, then the commits.
  The cast tick's census and its effect-child drive (`FUN_801E09F8`, the
  move-FX streak and the homing slots, `World::tick_battle_cast_drive`) come
  last, with the draw: the routine's one caller is the battle draw tick
  `FUN_800480D8` (`jal 0x801E09F8` at `0x80048130`, in the preamble the frame's
  first drawn body runs behind the latch `ctx+0x272`), and the master frame
  driver `FUN_80016444` runs every list's tick pass `FUN_8002519C` ahead of its
  draw passes `FUN_8001D140`. So the SM reads the census the pass before
  measured, and a projectile that lands stages its victim's reaction after
  that seat's node tick has run ([when a staged clip commits](battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).
  What the cast tick itself draws or stores shows on its own pass (the flight
  ribbons, the victim's tint, the landing cue). A node it links - the landing
  flash's fade actor, a list's effect children - first ticks on the next pass's
  walk and first shows there: Astral Wave's recording brightens one frame after
  the landing pass (`World::release_draw_spawns`). A bit-7 list byte is not a
  node: it seats an effect-pool master on the spot (`jal 0x801DFDF0` at
  `0x801E11A0` / `0x801E1434`), behind the pass's walker sweep (`0x80048128`)
  and ahead of the burning puffs the same draw sheds (`0x8004A820`), so its
  children still first show on the next pass, but the pool takes them in that
  order. A `--fx-spawns` recording of Zenoir's Fire Claw holds the flight's
  `0x11`, the landing's `0x11` and then the victim's `0x0B` on the landing
  pass; held back with the nodes, the port seated the puff first, and every
  later child slot and `rand()` draw of the burst parted from retail's.
  Every commit `FUN_80047430` makes sits after the advance
  (`0x800478EC..0x80047A44`) and `FUN_8004AD80` zeroes the cursor
  (`sh zero,0x68` at `0x8004B068`), so a clip the SM stages starts the next
  pass on its first keyframe. The draw closes the pass: `FUN_8004998C` stores
  every body pair from the pose the pass left, and the next pass's SM and
  camera read those.
- **What pins the order.** The close-up accumulator `ctx[+0x87C]` gains
  `8 * step` in the SM's framing prologue (`0x801D5900..0x801D5914`) and a
  commit zeroes it beside the cursor (`0x8004BF74`).
  `rim_elm_gimard_victory` holds accumulator `16` beside cursor `16` one
  step-`2` pass after an event-path cut, and `theeder_summon_mid_cast` holds
  `72` beside `36` three step-`3` passes after a commit. Framing ahead of the
  anim tick reads both; framing after it reads `32` and `96`.
- **The counters move on the pass.** The camera's prologue counters (the
  accumulator, its ramps, `clip_age`) advance a frame step at the step that
  runs the pass (`BattleCamera::set_pass_granular`), and the action yaw
  counter `ctx[+0x6DA]` gains `step * 4 / 3` a pass, `1` when that is zero
  (`0x801E29E4..0x801E2A24`): `4` at step `3`, not `3`.
- **The draw sheds the burn puffs.** The burning-body emitter at the tail of
  `FUN_8004998C` runs from the draw callback, after the anim tick and the
  walk, on the frame driver's accumulator `ctx[+0x328]` (`step << 3` a
  frame), so on the cadence the pass's last step emits them
  (`World::tick_battle_anim_pass`); the per-vsync cadence keeps the emitter
  in the impact pass.
- **Fades and effects step with the pass.** The fade actors drain the step a
  tick (`FUN_80020C14`, `lbu v0,0x393(v0)` at `0x80020C34`), and the effect
  pool walker runs one sweep per vsync the pass spans, ahead of the frame
  driver, so a flash or a spark stands where the pass left it. The walker's
  one caller is the battle draw tick `FUN_800480D8` (`jal 0x801E0080` at
  `0x80048128`), which runs after the pass; moved there (with the effect
  scene-graphs) it lifts the Tail Fire rays (`battle_gimard_tail_fire_a`
  `.816` against `.801`) and drops the summons (`nighto_summon_mid_cast` `.858`
  against `.984`, `swordie_summon_mid_cast` `.863` against `.937`), so a spawn's first
  sweep is not settled yet and the walker stays ahead of the pass.
- **A step change re-times the frame it is made in.** The replay's seeded
  step lands on the pass that entered its state, and that pass's frame takes
  the new length under the same id (`BattleFrameClock::retime_frame`). A new
  id there opens a second pass on the next tick.
- **A pass's work is one call with the step folded in, not `step`
  one-vsync calls.** Retail tests every counter and range once a pass, so a
  threshold a pass's first vsync would cross does not stop its second:
  - the cast tick's effect-child drive (`FUN_801E09F8`,
    `HomingSlots::step_pass`) moves each homing slot
    `(lut * speed * step) << 3 >> 15` (`mult` by `0x1F800393` at
    `0x801E103C` / `0x801E1098`), drops every slot counter and the streak
    word by `4 * step` (`0x801E0C1C`, `0x801E1110`, `0x801E17A8`), takes the
    phase-`1` hand-over only on a pass that opens with the word at zero
    (`0x801E0C14`), and runs the phase-`3` arm on a phase-`2` landing's
    own pass (`0x801E13D8` / `0x801E1558` fall into it at `0x801E1560`): a
    counter the landing armed non-zero takes the pass's drain, and a zero one
    hits there (`beq v0,zero,0x801E1844` at `0x801E17A0`), so Tail Fire
    (record `+0x06 = 0`) lands its damage on the landing pass;
  - the anim tick's root motion (`FUN_80047430`,
    `World::tick_battle_locomotion_dt`) steps
    `trig * speed * step * scale >> 15` behind one range poll.
- **The paged modules run inside the pass** (`World::module_pass`). Retail
  enters the summon stager `FUN_801F1ED4` and the capture tick `FUN_801F2160`
  once a pass, and each counted arm drains `scalar * delta`, drifts `k * delta`
  and tests its gate once. An arm that passes runs its writes, re-arms the word
  and advances `ctx[+0x279]` before returning
  ([cast-module](cast-module.md)), so the next arm starts on the next pass. The
  module ports are written in one-vsync units, so the pass runs `delta` of them
  and stops on the one that hands over.
- **The cast-effect driver's shot** (`FUN_801DC0A0`) holds until a camera step
  arms it, since the pass hands it in once a frame.
- **The camera frames the state the pass ran.** `FUN_801D5854` and the
  cast-effect driver are called from inside the state body, so a pass arms the
  shot of the state it ran (`World::battle_camera_state`). The summon band
  `0x32..=0x37` keeps the live state: `0x29`'s summon-route arm falls through
  into the entered state's case-6 call (`0x801E4604`, `0x801E4748`). `0x32`'s
  exit is the exception inside the band: its body walks case 6 (`0x801E4984`)
  before the drive test that stores `0x33` (`0x801E4994`), so the storing pass
  is framed by case 6 and the close-up's first shot is the next pass's, its
  accumulator a step in. Armed on the storing pass, the close-up cuts to TR z
  `2097` where retail's films ease `2963`, `2877`, `2681`; framed as retail
  frames it the walk matches the films value for value and the lone-caster
  `0x33` segments read `.85` against `.75`.
- **The retail-compare seed** starts the yaw-coin steer at `0x14`, since the
  seed's `0x800` value is no coin. A capture's yaw counter is the word its
  last pass left, after that pass's prologue drift, so ahead of a tick that
  runs a pass the steer pins it one pass's drift short
  (`World::battle_sm_pass_due_next_tick`); pinned whole, every pass frames
  `rim_elm_gimard_victory` four units round (`image` `.821`, against `.887` pinned short). A replay's summon flash is re-run to the
  capture's age once the gate holds (`PhaseGate::align_fade`): retail's own
  frame step varies frame to frame, so its flash can sit between two of the
  replay's passes ([retail-compare](../tooling/retail-compare/battle-drive.md)).
  A `0x32` capture's displayed frame is the `0x29` pass before the state was
  entered (its RAM holds one whole pass in `0x32`, the display two passes
  older), so the image child takes the RAM's gate and re-runs to the tick the
  display lag back.

Measured over every battle state against the per-vsync run of the same
build, the retail-disc rows that read higher on the cadence are `theeder_summon_mid_cast` `image`
`.994` against `.880` per vsync, `gimard_burning_attack` `.846` against `.817`,
`juggernaut_summon_mid_cast` `1.000` against `.981`, `gimard_summon_start` `.998`
against `.981`, `battle_gimard_tail_fire_b` `.910` against `.897`,
`battle_melee_hit_spark`, `gizam_summon_mid_cast` and `horn_summon_mid_cast`,
and `camera` on `gimard_burning_attack` (`.999` against `.963`). The summon
close-ups read the body pair the last pass drew, as retail's do, once the pair
averages the stream's own parts
([battle-action](battle-action.md#where-an-action-leaves-its-combatants)).
Three alignments of the replay hold the rest on retail's frame:

- **A capture-band module arm on retail's lattice.** A directed module's
  countdown and the caster's clip move in whole passes from the arm's start,
  and retail's mixed steps can leave them half a pass off that lattice
  (Guilty Cross: arm-1 word `456` and Cort's cursor `142` against the
  replay's `464` / `448`). The drive stretches one pass of the arm a step
  longer (`World::stretch_battle_frame`) so both land on retail's
  ([retail-compare](../tooling/retail-compare/battle-drive-capture.md#placing-a-capture-inside-a-state)):
  `cort_guilty_cross_mid_cast` `.960` against `.952` unstretched.
- **The walk taken back over its passes' own steps.** Burning Attack's
  history is the `0x2BC` clamp and its passes run step `4`, so the displayed
  frame's walk-yaw gate stands eight vsyncs back on the cadence, not twice the
  history's step `3`.
- **The homing landing's pass** (above): Tail Fire's popup and its victim's
  reaction stand a pass late without it.

The retail-disc rows that still fall are within a few blocks.
`freed_summon_mid_cast` reads `.994` per vsync and `.988` on the cadence: at
the pass grid's gate tick the close-up trails its target by a unit more, and
the rays' and Gala's edges shift with it. `battle_noa_miracle_art_combo`
falls `.003`, and `cort_guilty_cross_mid_cast`,
`cort_evolved_final_crisis_mid_cast`, `battle_gimard_tail_fire_a`,
`vera_summon_mid_cast`, `rim_elm_gimard_seru_capture_before` and
`nivora_duel_mid_blazing_slash` fall `.002` at most.

On the patched-disc rows `shiny_refactor_gimard_plus35` (`.930` against `.948` per vsync),
`delilas_gi_spirit_streaks_v2` (`.940` against `.956`) and
`shiny_refactor_gimard_levelup` (`.835` against `.847`) fall, and the
`battle_gaza2_park_0x19` trio loses its frame: the image child's drive parks
in `0x5A` short of the phase on the cadence.

Taking the displayed frame (the gate's tick less the two-frame display lag)
for every capture on the cadence does not help: on the replayed casts the
summon flash moves off retail's (`juggernaut_summon_mid_cast` `.788`,
`freed_summon_mid_cast` `.023`).

### Screen shake

`FUN_801D9D30` jitters the translation pair `0x800840B8/BC` by two LCG samples
masked to `0xFFFFFF >> (0x15 − amplitude)`, where the amplitude is
`_DAT_8007B630`. That global has one retail non-zero writer: field-VM opcode
`0x4C` outer-nibble `8` sub-`4` (`[4C, 84, amplitude]`, arm `0x801E2134`,
jump-table slot `0x801CEF58`); the scene reset `FUN_8003A024` zeroes it.
`FUN_801D9D30`'s only callers are the field-family overlay's per-frame camera
updaters (`0x801D1344` and siblings), so in retail the shake is a field effect
and no caller is resident during a fight.

The port models the opcode (`FieldCameraMotionHost::set_shake_amplitude` ->
`World::camera.shake_amplitude`) and steps the kernel from the shared battle
camera, which owns the same translation pair. The offset is held beside the
framing pose rather than inside it, so a live shake cannot stall a rate-clamped
glide.

### The smooth battle camera (enhancement)

The battle pass runs once a battle frame and the frame then waits out its step
([the frame step](#the-frame-step)), so the walker `FUN_8002149C` moves the
camera, and the anim tick `FUN_80047430` moves every body and its parts, two to
four vsyncs at a time: an entry sweep or a summon's fly-round draws 15 to 30
poses a second and holds between them. The port's default draws every vsync
(`WorldToggles::smooth_camera`, the same knob as the field's
[smooth camera](cutscene.md#the-smooth-camera-enhancement); off under
`pin_retail` / `--retail`, and on the per-vsync battle cadence, where nothing
holds). It is one knob rather than a battle twin because it makes one promise,
a camera drawn every vsync along the path retail steps, and both halves are
presentation-only with retail one switch away; the battle half's delay is a
property of how it keeps that promise, not a separate choice to make.

A field glide knows its next pose in advance, so the field draw leads. A battle
camera does not: every pass re-arms its tween from the live actor records
([the tween is an ease-out](#the-tween-is-an-ease-out)), so there is no pose to
lead to. The battle draw therefore runs **one battle frame behind**:

- `World::observe_battle_present`, at the end of every `World::tick`, keeps the
  state the last battle frame closed on beside the live one: the camera pose
  without its shake, each body's root (position and facing), each body's pose
  (`pose_frame`, translation and rotation per part), and each live effect
  node: every move-VM scene part (the summon creature's scene, the move-FX and
  action-FX scenes, the Mystic shield's, a stage module's) and every
  effect-pool child, by position and rotation.
- Each vsync draws the share of the frame already shown, `phase = (vsync -
  frame open) / span`, of the way from the old state to the live one. The vsync
  a frame opens on draws the frame before, whole; the live frame lands on the
  next frame's open. Angles move the short way round the 12-bit turn.
- The camera, every body's root and parts, and every effect node move on the
  one phase, so a body the camera frames holds still on screen as it does in
  retail, and an effect riding a body stays on it: a summon's invoke burst
  holds on the caster's raised fist, where with the effects drawn live its
  rays' centre slid off the fist by up to a frame of the camera's dolly. The
  ground shadows, the weapon trails, the ghost push, the value readout's
  anchor, the grid cull and the screen-FX projection draw through the same
  drawn camera and roots. The shake stays the live one, so it keeps its bite.
- A party body the carried lens passes through is left out of those vsyncs
  while a command is open (`World::battle_body_on_lens`). Confirming a spell
  that asks for a target turns the command shot half round in four battle
  frames, and the line between the two shots crosses the seat beside the
  caster. Retail takes the same turn and draws only its stored poses, none of
  them inside the body (filmed from `gaza2_card_first_menu`: yaw `2288`,
  `2741`, `3194`, `3647`, `4096`).
- The passes that hang off a body read the body's drawn state, not its live
  one, so each moves with the body vsync by vsync. Read live, each stood
  still for a frame and jumped while the body glided, and at the end of an
  art, where the last strike's reaction, the numerals, the after-images and
  the return all move at once, that read as the meshes and the damage number
  jittering:
  - The **ground shadow** sits off the drawn root by the centroid of the pose
    the body draws, turned by the drawn facing
    (`World::battle_draw_shadow_offset`). Retail's draw takes the centroid of
    the pose it has just decoded, the one it draws (`FUN_80048A08`
    `0x80049034..0x8004914C`). Off the live pose, a clip that re-centres its
    body on the node (a knocked-down monster standing up: the root steps one
    way and the centroid the other while the body stays put) threw the disc
    off the body by the whole step on the vsync the frame opened, and walked
    it back across the frame.
  - The **value readout's anchor** is the readout trio carried back toward
    the frame before's (`World::battle_draw_readout_trio`). Retail anchors a
    numeral on the trio the previous pass stored, a frame behind its body; the
    carried trio keeps that frame's distance from the drawn body. Its height
    is the pose centroid's, so a hit reaction bobbed a numeral by up to `160`
    units in one vsync and held it there for the frame.
  - The **numeral's rise** is carried back too: a numeral climbs its timer's
    step once a frame (`FUN_801DF6B8`), and the climb into the current draw
    (`DamagePopup::rise_step`, the step of the draw before) is taken back by
    the share of the frame still to show (`World::battle_draw_lag`), so it
    rises in a line rather than in stairs. A numeral on its first draw has no
    climb and stands where it spawned. The square grows on the same phase:
    its half-extent and the minimum width the timer sets both read the
    carried timer (`battle_numerals::popup_value_cells_carried`), and the
    anchor keeps the drawn trio's fraction (the halved `Y` included) and the
    carried rise's own: rounded to whole view units, a fast-moving body's
    numeral stepped `1`, `3`, `1` pixels where it glides at `2`. On the
    frame whose own run reaches the resting row (the renderer's clamp at
    `0x801DFADC`) the carried anchor would rise through the clamp in the
    frame's first vsyncs and stand on the row for the rest, so that frame
    moves on a straight line from where it began to the row instead
    (`battle_numerals::popup_value_cells_drawn`): retail, drawing once a
    frame, puts the numeral on the row in one frame and never short of it.
  - Each **after-image ghost** is its ring slot carried back toward the slot
    one frame further back (`World::battle_ghost_carry`), so a ghost `depth`
    frames behind the live body trails the drawn one at the same distance. A
    ghost whose pose has a limb that jumped draws its slot's pose at the
    carried position; a ghost placed rather than moved draws its slot, and
    so do a body's ghosts on a frame the body lands
    (`World::battle_draw_landed`). Both hosts turn a ghost by its body's
    drawn facing.

  The disc-gated `engine-session` test `art_end_jitter_disc` holds all
  three: it fights a card save's formations with every member typing an
  art and checks every battle vsync for a shadow off the drawn body, a
  numeral or ghost that jumps for one vsync (a track starts over where its
  body lands, and a numeral reaching its resting row ends a climb), and an
  effect still carried on a vsync every body lands with a cut.
- An effect node is known by a handle the draw lists carry
  (`SummonPartDraw::node` / `RibbonDraw::node`: the part's index under its
  scene's key, `present::fx_node`; `EffectSprite::slot`: the pool slot). A
  node born this frame draws where it spawned; a node whose age falls under
  the same handle (a new child in a reused slot, a new scene in a reused
  list place) or whose identity changed draws live, and a node gone from the
  live frame is gone from the draw, so nothing lingers past retail's frame.
- A looping node draws its wrap at once. A spark that rises and drops back to
  its emitter steps steadily one way and then jumps the other, and drawn on
  the line between it would sweep back across its own path for a frame. A
  step that turns against the node's step the frame before and is at least
  twice as long plus `32` units is that jump (`present::is_wrap`), so the
  node lands; a bounce keeps its speed and still steps.
- The streak ribbon's anchors ride the same phase: each point of a cast
  arm's ribbon ring and of a landed projectile's bolts
  (`BattleState::cast_ribbons` / `flight_ribbons`, the trios `FUN_801E1D98`
  is handed) is a node of its own (`World::battle_ribbon_point_shift`), so a
  ribbon on a moving body or projectile stays on it. A ring whose trail or
  point count changed is a new ring and draws live. The move-FX streak's
  launch point and the clip-tag ribbon's seat are fixed for the effect's
  life, so the drawn camera alone carries them.
- A cut draws its landing at once: a change of camera owner (the phase camera,
  a stage module's camera), or a step of `480` angle units, `1800` TR units or
  `480` focus units in one frame (`present::CUT_*`). Across the film sets the
  ease-out's opening steps run under about `450` angle units, and the cast
  modules' cuts from `512` up. A cut lands every body with the camera, pose
  and all, and every effect node: the new shot opens on the bodies where
  they stand, with what rides them.
- A step under those sizes glides. The retail film set's camera recordings
  bear this out: of `133` retail steps between half and all of the cut
  size, `122` carry on as a glide on the next pass (same direction, at
  least a third the length); in arts fights the engine's own such steps
  are all ease-out openings or a linear walk's steps, none a jump to a
  camera at rest. The `11` retail steps that stop dead after them cannot
  be told from a glide's first step on the pass they are drawn, so they
  glide for a frame.
- A body moved `1024` units or turned `1024` in a frame was placed, not
  moved, and lands, pose and all; so does a body with any part that moved
  `512` units, root and pose together. The first frames of a battle draw
  live.
- The formation recentre is a cut. The action seed's `FUN_801EFE44` puts
  an Attack's target on the stage origin, adds one vector to every
  combatant in one pass (`867` units on map02's three-on-one) and adds the
  same shift onto the camera's focus pair, so the picture holds its
  composition while the world under it moves
  ([the seed recentre](battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)).
  A step of at least `64` units that two bodies share to the unit is that
  recentre (`present::formation_shift`), and the camera and every body land
  on it. Drawn on the line, the formation slid across the floor for a frame
  while the camera stepped on the line between two focuses `800` units
  apart; landing the bodies alone drew the new ground under the old camera,
  the attacker off the edge of the shot.
- A part's rotation steps along the short arc between the two orientations
  (`present::slerp_pose_back`: quaternion interpolation of the `Rz·Ry·Rx`
  turn, written back on the 12-bit grid); its translation steps on the line.
  An art chain throws the body through a quarter turn between one clip's last
  frame and the next clip's first (Vahn's root part turns about `1100` units
  from clip `15` to clip `14`), and spin kicks turn a hand up to `1730` units
  a frame inside a clip. Stepped per Euler axis, every such turn past `1024`
  landed the whole body while its root still stepped, so the drawn body was
  the new pose at the old spot for a vsync, `130` units off the place
  either frame stood. Only a part turned `1792` units or more (near a half
  turn, where the short arc may not be the turn the clip meant) draws its
  landed orientation, alone; its translation and the rest of the body still
  step.
- The short arc needs no Euler bookkeeping. `(x, y, z)` and `(x + 0x800,
  0x800 - y, z + 0x800)` are the same turn, and the pose decoder's Euler-flip
  retry (`FUN_8004998C`, `battle_pose_blend`) crosses from one form to the
  other inside a blend, so a part can read half a turn on two axes between two
  frames while it has turned a few degrees. Read per axis, Vahn's flinch
  (clip `2`) crossed the snap on one part every keyframe: that part drew its
  landing for a vsync while the body trailed a frame behind, a jerk of
  up to `67` degrees in one vsync followed by a hold.
- It is presentation-only. The draw-side reads are `World::battle_draw_pose`,
  `battle_draw_root`, `battle_draw_shift`, `battle_draw_root_i16`,
  `battle_draw_pose_frame`, `battle_draw_shadow_offset`,
  `battle_draw_readout_trio`, `battle_draw_lag`, `battle_ghost_carry`,
  `battle_fx_shift`, `battle_sprite_shift` and `battle_ribbon_point_shift`,
  and only the two hosts' draw paths and the shared draw kernels' `_drawn`
  entries take them (`effect_model_draws_drawn`, `weapon_trail_prims_drawn`,
  `cast_ribbon_prims_drawn`, `battle_ghost_draws`). The frame census counts
  what retail links from the live entries (`effect_model_draws`,
  `weapon_trail_prims`, `cast_ribbon_prims`, `battle_ghost_draws_live`): a
  ghost carried off its slot culls differently, and counted from the drawn
  list it re-dealt the frame steps and so the fight. The camera ghost pass,
  the tint pass's latch, the
  cast ribbon's `rand` deal and every rule keep `World::battle_cam_pose` and
  the actor records, so the fight, the frame cost and the `rand()` stream are
  unchanged. Off, every accessor returns the live value, bit for bit.

Measured over a Tactical Art (`engine-session`'s disc-gated
`battle_art_walk_smooth_disc`: each body's parts posed into world-space probe
points every vsync, the jitter the mean length of their per-vsync second
difference while the body moves through states `0x14..0x28`, cuts and
placements left out), the stored poses read `26` to `40`; the drawn bodies
read `8.5` to `12`, with the 95th percentile at `35` to `50` against the
stored `124` to `169`. On the 320x240 screen, through the camera each vsync
draws with, the stepped draw reads `7` to `10` pixels (95th percentile `24`
to `33`) and the drawn bodies `0.7` to `1.7` (`3` to `8`). What remains is the clips' own motion: a strike's
keyframes change speed from one frame to the next, and a frame the cost model
stretches past its step (a span of `5` to `9` vsyncs on a heavy frame) draws
its step over more vsyncs. The chain's clip boundaries are a property of the
stored motion too: Vahn's body moves about `100` units back across clip `15`'s
end into clip `14` in the stored poses, and the draw spreads that over the
frame rather than removing it.

The price is a battle frame of display delay on the 3D scene, two to four
vsyncs; the menus, the cursors and the pad are not delayed. The action
phase's plates (the actor and target plaques, the active-actor readout bar,
and their closing glides) and the results windows' rise are position
glides, not answers to the pad, so
they draw on the same phase as the bodies they name
(`LogLaunch::seat_dy_carried`, `ActionHudClose::offset_carried`: each
record keeps the `elapsed` before its last step) and land a frame later
than stored; carry `0` is the stored arithmetic. A press shows in the
menus on the vsync the faithful draw shows it; the camera's answer to it
(the framing turning to the next member as the ring opens) starts moving
one vsync after the faithful draw's jump and arrives one battle frame
after it. The near-camera ghost
(a body drawn see-through as the camera closes on it) is decided on the live
pose: the decision is a simulation state the frame census counts, so it can
turn a body to a ghost up to a frame before the drawn camera reaches it.

### The 4× world scale

The battle base matrix `DAT_8007BF10` holds `16384 * I` (GTE `4096` = 1.0, so a
**4.0× uniform scale**) in every catalogued battle savestate at every orbit
angle. It is a base, not the composed rotation; the composed view matrix lives
in GTE scratch `0x1F8003C8`. The actor render `FUN_80048A08` multiplies that
camera matrix per actor (`FUN_8005B3A8(&DAT_1f8003c8, ...)` with the actor's
`+0x24` rotation trio, GTE TR from the actor's `+0x2C` view-translation trio).
The actors and their stage translations therefore draw at 4× under the same
camera. That is what makes the small battle meshes (party 134–284 units,
monsters 77–368) read at retail size against the deep translation:
`256 * 4*370 / 7680` ≈ 49 px for a 370-unit monster.

The 4× comes from the base matrix, not from the actor field `+0x78`, which
`FUN_8001ADA4` passes as `FUN_80043390`'s IR0 depth-cue argument
([`renderer.md`](renderer.md)).

**Every battle draw class rides the scale in the port.** The backdrop is
registered as an ordinary background actor (`FUN_800513F0` -> `FUN_80020de0`
alloc), so the port lifts the arena and the ground grid with the same
`BATTLE_WORLD_SCALE = 4.0` (`PlayWindowApp::battle_stage_model` natively,
`BattleMesh::stage_positions` in the browser upload). The camera's translation
trio is authored in this scaled space: the far framing's `TR.z = 7680` is the
eye distance to a formation whose seats are `±800` before the scale. A draw
class left at 1× would orbit at four times the intended radius and sit
`3 × seat` away from its actors, a fault invisible on a centred formation at
the far framing. Guard: `the_ground_under_an_actor_projects_under_the_actor`
projects each retail seat through both classes at every framing and requires
the same pixel.

**The scale belongs to the mode, not to the stage.** `DAT_8007BF10` is a
per-mode base matrix ([`renderer.md`](renderer.md)), and the backdrop is one
more actor drawn through it, so a fight whose stage stream does not resolve
still draws its actors and effects at 4× under the phase camera. Both play
hosts take the scale from one decision,
`legaia_engine_session::battle_fx::battle_world_scale`, and draw every battle
through the phase camera; a `SIM_PAIRS` row of the
[host-drift gate](../tooling/host-drift.md) pins the effect layers to it.

The grid's `DPCS` ramp window is **not** scaled: it is keyed on view depth
`SZ`, and the scale is a model transform under a camera whose translation is
already in view units
([near colour and depth cue](#near-colour-and-depth-cue)).

## Field-to-battle intro presentation

The transition between leaving the field and the battle scene coming up is its
own overlay, PROT 0979 `field_battle_intro`. It sequences the battle handoff
and drives one of five visual styles. Both halves are live on both hosts.

```mermaid
sequenceDiagram
    participant W as World
    participant T as "Transition entity"
    participant I as BattleIntro
    participant H as Host
    W->>T: "arm session Transition phase"
    H->>I: "one-shot field frame capture"
    loop "each frame until clock > total and ready == 3"
        W->>T: tick_transition
        T->>I: "clock sync"
        I->>H: "ScreenPrims over the scene"
    end
    T->>W: "enter battle"
```

### Handoff

`FUN_801CF5BC` is ported as `battle_intro_transition::tick_transition` and
driven once per frame by `World::tick_battle_intro` while the encounter session
sits in its `Transition` phase. Phase 7 is terminal: it raises `ready` bit 1
and stops advancing, and bit 0 comes from the post-switch spin test, so
`ready == 3` is the completion state.

Every battle entry rides this phase, as in retail: the field step roll, a
scripted carrier fight (the op-`0x3E FF` / dialogue-engage path,
`World::begin_field_carrier_battle`), and a world-map contact
(`World::begin_world_map_encounter`). A scene with no session of its own
(towns, the overworld) gets a bare bracket installed on demand
(`World::install_encounter_bracket`). A post-battle `Grace` window never
swallows a story fight (it is reset before arming). The drain into the actual
entry runs in every relevant mode: `live_field_tick` under the live loop, a
live-loop-off arm of the `Field` tick (`--no-live-loop` gates the roll, never
an armed fight), and the `WorldMap` tick (which drains into
`World::enter_world_map_battle`).

**Duration.** The session's `Transition` length is the intro's own
`DAT_801D2458`: 132 display frames, 252 for the swirl
(`battle_intro_styles::intro_duration_frames`,
[`cutscene.md`](cutscene.md#how-long-a-transition-runs-dat_801d2458)). The
entity clock counts up to the number the session counts down from. The session
arms before the style is known, so `World::tick_battle_intro` resolves the style
on the transition's first frame (`World::battle_intro_style_inputs`, the same
resolver both hosts arm their emitters through) and rebases the countdown onto
its length (`EncounterSession::set_transition_length`); a caller that set its
own length keeps it. Both clocks count display frames: the entity adds the
frame step `0x1F800393` per tick (`0x801D19F0..0x801D19FC` in the swirl,
`0x801D0E24..0x801D0E34` in the shatter), and one world tick is one display
frame, so the swirl runs 4.2 s and every other style 2.2 s. Every fade
ramp is a lead before it, and the tile shatter's records hold at their seeded
pose until `delay < elapsed * 0x3C` with `delay = rand() % 5000`, so the grid
needs ~84 frames just to finish starting.

### The five styles

| Style | Retail tick | Simulation port | Packet builder port |
|---|---|---|---|
| Scatter particles | `FUN_801CFDA0` | `battle_intro_styles::tick_particle_field` (`PARTICLE_TICK_A`) | `battle_intro::emit_particle_field` |
| Scatter with spin-up | `FUN_801D0370` (+ ring tail `FUN_801D1CFC`) | same, `PARTICLE_TICK_B` | same + `emit_spinup_ring` |
| Tile shatter | `FUN_801D0D24` | `battle_intro_tiles::tick_tile_grid` | `battle_intro::emit_tile` |
| Swirl fan | `FUN_801D1888` / `FUN_801D1A20` | `battle_intro_swirl::tick_swirl` | `battle_intro::emit_swirl_band` |
| Screen-strip curtain | `FUN_801D11D0` | `battle_intro_styles::tick_curtain` | `battle_intro::intro_quad_to_screen` |

The simulation kernels are in `crates/engine-battle-vm`. The packet builders
are `render-kernels::battle_intro` (`crates/render-kernels/src/battle_intro.rs`). `BattleIntro`
holds the style's working set between frames and synchronises its clock from
the live transition entity. The one-shot field frame capture lands the drawn
field in the texture pages each style's packets name (`Renderer::capture_scene_rgba`
-> `land_capture_rgba` on the native window, `gl.readPixels` ->
`play_intro_land_capture` on the page). The emitted `ScreenPrim`s composite
over the scene: through `RenderTarget::SceneWithScreenPrims` natively, through
the page's screen-prim pass in the browser. The hosts differ only in how the
captured frame is read back
([`host-drift.md`](../tooling/host-drift.md#screen-space-psx-primitives-across-the-two-hosts)).

### What the capture holds

Retail's intro copies the displayed framebuffer, so the capture is the frame
the player was looking at, not a re-render of the field geometry alone. Both
hosts capture their **finished** frame on the tick the emitter arms: the 3D
pass with every enhancement it runs (enhanced lighting under the chosen time
of day, the volumetric ground fog, the occlusion fade, the glow sprites) and
both screen-primitive lists (the fog-pool particles, the actor drop shadows,
the attached-light pools, the fades). Only the transition's own layer is left
out - its backdrop and strips sample the capture rather than belong to it.
The native window composes its screen layers a second time without the
transition list and reads that target back (`render_scene_frame`); the page
composes the arming tick without the transition list (`tick_battle_intro`)
and reads its frame back after the last screen-prim pass. With every
enhancement off the capture is the faithful frame the window presents on that
tick. A capture of the bare scene - the 3D pass alone - dropped all of the
screen layers, retail's fog-pool particles and drop shadows among them, and
on the page also the volumetric fog, which draws after the 3D pass.
`LEGAIA_DIAG_INTRO_CAPTURE=<png>` writes the native capture out, and
`LEGAIA_BATTLE_ARM_TICK=<n>` holds a `--battle` arm until world tick `n` so
the capture follows frames the window has already drawn.

### Where the capture lands in the page

Retail's field draws a `224`-row area starting at VRAM row `4`
(`FUN_8001DAF8(0x140)` installs both draw environments at `y = 4` and
`y = 0xF4`), and the transition init (`FUN_801CE8CC`) copies `0xE8` display
rows from row `0` - `MoveImage` at `0x801CEBC8`, `StoreImage`, the mask-bit
loop, `LoadImage(320, 256, 320, 232)` at `0x801CEC4C` - then clears three rects
to `0x0000`: `(320, 256, 320, 4)`, `(320, 484, 320, 28)` and
`(640, 256, 16, 256)`. So drawn row `d` sits at page `v = d + 4`, and every
style's texel coordinates are authored against that: the particle grids
seed `v` from `4`, and the tile grid's projection puts its top edge four
rows above the screen. A live shatter state's VRAM shows the layout exactly
(`v 0..=3` and `v >= 228` zero, `v 4..=227` all mask-set;
`scripts/pcsx-redux/autorun_tile_shatter_page.lua`).

The port lands its frame at the same offset (`vram_capture::FIELD_CAPTURE_LAND`)
and clears the same rects around it (`FIELD_CAPTURE_CLEARS`), except that it
lands all `240` rows it draws (`v 4..=243`) where retail lands `224`. Two
consequences follow from the console's layout:

- The tile shatter and the particle styles start on the field as it was;
  landing at `v = 0` put their first frame four rows high.
- The curtain's column record (descriptor `2`, `v0 = 0`, `h = 240`) samples
  from `v = 0`, so its identity frame is the field four rows *down* over four
  black rows, on the console as in the port.

The bottom tile row is the one place the port departs from the stored bytes.
The seeder stores `v = (y + 0x800) >> 4` with `sb` (`0x801D0AC0`), so the
grid's bottom edge (`v = 0x100`) wraps to `0` and a bottom-row tile maps
`v = 240` down to `0` - a squashed, inverted copy of the page. On the console
that row starts on screen row `236`, under the `224`-row draw area, so it is
never seen at rest. The port's frame is `240` rows tall, and the wrap showed
as a band of garbage across its last rows on every shatter frame;
`battle_intro::emit_tile` reads a wrapped bottom edge as `0xFF`
(`unwrap_bottom_edge_v`).

Per-style packet detail - what each emitter builds, the dispatcher flag decode,
and the two nuances the port leaves un-carried - is on
[`cutscene.md`](cutscene.md#per-style-emitters-render-track-gtegpu).
`crates/engine-render/src/tests/battle_intro_emitter.rs` pins per-style packet
counts, geometry and OT linkage, and
`crates/render-kernels/tests/battle_intro_chain.rs` the working-set arithmetic.

<a id="the-curtain-is-a-render-to-texture-and-only-its-row-pass-is-on-screen"></a>

### The curtain: a render-to-texture

`FUN_801D11D0` draws two passes to two different places. Between them it links
draw-environment packets into the ordering table; a higher OT bucket draws
first:

| OT bucket | Packet |
|---|---|
| `0x1F4` | `SetDrawOffset(0, 0)` + `SetDrawArea(320, 0, 320, 240)` |
| `0x1EA` | `FUN_801D1D9C(0x1EA, 2, 0x808080)`, the mid-pass emitter |
| `0x1C2` | the column strips |
| `0x190` | `SetDrawArea(0, y, 320, h)` + `SetDrawOffset(0, y)`, the back buffer |
| `0x12C` | the row strips |

The column pass runs with the draw area on VRAM `(320, 0)` and its offset at
zero, so its primitive coordinates are absolute VRAM. `CURTAIN_COL_DRAW_BIAS`
(`0x1E0`) makes that fit: a column that passes the visibility test (which
re-centres on `0xA0`) lands at `x` in `320..640`. That rect is what the row
pass's texture pages `0x105` / `0x108` decode to, so **the row pass samples
what the column pass just drew**. The image is warped horizontally into an
intermediate, then sliced vertically out of it; only the second slice reaches
the display.

Retail never clears, and the effect rides on two decays:

- **Display side.** `FUN_801D11D0` re-arms the screen wash
  `FUN_8004695C(0x80808)` at the top of every frame
  (`0x801D1228..0x801D1230`), so a scanline decays by 8 per channel behind the
  ones drawn after it - ~31 frames to black.
- **Intermediate side.** The mid-pass emitter `FUN_801D1D9C`
  (`ghidra/scripts/funcs/overlay_field_battle_intro_801d1d9c.txt`) is
  `FUN_80024EE4`'s shape pointed one screen right: a five-word `0x2B`
  semi-transparent quad over `x 0x140..0x140+W, y -4..H` (the display halfwords
  `_DAT_1F80038C` / `_DAT_1F80038E` biased by `0x140`) behind a
  `SetDrawMode((abr << 5) | 0xE)` packet at the same layer. With the curtain's
  arguments it subtracts `0x80` per channel from the whole intermediate each
  frame, between the draw-area install and the column strips, so a culled
  column ghosts out over two frames.

Port:

- The one-shot field capture goes in the *columns* rect only
  (`capture_rects_for`); the rows rect is the intermediate, overwritten every
  frame.
- `battle_intro::compose_curtain_intermediate` rasterises the column pass on
  the CPU, because a screen-space quad list has no render-to-VRAM target. The
  intermediate persists across frames and decays by one mid-pass step.
- A CPU model of the display buffer - seeded from the same field capture
  retail's init lands in both display buffers, decayed one wash step per frame,
  overdrawn with each frame's row strips - is uploaded into a spare VRAM rect
  and drawn as textured backdrop quads behind the live strips
  (`battle_intro::CURTAIN_TRAIL_RECT` + siblings), so the gaps between
  departing rows show the fading trail.

Two disclosed approximations: the wash drain (`FUN_80046978`) scales its
constant by the scratchpad brightness byte, taken at full brightness; and
retail's display is double-buffered, so its per-buffer trail may interleave at
half this rate. The second is an inference; settling it needs a retail frame
capture of one of the three curtain formations.

<a id="the-battle-load"></a>
### The battle load

The screen stays black for about `160` vsyncs between the intro's last frame and the
fight's first picture. `autorun_battle_entry_timeline.lua` reads it in two stretches no
pacer pass runs in:

- **The opening**, `37` vsyncs on every entry: mode `0x14`'s init works for `8`, stores mode
  `0x15` and reads the first monster species' `0x14000`-byte block (PROT 0867).
- **The stage loader's pass.** The sweep then runs its opening passes
  ([`entry_stage_load_pass`](#the-battle-entry-sweep)), and the last calls `FUN_800513F0`,
  which keeps that pass for `95` to `125`: the party's assembly (`19` for Vahn alone, `43` to
  `48` for three), a block for each further species, two sectors of the sound index (PROT 0888) and the
  region's stage stream.

| Fight | Party | Species | Stage sectors | Loader, retail / port |
|---|---|---|---|---|
| `map03` | 3 | 2 | 40 | `125` / `122` |
| `town0c`'s Queen Bee | 1 | 2 | 40 | `96` / `96` |
| `noaru` | 3 | 1 | 47 | `95` / `92` |
| `kor` | 3 | 2 | 39 | `123` / `122` |
| `tower` | 3 | 2 | 37 | `116` / `121` |
| `retona` | 3 | 2 | 28 | `118` / `117` |

On Mednafen, whose drive seeks, a `map01` fight with one species reads `51` from mode `0x14` to the
first pass (the intro's last frame included) and `99` for the loader; the port prices `47` and `99`
([the drive's law](../tooling/emulator-timing.md#data-reads)).

The retail-faithful mode holds both (`legaia_engine_battle_vm::battle_load`,
`World::arm_battle_load`): the world stands still, draws no `rand()` and drains no cue,
and the battle theme plays on over the black as retail's does. With the load pauses
skipped, the default, the fight opens on the tick after the intro.

### The transition owns the whole frame

Retail's transition init writes game mode `9`, and the field renderer does not
run again until the completion arm hands over (details, including the capture
chain and the per-style fade blend modes, on
[`cutscene.md`](cutscene.md#the-transition-owns-the-whole-frame)). The port has
no such mode: it composites the transition's primitives over a live scene.

`battle_intro::backdrop_prim` stands in for the absent mode: an opaque
display-rect quad at the farthest OT bucket, emitted on every frame of the
window as `prims[0]`, including frames a style draws nothing on. It keeps a
rest-pose patch from drawing additively over a live copy of itself, and keeps
the live field hidden once the last particle expires.

The dry stretch is retail's own. `FUN_801D0370` decays a moving particle's
colour by `-0x50505` per frame, and the tick's top-byte test masks it for good
once that underflows. Run a clock unit a frame the field would expire around a
third of the way in, before the fade ramp starts at `total - 0x18`; at the
step-`3` pace retail's spin-up frames keep, about two thirds of the grid still
draws on the completion frame ([the opening's `rand()` order](#the-openings-rand-order)). Retail spends the gap on
the CD: phase 5 issues the battle-data read and phases 3 and 6 sit in
`FUN_8003DE7C`'s "READ WAIT" poll. Because the completion arm needs
`clock > total` **and** `ready == 3`, the 132 frames are a floor rather than a
length. The intro's own reads end inside the floor on every filmed entry, so the
floor is the whole window and the gap draws as black. Guard: `every_transition_frame_covers_the_screen` in
`crates/engine-render/src/tests/battle_intro_emitter.rs`.
