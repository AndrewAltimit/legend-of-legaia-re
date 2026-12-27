# Port renderer: integer placement of bodies

<a id="port-renderer-a-posed-body-stands-where-the-gte-puts-it"></a>

Part of [the port's wgpu renderer](../renderer-port.md): battle bodies and other battle placements on the GTE's integer path.

In PSX mode both hosts place every vertex of a posed field body (the placed NPCs and the
player) at the position retail's integer pipeline computes, not at the one the `f32`
skin and model matrix give. Retail computes it in these steps:

1. The actor draw walk `FUN_8001ADA4` runs `MVMVA` (`sf = 1`) of the actor's world
   position through the camera matrix into its eye-space translation `+0x2C..+0x34`.
2. The posed arm `FUN_8001B964` multiplies the camera matrix into the actor's
   `RotMatrix`.
3. `FUN_8001BE80` runs `MVMVA` of each bone's translation through that product with the
   actor's translation as `TR`.
4. The matrix turns by the bone's angles in place, Z then Y then X, ahead of the TMD
   renderer's `RTPS`.

Every one of those steps truncates toward minus infinity, so each translation is up to a
whole eye unit below the exact value, and at a close-up's depth the sum is about half a
stage pixel on every edge of a character.

The port is `legaia_render_kernels::gte::field_actor_bones` (the per-object `RT` / `TR`)
and `ActorGtePlace`, which hands each eye-space point back through the inverse of the
frame's camera view so the body draws through the camera alone. The window applies the
placement through a hook in its posed-mesh builders (`tmd_to_vram_mesh_posed_with` /
`tmd_to_color_mesh_posed_with`). The play page asks `play_npc_exact_positions` /
`player_exact_positions` over its object-local mesh and draws the answer under the frame
flip alone (`field-actors.js`, `play-view-frame.js`). `web-play`'s
`both_hosts_place_a_body_on_the_same_corners` checks that the two agree on every corner,
and the host pair's `town_walk` and `dialog` under `--mode retail` read `0.00%` apart
(`0.04%` with the page alone on the `f32` skin).

The placement moves with the camera, so the window re-places its NPC meshes every redraw
instead of memoising them per pose. Each slot keeps the halves its TMD emits
(`legaia_tmd::mesh::PosedPlacement`) and writes the new corners over its own vertex
buffers (`Renderer::rewrite_vram_mesh_positions`), so a redraw walks no packet and
allocates nothing. As probes, `LEGAIA_DIAG_FLOAT_ACTORS=1` keeps the window on the `f32`
skin and `window.__psxFloatActors = true` the page.

Retail's draw walk also treats a posed prop as an actor (a placed object whose bind
names a clip: `town01`'s windmill, a house door). In PSX mode both hosts therefore pose
every one, resting or not, on the GTE's corners: the placement's model without its
coplanar lift, turned and moved by its actor, through
`ActorGtePlace::bones_of_model_into`. The window builds the posed mesh through
`tmd_to_vram_mesh_posed_placed`. The page asks `field_prop_exact_positions`
(`engine-scene`'s `hybrid_env_positions_posed_placed`, the same two builders under one
hook), keyed by `field_prop_exact_stamp`, and draws the answer under the frame flip
alone with no depth lift (`psxPlaced` on the draw). On the host pair under
`--mode retail`, `town_walk` is `0.20%` of pixels apart and `menu` `0.13%`.

Measured on `town0e_epilogue_mei_closeup` against the packets on the state's own
ordering tables (`LEGAIA_DIAG_DRAW_TRIS` beside `mednafen-state display-list --json`):
with the `f32` skin Mei's corners were about half a stage pixel right of retail's, while
the floor's in the same frame matched across to `0.1`. Placed through the GTE, every
corner's `x` equals retail's integer, as does every `y` but one. The image score reads
`.998`, against `.968` with the `f32` skin. Across the corpus, against the same binary
under `LEGAIA_DIAG_FLOAT_ACTORS=1`, the close-ups gain most (`vozz_ozma_hatching_crawl`
`1` against `.978`, `urudre2_king_nebular_dialog` `.996` against `.980`) and the largest
loss is `.006` (`conc3_ceremony_mist_monsters`, whose soldier is between the two
ordering tables' turn phases either way).

The overworld's player is placed the same way through the walk camera
(`FieldCameraFrame::field_view` re-expresses its frame as a field view under the same
`6x` base matrix), and so are the dance floor's bodies. The dancers are field actors the
walk draws through `FUN_8001B964`, and `DanceCastScene::pose` places each body whose
clip resolves through the venue camera when a host hands it an `ActorGtePlace`
(`DanceCastSurface::frame_placed`, called by the window and by the page's
`play_mg_dance_scene_frame_placed`). `LEGAIA_DIAG_FLOAT_DANCE=1` /
`window.__psxFloatDance = true` are the dance's probes. The five retail dance stills
rise (`minigame_dance_retail_dancing` `.989`); the overworld stills are unchanged.

Battle bodies take the same placement. The battle draw pass `FUN_80048A08` runs the same
chain under the battle's `4x` base matrix: the camera matrix into the body's `RotMatrix`
(`FUN_8005B3A8`), the render scale (`FUN_8005B4E8`), and per channel an `MVMVA` of the
stream's translation with the body's eye-space translation as `TR`, then the Z, Y, X
turns. `ActorGtePlace::battle` places through the drawn camera
(`World::battle_draw_pose`) and hands the points back in the battle's world-scaled
render frame, so a placed body is drawn through the battle camera without the world
scale that the other actor draws apply. Both halves of a body take it (the window's
posed override and `battle_body_color_mesh_placed`; the page's
`play_battle_actor_exact_positions` over either rig). A shattering body, which reads its
mesh space, stays on the `f32` skin, and the after-image ghosts are placed at their own
ring position.

A floor-clipped body is placed too, its mesh-space clip taken into the placed frame
through the body's model and the world scale
(`battle_draws::battle_actor_placed_floor_clip` over `battle_body_model`, the model both
hosts compose). On the `f32` skin Meta's clipped creature lowered the `0x9E` film's arm
7 from `.996` to `.991`. The window stages that clip on a placed body; the page asks
`play_battle_actor_placed_floor_clips` on a frame that clips a body and stages it on a
body it placed. `LEGAIA_DIAG_FLOAT_BATTLE=1` / `window.__psxFloatBattle = true` are the
probes. Across the corpus the battle stills change most where a body fills the frame
(`battle_nilboa_rock_lizard_earthquake_mid_cast` `.979` to `1`,
`rikuroa_caruban_pre_fire_breath` `1.000`); the largest fall is `.006`
(`battle_deene_ironman_jagged_earth_mid_cast`).

<a id="what-else-a-battle-places"></a>

## Other battle placements

In PSX mode the battle's effect nodes and parts, its effect-pool billboards, the ground
shadows and the backdrop's turned slot 1 are placed on the GTE's corners too
(`ActorGtePlace::node`, `billboard`, `battle_ground_shadow_gte`, `backdrop_spun_model`;
both hosts). A node's point goes through two floored `MVMVA`s, the camera's and its own.
A billboard adds whole half-extents to a floored centre (`FUN_800195A8`,
`0x800195C8..0x8001961C`). The backdrop's turn is three `MVMVA`s over the composed
matrix (`FUN_8004629C`), so its floors are not those of a camera times a turn. Grade
`disassembly` + `capture` (the packets).

A draw-kind-4 node in the keyframe-mesh mode (`+0x5A == 6`) poses each of its objects on
the node's scaled matrix (`FUN_8001B964`, `FUN_8001BE80`; `ActorGtePlace::posed_node`),
so its corners are the object's own under that product. When they were posed in floats
first, a sheet's edge was a row off, as on the mist over `map01_tree_revival_cutscene`,
eight sheets a node.

The battle has no whole-register camera (`frame_gte_camera` is the field's), so a placed
corner handed back in world space reaches the divide through the vertex stage's float
read (`gte_eye_point`): the camera's `f32` rows floored to q3.12.

The native window avoids that. In a PSX-mode battle it draws every GTE-placed kind
(parts, draw-kind-4 nodes, ground shadows, pool billboards) as eye points: each corner
is the whole `MAC1..3` that `ActorGtePlace::place_node_eye` / `billboard_eye` computes,
under the camera's projection alone (`effect_draws::eye_placed`,
`FxPlacement::apply_eye`, `ActorGtePlace::eye_projection`). The stage reads that
projection's rows back as the identity, so it only divides. The projection is read
through the placement's own view inverse, not off the q3.12 rows' lengths. A camera
turned off the placement's view (the debug orbit) has no such projection and keeps the
float read.

`LEGAIA_DIAG_FX_EYE` narrows the eye path for a measurement: `0` puts every kind back on
the float read, and a list (`parts`, `partsrel`, `kind4`, `k4sprite`, `k4spritesplit`,
`k4ribbon`, `k4ring`, `shadows`, `billboard`) keeps only the kinds it names. The browser
has no eye path: the page places every kind through `FxPlacement::apply`, the float
read.

The placement's camera words are retail's (the matrix and translation the scratchpad
saves at `0x1F8003C8` in `battle_retona_viguro_lv2_thunder_break_mid_cast`), and the
projector's arithmetic reproduces every corner of a recorded ribbon run
(`FUN_801E1D98`'s `FUN_800195A8` calls). A plain ring goes through the same chain: in a
RAM image inside Theeder's arm 9 (`s82_arm9_ram`, under `captures/film-retail/`), `443`
of the `448` corners of its `112` ray packets are on the pixel `ActorGtePlace::node`'s
chain divides to. Grade `disassembly` + `capture`.

A camera-relative node (`+0x52 & 0x780`) takes the chain through `FUN_8001CF50`'s matrix
(`0x8001B374..0x8001B3A4`): the camera without the flagged axes, scaled by `0x6000`
where the battle's base matrix is `4x`, and the same twice-floored translation. A RAM
image inside arm 7 of Zenoir's cast (`s86_arm7_ram`, under `captures/film-retail/`,
retail vsync `1101`) has two flashes and sixteen rays at `+0x52 = 0x380`. The newest
finished table is the pass before the one in flight, so the nodes are taken back one
tick by their own channel rates and drawn under that pass's camera. All `404` corners of
their `101` packets are then on the chain's pixels, with nothing fitted, and none is
under the full camera's matrix
(`crates/parity/tests/camera_relative_rays_retail_capture.rs`). Grade `disassembly` +
`capture`.

The float read and the eye points agree. With the view translation folded as `MVMVA`
folds it (`psx_camera::gte_view_translation`), the float read gives the same positions
as the eye points. Filmed strict on retail's steps and words, `s82`, `s87`, `s8F` and
`s91` read the same under `LEGAIA_DIAG_FX_EYE=0` as by default (`.99709`, `.99858`,
`.99627`, `.99662`; `s87` moves in the sixth place), with the same number of identical
frames. Grade `capture`.

The float read differed most on the sprite arm's unsplit quads (Death Game's face
cards). `FUN_8002A5A4` writes the quad's corners as whole halfwords, each half-extent
halved toward zero (`0x8002A674..0x8002A6C8`). Case 4 then falls into the model draw,
which loads the camera times the node's scaled rotation with the translation the
dispatcher's `MVMVA` stored (`0x8001B240..0x8001B408`) before the quad leaf's `RTPT`:
exactly the chain `ActorGtePlace::node` and `place_node_eye` compute. On the float read
(the page, or the window under `LEGAIA_DIAG_FX_EYE`) such a quad is placed on retail's
pixels (`FxPlacement`'s `on_pixels`, `ActorGtePlace::place_node_on_pixels`). Each corner
is divided as the GTE divides (`H / SZ` through `gte_divide`) and handed back at the
middle of that pixel on its own depth, so a float camera floors onto retail's `SX` /
`SY` whichever way its rows round (`taiku_puera_death_game` strict `.9942`).

A quad the colour word sends to bank 3's split leaf (`FUN_80045BB4`, sixteen `GT3`s)
keeps the float read. The leaf splits in model space, each midpoint and the centre
floored (`sra` at `0x80045D3C..0x80045D44` and `0x80045F24..0x80045F2C`, as
`subdivide_quad` does), and runs `RTPT` on them under the same matrix. Placed on their
pixels, Bubble Crush's split bubbles read as they do on the float read (`s84` `.9847`
either way). Grade `disassembly` + `capture`.

`LEGAIA_DIAG_FX_PIXELS` puts further kinds on their pixels the same way, and it is a
probe of the float read only. In a battle on the native window it moves a kind only once
`LEGAIA_DIAG_FX_EYE` has taken that kind off the eye points: by default,
`LEGAIA_DIAG_FX_PIXELS=ring` films the four films above identical to the default. It
still acts on the field's parts (`fieldparts`), which have no eye path, and the page
does not read environment variables.

On the float read a pixel's middle is the wrong target near the eye. The stage floors
the eye point it reads back, and under `H = 256` a pixel at depth `330` spans `1.3` eye
units, so a point at the pixel's middle can floor under the pixel's edge. Under
`LEGAIA_DIAG_FX_EYE=0` the rings on their pixels' middles (`ring`) take `s82` from
`.99709` to `.99552` and `s91` a little under its default.
`ActorGtePlace::place_node_on_units` (the probe's `mid` token) aims at the middle of the
run of whole units the divide puts on the corner's pixel, which floors back onto that
pixel at any depth. With every kind placed that way (`all,mid`) the four films read
their default to the fifth place, identical frames unchanged. Grade `capture`.

The field and the overworld place their effect parts and draw-kind-4 nodes the same way,
through the frame's field camera (`ActorGtePlace::new`, both hosts'
`exact_actor_place`): the render dispatcher `FUN_8001ADA4` is one routine for every
mode. A node's `f32` matrix includes its render scale and turn, which no whole register
reads, so its draw kept the host's projection, and a corner on a whole pixel could come
out on either side of it. The Genesis Tree's burst fans and walls (`vozz_tree_burst`,
`vozz_tree_grown`) all meet at a hub that retail draws on column `159` and the `f32`
matrix put on `160`. Every additive fan's gradient then read a step off across part of
its span, a sparse speckle over the whole frame (`vozz_tree_burst`).

A body's tint reads its view depth off the same floored chain
(`projection::battle_view_depth`). The depth over sixteen sets the cue weight and,
at `0x180`, whether the body takes the flat prim bank, so one unit redraws a whole
body. The weight reaches the GTE with its low bit raised for any colour word with a
mode byte (`0x800433C0..0x800433CC`, `battle_body_blend::draw_word_ir0`): a ghost at
weight `0x1000` is cued by `0x1001`, and a `0x20` ghost's packets carry `0x1F`.

None of this applies to the clean picture.
