# Renderer: the camera-occlusion fade

Part of [the renderer](../renderer.md): the see-through walls knob.

Retail keeps the player visible with authored camera placement. The port's one field
follow camera regularly puts walls, roofs and cliff faces between the lens and the
player. `Renderer::set_occlusion_fade` therefore dissolves the scene fragments that
would hide the character, using a screen-door dither. The renderer default is
**off, and off is retail** (pixel-identical); both play hosts turn it on by default.

The fade has three parts: a per-frame **visibility gate** deciding whether to
fade at all, a per-frame **mesh set** naming the draws that may dissolve, and
a per-fragment rule deciding which of their pixels do.

**The visibility gate** (`legaia_engine_scene::field_occlusion`) is one kernel: the
native window calls it directly, the play page through the wasm export
`field_player_occluded`. `FieldOccluders::fully_occluded` ray-casts a 5-point body cross
(centre, head, hips, both shoulders) from the camera eye to the character against the
scene's **static occluder set**, in retail Y-down world coordinates. The fade starts
only when **every** sample is blocked, so geometry merely near the eye-player corridor
never dithers while the player is plainly on screen.

- The occluder set is built per scene load from the resolved terrain +
  placement draw lists. It excludes everything that draws see-through:
  semi-transparent (ABE) prims (the `keikoku` canyon's mist veils), prims
  dropped by the VRAM-coverage filter, and prims below the
  `OCCLUDER_MIN_OPACITY` texel floor (cutout foliage, grates, tile skirts).
  Animated draws join the set at their rest pose but never arm the gate.
- The ray-cast is **one-sided**. The field pass culls back faces
  (`camera_frame::nclip_cull_mode`; a double-sided prim is a pair of opposed copies), so
  a triangle counts only when the eye is on its drawn side, `-cross(e1, e2)` of the
  emitted winding. A triangle seen from behind is not drawn and hides nothing. With the
  follow camera orbited out past `town01`'s sky panels the eye looks at their culled
  backs, and when they were counted double-sided they started the fade over a character
  in plain view.
- The native eye is the follow camera's analytic position
  (`field_follow_camera_eye`, the exact inverse of the camera composition);
  the web passes its orbit camera's `_eye()` with the draw-frame Y negated.
- The verdict drives an eased **strength ramp** (`field_occlusion::FadeRamp`:
  a quarter of the gap per frame, snapped and unstaged inside `0.01`), so the
  screen-door dissolves in and out.
- Two disc-gated tests pin these rules: `keikoku_corridor_walk_does_not_arm_the_gate`
  the mist veils, and `town01_sky_panels_seen_from_behind_do_not_arm_the_gate` the sky
  panels.

**The mesh set** (`FieldOccluders::occluding_draws_where`, the same kernel on both
hosts). When all samples are blocked, the kernel also returns every static draw with a
triangle on one of the five eye-to-body segments (`field_occlusion::FadeDraws`). Each is
keyed by its list (terrain or placements) and object-grid cell, the key each host's own
baked draw lists keep, plus its object key for posed props. Only those draws may
dissolve. The hosts stage every other environment draw, the walk ground included, as
**solid** (`Renderer::set_occlusion_fade_draws` to the `OCCL_WORD_ENV_SOLID` word on
`flags[2]`; the page's `u_occl_allow == 2`).

The circle and the depth test cannot make this distinction on their own: a cliff beside
the character projects inside the circle and is nearer the lens than the character,
exactly as the wall in front is. The set follows the strength ramp (`FadeFrame`): it
stays while the fade eases out and empties at zero. The set also has the size of the
hole each draw opens ([below](#two-hole-sizes)).
`town01_cliff_seat_fades_only_the_draws_that_hide_the_character` (disc) and
`only_the_walls_between_the_eye_and_the_player_may_fade` pin it.

**When the fade is active** (`legaia_engine_screens::field_occlusion::host_fade_arming`,
both hosts). The fade is a field free-roam feature. It is off with the host's toggle,
under a boot, pause or menu-runtime screen, a name-entry prompt or a debug viewpoint,
and outside field mode, where the ramp resets.

It is also off while a **script owns the camera** (`World::script_holds_camera`). The
test is the player's engaged bit, as retail's field tick reads it: `FUN_801D1344` tests
`+0x10 & 0x80000` at `0x801D1694` and runs the pad controller and the free-roam follow
tail (`0x801D17DC`) only while it is clear. For as long as a record engages the player,
the shot therefore belongs to the record. That includes the gaps between its op-`0x45`
shots and an APPLY's ease back, where nothing is staged. The modal timeline counts once
it has taken a slice, as the camera ease reads the bit, so a stand-and-press walk-on
record that re-spawns and ends inside one slice keeps the fade along its band. A plain
talk keeps the follow framing and the fade unless it stages a shot of its own.

`town01`'s measuring scene (`P2[5]`) shows why the test uses the engaged bit and not the
cutscene state. Vahn's front door (`P0[29]`, `44 5E`) spawns it as a concurrent record,
so the modal-timeline cutscene code never takes the frame and its shots reach the screen
through the follow camera. Its walk-in (`C7 F8 ..` legs under the `45 07 ..` shot at
`+0x471`) puts the entrance hallway's wall between Vahn and the lens, and without this
test the hallway dissolves there. While a script controls the player the gate does not
run, and the ramp eases out from its current value, a quarter of the gap per frame. When
the script releases the player the ramp eases back in if the gate finds him hidden.
`town01_measuring_beat_never_dissolves_the_hallway` (disc-gated, the page's runtime)
walks into the door and pins it.

**The per-fragment rule** (`occl_keep` in the scene-lights WGSL layer; CPU
mirror and tunables in `crates/engine-render/src/occlusion_fade.rs`). A
fragment fades only when all four hold:

- **Its draw is in the mesh set.** The host stages a per-frame draw watermark
  (`Renderer::set_occlusion_env_draws` to `MeshUniforms.flags[2]`) splitting the scene
  lists into environment (terrain, placements, posed props) and actors (the player and
  NPCs, which never fade). Of the environment only the mesh set's draws fade.
- **It is nearer the camera than the player** by more than the depth margin
  (16 view units, enough to shield the floor tier and coplanar decals at the
  focus depth). Because actors are exempt per draw, an occluder hugging the
  character still opens, and stacked occluders open together since the Bayer
  pattern is screen-aligned.
- **It lies within the fade circle** around the player's projected centre,
  or within the small share of it a mesh with ground in it opens.
- **It lies above the player's feet** on screen.

## The feet-line rule

The host stages a second point: the floor under the character
(`field_occlusion::player_feet`, the floor-tier sample lowered half a character height).
The screen vector from the projected feet to the projected centre is the character's up
axis on screen (`occlusion_fade::lift_axis`, JS twin `occlLiftAxis`), so a rolled camera
or the page's mirrored screen X needs no special case. A fragment's fade is scaled by
its position along that axis (`lift_factor`): zero at and below the feet line, full from
`OCCL_LIFT_FEATHER_FRAC` (0.5, about knee height).

A ray from the lens through a fragment below the line meets the player's depth under
their feet, so the fragment cannot be hiding them. Fading it would open a black band
from the feet to the bottom of the circle, since nothing is modelled under a floor tile
or inside a rock. The cost is that the shins of a character behind a wall stay partly
hidden by it.
`flat_floor_in_front_of_the_player_never_fades` and
`wall_between_camera_and_player_still_fades` pin both halves against a real
perspective camera at several pitches.

**The circle is sized in world units** (`OCCL_RADIUS_WORLD` = 625, about five character
heights) and projected to pixels per frame at the focus's own view depth
(`occlusion_fade::radius_px`, JS twin `occlRadiusPx`). The hole therefore covers the
same share of the character at every camera distance, about 4.8x the character's
on-screen height across the play page's zoom range. A fraction of the viewport does not
change with zoom, so it could not suit both a near and a far camera.

The projection needs the frame camera's vertical scale `P[1][1]`, which each host
recovers from the view-projection it already has: `view_proj = P * V` with `V` rigid, so
the length of the product's second row is the scale (`view_proj_scale_y` /
`occlProjScaleY`). The radius clamps (`OCCL_RADIUS_MIN_FRAC` 0.04,
`OCCL_RADIUS_MAX_FRAC` 2.25 of the viewport height) are guards on that `1/z`, not
tuning; the upper one is far above the tightest play-page zoom (about 1.43) so it never
caps the close-up hole.

## Two hole sizes

A mesh is often more than a wall: a cliff's draw includes its face, its lip and the
grass on top, and a house's includes its roof. The occluder build therefore classes each
draw by how much of its drawn area faces up (`field_occlusion::FadeHole`):

| Draw | Hole |
|---|---|
| At most 5% of its area faces up (`FLAT_SHARE`) | `Wide`: the whole circle, so what the character walks toward shows too |
| More than that: ground, a ledge or a roof | `Body`: `OCCL_BODY_FRAC` (0.22) of the circle, the character and a rim |

The wide circle in a cliff would dissolve the grass with it, and under field grass
nothing is modelled but the flat untextured tiles of the ground sweep. The way down to
the Genesis tree in `town01` is an example: the pit's rim is one draw with the lip that
hides the character, and the wide circle turned the rim into brown rectangles. When
several draws share a key, the smaller hole is used. The size is passed in the per-draw
word (`OCCL_WORD_ENV_FADE_BODY` on `flags[2]`, `u_occl_allow == 3` on the page).

`occlusion_fade_sweep_disc` places the player on the floor of a dozen towns and dungeons
and samples the picture with eye rays. At every position where the fade starts, at least
half of the hidden character is uncovered and no more than a trace of up-facing ground
dissolves outside the small hole.

**The fade is a screen-door discard** against a 4x4 Bayer threshold (`occl_bayer` in the
shader prelude). Keep probability ramps from 1.0 at the circle's rim down to 0.25 at the
centre over a feather band, then blends toward the identity by the gate's strength.
Discarding in the opaque pass (and identically in the semi-blend entries) needs no new
pipelines, blend state or CPU sorting, and depth writes stay intact. The focus and
strength are in the per-frame group-2 scene uniform (`SceneLightsUniform`); the
single-mesh pipelines compile a `return 1.0` stub. No draw is ever culled, so a
neighbouring object cannot blink out.

## Staging

The host stages the focus (`Renderer::set_occlusion_focus`) in field free-roam only: the
player's floor tier lifted half a character height. It clears the focus for cutscenes
(where hiding the player is the scene's own choice), battle, world map and the boot UI,
under the conditions above (`field_occlusion::host_fade_arming`; a VR first-person eye
also turns the fade off). For a scripted shot or a script controlling the player the
function returns `ScriptHeld`, which skips the visibility gate and eases the ramp out.

<a id="the-browser-play-page-ships-the-same-fade"></a>

## Browser play page

`occl_keep` / `occl_bayer`
have GLSL twins in `site/js/webgl-shaders.js` (tunables mirrored at the top
of that file, in lockstep with `occlusion_fade.rs`), staged through
`TmdRenderer.setOcclusionFocus(world_pos, strength, feet_pos)` with strength
and both points from the engine's `play_occlusion_fade` export.
`renderAssembled` projects the focus with the view-projection it builds for
the scene draws, and the per-draw word is in the `u_occl_allow` uniform:
`0` on the player / NPC placements (`noOccl`), `2` on environment outside
this frame's mesh set (`occlSolid`, from the engine's
`field_occlusion_fade_draws` mask), `3` on a draw that opens the small hole
(`occlBody`), `1` on the rest. The other WebGL pages
never stage a focus.
