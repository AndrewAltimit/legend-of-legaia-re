# Cutscene: the op 0x4C 0x12 tint, the effect colour and the sepia grade

Part of [cutscenes](../cutscene.md): the tint, op `0x34` sub-0's effect colour, the measured beat and the gold prologue grade.

<a id="the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0"></a>
## Tint and effect colour

Two script ops change colour over time in a cutscene. They drive different things:

| Op | What it drives | Neutral | Who reads it |
|---|---|---|---|
| `4C 12 r g b ramp_lo ramp_hi` | the tint bytes `DAT_8007BCB8/B9/BA` | `0x80` | only the fog particle update - **not a screen fade** |
| `34 op0 r g b ramp_lo ramp_hi` (sub-0) | a colour-tween actor that pushes one full-screen semi-transparent quad per frame | `0xFF` | the GPU, through `FUN_80024EE4` |

**Op `0x4C 0x12`** (7 bytes) sets the tint, optionally ramped over `LE_u16(ramp)` frames by the
slot-job spawner `FUN_8003C5F0`. Every field scene's `P1[0]` entry script carries the arrival
arm of the `0x52F`/`0x530`/`0x531` handshake (see
[`script-vm/flag-actor-lists.md`](../script-vm/flag-actor-lists.md#the-0x5270x531-scene-transition-scratch-band)) -
`4C 12 00 00 00 00 00` (instant) then `4C 12 80 80 80 44 00` (ramp to neutral over 68 frames) -
and the departure arm ramps it to `0` over 46.

Only the fog reads the tint, so the arrival ramp fades the fog in and the frame is not multiplied
by it. A disc-wide reference scan (`find-gp-relative-refs.py --va` over SCUS, every based overlay
and every PROT entry) finds one reader of the three bytes: the fog particle update `FUN_8003F3FC`
(`lbu 0x9A0(gp)` at `0x8003F558`, `0x8003F588`, `0x8003F5B8`), which folds it into each sheet's
colour. Every other site is the op's own store / ramp start (`0x801E0CF0..0x801E0D58`) or a reset
(`FUN_8003AEB0`, `FUN_801D6704`). The `retona_field_card_boot` state agrees: caught mid-arrival
with the word at `27`, its frame shows the cave at full brightness and only the fog sheets dim.
Neither host multiplies the frame by the tint.

Engine model: [`fade::SceneTintRamp`](../../../crates/engine-system/src/fade.rs) (normalized,
`1.0` = neutral) in `World::presentation.tint`, stepped per `World::tick`, read by
`World::fog_render_step` (and by the non-retail volumetric fog, so the two fade together). It
persists across scene changes. New Game arms the handshake (`World::begin_new_game` sets sysflag
`0x52F`), and the engine runs the entry script's load-frame slice at prologue entry
(`World::pre_run_entry_script`).

**Op `0x34` sub-0** (7 bytes; the arm at `0x801E1FB0` inside `FUN_801DE840` is a Ghidra-promoted
intra-function label, not a separate function) ramps the effect colour toward the operand RGB over
the trailing word's frame count. The opening timeline drives it in the crawl gaps:
`34 05 00 00 00 D2 00`, `34 01 FF FF FF 00 00`, `34 01 FF FF FF 78 00` (up over 120 frames). The
timeline's first op (`34 05 FF FF FF 00 00`, instant neutral) is a colour *reset*, not a white
flash.

An **all-zero target clears the effect** rather than ramping to black
([below](#the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors)) - consistent with the
retail cold-boot capture, which holds the lit villager tableau across the span of the timeline's
`34 01 00 00 00 28 00` → `34 05 FF FF FF 5A 00` pair.

Engine model: a pool colour tween per spawn (`World::spawn_colour_tween`, stepped by
`World::tick_handler_actors`), read back as this frame's `World::screen_tint_pushes` and kept
out of `scene_screen_tint`. Disc-gated `opening_fade_from_black` pins it against the real
`opdeene` bytecode, and `field_screen_effect_op34` pins the template and the push beats against
the capture below.

<a id="what-the-beat-looks-like-measured"></a>
### Measured fade

An entry fade is one tween that pushes a grey quad every step until it reaches neutral. A live
capture of one retail beat - an overworld state walked through a town portal, so the destination
scene's entry fade-from-black runs - with breakpoints on the spawner, the per-frame step and the
draw ([`autorun_w1a_tint_beat.lua`](../../../scripts/pcsx-redux/autorun_w1a_tint_beat.lua)):

- The spawn is the op `0x34` sub-0 arm. `FUN_801DE2B0` is entered once in the beat with
  `ra = 0x801DFEF0`, the instruction after the second of the two `jal 0x801DE2B0` sites inside
  `FUN_801DE840`. Its 13-halfword template reads `kind = 2`, `duration = 57`, start RGB
  `(0, 0, 0)`, end RGB `(255, 255, 255)`, `delay = 0`, `hold = 0xFFFF`: fade **up from black over
  fifty-seven frames, then hold**.
- The step runs on one actor. `FUN_801DDC20` is entered with the same `a0` every time, its clock
  climbing by one per vsync (the breakpoint fires every third vsync with a frame delta of three)
  from `0` to `57`, where it stays - `delay + duration`, then the hold-forever sentinel. The
  actor's selectors read `+0xD2 = 2` (blend) and `+0xD6 = 0` (kind) throughout.
- The visible result is the push. `FUN_80024EE4` is called once per step with `a0 = 0` (the
  ordering-table bucket), `a1 = 2` (the ABR equation) and a grey packed colour climbing
  `0x000000 -> 0x0D0D0D -> 0x1A1A1A -> ... -> 0xFFFFFF` in steps near `13`, reaching neutral at
  the frame the clock reaches `57` and repeating neutral while the tween holds. Walking back out
  of the scene runs the mirror envelope with `a0 = 1`, the packed colour falling from `0xE5E5E5`
  toward black in steps near `17`.
- The global tint is not involved. `DAT_8007BCB8/B9/BA` reads neutral `0x80` on every vsync of the
  capture.

The beat is a `(a0, a1, packed)` triple per frame, which is the shape of the port's
[`ScreenTintPush`](../../../crates/engine-field/src/actor_colour_tween.rs) triples emitted by
[`step_colour_tween`]. Both arguments are live selectors, not constants a scalar fade factor
could stand in for.

<a id="what-the-three-arguments-are-and-what-draws-them"></a>
#### Push arguments

`FUN_80024EE4` builds **one** primitive pair: a semi-transparent `POLY_F4` (`GP0 0x2B`) over the
scratchpad display rect (`0x80024F68..0x80024F98`), plus the `GP0(0xE1)` draw-mode packet that
precedes it.

| arg | actor field | what it is |
|---|---|---|
| `a0` | `+0xD6` | the **ordering-table bucket**; floored at `0` (`bgez s1`, `0x80024F00`), capped at `OT_len - 1`, then `AddPrim(OT + a0*4, ..)` twice |
| `a1` | `+0xD2` | the **ABR equation**: `(a1 << 5) \| 0xE` is the draw-mode word, whose bits 5..6 are the semi-transparency mode. `2` = `B - F` (darken), `1` = `B + F` (brighten) |
| `a2` | packed tween colour | a **GP0 colour word** - red in bits 0..7 - masked to 24 bits under the `0x2B` command byte at `0x80024F54` |

The port names `a0` `ScreenTintPush::kind`, after the spawner argument it arrives on; it is the
OT bucket, not a quad family.

Both hosts composite the frame's pushes through one emitter - `World::screen_tint_push_args`
into `legaia_render_kernels::screen_prim::screen_effect_push_prims`, which applies the floor, the
two-bit mask and the red/blue swap. The page-side consumer is pinned by
`crates/web-play/tests/screen_effect_page_prims.rs` (the `town0e` entry script issues the
instruction), the native call site by the `SIM_PAIRS` row in
`scripts/ci/check-ui-host-drift.py`.

<a id="a-push-in-front-of-the-text-or-behind-it"></a>
#### Draw order against text

The bucket decides whether a wash dims the text drawn over the scene. Every MES glyph - the
opening crawl included - is linked at `*(0x1F8003F4) + 4`, bucket `1` (`FUN_80036888`,
`0x80036B88..0x80036B98`; the roller `FUN_80037174` adds its clip-window packets at the same
`+4`). The table is cleared with `ClearOTagR` and drawn from its last entry, so bucket `0` draws
after the glyphs.

| Push kind | Sub-op condition | Effect on text |
|---|---|---|
| `0` | `op0 & 4` and not `op0 & 2` (e.g. `34 05`) | washes the crawl with the scene |
| `2`, `8` | `34 01`; `op0 & 2` | draws under the text, which stays at full strength |

A push sharing bucket `1` with the glyphs would be ordered by `AddPrim` sequence, which no
capture has read; the port keeps it under the text.

Both hosts split on that one predicate (`screen_prim::screen_effect_push_prims_split`). The
native window draws the under-text half beneath its overlay text and the other half above it.
The browser play page draws the under-text half in its GL pass, then composites its 2D overlay
canvas into the GL frame and draws the over-text half on top, the window's order. Its older
fallback, washing the canvas's own pixels (`play_text_layer_washes_json`, the PSX ABR equations of
`screen_prim::wash_channel`), runs only on a frame whose over half the GL pass cannot draw: run
beside the composite, it washed the text twice.

<a id="the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors"></a>
#### Spawn arm

One op `0x34` sub-0 does up to two spawns, and its sub-op byte carries both selectors
(`0x801DFCD4..0x801DFEF8` in the field overlay):

1. If `_DAT_8007B62C` names a live effect actor, retire it (`+0x10 |= 8`) and spawn a
   **walk-out** whose start RGB is the *previous* target (`_DAT_8007BCCD/CE/CF`, read before
   they are overwritten), end RGB black, and hold **1** - one frame, then it retires itself.
2. Recompute the two selectors from the sub-op byte: the template's `+0x00` blend word
   (`_DAT_8007BCE0`) is `(op0 & 1) != 0 ? 2 : 1`, and the spawner's `a1` push kind
   (`_DAT_8007BCCC`) is `8` when `op0 & 2`, else `0` when `op0 & 4`, else `2`. Latch the operand
   RGB as the new target.
3. An **all-zero target clears the effect**: retail stores zero into `_DAT_8007B62C` and leaves
   without spawning. It is not a ramp to black.
4. Otherwise spawn the **walk-in**, black up to the target, hold `-1`.

The duration is changed in one case. A pure-white target under blend `2` loses an eighth
(`sra v0,s1,3` / `subu s1,s1,v0` at `0x801DFE60`), so the captured template reads `57` where the
instruction's own word is `0x41`.

[`step_colour_tween`]: ../../crates/engine-field/src/actor_colour_tween.rs

<a id="full-scene-sepia-grade-the-gold-prologue-look"></a>
## Sepia grade of the prologue

The prologue legs of the opening render in a **persistent warm gold monochrome**: every 3D surface
is tinted gold while the white narration text stays white. The grade persists across `opdeene` /
`opstati` / `opurud` and drops for the full-colour `map01` fly-in and `town01`. (cold-boot pixel
capture).

It has two halves, both applied to **loaded assets** rather than per frame:

| Half | What is rewritten | Law | Status |
|---|---|---|---|
| Textures | the CLUT rects `(0, 473, 320, 2)` and `(0, 476, 320, 34)` | `L = max(r,g,b)` → `(L, (L*247) >> 8, L >> 1)`, by four CLUT-cell cyclers | disc data + capture |
| Baked vertex colours | the colour words of every resident TMD | the `4C E6` HSV pair below | disassembly + capture |

<a id="the-clut-law"></a>
### CLUT rewrite

The textures turn gold because four parts rewrite the scene's palettes in VRAM. They are [mode-3
CLUT-cell cyclers](../field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh), records
10..13 of each prologue scene's effect-script bundle (extraction 0748 `opdeene`, 0753 `opstati`,
0763 `opurud`; no other scene carries them). Each sets its HSV adds with op `0x2B` and captures a
CLUT rect with op `0x2C`; the render tail `FUN_80019D50` re-uploads the capture through the HSV
pass on each tick until the part halts, into the packet buffer and out by `LoadImage`, and the
last upload stays in VRAM (in `opstati` and `opurud` the greyers upload on the scene's first
frames and the tinters on the next two or three, then all four halt):

| Records | Op `0x2B` (h, s, v) | Rect captured | Effect |
|---|---|---|---|
| 10, 11 | `(0, -0x400, 0)` | `(0, 473, 320, 2)`, `(0, 476, 320, 34)` | grey: `S` clamps to 0, so every entry becomes `max(r, g, b)` |
| 12, 13 | `(0x38, 0x80, 0)` | the same two rects | tint: captured after the greyers' upload, so the source is already grey |

Composed through the 8-bit HSV pair (`c << 3` in, `>> 3` out), a 5-bit entry `(r, g, b)` ends as

```
L = max(r, g, b)   →   (R, G, B) = (L, (L * 247) >> 8, L >> 1)
```

with the STP bit preserved; on green that is `L - 1` for `L <= 28` and `L - 2` above. The result
is a **palette-space luminance collapse**: the same texel indices draw through gold-monochrome
palettes.

The `s1_newgame_field` state pins it: the pool holds the four live parts with those HSV registers,
the tinters' capture buffers hold the grey strip, the greyers' hold the disc CLUT, and all 32 grey
levels of the graded strip map onto the law in VRAM. Rows 475, 510 and 511 and every column from
320 keep their disc colours.

<a id="the-packet-colours"></a>
### Packet colours

The models turn gold because a script rewrites the colour words of every resident TMD. Partition 1
record 0 of `opdeene`, `opstati` and `opurud` issues field-VM op `4C E6` twice -
`4C E6 00 00 00 FF 00 00` then `4C E6 38 00 90 00 E2 FF` - the only six `4C E6` sites on the disc
(`asset field-op-census --only "4C E6"`). The arm calls `FUN_801D8280`, which walks every resident
TMD in `DAT_8007C018[0..=DAT_8007BB38]` and hands each object to
[`FUN_801D5E20`](script-helpers.md#fun_801d5e20-rotates-a-meshs-own-colour-words): saturation
`-0x100` first (every baked word greyed at `W = min(max(r, g, b), 0xF8)`, the `0xF8` cap being
`FUN_8001A6C8`'s), then hue `+0x38`, saturation `+0x90`, value `-0x1E`. The second pass starts
from a grey, so a word ends as a function of its `max` alone:

```
V = max(min(max(r, g, b), 0xF8) - 30, 0)   ->   (V, V*246 >> 8, V*112 >> 8)
```

(`FUN_8001A8DC`'s sector-0 arm at hue `0x38`: `f = 238`, `t = V*(256 - (0x90*18 >> 8)) >> 8`,
`p = V*(256 - 0x90) >> 8`.) The retail state `s1_newgame_field` (`opdeene` at field-run) holds
all 18425 baked colour words of its 77 resident TMDs on that curve with none off it, an authored
`0x80` word at `(98, 94, 42)` - `crates/parity/tests/prologue_sepia_retail_capture.rs`.
`G/R` is `246/256` and `B/R` is `112/256`, with a value drop of 30. Only baked-colour rows are
touched: the colour counts at `0x801F26F0` are non-zero for `flags >> 1` in `12..=19` alone
(flags `0x18..=0x27`), so the light-source rows `0x10..=0x17` keep their GTE colour.

In the GP0 draw list this shows as two families of textured prim colour: the runtime-emitted
neutral `0x80,0x80,0x80` (the ground tile kernel's quads, gold purely through their collapsed
CLUT) and the amber family (the loaded TMDs' rewritten words).

### Mechanisms ruled out

Three other mechanisms could produce the look, and none of them is used:

- A depth cue. Walking every render node (the seven list heads at `0x8007C34C..`) across the whole
  opening, node `+0x78` (`IR0`, the DPCS blend factor `FUN_8002735C` loads per node, far colour
  packed at `+0x74` → GTE cr21-23) holds **0** on every node at every beat; the only non-zero
  sightings are momentary `far = black, IR0 = 0x1000` fades on vignette/text actors.
- A script-set ambient or far colour. The `opdeene` MAN carries no ambient op (`0x4C 0x8A`), no
  far-colour op (`0x4C 0x81`) and no per-actor depth-cue op `0x0C` in its motion-VM section. The
  GTE back/ambient colour `DAT_8007B788` is `0x00202020` in `opdeene` vs `0x00FFFFFF` in `town01`
  (`FUN_80043390`); it reaches only the light-source rows.
- A dedicated CLUT loop. No routine computes the law directly; a signature scan for it (a `max`, a
  `>>1` blue) finds nothing because it is two passes of the general HSV re-tint `FUN_80019D50`,
  data-driven by the effect scripts above.

### Engine port

The engine runs the four cyclers as retail does, so its software VRAM holds the
rewritten rows once their uploads land
([the chained capture](../field-ambient-fx.md#a-capture-reads-the-rows-another-part-recoloured)),
and it applies the law in the mesh shaders as well - equivalent, because a 4/8bpp texel *is* a
palette entry, and idempotent over the rewritten rows, whose `max` channel is the disc entry's.
[`Renderer::set_palette_grade`](../../../crates/engine-render/src/renderer/state.rs) arms the
**palette-collapse mode** (`palette_law_word` / `palette_collapse_prim` in
[`shaders.rs`](../../../crates/engine-render/src/shaders.rs), CPU mirrors + lockstep tests in
[`psx_light.rs`](../../../crates/engine-render/src/psx_light.rs)):

- each decoded texel word goes through the 5-bit law;
- each non-neutral packet colour takes the `4C E6` curve of its `max` (`prologue_sepia_word`;
  the page shader carries the twin);
- a runtime-emitted packet keeps its colour: the draw-kind-4 sprite and default arms build their
  words at draw time from the node's `+0xA0` block, after the rewrite and outside the resident
  TMDs it walks, so their meshes carry `TSB_RUNTIME_PACKET_BIT` (`0x0800`) and both shaders skip
  the packet half for them (the caption quads' `0x7F7F7F` word drew amber without it);
- exact-neutral words stay neutral (the ground tile kernel's runtime word);
- the view-depth cue ramp is inert;
- the law reaches only a 4/8bpp prim whose CLUT base sits inside the two cycler rects
  (`palette_law_reaches`).

[`World::scene_color_grade`](../../../crates/engine-core/src/world/narration.rs) owns the scene
gate (`opdeene` / `opstati` / `opurud`, `None` elsewhere), guarded by
`scene_color_grade_only_on_the_prologue_cutscene`; `play-window` stages the mode whenever the
grade is active. With the mode off (every interactive scene) all shader paths are bit-identical
to the multiply-grade render, and the text/UI overlays keep their own shaders, so the narration
stays white. Pixel-verified on the villager tableau against a matched-region retail capture of
the same beat: the ground lands at `G/R 0.890` / `B/R 0.46..0.48` (retail `0.890` / `0.471`).

`apply_grade`'s pixel multiply and the
[`fade::DepthCueRamp`](../../../crates/engine-system/src/fade.rs) view-depth ramp
(`Renderer::set_depth_cue_ramp`) still exist and are staged by the host, but the palette mode
bypasses both while active.

<a id="known-residual-far-geometry-reads-brighter"></a>
### Far geometry brightness

Far geometry in the port reads brighter than retail's, because some packets that retail darkens
are drawn neutral. On the villager-tableau region the far geometry (spires / wings) measures
retail `B/R ≈ 0.15..0.16` / brightness `~51` against the engine's `B/R ≈ 0.27` / `~80`. A far prim
drawn with a baked amber packet lands `B/R ≈ 0.44 × 0.44 ≈ 0.19` on both sides; the engine's
excess is un-darkened **neutral** packets in the sampled region:

- Lit-descriptor prims (rows 0/1 of `DAT_8007326C`, `byte1 = 0`, no baked colour block) are fed
  neutral `0x80` by the mesh builder (`prim.colors...unwrap_or([128,128,128])` in
  `crates/tmd/src/mesh/{color,vram}.rs`), so `palette_collapse_prim`'s neutral guard leaves them
  un-graded.
- The same guard leaves an authored word of exactly `(0x80, 0x80, 0x80)` neutral, which retail's
  rewrite takes to `(98, 94, 42)`; the renderer cannot tell the two apart at the shader.
- Retail draws those lit prims as [light-source rows](../renderer/lighting.md#the-light-source-rows):
  `NCCS` / `NCCT` against the GTE back colour, which the per-prim dispatcher `FUN_80043390`
  loads from `_DAT_8007B788` (`ctc2` to `RBK`/`GBK`/`BBK` at `0x80043464..0x8004346C`).
  `opdeene`'s `0x00202020` is unusually dim, which is why the prologue shows the gap, and the
  port's lack of distance culling widens the sampled far region.

Both play hosts shade light-source rows through `engine-field::field_lit_mesh` (over
`render-kernels::field_light`), replacing the builder's neutral `0x80`; the engine figures above are
those prims at the neutral packet.
