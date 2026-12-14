# Port renderer: a posed body stands where the GTE puts it

Part of [the port's wgpu renderer](../renderer-port.md): battle bodies and other battle placements on the GTE's integer path.

In PSX mode both hosts place every vertex of a posed field body (the placed
NPCs and the player) where
retail's integer pipeline puts it, not where the `f32` skin and model matrix
do. The actor draw walk `FUN_8001ADA4` runs `MVMVA` (`sf = 1`) of the actor's
world position through the camera matrix into its eye-space translation
`+0x2C..+0x34`; the posed arm `FUN_8001B964` multiplies the camera matrix
into the actor's `RotMatrix`, `FUN_8001BE80` runs `MVMVA` of each bone's
translation through that product with the actor's translation as `TR`, and
the matrix turns by the bone's angles in place, Z then Y then X, ahead of
the TMD renderer's `RTPS`. Every one of those steps truncates toward minus
infinity, so each translation sits up to a whole eye unit below the exact
value, and at a close-up's depth the sum is about half a stage pixel on every
edge of a character. Port: `legaia_render_kernels::gte::field_actor_bones`
(the per-object `RT` / `TR`) and `ActorGtePlace`, which hands each eye-space
point back through the inverse of the frame's camera view so the body draws
through the camera alone. The window places through its posed builders' hook
(`tmd_to_vram_mesh_posed_with` / `tmd_to_color_mesh_posed_with`); the play
page asks `play_npc_exact_positions` / `player_exact_positions` over its
object-local mesh and draws the answer under the frame flip alone
(`field-actors.js`, `play-view-frame.js`). `web-play`'s
`both_hosts_place_a_body_on_the_same_corners` holds the two on the same
corners, and the host pair's `town_walk` and `dialog` under `--mode retail`
read `0.00%` apart (`0.04%` with the page alone on the `f32` skin). The
placement moves with the camera, so the window re-places its NPC meshes every
redraw instead of memoising them per pose: each slot keeps the halves its TMD
emits (`legaia_tmd::mesh::PosedPlacement`) and writes the new corners over its
own vertex buffers (`Renderer::rewrite_vram_mesh_positions`), so a redraw walks
no packet and allocates nothing.
`LEGAIA_DIAG_FLOAT_ACTORS=1` keeps the window on the `f32` skin as a probe,
`window.__psxFloatActors = true` the page.

A posed prop (a placed object whose bind names a clip: `town01`'s windmill, a
house door) is an actor to retail's draw walk too, so in PSX mode both hosts
pose every one, resting or not, on the GTE's corners: the placement's model
without its coplanar lift, turned and moved by its actor, through
`ActorGtePlace::bones_of_model_into`. The window builds the posed mesh through
`tmd_to_vram_mesh_posed_placed`; the page asks `field_prop_exact_positions`
(`engine-scene`'s `hybrid_env_positions_posed_placed`, the same two builders
under one hook), keyed by `field_prop_exact_stamp`, and draws the answer under
the frame flip alone with no depth lift (`psxPlaced` on the draw). On the host
pair under `--mode retail`, `town_walk` sits `0.20%` of pixels apart and `menu`
`0.13%`.

Measured on `town0e_epilogue_mei_closeup` against the packets on the state's
own ordering tables (`LEGAIA_DIAG_DRAW_TRIS` beside `mednafen-state
display-list --json`): with the `f32` skin Mei's corners sat about half a
stage pixel right of retail's, while the floor's in the same frame matched
across to `0.1`; placed through the GTE, every corner's `x` lands on retail's
integer and all but one `y`. The image score reads `.998`, against
`.968` with the `f32` skin. Across the corpus, against the same binary under
`LEGAIA_DIAG_FLOAT_ACTORS=1`, the close-ups gain most (`vozz_ozma_hatching_crawl`
`1` against `.978`, `urudre2_king_nebular_dialog` `.996` against `.980`) and the
largest loss is `.006` (`conc3_ceremony_mist_monsters`, whose soldier stands
between the two ordering tables' turn phases either way). The overworld's player takes the same
placement through the walk camera (`FieldCameraFrame::field_view` re-expresses
its frame as a field view under the same `6x` base matrix), and so do the
dance floor's bodies: the dancers are field actors the walk draws through
`FUN_8001B964`, and `DanceCastScene::pose` places each body whose clip
resolves through the venue camera when a host hands it an `ActorGtePlace`
(`DanceCastSurface::frame_placed`, called by the window and by the page's
`play_mg_dance_scene_frame_placed`). `LEGAIA_DIAG_FLOAT_DANCE=1` /
`window.__psxFloatDance = true` are the dance's probes. The five retail
dance stills rise (`minigame_dance_retail_dancing` `.967` to `.983`); the
overworld stills hold.

Battle bodies take the same placement. The battle draw pass `FUN_80048A08`
runs the same chain under the battle's `4x` base matrix: the camera matrix
into the body's `RotMatrix` (`FUN_8005B3A8`), the render scale
(`FUN_8005B4E8`), and per channel an `MVMVA` of the stream's translation
with the body's eye-space translation as `TR`, then the Z, Y, X turns.
`ActorGtePlace::battle` places through the drawn camera
(`World::battle_draw_pose`) and hands the points back in the battle's
world-scaled render frame, so a placed body draws through the battle camera
without the world scale the other actor draws compose on. Both halves of a
body take it (the window's posed override and `battle_body_color_mesh_placed`;
the page's `play_battle_actor_exact_positions` over either rig); a shattering
body, which reads its mesh space, stays on the `f32` skin; the after-image
ghosts are placed at their own ring position. A floor-clipped body is placed too, its mesh-space clip
taken into the placed frame through the body's model and the world scale
(`battle_draws::battle_actor_placed_floor_clip` over `battle_body_model`, the
model both hosts compose): on the `f32` skin Meta's clipped creature cost the
`0x9E` film's arm 7 `.996` to `.991`. The window stages that clip on a placed
body; the page asks `play_battle_actor_placed_floor_clips` on a frame that
clips a body and stages it on a body it placed. `LEGAIA_DIAG_FLOAT_BATTLE=1` /
`window.__psxFloatBattle = true` are the probes. Across the corpus the
battle stills move the most where a body fills the frame
(`battle_nilboa_rock_lizard_earthquake_mid_cast` `.979` to `1`,
`rikuroa_caruban_pre_fire_breath` `.954` to `.967`); the largest fall is
`.006` (`battle_deene_ironman_jagged_earth_mid_cast`).

## What else a battle places

In PSX mode the battle's effect nodes and parts, its effect-pool billboards, the
ground shadows and the backdrop's turned slot 1 stand on the GTE's corners too
(`ActorGtePlace::node`, `billboard`, `battle_ground_shadow_gte`,
`backdrop_spun_model`; both hosts). A node's point goes through two floored
`MVMVA`s, the camera's and its own. A billboard adds whole half-extents to a
floored centre (`FUN_800195A8`, `0x800195C8..0x8001961C`). The backdrop's turn is
three `MVMVA`s over the composed matrix (`FUN_8004629C`), so its floors are not
those of a camera times a turn. Grade `disassembly` + `capture` (the packets).

The battle has no whole-register camera (`frame_gte_camera` is the field's), so a
placed corner handed back in world space reaches the divide through the vertex
stage's float read (`gte_eye_point`): the camera's `f32` rows floored to q3.12,
which read the placement's eye point one to three units off it (mostly low in `Y`
and `Z` under a cast camera). The probe `LEGAIA_DIAG_FX_EYE=1` (native window)
hands the stage the eye points themselves: each corner the whole `MAC1..3`
`ActorGtePlace::place_node_eye` / `billboard_eye` computes, drawn under the
camera's projection alone (`ActorGtePlace::eye_projection`,
`FxPlacement::apply_eye`), whose rows the stage reads back as the identity. The
placement's camera words are retail's (the matrix and translation the scratchpad
saves at `0x1F8003C8` in `battle_retona_viguro_lv2_thunder_break_mid_cast`), and
the projector law reproduces every corner of a recorded ribbon run
(`FUN_801E1D98`'s `FUN_800195A8` calls). Even so the probe is off by default:

- Death Game's face cards (PROT 0957's stager parts) take it: their outer edges
  stand on retail's columns and their texel rows on retail's lines
  (`taiku_puera_death_game` strict `.9643` to `.9943`, its card frames `.84` to
  `.999`).
- Nearly everything else loses: every Seru film (29 of 29, net `-.29`), 190 of
  581 battle stills (net `-.76`; the camera-relative nodes of
  `battle_kor_shade_fatal_decision_mid_cast` `.984` to `.734`, the summon rays of
  `freed_summon_mid_cast` `.9999` to `.989`). Parts alone still lose the summon
  rays.

So for most battle effects the float read scores nearer retail's frames than
that probe does. The chain is not what loses: read against retail's packets it
is the one a plain ring takes too. A RAM image inside Theeder's arm 9
(`captures/film-retail/_w81-s5d/s82_arm9_ram`) holds `443` of `448` corners of
its `112` ray packets on the pixel `ActorGtePlace::node`'s chain divides to.
What loses is the read-back: the vertex stage floors the eye point it reads
through the camera's float rows, and the probe's projection parts on near, wide
pieces. Grade `capture` (the films, stills and packets above).

The probe splits by kind (`LEGAIA_DIAG_FX_EYE=parts,partsrel,kind4,k4sprite,k4spritesplit,k4ribbon,k4ring,shadows,billboard`),
and Death Game's whole gain is in one: its cards are the sprite arm's unsplit
quads. `FUN_8002A5A4` writes the quad's corners as whole halfwords, each
half-extent halved toward zero (`0x8002A674..0x8002A6C8`), and case 4 falls into
the model draw, which loads the camera times the node's scaled rotation with the
translation the dispatcher's `MVMVA` stored (`0x8001B240..0x8001B408`) before the
quad leaf's `RTPT`: exactly the chain `ActorGtePlace::node` and
`place_node_eye` compute. Such a quad is placed on retail's pixels by default
(`FxPlacement`'s `on_pixels`, `ActorGtePlace::place_node_on_pixels`, both hosts):
each corner is divided as the GTE divides (`H / SZ` through `gte_divide`) and
handed back at the middle of that pixel on its own depth, so a float camera floors
onto retail's `SX` / `SY` whichever way its rows round
(`taiku_puera_death_game` strict `.9942`). A quad the colour word sends to bank
3's split leaf (`FUN_80045BB4`, sixteen `GT3`s) keeps the float read. The leaf
splits in model space, each midpoint and the centre floored (`sra` at
`0x80045D3C..0x80045D44` and `0x80045F24..0x80045F2C`, as `subdivide_quad`
does), and runs `RTPT` on them under the same matrix. Placed on their pixels,
Bubble Crush's split bubbles read as they do on the float read (`s84` `.9847`
either way), while the eye-space probe drops them to `.9763`: that fall is the
probe's projection of those near, wide pieces, not their corners' law. Grade
`disassembly` + `capture`.

A pixel's middle is the wrong aim near the eye. The stage floors the eye point
it reads back, and under `H = 256` a pixel at depth `330` spans `1.3` eye units,
so a point at the pixel's middle can floor under the pixel's edge: with the
rings on their pixels' middles (`LEGAIA_DIAG_FX_PIXELS=ring`) Theeder's arm-9
fans fall `.9995` to `.9226` on their worst pair while `s91`'s far ground discs
gain. `ActorGtePlace::place_node_on_units` (the probe's `mid` token) aims at the
middle of the run of whole units the divide puts on the corner's pixel, which
floors back onto that pixel at any depth: the fans read as on the float read,
the discs keep their gain, and with every kind placed so
(`LEGAIA_DIAG_FX_PIXELS=all,mid`) no film of the Seru set falls (`+.0042` over
its films and the three Death Game films). Four frames that match retail exactly
on the default stop matching, each by one pixel (a plain ring in `s87`, a
camera-relative ring in `s8F`): where a run is one unit wide the read-back has
half a unit of room, so it stays a probe. Grade `capture`.

The field and the overworld place their effect parts and draw-kind-4 nodes the
same way, through the frame's field camera (`ActorGtePlace::new`, both hosts'
`exact_actor_place`): the render dispatcher `FUN_8001ADA4` is one routine for
every mode. A node's `f32` matrix carries its render scale and turn, which no
whole register reads, so its draw kept the host's projection, and a corner on a
whole pixel could land on either side of it. The Genesis Tree's burst fans and
walls (`vozz_tree_burst`, `vozz_tree_grown`) all meet at a hub retail draws on
column `159` and the `f32` matrix put on `160`; every additive fan's gradient
then read a step off across part of its span, a sparse speckle over the whole
frame (`vozz_tree_burst` exact `.864` to `.995`).

A body's tint reads its view depth off the same floored chain
(`projection::battle_view_depth`). The depth over sixteen sets the cue weight and,
at `0x180`, whether the body takes the flat prim bank, so one unit redraws a whole
body. The weight reaches the GTE with its low bit raised for any colour word with a
mode byte (`0x800433C0..0x800433CC`, `battle_body_blend::draw_word_ir0`): a ghost at
weight `0x1000` is cued by `0x1001`, and a `0x20` ghost's packets carry `0x1F`.

The clean picture takes none of this.
