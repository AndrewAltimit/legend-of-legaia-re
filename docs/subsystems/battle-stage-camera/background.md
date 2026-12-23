# Battle background: the ground grid

Part of [battle stage and camera](../battle-stage-camera.md): the procedural ground grid: emitter constants, tile source, sorting, culls, near colour and depth cue.

A battle is fought in front of a 3D backdrop of the place where the encounter started. The battle
swaps the camera and overlays the actors and HUD. For an overworld encounter the backdrop has two
layers: the flat ground grid and the map's `scene_tmd_stream` dome (sky and distant mountains).
Both are pinned from the four-angle capture set `overworld_battle_bg_angle_a..d` (one
Vahn-vs-Gobu-Gobu battle paused on the Begin/Run menu while the camera orbits).

<a id="backdrop-ground---a-procedural-flat-grid-func_0x801d02c0"></a>

## Ground grid (`func_0x801d02c0`)

The floor is generated every frame and is not geometry from a file. `func_0x801d02c0` is a GTE
rasteriser that emits a flat tiled grid each frame
(`ghidra/scripts/dump/dump_battle_backdrop_draw.py`; see also
[`functions/battle.md`](../../reference/functions/battle.md#801d02c0)).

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

The routine runs in two passes. Pass 1 transforms each grid point and writes a per-cell visibility
byte into the buffer. Pass 2 transforms the corners of each visible cell and emits its quads into
the ordering table. The emit loop runs 2×2 times per cell, so the sub-tile is
`sub_row * 2 + sub_col`. The routine contains no RNG and mirrors no corner: the tiling is
deterministic. (A random corner mirror does exist, in the effect-VM walker `FUN_801E0080` -
`rand() % 4` gives two mirror bits per child billboard.) These tiles are the 619 `POLY_GT4` in the
live primitive pool of the capture set. The grid is a full plane centred on the actors, so it
fills the ground at every orbit angle. These tiles are the 619 `POLY_GT4` in the live primitive
pool of the capture set. The grid is a full plane centred on the actors, so it fills the ground at
every orbit angle.

<a id="the-grid-follows-the-focus"></a>

### Position under the camera

The grid follows the camera's focus a cell at a time along X and Z, and stays at the focus height
along Y. The frame's render pass `FUN_80026F50` sets the grid's matrix itself before its
`jal 0x801D02C0` (`0x80027064..0x80027110`): the camera rotation (`FUN_80026988`) times the `4x`
base `0x8007BF10` (`FUN_8005B3A8`), the eye trio `0x800840B8` as its translation, then the stored
focus words `0x80089118` / `0x80089120` (the focus negated) masked to their low nine bits
(`(word - 0x8000) & 0x1FF`) rotated into that translation (`MVMVA` with `TR`, `FUN_8003D344`,
stored by `FUN_8005B6A8`). The rotated vector's Y is zero (`sh zero,0x66(s1)` at `0x800270CC`):
the focus height word `0x8008911C` never reaches the grid. Every other battle draw carries the
focus whole, so the grid stands at its cells plus the focus rounded up to a whole cell along X and
Z, and at the focus height along Y (`battle_ground_grid::grid_focus_shift`, an `(x, y, z)` shift):
a camera that lifts its focus moves the bodies on the screen and leaves the floor where it was.

The texture is the same at any focus, but the lattice words stay grid-local, so the plane's
implied `VY` (`0` for a non-negative X word, `-1` for a negative one) splits along the grid's own
centre line, which moves with the cells. Captures that show the shift are in the [case
notes](case-notes.md#floor-position).

Both hosts draw the grid on the retail plane (`build_ground_grid_rgbc_retail_plane`, linked into
the far bucket, so no coplanar ring needs a one-unit push) under the shift
(`World::battle_ground_grid_shift`), and cull the shifted cells (`World::battle_ground_cell_mask`,
over `cell_mask_shifted`). The interpreter run of the render pass (`psx-retail-exec`'s
`ground_grid`) holds the translation on all three axes over random focus words. The page places
its grid draw at the shift (`play_battle_ground_shift_x` / `_y` / `_z`), so a shift re-sends no
vertices.

That translation is in whole units. The `MVMVA` that rotates the masked words floors its sum
(`FUN_8003D344`), and the result is the grid's own `TR`, not the bodies': the port floors the
shift onto the word the grid's matrix then holds (`psx_camera::shift_onto_own_word`, the whole
rows of `gte_whole_row` on both hosts). Carried as a fraction under the bodies' `TR`, the floor
stood a texel off over part of most battle frames. Grade `disassembly`.

The two culls read the same words. The far bracket keeps a cell whose probe point has `IR3 <= 0x6500`,
so a probe within a unit of it keeps or drops its cell on the floor of that `TR`. The screen test turns on a
single column at the display's edge in the same way, so its corners take the GTE's own divide. The
port runs both culls on whole registers (`psx_camera::gte_own_matrix`, checked against the pass and
an interpreted `RTPS` in `psx-retail-exec`'s `ground_grid`). Grade `disassembly`.

The cells the grid's walk prices are the shifted ones too. `FUN_801D02C0`
loads no matrix of its own (no `ctc2` in its body): pass 1's `MVMVA` on each
cell's probe point (`cop2 0x480012`, `0x801D0430`) and pass 2's `RTPT` on the
outer corners (`cop2 0x280030`, `0x801D0504`) both run under the matrix
`FUN_80026F50` set just before the call, the one carrying the focus shift
(between them only `VSync(1)`, `0x800270F8`). So the frame-cost census
(`grid_walk`) counts the cells standing at
`grid_focus_shift(focus)` under the live pose.

The grid's quads are Gouraud packets even though one colour fills each. Their four corners are
cued off one `RGBC`, and the port's built grid holds that one colour on every corner. A shader
that tells a flat-shaded draw by the colour's derivative reads such a quad as flat, and the
PCSX-Redux capture rule does not dither a flat-shaded textured draw: the grid's vertices carry the
Gouraud tag (`GROUND_PACKET_TSB`) so the instrument dithers the floor as that emulator does. It
shows under a summon's dark ambient, where the floor is smooth enough for the dither table to read
off a frame.

The grid is not the world-map continent heightfield. The `prim-trace` "3715 hits in `0x80190000`"
that suggested one were 3 degenerate `clut=0` `POLY_FT4` prims flooding that window. The capture
filed under the `0896` label shows this same renderer and `_DAT_8007b814` buffer; it is
battle-overlay code seen through a mislabeled slot-A window image, and PROT 0896 itself is neither
the battle background nor an overlay that loads here.

<a id="the-grids-own-constants-read-off-the-emitter"></a>

### Emitter constants

The grid's texture coordinates are constants in the emitter. The sub-tile UVs are sixteen literal
words the prologue builds into scratchpad `0x1f800034` (`0x801d0304..0x801d03a0`). The emit loop
reads back one group per quad, advancing `0x10` each time (`0x801d0660` / `0x801d06c8`), and
copies the four UVs into the packet verbatim. Decoded as `POLY_GT4` UV words they are four fixed
32×32 blocks of the `(192..=255)²` window:

| Quad | Words | `u` | `v` |
|---:|---|---|---|
| 0 | `77c0c0c0 000dc0df 0000dfc0 0000dfdf` | `0xC0..=0xDF` | `0xC0..=0xDF` |
| 1 | `77c0c0e0 000dc0ff 0000dfe0 0000dfff` | `0xE0..=0xFF` | `0xC0..=0xDF` |
| 2 | `77c0e0c0 000de0df 0000ffc0 0000ffdf` | `0xC0..=0xDF` | `0xE0..=0xFF` |
| 3 | `77c0e0e0 000de0ff 0000ffe0 0000ffff` | `0xE0..=0xFF` | `0xE0..=0xFF` |

The `clut` half of word 0 and the `tpage` half of word 1 carry the `0x77C0` /
`0x000D` address. The GT4 packets in the live prim pool of the Tetsu battle
states confirm them.

<a id="where-the-tile-comes-from"></a>
### Tile source

The two addresses are constant for the whole game; the pixels behind them are per stage. Each
`scene_tmd_stream` entry carries its own TIM at framebuffer `(832, 0)` with a palette at
`(0, 479)` (`town01` is warm sandy pebbles). 178 of the 182 backdrop entries carry that pair, and
no entry fills that page under a different palette. The four that carry neither draw no floor: an
untextured grid would be a flat slab across the stage. `battle_backdrop::ground_grid_drawable` is
that decision, shared by every viewer; the sweep is
`the_ground_tile_is_addressed_by_the_emitters_own_constants`.

<a id="where-the-grid-sorts"></a>
### Sorting

The floor is painted before anything else on the frame and hides nothing drawn after it, including
geometry that reaches below the floor plane. Every grid quad goes into one ordering-table entry:
the prologue forms `*(0x1F8003F4) + ((0x3FEC >> otshift) << 2)` (`ori t3,zero,0x3fec`, `srav`,
`sll`, `add` at `0x801D02D4..0x801D02E0`) and links each packet there, the far end of the table.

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

Engine geometry that a depth-tested floor would cover therefore shows, as it does on retail. The
captures where this matters are in the [case notes](case-notes.md#geometry-below-the-floor).

<a id="a-tile-behind-the-eye"></a>

**A tile behind the eye.** The emitter runs no `OTZ` test on a tile: past the two culls below it
projects, cues and links (`0x801D05F0..0x801D0700`). A kept cell's tiles can stand wholly behind
the eye. `RTPT` then divides by `SZ = 0` under its cap, and the GPU draws whatever the limited
corners span. Such a tile overlaps the others, so the link order shows: each tile is prepended to
the one entry, and the first tile linked draws on top.

The port exempts the grid from the [per-primitive near reject](../renderer/culling.md#the-per-primitive-near-reject)
and, in PSX mode, seats all four corners by the GTE's limits (`draw_far_pinned` in the WGSL,
`u_far_slice` in the GLSL). The native shader steps the grid's depth by each tile's link ordinal;
the page sends the index list last tile first. In Koru's Blade Breath close-up
(`nilboa_koru_pre_blade_breath`, Capture 3) one tile stands at `(1023, 34)`, `(1023, 567)`,
`(201, 14)`, `(126, 547)`. Both its halves span more than `511` rows, so a console skips it;
PCSX-Redux, which measures only from a negative corner, draws it as a dark panel over the sky, and
the port's capture rule does the same. Grade `disassembly` + `capture`.

<a id="the-two-culls"></a>
### Culls

Two culls decide which cells are drawn:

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

At the framings of the battle captures the culls change almost nothing in the picture. Every kept
cell covers the floor the frame shows; a dropped cell is past the far bracket, under the backdrop
shell, or off the screen. Across the battle captures the image score moves at no state, and the
mean error moves on three, all under `0.07`.

<a id="the-grids-near-colour-and-cue-depth"></a>

### Near colour and depth cue

The floor's colour starts from a stage ambient and fades toward a far colour with depth. Each
lattice vertex is depth-cued by the GTE `DPCS` op from the `RGBC` register. The emitter loads
`RGBC` from scratch `0x1F800398` (`lwc2 a2, 0x84(t9)` at `0x801d05f4`, `t9 = 0x1F800314`) and
never writes it. `FUN_80026CE4` rewrites that word every frame from the ambient word `0x8007B7B0`.

#### Ambient

The ambient is the stage base plus `0x404040`. The backdrop pass `FUN_80050120` stores the ambient
beside the far colour on every stage class (`0x800507E0..0x800507F0`). The base is `ctx+0x890`, a
packed `10:10:10` colour (channel `c` at bits `2 + 10c`) that the pass ramps every frame on the
latch `ctx+0x243`:

| `ctx+0x243` | Ramp per lane | Per 8-bit channel per vsync | Limit | Code |
|---|---|---|---|---|
| set (`0x80050608`) | `- step * 0x20` | `-8` | floor `0x08020080` (base `0x20`) | `0x80050670..0x800506A4` |
| clear | `+ step * 8` | `+2` | ceiling `0x20080200` (base `0x80`) | `0x80050724..0x8005075C` |

`step` is the frame step `0x1F800393`. Settled, the base is `0x808080`, so the floor's **near**
colour is `0xC0` per channel: the texel is lifted by half before the cue blends it toward the far
colour. Every catalogued battle capture outside a cast holds `0x8007B7B0 = 0xC0C0C0`.

Every fight's floor fades in over 48 vsyncs from the stage load, because the stage loader
`FUN_800513F0` seeds the floor value (`0x80051C84`). The frame driver calls that loader on its
first pass at entry counter `gp+0x330 >= 0x84` (`0x80046F04`, `jal 0x800513F0` at `0x80046F74`),
four units into the [entry sweep](camera-framing.md#the-battle-entry-sweep), and runs
`FUN_80050120` later in the same pass, so the load pass already ramps once: `s5_tetsu_battle`, at
counter `0xAF`, holds base `0x76` - 43 units of ramp - and near colour `0xB6`. The port holds the
floor until its sweep counter reaches `0x84` (`World::tick_battle_ambient`). A cast pulls the near
colour from `0xC0` toward `0x60`. The far colour `0x8007BB48` derives from the same word
(`0x800507FC..0x80050834`).

The backdrop shell takes no ambient, so an outdoor battle opens with a curved edge across the
ground: the lattice inside it is darker than the shell's own grass beyond it until the ramp ends. A
PCSX-Redux film of an encounter from `karisto_sol_pre_encounter` shows the same edge as the port.

#### What starts the dimming

`ctx+0x243` is raised by casts and by some clips:

- The summon close-up (`FUN_801DC0A0` case `0x12`, `sb v0,0x243(v1)` at `0x801DCCFC`) sets
  `ctx+0x243 = 1` on every `0x33` / `0x34` pass.
- Two action-SM arms raise it once on the way into their band: the cast begin's capture route
  (`0x801E44FC`, behind the `ctx[7] = 0x6E` store), so the stage dims through a capture-class
  cast, and the Spirit / Item pre-arm `0x3C` (`0x801E3B6C`). `nivora_duel_mid_blazing_slash`,
  parked in `0x6E`, reads the latch up and the base ten steps down.
- The anim commit `FUN_8004E13C` stores a committed clip's non-zero header byte there too
  (`0x8004E2C0`).

The summon band's `0x37` exit (`0x801E4E8C..0x801E4EA4`) and the capture band's `0x71` exit
(`0x801E5214..0x801E5248`) clear it together with `ctx+0x278` and re-seed the base at `0x08421084`
(`0x21` a channel), so the floor climbs back from dark after the creature leaves.

#### Frozen ambient

While a cast module holds the stage dark, the pass stops storing the ambient and the grid is not
drawn. Once the base sits on the floor value, the pass skips both colour stores when `ctx+0x278`
bit 0 is set or `ctx+0x243 == 2` (`0x80050790..0x800507D4`). It also clears bit 3 of `0x1F800394`,
the gate on `FUN_8001D058`'s call to `FUN_80026CE4`, whose `FUN_80026F50` is the grid's only draw:
a storing pass sets the bit again (`0x800507F4..0x80050808`), so the grid is on the screen exactly
while the pass stores. A cast module that holds `ctx+0x278` bit 0 (PROT 0927's `3`) therefore
plays on a black floor.

The summon band sets `ctx+0x278 = 1` at `0x32 -> 0x33` (`0x801E49F8`) and clears it at the `0x34`
exit (`0x801E4B14`), so through the close-up the grid holds its last pre-floor ambient. The
catalogued summon states agree: the `0x34` captures hold `0x686868..0x787878` with the live base
already at `0x20`, a `0x33` capture still mid-ramp holds its live base plus `0x404040`, and every
`0x35` capture (stores resumed) holds `0x606060`. The frozen value varies with the frame step.

#### Backdrop weight

The stage meshes do not take the ambient. The backdrop pair (`ctx+0x106C` / `+0x1070`) has a
parallel ramp in the same pass (`0x800505B0..0x80050714`). Their `+0x78` depth-cue weight rises by
`step << 6` while `ctx+0x243` is set and falls back to `0` while it is clear. The ceiling is
`0x800` (indoor), `0xC00` (outdoor), or `0x1000` when `ctx+0x278 > 1` or `ctx+0x243 > 1`.
`FUN_8001ADA4` case 3 hands that weight and the record's `+0x74` colour word (`0` from battle
init) to `FUN_80043390`. A weight of `0x1000` switches `+0x56` to `0`, which drops the pair from
that dispatcher entirely (`0x80050848..0x80050880`). The battle bodies are not lit from the
ambient either; `ctx+0x243` reaches them only through the tint pass's plain arm ([the distance
fade](../battle-actor-rendering.md#the-distance-fade)).

#### Cue depth

**Cue depth.** `IR0` is `SZ >> 2` on the vertex's own screen depth, with no battle world scale
folded in. The `map01` Gobu Gobu capture's grid packets (`mednafen-state display-list`, the
`77C0/000D` family) climb from `0xCC` per channel at the bottom edge through `0xE9` at mid-ground
to the `0xFF` clamp at the horizon. The bottom edge sits roughly `0xC00` deep under the far
framing, and `0xC0 + (0xFE - 0xC0) * SZ / 0x4000` lands there only with `SZ` unscaled.

#### Port

`battle_ground_grid::ambient_base_step` is the ramp, `BattleActionCtx::ambient_base` the word, and
`World::tick_battle_ambient` runs it once a vsync, after the action SM (the frame driver calls
`FUN_801E295C` at `0x80047048` and `FUN_80050120` at `0x8004712C`), with the store-skip test over
the band's and the slot-B module's copies of `ctx+0x278`. `battle_ground_grid::backdrop_cue_step`
is the pair's `+0x78` ramp, stepped in the same tick; the same pass carries the grid's draw gate
out as `World::battle_ground_grid_drawn`, which both hosts gate their grid draw on;
`BattleState::stage_outdoor` (set by the host that resolved the stage) picks its ceiling. Run
ahead of the SM, the ramp trailed the close-up accumulator the same pass advances by a frame:
`theeder_summon_mid_cast` holds base `0x38` at accumulator `72`, the ramp's drop equal to the
accumulator.

Both hosts build the grid with `battle_backdrop::build_ground_grid_rgbc` over
`World::battle_ambient_base` (`build_battle_ground_grid` in `play-window`) and cue it over the
unscaled `grid_cue_far_z`. The ramp ends past the `SZ` FIFO's saturation, because nothing clamps
retail's `SZ >> 2` weight. The far cull is no substitute for that end: it tests a cell's probe
point, and the far corners of a kept cell stand up to a cell beyond it. A ramp that stops at the
cull leaves the horizon row's corners at `0x2A` where the packets hold `0x28`. The native window re-uploads the grid mesh when the ambient moves and
re-derives the far colour every frame; the play page re-reads the packet colours and the cue on
the `play_battle_ground_ambient_key` change key.

Both hosts read the pair's weight through `World::battle_backdrop_cue`: a flat per-draw cue toward
black on the stage draw, and no stage draw at all at full weight. A summon module drives that by
storing `2` or `3` into `ctx+0x278` (PROT 0903's arms 4 and 6), so Gimard's attack plays inside
its fire tunnel with nothing of the stage behind it (`gimard_burning_attack` reads both records at
`+0x78 = 0x1000`).

#### Cue at rest

The backdrop's cue is never quite zero: every channel of every texel loses one unit. The backdrop
arm hands `FUN_80043390` the colour word with `0x40` or `0x48` in its top byte, and the dispatcher
raises the low bit of the weight whenever that byte is non-zero (`ori a2,a2,0x1` at `0x800433CC`)
before storing it as the leaves' `IR0` (`0x800433F0`, the flat-textured leaf's `lwc2` / `DPCS` at
`0x80044F5C..0x80044F74`). The `DPCS` floors its sum, so `IR0 = 1` toward the black far colour
takes one unit off every channel: the `map02` sky's `POLY_FT4` packets carry `0x7F7F7F` over TMD
words of `0x808080` (PROT 0247 object 0, group flags `0x23`), its mountains `0x777F7F` over
`0x788080`. Under the GPU's modulate `(t5 * 0x7F) >> 7` that is a whole 5-bit step under the
texel: a retail sky pixel reads the texel less `7.4` per channel (median over the packets of one
table, against the state's VRAM).

The port cues the backdrop at `weight | 1` (`battle_ground_grid::backdrop_draw_ir0`) and, in PSX
mode, runs the cue at the GTE's precision on the textured and the untextured paths alike
(`psx_cue_colour_gte` / `psx_fill_cue_gte`, each with the play page's twin), where a continuous
blend reads the words as `0x80` and draws every overworld battle's sky about `7` per channel too
bright (`battle_map02_poisonous_worm_strike` `image` `.949`, against `.867` on the continuous
blend).

### Viewers

The asset-viewer PROT browser and the browser entry viewer both draw the grid
under a backdrop. The grid is appended **after** the shell's second copy: it is
world-fixed, and handing it to the copy transform would draw it twice, once
flipped in `Z`. The browser viewer's VRAM upload is targeted at the blocks the
TMD's own primitives sample, so the grid's page is added to that request by
name (`ground_page_rect` / `ground_clut_rect`); without it the floor draws
untextured.

<a id="which-stage-stream-a-scene-fights-in"></a>
