# Host drift: what the host pair run has found

Part of [host drift](../host-drift.md): the differences the host pair run has found and the cross-mesh blend merge.

<a id="what-it-has-found"></a>

## Findings

The [host pair run](host-pair.md#the-host-pair-run) found the differences below. In each, every
tier passed and the frame-body trace agreed, because the worlds were equal and only the pictures
differed.

### Clocks and frame order

| Difference | Rule that both hosts follow |
|---|---|
| The page animates from its own clock | The dance hall's wall panels and stage screens draw the running dance's `step_marker_mesh`, a clock of the hall's game frames, not a page frame's |
| A step is skipped outside one mode | The hall's ambient tree is removed from the world outside `danceFrame` too |
| Screen layers come from an earlier frame | A pause-menu tick runs no world tick, so its screen layers must be the menu's; otherwise the frame on which the menu closes loses its wipe |
| The intro readback is declared one frame late | The intro readback is declared before the draw, so a fight armed on the runtime's first frame captures the field, not stale VRAM |
| Two fades are added together | A map install drops an earlier install's fade pair |

### Menus, overlays and sound

| Difference | Rule that both hosts follow |
|---|---|
| A menu's close is read one tick late | A menu that opened directly on a sub-screen (a save point's Save) closes on the tick that the sub-screen does, with no frame of the root list between |
| The music starts before queued events are routed | A late audio output's start leaves queued op-`0x35` events to the routing (`start_field_bgm_on_attach`), and both hosts restart a track through `restore_field_bgm` |
| A draw rule reads the menu's mode | NCLIP and per-primitive order read `BootSession::frame_draw_mode`, the suspended scene's mode while the menu holds the world |
| A layer closes before its screen does | The overlay stays open while a closing shop covers the field (`MenuRuntime::covers_field`), checked by `shop_overlay_parity::a_closing_shop_stands_on_black_until_the_curtain_lifts` |
| A balloon's end is left to another step | Retail's accept raises the engaged bit and the unlinked balloon ends on it. In the port `open_field_menu` ends it (`World::end_unlinked_balloon_on_engage`), checked by `save_gate_field_menu::the_pause_press_ends_the_place_name_banner`. A save crystal's edges still differ very slightly on the load hold's frames |
| The load hold is drawn by the menu's rules | The pause menu's load hold draws by the field's rules (`MenuState::held_frame_mode`), checked by `the_load_hold_draws_the_field_by_its_own_rules` |
| A sub-screen closes the menu one tick late | A sub-screen that closes the whole menu closes it on its own tick (`close_finished_menu`) |
| A layer drawn under a reading box is dropped | A cutscene's narration crawl draws under an open reading box on both hosts, as the window's text list orders it (crawl, then the field message layer). The page's box branch returned before its crawl branch, so `urudre1` `P2[2]`'s crawl beneath Vahn's call showed in the window only |

### Depth and blending

| Difference | Rule that both hosts follow |
|---|---|
| Two passes in one frame use different depth scales | A single-mesh frame tells the passes drawn over it which scale it wrote (`lastLogDepth`). Otherwise a shadow tested on the other scale is drawn over the feet it should be under |
| The depth row is computed by subtraction | `reverse_z_by_w`: a clean battle's effect draws take their reversed depth row as a multiple of the `w` row, so billboards on one plane share one depth |
| All semi-transparent modes use one blend equation | The single-mesh draw blends each semi prim under its own ABR mode (`buildSemiTail`, `_setSemiBlend`), and the scene collapses the Baka duel's shadows outside the duel |
| One mesh blends its primitives in a fixed order | The single mesh keys and sorts its semi prims far to near per frame, prim by prim, as retail's ordering table does (`orderSemiPrims`) |
| A lifted draw is lit off its shadow's plane | Both hosts light a coplanar-lifted draw, and cast its shadow, at its unlifted position; the lift affects depth only |
| The window's lamps see a draw a unit or two off | The window recovers a draw's position from its clip matrix, whose depth row rounds by that much at field coordinates. `scene_lights::without_depth_lift` first rewrites that row from the `w` row. Without it, the beam over `conc2`'s lamps was in its own shadow in PSX mode |
| The window's AO pass draws faces the picture dropped | The pre-pass tests winding, folded cells and split quads with the opaque pass's own tests (`winding_dropped`, `folded_cell_covered`), so PSX mode shades no corner from a face that is not drawn |
| A lamp on a cell's line has its halo on one host | A lamp's position is a weighted mean, which can round to either side of the line; the crop reads it rounded to its unit (`field_glow_lights`) |
| One half of a body stands in front of its neighbour | A body's marks name the next free slot of each draw list. The window drops the marks for a half that the body lacks (`marks_within`). Before that, a textured-only actor's near bit passed to the next actor's untextured half, so Noa's hair was painted over Gala in `teien` |
| A mirrored battle backdrop is lit in facets | The page lights it by its mesh's own normals (`play_battle_backdrop_normals`), with one copy's normals mirrored onto the other. When they were smoothed over the whole shell, the mirrored copy's two windings cancelled (`keikoku`'s hills) |
| A screen-wide ring is missing for a few frames | The page bakes a clean frame's effect close to the eye in eye space (`FxEye::close`). In page space the near test's rounded-down depth row lost two units, and Gilium's shockwave ring is at depth 64, the nearest that is still drawn |
| A lifted decal shades the tile under it | Both hosts' shadow maps cast a lifted draw from its unlifted position (`scene_lights::without_depth_lift` on the window). When it was cast from the lifted one, the window light on `koin6`'s carpet put its floor tile in shadow on some frames only |
| One sheet modelled twice shows its far face | A clean minigame venue tags the two faces (`venue_link::mark_twins`) and each host drops the one turned away. Before that, the first listed covered the other, so a Baka fighter's two-sided crest showed its dark side. PSX mode tests every primitive itself, and a `--retail` session draws both |
| The two triangles of a scaled quad read different texels | At a fractional scale a texel boundary can fall on a pixel centre. The window then reads the texel before the boundary from both triangles (`texel_tie_nudge`), as the page's canvas does |
| A quad's edge row shows a neighbour's texels | At a fractional scale a pixel centre can fall on the quad's own edge, and its texel rounds to the row packed above the sprite. This showed as a thin line over the mist wisps. Both hosts restrict every scaled quad to its own texels (`screen_prim::texel_bounds`, the page's `quadTexelBounds`) |
| A one-colour Gouraud fill loses its tag | `psx_blend::blend_words_of_tsb` carries the mesh's Gouraud bit, so PSX mode dithers a venue's fills on both hosts, as the GPU does |
| A clock waits for its art on one host | The slot machine's marquee counts from the machine's first frame; the window reads the cabinet's data ahead of its tick |
| Two hosts sum a smoothed normal at different precision | `smooth_normals_into` and `computeSmoothNormals` both sum in `f64`. In `f32` the two faces of a posed two-sided sheet left a residue that normalised to a direction of its own (Rim Elm's windmill sails) |
| An emissive tag is lost on the GTE's corners | The window tags the two halves of a placed body as it does those of a posed one (`place_npc_exact`). Without the tags, a save crystal lost its glow under PSX mode with enhanced lighting |
| A half-unit camera falls off the integer path | PSX mode rounds the smooth battle camera's in-between pose to whole units (`World::battle_draw_pose`), so both hosts project it through the GTE's registers. Without the rounding, backdrop corners on a pixel's edge differed by `1.2%` in `battle_vozz` |
| A matrix product is grouped differently | The lamp shadow pass multiplies `light_vp * (view_proj^-1 * mvp)`, the shading pass's grouping, so a ground draw is never below its own shadow depth |
| Equal depths resolve the opposite way | The page's opaque passes, assembled and single-mesh, test `LESS`, as the window's reversed-Z `Greater`: of two primitives at one depth the first drawn keeps the pixel (Genocidal Cannon's four tied octagons, a Baka fighter's two-sided crest) |
| A placement with several blend modes is drawn in mesh order | A placement's semi prims spanning two or more modes are keyed per frame (`orderSemiPrims`), one draw per change of mode |
| Placements with overlapping blends are drawn mesh by mesh | Placements holding an overlapping pair of non-commuting blends merge into one far-to-near list (`_semiGroups`, `_orderSemiGroup`, [the merge](#the-cross-mesh-blend-merge)) |
| A corner behind the eye writes a different depth | A corner that the GTE places behind the eye writes the nearest depth on both hosts, checked by `the_gte_register_limits_agree_on_both_hosts` |
| Two screen primitives are treated as one mesh | The merge leaves two average prims of one mesh unordered. A fog sheet and a drop shadow have no mesh, so they were read as such a pair, and the shadow darkened the sheet drawn under it. They are now ordered (`semiUnordered`). In a frame drawn by entry they are keyed at the entry and place that the window gives them (`_keyOverlays`, `play_render_overlay_entry_places`) |
| A near plane trims a primitive with a linked depth | PSX mode links a primitive at its mean depth, and the window writes that depth over every corner, so no near plane trims it. The page kept each corner's own `z`, and a companion's torso with one corner within four units of the eye disappeared (`art_super`, ticks `721` to `751`, `41%` of the picture). The page now clamps a linked corner into the volume |

### Rows and texels on a pixel boundary

| Difference | Rule that both hosts follow |
|---|---|
| A primitive's edge is exactly on a pixel row's centre | A screen primitive's corner on the PSX canvas is exactly on a row's centre. The canvas's rule gives the tied pixels to the row below the one the GPU uses, which draws every sprite a row low. The 3D pass on the native target meets the same tie on every flat edge (`PSX_NATIVE_TIE_ROWS`) |
| An offset is finer than the rasteriser's grid | An offset meant to break ties has no effect on SwiftShader when it is finer than its sub-pixel grid: `seru_93` drops one pixel in five along a beam edge of slope 1/5 at tick `917`. Under `--gl egl` its two hosts agree on every pixel of ticks `912` to `922` |
| A widened PSX frame loses the packet rules | A screen primitive's packet (its corners, texels and colours for the GPU's integer interpolation) counts the columns of the widened target, `320` times the widening, on both hosts. The window gave a widened frame no packets and moved corners by half a `320`-column pixel, the page measured its canvas as `320` wide, and the page's widening was the ratio asked for (`1.3333`), not its canvas's (`426 / 320`): `4%` of the battle intro's shards at 16:9 |
| The widening is measured on another canvas | The page passes the runtime the shown canvas's own widening (`page_canvas` at its line count): `1280 / 960` on 720 lines. When it was measured at 240 lines (`426 / 320`), every 2D draw was up to three quarters of a pixel off its column, in every minigame and HUD at 16:9 |
| Screen primitives follow the opposite fill rule | The screen primitives draw upside down into a copy of the frame that is flipped back, the window's rule on every edge, slanted ones and a rotated quad's seam included |
| The scene pass follows the opposite fill rule | The scene pass and the single-mesh draw draw upside down into a copy as the screen primitives do |
| A texel boundary falls on a pixel centre | Snapped corners and byte UVs put a texel boundary on many pixel centres; both hosts sample `PSX_TEXEL_TIE_BIAS` past the half texel |
| The ambient-occlusion noise is read upside down | The page's ambient occlusion counts its noise, half-resolution grid and sample rounding from the top row (`flip_row`) |
| An after-image's edge-on quads are dropped | A Gouraud group's quad on the flat handler bank (`TSB_GOURAUD_BIT` beside `TSB_FLAT_QUAD_BIT`) keeps both halves when one has no area, as on the Gouraud bank: both leaves branch with `bltz` / `bgtz` (`0x80045634`, `0x80045A38`). The window dropped it, one additive layer short along the ghost's edges |
| A backdrop's untextured fills are truncated | The Gouraud groups of the backdrop's untextured half carry their packet kind (`tmd_to_vram_mesh_field_hybrid`), so a fill of one colour is dithered |
| Two bodies tie at one ordering-table entry | Bodies, their after-images and their shadows are linked in the order of their battle slots (`battle_body_link_rank`), not of their mesh indices. The page had listed monsters first and the party after |
| Blends are ordered from another draw's pose | A scene mesh keeps its own copy of the positions it was last posed with (`updateSceneMeshPositions`). The page poses a body and its after-images into one array, and used to keep that array. A ghost's blends were then ordered, and its lit normals built, from the last pose written, so a ground shadow darkened a ghost drawn over it |
| An after-image's lit rows keep one shade | The light-source rows of a ghost (an after-image) are shaded under its own colour word (`play_battle_actor_ghost_lit_rgba`), not under the word of the stream uploaded at the start of the fight |

### Lighting, colour and other passes

| Difference | Rule that both hosts follow |
|---|---|
| The page leaves a GL face-winding state changed | `TmdRenderer.render` restores `gl.frontFace` after the dance hall's cull. The scene pass reads `gl_FrontFacing` for retail's NCLIP and does not set a winding, so a `CW` left set drops the field's ground for the rest of the session |
| The actor watermark is set too early | The env / actor watermark is set after the stage (`push_actors`), so the ground grid and the slot-1 ribbon take ambient occlusion |
| A venue's walk ground is wound as its builder left it | The dance hall bakes its ground through `field_ground::render_indices`, which turns the cells to the scene meshes' winding. The hall culls back faces, so without this the page's copy lost the floor panels beside the stage, seen at 21:9 |
| Ambient occlusion runs on one host only | Ambient occlusion in the minigame venues: both ask `ssao_scope::ssao_applies` |
| A draw path keeps the last frame's lights | `TmdRenderer.render` sets its own lighting packet, as `renderAssembled` does; without it a venue draws under the last field frame's lamps |
| A venue is lit off normals the window does not have | A minigame venue is lit by its faces (the window uploads zero normals), and the dance hall by its meshes' own (`play_mg_dance_env_normals`, `play_mg_dance_marker_normals`) |
| A PSX-mode colour step is left out of a page's bake | The dance hall's raised records go through retail's weight-1 cue in PSX mode on both hosts (`dance_env_flat_rgba_cued`); without it the page's floor was one 5-bit step bright on the dither's threshold |
| A ground reference outlives the ground it describes | The pond's ground refs are uploaded every frame with its positions, because a water cell links at the corners where the swell draws it |
| A colour rule covers half of a buffer | The dance hall's span-rule cut covers the marker block (the animated props) as well as the hall's triangles |
| A capture value is installed on an ordinary run | A capture sweep installs no recorded values. The trace's `battle_bodies` channel (each body's `+0x21C` state, colour lanes, blend and mode word) names a body drawn a frame early |
| A disabled vertex attribute reads a nonzero default | GL reads a disabled attribute as `(0, 0, 0, 1)`, not zeros: a mesh with no ground cells must not leave `a_ground_ref_xz` to the default, or the vertex stage's "not a ground cell" compare fails and PSX mode's per-primitive sort never runs |
| A posed prop is re-shaded on one host only | A placed prop off its rest pose is re-shaded at the posed normals each frame (`field_mesh_posed_frame_lit_rgba`) |
| A double-sided part is lit in the wrong space | A double-sided summon part's paired copies cancel to the zero-normal sentinel, so both hosts light it off the object-space facet; the baked stream carries it |
| A placed part's facets turn with the camera | PSX mode puts a spell's parts on the GTE's corners, in eye space on the window and in world space on the page, so a zero-normal part took its facet from two different frames. The difference was `17%` of Genocidal Cannon's picture, which its persisting frames add up. Both now take the facets off the object's own corners first (`effect_draws::facet_normals`), as a clean frame does |
| Colour interpolates with perspective on one host | The window's untextured colour mesh interpolates its packet colour screen-linearly (`@interpolate(linear)`), as retail and the page do |
| A colour wash is applied twice | The 2D overlay canvas applies the wash only on a frame whose `over` half the GL pass cannot draw |
| The contact-shadow light points from below | The window's field camera takes retail Y-down points, but told the contact-shadow march that they were Y-up. The key light was therefore under the floor, and the ground at a character's feet took no shadow. `contact_key_light` states the one frame, and `contact_light_disc` reads the light's sign off every camera |
| A prop's light set goes stale on one host | A script that re-binds an actor to another model mid-scene re-derives the scene's prop light sets on both hosts: the window on its mesh re-upload, the page when the actors' live models change (`FieldActors::live_models`). The page kept its scene-entry sets, so `uru` `P2[30]`'s ring of eight re-bound props lit the party and the floor in the window only |
| A held morph is lost on a model swap | A mid-scene re-upload leaves every mesh at rest, and a morph that a script holds does not mark its slot dirty again. The window therefore restages every slot with a live morph after an upload (`field_morph_restage`). In `vozz` `P2[17]` the glow under the Genesis Tree jumped to two and a half times its size on the window when the egg's model changed |
| A front-end screen opens on a black frame | The page's title loop draws the screen it opens, or the title it returns to, on the same frame (`screenChanged` in `play.html`), as the window does |
| A scene's light sets outlive the scene on one host | Both hosts derive the static and prop light sets on every scene load: the window in `upload_assets`, the page in `rebuild_render_state`. The page used the scene's name as the key, so a door back into a scene of the same name kept the previous visit's sets |

### Camera, position and world content

| Difference | Rule that both hosts follow |
|---|---|
| Layers use the camera of the previous drawn frame | The layers composed in the tick (shadows, light pools, fog sheets) read `frame_cutscene_view`, the shot that the tick draws, so nothing is a frame behind at a cut |
| Placed actors are drawn in one mode only | The window uploads and draws the MAN's placed actors on the overworld too, culled by the ground's window (`ground_view_cells_under`) |
| World state is written by one host's draw code | The battle mesh build's NPC bindings and summon placement are session steps (`battle_stage`) |
| A body's pieces use float positions | A shattering battle body's shards are placed by the object's own registers (`shatter_corners_placed`), as a whole body's corners are |
| The party figure is hidden on one host only | During an overworld cutscene both hosts draw the party figure unless the script hides it (`World::player_hidden`) |
| Data tables are installed on one kind of entry only | The equipment records, the steal table and the joining members' records install on an overworld entry too (`enter_world_map_live`) |
| A Y-up matrix is applied to a Y-down point | The party readout and passive badges project through `y_down_vp` |
| A control actor draws a scene mesh on one host | The MAN loader places its submode driver and scene actor at the top of the pool before the pre-bind of slot `K` to scene TMD `K`. On a pack past 62 TMDs both therefore got a scene mesh, and the window drew it at the origin: `town01`'s palisade under `P2[4]`'s opening shot (`34%` of the picture). The pre-bind now leaves such a slot unbound (`init_scene_animations`), and a handler actor draws only a model that a spawn gave it (`World::actor_slot_drawn`); the page never drew either |
| A coplanar lift moves a mesh on one host | The window drew a posed placed prop with its coplanar lift in the model's translation. Its static placements, and every page placement (posed props included), take the lift out and test it in depth. Close to the lens the lift moved `kor5`'s shelves and rope posts most of a texel under `P2[3]`'s static shot (`3.7%` of a clean frame). Both take `FieldDrawLifts::depth_draw` (`PosedPropFrame::draw_mvp`) |
| A fight starts without its region's setup | The window's sweep started its fight without the region's battle setup (stage and music), where the page's button runs it: both take `force_encounter_at_player` |

## The cross-mesh blend merge

The window's blend pass has no draw boundaries. Every semi-transparent primitive of every draw is
keyed by its mean corner depth, and the whole list is blended far to near
(`psx_blend::sort_blend_list`). The page draws mesh by mesh, and keying every primitive would cost
a draw per run (550 draws a frame in `town01`, against 44), so it orders primitives only where the
order changes the picture.

Within one mesh, that is a mesh holding two primitives whose blends give a different result in the
other order (`mixedSemiOrder`). Its tail is redrawn in the frame's order, with one draw per change
of mode, so a mesh of average blends only is still one draw. Across meshes the page merges
placements:

| Step | What it does |
|---|---|
| which blends are ordered | Two saturating adds give the same result in either order, and so do two subtractions (`semiCommute`). An add against a subtraction, either against an average, and two averages (`(B + F) / 2` is not commutative) do not |
| which placements merge | Those with a pair of prims that overlap on screen and whose blends are ordered. The test runs on the placements' boxes first, then on each prim's rectangle (a pixel and a half grown). Under PSX rasterisation off the overworld it also runs on the two triangles, with their corners placed by the vertex snap (`semiTrisMeet`); there a shared edge or corner is not a shared pixel. A town's window glows and its actors' shadows do not overlap, so they are not merged |
| the one exception | Average prims of two placements of one mesh (`semiUnordered`). `town01` places one mesh of 182 average prims three times over one another. With ordering it drew 88 draws a frame under PSX rasterisation against 44, and the host pair drew the same pixels either way |
| the order | The window's key (clip `w` of the centroid, snapped to a whole `SZ`) and its tie: the entry submitted later first, where the window submits every textured draw's prims and then every untextured draw's |
| the draws | An entry joins the last batch of its own placement and mode, unless a later batch holds a prim that overlaps it (by the same test) and is ordered against it. A batch's indices are written past the mesh's semi tail, so a frame without a merge still draws from the tail |
| the drop shadows and fog sheets | The actors' shadows and the fog pool's sheets are screen primitives with a scene sort key (`ScreenPrim::scene_key`). The page stages them right after the backdrops (`play_screen_prim_sorted`: key, run span, NDC box) and passes them to the scene pass (`sortedOverlayHook`). Each joins the merge as a separate average item, drawn through the screen-primitive pass with the scene's flip closed around it. Two of them are ordered when their own quads share a pixel; a shadow's cells mostly share only edges |
| their runs | Each run is a program switch. A primitive therefore joins the nearest run drawn before it, in its own group or another, when nothing between the two overlaps it. One that overlaps no blend joins any run |

The usual group is a fight's additive effect stream against its subtractive ground
shadows. The cost is in draw calls, and the snapped-triangle test keeps their number
close to the rectangle test's.
[`semi-order-web.mjs`](../../../scripts/ci/semi-order-web.mjs) checks the predicates
under node: `semiCommute` against the blend equations over every pair of modes,
`mixedSemiOrder`'s choice of meshes, the triangle test and the exception.
