# Host drift: tier 7, render kernels

Part of [host drift](../host-drift.md): the render-kernel rules, their kinds, `blocked_on` and `exempt`.

`RENDER_KERNEL_RULES` in
[`rows/render_kernels.py`](../../../scripts/ci/ui_host_drift/rows/render_kernels.py).

This tier finds a draw list that two surfaces assemble when only one of them calls the function
that makes it correct. The other tiers measure a UI screen, a constant, a simulation call site, a
trait hook or a keyboard table, and do not ask that. The defects behind it:

| what shipped | who missed it |
|---|---|
| coplanar draw lifts never computed | browser play page |
| hand-rolled white vertex streams | Muscle Dome's three bodies |
| synthetic Lambert on both shader paths | every site 3D page |
| ground heightfield left out of the coplanar soup | every host |
| occlusion-fade radius staged at a different value | browser play page |

The last is covered by tier 2 and the other four by this tier. None of them shows in a diff,
because the surfaces are in different files.

<a id="why-this-is-not-another-sim_pairs-row"></a>

## Difference from `SIM_PAIRS`

A tier-3 row names two function bodies by hand, so it does not see a third surface that builds the
same draw list. The project has five render surfaces:

| surface | assembles |
|---|---|
| native `play-window` | `window/field_render/` + `window/geometry.rs` |
| browser play page | `play.rs` |
| browser field-scene viewer | `field_scene.rs` (+ `scene_geom.rs` for the world map) |
| browser dance-hall venue | `dance_presentation.rs` |
| browser fishing venue | `fishing_scene_web.rs` |

The last two resolve `EnvDraw`s and env-pack meshes in the same way as the first three. This tier
therefore derives its surfaces: it reads every non-test source under the render roots, and a new
surface is included automatically.

The roots have to name where the surfaces are. They are the whole `engine-shell/src`
(the native window is in the library's `src/window`, so `HeadlessPlayWindow` can import
it), and `engine-world-views` and `engine-screens`, which contain the single assemblers.
If a surface moves out of its root, every rule still passes but counts only the
remaining ones. Check a rule's surface count when it drops: `1` in the shared crate is
the [single-assembler](#the-version-of-this-tier-that-needs-no-rule) form, and `0` means
that the rule points at a directory that no longer contains its draw list.

<a id="the-two-rule-kinds"></a>

## Rule kinds

| kind | assertion |
|---|---|
| `requires` | a file whose comment-stripped source matches `trigger` must also match every `requires` pattern |
| `forbids` | a file matching `trigger` may not match `forbids` inside any 3-line window |

The 3-line window exists because these calls are often split over lines (`self.flat` / newline /
`.extend(...)`). Comments are stripped first in both languages, as in tier 1, so a doc comment
that names `coplanar_draw_offsets` does not count as a call.

## Rules on the surface today

| kernel | rule |
|---|---|
| cross-draw coplanar lifts | resolving `EnvDraw`s requires `draw_plane_summaries` + `coplanar_draw_offsets`; exempt: the native bake-key enumeration (`prop_animation.rs`), which draws nothing |
| walk-ground heightfield sink | emitting the heightfield's vertices requires `GROUND_SINK` |
| packet-colour stream fill | a packet-colour stream may not be filled with white |
| placement tilt composition | reading `placement_rot_y` requires `rot_x` + `rot_z` |
| shared value layout -> shared quad emitter | resolving `battle_value_readout` requires `battle_numerals` + one of its prim builders, or the shared emitter `value_readout_prims` |
| world-map markers through the shared quad kernel | reading the marker seams (`world_map_entity_markers` / `world_map_player_marker`) or `marker_quads` requires `marker_quads` + `world_map_marker_prim` |
| field attached lights through the shared prim kernel | reading `field_light_draws` requires `light_pool_prims` |
| retained field ground pass gated off in battle | a file that both uploads a field ground (`uploadGround`) and drives a battle frame (`play_battle_active`) requires `setGroundEnable(false)` |

The ground-pass rule covers a retained pass, which no draw list shows. The WebGL renderer draws
`uploadGround`'s mesh inside `renderAssembled` before the placements, so it is painted even when
every battle draw is filtered out. The rule's trigger is an `\A`-anchored lookahead over both
halves (the uploader and the battle driver), so that one scan decides it; an unanchored form would
scan the file again from every position.

<a id="the-heightfield-rule-triggers-on-the-emitter-not-the-type"></a>

### Heightfield rule

The trigger is the vertex walk (`for p in &hf.positions`, `.clone()`), which only a surface that
draws the ground contains. Matching on `WalkHeightfield` / `walk_heightfield` would also report
files that only pass the struct on.

<a id="the-white-fill-rule-is-a-prohibition-because-there-is-no-legal-case"></a>

### White-fill rule

The shader reads `a_flat_rgba` as `texel * rgb * 255/128`, so a stream filled with white gives
`texel * 2`. The correct fill for geometry with no colour word is `MODULATION_NEUTRAL` (`0x80`).
The fourth byte is a flag and is `255` on every textured vertex, so the rule accepts
`[c[0], c[1], c[2], 255]` and rejects `[255u8; 4]`; the control tests cover both.

<a id="a-retired-rule-is-worth-one-line-the-fade-quad"></a>

### Retired rule for the fade quad

No rule covers the intro fade ramp, because the whole transition, fade included, has one assembler
(`engine-ui`'s `battle_intro`, ticked by both hosts). See
[below](#the-version-of-this-tier-that-needs-no-rule).

<a id="a-shared-layout-is-not-a-shared-draw"></a>

### Shared layouts

The battle damage numerals and the `N HIT` / `TOTAL` counter take their layout from one function
(`engine-battle-vm::battle_value_readout`) on both hosts. The layout does not say what the cells
are drawn from: one host could sample retail's 24x24 cells out of VRAM while the other draws the
same digits in the dialog font. The rule therefore requires a surface that resolves the layout to
also use `engine-ui::battle_numerals` and one of its prim builders, so that the font is only a
fallback until the atlas is loaded.

<a id="the-tilt-rule-earns-its-place-on-measured-data-not-on-plausibility"></a>

### Tilt rule

Over 49 field
scenes, 94 of 1667 placements carry a real X/Z tilt, and `juui1` tilts all nine
of its by a quarter turn about X.

## `blocked_on` and `exempt`

`blocked_on` marks a known divergence that is being fixed elsewhere. It is checked like a waiver:
an entry fails when its file no longer has the divergence, and when its file no longer builds that
draw list.

`exempt` says that the rule does not apply to a file, and the reason must come from the data. The
two current ones are the world-map walk placements, whose records have `rot_x = rot_z = 0` across
the retail corpus, so a path that reads only the yaw is correct there.

<a id="what-tier-7-does-not-prove"></a>

## Limits of tier 7

The tier asks whether a file that assembles a draw list names the function. It does not check the
arguments, the order, or whether the call runs: a host can call `coplanar_draw_offsets` and ignore
the result and still pass. It also cannot check a function that has no rule.

<a id="the-version-of-this-tier-that-needs-no-rule"></a>

## Deriving the rules

A rule is needed only when two surfaces each assemble the list. Where the surfaces are the same
screen, it is better to have one assembler.

The pause menu works that way. Two assemblies can differ in ordering and choice (which painter
draws a title tab, whether a confirm frames before or after the screen's window set), and a
`requires` rule cannot express that.

Its assembly is in `engine-ui::pause_menu`, and each host resolves its own rects and projects its
own model into the shared view structs. Two `CONSTANT_PAIRS` rows were no longer needed as a
result (see [tier 2](tiers-1-6.md#a-deleted-pair-is-not-always-lost-coverage)), and the
composition can be tested from `engine-ui/tests/pause_menu_compose.rs`, which could not import it
from a binary's private module.

The dance hall is similar: while a dance runs, `window/minigames.rs` draws the venue in place of
the walked-in scene. Both hosts take the draw list, the coplanar lifts, the VRAM (face stamps and
HUD page included) and the camera from `engine-minigame-scenes::dance_venue::DanceVenue::build`,
so only the mesh build and the instance transform are per host.

One assembler is possible only when the surfaces are the same screen with the same model. The five
render surfaces above are not: the dance hall and the fishing venue build geometry specific to the
venue. There the rules are still needed.
