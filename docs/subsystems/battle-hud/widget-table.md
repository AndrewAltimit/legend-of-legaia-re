# Battle HUD: the widget-class table

Part of [the battle HUD and screen chrome](../battle-hud.md): the record layout, packed CLUT addresses, chains, classes and the badge sheet.

Every sprite the chrome draws comes out of one array: the widget-class table at
`SCUS_942.54` VA `0x800732A4`, `0x0C` bytes per record, `0x9D` records. The
run's end is structural: `0x800732A4 + 0x9D * 0x0C` is exactly `0x80073A00`,
the frame tile-set pool the class arms read next. Parser
`legaia_ui_formats::ui_widgets`; disc-gated oracle
`crates/ui-formats/tests/ui_widgets_real.rs`.

A placement record's two frame-style bytes are indices into this table. Style
`0x01` is widget record `0x01`, the blue plate body; style `0x02` is record
`0x02`, the carved-gold one. The join holds for all 103 initialised placement
records: every style byte names a real widget record, and each named surface
resolves to the art the packets drew.

## Record layout

| Offset | Type | Field |
|---|---|---|
| `+0x00` | u8 | frame **class** - which layout arm draws it (`0..=6`, jump table `0x80010D18`) |
| `+0x01` | u8 | **tile-set** index into the frame pool at `0x80073A00` |
| `+0x02` | i8 | **chain delta** to the next record in this widget; `0` ends the run |
| `+0x03` | u8 | **palette** byte - bit 7 semi-transparent, the rest a packed CLUT address |
| `+0x04`..`+0x07` | u8 x4 | source rect `u`, `v`, `w`, `h` on the system-UI sheet |
| `+0x08` / `+0x0A` | i16 | seat bias `dx` / `dy` |

Two SCUS routines read it:

| Routine | Draws | Bias |
|---|---|---|
| `FUN_8002C488(x, y, id)` (`ghidra/scripts/funcs/8002c488.txt`) | exactly one sprite at the caller's `(x, y)` | never applies `+0x08` / `+0x0A` |
| `FUN_8002C69C(x, y, w, h)` (`ghidra/scripts/funcs/8002c69c.txt`), the `POLY_FT4` / `SPRT` emitter | a sized widget, record index in `gp+0x14C` | applies the bias, then follows the chain |

The chain loop in `FUN_8002C69C` is `lb v1, 0x2(s7)` at `0x8002FF00`, `addu`
into the index, and re-entry at `0x8002C780` unless the delta is zero.

The `(x, y)` it is called with is the **glyph pen** - the content box's
`(x, y - 2)` - and the bias converts pen to frame origin. The plate run's
`(-8, -4)` takes the plaque's pen `(16, 12)` to the plate at `(8, 8)`, and the
framed window's `(-8, -8)` takes a banner pen `(16, 12)` to a frame at
`(8, 4)`. Both are packet-confirmed.

Because of that split, the status marker's offset `pen + (0x3B, 2)` comes from its caller `FUN_8002C2E4`, while the roster panel's `HP` label lands at `pen + (-1, 17)` because record `0x07` carries it.

## Palette byte

<a id="the-palette-byte-is-a-packed-clut-address"></a>

Both routines decode `+0x03` with the same six instructions, and it has two
forms:

```text
bit 6 clear:  CBA  = 0x7FC0 + (b & 0x3F)      -> VRAM row 511, x = (b & 0x3F) * 16
bit 6 set:    fb_y = 498 + ((b & 0x3F) >> 2)
              fb_x = 896 + (b & 3) * 16
```

The first form is the system-UI sheet's own sub-palette strip on VRAM row 511
(blue is sub-palette 4, carved gold 12, the marbled panel 0). The second
addresses a separate 4-wide block of CLUTs at VRAM `(896.., 498..501)`, which
the [element badges](#the-element-badges-and-their-per-badge-palette) use.

Bit 7 selects the GP0 code: `0x66` (semi-transparent sprite) instead of `0x64`
(opaque). The packet word is `0x64808080` / `0x66808080` (`0x8002C4C0`,
`0x8002C5C4..0x8002C5CC`) - colour `0x808080`, the neutral multiply, so a
widget sprite shows its palette colours unchanged.

## Record chains

<a id="chains-a-widget-is-a-run-of-records"></a>

`+0x02` is a signed hop, so one style draws several sprites:

| Style | Chain | What it lays out |
|---|---|---|
| `0x2B` | `0x2B → 0x2C → 0x2D → 0x2E → 0x2F` | the active-actor bar: `HP` label `(+64, +2)`, `/` `(+120, -4)`, `MP` label `(+176, +2)`, `/` `(+224, -4)`, then the blue plate body |
| `0x07` | `0x07 → 0x08 → 0x09` | a roster panel: `HP` row `(-1, +17)`, `MP` row `(-1, +32)`, then the 102x48 marbled plate at `(-5, -4)` |
| `0x33` / `0x34` / `0x35` | `→ 0x41 → 0x42 → 0x08 → 0x09` | the same panel with its level / status marker, one style per party slot |

Against the bar's pen `(16, 192)` those biases give `(80, 194)`, `(136, 188)`,
`(192, 194)`, `(240, 188)` - the four seats the packets carry.

## Classes and the frame pool

The class byte picks the layout arm. Two matter for the battle screen:

- **class 3**, the rounded plate run. It reads a `(left cap, right cap)`
  quad pair from `0x80073A60 + tileset * 8`; tile-set 3 gives
  `(208, 0, 8, 20)` / `(216, 0, 8, 20)` (blue) and tile-set 4
  `(208, 64, ...)` / `(216, 64, ...)` (gold). Body tiles come from the record's
  own rect. Tile-set `0` is the sentinel the arm skips, so a cap-less run is
  expressible.
- **class 0**, the rectangular 9-slice window. It reads eight quads from
  `0x80073A00 + tileset * 0x20` in the order top-left, top-right, bottom-left,
  bottom-right, top, bottom, left, right. Tile-set 0 is the gold border: 4x4
  corners and 24x4 / 4x24 edges cut from one 32x32 patch at texels `(160, 0)`.

A cap pair is the last two quads of a frame set, which is why `0x80073A60` sits
three tile-sets into the pool.

## The status-element badge sheet

Each ailment shows as a word tag beside the member's name. The nine ids the status ladder emits, `0x18..=0x20`, are 48x16 cells in a two-column block on the system-UI sheet, each with its own row-511 sub-palette:

| Sprite | Mask tested | Sheet cell | Sub-palette | Reads |
|---|---|---|---|---|
| `0x18` | `0x0001` | `(0, 48)` | 9 | `Venom` |
| `0x19` | `0x0002` | `(48, 48)` | 10 | `Toxic` |
| `0x1A` | `0x0004` | `(48, 80)` | 16 | `Stone` |
| `0x1B` | `0x0078` | `(48, 112)` | 14 | `Rot` |
| `0x1C` | `0x0380` | `(0, 96)` | 17 | `Rage` |
| `0x1D` | `0x0400` | `(0, 64)` | 11 | `Numb` |
| `0x1E` | `0x0800` | `(0, 80)` | 15 | `Sleep` |
| `0x1F` | `0x1000` | `(48, 64)` | 13 | `Curse` |
| `0x20` | HP `== 0` | `(48, 96)` | 18 | `Faint` |

The block's tenth cell (`(0, 112)`) is other art. The
no-ailment marker, sprite `0x0A`, is a plain 16x10 `LV` label at `(192, 86)` on
sub-palette 1, the same label set as `HP` and `MP`.

### Sub-palettes 16 to 18

They come from a second file. The system-UI sheet's own CLUT
block is `16 x 16` at VRAM `(0, 511)` - sub-palettes 0..15 and no more.
Sub-palettes 16 / 17 / 18 come from a separate **CLUT-only TIM** immediately
before it at `PROT.DAT[0x1858]` (`0x1858 + 0x88 == 0x18E0`), whose block is
`16 x 3` at VRAM `(256, 511)` (so the strip runs to VRAM x 288) and whose image
block is a four-word stub. An atlas bake rooted at the sheet cannot see it,
which is why the port's badge accessor answers per cell. Constants and bake:
`engine-menus::save_menu_atlas::SYSTEM_UI_CLUT_EXT_TIM_OFFSET`.

## The element badges and their per-badge palette

A monster's element badge is drawn inside its name plaque. The badge strip is eight consecutive records, `0x8B..=0x92`: `20 x 12` at a
32-texel pitch from `u = 6`, row `v = 192`. Their palette bytes are
`0x40 + index`, and the bit-6 decode turns that walking byte into a 4-wide by
2-tall block of CLUTs:

```text
badge i -> palette 0x40 + i -> CLUT ( 896 + (i % 4) * 16 , 498 + i / 4 )
```

This reproduces every captured pair - `u = 6` with `(896, 498)`, `38` with
`(912, 498)`, `166` with `(912, 499)`, `230` with `(944, 499)`. The low two bits
of the index pick the column and the next two the row, so only the colour changes per element.

A sibling strip of eight *winged* badges lives at `0x94..=0x9B`, `28 x 12` from
`u = 2` on row `v = 208`, on the second CLUT block (`0x48 + index`, rows
500 / 501 - byte-identical to 498 / 499 in a live frame). Record `0x9B` is an exception: it reads `v = 192`, so the eighth wide badge samples the
square-framed art on the plain row. The winged eighth badge exists in VRAM and
no record selects it.

### Where the badge art is stored

Neither strip's texels are on the system-UI sheet. Rows `v = 192` and
`v = 208` are past that TIM's 192 and belong to the extension strip that continues the page at VRAM `(896, 448)`
(`title_pak::OVERLAY_SYSTEM_UI_EXT_TIM_OFFSET`, strip `v` = sheet `V - 192`).
Each of the four CLUT rows `498..501` is a whole sibling TIM of its own -
`0x10178` / `0x100D0` / `0x10028` / `0xFF80` - so a badge's palette is
`(row TIM, index & 3)`. The port bakes the plain eight from the first two
(`save_menu_atlas::add_element_badge_sprites`); the winged four on row 500 are
already baked as the status screen's ATR icons, which is the same art.

<a id="the-selector-is-markup-in-the-monsters-own-name"></a>

### How a badge is selected

The badge is chosen by markup in the monster's own name; no code computes a badge id. It is the `^`-plus-letter escape the archive name carries
([monster record](../battle.md#monster-record-source-layout)), so the plaque draws
whatever badge its string names and nothing when the string has none. A census
of the decoded blocks (`asset monster-archive --dump-block`, all 186 populated
slots):

- **64 of 186** names begin with `5E` (`^`) plus a letter; the other **122** do
  not, and those actors wear no badge.
- The caret letter matches the record's element byte `+0x1D` one for one, with no exceptions:

  | Letter | Element byte | Element | Count |
  |---|---|---|---|
  | `^A` | 2 | Fire | 9 |
  | `^B` | 4 | Thunder | 9 |
  | `^C` | 3 | Wind | 9 |
  | `^D` | 1 | Water | 9 |
  | `^E` | 0 | Earth | 9 |
  | `^F` | 5 | Light | 12 |
  | `^G` | 6 | Dark | 6 |
  | `^H` | 7 | Neutral | 1 |

- Thirteen records carry element `7`; exactly one of them carries `^H`, and the other twelve carry no escape and draw nothing. The badge therefore follows the name and not the element byte.

Two escape encodings coexist. The **archive name's** badge prefix is plain
ASCII `^` (`5E`) plus a letter, verbatim in the decoded block and copied
verbatim into the actor's display-name buffer `+0x1BC`. The `0xCE`-lead form is the runtime-composed HUD label string (actor `+0x29`, an icon index then the
text), where the text engine carries the leading `^X` as the `0xCE` icon escape
(`0xCE 0x14 0x20 'G' ...` for `^A Gimard`).

**Port.** The plaque widens by `20 + 5` exactly as `name_plaque` lays out, and
the geometry and palette decode are disc-read. Both plaques that carry a badge -
the top-left actor plaque (`battle_hud::battle_plaque_element_badge`) and the
bottom-right target plaque (`battle_hud::battle_target_plaque`) - read the caret
letter `legaia_actor_formats::monster_archive` lifts off the name
(`MonsterDef::plaque_badge`), never the `+0x1D` element byte. Reading the
element byte would give Fire Gimard (element `2`) strip cell `2`, the green
Wind badge, and would badge every unescaped monster where retail draws
`Skeleton A` bare.

## Save-slot portrait ids

<a id="four-ids-are-not-on-this-sheet-at-all---they-are-the-save-slot-portraits"></a>

`FUN_8002C488` has a second arm for ids `0x86`, `0x87`, `0x88` and `0x8A`. They
draw through texture page `0x1F` (VRAM `(960, 256)`) instead of `0x1E`
(`(896, 256)`), take their CLUT from the four-word side table at `0x80073DB8`
instead of their palette byte, and are the only ids whose `+0x08` / `+0x0A` bias
appears on the single-sprite path. Only `0x8A` carries a non-zero one,
`(-8, -8)`, which centres the 32x32 frame on the seat a 16x16 face takes.

The side table reads `(976, 304)`, `(976, 305)`, `(976, 306)`, `(976, 307)`. The
records' rects (`(64|80|96, 0, 16, 16)` and `(64, 16, 32, 32)`) address VRAM
`x = 976 + u/4` at 4bpp, i.e. `(976..988, 256..272)` and `(976..984, 272..304)`.
Those are the framebuffer coordinates of the four load-screen TIMs at
`PROT.DAT[0x1AC90]` and `[0x1AED0]` - the three party-member face portraits and
the empty-cell frame the save-slot grid draws
(`title_pak::OVERLAY_LOAD_PORTRAIT_TIM_OFFSET`, port `engine-ui::title_save::slot_grid`).
