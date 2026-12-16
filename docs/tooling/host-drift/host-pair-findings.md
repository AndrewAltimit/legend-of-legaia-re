# Host drift: what the host pair run has found

Part of [host drift](../host-drift.md): the differences the host pair run has found and the cross-mesh blend merge.

## What it has found

Each of these had every drift tier green and the frame-body trace agreeing, because
the world was right and the picture was not:

| Shape | The rule both hosts now keep |
|---|---|
| Sticky GL state | `TmdRenderer.render` restores `gl.frontFace` after the dance hall's cull: the scene pass reads `gl_FrontFacing` for retail's NCLIP and states no winding, so a left-behind `CW` drops the field's ground for the session |
| A fill rule on a bottom-up window | A screen primitive's corner on the PSX canvas sits exactly on a row's centre; the canvas's rule hands the tie to the row under the GPU's, drawing every sprite a row low. The 3D pass on the native target meets the same tie on every flat edge (`PSX_NATIVE_TIE_ROWS`) |
| A page clock over an engine clock | The dance hall's wall panels and stage screens draw the running dance's `step_marker_mesh`, a clock of the hall's game frames, not a page frame's |
| A step the last frame of a mode never asks | The hall's ambient tree comes off the world outside `danceFrame` too |
| A composition older than its frame | A pause-menu tick runs no world tick, so its screen layers must be the menu's, or the frame the menu closes loses its wipe |
| A menu's end read a tick late | A menu that opened straight on a sub-screen (a save point's Save) closes on the tick that sub-screen does, with no frame of the root list between |
| The last drawn frame's camera | The layers composed in the tick (shadows, light pools, fog sheets) ask `frame_cutscene_view`, the shot that tick draws, so nothing stands a frame behind at a cut |
| Two depth scales in one frame | A single-mesh frame tells the passes over it which scale it wrote (`lastLogDepth`), or a shadow tested on the other lies over the feet it belongs under |
| A depth row by subtraction | `reverse_z_by_w`: a clean battle's effect draws take their reversed depth row as a multiple of the `w` row, so billboards on one plane share one depth |
| A list built for one mode | The window uploads and draws the MAN's placed actors on the overworld too, culled by the ground's window (`ground_view_cells_under`) |
| A declaration a frame late | The intro readback is declared before the draw, so a fight armed on the runtime's first frame captures the field, not stale VRAM |
| World state written by one draw half | The battle mesh build's NPC bindings and summon seat are session steps (`battle_stage`) |
| An f32 pose beside a GTE one | A shattering battle body's shards stand where the object's own registers put them (`shatter_corners_placed`), as a whole body's corners do |
| An actor watermark set early | The env / actor watermark is set after the stage (`push_actors`), so the ground grid and the slot-1 ribbon take ambient occlusion |
| A pass the other host never runs | Ambient occlusion in the minigame venues: both ask `ssao_scope::ssao_applies` |
| A cut on half a buffer | The dance hall's span-rule cut covers the marker block (the animated props) as well as the hall's triangles |
| A capture seat on a plain sweep | A sweep seats nothing; the trace's `battle_bodies` channel (each body's `+0x21C` arm, colour lanes, blend and mode word) names a body drawn a frame early |
| A generic attribute default | GL reads a disabled attribute as `(0, 0, 0, 1)`, not zeros: a mesh with no ground cells must not leave `a_ground_ref_xz` to the default, or the vertex stage's "not a ground cell" compare fails and PSX mode's per-primitive sort never runs |
| A nudge under a rasteriser's grid | A tie nudge finer than SwiftShader's sub-pixel grid is no nudge there; see the next row |
| A fill rule read upside down | The screen primitives draw upside down into a copy of the frame that is flipped back, the window's rule on every edge, slanted ones and a rotated quad's seam included |
| A scene pass read upside down | The scene pass and the single-mesh draw draw upside down into a copy as the screen primitives do |
| A pose re-shaded on one host | A placed prop off its rest pose is re-shaded at the posed normals each frame (`field_mesh_posed_frame_lit_rgba`) |
| A gate in one host's draw list | The overworld's party figure under a cutscene timeline: both ask `World::overworld_hides_lead` |
| One blend equation for four | The single-mesh draw blends each semi prim under its own ABR mode (`buildSemiTail`, `_setSemiBlend`), and the scene collapses the Baka duel's shadows outside the duel |
| One blend order for two | The single mesh keys and sorts its semi prims far to near per frame, prim by prim, as retail's ordering table does (`orderSemiPrims`) |
| A facet in the wrong frame | A double-sided summon part's paired copies cancel to the zero-normal sentinel, so both hosts light it off the object-space facet; the baked stream carries it |
| Perspective colour on one host | The window's untextured colour mesh interpolates its packet colour screen-linearly (`@interpolate(linear)`), as retail and the page do |
| A start ahead of the queue | A late audio output's start leaves queued op-`0x35` events to the routing (`start_field_bgm_on_attach`), and both hosts restart a track through `restore_field_bgm` |
| A draw rule read off the menu's mode | NCLIP and per-primitive order read `BootSession::frame_draw_mode`, the suspended scene's mode while the menu holds the world |
| One matrix grouped two ways | The lamp shadow pass multiplies `light_vp * (view_proj^-1 * mvp)`, the shading pass's grouping, so a ground draw never sits under its own shadow depth |
| A depth tie broken the other way | The page's opaque pass tests `LESS`, as the window's reversed-Z `Greater`: of two primitives at one depth the first drawn keeps the pixel (Genocidal Cannon's four tied octagons) |
| One blend order per mesh | A placement's semi prims spanning two or more modes are keyed per frame (`orderSemiPrims`), one draw per change of mode |
| One blend order per frame | Placements holding an overlapping pair of non-commuting blends merge into one far-to-near list (`_semiGroups`, `_orderSemiGroup`, [the merge](#the-cross-mesh-blend-merge)) |
| A texel tie on float noise | Snapped corners and byte UVs put a texel boundary on many pixel centres; both hosts read `PSX_TEXEL_TIE_BIAS` past the half texel |
| A wash run twice | The 2D overlay canvas washes only on a frame whose over half the GL pass cannot draw |
| A layer closed on its draws, not its screen | The overlay stays open while a closing shop covers the field (`MenuRuntime::covers_field`), pinned by `shop_overlay_parity::a_closing_shop_stands_on_black_until_it_drops` |
| A balloon left to a substitute | Retail's accept raises the engaged bit and the unlinked balloon ends on it: `open_field_menu` ends it (`World::end_unlinked_balloon_on_engage`), pinned by `save_gate_field_menu::the_pause_press_ends_the_place_name_banner`. A save crystal's edges, a hair apart on the load hold's frames, stay open |
| A frame drawn by the menu's rules | The pause menu's load hold draws by the field's rules (`MenuState::held_frame_mode`), pinned by `the_load_hold_draws_the_field_by_its_own_rules` |
| A seated corner's depth on one host | A corner the GTE seats behind the eye writes the nearest depth on both hosts, pinned by `the_gte_register_limits_agree_on_both_hosts` |
| Catalogs one entry installs | The equipment records, the steal table and the joining members' records install on an overworld entry too (`enter_world_map_live`) |
| A Y-up matrix over a Y-down point | The party readout and passive badges project through `y_down_vp` |
| A close a tick late | A sub-screen that closes the whole menu closes it on its own tick (`close_finished_menu`) |
| A light aimed from below | The window's field camera takes retail Y-down points and told the contact-shadow march they were Y-up: the key light stood under the floor, and the ground at a character's feet took no shadow. `contact_key_light` states the one frame; `contact_light_disc` reads the light's sign off every camera |
| A noise read upside down | The page's ambient occlusion counts its noise, half-resolution grid and sample rounding from the top row (`flip_row`) |
| Two screen primitives taken for one mesh's | The merge leaves two average prims of one mesh unordered, and a fog sheet and a drop shadow, which have no mesh, read as that pair: the shadow darkened the sheet drawn under it. They are ordered (`semiUnordered`), keyed at the entry and place the window gives them in a frame drawn by entry (`_keyOverlays`, `play_render_overlay_entry_places`) |
| A near plane under a linked depth | PSX mode links a primitive at its mean and the window writes that depth over every corner, so no near plane trims it; the page kept each corner's own `z`, and a companion's torso with one corner within four units of the eye left the frame (`art_super`, ticks `721` to `751`, `41%` of the picture). The page clamps a linked corner into the volume |
| A fight staged off its ground | The window's sweep started its fight without the region's battle setup (stage and music), where the page's button runs it: both take `force_encounter_at_player` |
| A fade added to a fade | A map install drops an earlier install's fade pair |

## The cross-mesh blend merge

The window's blend pass has no draw boundaries: every semi prim of every draw
is keyed by its primitive's mean corner depth and the one list is blended far to near
(`psx_blend::sort_blend_list`). The page draws mesh by mesh, and keying every
prim of every mesh costs a draw per run (`town01` takes 550 draws a frame that way
against 44), so the page orders only where the order can show. Inside one mesh
that is a mesh holding two prims that do not commute (`mixedSemiOrder`): it
draws its tail rewritten in the frame's order, one draw per change of mode, so
an average mesh keyed is still one draw. Across meshes it is the merge:

| Step | What it does |
|---|---|
| which blends are ordered | Two saturating adds land the same either way round, and so do two subtractions (`semiCommute`); an add against a subtraction, either against an average, or two averages (`(B + F) / 2` is not commutative) does not |
| which placements merge | Those with a pair of prims that overlap on screen and whose blends are ordered; the test runs on the placements' boxes first, then on each prim's rectangle (a pixel and a half grown), then, under PSX rasterisation off the overworld, on the two triangles as the vertex snap places their corners (`semiTrisMeet`), where a shared edge or corner is no shared pixel. A town's window glows and its actors' shadows meet nowhere and stay out |
| the one exception | Average prims of two placements of one mesh (`semiUnordered`). `town01` places one mesh of 182 average prims three times over one another: ordered, it drew 88 draws a frame under PSX rasterisation against 44, and the host pair drew the same pixels either way |
| the order | The window's key (clip `w` of the centroid, snapped to a whole `SZ`) and its tie: the entry submitted later first, where the window submits every textured draw's prims and then every untextured draw's |
| the draws | An entry joins the last batch of its own placement and mode when no batch after that one holds a prim that both overlaps it, by the same test, and is ordered against it. A batch's indices are written past the mesh's semi tail, so a frame without a merge still draws from the tail |
| the drop shadows and fog sheets | The actors' blobs and the fog pool's sheets are screen primitives with a scene sort key (`ScreenPrim::scene_key`). The page stages them right after the backdrops (`play_screen_prim_sorted`: key, run span, NDC box) and hands them to the scene pass (`sortedOverlayHook`); each joins the merge as an average item of its own, drawn through the screen-primitive pass with the scene's flip closed around it. Two of them are ordered when their own quads share a pixel: a shadow's cells mostly share edges alone |
| the runs of them | Each run is a program switch, so a primitive joins the nearest run drawn before it, its own group's or another's, when nothing between the two meets it, and one that meets no blend joins any run |

The usual group is a fight's additive effect stream against its subtractive
ground shadows. The draw count is the cost; the snapped-triangle test keeps it near
the rectangle test's.
[`semi-order-web.mjs`](../../../scripts/ci/semi-order-web.mjs) checks the
predicates under node: `semiCommute` against the blend equations over every
pair of modes, `mixedSemiOrder`'s choice of meshes, the triangle test and the
exception.
