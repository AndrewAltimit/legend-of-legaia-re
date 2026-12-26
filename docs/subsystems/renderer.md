# Renderer (Legaia TMD)

How the game turns its 3D meshes into GPU packets, and how the port draws the
same frame. Retail Legaia transforms each primitive on the GTE (the
PlayStation's geometry coprocessor), sorts the resulting packets into an
ordering table, and lets the GPU rasterise them back to front with no depth
buffer. The port walks the same primitives out of the same TMD meshes and
draws them through wgpu (native) or WebGL2 (browser) against an emulated VRAM
page. This page covers the geometry half - dispatch, transform, ordering,
culling, the port's render passes and knobs. How a pixel gets its colour is
[`shading.md`](shading.md).

<a id="at-a-glance"></a>

## Summary

Retail geometry is drawn by the per-primitive dispatcher `FUN_80043390`. The
table-driven renderer `FUN_8002735C` (60 GTE ops, descriptor table
`DAT_8007326C`) and its sibling `FUN_80029888` run only when the drawn actor's
`+0x42` / `+0x7A` is set, which only scripted scenes do
([primitive handlers](#which-mesh-leaf-a-frame-actually-enters)).

Shading follows retail by default. Nearly every primitive draws its TMD's baked
colour word through the GTE depth cue, with no light source. The exception is
the light-source rows (TMD group flags `0x10..=0x17`), which the dispatcher
sends to its `NCCS` / `NCCT` handlers and which shade through the GTE light. The
port does both on both hosts ([Lighting](#lighting)).

Rasterisation does not follow retail by default. `Renderer::set_psx_mode` turns
on the following:

- the retail vertex snap (truncated onto the 320×240 grid, with its scanline texel row);
- the GTE's [register limits](renderer/limits.md#the-gtes-register-limits) and [whole units](renderer/limits.md#whole-units-inside-the-limits);
- the GPU's [integer interpolation](renderer-port/gpu-rules.md#the-gpus-own-interpolation);
- each field and battle primitive's draw at its ordering-table link;
- 15-bit dither and the GPU's 5-bit blend arithmetic.

Affine UVs are unconditional, as in retail ([knobs](#rendering-knobs-what-is-faithful-what-is-a-choice)).
None of these settings affects the simulation.

The port adds no frustum cull, draw distance or LOD. It drops only what retail
drops: cells outside the visible tile window at retail's framing, culled actors,
and the per-primitive rejects. The clip volume holds the whole scene
(`SCENE_FAR`) ([culling](#no-distance-culling-every-loaded-body-is-drawn)).

Retail has no depth buffer and the port has one, so a small set of shared
kernels resolves the coplanar surfaces that retail orders by drawing back to
front ([coplanar surfaces](#coplanar-surfaces-retails-ordering-model-the-ports-depth-policy)).

The enhancements (enhanced lighting, the camera-occlusion fade, volumetric
ground fog) are applied on top of this, and each is pixel-identical to the
faithful render when off.

### The retail frame

```mermaid
flowchart TD
    A["Frame begin<br/>FUN_80016B6C: DRAWENV, dither bit"] --> B["View build FUN_800172C0<br/>light matrix, camera matrix, TR"]
    B --> C["Actor walk<br/>8001ADA4 / 8001B964 / 80048A08"]
    B --> D["Field cell passes, PROT 0900<br/>ground, decoration, static objects"]
    C --> E{"Per-actor gate<br/>+0x42 / +0x7A"}
    E -- "usual" --> F["Per-prim dispatch FUN_80043390<br/>kind = flags >> 1, alpha bank"]
    E -- "raised" --> G["Table renderers<br/>8002735C / 80029888"]
    D --> F
    F --> H["GTE per prim<br/>RTPT, NCLIP, AVSZ, colour op"]
    G --> H
    D --> I["Ground emitter<br/>POLY_FT4 per cell"]
    H --> J["Ordering table<br/>bucket by mean Z"]
    I --> J
    K["2D and HUD emitters<br/>screen-space packets"] --> J
    J --> L["DrawOTag<br/>far bucket first"]
    L --> M["GPU rasteriser<br/>texel, CLUT, modulate, blend, dither"]
```

### The port's frame

```mermaid
flowchart TD
    A["Disc: TMD + TIM"] --> B["legaia_tmd::legaia_prims<br/>primitive walk"]
    B --> C["Mesh builders<br/>VramMesh + ColorMesh, baked colours"]
    A --> D["SceneResources::build_targeted<br/>1024x512 VRAM page"]
    C --> E["Host draw-list assembly<br/>placements, terrain, actors, culls, coplanar lifts"]
    E --> F["Opaque scene pass<br/>CLUT decode, modulate, depth cue"]
    D --> F
    F --> G["Semi-transparent pass<br/>per-prim far-to-near, 4 ABR modes"]
    G --> H["Enhancement passes<br/>fog bank, glow sprites"]
    H --> I["Screen-prim pass<br/>ordering-table order"]
    I --> J["UI and text, present"]
```

| Port piece | Crate |
|---|---|
| Primitive walk, mesh builders, coplanar passes | `crates/tmd` (`legaia_prims`, `mesh`) |
| wgpu renderer, VRAM page, shaders, blend / dither / occlusion kernels | `crates/engine-render` |
| wgpu-free kernels both hosts link: GTE math, `screen_prim`, `vram_capture`, `battle_intro`, `scene_lighting`, `prim_near_reject` | `crates/render-kernels` |
| Scene VRAM build, culls, lifts, per-frame draw plans | `crates/engine-core` and the kernel crates under it |
| Native draw-list assembly | `crates/engine-shell` (`window/`) |
| Browser draw-list assembly and WebGL shaders | `crates/web-play` (play and minigames pages), `crates/web-viewer` (viewer pages), `site/js/webgl-*.js` |

The topic pages under `docs/subsystems/renderer/`:

| Page | Covers |
|---|---|
| [Which mesh leaf a frame enters](renderer/mesh-leaf.md) | The mesh leaves, the `+0x42` writers and what a raised `+0x42` draws. |
| [The TMD dispatch tables](renderer/dispatch.md) | The per-mode descriptor table, the per-prim dispatch table and the per-primitive helpers. |
| [The tessellating quad leaf](renderer/tessellating-quad.md) | `FUN_80045BB4`, which splits a textured quad into sixteen triangles. |
| [The shatter renderer](renderer/shatter.md) | `FUN_80029888` and `FUN_80029DD8`, the screen shatter. |
| [Lighting](renderer/lighting.md) | What issues a colour op, the light-source rows, the baked colour word and depth cue, and the same shading in a `.glb`. |
| [Other emitters, probes and the TMD pointer table](renderer/other-emitters.md) | The other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table. |
| [The field ground pass](renderer/field-ground.md) | The two ground emitters, their buckets, the floor's depth test and the object-grid flags. |
| [The battle per-actor draw and the drop shadows](renderer/battle-actor.md) | Which bodies the battle per-actor draw reaches, rotted limbs, the ground shadow and the field drop shadow. |
| [The field view matrix](renderer/view-matrix.md) | Where `TR` comes from, the rotation's precision and camera-relative nodes. |
| [Frame setup and present](renderer/frame-setup.md) | The overworld curvature table, the battle backdrop builders and the 320x224 projection screen. |
| [VRAM emulation in the port](renderer/vram.md) | The targeted VRAM upload and the engine-side shared blocks. |
| [Captured frames, the screen-space pass and the grade](renderer/vram-passes.md) | Capturing a drawn frame, the screen-space ordering-table pass, the transition emitter, the texture window, the colour grade and colour space. |
| [Culling and near rejects](renderer/culling.md) | No distance culling, stub meshes, back-face culling and the near rejects. |
| [The GPU and GTE limits](renderer/limits.md) | The GPU polygon-size limit, whole units inside the limits and the GTE's register limits. |
| [Coplanar surfaces](renderer/coplanar.md) | Retail's ordering model and the port's depth policy for coplanar surfaces. |
| [The faithful knobs](renderer/knobs-faithful.md) | `set_psx_mode`, affine UV interpolation and `set_semi_blend`. |
| [Enhanced lighting](renderer/enhanced-lighting.md) | The enhanced lighting knob. |
| [The camera-occlusion fade](renderer/occlusion-fade.md) | The see-through walls knob. |
| [Volumetric ground fog](renderer/ground-fog.md) | The volumetric ground fog knob. |
| [The GTE math module](renderer/gte-math.md) | The port's GTE math, the retail libgte residue and the register-state emulator. |

<a id="which-mesh-leaf-a-frame-actually-enters"></a>

## Primitive handlers used in a frame

- [Renderer: which mesh leaf a frame enters](renderer/mesh-leaf.md) - the mesh leaves, the `+0x42` writers and what a raised `+0x42` draws.

## Per-mode descriptor table

- [Renderer: the TMD dispatch tables](renderer/dispatch.md) - the per-mode descriptor table, the per-prim dispatch table and the per-primitive helpers.

## Per-prim dispatch table (`FUN_80043390`)

- [Renderer: the TMD dispatch tables](renderer/dispatch.md) - the per-mode descriptor table, the per-prim dispatch table and the per-primitive helpers.

## Per-primitive TMD render helpers (`FUN_8002735C` family)

- [Renderer: the TMD dispatch tables](renderer/dispatch.md) - the per-mode descriptor table, the per-prim dispatch table and the per-primitive helpers.

<a id="the-shatter-renderer-fun_80029888--fun_80029dd8"></a>

## Shatter effect (`FUN_80029888` + `FUN_80029DD8`)

- [Renderer: the shatter renderer](renderer/shatter.md) - `FUN_80029888` and `FUN_80029DD8`, the screen shatter.

## Lighting

Retail draws each TMD primitive's baked colour word through the GTE depth cue with no light source; only the light-source rows (group flags `0x10..=0x17`) shade through the GTE light. An unbound colour attribute defaults to white, which reads as `texel * 255/128`: a missing colour stream looks too bright, not unlit.

- [Renderer: lighting](renderer/lighting.md) - what issues a colour op, the light-source rows, the baked colour word and depth cue, and the same shading in a `.glb`.

## Other SCUS-band emitters

- [Renderer: other emitters, probes and the TMD pointer table](renderer/other-emitters.md) - the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

<a id="the-field-ground-pass-two-emitters-one-gate"></a>

## The field ground pass

- [Renderer: the field ground pass](renderer/field-ground.md) - the two ground emitters, their buckets, the floor's depth test and the object-grid flags.

## The billboard projector (`FUN_800195A8`)

- [Renderer: other emitters, probes and the TMD pointer table](renderer/other-emitters.md) - the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

<a id="on-screen-probes-two-tests-that-are-not-the-same-test"></a>

## Visibility tests

- [Renderer: other emitters, probes and the TMD pointer table](renderer/other-emitters.md) - the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

## The battle per-actor draw

- [Renderer: the battle per-actor draw and the drop shadows](renderer/battle-actor.md) - which bodies the battle per-actor draw reaches, rotted limbs, the ground shadow and the field drop shadow.

## The field drop shadow (`FUN_8001C394`)

- [Renderer: the battle per-actor draw and the drop shadows](renderer/battle-actor.md) - which bodies the battle per-actor draw reaches, rotted limbs, the ground shadow and the field drop shadow.

<a id="the-field-view-matrix-where-tr-comes-from"></a>

## The field view matrix

- [Renderer: the field view matrix](renderer/view-matrix.md) - where `TR` comes from, the rotation's precision and camera-relative nodes.

## Frame setup + present

- [Renderer: frame setup and present](renderer/frame-setup.md) - the overworld curvature table, the battle backdrop builders and the 320x224 projection screen.

## 2D and HUD emitters

- [Renderer: other emitters, probes and the TMD pointer table](renderer/other-emitters.md) - the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

## TMD pointer table

- [Renderer: other emitters, probes and the TMD pointer table](renderer/other-emitters.md) - the other SCUS-band emitters, the billboard projector, the on-screen probes, the 2D and HUD emitters and the TMD pointer table.

## VRAM emulation in the engine port

Both hosts draw against an emulated 1024x512 VRAM page that the port uploads per scene and per effect.

- [Renderer: VRAM emulation in the port](renderer/vram.md) - the targeted VRAM upload and the engine-side shared blocks.
- [Renderer: captured frames, the screen-space pass and the grade](renderer/vram-passes.md) - capturing a drawn frame, the screen-space ordering-table pass, the transition emitter, the texture window, the colour grade and colour space.

<a id="no-distance-culling-every-loaded-body-is-drawn"></a>

## Culling

Every loaded body is drawn. Primitives are dropped only by back-face culling, the near
rejects and the GPU and GTE limits.

- [Renderer: culling and near rejects](renderer/culling.md) - no distance culling, stub meshes, back-face culling and the near rejects.
- [Renderer: the GPU and GTE limits](renderer/limits.md) - the GPU polygon-size limit, whole units inside the limits and the GTE's register limits.

<a id="coplanar-surfaces-retails-ordering-model-the-ports-depth-policy"></a>

## Coplanar surfaces

- [Renderer: coplanar surfaces](renderer/coplanar.md) - retail's ordering model and the port's depth policy for coplanar surfaces.

## Render kernels by surface

The port draws through **five** surfaces, and each assembles its own draw
list before a shader runs. The two minigame venues resolve `EnvDraw`s and
instance env-pack meshes exactly as the field hosts do.

| # | Surface | Draw-list assembly |
|---|---|---|
| 1 | native `play-window` | `engine-shell` `window/field_render.rs` + `window/geometry.rs` |
| 2 | browser play page | `web-play` `play.rs` + `play_battle_render.rs` |
| 3 | browser field-scene viewer | `web-viewer` `field_scene.rs`; `scene_geom.rs` for the world map |
| 4 | browser dance-hall venue | `web-minigames` `dance_presentation.rs` |
| 5 | browser fishing venue | `web-minigames` `fishing_scene_web.rs` |

A kernel can be wired into one surface and missed in another, and a diff does not show
it, because no single file covers two of the surfaces. Host-drift
[tier 7](../tooling/host-drift.md#tier-7---render-kernels-same-draw-list-same-kernel-every-surface)
is the check that finds this.

<a id="the-structural-split-what-a-browser-surface-can-share"></a>

### Kernels a browser surface can share

`engine-render` links wgpu, so neither `web-play` nor `web-viewer` can depend on it.
Every kernel that lives there - `psx_dither`, `psx_blend`, `dyn_light`, the shadow half
of `scene_lights`, `occlusion_fade` - is native-only as code, and the browser has a
second implementation of it in GLSL or JS. Kernels in `engine-core`, `engine-vm`,
`render-kernels` or `legaia-tmd` have one implementation that both hosts link, and tier
7 can pair them by name. For that reason `gte`, `vram_capture`, `billboard`,
`streak_pass`, `screen_prim` and the `battle_intro` emitter live in `render-kernels`.

The two halves of the render code are therefore checked differently. The draw-list half
is one shared kernel, and a script can check that each surface calls it. The fragment
half is the same rule written in two shading languages, and only a rendered frame from
each host compares those
([host-drift.md](../tooling/host-drift/decisions-field-render.md#the-two-hosts-do-not-share-a-shading-law)).

<a id="kernels-expressed-twice-by-intent"></a>

### Kernels implemented twice

Three differences between the hosts are deliberate:

- **`set_psx_mode`** (vertex snap + 15-bit dither) is opt-in and defaults off on both
  hosts; the page's "PlayStation pixel look" box drives its own GLSL version
  (`setPsxMode`).
- **`set_dynamic_lighting`**'s shadow maps are pixel-identical when off; the
  page draws its own (`setDynShadows`, the "Lamp shadows" box), and the rest
  of enhanced lighting reaches it through the shared `scene_lighting` kernel.
- **`LEGAIA_DIAG_*`** switches turn off parts of the renderer to isolate a fault, and
  are development tools. The
  [tier 6](../tooling/host-drift.md#tier-6---diagnostics-is-a-debug-draw-off-on-both-hosts)
  rule is only that a switch which adds something to the picture needs a default-off
  counterpart on the other host.

<a id="placement-rotation-is-three-angles-on-every-surface"></a>

### Placement rotation

A `.MAP` object record has three authored angles (`+0x08` pitch, `+0x0A` yaw, `+0x0C`
roll), and retail composes all three as `Rx * Ry * Rz` (`FUN_80026988`; the port's
pinned copy is `legaia_render_kernels::battle_intro::placement_rotation`, the browser's
is `placementModelEuler` in `site/js/webgl-math.js`).

When a script or its motion stream turns a placed object, the object draws with the same
table matrix built from its live angles: the case-5 draw rebuilds it from the actor's
`+0x24..+0x28` every frame (`FUN_8001ADA4`, `addiu a0,s0,0x24` / `jal 0x80026988` at
`0x8001AF04`). The port turns the spawn model by `R(live) * R(seed)^-1`, where both
matrices are the q3.12 table pair and the seed's is undone by its inverse
(`field_env::object_turn_matrix`). Turning with exact trigonometry put the corners up to
a pixel away from the GTE's: on `conc3_ceremony_mist_monsters_displayed` the Mist ring's
sheets left 595 differing pixels that way, and none on the table matrix.

The yaw-only builders (`placementModelScaled*`) take a **negated** yaw,
because their inline `Ry` is transposed and the two negations cancel. That
cancellation is specific to `Ry`: a tilted placement has to be handed a whole
model matrix.

Across 49 field scenes, **94 of 1667 placements have a nonzero `rot_x` or `rot_z`**, and
they are concentrated in a few scenes: `juui1` tilts all nine of its placements a
quarter turn about X, `vozz` 31 of 119, `jouina` 21 of 103, `koin3` 17 of 63.
Terrain-layer cells tilt more often than the placed layer: `retona` composes 56 tilted
draws against 3 tilted placements. A surface that reads only the yaw draws those scenes
wrongly.
<a id="rendering-knobs-what-is-faithful-what-is-a-choice"></a>

## Rendering knobs

Each rendering knob is either the faithful behaviour or a labelled choice; the faithful mode stays bit-identical with the choices off.

- [Renderer: the faithful knobs](renderer/knobs-faithful.md) - `set_psx_mode`, affine UV interpolation and `set_semi_blend`.
- [Renderer: enhanced lighting](renderer/enhanced-lighting.md) - the enhanced lighting knob.
- [Renderer: the camera-occlusion fade](renderer/occlusion-fade.md) - the see-through walls knob.
- [Renderer: volumetric ground fog](renderer/ground-fog.md) - the volumetric ground fog knob.

## GTE math module

- [Renderer: the GTE math module](renderer/gte-math.md) - the port's GTE math, the retail libgte residue and the register-state emulator.

## Stage geometry detector (signal only)

`crates/scene-formats/src/stage_geom.rs` detects a 12-byte fixed prefix
`00 F0 84 7F 01 F0 1F 00 00 F1 00 00` repeated at 20-byte stride. That prefix is the
standard primitive-group header of Legaia TMD group data when
`((flags >> 1) - 8) >> 1 == K` for the group type with a 20-byte stride, and it does not
mark stage geometry. The detector only hints that a buffer contains a TMD with
effect-style primitives; for geometry use the TMD parser (`crates/tmd::legaia_prims`).

## See also

[Shading and palettes](shading.md) (the whole pixel colour chain) ·
[Legaia TMD](../formats/tmd.md) ·
[PSX TIM](../formats/tim.md) ·
[NPC palettes](../formats/npc-palette.md) ·
[World-overview viewer](world-overview-viewer.md) ·
[Engine: fidelity and enhancements](engine.md#fidelity-and-enhancements) ·
[Host drift](../tooling/host-drift.md)
