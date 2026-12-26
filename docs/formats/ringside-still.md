<a id="headerless-16bpp-stills---inttim--int2tim"></a>

# Headerless 16bpp stills (`int.tim`, `int2.tim`)

Extraction PROT `1221` and `1222` are each exactly `0x28000` bytes of raw
15-bit BGR555 with **no TIM header**. The rectangle that gives them a shape is
not in the file - it is four immediates in the routine that uploads them, so
this page exists to write those immediates down. Parser
`legaia_minigame_formats::ringside_still`.

The behavioural side - what the stills are for, which module owns them, and the
rest of that bundle's slots - is on
[`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md#inttim--int2tim---the-ringside-panel-stills).

## Layout

```
+0x00000 .. 0x0A000   band 0   20 sectors   320 x 64 pixels, 16bpp
+0x0A000 .. 0x14000   band 1
+0x14000 .. 0x1E000   band 2
+0x1E000 .. 0x28000   band 3
```

One band is `320 * 64 * 2 = 0xA000` bytes, which is also 20 sectors exactly, so
the two statements of the band size are independent and they agree. Four bands
tile the entry with nothing left over, and pixels run row-major inside a band,
so the whole entry is one 320 x 256 image.

| Field | Value | Where it comes from |
|---|---|---|
| width | 320 (`0x140`) | `rect.w` immediate |
| height | 256 = 4 x 64 | four uploads of `rect.h` = `0x40` |
| VRAM x | 384 (`0x180`) | `rect.x` immediate |
| VRAM y | 0, 64, 128, 192 | the per-band `rect.y` store |
| pixel | BGR555, STP clear | the residue classifier's `bgr555` test |

## What names the rectangle

`FUN_801F6B24` in the PROT `0978` `field_back_read` image (slot-B base
`0x801F69D8`) is a phase machine on a jump table at `0x801F6AA8`; four of its
states read one band each. That table is one of two in the routine, and the
`beqz` on the special-battle word `_DAT_8007BAC0` at `0x801F6BA8` is what picks
between them - a zero word takes the other table (`0x801F6AD8`, the field
texture-page restore), so these states only run inside a dome or special battle.
The rect lives at `0x801F735C` and only its `y` is rewritten between bands:

```text
801f6be4  li   v0,0x180         ; rect.x = 384
801f6bec  sh   v0,0x735c(at)
801f6bf0  li   v0,0x140         ; rect.w = 320
801f6bf8  sh   v0,0x7360(at)
801f6bfc  li   v0,0x40          ; rect.h = 64
801f6c04  sh   v0,0x7362(at)
801f6c20  sh   zero,0x735e(at)  ; rect.y = 0, then 0x40 / 0x80 / 0xC0
```

The read is `FUN_8003E964(sector, 0)` seeking `0 / 0x14 / 0x28 / 0x3C`, then
`FUN_8003E800(dst, 0x14, 1)` for 20 sectors; the upload is `FUN_800583C8`,
which is `LoadImage` (it passes the string at `0x800156D4` to the debug hook before the libgpu vtable call). See
`ghidra/scripts/funcs/overlay_field_back_read_0978_801f6b24.txt`.

## Which entry is which

The PROT index is **computed**, so a search for literal references finds no loader for either entry:

```text
801f6b90  lhu  v0,0x4824(v0)    ; party slot 0 hp_max_record  (record +0x11C)
801f6b98  lhu  v1,0x480e(v1)    ; party slot 0 hp_curr_live   (record +0x106)
801f6ba4  srl  v0,v0,0x1
801f6bac  sltu s0,v1,v0         ; s0 = current HP < max / 2
801f6c3c  addiu a0,s0,0x4c7     ; raw TOC 0x4C7 + s0
801f6c40  jal  0x8003e8a8       ; the LBA resolver
```

Raw TOC `0x4C7` / `0x4C8` are extraction `1221` / `1222` under the
[+2 correction](cdname.md#numbering-space), and the same `s0` picks between the
two dev path strings on the dev-file branch, which is what ties each index to a
filename: `1221` is `int.tim`, `1222` is `int2.tim`, and `int2.tim` is the
below-half-HP variant. The record offsets are the live ones in
[`save-record.md`](save-record.md).

Two details of that sequence are the kind that a backward-only or literal-only
scan loses: the index is formed by `addiu` **in the `jal`'s delay slot**, and the comparison reads the character record with `lhu` at an absolute address, not through `gp` or a table.

## What draws it

The upload puts the still in VRAM at `(384, 0)`; the contest hub, PROT `0977` (`arena_init`, slot-A base `0x801CE818`), draws it on screen as two textured quads, in `FUN_801D00F8` at file `+0x18E0`.

That routine is a fork. `_DAT_801D1AE0` - zeroed in the hub's init at
`0x801CEB54`, stored non-zero at `0x801CEC04` - selects between rebuilding the
hub's live scene (six tiled prims through `FUN_801D08EC`, then a 320x240 fill)
and re-presenting the still. For the still it writes two `POLY_FT4` primitives (GPU code `0x2C`, tag length 9 words) into the ordering table whose
base it takes from the scratchpad block at `0x1F800314` (`+0xE0` = OT,
`+0x8C` = the running primitive cursor), one `jal 0x8003D2C4` each:

| | tpage | screen `(x0,y0)-(x3,y3)` | `u` span | VRAM `x` |
|---|---|---|---|---|
| quad 1 | `0x106` | `(0,-20) - (192,220)` | `0..192` | `384..576` |
| quad 2 | `0x109` | `(192,-20) - (320,220)` | `0..128` | `576..704` |

Both carry `v` `0..240`, so the pair is one 320x240 image split down the
middle, and between them they sample VRAM `(384, 0)..(704, 240)` - the still's
own rectangle, minus the bottom 16 rows, which are uploaded but not drawn. The screen `y` span is `-20..220`, not `0..240`. The final position on screen also depends on the draw environment's offset, which this routine does not set.

The routine's `a0` is clamped to `0..0xFF` and copied into all three colour bytes of each primitive's `code+rgb` word, so the caller's `*(0x801D1A7C)` is the **fade level** of the still; the
call is skipped entirely when that word is zero.

### Measured live

`scripts/pcsx-redux/autorun_w3b_dome_still.lua` has breakpoints at the start of the draw routine, on both branches and where the two packets are filled in (there `a1` still points to the packet, so the script can read its `0x28` bytes from the pool). It counts a hit only if the word at `0x801D00F8` is the one from `0977`, so other code loaded at the same address is not counted.

On `minigame_muscle_dome_pcsx` the draw routine is called 79 times over 3600 vsyncs, **always for the six tiles**: `_DAT_801D1AE0` is zero for the whole first arena visit, so the still is never drawn and no primitive in the frame has a 15-bit texture page. The one catalogued save with `0977` loaded (`minigame_muscle_dome`) shows the same: latch zero, fade `0x80`, and no `tp = 2` primitive in its ordering table.

With the latch forced to `1` at the start of the routine, the same run draws the still 190 times, each time with the two packets described here: tpage `0x106` at screen `(0,-20)-(192,220)` and `0x109` at
`(192,-20)-(320,220)`, `code+rgb` words `0x2C` with the fade byte in all three colours (`0x2C040404` up to `0x2C808080` as the level ramps), and
one caller throughout - `ra = 0x801D00B4`, the hub's `jal` at `0x801D00AC`.

### On a natural re-entry

The forced-latch run above is not needed to see this: the checkpoints of
`autorun_muscle_hud_capture.lua` (a dome contest played forward through three
hub visits) already hold it. At the first mode-`0x19` checkpoint of the second
and third visits the latch reads `1`, the hub state `*(0x801D1A78)` reads `0x0A`,
the backdrop level reads `8` the same as the heading level
`*(0x801D1A84)`, and the primitive pool contains both packets, with code word
`0x2C080808`; the first visit's checkpoints read latch `0`, and by the next
fight's mode-`0x14` checkpoint the state is `0x16` and the level `0`.

So the still is the backdrop of every re-entered hub, and its level is the hub's `*(0x801D1A7C)`, which six states of `FUN_801CF870` change (the init on re-entry sets state `0x0A` at `0x801CEE2C` and level zero at `0x801CECD0`):

| State | level | ends when |
|---|---|---|
| `0x0A` | `+= 4 dt` to `0x80` (`0x801CFCF8`) | the INTERVAL heading is at full |
| `0x0B` | `-= 2 dt` to `0x40` while row 0 of the tally is at its limit (`0x801CFD84..0x801CFDB8`) | the tally has stopped and the level is `0x40` |
| `0x0C` | held at `0x40` | the heading has faded out |
| `0x14` | `+= 4 dt` to `0x80` (`0x801CFEF4`), only with latch `1` | the level is full |
| `0x15` | held | the ROUND banner's fade-in and hold |
| `0x16` | `-= 2 dt` to `0` beside the banner (`0x801D002C`) | the banner has faded out; the next fight starts |

<a id="when-the-latch-is-raised"></a>

### Latch

The arena init `FUN_801CEA6C` writes `_DAT_801D1AE0`; the end of a match does not. It tests the arena word `_DAT_8007BAC0`
(`lw v1, -0x4540(s1)`, `s1 = 0x80080000`) : if it is zero, as after field-VM op `0x3E` has warped into the minigame, it stores zero to the latch at `0x801CEB54` and `1` to the arena word; if it is non-zero, it stores `s2 = 1` to the latch at `0x801CEC04`. So the still is drawn on **re-entry**, when a finished round returns to a hub that has already been initialised once.

`*(0x801D1A7C)` also counts down. The hub tail at
`0x801D002C..0x801D0040` subtracts `2 x *(0x1F800393)` from it each frame, down to zero, and the caller tests it (`beqz a0, 0x801D00B8` at `0x801D00A4`). The still therefore fades out and does not stay for the whole hub screen.

### First visit

With the latch zero the same routine draws something else
(`0x801D0148..0x801D01B4`): it sets the OT depth `*(0x801D1AA8) = 0x3E8`,
tiles sprite-table record `2` - a brick wall - as a `3 x 2` grid with `FUN_801D08EC`, which positions a sprite by its corner, at `(i << 7, j << 7)`, scale `0x1000`,
at the same level, and ends with a full-screen `0x3A` gouraud quad through
`FUN_801D1610(0, 0, 0x140, 0xF0)` at OT slot `0x384`, top corners shaded
`0x64`, bottom corners `0`. The level comes from the hub's first-visit states (jump table `0x801CE990`):

| State | level `*(0x801D1A7C)` | what else runs |
|---|---|---|
| `0` / `1` | `0` | the intro card fades in at `4 dt` and holds `0x7B` ticks |
| `2` | `+= 4 dt` to `0x80` (`0x801CF9E4..0x801CFA2C`) | the intro card fades out at the same `4 dt` |
| `3` | held | the title art zooms from scale `0x1640` to `0x1000` |
| `4` | held | the course card `FUN_801D042C` (records `5 + course` and `8`) fades in at `2 dt` |
| `5` | held | waits `0xB4` ticks, or until a `0xF4` pad bit is pressed; the course card is then removed |
| `6` | `-= 4 dt` to `0` (`0x801CFC48..0x801CFC78`) | nothing else is drawn; at zero the battle load starts and the state becomes `0x14` |

The `shot_00500_m19` frame of the `captures/w1e/dome_vram` run shows state `4` or `5`: the wall behind "Muscle Dome!" and the course name.

<a id="why-a-search-for-the-rectangle-did-not-find-it"></a>

### Searching for the draw code

33 sites disc-wide materialise `0x180` and none pairs it with `y = 0`. That
does not exclude a consumer: **this emitter never materialises 384**. A textured primitive refers to VRAM by the packed `tpage` halfword, where the x coordinate is a *page index* (`384 / 64 = 6`, `576 / 64 = 9`). The constants in the code are therefore `0x106` and `0x109`, where `0x100` is `tp = 2` (16-bit direct colour). A search of the disc for the five possible words (`0x106..0x10A`, pages 6..10 at page-y 0) finds only one code image with more than one of them: PROT `0977`.

## In the port

Both play hosts draw it. The port chooses the image when a dome battle ends, in `World::exit_muscle_dome`, from the fighter's current HP and the lead
record's `+0x11C` maximum (`legaia_engine_minigames::muscle_ringside::still_prot_index`,
through the loader port's `backread_texture_variant`), and the world keeps the
answer as `MinigameState::muscle_ringside_still`. When a finished leg raises the
INTERVAL screen, the shared hub timers start a `muscle_ringside::ReentryHub` -
states `0x0A..0x0C` and `0x14..0x16`, including the level table above -
and both play hosts draw
`legaia_engine_ui::ringside_backdrop::ringside_still_quads` at its level, first in the hub's list, and then the ROUND banner over it in states `0x15` / `0x16`. They share the code that splits the hub into sprites (`legaia_engine_screens::minigame_hud::muscle_hub_sprites`). The position of each quad in the picture is found **from its texture page** (`StillDraw::from_quad`), and the picture is assembled band by band at the loader's rects (`still_sheet_rgba` over `backread_slice_rect`): the native window bakes both
stills into its hub atlas, and the play page samples them out of the hub's own
VRAM image (`ringside_backdrop::hub_vram`, the bands written at the same rects
from `(384, 0)`) through a 15-bit page, as the original packets do. The standalone minigames page draws the same pair under
its INTERVAL screen (HUD sheet `7`, `muscle_interval_still_json`): it runs the same `ReentryHub` up to the current tick, chooses the image with `still_prot_index` from the fighter's HP at the end of the round, and makes the arena behind it black, since the hub draws no arena. The original spreads the reading of the file over several frames. The port reads the whole entry at once.

The pick reads the lead record the way the loader does: the dome door warp
seeds the lead fighter from the record's live HP `+0x106` (and its maximum
`+0x104`), and `World::exit_muscle_dome` writes the fight's HP back into
`+0x106` before it picks `+0x106 < +0x11C / 2`. The opponent is the one for the current course and round: the arena overlay's `(course, round)` table names an ordinary PROT 867 record.

The native window, the play page and the minigames page run the first visit as the original does. Its states are in
`legaia_engine_minigames::muscle_ringside::FirstVisitHub` - intro strip, wall
rising under it, title zoom, course card (`FUN_801D042C`), wall draining, then
states `0x14..0x16`, where a first visit's `0x14` raises nothing (it tests the
latch, `0x801CFEEC`, and passes straight to `0x15`), so the first ROUND card
plays over black. Each frame is built by
`legaia_engine_ui::ringside_backdrop::first_visit_hub_draw`: the wall tiles,
then the shade (`backdrop_shade`, the `FUN_801D1610` port), then the screens of the current state in drawing order. The native window and the play page start it when the world enters and leaves a round. The standalone minigames page runs the same states through `muscle_first_visit_json` and changes to its own ROUND banner at state `0x15`.

The shade is subtractive (`B - F`, draw-mode tpage `0x46`), and all three programs subtract it one display row at a time, with that row's Gouraud value. The GPU blends at the framebuffer's 5 bits (`F >> 3` steps). The play hosts
take the rows from `muscle_hub_sprites`: the native window through the sprite
pass's `ABR 2` pipeline (`OverlayBlendSpan` in `legaia-engine-render`), which
switches equation mid-list, the play page as flat `ABR 2` screen primitives;
either way the shade stays between the wall tiles and the screens over them.
The standalone minigames page reads back the pixels of its 2D layer and subtracts the shade row by row, with a minimum of zero (`subtractShade` in
`minigame-muscle.js`).

The subtraction runs at the framebuffer's 5 bits. The packet's draw mode
`0x46` leaves dither off, so the GPU drops the Gouraud value's low 3 bits
before `B - F`, and both hosts take each row's `F` as `F & !7`: an 8-bit `F`
takes one 5-bit step more off the wall on most rows, the brick wall reading
a step dark against `minigame_muscle_dome_retail_title`.

The hub records also have a vertical gradient between two colours (for the course title, from dark at the top to brighter than neutral at the bottom), and the GPU multiplies each display row by its Gouraud colour.
The native window's sprite renderer has one colour per draw, so it draws a packet with a gradient as one draw per display row, each with the texel row that the GPU would use; the pages build the same ramp into the sprite they draw
(`modulatedSprite` in `site-util.js`).

### Which hub packets blend

The hub emitters mark every variant packet semi-transparent - variant 1 with
ABR 1 (`B + F`), variant 2 with ABR 2 (`B - F`) through `clut + 1` - and the
GPU applies the equation only to texels whose CLUT colour has STP (bit 15) set. The **file** is not what decides that. The arena's entry routine
`FUN_801CEA6C` sets the upload STP flag `_DAT_8007B998` (`sw s2,-0x4668(v0)`
with `s2 = 1` at `0x801CEB00`, the delay slot of the `jal 0x80020DE0` that
reads the dome data), so `FUN_800198E0` writes the hub CLUTs as `entry |
0x8000` for every non-zero entry. A VRAM capture from the dome shows this on rows 502 and 503, although the file has STP on only four row-502
palettes (`0`, `2`, `6`, `8`).

So every hub variant packet blends. The variant-2 packet uses an all-white palette (the `clut + 1` sibling: `7` under `6`, `9` under `8`, row
503's `1` under `0`), and `B - white` clamps to black under every texel it
covers; the variant-1 packet then adds the picture's own colours to that black. The pair therefore looks like an opaque picture, including the plate behind each tally label. Taking the file's classes for the
GPU's drew the knockout opaque instead, as solid white plates, and the
additive face over white stayed white: the "white blocks" the INTERVAL tally
labels showed on every host.

`legaia_minigame_formats::muscle_dome::hub_page_tims` is the decoder used by the native window, the play page and the minigames page, and it applies the upload STP. `ringside_backdrop::HubPaletteStp` classifies its palettes and gives the blend equation of each quad. A browser canvas has no subtractive blending, so the browser pages draw an ABR 2 hub quad as a black silhouette of the sprite, which is the same result for a white palette at full fade. The test is `crates/web-viewer/tests/hub_palette_stp_real.rs`.

Two waits in the first visit come from the hub's own sound. Arms `3`, `4`
and `0x16` wait for `_DAT_8007BC20`, the word that is non-zero **while a CD-XA clip plays**: the clip
starter `FUN_8003D53C` raises it (`li s1,2` / `sw s1,0x908(gp)` at
`0x8003D658`), and the hub starts two lines itself - `FUN_8003D53C(0x1E,
0xB, 0xA9)` on the first tick of state `0` and `FUN_8003D53C(0x1F, round, 0x54)` on the first tick of state `0x15`, where `round` is `(_DAT_8007BAC0 - 1) & 0xF` (`0` on a first
visit). So the title zoom, the course card and the fight start wait for the
announcer to finish. `FirstVisitHub` keeps the word set for the number of frames it takes to read the clip, as for battle voices, and passes each start to the program's XA player (`take_xa`). Arm `6` holds on `_DAT_8007B648 == 0x80`, which is the
state byte of the SCUS loader `FUN_80052770`: state `4` clears it to start a load, and the loader writes `0x80` when the drive is idle (`0x8005285C`, `0x80052F14`), a tick or two later and well before state `5` ends. The port loads at once, so it does not need this wait.

<a id="the-hub-screens-share-one-ot-slot"></a>

### Drawing order

Every packet of the hub is linked at slot `3` of the ordering table (`DAT_801D1AA8` is reset to `3` after each packet). `FUN_8003D2C4` adds a packet at the front of the slot, so the last packet added is the first drawn. The course card, the title art and the
ROUND banner each draw a variant-2 copy (`clut + 1`, marked ABR 2) and a
variant-1 copy (marked ABR 1) of the same record: emitted variant 1 first,
they paint variant 2 underneath. The marks are what the GPU draws: the uploaded
CLUTs carry STP, so the variant-2 copy knocks the area out to black and the
variant-1 face adds over it
([which hub packets blend](#which-hub-packets-blend)). `muscle_dome_hud::hub_screen_quads` takes draws in
emit order and returns paint order. Painted in emit
order, the shadow lands over the face, and title art
listed shadow-first leaves the face inheriting the shadow's write-back
into record 4 (`semi = 1`, page `2`); retail clears that byte before each face
draw (`sb zero,0x176b` at `0x801CFAF8`), and `title_art_quads` does too.

The ROUND card is shown once per round, as retail's states `0x15` / `0x16`
run it once. A re-entered hub plays it over the still, and the leg the player
then walks into through the dome door no longer raises it a second time
(`muscle_ringside::leg_open_raises_round_card`).

<a id="why-it-has-no-magic"></a>

## Missing header

Nothing in the entry identifies it. Length is the only structural statement it
makes, and `0x28000` is not distinctive on its own, so
`legaia_minigame_formats::ringside_still::has_still_shape` is a length test and the
selection is by PROT index.  A still and any other raw 16bpp VRAM region are the same
bytes.

## See also

- [`tim.md`](tim.md) - the headered form the same pixels take everywhere else.
- [`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md) - the
  owning module and the rest of its bundle.
- [`renderer.md`](../subsystems/renderer.md) - the primitive vocabulary the two
  quads above are written in.
- [`byte-accounting.md`](../tooling/byte-accounting.md) - `asset account 1221`
  credits the four bands.
