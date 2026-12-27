# Shading and palettes

<a id="shading-and-palettes---how-legaia-colours-a-pixel"></a>

Every textured pixel in Legaia is produced by a fixed sequence of steps: a 4-bit or 8-bit **index** in a texture, a 16-bit **palette entry** that
index selects out of video memory (VRAM), a per-primitive **colour word** the
GPU multiplies the entry by, an optional **depth cue** that pulls that colour
word toward a far colour, an optional **blend** with what is already on
screen, and a **dither + 15-bit write** into the framebuffer. There is no
light source in the sequence for most primitives, because the colour word is
stored in the mesh. The light-source rows are the exception and get it from the
GTE light ([step 4](#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)).

A texture file shows only the first three steps, so an exported texture rarely
matches the screen. This page covers the steps in order, with the retail routine
behind each one, and ends with advice for editing textures. The per-routine
detail is on the linked pages: [`renderer.md`](renderer.md) (geometry, dispatch and the port's render
passes), [`battle.md`](battle.md) (the battle ambient and actor tint),
[`field-ambient-fx.md`](field-ambient-fx.md) (animated palettes),
[`tim.md`](../formats/tim.md) and
[`npc-palette.md`](../formats/npc-palette.md) (where palettes are uploaded).

**In the port** the chain is the default on both hosts: baked colour words,
the depth cue and the four blend modes are always on, and the light-source
rows shade through the same GTE light formula. Only step 7 differs by
default - the port renders without the 15-bit dither unless
`Renderer::set_psx_mode` is turned on ([Port](#port)).

<a id="the-chain-at-a-glance"></a>

## Steps for one pixel

```mermaid
flowchart TD
    A["Texel index<br/>4bpp or 8bpp, from the texture page"] --> B["CLUT entry<br/>16-bit word read from VRAM at the packet's CBA"]
    B --> C{"entry == 0x0000"}
    C -- yes --> X["Not drawn"]
    C -- no --> E
    D["Colour word<br/>baked in the TMD, or NCCS / NCCT for light-source rows"] --> D2["Depth cue DPCS / DPCT<br/>toward far colour by IR0"]
    D2 --> E["Modulate<br/>texel * colour / 128, clamp 255"]
    E --> F{"ABE prim and STP texel"}
    F -- yes --> G["Blend with framebuffer<br/>one of 4 ABR modes"]
    F -- no --> H["Opaque"]
    G --> I["Dither 4x4, cut to 5 bits<br/>15-bit framebuffer write"]
    H --> I
```

| Step | What happens | Retail source |
|---|---|---|
| 1. Texel index | 4bpp: low nibble = left texel; 8bpp: one byte | GPU texture fetch |
| 2. Palette lookup | index selects an entry of the 16/256-entry CLUT at the primitive's CLUT cell in **VRAM** | `CBA` word of the GP0 packet |
| 3. Transparency key | entry `0x0000` is never drawn; `0x8000` is opaque black | GPU rule |
| 4. Colour word | `out = texel * colour / 128`, per channel, clamped at 255 | TMD colour word / sprite colour |
| 5. Depth cue | colour word blended toward the far colour by `IR0` **before** step 4 | `DPCS` / `DPCT` in the TMD dispatch |
| 6. Semi-transparency | STP entries of an ABE primitive blend with the framebuffer (4 modes) | texpage `ABR` bits |
| 7. Dither + write | 4x4 ordered dither, truncate to 5 bits per channel | DRAWENV `dtd`, `_DAT_8007BA66` |
| 8. Display | 5-bit channel shown as 8 bits | video DAC |

Steps 4 and 5 are where "the game applies shading": the same palette entry
lands on screen darker, brighter, or tinted depending on the primitive that
draws it. Steps 1-3 are what a texture export shows.

## Steps 1-3: index, palette, transparency

A 4bpp texture stores one **index** per texel; the colour lives in a palette
(a CLUT - colour look-up table) of 16 entries, each a 16-bit word:

```text
bit 15     STP  (semi-transparency flag)
bits 10-14 blue  (5 bits)
bits  5-9  green (5 bits)
bits  0-4  red   (5 bits)
```

A 5-bit channel shows as `(c << 3) | (c >> 2)` in an 8-bit export (0 -> 0,
31 -> 255). The word `0x0000` is the transparency key - the GPU skips that
texel on every textured draw, opaque or not - and `0x8000` (STP set, all
channels zero) is how the game spells opaque black.

<a id="the-palette-comes-from-vram-not-from-the-file"></a>

### Palettes in VRAM

A primitive does not name a palette inside its texture file. Its packet
carries a **CLUT address** (`CBA`): VRAM `x = (CBA & 0x3F) * 16`,
`y = CBA >> 6`. The GPU reads whatever 16 halfwords sit there **at draw
time**. A TIM's own CLUT block is simply what that file uploads, and three
things decide whether the palette you see in the file is the one a draw uses:

- **Upload shape.** The retail per-TIM uploader `FUN_800198E0` sends a CLUT
  block of declared `w x h` as a single flat strip of `w*h` entries on row
  `y` (see `ghidra/scripts/funcs/800198e0.txt` and
  [`tim.md`](../formats/tim.md#flat-strip-clut-uploads)). "Palette N" of a
  TIM is therefore VRAM `(clut_x + 16N, clut_y)`, not row `clut_y + N`.
- **Last write wins.** Uploads are ordinary `LoadImage` transfers. In the
  boot-resident system-UI bundle the menu-glyph atlas's 256-entry strip on
  row 510 lands after the ASCII battle font's 16-entry strip at the same
  cells, so the font's own palette never exists in VRAM; the game draws the
  font through the atlas's cell `(208, 510)`. Scene textures race for the
  row-479 band the same way ([`npc-palette.md`](../formats/npc-palette.md)).
- **Sharing.** A sprite or polygon may name any cell. The system-UI sheet's
  sprites take their palettes from the widget-class table's palette byte
  ([`ui_widgets`](../../crates/ui-formats/src/ui_widgets.rs)): row 511 cells 0-15
  are the sheet's own sixteen, cells 16-18 belong to a separate CLUT-only
  TIM uploaded just before it, and the element badges read a 4x4 block at
  `(896.., 498..501)`.

<a id="one-texture-many-palettes"></a>

### Several palettes for one texture

A multi-palette TIM is **one grid of indices** that several sprites or
polygons read, each through its own palette. Each palette recolours the
**whole** image, so in any single palette most of the texture shows colours it
is never drawn with - the nine status badges of the system-UI sheet are green,
purple, brown and red in the game, each through its own palette, and any one
palette paints all nine in a single colour scheme. That is not a decode bug; it is how
4bpp sheets are stored.

<a id="which-palette-draws-which-region"></a>

### Palettes by region

For the system-UI page (VRAM `(896, 256)`: the menu / battle sheet at
`PROT.DAT` `0x18E0` and the smaller TIMs uploaded beside it) the mapping is
disc data, and one kernel reads it: `legaia_ui_formats::tim_palette_context::texel_palettes`.
The asset viewer's **As the game draws it** view and the ROM patcher's
texture editor (region list, in-game view, `tim-palette-map`) both call it.

- **Who samples what.** Every rectangle comes from the widget-class table
  (`SCUS_942.54` `0x800732A4`, [`ui_widgets`](../../crates/ui-formats/src/ui_widgets.rs),
  [`battle.md`](battle.md#the-widget-class-table---where-every-chrome-sprite-comes-from)),
  expanded per draw arm of `FUN_8002C69C` exactly as the arm emits it: a
  class-5 record is its own sprite; a class-3 plate run adds its cap pair
  (`0x80073A60 + tileset * 8`); a class-4 bar (arm `0x8002EAB4`) draws the
  same cap pair as two sprites and then stretches the record's rectangle
  across a textured quad; a class-0 window adds its eight frame tiles. Every
  piece is drawn through the record's palette byte. The portrait records
  sample the next page and are not part of the map.
- **Which cell.** The palette byte decodes to a CLUT cell
  ([`clut_fb`](../../crates/ui-formats/src/ui_widgets.rs)): bit 6 clear is
  `CBA = 0x7FC0 + (b & 0x3F)`, VRAM `(16 * (b & 0x3F), 511)` - "sub-palette
  `b & 0x3F`"; bit 6 set is the 4x4 badge block at `(896.., 498..501)`. The
  sheet's 16x16 CLUT block lands flattened on row 511, so sub-palette `k`
  below 16 **is** the sheet file's palette `k`, and all sixteen survive the
  boot upload unchanged. Sub-palettes 16-18 are the three rows of the
  CLUT-only TIM at `0x1858`; sub-palette 19 is the button-glyph TIM's own.
- **Overlaps.** Where two records sample the same texel, the attributed
  palette follows the draw path: single sprites (class 5), then plate runs
  (3), bars (4), framed windows (0), the rest; within a path the smaller
  rectangle, then the lower record id. Such texels are really drawn in more
  than one colour - the bar record `0x06` stretches a 16x16 cut of the Curse
  badge's texels through sub-palette 5 while the badge itself draws them
  through 13 - and the kernel counts them (`contested`).
- **Covered texels.** The 64x32 button-glyph TIM at `PROT.DAT` `0x7B00`
  uploads its pixels over sheet texels `(128, 96)..(191, 127)`; the records
  that draw there (`0x37..=0x3E`, sub-palette 19) draw the glyphs. The kernel
  leaves that rectangle out of the map and reports it; the viewer's composite
  shows the glyph TIM there, and the texture editor points at that TIM.
- **Unplaced texels.** Art no record samples has no palette the disc names;
  overlay code may still draw it. The viewer dims it, the editor maps it to
  palette 0.

The viewer reads each cell's colours out of the boot VRAM, so a palette a
later boot upload overwrote shows as the game has it; it also lists the
palettes VRAM holds on a texture's CLUT row and says when a texture's own
palette is overwritten at boot or is all zeros on disc. The editing side of
the same map - download shapes, what an edit rewrites - is in
[`textures-and-fonts.md`](../tooling/translation/textures-and-fonts.md#multi-palette-textures).

<a id="step-4-the-colour-word---why-raw-textures-look-darker-or-brighter"></a>

## Step 4: the colour word

Every TMD primitive carries a colour word `[R][G][B][GP0 code]` - one per
primitive for flat (`F`) primitives, one per corner for gouraud (`G`) ones -
and the GPU multiplies the texel by it:

```text
out = texel * colour / 128        (per channel, clamped to 255)
```

`0x80` is neutral. Below it darkens, above it brightens, up to `0xFF`, about
2x. The colours are **baked** by the artists into each mesh: across the field
scenes' environment packs roughly four in five colour components sit below
`0x80`, so most field surfaces draw **darker than their texture file**, and a
minority draw brighter. A texel of `(200, 100, 50)` under a colour word of
`0x60` reaches the screen as `(150, 75, 37)`; under `0xC0` it clamps to
`(255, 150, 75)`. An untextured primitive has no texel and is filled with the
colour directly.

The exception is the **light-source rows** (TMD group flags `0x10..=0x17`).
They carry no colour word; the per-prim dispatcher `FUN_80043390` sends them to
its `NCCS` / `NCCT` handlers, which compute the colour word from the GTE light
against each face's normal: the scene's back colour (`_DAT_8007B788`, `0x20`
per channel unless op `4C 8A` sets another) plus the first light's intensity,
times the object colour. Under the scene-load light a face turned away keeps
an eighth of its texel and a face square to the light a little over the whole
of it. `cave01`'s rock walls are all such rows; most scene packs hold few or
none. The formula, its inputs and the evidence are in
[`renderer.md`](renderer/lighting.md#the-light-source-rows), and the colour-word
encoding per primitive type in [`renderer.md`](renderer.md#lighting).

The multiply runs on the texel's **5-bit** value: the GPU forms
`(t5 * colour) >> 4`, an 8-bit channel, and the dither cuts that to 5 bits. A
texel enters as `t5 * 8`, never as its 8-bit display expansion
`(t5 << 3) | (t5 >> 2)` (`t5 * 255 / 31`), which reads every modulated texel
up to `t5 / 4` levels brighter: a full-white texel under `0x80` is `248`
before the dither, not `255`. The port's dithered mesh path computes it that
way (`psx_modulate_gpu` on both hosts); scored against the Mednafen states,
whose GPU forms the same product, the expansion had put every field frame
about one level too bright.

2D sprites ride the same rule. The widget-sprite emitters stamp the packet
word `0x64808080` / `0x66808080` (`FUN_8002C488` at `0x8002C4C0` and
`0x8002C5C4..0x8002C5CC`): colour `0x808080`, the neutral multiply, so menu and
HUD sprites show their palette colours exactly - which is why a UI sheet,
decoded through the right palette, matches the screen while a field texture
does not.

## Step 5: the depth cue and fog

Before the colour word reaches the GPU, the GTE's `DPCS` / `DPCT` ops blend it
toward the far colour `FC` by the interpolation factor `IR0` (0..4096):

```text
colour' = colour + (FC - colour) * IR0 / 4096
```

On an unfogged field scene `IR0 = 0` and the cue is the identity (a retail
town capture's GTE registers show the baked corner colours passing through
unchanged). Scenes that do use it:

- **The opening prologue** stages a view-depth `IR0` ramp that crushes far
  blue ([`renderer.md`](renderer/vram-passes.md#full-scene-colour-grade),
  [`cutscene/tint-sepia.md`](cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look)).
- **The world map** cues the walk-view ground toward `0x100` and each
  decoration toward `0xD0` by depth
  ([`world-map.md`](world-map/ground-texturing.md#ground-texturing)).
- **Battles** cue the procedural ground grid and every actor
  (next section).
- **The battle backdrop** is cued at `IR0 = 1` even at rest, and the op's
  floor turns its `0x80` words into `0x7F`, a 5-bit step under the texel
  ([`battle-stage-camera.md`](battle-stage-camera/background.md#the-grids-near-colour-and-cue-depth)).
  The cue is integer arithmetic: `C' = floor((16C + floor((16FC - 16C) * IR0 / 4096)) / 16)`,
  so any `IR0 > 0` toward a darker far colour takes a whole unit off.

Because the cue runs on the colour word and the multiply comes after, a
textured primitive's far colour is `texel * FC / 128`, not `FC`. The order also
decides what clips. The multiply saturates, so a bright texel under a bright
colour clips only after the cue has dimmed that colour: an ice floor's texel
`(169, 190, 204)` under near colour `0xC0`, cued a third of the way to `0x40`,
keeps its hue. Blending the two modulated pixels instead gives the same result
until the near pixel clips, then a grey, low-contrast floor with its red intact
(`psx_cue_colour` in the shader prelude; both hosts cue the colour first).

## Battle: the ambient ramp and the actor tint

Battles add two runtime colour sources on top of the baked words.

- **The ambient.** `FUN_80050120` ramps a packed battle ambient `ctx+0x890`
  every frame and stores it plus `0x404040` into `0x8007B7B0`, which
  `FUN_80026CE4` copies into the GTE `RGBC` the ground grid is cued from. At
  rest the grid's near colour is `0xC0` per channel; a summon close-up
  latches `ctx+0x243` and pulls it down toward `0x60`, then it climbs back
  after the creature leaves. Every fight's floor fades in over its first 48
  vsyncs. Detail and addresses:
  [`battle.md`](battle.md#the-grids-near-colour-and-cue-depth).
- **The actor tint.** `FUN_8004A908` writes each battle body's colour word
  `+0x74` and cue weight `+0x78` every frame: far bodies are pushed toward a
  darker copy of themselves (the distance fade), status ailments tint the
  body (`0xFF2020`, `0xF020F0`, ...), and a rotted limb draws with red and
  green quartered and blue halved
  ([`battle.md`](battle.md#the-distance-fade),
  [`renderer.md`](renderer/battle-actor.md#rotted-limbs-draw-dark)).

## Palettes that change at runtime

Some palettes are rewritten while the game runs, so a texture export - which
shows the disc state - cannot match every frame:

| Mechanism | What moves | Where documented |
|---|---|---|
| CLUT walk (`MoveImage` of park strips) | water, waterfalls, the world-map ocean | [`field-ambient-fx.md`](field-ambient-fx.md#mechanism-1---the-scene-walker-table-bundle-type-6-slot) |
| HSV cycler `FUN_80019D50` | "pulsating flesh", lightning flashes | [`field-ambient-fx.md`](field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh) |
| Scripted CLUT family (field-VM `4C 61`) | fades and one-shot palette stamps | [`world-map.md`](world-map.md) |
| Prologue palette collapse | every uploaded CLUT rewritten to gold sepia | [`renderer.md`](renderer/vram-passes.md#full-scene-colour-grade) |

A palette that looks like a strip of unrelated colours, or a run of nearly
identical ramps, is often a **park strip**: frames the CLUT walk copies into
the live cell one at a time.

## Step 6: semi-transparency

A primitive whose ABE bit is set blends with the framebuffer. For a
**textured** primitive the choice is per texel: palette entries with STP set
blend, entries without it draw opaque, `0x0000` never draws. An untextured
ABE primitive blends every pixel. The four modes come from the texpage `ABR`
bits (`B` = framebuffer, `F` = the new pixel):

| ABR | Equation |
|---|---|
| 0 | `0.5*B + 0.5*F` (the dialog-box fill uses this) |
| 1 | `B + F` |
| 2 | `B - F` |
| 3 | `B + 0.25*F` |

The GPU computes the equation on 5-bit channels, and it truncates: mode 0 is
`(B + F) >> 1`, mode 3 adds `F >> 2`, modes 1 and 2 saturate at `31` and `0`
(Mednafen and DuckStation compute the console's this way). The PCSX-Redux
software GPU agrees on a flat textured polygon, but halves each term before
the sum on a sprite or an untextured flat polygon, `(B >> 1) + (F >> 1)`
(`src/gpu/soft/soft.cc`, `getShadeTransCol`), and for a Gouraud primitive it
adds the 8-bit foreground to the background before its dither
(`getShadeTransColDither`, `getTextureTransColShadeXDither`). A blend in
floating point keeps the half step mode 0 drops and the fraction mode 3's
`F / 4` drops; in PSX mode both hosts' blend passes
write the term that lands the GPU's 5-bit result in the framebuffer, under
the console's rule or, for a PCSX-Redux capture, that emulator's
([renderer](renderer/knobs-faithful.md#psx-mode-blends-at-the-gpus-5-bit-precision)).

`F` for a textured
polygon is the step-4 modulate cut to 5 bits: through the dither while the draw
mode's bit is up, as an opaque write is, and floored while it is down. Either way a
faint additive layer loses half a step per channel on the mean, and a
large dim one adds nothing or nearly nothing. The port's textured blend pass
cuts `F` before the blend on both hosts, in PSX mode by that rule and on a clean
frame by the floor (`psx_blend_foreground`): in `cort_evolved_ultra_charge_mid_cast` the full-precision sum of the
camera-locked discs washed the lower frame about ten levels brighter than
retail.

`F` for a **flat** primitive (no texture, no Gouraud) is its packet colour cut
to 5 bits, `colour >> 3`: the GPU dithers only shaded and texture-blended
polygons, so a flat one reaches the frame in whole steps. The full-screen
fades are flat `POLY_F4`s (`0x2B`, additive, OT bucket `1`), and two of them
stacked add their truncated sums: `vera_summon_mid_cast` draws PROT 0905's
white rise at `31` (three steps) over the band's flash-out at `106`
(thirteen), `132` levels where the bytes add to `137`. The screen-primitive
builder emits a flat quad's colour that way on both hosts
(`screen_prim::flat_gpu_color`); a Gouraud quad keeps its bytes.

A PNG export cannot express this; the viewer notes when a palette carries STP
entries. Port detail: [`renderer.md`](renderer/knobs-faithful.md#set_semi_blend---semi-transparency-blend-modes).

## Step 7: dither and the 15-bit framebuffer

The framebuffer is 15-bit. Retail boots with dithering **on** (`FUN_8001D424`
writes `1` to `_DAT_8007BA66`, and the frame-begin driver `FUN_80016B6C`
copies it into the DRAWENV `dtd` bit every frame). Field op `4C ED` writes it,
and only the ending scenes write `0`: each vignette clears it right before its
closing `43 12` / `43 13` wipe and the next one's head raises it again. The
credits panels stand with it down: the draw environment's `E1` word of `edbylon`,
`edkorout`, `edretoin`, `edson` and `edstati3` is `0x41F`. The overworld draws
undithered whatever the word says, from the draw-mode packet in its farthest
bucket ([sky band](world-map/terrain-placing.md#sky-band-fun_801f73e4)). `World::toggles.draw_dither` carries the word,
and both hosts gate PSX mode's dither on it. With dither on, a 4x4 ordered offset is added before each
channel is cut to 5 bits, and this produces the fine cross-hatch on gradients. The
offsets run `-4..3`, so a dithered channel averages half a
step under its 8-bit value, the same mean a plain floor gives; an emulator
whose table runs `0..7` (PCSX-Redux) averages half a step brighter
([`retail-compare.md`](../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors)).
The port renders clean by default and reproduces the retail
dither with `set_psx_mode`
([`renderer.md`](renderer/knobs-faithful.md#retails-dither-law-stated-separately-from-the-ports-default)).

<a id="a-battle-frame-can-lose-its-dither"></a>

### Battle frames without dither

The dither enable is a bit of the GPU's draw mode, so any draw-mode packet in
the ordering table moves it for everything drawn after. Two battle draws link
one:

- **The armed wash.** The drain `FUN_80046978` draws a cast's wash through the
  fade quad `FUN_80024EE4` in the farthest bucket (`jal` at `0x80046A08`, layer
  `ctx[+0x92] - 1`), and that routine links `SetDrawMode(dfe 0, dtd 0, (abr << 5) | 0xE)`
  ahead of its quad (`0x80024FAC..0x80024FCC`, `FUN_80059010`). The whole frame
  behind it is undithered.
- **The ground grid.** `FUN_80026CE4` brackets the grid with two more in mode
  `0x15` (`0x80026DB8` and `0x80026E04`, bucket `0x3FEC >> shift`): `dtd = 1`
  ahead of the grid, then `_DAT_8007BA66` for the rest of the frame.
  `FUN_8001D058` skips the routine while bit 3 of `0x1F800394` is clear.

A plain battle frame's table holds the grid's pair (`0xE1000200` twice, around
the grid's prims) and nothing else with the bit until the HUD's sprite pages at
buckets `1` and `0`. A frame that arms the wash over a stage the grid does not
draw has no packet to set it again: Ozma's arms 16 to 21 read no 4x4 pattern at
all in a retail film, where the arms before them read the full one. Their
stacked additive fans are where it shows, half a 5-bit step a layer.
`World::frame_dither` carries the law and both hosts gate PSX mode's dither on
it.

A packet that lowers the bit part of the way down the table is a cut.
`SetDrawMode` links its packet at the head of its entry, so the entry's own
primitives draw after it, and nothing nearer in a battle frame raises the bit
again: every entry from `0` through the packet's is undithered, the farther ones
keep the frame's word. `World::dither_cut` names the farthest such entry
on a frame: PROT 0948's beam builder (Cross Beam's arm 3, entries `2` and
`0x400`), PROT 0916's light bands (Aluru's blast, `SetDrawMode(0, 0, 0x3F)` at
the bands' own entry, `ctx[+0x6D0] >> 3`; `0x801F84F4..0x801F8510`) and a fade
quad at a scene layer (Cross Beam's subtractive wash at `0x80`). A Baka Fighter duel has
[the cabinet's gradient wipe and all-clear fade](minigame-baka-fighter.md#the-gradient-wipe). The Seru film
`s8E` shows the bands' cut: dithered, its blast frames lost a 5-bit step across
whole rows of the gradients; with the engine's own frame inverted under the
emulator's walk, the undithered bands reproduce every retail channel of those
rows. A fade at a chrome layer (the summon band's flashes at `1`) cuts nothing
the port draws on the frame's word. The desktop renderer drops the dither of a
mesh primitive whose link depth is nearer than the cut and of a screen quad at
or nearer than its entry (`Renderer::set_dither_cut`, the kernel's `DitherCut`);
the browser host marks its screen quads the same way and passes its mesh pass the
cut as a link `w` (`play_dither_cut_w`, `setDitherCut`), which a primitive
linked nearer than it compares its own link with; the far-bucket ground grid
keeps the frame's word on both. On a Cross Beam frame the two hosts' pictures
are then the same pixel for pixel (`host-pair.mjs --scene cast_cross_beam`). The three Cross Beam films read `.993` where they read up to `.048` lower
with the bit up through the table.

Every other caller of `SetDrawMode` (`FUN_80059010`) a battle can reach, by its
`dtd` argument:

| Call | Routine | `dtd` | Page word |
|---|---|---|---|
| `0x8002FEE4` | a `SCUS_942.54` routine with no dump yet (the nearest entry below it is the bar widget dispatcher `FUN_8002C69C`) | `1` | `0x1E` |
| `0x8002FF44` | the same routine, sixty bytes on | `0` | `0x1E` |
| `0x801F8D14` | PROT 0900 letterbox handler `FUN_801F8A34`, bucket `1` | `1` | `0x55` |
| `0x801F7FC8` | PROT 0900, the widget ahead of it | `0` | the widget's `+0xA0` |
| `0x801F8128`, `0x801F8510` | PROT 0916 (Aluru) | `0` | `0x3F` |
| `0x801F8488`, `0x801F84BC` | PROT 0948 / 0949 (Cross Beam, Water Crystals) | `0` | `0x20` |
| `0x801F8148` | PROT 0920's rain routine | set outside the call's block | `0x20` |

The remaining `SCUS_942.54` sites all pass `0` (`clear a1` / `move a2,a1`): the
fade quad, the dialog glyph and sprite emitters, the HUD's page setters. So a
cast module's own packet clears the bit for whatever links nearer than it, as
the wash does for the whole frame, and only the grid, the `0x8002FEE4` routine
and the letterbox set it. A film reads the result directly: the mean of each pixel's
5-bit value less its 4x4 cell's mean, per cell position, follows the dither
table on a dithered frame and is flat on one that is not.

<a id="for-modders-editing-a-texture"></a>

## Editing a texture

- Edit indices, not a single palette's colours. On a multi-palette sheet
  the same index means a different colour in each palette. Repainting a
  region in the colours of palette 0 changes every other palette's reading
  of it too. Check the region in the viewer's **As the game draws it** view
  (UI sheets) or in the palette its model uses before you edit.
- Keep the palette count and the transparency key. Colour `0x0000` is
  "not drawn" everywhere; use `0x8000` for black
  ([`tim.md`](../formats/tim.md#alpha---stp-mapping) has the encoder's alpha
  rules).
- Don't pre-brighten a texture that looks dark on screen. The darkness
  is the colour word (`< 0x80`) or the depth cue, applied on top of the file.
  A brighter texture brightens every primitive that uses it.
- **All-zero palettes are placeholders.** Their VRAM cells are filled by
  another texture of the same scene; recolouring them in the file changes
  nothing unless that other texture is left out.
- **Animated palettes overwrite the file's colours** in the cells they walk.

Replacing a texture on the disc: [`randomizer/content-art.md`](../tooling/randomizer/content-art.md#texture-replacement)
and [`textures-and-fonts.md`](../tooling/translation/textures-and-fonts.md).

## Port

| Chain step | Port |
|---|---|
| Palette resolution for exports | `legaia_ui_formats::tim_palette_context` (`texel_palettes`: which cell draws which texel; `BootClutVram`: what the cells hold), `psx_tim::decode_rgba8_with_palette` |
| VRAM + CLUT decode | `engine-render` VRAM pipeline (1024x512 R16Uint, CLUT decode in the fragment shader); `psx_tim::Vram` |
| Colour word + depth cue | `psx_cue_colour` / `psx_modulate` in the shader prelude, CPU mirror `legaia_engine_render::psx_light` |
| Battle ambient | `legaia_engine_battle_vm::battle_ground_grid::ambient_base_step`, `World::tick_battle_ambient` |
| Actor tint | `legaia_engine_battle_vm::battle_actor_tint`, `battle_actor_draw` |
| Animated palettes | `engine-field::clut_cell_fx`, `World::step_clut_fx`, `legaia_scene_formats::clut_walk` |
| Light-source rows | `engine-field::field_lit_mesh` over `render-kernels::field_light`; kernels `gte::lighting` |
| Blend | `psx_blend` (`Renderer::set_semi_blend`, default on) |
| Dither | `psx_dither` (`Renderer::set_psx_mode`, default off - the one step the port does not apply by default) |

Colours stay PSX framebuffer values end to end - no sRGB conversion anywhere
on the path ([`renderer.md`](renderer/vram-passes.md#colour-space-psx-framebuffer-values)).
The enhancement layer (enhanced lighting, the occlusion fade, volumetric fog)
sits on top of this chain and is pixel-identical when off
([`renderer.md`](renderer.md#rendering-knobs-what-is-faithful-what-is-a-choice)).
