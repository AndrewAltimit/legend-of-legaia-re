# Dialog font (proportional Latin)

The proportional sans-serif font used by the dialog box, the field menu and most in-game UI text. Its glyphs are one 4bpp texture page that sits in VRAM for the whole game; the per-character advance widths and the inline icon ("escape") table are static data in `SCUS_942.54`. This page covers the data, how the retail renderer measures and paces a line, the accented cells each regional build carries, and the accent font the translation tools write.

## At a glance

| Piece | Location | Size | Confidence |
|---|---|---|---|
| Glyph page (TIM) | `PROT.DAT` file offset `0x7F40`; VRAM `(896, 0)..(960, 256)` | 256x256 px 4bpp, 16x16 cells | Confirmed |
| Width table | SCUS `0x80073F1C` | `u8[256]`, indexed by character byte | Confirmed |
| Escape table | SCUS `0x80074050` | 38 x 4-byte records, indexed by the byte after `0xCE` | Confirmed |
| Text CLUTs | VRAM `(96 + 16*i, 510)` | sixteen 16-colour palettes | Confirmed |
| Renderer | `FUN_80036888` (draw), `FUN_80036514` (expand), `FUN_80035F04` (pixel measure), `FUN_80036044` (glyph count) | - | Confirmed |
| Parser / layout | `crates/font` (`legaia_font`) | - | - |

```mermaid
flowchart LR
    src["Source string"] --> exp["FUN_80036514: expand ^X, 0xFF, name substitutions"]
    exp --> buf["Line buffer 0x800740EC"]
    buf --> draw["FUN_80036888: per-byte loop"]
    draw -- "glyph byte" --> sprite["GP0 0x64 sprite, 14x15, from the font page"]
    draw -- "0xCE n" --> esc["Escape table: icon sprite or number"]
    draw -- "0xCF n" --> clut["CLUT index DAT_8007B454"]
    sprite --> adv["pen += widths[c] + DAT_800740E8 + 1"]
```

### On-disc carrier

The glyph tile-page is a plain PSX TIM at **`PROT.DAT` file offset `0x7F40`**: a
4bpp image whose framebuffer is `(896, 0)`, `64` halfwords wide × `256` tall
(= 256×256 4bpp pixels), with a 16-entry CLUT block declaring destination
`(0, 510)`. The font page uses only three palette indices: `0` = transparent
background, `14` = the `(32,32,32)` drop-shadow, `15` = the glyph fill.

A text ink is a CLUT pick (`DAT_8007B454`, CLUT `(96 + 16 * ink, 510)`), and each of those
CLUTs has its own shadow colour in entry 14 and the fill in entry 15, so the shadow changes with the ink. Read off a retail frame's VRAM
(5-bit):

| Ink | Fill (entry 15) | Shadow (entry 14) | Where |
|---|---|---|---|
| 0 | `(16, 16, 16)` | `(4, 4, 4)` | a list's unfocused rows |
| 1 | `(13, 13, 28)` | `(3, 3, 5)` | |
| 2 | `(28, 4, 0)` | `(8, 4, 4)` | the downed / 0-HP tier |
| 3 | `(28, 13, 28)` | `(8, 2, 8)` | the status-lock tier |
| 4 | `(13, 27, 13)` | `(3, 8, 3)` | skill passives, `MP Used` |
| 5 | `(8, 27, 27)` | `(4, 8, 8)` | teal labels (options' Dual Shock rows) |
| 6 | `(28, 21, 0)` | `(8, 8, 4)` | gold values, the caution tier |
| 7 | `(25, 25, 25)` | `(4, 4, 4)` | dialogue, menu text, every battle caption |
| 8 | `(25, 25, 25)` | `(14, 14, 14)` | |
| 9 | `(27, 11, 0)` | `(8, 6, 3)` | the danger tier |

The engine’s stencil atlas stores the fill in white and marks each shadow texel
with alpha `legaia_font::FONT_SHADOW_ALPHA`; the overlay tint
(`legaia_render_kernels::ui_tint`) draws a marked texel under a known ink as
that ink's own entry 14, and under any other tint as the opaque grey
`FONT_SHADOW_TEXEL`. Ink 8 shares ink 7's fill and is not in the table: an
engine ink of that grey is ink 7.

This means the font is decodable **straight from the disc, no save state
required** - `legaia_font::Font::from_disc_tim_and_scus` reads this TIM plus the
SCUS width table and produces the same whitewashed atlas the save-state
extraction (`font-extract`) yields. Pinned by a PROT.DAT-wide TIM scan for that
framebuffer (constant `legaia_font::FONT_TIM_PROT_DAT_OFFSET`), byte-verified
against `extracted/font/dialog_font_atlas.png`
(`font::disc_font_matches_extracted_artifacts`).

## Glyph layout in VRAM

Format: 4bpp indexed, 16-pixel × 16-pixel cells, 16 columns × 14 rows = 224 cells. Cell `c` (for character byte `c` in the range `0x20..=0xFF`) lives at:

```
U = (c & 0x0F) * 16
V = (c & 0xF0) - 0x20
```

Drawn region within each cell is 14 pixels wide × 15 pixels tall (`W=0x0E`, `H=0x0F` in the GP0 0x64 packet). The remaining 2 pixels of width and 1 pixel of height per cell are inter-glyph guard space.

Character codes `0x00..=0x1F` are reserved for control / escape bytes (`0x7C` newline, `0xCE` escape prefix, `0xCF` color change, `0x20` space) - they do not have glyphs.

## Width table (advance lookup)

```
0x80073F1C  u8 widths[256]
```

256 bytes, indexed by character byte. The advance for character `c` is computed as:

```
advance = widths[c] + DAT_800740E8 + 1
```

where `DAT_800740E8` is a per-call padding override, reset to zero at the end of each render call. Menus and battle draw with it at zero; the field dialog pager `FUN_801D84D0` stores `1` before every row it draws (`0x801D97D8`) and before every option-picker label (`0x801D9B78`), so dialogue runs one pixel wider per glyph than the same text in a menu (see [Line width and wrapping](#line-width-and-wrapping)). The trailing `+1` is a fixed inter-character gap. The port lays a dialogue row out through `Font::layout_padded` at `measure::DIALOG_GLYPH_PAD` in the builders both play hosts draw with (`engine_ui::dialog_reading_box_text_draws_for`, `dialog_picker_label_draws_for`).

A string whose first byte is below `0x20` draws nothing: `FUN_80036888` tests
it before the expander runs (`sltiu v0,v0,0x20` at `0x800368C4`) and returns
`0`. That is what a `0x1F` dialogue lead hits, and why `FUN_8003CD00` steps past
the lead before drawing a segment.

The advance is applied by the **common tail** of `FUN_80036888`'s per-byte loop
(body `0x80036B9C`), which every byte reaches except the four control bytes
`0x00` / `0x7C` / `0xCE` / `0xCF`. The space byte `0x20` branches around the
sprite emit only - it still takes the advance, so a run of spaces measures
`n * (widths[0x20] + 1)`. The table is addressed in biased form
(`0x80073F3C` indexed by `c`, loaded at `-0x20`), which is the same
`0x80073F1C + c` the doc quotes above.

A whole line's pixel width is therefore the sum of its per-byte advances, with nothing
added per line. `"Do not remove MEMORY
CARD"` (the save screen's memory-card warning) measures **164 px**; the engine
asserts that number against a disc-decoded font in
`engine-session/tests/dialog_font_metrics.rs`.

Bytes `widths[0x00..=0x1F]` overlap with three actor-name strings ("Meta", "Terra", "Ozma") that live at `0x80073F24..0x80073F3B`; only entries `0x20..=0xFF` are meaningful for glyph advance.

Sample widths from the table:

| `c` | char | width |
|---|---|---|
| `0x20` | ` ` | 4 |
| `0x21` | `!` | 4 |
| `0x41` | `A` | 7 |
| `0x49` | `I` | 3 |
| `0x4D` | `M` | 8 |
| `0x57` | `W` | 9 |
| `0x69` | `i` | 3 |
| `0x6D` | `m` | 8 |
| `0x7E` | `~` | 9 |

The full table is dumped to `extracted/font/dialog_font_widths.csv` and `extracted/font/dialog_font_metadata.json` as part of the extraction step.

## CLUT

```
VRAM (96, 510)          // CLUT 0 - ink 0
VRAM (96 + 16*i, 510)   // CLUT i - ink i (dialogue and menu text draw in ink 7)
```

Sixteen 16-color CLUTs are placed end-to-end across VRAM Y=510, one every 16 horizontal pixels. The font page reads three entries of each: `0` (transparent), `14` (the drop shadow) and `15` (the glyph fill); the per-ink colours are in the table under [On-disc carrier](#on-disc-carrier).

The runtime selects which CLUT to use via `DAT_8007B454`, modifiable inline by the `0xCF` color-change escape (see below). The CLUT word written into the GP0 packet is `DAT_8007B454 + 0x7F86`; the constant `0x7F86` decodes as VRAM CLUT-coords `(96, 510)`, so `DAT_8007B454` is an additive index 0..15.

## Escape table (`0x80074050`)

Triggered by byte `0xCE` in the rendered string. The byte that follows indexes a 4-byte record:

```
struct EscapeEntry {
    i16  string_id;   // 0 = print a number; nonzero = sprite id for FUN_8002C488
    u8   advance_px;  // pixel advance after rendering this escape
    i8   y_offset;    // sprite Y offset from the line top (or counter index when string_id == 0)
};
```

There are 38 entries (table indices `0x00..=0x25`). An operand past `0x25` reads whatever follows the table.

- Sprite escapes (`string_id != 0`): `FUN_80036888` calls `FUN_8002C488(x, y + y_offset, string_id)`. The `string_id` is not a string: it is a **UI-icon sprite id** into the 12-byte records at `0x800732A4` (U/V/W/H and a CLUT byte; the record layout and the CLUT-byte encoding are in [`field-menu.md`](../subsystems/field-menu.md)). None of the ids here takes the special `0x86..=0x88` / `0x8A` path.
- Number escapes (`string_id == 0`): the renderer prints the signed halfword at `0x801C6460 + y_offset * 2` through `FUN_80034B78` (`0x80036A54..0x80036A94`),
  only for `y_offset < 4` (`slti v0,v1,0x4` at `0x80036A6C`); a larger operand draws nothing and advances nothing.
  The pen then moves `8` px per digit, the digit count found by comparing the value with a series of thresholds (`0x80036A9C..0x80036B0C`). That array is the field VM's script-counter slot table, written by `4C CA/CB/CC` ([`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md)). The writer is called with a minimum width of `0`, suppresses leading zeros and always draws the units digit, so any value `<= 0` prints a single `0`. On the disc only `0x0B` and `0x0E` occur, in the `koin1` and `koin3` dialogue.
  The port resolves them when a box opens (`World::dialog_substitutions` -> `dialog::script_counter_digits`), keeps the number in the page as one `0xCE, 0xF0 + digit` pair per digit (`legaia_font::numeral_escape_run`, still one reveal unit), and the pager row draw `dialog_row_draws_into` puts a menu-numeral cell at the pen for each and steps 8 px, as the writer does. `crates/retail-exec/tests/text_writer.rs` checks the draws against retail's.

The sprites decode against the **system-UI sheet** at VRAM `(896, 256)`: its UVs land on the icons there and on accent-glyph cells in the font page. The sprite carries no texture page of its own, and the `DR_MODE` for the font page (tpage `0xE`) that `FUN_80036888` links at `0x800369B8` goes into the same OT slot *before* the sprite, which the slot's head insertion makes execute after it. Every texel and palette sits in the boot-resident TIMs at the head of `PROT.DAT` (the system-UI sheet at `0x018E0`, a one-palette TIM at `0x07B00` for CLUT byte `0x13`, and the four row-498..501 palette TIMs at `0x10178` / `0x100D0` / `0x10028` / `0x0FF80`). Decoder `legaia_font::escape_icons`.

The port draws them through the shared layout: `Font::with_escape_icons` appends the decoded sprites below the glyph cells, `Font::layout` places a sprite escape at the pen `y_offset` down and advances by the table's width (no inter-glyph spacing, `0x80036A10`), and `text_draws_for` draws it untinted, since `FUN_8002C488` draws it at `0x808080` for every ink. Every host font attaches them (the native boot font, the play page, the minigames page), and the dialog panel keeps the escape pair in its page - one typewriter unit - so the reading box draws it too.

| Index | Sprite id | Size | Advance | `y_offset` | Draws |
|---|---|---|---|---|---|
| `0x00..=0x07` | 55..62 | 16x16 | 16 | -2 | Controller buttons: X, Circle, Square, Triangle, R1, R2, L1, L2 |
| `0x08` | 98 | 12x12 | 12 | +2 | `G` gold badge |
| `0x09` / `0x0A` | 132 / 133 | 12x12 | 12 | 0 | `I` (one target) / `A` (all targets) badges |
| `0x0B..=0x0E` | 0 | - | 8 per digit | 0..3 | Script counter `0..3` as a number |
| `0x0F` | 137 | 38x12 | 38 | 0 | "Ra-Seru" in Japanese kana, a text sprite |
| `0x10..=0x13` | 36, 34, 35, 37 | 12x12 | 12 | 0 | Equip-slot icons: arms (fist), head (helmet), body (armor), legs (boot) |
| `0x14..=0x1A` | 139..145 | 20x12 | 20 | 0 | Element plates: fire, thunder, wind, water, earth, light, dark |
| `0x1B` | 146 | 20x12 | 20 | 0 | Monster plate |
| `0x1C` | 147 | 12x12 | 20 | 0 | A 12 px window at U 0 of the plate row, fire palette: the fire plate's left edge (`0x14` reads from U 6) |
| `0x1D..=0x23` | 148..154 | 28x12 | 28 | 0 | Winged element icons, same order as `0x14..=0x1A` |
| `0x24` | 155 | 28x12 | 28 | 0 | The monster plate read 28 px wide from U 226 (`0x1B` reads 20 px from U 230), palette `0x4F` |
| `0x25` | 156 | 28x12 | 28 | 0 | The fire plate read 28 px wide from U 0, fire palette |

The advance column is the retail table's; the measurer (`legaia_font::measure`) reads it from the same table. The numeric escapes advance `8` px per digit when drawn - see [What a line measures](#what-a-line-measures).

### Symbol names and aliases

The translation pipeline names every entry once, in `legaia_translate::symbols::SYMBOLS`: a human name for the translation workbench's symbol palette and a readable alias a pack may type in place of the hex token (`{btn:x}` = `{ce:00}`, `{icon:fire}` = `{ce:14}`, `{num:0}` = `{ce:0b}`). The alias encodes to the same two bytes, and export always writes `{ce:NN}`; the alias list is on [the pack-format page](../tooling/translation/pack-format.md#symbols).

The first list of these symbols was contributed by **Henrique Stanke Scandelari (Stann0x, [github.com/Stann0xus](https://github.com/Stann0xus))** while working on a Brazilian Portuguese translation. Checked sprite by sprite against the disc, it agrees on every icon it names; the disc gives three more details:

- `0x0B..=0x0E` are not empty: they print a number (a script counter), which is invisible in a text dump because the entry has no sprite.
- `0x1C` looks broken because its record reads 12 px of the element-plate row from U 0, which catches the fire plate's left edge.
- `0x24` and `0x25` exist (the table has 38 entries): wider reads of the monster and fire plates.

## Rendering pipeline

| Step | Function | Notes |
|---|---|---|
| Source preprocessor | `FUN_80036514` | Expands authoring-time `^X` (0x5E) escapes into runtime `0xCE (X-0x2D)` escape stream. |
| Typewriter glyph count | `FUN_80036044` | Called from `FUN_8003CC98`. Counts the units a typewriter reveal steps through; it neither measures pixels nor wraps. |
| Single-line renderer | `FUN_80036888` | Iterates bytes, dispatches escapes, emits one GP0 0x64 sprite per glyph. |
| Draw and count | `FUN_8003CC98` | `FUN_80036044` + `FUN_80036888`: draws one string, returns its glyph count. |
| Text-actor tick | `FUN_80031D00` | Per-actor text rendering; uses an alternate width-bucketed glyph layout for HUD/status numbers (column-0 stride 8 px, height 12 px) - see `DAT_80073DCC`. |

Per-glyph GP0 packet (variable-size textured rectangle, opaque, with raw-texture color):

```
[0x04 00 00 00]              // OT-list terminator
[0x64 80 80 80]              // cmd 0x64 + RGB shading
[i16 X][i16 Y]               // top-left in screen coords
[u8 U][u8 V][u16 CLUT]       // U,V within texture page; CLUT word
[u16 W=14][u16 H=15]         // sprite size in pixels
```

The texture page is set earlier by a separate GP0 0xE1 (DRAWMODE) primitive - it is not embedded in the per-glyph packet.

## Inline control bytes

| Byte | Operand | Meaning |
|---|---|---|
| `0x20` | - | Space. No glyph; advance X like any glyph, `widths[0x20] + DAT_800740E8 + 1`. |
| `0x7C` | - | Newline. Advance Y by 14 px; reset X to line-start. |
| `0xCE` | u8 | Escape - index into the table at `0x80074050`. |
| `0xCF` | u8 | Color change. Sets `DAT_8007B454` (CLUT additive index 0..15) for the glyphs after it; the field pager restages `7` once a frame before its rows, so an ink carries from row to row ([speaker tags](mes.md#colour-pairs-and-the-speaker-tag)). |
| `0x00` | - | String terminator. |
| any other `0x21..=0xFF` | - | Glyph: emit one sprite via the formula above. |

## Provenance

| Subject | Source |
|---|---|
| Width table location + indexing | `FUN_80036888` `0x80036BA8..0x80036BCC`: base `0x80073F3C`, `lbu v1,-0x20(v1)`, plus the word `0x800740E8` plus `1` |
| Glyph U/V formula | `FUN_80036888` `0x80036B44..0x80036B70`: `andi 0xf` / `sll 4` -> `sb 0xc` (U); `andi 0xf0` / `addiu -0x20` -> `sb 0xd` (V); `W = 0xE` at `0x80036B5C`, `H = 0xF` at `0x80036B78` |
| GP0 packet shape | `ghidra/scripts/funcs/8003c11c.txt` (the simpler text-actor renderer with the same packet layout) |
| Escape table location + entry layout | `FUN_80036888` `0x80036968..0x80036984`: base `0x80074050`, `index * 4`, `lh` `+0` (sprite id); `lb` `+3` (`0x800369E4`), `lbu` `+2` advance (`0x80036A04`) |
| Escape sprite draw + number branch | `FUN_80036888` (`0x8003696C..0x800369EC` sprite call, `0x80036A54..0x80036A94` counter read at `0x801C6460`, digit advance `0x80036A9C..0x80036B0C`); sprite records + CLUT byte `ghidra/scripts/funcs/8002c488.txt` |
| CLUT base | `FUN_80036888` `0x80036B74..0x80036B84` (`lhu` `0x8007B454`, `addiu v1,v1,0x7f86`, `sh 0xe`) |
| Color-change escape | `FUN_80036888` `0x80036944..0x8003695C` (`0xCF`: operand `sw` to `0x8007B454`, no unit counted) |
| Author-time `^X` preprocessor | `FUN_80036514` `0x80036550..0x8003657C` (`0x5E` -> `sb 0xce`, operand `+0xD3`; `0xFF` -> `sb 0xcf`) |
| Draw-and-count wrapper | `ghidra/scripts/funcs/8003cc98.txt` |

This renderer chain draws **field dialogue**, which has no dedicated opcode: a
field NPC's text is its inline interaction-script MES (retail `actor[+0x90]`),
shown by the per-frame actor-dialog SM `FUN_80039b7c` + the dialog pager
`FUN_801D84D0`, triggered by the touch / button-press interaction (no opcode;
op `0x3E` with `op0 < 100` is the scripted-battle install, not a talk) - see [`subsystems/script-vm.md` § Field dialogue](../subsystems/script-vm.md#field-dialogue-has-no-opcode).
(`FUN_8001FD44` is not the opener - it is the scene-change packet, reached
by the `0x3F` named scene-change. The
`_DAT_1F800394 |= 0x40` it sets is a scene-transition-pending flag, not a
"dialog active" lock.)

## Line width and wrapping

Byte room is not screen room. A translated line can fit its byte slot and still run past the box it is drawn in, because **no retail text surface wraps**: every line break is an authored `0x7C` or a new `0x1F` dialog line, and an over-long line is drawn in full, over the box frame and off it. `FUN_80036888` has no clip and no width test, and none of its callers measure a line before drawing it.

A string that **opens** below `0x20` draws nothing: the renderer tests the first byte (`sltiu v0,v0,0x20` at `0x800368C4`) and returns `0` before its walk, skipping the glyph-pad clear on the way out, so `DAT_800740E8` keeps its value. Only the first byte is tested; a control byte later in the string is skipped. `Font::layout` rejects the same strings.

Its only bound is `a2`, an optional cap on **units drawn** - the counter steps once per glyph (`0x80036B9C`), per numeric escape (`0x80036B20`) and per `0x7C` break (`0x80036938`), and the loop leaves when it reaches `a2` (`0x80036908..0x80036910`). The typewriter effect uses that cap: the pager passes its reveal counter `_DAT_801F2748` for the row being typed (`lw a2` at `0x801D9720`) and `0` - no cap - for finished rows and every other surface.

### What a line measures

A line's width is its pen advance, computed on the **expanded** string. `FUN_80036888` first runs the source through `FUN_80036514` into the buffer at `0x800740EC`, and then handles each byte:

- Glyph bytes advance `widths[c] + DAT_800740E8 + 1`, spaces included.
- Substitution tokens `0xC1..=0xC5` and `0xC7` are replaced by their text before the walk, so they count at the full width of the inserted text: `0xC1` a party member's display name (record `+0x2A7`; argument `0x63` = the character `DAT_80084597` names), `0xC2` / `0xC4` an item name (`0x8007436C + id*0xC`), `0xC3` a spell name (`0x800754D0 + id*0xC`), `0xC5` an arts name (the `0x80075EC4` table, 20-byte stride, matched on `[character, art]`), `0xC7` one of the 8-byte SCUS names at `0x80073F24`. A `0xC1` inside a spliced string is expanded once more; no other nested token is.
- `0xC0` and `0xC6` have no case in the expander's jump table (`0x80036694` branches them to the copy loop at `0x800367D0`), so they insert whatever the previous token pointed at. Treat them as undefined.
- `0xCE` escapes advance the table's `+2` byte for a string escape. A numeric escape (`string_id == 0`) draws through `FUN_80034B78` and advances `8` px per digit - not the table's `32`, which only the measurer `FUN_80035F04` uses.
- `0xCF` (and its author alias `0xFF`) changes ink and adds nothing.

`FUN_80036044` is not a width. It returns the string's **glyph count** - one per glyph, `0x7C` or `0xCE`, zero per `0xCF`, and the inserted length per substitution; the typewriter reveal counts in these units (`FUN_80036888`'s third argument caps the count drawn). Retail's pixel measurer is `FUN_80035F04`: the same expansion into a 256-byte stack buffer, then the widest `0x7C`-separated line. The count is ported as `legaia_font::typewriter_glyph_count`; the pager's end-of-row test at `0x801D8A6C` compares it against the reveal counter `_DAT_801F2748` and waits after a short row for `(0x22 - count) * 4` units of `_DAT_801F275C` - see [Typewriter pacing](#typewriter-pacing).

### Typewriter pacing

The pager `FUN_801D84D0` runs once per game tick, every `DAT_1F800393` vsyncs (`2` in field and town scenes), and keeps three words for the row it is typing: the reveal counter `_DAT_801F2748`, the accumulator `_DAT_801F2758` and the short-row hold `_DAT_801F275C`. The draw caps the typed row at the counter (`FUN_80036888`'s third argument), so the counter is how many units of the row are shown.

- Opening call: the call that opens a box, or re-opens one after a page turn, stores counter `1` and accumulator `0` (`0x801D8980..0x801D8990`): one glyph shows at once. The pager is a list-0 actor, ticked ahead of the actor tick that runs the dialog SM `FUN_80039B7C`, so in the frame where the SM reaches a `0x1F` line, the pager is left in state `2` with no box drawn, and the opening call comes in the next frame. That call does not read the pad, and the call after it sees no new button press, so a confirm on the frame a box opens has no effect: the page continues at the typing speed. A per-vsync capture of `chapter2_garmel_pre_zeto` reads state `2` on the record's text frame and counter `1` one frame later at every box.
- Typing call: Adds `min(DAT_1F800393, 4)` to the accumulator and moves the counter by the number of whole speed units in it, capped at three when it reaches four (`0x801D8A08..0x801D8A70`). The speed word `_DAT_801F2754` is `1` on every pager open (`0x801D9118`, `0x801D91D0`, `0x801D9268`, `0x801D9CA4`), so the counter gains one unit per vsync - at the field's step, two every other vsync.
- End of row: the same call counts the row with `FUN_80036044` (above) and finishes it once the count is **below** the counter (`slt v1,s0,v1` at `0x801D8A7C`), which is one call after the counter reaches the count. A colour escape counts as zero units, and a two-byte unit's read past the `NUL` counts as one. The finish zeroes counter and accumulator, and a row under `0x22` units stores the hold `(0x22 - count) * 4` (`0x801D8A88..0x801D8AA8`).
- Wait: a call that finds this hold value non-zero runs dispatch case `0x10` instead of typing and reduces it by `32 * min(DAT_1F800393, 4)`, stopping at zero (`0x801D866C..0x801D8690`): `ceil((0x22 - count) / (8 * step))` calls, at most three at the field's step. A row that ends its page clears the hold value on the next call (state `0x19`, `0x801D865C`), so there is no wait after the last row of a page.

A PCSX-Redux trace of `town01` placement `P1[16]`'s conversation (`scripts/pcsx-redux/autorun_dialog_typewriter_trace.lua`, one CSV row per vsync of those words) shows this: the counter runs `1, 3, 5, ...` on a box's first row and `2, 4, 6, ...` after a finish, a count-25 row finishes on the call whose counter would be 27 and holds `36` for one call, and a count-11 row holds `92`, then `28`, then `0`.

The engine types every pager page this way (`crates/engine-dialog`): `legaia_engine_dialog::dialog::OwnedDialogPanel` counts each row with `legaia_font::typewriter_glyph_count` and `legaia_engine_dialog::dialog_pacing` runs the end-of-row test, with one pager call every `frame_step` ticks. Both play hosts use this path. `crates/engine-scene-host/tests/dialog_typewriter_pacing_disc.rs` checks the engine against the traced row counts and the first box's per-vsync counter and hold.

The rows belong to a scrolling window: a page turn keeps the previous page's rows and types the new ones below them, a line after a full window scrolls the window by one row without a button press, and a confirm press while a row is typing or waiting sets the skip latch `_DAT_801F2750 = 0x25` and completes the page (state `0x0D`, `0x801D89B8..0x801D8A04`; `0x801D86BC` for the hold). The states and the trace that pins them are in [`mes.md` § Row window and scrolling](mes.md#row-window-and-scrolling); the engine's port is `legaia_engine_dialog::dialog_window`, and both hosts draw its rows through `legaia_engine_ui::dialog_reading_box_text_draws_for`, offset by the scroll and clipped to the box's rows band.

The port is `legaia_font::Font::measure` (`crates/font/src/measure.rs`), which takes the surface's `DAT_800740E8` and a resolver for the runtime substitutions, and reports any token it could not resolve so a caller knows when a width is only a lower bound.

A width is the measure's, not the draw layout's. `Font::layout` places glyphs for drawing, and it draws an author escape (`0x5E X`, `0xFF X`) as glyphs and gives a `0xCE` escape its sprite's advance or none, so for most strings with an escape the two results differ. Run off the disc in the R3000 interpreter (`retail-exec` `text_width`), `FUN_80035F04` with its expander matches `Font::measure` at both glyph pads; the text balloon spawner and the world-map place-name labels take their size through the measure ([retail-kernel-differential](../tooling/retail-kernel-differential.md)).

### The field dialog box

The pager `FUN_801D84D0` draws each row with `FUN_80036888` at the box's own `x` (`ctx+0x12`) and stores `DAT_800740E8 = 1` before every row (`0x801D96F0`, `0x801D9750`, `0x801D97D8`). A dialogue glyph therefore advances `widths[c] + 2`. The `v0_1_tetsu_dialogue_accept` save state's display list confirms it: the CLUT-7 glyph sprites of the box's first row are `widths[c] + 2` apart.

The box's centre rect is `0xF4` = **244 px** wide (`li a2,0xf4` at `0x801D99CC` into `FUN_8002C69C`), and rows start at its left edge, so a row fits when it measures at most 244 px at pad `1`. The skin draws outside that rect - the fill runs 4 px further and the border 4 px beyond that - so a row of up to 248 px is still on the fill, but it covers part of the margin.

A page shows **three rows** (`_DAT_801F2740 = 3`, stored at `0x801D90F0`). Rows are separate `0x1F` lines, pitch `0xF`; a `0x7C` inside a row steps down `0xE` and overlaps the next row, so it cannot be used to add a row. While a full page waits for confirm, the page-advance hand is at absolute `x = 0x10A` (`0x801D9834`), `y = box_y + rows*0xF - 0x13`, 16 px square: in the standard box at `x = 0x26` it covers the right end of the page's last two rows from **228 px** in.

Option labels in a picker box draw at `box_x + 0x10` (`0x801D9B6C`), also at pad `1`, so they have **228 px**.

A party name spliced in by `0xC1` is bounded at entry: the name-entry screen `FUN_801F03F0` keeps a typed glyph only while the name before it holds fewer than nine glyphs (`slti v0,s1,0x9` at `0x801F05F8`) and `FUN_80035F04` of the name with it stays below `0x39` (`0x801F064C..0x801F0654`), so a player-chosen name is at most **nine glyphs** and measures at most **56 px** at pad `0` - up to one more pixel per glyph inside dialogue.

The pad is `0` because `FUN_80036888` clears `DAT_800740E8` on every exit (`0x80036C18`). The narrowest grid glyphs (`I`, `i`, `l`, `.`, `,`, `'`) advance 4 px, so nine of them fit in 36 px and the limit is the nine glyphs; the widest (`W`, `~`) advance 10 px, so five of them are the most that fit. The port applies both bounds (`legaia_engine_menus::name_entry`, the width table read by `legaia_font::scus_width_table`). The default names come from the new-game template and the translation pack, and nothing checks them.

### Menu, shop and battle columns

The list surfaces draw at pad `0` and stop at the next column, not at a box edge. The pens, all relative to the window's content origin `WX`:

| Surface | Name pen | Next column | Room |
|---|---|---|---|
| Item list (bag row) | `WX+0xC` | count tens cell `WX+0x74` | 104 px |
| Shop buy list | `WX+0x18` | price field `WX+0x80` | 104 px |
| Item info window | `WX` | count `WX+0x7C` | 124 px |
| Status magic page | `WX+0x10` | level `WX+0x78` | 104 px |
| Status moves page | `WX+0x10` | AP field `WX+0x82` | 114 px |

The derivations are in [`field-menu.md`](../subsystems/field-menu.md#name-columns-and-translated-text).

In battle, the message banner and the formation line draw from pen `(16, 12)` in a box **288 px** wide (the `FUN_801D9D3C` immediates that reproduce placement record 67), and the actor-name plaque at `(8, 8)` sizes itself to the measured name, so neither clips; 288 px is the width that keeps a line inside the frame. The battle-intro enemy labels are clamped to `6 <= x <= 0x13A - width`, so one label can reach 308 px, but they share a row and push apart - see [`battle.md`](../subsystems/battle.md#the-battle-intro-enemy-name-banner). Battle text draws at pad `0`: the plaque's measured interior is `widths[c] + 1` per glyph (27 px for a four-letter party name in the captured states).

### Item and spell descriptions

A description line is drawn in full from the info window's left edge, like every other surface: no routine on its path tests a width.

- Item info (window 17). `FUN_801D0F1C` passes the item-table `+8` string to `FUN_800337B0` at `(WX, WY+0x10)` (`0x801D0F94..0x801D0FB8`). `FUN_800337B0` draws a non-empty description through `FUN_8003CD00` (`0x80033818`, and `0x8003388C` on the equipment branch, which then prints the item's stats).
- Spell info (window 20). `FUN_801D2E74` draws the `0x80075DB0` description through `FUN_8003CD00` at `(WX, WY+0xE)` (`0x801D3004..0x801D3018`), then "MP Used" at `WY+0x2A` (`0x801D3020`), so two rows fit above it.
- `FUN_8003CD00` is not a wrapper. This routine does not wrap text. Its only comparisons are `slt v0,s2,v1` at `0x8003CD50`, which keeps the widest `FUN_80036888` result it returns, and `sltiu v0,v0,0x20` at `0x8003CD68`: when the string's first byte is below `0x20` it steps the pointer by the `FUN_80036044` unit count (`0x8003CD74..0x8003CD7C`) and draws again `0xD` lower (`0x8003CD84`); any other string is drawn once.
  However, the loop never draws a string that starts with `0x1F`: `FUN_80036888` refuses a first byte below `0x20` (`0x800368C4`), and the unit count of a `0x1F` segment counts the lead, so the step lands on the segment's own terminator and the next count is `0`. No retail item or spell description starts below `0x20`, so every description is one draw. Breaks inside it are the author's `0x7C` (`0xE` lower, in `FUN_80036888`).

Both windows' content rects are **144 px** (`0x90`) wide from `WX` - the descriptor rects `(14,108,144,40)` and `(14,152,144,52)` in [`field-menu.md`](../subsystems/field-menu.md#window-descriptor-table), and the same `0x90` as the box `FUN_801D0F1C` frames at `(WX, WY+0x38)` - so a description line fits when it measures at most 144 px at pad `0`. The shop's description box `FUN_801D4A80` reaches the same `FUN_800337B0` / `FUN_8003CD00` pair.

The pinned budgets are the table `legaia_font::limits::TEXT_LIMITS`, one `TextLimit` per context with its pad and provenance.

### Limits of the measurement

Speaker names, the world-map place-name labels, the title and save screens and the minigame HUDs are not covered on this page.

### The expansion buffer

`FUN_80036888` expands every string it draws into the buffer at `0x800740EC` before walking it, and the expander `FUN_80036514` carries no destination bound: its only compares are the token-class tests, the `0x40` arts-index divide at `0x80036734..0x80036748` and the arts-table walk at `0x8003675C..0x80036798`. The zero-initialised run after the buffer reaches the next initialised data at `0x800742F2`, `0x206` bytes, so the question is how much of that run a shipped string fills.

- One call expands one string. The first pass walks the source to its `NUL`, counting units; the second copies until it reads the `NUL` (`beq v1,zero` at `0x800365FC`) and terminates the output (`0x80036870`). A dialog row is `1F <glyphs> 00`, so a row expands alone, never its page.
- Only the renderer writes it. Across all 88 code images the address is formed once, by the `lui` / `addiu` at `0x800368D8` in `FUN_80036888`, and the expander has two `jal` sites: that one, and `FUN_80035F04`, which expands into a 256-byte stack buffer instead. The renderer passes `a2 = 1` (`0x800368EC`), so `0xCF` colour pairs are copied (`0x80036610..0x8003662C`); the measurer passes `0` and drops them.
- The longest string is a tutorial line. Expanding each of the 31333 strings a `translate export` carries, each with its own substitution operand and a party name at its nine-glyph maximum, the longest is the sparring tutorial's lesson line at PROT 0967 `0x801F7CA8`: 178 bytes with no substitutions. `FUN_801F747C` installs it as a text widget through `FUN_8003541C`, which stores the string at widget `+0x18` (`0x80035590`), and the widget list `FUN_80031D00` draws that pointer with `FUN_80036888` (`0x800321E0`). It fills `0xB3` bytes, `NUL` included, to `0x8007419E`. The next four are lines of the same overlay (155, 114, 112, 100).
- Dialogue is shorter: the longest scene-dialog row expands to 43 bytes with its own operands, and to 103 with every substitution at its table's longest entry.

Strings the game joins at run time - the `FUN_8003CAC4` concatenation sites, 14 in PROT 0898, 8 across the steal, Fatal Decision, Nighto and Aluru modules and 2 in SCUS - are concatenations of census strings and names, so their parts give an upper bound; they are not measured. The shipped game never needs more than `0xB3` of the run; the buffer overrun in [the Spikefish Flute escape freeze](../reference/glitches/field-oddities.md#spikefish-flute-escape-can-freeze-the-game) comes from a source string with no terminator.

The text-actor walker `FUN_80031D00` has no escape ops of its own: it walks the drawable list and reads no glyph stream ([falsified](../reference/re-do-not-re-walk.md#menus--ui)).

## Extraction tools

`extracted/font/` (gitignored - Sony pixel data) is produced by the font-extraction step:

| File | What it is |
|---|---|
| `dialog_font_sheet.png` | The full 256×256 source-pixel font tile-page, 4bpp expanded with CLUT 0 |
| `dialog_font_atlas.png` | Per-glyph atlas, 14×15 cells laid out in 16 columns × 14 rows (224 glyphs total) |
| `dialog_font_metadata.json` | Width table + escape table + VRAM source rect, in machine-readable form |
| `dialog_font_widths.csv` | Just the width table as CSV |
| `dialog_font_vram_4bpp.bin` | Raw 32 KB 4bpp VRAM bytes (downstream tooling can hash + search PROT for the carrier) |

The extractor reads the SCUS executable for the static tables, and a mednafen save state's `&GPURAM[0][0]` section for the live VRAM bytes. The font region is byte-stable across all captured save states (with cosmetic differences only in cells touched by transient UI elements that share the tile-page).

The committed extractor is `crates/font/src/bin/font-extract.rs`:

```
cargo run -p legaia-font --bin font-extract -- \
    --scus extracted/SCUS_942.54 \
    --save "$HOME/.mednafen/mcs/Legend of Legaia (USA).<hash>.mcN" \
    --out extracted/font
```

Save-state parsing locates VRAM by searching for the `&GPURAM[0][0]` variable
header (mednafen uses a `u8 name_len; bytes name; u32 size; bytes data;`
record format inside each section); no MDFNSVST section walk is required.

## Accented Latin cells

The glyph page indexes every byte `0x20..=0xFF`, so the cells above `0x7E` are ordinary glyph cells. What they hold differs per build, and whether a cell *draws* depends on two things at once: ink in the cell, and a non-zero entry in the width table.

### The retail USA page

The USA font TIM (`PROT.DAT` `0x7F40`) has ink in 32 of the 128 high cells. They are accented Latin letters in the IBM CP437 positions for `0x80..=0x90` and `0x95..=0x9A` (`Ç ü é â ä à å ç ê ë è ï î ì Ä Å É ò û ù ÿ Ö Ü`), plus `œ` at `0x9C`, `Ÿ` at `0x9F`, and a run one cell below CP437 at `0xA0..=0xAC` (`í ó ú ñ Ñ` at `0xA0..=0xA4`, `¿` at `0xA7`, `¡` at `0xAC`). The width table gives 26 of the 32 a zero advance, so after such a glyph the next letter is drawn one pixel to its right, on top of it. The width table's `0xC0..=0xFF` entries follow an ISO 8859-1 shape (`À..Å` 8, `Æ` 13, `Ì..Ï` 4, `à..å` 7) over cells that have no ink.

Retail text uses almost none of these cells. In the USA text export, high cell bytes occur only in spell-table entries past the named spells (`0x81`, `0xA8..=0xAB`) and in three scene-dialog lines; and `0xC0..=0xCF` are two-byte dialog opcodes, never glyphs. The page is the same byte-for-byte in VRAM `(896, 0)` across five captured mednafen states from different phases, and the in-RAM width table matches `SCUS_942.54`, so the game draws the glyphs stored on the disc. `crates/patcher/tests/translation_accent_font_real.rs` checks the counts.

### The PAL page

The official French, German and Italian discs have the font TIM at the same `PROT.DAT` offset (member 3 of the same boot pack), but it is a different, smaller drawing of every glyph, ASCII included; the three PAL pages differ from each other only in `0x24`. That cell is the level mark the monster archive's `$N` variant suffix draws (`Gimard $2`): `Lv` on the USA, German and Italian pages, `Nv` on the French one. Their high cells follow CP437 for `0x80..=0xA5`, add `ª º ¿ ¡` at `0xA6 0xA7 0xA8 0xAD`, and draw accented capitals and `ß` at `0xB5..=0xB7` (`Á Â À`) and in `0xD3..=0xEB`, mostly at their CP850 positions (`Ë È Í Ì Ó ß Ô Ò Ú Û Ù`); `Ê`, `Î` and `Ï` are at `0xD5`, `0xDD` and `0xDF` instead.
PAL text writes `Î` as `0xD7` and `°` as `0xF8`, both cells the PAL page leaves as a placeholder box labelled with the cell's own hex, and retail PAL draws that box: no PAL executable remaps either byte ([below](#the-pal-renderer)). The page draws `œ` at `0x9C` and `Œ` at `0x9D`.

### The PAL renderer

The four PAL executables (`SCES_019.44` French, `.45` German, `.46` Italian, `.47` Spanish) share one text renderer, which corresponds to `FUN_80036888`: the same body in each, differing only in the data addresses it forms (French entry `0x80037088`, German / Italian / Spanish glyph emits at `0x80037688` / `0x800378BC` / `0x800378EC`). Every dialog, menu and crawl string reaches it - the French field overlay (PROT 0897) calls it from 41 sites, the menu overlay (0899) from 151 - and it computes each glyph cell directly from the byte, `u = (b & 0xF) << 4`, `v = (b & 0xF0) - 0x20` (French `0x800373B4..0x800373E0`), after one pass through the string preprocessor (French `0x80036BB4`, the `FUN_80036514` sibling) into the line buffer `0x800749CC`.

Nothing on that path touches `0xD7` or `0xF8`. The preprocessor rewrites `^x` to a `0xCE` escape and `0xFF` to `0xCF`, and expands the `0xC1..=0xC7` substitutions, as the USA one does; every `0xD7` / `0xF8` immediate in each of the four PAL executables is in the same kind of instruction as in `SCUS_942.54` (the same sequence of opcode, register and value), the French copies of the field, battle and menu overlays (PROT 0897..0899) add none, and none of those images carries a byte-translation table (no 128-byte window over `0x80..=0xFF` that maps most bytes to themselves and one to another). The width table (French `0x80074718`) gives `0xD7` an I's width of 3 and `0xF8` a width of 5, so the box advances 4 or 6 pixels and the next letter overprints its right edge.
A cold-boot capture of the French disc confirms it: `autorun_pal_glyph_cells.lua` rewrites the first three letters of every string the renderer draws to `0xD7`, `0xF8` and `0xDD`, and the prologue crawl shows the `D7` and `F8` boxes beside a correct `Î` from `0xDD`.

The code differs from the USA version in two ways:

- The French ligature fold: only the French preprocessor folds the two-letter sequences `oe` to `0x9C` (`œ`) and `OE` to `0x9D` (`Œ`) before drawing (`0x80036D14..0x80036D5C`, and again inside substituted names). The French script spells `coeur` with both letters (no lifted French line carries `0x9C` or `0x9D`), so the ligature exists only on screen; the fold is unconditional, so it applies in any word with that letter pair. The engine folds the same pairs on the French disc, in dialog, item and spell text and the save screens (`legaia_font::fold_oe`).
- An x-tab escape: in all four PAL renderers `0xC1 n` with `n >= 8` sets the pen to the line's start x plus `n` (French `0x80037138..0x8003714C`); the French and Italian preprocessors pass such a pair through unexpanded (French `0x80036DD0..0x80036DF8`, Italian `0x80037374..0x8003739C`), where `n < 8` and `n = 0x63` still select a name.

### The layout

`legaia_font::latin::LATIN_CELLS` is the one byte-to-character table the tools share: the importer's accent fold, the lift's `--fold-accents`, the accent font below, and the translation workbench's palette and fixes all read it. It follows the byte values the PAL discs write - CP437 for the lowercase block and the capitals CP437 has, CP850 for the rest - so text lifted from a PAL disc and text typed by hand use the same cells. Three cells are chosen by the tools, because the CP850 cell for `ã` / `Ã` is in the range used by opcodes and CP850 has no `Œ`: `ã` is `0x9B`, `Ã` is `0xD0`, `Œ` is `0x9E`.
`œ` and `Ÿ` keep the cells where the USA page already has them. The PAL page's own `Œ` is at `0x9D`, but no PAL text writes that byte - only the French ligature fold produces it, at draw time - so the layout's `0x9E` loses nothing a lift carries; a lifted French line keeps `oe` as two letters.

## The accent font

The accent font is a patch-time rebuild of every layout cell on the user's own disc, so accented text draws. For each cell with a recipe it copies the base letter out of the same page (`e` for `é`, `A` for `Á`, a dotless `i` for `í`), paints a small diacritic mask above it (below it, for the cedilla) and sets the cell's width-table entry to the base letter's own advance. A capital shifts down as far as the mark needs, the way the retail `É` and `Ä` cells do. Ligatures (`æ Æ œ Œ`) join two base letters with a one-column overlap, `¿ ¡` are `?` and `!` turned half a turn onto the descender line, and `ß` and `°` are drawn from masks.

Every mark pixel is drawn in the page's two ink indices, `15` fill and `14` shadow, with the shadow as the fill dilated one pixel right, down and diagonally - the rule every retail glyph but three follows. The result depends only on the input page. The project therefore contains no glyph bytes, only recipes and masks; the pixels come from the disc being patched.

It is written as two same-size in-place edits: the rebuilt image rows of the font TIM in `PROT.DAT`, and the 256-byte width table in `SCUS_942.54`. ASCII cells and every other width entry are untouched. An import checks whether a disc already has it by rebuilding the font from the disc's own page and comparing every layout cell and width (`legaia_font::accent_font::accent_font_state`).

Not covered: Latin letters with no cell in the layout (Polish `ł ą ę`, Czech `č ř`) fold to ASCII, and Cyrillic, Greek and CJK need more cells than the page has - a second glyph bank and a multi-byte encoding in the renderer.

How a pack asks for it, and how the tools report characters that will not draw, is in [`pack-format.md`](../tooling/translation/pack-format.md#accents).

## See also

- [MES dialog](mes.md) - the dialog containers this font renders.
- [Translation / language packs](../tooling/translation/index.md) - the pack
  pipeline that writes the accent font.
- [`subsystems/renderer.md`](../subsystems/renderer.md) - the renderer that blits the glyph atlas.
