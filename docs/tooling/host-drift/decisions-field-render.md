# Host drift: field scene, screen-space primitives and shading

Part of [host drift](../host-drift.md): the decisions about the field scene and its actors, the
screen-space PSX primitives, and the shaders of the two hosts. Each table row names the one
function that both hosts call.

## Field scene and actors

| Decision | Kernel |
|---|---|
| NPC draw pose (hide, heading, tilt, `actor+0x72` render scale) | `World::field_npc_draw_pose`, `field_npc_render_y`; look key `ActorLook::pose_key_bits` |
| scripted mesh re-bind | `World::field_npc_live_model` through `SceneHost::model_bank` ([below](#scripted-mesh-re-bind-op-0x0e)) |
| placed-model swaps | `field_env::placed_model_swaps` |
| placed-object live model (script-turned, script-moved) | `field_env::live_placed_model` over `World::object_draw_turn_matrices` + `object_draw_displacements` ([below](#placed-object-live-model)) |
| light-source rows | `engine-field::field_lit_mesh` under `World::presentation.field_light`, in every scene ([below](#light-source-rows-in-a-graded-scene)) |
| placement tilt | `field_env::EnvDraw::place_point` (`Rx * Ry * Rz`, `FUN_80026988`) |
| scene-hidden lead | `World::actor_hidden_by_scene` |
| walk ground | `field_ground::render_positions` / `render_indices` / `crop_indices` |
| visible-tile crop | `field_view_window::field_view_cells`, `framing_is_retail`, `terrain_draw_visible` |
| script arcs (op `0x43`), attached lights (op `0x34` sub-1) | `World::script_actors`; lights through `light_pool_prims` ([`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#0x34-sub-1-is-an-attached-light)) |
| CLUT-walk shimmer | `engine-scene::clut_walk_anim` (`ClutWalkAnim::install`); parser `legaia_scene_formats::clut_walk` |
| resident texture pool under the scene build | `scene::underlay_field_texture_pool`: the effect textures and the field-character atlas, under the scene's own TIMs |
| occlusion fade | `field_occlusion::host_fade_arming`, `FadeFrame` (ramp + mesh set), `player_body_centre` |
| scene lights | `engine-screens::field_frame::field_scene_lights` |
| lighting mood, fog-bank tint | `engine-screens::field_frame::lighting_mood`, `fog_volume_color` |
| clear colour | `engine-screens::field_frame::frame_clear_color`, `battle_stage_clear::scene_clear` |
| prologue grade | `World::frame_grade` |
| object-effect clip (field-VM `4C C2 1`) | `World::object_effect_mesh_clip` ([`renderer.md`](../../subsystems/renderer/mesh-leaf.md#what-a-raised-0x42-draws)) |
| world-map markers | `legaia_engine_world_views::world_map_markers` + `screen_prim::world_map_marker_prim` |
| narration crawl | `cutscene_text_stage_draws` (stage pixels) |
| title card | the reading box (`dialog_screens::dialog_snapshot` over `World::card_pager_panel`) |
| dialog reading box (snapshot, layout, both halves) | `engine-screens::dialog_screens`; box height off the pager's row word `_DAT_801F2740` |
| field message layer (balloon, map labels, tile-board prompt, Incense notice, reading box: order and gates) | `engine-screens::field_messages::field_message_frame`; balloon width `commit_text_balloon_measure` |
| picker labels, two-line descriptions | `OwnedDialogPanel::picker_labels`; `broken_text_draws_for` (`FUN_80036888` breaks on `0x7C`) |

The site's full-map viewer uses the same kernels: `engine-scene-host::scene_live::LiveScene`
enters the scene through `SceneHost` and ticks it headless, and
`web-play::field_actors::FieldActors` + `site/js/field-actors.js` are the actor path of both
pages. The disc-gated `crates/web-viewer/tests/field_scene_anim.rs` runs the viewer and
`LegaiaRuntime` side by side and requires floor-wave offsets, ground positions, prop pose keys,
actor transforms and the written VRAM texel set to agree tick for tick.

<a id="placed-object-live-model"></a>

### Placed-object live model

Retail's case-5 draw (`FUN_8001ADA4`) reads the actor and not the `.MAP` record. A placed object
that a script turns (op `0x38`, `4C 48`) or moves (`A3`, `4C 42` under the `0x20000000` height
law) is therefore drawn turned about its own origin and then displaced.
`field_env::live_placed_model` is that composition, in the retail Y-down frame, and both hosts
hand it the same two world tables. The native window passes its baked model. The page passes the
spawn model it rebuilds from the same inputs (`scene_lighting::placement_model` over the coplanar
lift and `World::placed_floor_offsets`) and flips the result into its Y-up frame once
(`field_placement_live_models`), so `play-view-field-sync.js` adopts a finished matrix or returns
the draw to the one it baked - it holds no rotation or displacement arithmetic. A page that took
the two tables apart would have to conjugate the turn and negate the displacement's Y itself, and
so repeat the composition in a second frame.

<a id="light-source-rows-in-a-graded-scene"></a>

### Light-source rows in a graded scene

The dim ambient light of a prologue leg is the normal light of a scene load. Every scene load
resets the back colour `_DAT_8007B788` to `0x202020` with the light trio (`FUN_8003AEB0`,
`0x8003B4B4..0x8003B4D8`), and `FieldLight::SCENE_LOAD` carries it. So the lit rows of `opdeene` /
`opstati` / `opurud` go through `field_lit_mesh` like any scene's, on both hosts, and neither mesh
build keys its lit rows on `World::scene_color_grade`. Across the three legs the only drawn lit
rows are five terrain meshes of `opstati` (env slots `1`, `4`, `13`, `14`, `15`); `opdeene` holds
twelve lit vertices on two meshes no draw list places, and `opurud` none.

Neither host matches retail in the step after it. In palette-collapse mode the shaders run every
packet colour but an exact `0x80` through `prologue_sepia_word`, the port's stand-in for the two
`4C E6` ops rewriting the resident TMDs' baked colour words. A lit row has no baked word; its
colour is computed per draw. Retail's lit rows therefore reach the GPU as the light kernel left
them and the port's take the sepia curve on top. This is a difference from retail on both hosts.
Measuring it needs a retail frame of `opstati`, and no state in the library holds that scene.

<a id="scripted-mesh-re-bind-op-0x0e"></a>

### Scripted mesh re-bind (op `0x0E`)

The scripted-motion VM compares the operand unsigned against `0xF0`: below, it resolves against
the scene's model-bank base `*(u16*)0x8007B6F8`; at or above, `operand - 0xF0` against
`*(u16*)0x8007B824` with the translucent draw bit raised. Either way `FUN_80024E08` zeroes the
anim cursor `+0x5C`, stores the id at `+0x64` and reloads the mesh. The bank is `DAT_8007C018`,
the global registered-TMD array, whose per-scene window is the loader's registration order - not
`SceneResources::tmds`, a magic scan blind to TMDs inside LZS bundle descriptors. The port decodes
it as `AmbientEffect::ModelSwap` (`ambient_motion_ops::step_op_model_swap`) and records the id on
`FieldNpcState::models`.

| scene | sites | distinct targets | already a placement's spawn model | resolve in the scene bank |
|---|---|---|---|---|
| `bubu1` | 9 | 9 | 0 | 9 of 173 |
| `koin3` | 100 | 10 | 0 | 10 of 77 |
| `edbubu` | 6 | 6 | 0 | 6 of 160 |
| `other7` | 100 | 10 | 0 | 10 of 65 |

No site names a model some placement already binds, so the bytes come out of the bank
(`model_bank::SceneModelBank::tmd_bytes`). The `>= 0xF0` meshes live in PROT 0874
(`legaia_actor_formats::character_pack`); no authored site takes that arm. Oracles:
`crates/engine-scene/tests/ambient_motion_op_census_disc.rs`, `model_rebind_live_disc.rs`.

<a id="per-actor-pitch-and-roll"></a>

### Per-actor pitch and roll

Motion-VM ops `0x15` / `0x16` tween the actor's X and Z Euler angles (`+0x24` / `+0x28`). Retail
composes all three through `RotMatrix` (`FUN_80026988`) in the per-actor render dispatcher
`FUN_8001ADA4`, which hands the composer `actor+0x24` whole (`addiu a0,s0,0x24` / `jal 0x80026988`
at `0x8001af04`), so the heading at `+0x26` is the middle angle. `World` publishes the pair as
`FieldNpcState::tilts` (`World::field_npc_tilt`), and each host composes through the builder the
placement-tilt rule already ties together (`battle_intro::placement_rotation`,
`placementModelEuler`). Disc-wide, op `0x15` has no authored site and op `0x16` has 45, all in
`juui1` (`crates/web-play/tests/play_npc_tilt_parity.rs`).

## Screen-space PSX primitives across the two hosts

Every screen-space effect retail draws is a PSX primitive: a quad whose texels come out of VRAM
through a per-primitive CLUT / texpage pair, blended by one of four ABR equations, ordered by an
ordering-table bucket
([`renderer.md`](../../subsystems/renderer/vram-passes.md#screen-space-ordering-table-pass)).
`engine-ui`'s `SpriteDraw` is an alias of `TextDraw` (a rect, an atlas rect, one tint) and cannot
express that. The model is `screen_prim`, a wgpu-free crate that both hosts link:

| piece | what it is |
|---|---|
| `ScreenPrim` / `ScreenQuad` / `FlatQuad` | four corners, four `(u, v)` pairs, a `(cba, tsb)` pair, flat or per-vertex colour, a semi-transparency flag, an OT index |
| `abr_mode` | the blend-equation selector, TSB bits 5..=6 |
| `order_primitives` | `AddPrim` + `DrawOTag`: descending OT index, LIFO within a bucket |
| `build_geometry` | the only public way from a primitive list to geometry; it runs the ordering-table walk, so neither host sorts a list |
| `ScreenVertex` + `SCREEN_VERTEX_OFF_*` | one byte layout, read by wgpu and WebGL2 alike |
| `fade_prim` / `display_rect_flat_quad` | the display-rect packets the transition family emits |
| `FLAG_DEPTH_TESTED` | a quad carrying scene depth is depth-tested with no depth write; every other prim sits on the near plane |

The page reads the arrays through `play_screen_prim_vertex_bytes` / `_indices` / `_runs`, runs its
existing 4/8/15 bpp + CLUT decode with the texture-window remap dropped, and binds the four ABR
equations through `TmdRenderer._setSemiBlend` (`blendColor` carries mode 0's `0.5` and mode 3's
`0.25`).

### Present order

The composer returns two lists, and the frame is scene, `under`, the text layer, `over` on both
hosts. The native renderer takes them as `RenderTarget::SceneWithScreenPrims { under_overlay,
prims }`. The page builds each list through its own ordering-table walk into one buffer and
reports the boundary (`play_screen_prim_over_run_start`); it draws the leading runs after the 3D
pass and the rest after its text. Its text is a 2D canvas stacked above the GL view, which nothing
in GL can draw over, so on a frame that carries `over` primitives `ScreenPrimPass.drawLayer`
composites the 2D layers into the GL frame first and their DOM canvases are hidden for that frame;
a frame with none keeps the plain DOM stack. If both lists were sorted as one under the canvas,
every `over` primitive would be beneath the text: a warp's fade, the shop and pause wipes and the
cinematic bars would darken the scene and leave the dialogue, the party readout and the menu at
full brightness.

| Layer | Kernel | Notes |
|---|---|---|
| append order, under / over the HUD | `engine-screens::screen_layers::compose_screen_prims` over `HostScreenPrims` | A tie inside a bucket breaks by append order. Both hosts draw `under` (fog, move strips, light pools) before the text layer, so the HUD stays bright under a subtractive light mask, as retail's does, and `over` after it. |
| battle transition (confetti, shatter, curtain, swirl, ring, backdrop, fade) | `render-kernels::battle_intro` | Per host: turning the drawn frame into RGBA (`Renderer::capture_rgba`; `gl.readPixels` into `play_intro_land_capture`). The page has one VRAM texture, so `field_vram_bytes` returns the captured clone while one is live. |
| field fog sheets | `BootSession::step_field_fog` (per sim tick, over `World::fog_render_step`) + `screen_prim::fog_puff_prim` | Retail's `FUN_8003F348` ages and emits in the render pass, once per game frame with the frame step as `dt` ([`renderer.md`](../../subsystems/renderer/vram-passes.md#field-fog-sheets-fun_8003f348)). Both resolve the camera without the cutscene view; gate `World::fog.gate`. Depth through `World::field_fx_view` ([`field-ambient-fx.md`](../../subsystems/field-ambient-fx.md#the-fog-pool-spawner-records-render-pass)). |
| screen-effect wash (op `0x34` sub-0) | `screen_prim::screen_effect_push_prims`, `_split` | `FUN_80024EE4(a0, a1, packed)`: `a0` is an OT bucket, `a1` an ABR equation, `packed` a GP0 colour word with red in the low byte. Glyphs sit at bucket `1`; a push at bucket `0` draws over them ([`cutscene/tint-sepia.md`](../../subsystems/cutscene/tint-sepia.md#a-push-in-front-of-the-text-or-behind-it)). |
| fog sheets (draw), drop shadow, move strips, attached lights, world-map markers, sky band | `engine-world-views::screen_passes::HostView` | One method each over the host seam (`World` + scene camera + scene box): the mode gate, the frame on the box's centre, the kernel and its prim wrap. The drop shadow, move strips and attached lights take the host's glided scripted shot and project through the frame the scene draws, as retail's GTE camera does; the other passes keep the non-scripted frame. A host adds only what it holds alone - the window's boot-title gate on the overworld pair, each host's "is the leader's mesh resident" answer for the player marker. The scene camera (`HostView::frame`), the overworld curve scale and the move-VM part camera resolve through the same seam. |
| weapon trail, move-FX streak, clip ribbon, Theeder beam | `engine-screens::battle_fx` (`battle_fx_prims`, `theeder_prims`, `battle_fx_vp`) over `screen_passes::weapon_trail_prims` / `move_fx_streak_quads` | The camera, the world scale and the prim wrap are one function; a host passes only the `World`. Pinned by a tier-3 row and a tier-7 rule (a surface reading the raw seams must be the one that builds `battle_fx_vp`). |
| drop shadow | `render-kernels::drop_shadow`, `World::field_drop_shadows`, `screen_prim::drop_shadow_prim` | `FUN_8001C394`, called from `FUN_8001B964`; matched to retail on three captured frames (`drop_shadow_retail_capture_disc.rs`). |
| world-map markers | `world_map_markers::marker_prims` (`marker_quads` + `world_map_marker_prim`) | A port marker, not a retail draw; `MarkerQuad::depth` restores occlusion. |
| battle numerals | `engine-screens::battle_value_readout`: the layout, `value_readout_prims` and `value_readout_fallback_draws` | 24x24 cells off page `0x27` / CLUT `0x7703` through `engine-ui::battle_numerals`; the font builders are the mutually exclusive before-the-atlas fallback. Each host supplies only its camera and its atlas-residency answer. |
| effect billboards | `EffectSprite::packet_tsb` | Retail sends prim code `0x2E` (semi-transparency bit set); the port forces TSB bit 15. |
| dance HUD | `engine-ui::dance::dance_hud_prims`, `dance_countin_prims` | `DanceGame::hud_draw_quads` emits in `FUN_801d231c`'s order: digits, frames, gauges. |

The volumetric ground fog is simulated once (`World::tick_fog_volume`), switched by
`OptionsState::volumetric_fog` and read through `World::fog_volume_frame`; the constants ride the
frame (`FogSpace::shader_constants`). The WGSL (`renderer/fog_volume.rs`) and GLSL
(`webgl-fog-volume.js`) shader bodies are compared by evaluation
([below](#shaders-compared-by-evaluation)).

<a id="the-two-hosts-do-not-share-a-shading-law"></a>

## Shading differences between the hosts

The two hosts share the geometry. The fragment arithmetic is written twice, in WGSL and in GLSL.
The law is in [`renderer.md`](../../subsystems/renderer.md): a textured prim is
`texel * packet_colour / 128` through the depth cue, an untextured prim is its packet colour, and
neither applies a light source. Both hosts implement it; the browser has no light uniform left.

### Comparison of the field mesh shaders

The field mesh shaders are compared by evaluating them and not by comparing their text.
`crates/engine-render/src/tests/shading_law_parity.rs` parses the native VRAM-mesh and colour-mesh
WGSL and the page's fragment shader (its JS template resolved against the file's own constants)
into naga IR and runs both on the CPU (`tests/shader_eval.rs`, an interpreter over that IR) over
one grid: CLUT words through a row the prologue's palette law reaches and one it does not, packet
colours around the `0x80` neutral, both prim families, the opaque pass and each ABR mode's blend
pass composited through each host's blend table, the grade, the palette collapse, the view-depth
cue ramp and the dither over a 4x4 block. The outputs must agree; under the dither a value exactly
on a 5-bit boundary may land one step apart, because the native law divides the colour byte by 128
and the page multiplies the normalised colour by 255 / 128, and those flips are counted and
bounded. The page's ABR table (`_setSemiBlend`) is pinned as text beside the arithmetic the test
gives it. Both hosts saturate the foreground before mode 3's quarter, as the page's constant-alpha
factor does, so an over-unity graded colour adds at most `0.25`.

### Packet colour attribute

`a_flat_rgba` is the primitive's packet colour everywhere, and its alpha says how to use it:

| flag | meaning |
|---|---|
| `255` | textured - sample VRAM, then `texel * rgb * 255/128` |
| `0` | untextured - fill with `rgb` |

Common errors in that stream:

- The hybrid builder reads two arrays. An untextured vert's fill is in `VertexShading::colors`; a
  textured vert's modulation is in `VramMesh::colors`. `crates/web-viewer/src/packet_color.rs`
  joins them.
- The unbound-attribute constant is `0x80`, not white. White is `texel * 255/128`, about 2x too
  bright; `_setNeutralPacketColor` is the only writer, and tier 7 forbids a white fill
  (`MODULATION_NEUTRAL`).
- A fabricated vertex needs `0x80`. Zero multiplies a textured floor to black (Baka Fighter's
  arena did); white doubles it (Muscle Dome's grid did).
- A test has to assert the content of the stream and not its length, because a hand-written white
  stream also satisfies `len == n * 4`. The per-body tests are in `muscle_web_real.rs`.

### Shaders compared by evaluation

The same evaluation covers the rest of the field shaders, with each test beside the first in
`crates/engine-render/src/tests/`:

- **The vertex stage** (`vertex_law_parity`): the VRAM-mesh and colour-mesh `vs_main` against the
  page's `VS_SRC` - the overworld curvature (`overworld_curve_clip` / `overworldCurve`), the
  continent's flat bucket and ground depth cue (`overworld_flat_depth`, `overworld_ground_cue` and
  their GLSL twins), the field ground's sorted cells and far bucket, each `DRAW_ORDER_*` key
  (`prim_mean_depth` / `primMeanW`), the PSX snap (`psx_snap_clip` / `psxSnapClip`), the GTE's
  register limits (`gte_saturate_prim` / `gteSaturateClip`, corners near, beside and behind the
  eye) and the per-primitive near reject - on clip `x`, `y`, `w`, the packet colour, the reject
  decision and the depth the depth test keys on. The hosts encode depth differently by design
  (reversed-Z against a log of `w`), so depth is compared as what each encodes: the view depth the
  native clip `z` decodes to through the matrix's depth row, against the page's `v_depth_w` and
  its far-bucket slice. The comparison is per vertex, since a key is constant over its primitive
  or is the vertex's own `w`, and both hosts interpolate either exactly.
- **The enhancement layer at its enabled settings** (in `shading_law_parity`): the key light,
  screen pool, ambient floor, emissive gain, window glow and point lights through the native scene
  pipelines, the occlusion fade's screen-door decision pixel for pixel, and the object-effect clip
  through the native f16 packing.
- **The lamps' shadow-map sampling** (`the_lamp_shadows_sample_identically_on_both_hosts`): each
  host samples layers it rendered under its own light matrix and clip conventions (wgpu rows
  top-down with NDC depth, GL rows bottom-up with `(z + 1) / 2`), so the mock renders one occluder
  per lamp into each host's layer through that host's own matrix - the window's `light_view_proj`,
  the page's `_renderLightShadows` matrix transcribed and pinned as text - and both sample it
  through the comparison filter both state (linear, clamp to edge, `LessEqual`, pinned on both
  sides). Floor points in, across and out of each shadow and the occluder's own face, where only
  the compare bias keeps it lit, agree.
- **The fog sheets' both stages** (`fog_volume_parity`): `FOG_SHADER_SRC` against the page's
  `webgl-fog-volume.js` over analytic textures - the fragment stage with the soft intersection
  read back through native reverse-Z and both of the page's depth encodings, the vertex stage over
  the sheet stack, the haze layer's deeper stack and the spill's outward spread, on the clip
  position and every varying.
- **The texture filters** (`texture_filter_parity`): the native `shaders/texture_filter.rs`
  against the page's transcription over triangles with known corner UVs, per fragment the
  primitive rectangle each host reads back from its gradients, then the bilinear and xBR samples'
  class and colour; every native VRAM read must stay inside the rectangle. `shading_law_parity`
  runs the whole textured grid again under both filters.

These tests found four differences, all fixed: the native colour mesh did not apply the PSX snap,
the native snap divided by a non-positive `w`, the page's point lights took the dot product of a
retail-frame normal with a page-frame direction, and the page's occlusion fade read the Bayer
matrix bottom-up. The shadow sampling, the fog sheets' vertex stage and the depth keys agreed.
Each test has a counterpart that changes one term of the page's text and has to detect a
difference.

### Enhanced lighting

Enhanced lighting comes from one module, `legaia_render_kernels::scene_lighting`: the same
`tag_emissive_*` calls, emitter clustering, `nearest_lights` pick around
`World::field_npc_live_anchor`, `TimeOfDay::mood` and `glow_vertices`; the page asks per frame
through `play_lighting_frame`. The PCF shadow term is GPU work per host
(`stage_scene_lights_and_shadows`; `TmdRenderer._renderLightShadows` with a `DEPTH_COMPONENT24`
array on its own texture unit), with its five constants and the lighting law's constants paired in
tier 2. "Lamp shadows" (native `Y`) means shadows only; `I` is the lighting toggle.

### PSX rasterisation

The PSX mode is `u_psx` on the page (a session-only checkbox) and `LEGAIA_PSX_RENDER` natively.
Both dither both passes of an untextured prim and the opaque pass of a textured one.
`gl_FragCoord` counts rows from the bottom, so the dither row reads `frag_top_px`; the page also
snaps untextured prims, because it draws both halves of a hybrid mesh in one program.

### Surfaces outside every tier

No tier checks these three:

- **The `.glb` export.** `COLOR_0` carries the packet word as float (`0xFF/128` is 1.99) baked
  through the sRGB EOTF (`gltf_color::srgb_ratio_to_linear`), because a glTF viewer multiplies in
  linear light. Across the 32 summon casts the raw texel differs from `texel * colour / 128` by
  12% of full scale on the average vertex. Convention: `legaia_actor_formats::gltf_color`.
- **The world-map stamps.** `FUN_80043390` picks the per-prim renderer by the group's
  `flags >> 1`, and the untextured slots are populated in the world-map overlay's table as in the
  SCUS one ([`world-map.md`](../../subsystems/world-map.md)). The port answer is
  `scene_assembly::build_hybrid_pack_mesh` (`world_map_pack_hybrid_real.rs`,
  `world_map_pack_untextured_real.rs`).
- **The monster bestiary** (`site/_content/monsters.html`) keeps its own lit program on purpose.
  It is a viewer aid, like the asset-viewer's `MESH_SHADER_SRC`.
