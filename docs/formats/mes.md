# MES dialog format

MES is the text encoding of Legaia's dialog. A message is a stream of glyph bytes (indices into the [dialog font](dialog-font.md)) interleaved with two-byte substitution opcodes that splice in a character, item, spell or art name at draw time. The byte-level interpreter is statically linked into `SCUS_942.54`; the pager that types, scrolls and pages the text in a window is overlay-resident (`FUN_801D84D0`). This page covers both: the on-disc encoding first, then the pager, because the control bytes that follow a page of text only mean something to the pager.

| Topic | Where |
|---|---|
| Where the text is stored, and the empty type-4 asset | [Storage](#storage) |
| Glyph and substitution bytes | [Bytecode encoding](#bytecode-encoding) |
| Japanese-build line framing | [Japanese build](#japanese-build-count-led-shift-jis-lines) |
| The four SCUS text routines | [Interpreter functions](#interpreter-functions) |
| Pager states, scrolling, control bytes, pickers | [Dialog window pager](#dialog-window-pager---fun_801d84d0) |
| Parser | `crates/mes` (`legaia_mes`: `interp`, `dialog_box`, `picker`) |
| Engine port | `crates/engine-dialog` (`dialog_window`, `dialog_pacing`, `dialog_picker_slide`, `dialog`), `crates/engine-field` (`inline_dialogue`) |

## One line

An invented line, decoded with `crates/mes`:

```
1F 47 6F 6F 64 20 64 61 79 2C 20 C1 00 2E 00 24
|  G  o  o  d     d  a  y  ,     |     .  |  |
lead                          party name  |  control byte: next page
                              of member 0 end of line
```

The plain letters sit at their ASCII codes in the [dialog font](dialog-font.md). `C1 00` is replaced with the name when the line is drawn. If another line followed instead of `24`, it would go on the next row of the same page.

<a id="variants"></a>

## Storage

Dialog has no container of its own. Each line is stored in the scene's MAN, inside the interaction script of the actor that says it, as `0x1F <text> 0x00`; battle and menu text is in the overlays and in `SCUS_942.54` as plain strings of the same encoding.

The asset dispatcher does have a `MES` type (`0x04`), but it is empty on the disc. Every scene bundle with a type-4 section has the same 40 bytes there: `04 04`, then zeros. The dispatcher's arm allocates a buffer for them and stores its address in `_DAT_8007B8A8` (`0x8001F36C`), which is the only reference to that word in any image, so nothing reads the blob back.

Two readings of this blob are wrong, and both look convincing in a RAM dump:

- The 40 bytes are not the head of a longer header. The next heap block follows them: the allocator's 12-byte node (`FUN_8002B468`: two links and a size) and then that block's payload. In `dolk2` the node at `+0x28` holds the size `0xAC04`, and the payload at `+0x34` is the scene's MAN, whose first word `0x64` was once read as a message count.
- `0x44 0x78` is not a record marker. It is the CLUT word `0x7844` of a [TMD](tmd.md) primitive, two bytes after a UV pair, so it appears once per primitive in any scene mesh that uses that palette.

Checked by `crates/scene-formats/tests/mes_section_corpus.rs` against every scene bundle. Grade `disassembly` + `capture`.

## Bytecode encoding

Reverse-engineered from the four SCUS interpreter functions ([`FUN_8003CA38`](#fun_8003ca38---glyph-stride-walker), [`FUN_80036044`](#fun_80036044---glyph-count), [`FUN_80036888`](#fun_80036888---text-renderer), [`FUN_80036514`](#fun_80036514---substitution-expander)). The same byte-classification table is used by all four; only the action per byte differs.

| Byte range | Stride | Meaning |
|---|---|---|
| `0x00..0x1E` | 1 | End-of-message / line terminator. The walker stops here. |
| `0x1F..0x5D` | 1 | Single-byte glyph (font tile index). |
| `0x5E XX` | 2 | **Alias** - the substitution expander rewrites this in-place to `0xCE (XX-0x2D)`. |
| `0x5F..0xBF` | 1 | Single-byte glyph. |
| `0xC0 XX` | 2 | 2-byte wide glyph (no substitution). |
| `0xC1 XX` | 2 | Substitute character name. Reads name from save record at `0x80084708 + XX*0x414`; XX = 99 means "current party leader" (`DAT_80084597`). |
| `0xC2 XX` | 2 | Substitute item name from `PTR_DAT_8007436C[XX*3]`. |
| `0xC3 XX` | 2 | Substitute magic name from `PTR_s_Magic_800754D0[XX*3]`. |
| `0xC4 XX` | 2 | Substitute item name (different consumer site than `0xC2`; same `PTR_DAT_8007436C` table). |
| `0xC5 XX` | 2 | Substitute **Tactical Art name** from the [arts-name table](art-data.md#arts-name-table-dat_80075ec4) at `DAT_80075EC4`, keyed by `(character = XX>>6, art index = XX&0x3F)`. (Despite the "spell" naming this is the per-character *art* table, not magic - magic names use `0xC3`.) |
| `0xC6 XX` | 2 | 2-byte wide glyph (no substitution; not in any switch case). |
| `0xC7 XX` | 2 | Substitute terrain / quest name from `DAT_80073F24 + XX*8`. |
| `0xC8..0xCD XX` | 2 | 2-byte wide glyph (stride only). |
| `0xCE XX` | 2 | Spacing op. The width-measure increments the glyph counter without emitting; the renderer uses `XX` as a horizontal offset. |
| `0xCF XX` | 2 | **Colour.** Stages text ink `XX` (`_DAT_8007B454`, font CLUT `(96 + 16*XX, 510)`) for the glyphs after it and draws nothing - see [the speaker tag](#colour-pairs-and-the-speaker-tag). |
| `0xD0..0xFE` | 1 | Single-byte glyph. |
| `0xFF` | 1 | **Alias** - the substitution expander rewrites this to `0xCF`. |

### Colour pairs and the speaker tag

`FUN_80036888` reads a `0xCF` pair as an ink change: `lbu v1,0x1(s3)` /
`addiu s3,s3,0x2` / `sw v1,-0x4bac(v0)` at `0x80036944..0x8003695C`, no glyph,
no advance and no typewriter unit. The expander `FUN_80036514` copies the pair
on the draw path (third argument `1`) and drops it when measuring. The field pager sets ink `7` once a frame before its row loop
(`0x801D9654..0x801D965C`), so an ink set in one row also applies to the rows drawn after it.

Dialogue names a speaking Ra-Seru with a pair either side of the name
substitution: `CF 09 C7 00 CF 07` (Meta, orange), `CF 04 C7 01 CF 07` (Terra,
green), `CF 05 C7 02 CF 07` (Ozma, teal). Ink `6` brackets art names
(`CF 06 C5 XX`). Port: `OwnedDialogPanel` keeps each pair in its page, and the reading box draws every glyph in the current ink
(`legaia_font::Font::layout_padded_inked`, `engine-ui::dialog_reading_box`).

The "is this a substitution opcode?" check in `FUN_80036044` is the integer test `(byte + 0x40) < 8`, which is true for `0xC0..0xC7`. Within that range the cases `0xC1..0xC5` and `0xC7` are explicit; `0xC0` and `0xC6` fall through to "no substitution" (still 2-byte stride).

<a id="japanese-build-count-led-shift-jis-lines"></a>

## Japanese build

The table above is the Latin builds' encoding (USA and PAL). The Japanese disc (`SCPS_100.59`) stores the same script positions differently. This is measured from its scene MANs, not from its executable:

| Latin | Japanese |
|---|---|
| a line is `0x1F <glyph bytes> 0x00` | a line is a **count byte** `N` (`0x01..=0x1F`) followed by exactly `N` two-byte tokens, with no terminator |
| a blank row is `1F 20 00` | a blank row is a zero count, `00` |
| substitutions `C1 xx` (name), `C2 xx` (item), ... | the same codes at `F0..FF`: `F1 xx` party-member name (`F1 63` the leader), `F2 xx` item name; `F5`, `F7`, `FE`, `FF` also occur |
| glyphs are single bytes | every other token is a Shift-JIS double-byte character |

Both are what the pager's line test `(b & 0x7F) < 0x20` accepts as "a line starts here". The Latin builds could therefore keep `0x1F` as their lead: every byte below `0x20` opens a line on the Japanese build, and `0x1F` is its longest count. The next byte after a Japanese line is the next line's count or the post-page control byte - as in the Latin form: a two-row box reads `0A <10 tokens> 0B <11 tokens> 26 ..` on the Japanese disc where the USA disc has `1F <glyphs> 00 1F <glyphs> 00 26 ..`.

Text inside an instruction has a trailing `0x00` after its tokens, as the Latin form has after its glyphs: an op-`0x4C` `E1` balloon is `4C E1 N <tokens> 00`, an op-`0x49` sub-0 inline MES `49 00 len <args> N <tokens> 00`, and a shop record's vendor name `N <tokens> 00` after its id list. The field-VM opcodes and the record headers (whose names are Shift-JIS with a leading count on every build) are otherwise the same. A script reader that uses the Japanese sizes for these forms reaches the end of every record (`legaia_translate::sjis`).

Three scene MANs of the Latin builds still contain lines in the Japanese form, which no Latin script reaches: `other7`, `edbylon` and `edretoin` (`translate coverage` counts them). The Latin text engine reads their count byte as a terminator.

## Interpreter functions

<a id="fun_8003ca38---glyph-stride-walker"></a>

### Stride walker (`FUN_8003CA38`)

16-instruction primitive that returns the count of bytes (= glyphs) until the next terminator. The classification logic is:

```c
int FUN_8003CA38(byte *p) {
  int n = 0;
  for (; *p > 0x1E; p++) {
    if ((*p & 0xF0) == 0xC0) { p++; n++; }
    n++;
  }
  return n;
}
```

Used by the dialog window pager to compute line lengths.

<a id="fun_80036044---glyph-count"></a>

### Glyph counter (`FUN_80036044`)

Walks the bytecode and returns a **glyph count**, not a pixel width: every plain byte and every `0xCE` escape adds one, and it never reads the width table at `0x80073F1C`. Adds the substitution dispatch on top of the stride walker - for each `0xC1..0xC5` or `0xC7` byte, it follows the substitution pointer into the corresponding name table and counts that string's glyphs too (a nested `0xC1` inside it is expanded once more). The count paces the dialog typewriter reveal; the pixel measurer is `FUN_80035F04`, and nothing wraps text at run time - see [`dialog-font.md`](dialog-font.md#line-width-and-wrapping). Evidence: the `move v0,a3` return at `0x80036504` of a counter that is only advanced by `addiu ...,0x1` / an expanded-substitution count.

Two properties of the loop are easy to miss. It is sized by a pre-walk that returns the string's **byte** length to its `NUL`, and the loop then runs that many times, even when one iteration reads two bytes - so each two-byte unit (`0xCE`, `0xCF`, a substitution) runs the loop one byte past the `NUL`, and it counts whatever is there. And `0xC0` / `0xC6` count nothing: `0xC0` is outside the jump table and `0xC6`'s entry leads to the exit without a string. The field pager calls it at `0x801D8A6C` on the row it is typing, lead byte included, to decide when the row is finished. Port: `legaia_font::typewriter_glyph_count`.

<a id="fun_80036888---text-renderer"></a>

### Text renderer (`FUN_80036888`)

The actual draw loop. It classifies the bytes in the same way, adds glyphs to the text actor's buffer and passes spacing codes to the routine that moves the cursor. Calls [`FUN_80036514`](#fun_80036514---substitution-expander) at the start to expand substitutions into a working buffer.

<a id="fun_80036514---substitution-expander"></a>

### Substitution expander (`FUN_80036514`)

Reads source bytecode from `param_2` and writes expanded bytecode to `param_1`. Two input-time aliases are normalised:

| Source byte | Rewritten as |
|---|---|
| `0x5E XX` | `0xCE (XX - 0x2D)` |
| `0xFF` | `0xCF` |

The rewrite lands in the **source** string, not the output: the first pass
(`0x80036550..0x800365AC`) stores `0xCE` and the rebased operand over the
`0x5E XX` pair (`0x80036560` / `0x80036568`) and `0xCF` over an `0xFF`
(`0x8003657C`), counting the output length as it goes, with any byte in
`0xC0..0xCF` taking one operand byte. After the first draw the string is therefore in its runtime form; drawing it again gives the same result.

Then it walks the input and inlines `0xC1..0xC5` / `0xC7` substitutions: each substitution opcode is replaced by the bytes of the substituted name, copied character-by-character.

The second pass stops at the source's `NUL` (`0x800365FC`) and terminates the output (`0x80036870`), so one call expands one string. Its third argument decides the colour escape: non-zero copies the `0xCF` pair (`0x80036610..0x8003662C`), zero drops it. The renderer `FUN_80036888` passes `1` into its buffer at `0x800740EC`; the width measurer `FUN_80035F04` passes `0` into a stack buffer. How much of `0x800740EC` the game's strings fill is in [`dialog-font.md`](dialog-font.md#the-expansion-buffer).

<a id="dialog-window-pager---fun_801d84d0"></a>

## Dialog window pager (`FUN_801D84D0`)

Lives in the dialog overlay. Distinct from the byte-level interpreter - this is the per-frame state machine that pages text on input. 26 states (`_DAT_801F2734`, range `0..0x19`) for loading, typing, scrolling and waiting for input. Stores per-line bytecode pointers in `_DAT_801F3540[line]` (16-line buffer at `0x801F3580`). Test `(byte & 0x7F) < 0x20` is used to detect line terminators (catches both `0x00..0x1F` and `0x80..0x9F`).

The engine port is `crates/engine-dialog`: `dialog_window` (the row window, the scrolling and the confirm button), `dialog_pacing` (how many letters of the current row are shown, and its hold) and `dialog::OwnedDialogPanel`, which runs both over the page's decoded rows. The desktop game and the play page use the same code.

```mermaid
stateDiagram-v2
    state "0x19 wait for confirm" as Wait
    state "0 / 6 reset box" as Reset
    state "3 keep rows" as Keep
    state "9 reset, then 0xA collapse" as Collapse
    state "1 / 4 / 7 idle" as Idle
    state "2 / 5 / 8 load text" as Load
    state "0x0B type row" as Type
    state "0x0C scroll one row" as Scroll
    state "0x0D complete page" as Complete
    state "0x0E scroll overflow" as Overflow
    state "0x0F scroll off old rows" as Trim
    state "0x11 / 0x13 / 0x15 / 0x17 slide" as Slide
    state "0x12 / 0x14 / 0x16 / 0x18 picker" as Picker
    Wait --> Reset: 0x25, 0x4C 0xFF
    Wait --> Keep: 0x24
    Wait --> Collapse: 0x48
    Wait --> Slide: 0x27..0x2A
    Reset --> Idle
    Keep --> Idle
    Collapse --> Idle
    Idle --> Load: text pointer stored
    Load --> Type
    Type --> Scroll: window full, more lines
    Scroll --> Type
    Type --> Complete: confirm pressed
    Scroll --> Complete: confirm pressed
    Complete --> Overflow: fourth row
    Type --> Trim: page ends, old rows above
    Overflow --> Trim
    Type --> Wait: page ends
    Overflow --> Wait
    Trim --> Wait
    Slide --> Picker: count reaches 0
    Picker --> Idle: confirm, via the same control-byte dispatch
```

The diagram groups the states by role and shows the main transitions only; per-state handlers and addresses are in the tables below.

### Box geometry

Max lines per box is stored at `_DAT_801F2740`. Three init states set it to 3: states `0` (`0x801D90BC`), `6` (`0x801D9174`) and `9` (`0x801D920C`) each carry their own `li v0,0x3; sw v0,0x2740(v1)`. State `3` (`0x801D9154`) is not one of them - it runs a four-store prologue and jumps away at `0x801D916C` before reaching the tail. That is the height of a scrolling **row window**, not a page length - see [Row window and scrolling](#row-window-and-scrolling). Other consumers (status / quantity panels) use the pager with other values, which their own setup code writes.

The three arms are near-copies but not byte-identical: over their 0x98-byte extent they differ in one word, the next state that each writes to `_DAT_801F2734` - state `0` goes to `1`, state `6` to `7`, state `9` to `0xA`. That one word is the whole behavioural difference between the box-open control bytes, so read it before treating any two of these arms as interchangeable.

The next states decide whether the box is removed or a new one opens:

- States `1`, `4` and `7` share handler `0x801D8708`. It zeroes the scroll `_DAT_801F2738`, the pending text pointer `_DAT_801F3538` and the typewriter words, then tests `_DAT_801F2734 == 4` and returns when true - so state `4` (reached from `0x24`) **preserves** the row array, so the next line appears in the same box. States `1` and `7` continue and **clear** the 16-entry row buffer at `_DAT_801F3540` (the init arms `0` / `6` / `9` have already cleared it once). All three wait: the caller stores the next text pointer in `_DAT_801F3538` and changes the state to `2` / `5` / `8`, whose shared handler `0x801D876C` loads it, or goes back to the idle state while the pointer is still zero.
- State `0xA` is a different handler, `0x801D92A4`: it raises `_DAT_801F274C` by `dt << 9` a call up to `0x1000`, and then sets `_DAT_801F273C = 0x18` and goes to state `1`.

  The draw reads the ramp as a **collapse**, not an open: the box goes out at `y + h*a/0x2000` with height `h*(0x1000 - a)/0x1000` (`0x801D9970..0x801D99A0`), so it shrinks to its centre line. `_DAT_801F273C` then makes each call return before the draw (`0x801D8630..0x801D864C`) until `dt` steps have counted it down, so no box is shown for that time before the new one opens. The `town01` trace below spends five pager calls in state `0xA` at `dt = 2`, the four `0x400` steps plus the call that sees `0x1000`.

The `0x27` / `0x28` / `0x29` picker states set their box rect from constants: `x = 0x26`, `y = 0x94 + ((4-N)*0xF)/2`, `w = 0xF4`, `h = 0x38 - (4-N)*0xF` - a 244-wide box, 15 px lower in height for each option fewer than four, centred on the same line as the 4-option box at `y = 0x94`. The `0x2A` arm writes a different, fixed rect: `(0xD8, 0x4A, 0x58, 0x1A)`, a small box at the top right. Fields `+0x3C/+0x3E` are the slide's start position for both - see [The picker slide](#the-picker-slide-states-0x11--0x13--0x15--0x17).

### Box render

The pager draws the window each frame through the shared SCUS box emitter: `FUN_80034B6C(skin)` sets the window-skin index (standard reading box = skin `0x61`; a box whose `ctx+0x10` class byte is `2` resets to skin `0`), then `FUN_8002C69C(x, y, w, h)` draws the box. For the main reading box the call is `FUN_8002C69C(ctx+0x12, ctx+0x14 + d, 0xF4, h - 8)` with `h = lines*0xF + 5`; `d` and `h` move only with the `0x48` collapse (state `0xA`, above) - the frame never scrolls, the rows do (`d` is not the scroll). The picker box passes its own rect.

Draw order inside the frame is text first, box last: every packet goes on the same ordering-table entry (`[0x1F8003F4] + 4`) through `FUN_8003D2C4`, which links at the head.
So the GPU meets the last-added packet first and the box renders behind its glyphs.

The rows are clipped. There is a draw-area packet before and after them on that entry (`0x801D95A8..0x801D964C` before the rows, `0x801D9860..0x801D9934` after): the one added after, which the GPU reads first, limits the drawing area to `y = box_y - 1 ..= box_y + lines*0xF - 1`; the one added before restores the full screen, so the frame is not clipped. A row that scrolls out at the top loses its top edge first, and the row that scrolls in below the third slot is hidden until it reaches the visible area.

`FUN_8002C69C` draws two layers (see `ghidra/scripts/funcs/8002c69c.txt`):

- Frame: 4 corner + 4 tiled edge sprites from the skin's records in the corner/edge table `DAT_80073A00` (32-byte stride, indexed via the class table `DAT_800732A4`, 12-byte stride) - the gold border of the system-UI sheet, which every menu window uses.
- Interior fill (constants in the function, not skin data): **two identical semi-transparent gouraud `POLY_G4` quads** (prim code `0x3B`, blend mode 0 = `B/2 + F/2`) spanning the box rect, top vertices RGB `(0x18,0x18,0x28)`, bottom vertices RGB `(0x40,0x40,0xA0)`. Applying mode 0 twice gives `0.25*back + 0.75*gradient`, the translucent deep-blue panel. The engine mirror bakes the gradient at alpha `191/255` (`engine-menus::save_menu_atlas::ATLAS_RECT_DIALOG_FILL`) and draws it as one alpha-blended sprite (`engine-ui::dialog_window_chrome_draws_for`).

`FUN_8002B994` draws the hand sprites: the **page-advance hand** (kind 1) draws at `(0x10A, box_y + lines*0xF - 0x13)` while state `0x19` waits for confirm; the **option-picker hand** (kind 0) draws at `(box_x - 6, box_y + cursor*0xF)` on the selected row. Option labels are drawn in white, CLUT 7 (`_DAT_8007B454 = 7`) at `box_x + 0x10`, 15-px row pitch.

### Multi-segment box packing

A field NPC's interaction text is a list of lines, each `0x1F <glyphs> 0x00`. The pager types **consecutive** lines as one **page**: the byte after a line's `0x00` terminator being another line (`(b & 0x7F) < 0x20`, `0x801D8AB4`) means "same page, next row". A page ends only at the post-page control byte the pager reads in state `0x19` (the table below), after any number of lines - a fourth line scrolls the three-row window without waiting ([Row window and scrolling](#row-window-and-scrolling)). So a three-line speech box is three consecutive `0x1F` lines followed by a single `0x24` (next page); multi-page speech is several such pages chained by `0x24`.

Nothing in the pager stops a page at three rows; three is the window height and an authoring convention.

The advance loop in `FUN_80039B7C` (state `0x2`, the `for (; 0x1e < *pbVar4; ...)` walk that skips a line the SM has shown) masks `(*pbVar4 & 0xF0) == 0xC0` and consumes the following data byte as part of the same token. So a `0xC0..=0xCF` escape whose argument byte falls in the `0x00..=0x1E` range - e.g. a `0xC1 0x00` character-name substitution - does not end the line early; the line ends only at a terminator that is not a `0xC?` escape argument. Every `0xC0..=0xCF` byte is a 2-byte token (see the token table above), so the standard interpreter strides past them correctly.

The rule matters most at a line's **head**: a line can start with an escape, and in 113 of the 1586 partition-1 records of people you can talk to the first line does (`1F C1 00 ...`, the lead character's name, is the common case - `town01` `P1[16]` at record `+0x4C`). A scanner that ends a line at its first `0x00` reads such a line as one byte long, rejects it and continues inside its text, so the dialogue starts one line late.

The engine's segment finder (`man_field_scripts::first_inline_dialog_offset`) walks lines with `legaia_mes::dialog_box::line_end` for that reason; the same walk also stops at the other terminators (`0x01..=0x1E`), so a stray `0x1F` byte in an opcode operand is not accepted as a line lead. Disc-gated test: `engine-scene-host/tests/dialog_escape_led_line_disc.rs`.

Decoded by `legaia_mes::dialog_box`:

- `pack_page` packs one pager page from a `0x1F` lead: every consecutive line up to the control byte, with the `Dispatch` that ends it. The engine types these pages.
- `pack_box` packs window-sized chunks, capped at `LINES_PER_BOX = 3`; a cut with another line after it reports `Dispatch::ImplicitNextPage`, which marks a cut made by the packer, without a pause.
- `pack_boxes` chains pages while the dispatch continues, stopping at `End` / `Terminate` / a `Picker` / field-VM bytecode.

Pinned on real disc bytes by `field_dialog_boxpack_disc`: the Rim Elm sparring partner's (Tetsu) opening narration packs into three full 3-row pages chained by `0x24`, then a 2-row box that opens the 4-option "do you want something today?" topic menu - and that narration's `Mist appeared, .., but` line continues after a `0xC1 0x00` escape. Note the pool also holds the NPC's *other* story-branch lines; the contiguous box run stops where the pager returns control to the field VM (a non-pager control byte), which `Dispatch::Unknown` marks.

### Row window and scrolling

The row table `_DAT_801F3540[]` has the lines currently in the window, and the pager draws every non-null entry. Read off the state handlers (jump table `0x801CEBC0`):

| State | Handler | What it does |
|---|---|---|
| `0x0B` | `0x801D89B8` | Types the row at the table's last index at the [typewriter pace](dialog-font.md#typewriter-pacing); rows above it are drawn in full. A finished row followed by another line takes the next slot, or, with all three slots full, the state changes to `0x0C`. Any other byte ends the page: `_DAT_801F3534 = rows_on_page - 1 + (3 - last_index)`, then the state becomes `0x19`, or `0x0F` while that value is below three. |
| `0x0C` | `0x801D8B5C` | Scrolls: `_DAT_801F2738 -= speed * dt` (`speed` = `_DAT_801F2750`, `0x24`). Past `-0xEF` the table moves up a slot, the next line goes into the last slot and the scroll resets; back to `0x0B`, or to `0x0D` if a press raised the speed. This needs no button press. |
| `0x0D` | `0x801D8C64` | Completes the page: each call adds one more line to the table and shows the typing row in full; with a fourth row in the table, `0x0E`. |
| `0x0E` | `0x801D8D28` | Scrolls the extra lines of the completed page through at `0x25`, one new line per row, then `0x0F` or `0x19` as in `0x0B`. |
| `0x0F` | `0x801D8E3C` | Scrolls away the rows the previous page left above this one, at `speed - speed/4` a call, until `_DAT_801F3534` reaches three; then `0x19`. |
| `0x19` | `0x801D8F4C` | Shows the page-advance hand and waits for a press, then acts on the control byte (below). |

The draw adds `scroll >> 4` to every row's `y` (`0x801D9790`), so a row is `0xF0` scroll units - 15 px - tall; the typing state does not add it. A page turn on `0x24` keeps the table: state `5` puts the next page's first line in the slot below the last row (`0x801D88C8..0x801D89B4`), or goes to `0x0C` first when the table is full, so the previous page stays on screen above the new one until `0x0F` scrolls it away at the new page's end. At `0x19` the window shows only that page's rows.

Confirm while a page types. Every state that types or scrolls reads the newly pressed buttons, masked by the confirm buttons (`_DAT_800846D0 | _DAT_800846D4`). In `0x0B` a press stores `speed = 0x25` and jumps to `0x0D` (`0x801D89B8..0x801D8A04`); during a short-row hold (dispatch case `0x10`, `0x801D86BC`) it does the same when `speed` is still `0x24`, and clears the hold; in `0x0C` and `0x0F` it only raises the speed, and `0x0C` then goes to `0x0D`. State `5` sets the speed back to `0x24` for the next page.

A PCSX-Redux trace of `town01` placement `P1[16]` (`scripts/pcsx-redux/autorun_dialog_typewriter_trace.lua`, the scroll word and the row table as record offsets per vsync) shows each case at `dt = 2`: a two-row first page; a second page whose first row types beneath the two earlier rows and whose next line scrolls in without a press (four calls at `72`), then one earlier row scrolled away (`54` a call) before the wait; and, with confirm presses added, the speed going to `0x25`, state `0x0D` completing the page in two calls, and the scrolls moving at `74` and `56`. The engine (`engine-dialog::dialog_window`) matches both traces on every vsync - `crates/engine-scene-host/tests/dialog_window_disc.rs`.

### Post-page dispatch (state `0x19`)

When the page is full and the user presses confirm (`_DAT_800846D0` / `_DAT_800846D4`), state `0x19` reads the **next control byte** past the box (`*pbVar14 & 0x7F`) and selects the follow-on state directly:

| Control byte | Next pager state | Effect |
|---|---|---|
| `0x25` | `0` -> `1` | box reset, then row buffer cleared (teardown) |
| `0x24` | `3` -> `4` | continue text on the next line, same box (rows preserved) |
| `0x48` | `9` -> `0xA` | box reset, then the closing animation, then a new box |
| `0x4C` followed by `0xFF` | `6` -> `7` | box reset, then row buffer cleared (teardown) |
| `0x2A` | `0x11` -> `0x12` (slide in from the right -> 2-option picker) | 2-option menu in a small top-right box |
| `0x27` | `0x13` -> `0x14` (slide up from the bottom -> 2-option picker) | 2-option `Yes`/`No`-style menu |
| `0x28` | `0x15` -> `0x16` (slide up from the bottom -> 3-option picker) | 3-option menu |
| `0x29` | `0x17` -> `0x18` (slide up from the bottom -> 4-option picker) | 4-option menu |

What the pager does and does not decide. The state numbers above come from the dispatch code at `0x801D8FDC` and the jump table at `0x801CEBC0`. The handlers of the next states show which bytes remove the box and which open a new one. What is *not* in these instructions is the end of the **conversation**: `0x25` and `0x4C 0xFF` clear the row buffer and stop there - the pager neither returns a status nor signals its caller. Whether the dialogue session ends is decided caller-side, in the actor dialog SM `FUN_80039B7C` and the field VM. The pager byte itself only removes the box; its meaning for the session is open.

The box after the press. The pager is an actor in list 0, so it runs on every game tick, even when no box is being typed. Only its state decides what it draws (`0x801D9660..0x801D9774`): states `1` and `2` skip the window (`j 0x801D9868` at `0x801D968C`), `0x0B` draws its typing row, and every other state runs the row loop at `0x801D9770` with the box flag set (`li s6,0x1`), which draws the box (`FUN_8002C69C` at `0x801D99E0`, behind `beq s6,zero` at `0x801D9938`) and draws each non-null row of `_DAT_801F3540`.
The page mark is drawn only in `0x19` (`0x801D9804..0x801D9858`) and the picker box only in the picker states. The press that dismisses a box therefore draws it once more, without the mark, in the new state; the dialog SM then steps that state on by one (`0x80039C5C..0x80039C74`, `0` / `3` / `6` / `9` to `1` / `4` / `7` / `0xA`) before it runs the script after the box.
After `0x25` the idle state `1` draws nothing, so the box is gone after the frame of the press. After `0x24` the idle state `4` keeps the rows (`0x801D8708`) and continues to draw them while the script runs its opcodes, until the SM loads the next line (`4` to `5`, `0x80039FD0..0x8003A000`).
A post-page byte outside the table stores `9` like `0x48` (`li a2,0x9` at `0x801D8FE0`, stored before the byte is tested), so the box collapses; `0x4C FF`'s idle `7` clears the rows but still draws the box, so an empty frame stays until the next line.

Confirming a choice in a picker acts on its continuation byte in the same way (`0x801D9530..0x801D95A4`): it stores `0`, then `3` for a raw `0x24`, `9` for `0x48` or `6` for `0x4C FF`. `retock`'s innkeeper ends its stay offer on `2A .. 24`, so "Do you want to stay the night?" stays on screen, without the picker, through Vahn's nod on "Yes" (`A2 F8 04`, `AD F8 08`) until "Thank you!" appears beneath it.
The port keeps the dismissed panel's rows as `InlineDialogue::held_box` / `CutsceneTimeline::held_box` (`OwnedDialogPanel::held_after_press`), until the next line for a `0x24` and for one tick otherwise, and both hosts draw it when no box is typing. The next line goes on in the same window (`OwnedDialogPanel::resumed_at_segment`): the dialog SM adds one to the idle `4` as it stores the line (`0x80039FDC..0x80039FF0`), and state `5` types beneath the kept rows, or scrolls first when they fill the window. The empty `7` frame is drawn for that one tick as the plain box; the `0xA` collapse folds the box shut ([below](#between-two-boxes-the-collapse-and-the-rest)).

The picker states are reached only through this press: a prompt that ends on a picker open byte waits in `0x19` with the advance hand like any other page, and the menu opens on the confirm. The stores of `0x11` / `0x13` / `0x15` / `0x17` at `0x801D9058..0x801D909C` are the only writers of those four states in the pager, and they are only reached after `0x19`'s press test (`0x801D8FCC..0x801D8FD0`). The engine does the same: `OwnedDialogPanel` leaves a picker prompt waiting, `advance_page` (the press) opens the menu and the next confirm commits the choice. The `--simple-dialogue` fallback panel still opens the menu at once (`opening_menu_at_wait`), because it has no page-turn press.

The automatic press: State `0x19` also counts `_DAT_80073F00` down, before its press test: while the word is positive, each call subtracts the frame step, and the call that takes it to zero or below clears it and replaces the pad word with the confirm binding `0x800846D0` (`0x801D8F4C..0x801D8F88`) - the page turns, or the picker opens, without a button press. While the word is positive the pager also zeroes the pad word on entry in every state (`0x801D8600..0x801D8614`), so the player's own presses do nothing until the automatic press. Field-VM op `4C 89` is its only writer ([script-vm-menuctrl.md](../subsystems/script-vm-menuctrl.md)); 37 sites in 12 scenes issue it (disc-wide census, the cutscene-heavy `izumi`, `koin1`, `uru`, `dream` among them).

A retail capture that pokes `21` at a page end on `retock_innkeeper_talk_open` (frame step 2, `autorun_dialog_picker_open.lua` with `LEGAIA_PICKER_AUTO=21`) reads `19, 17, .. 1` on the next eleven calls and leaves `0x19` on the twelfth. The engine runs it as `OwnedDialogPanel::tick_at_auto` over `World::dialog.auto_press`, which the op writes; all dialog code in `World` treats the automatic press as the player's confirm.

So the picker controls are MES `0x27` / `0x28` / `0x29` **and `0x2A`**:

- The open byte is matched as `byte & 0x7F`, so both the bare `0x27..0x2A` form and the high-bit `0xA7..0xAA` form are accepted; the field scripts use the bare form.
- A menu may have fewer labels than options. Drawing a row does not test its first byte: the row walk steps over as many bytes as the string length routine `FUN_8003CA38` counts (`0x801D9B60..0x801D9BA8`), so the rows without a label show the script bytes behind the last one as text. The developer flag switches in `bubu2`, `jiji`, `koin1`, `koin3`, `ropeway` and `taiku` have four options and one label, and the byte behind the label is `0x21`. `legaia_mes::picker` opens such a menu when that byte is `0x21`. Grade `disassembly` for the row walk, `capture` for the menu opening (the NPC talks of those scenes); the text of the extra rows has not been compared with a retail picture.
- Each picker state computes the box rect from N with constants in the code (above; there is no per-N table) and clamps the choice cursor at `*(DAT_801c6ea4 + 0xc)`.
- On confirm in the picker (`case 0x12` / `0x14` / `0x16` / `0x18`), the pager reads the **continuation byte at `pbVar14[N*2 + 1]`** (past the N-option jump table) - same `0x24` / `0x48` / `0x4C 0xFF` jump table as the post-page dispatch - and advances. The chosen index is in `*(DAT_801c6ea4 + 0xc)`.

`0x2A` is a fourth open byte, not a bare resize. Its arity is not in the dispatch chain above, which only names the entry state; it is in the shared picker-cursor handler at `0x801D941C`, which reads the option count off the *active* state - `li t1,0x2` as the fall-through, `0x16` -> 3, `0x18` -> 4. State `0x12` therefore takes the 2 arm, the same count `0x27`'s `0x14` takes.

Two further instructions settle that `0x12` is a live picker state and not a resize that falls through to something else. The same handler's `bne v1,0x12` tests at `0x801D9474` and `0x801D94D0` make its cursor *clamp* at both ends where every other picker wraps. And the inline-script control handler `FUN_80038050` lists `case 0x2a` alongside `0x27`/`0x28`/`0x29` where it applies the chosen option's relative jump, so the code reads a `0x2A` region as a jump table.

The corpus agrees structurally: retail `0x2A` sites have two jump entries, a valid continuation byte at `O+5`, and two label segments after it. Every inn's `Yes`/`No` offer is one of these (see [`subsystems/inn.md`](../subsystems/inn.md#the-trigger-the-pickers-own-jump-table)), so a decoder that stops at `0x29` finds no inn menu at all.

<a id="between-two-boxes-the-collapse-and-the-rest"></a>

### Delay between boxes

A press that ends a box stores state `9`, and the box closes over several frames. State `0xA` ramps `_DAT_801F274C` by `step << 9` a call up to `0x1000`, and the call that finds it there stores the idle state `1` and `_DAT_801F273C = 0x18` (`0x801D92A4..0x801D92F0`). At the head of every call the pager counts that word down by the frame step and leaves before its dispatch until it reads zero (`0x801D8630..0x801D864C`).

So the pager pauses (a rest) after every closed box, and a box that a script opens during the rest stays in its load state `2` and types nothing. Counted in calls after the press: the ramp (`4` at frame step 2, `3` at step 3), the call that finds it full, then the rest (`12` at step 2, `8` at step 3). The first live call is the eighteenth at step 2, 36 vsyncs after the press, and the thirteenth at step 3.

| `garmel` pre-Zeto, step 2 | Vsync |
|---|---|
| the press, state `0xA` | 135 |
| idle `1`, the rest starts | 145 |
| the script stores the next box's `2` | 155 |
| its first row types (`0x0B`) | 171 |

A box opened with the rest run out types on its second call (state `2` on vsync 309, `0x0B` on 311 in the same film). A `0x24` continuation stores `3`, a `0x25` stores `0` and a `4C FF` stores `6` (`0x801D901C..0x801D903C`): none collapses and none rests, so the line behind a `4C FF` types on the second call in the box still up (`jouind` `P2[4]`, `bubu2` `P2[2]`). A `0x48` turn inside one conversation takes the same collapse and rest with its rows cleared. A picker's commit is the other way round: it stores `0` before it tests its continuation byte (`0x801D9548`), so it collapses and rests on a `0x48` continuation only, and the box after a `Yes` that continues on a label's `0x1F` (the Disco King's lesson offer, `koin3` `P2[5]`) loads at once; the port's `HeldBox::after_picker_commit`.

Engine side: `legaia_engine_dialog::dialog_window::PagerRest`, held at `World::dialog.pager_rest`, takes one call a game frame from the world's tick; a press that closes a box (`HeldBox::collapses`) starts it, and while its call is the frame's no panel loads, types or reads a press. The `0x48` turn's own collapse stays inside `RowWindow`.

`DialogState::closing_box` holds the box while it folds, so both hosts draw the collapse whether or not the talk that owned it still runs (`dialog_screens::dialog_snapshot`). At frame step 2 a three-row box goes out 45, 33, 20 and 8 pixels tall over eight vsyncs; the last is the two borders back to back, with no fill (`geremi` `P1[64]` on PCSX-Redux). No box folds under a battle or a menu session, whose overlays load over the pager's.

A rested call is a return at the pager's head (`0x801D8630..0x801D864C`, to the epilogue `0x801D9C0C`), not a missing call, so a box the record opens inside the rest keeps the game frame's call grid through it and takes its first live call on the frame the rest runs out on. The port keeps that grid by running every pager call on a game frame ([below](#the-pager-on-the-game-frames)): `jouind` `P2[4]`'s second box opens in state `2` on vsync 1704, types from 1722 and waits from 1756 on retail and in the port. 

<a id="the-pager-on-the-game-frames"></a>

### Pager timing in game frames

The pager is an actor in list 0, so it is called once per game frame. The port's panel used to count vsyncs since its last call. That count drifts away from the game frames when the frame step changes inside a box or during a rest: `teien` `P2[1]`'s second box reads `0x19` on vsync `230`, between the frames that open on `228` and `231`, against retail's `228`, and the page behind it lands a frame late. `WorldToggles::pager_frame_phase` (on; `LEGAIA_PAGER_FRAME_PHASE=0` turns it off) makes the call on the vsync where a game frame starts (`pager_call_on_game_frame`).
In the comparison with the cutscene recordings, the boxes then wait and turn pages on the same vsyncs as retail (`teien` `P2[1]`'s four boxes settle on retail's `147`, `228`, `351` and `522`), and the total lag at the last op falls from `155` to `148` vsyncs: `teien` `P2[1]` `6` to `0`, `noaru` `P2[31]` `20` to `14`, `jouind` `P2[4]` `4` to `0`. Scenes that already ran early because of the field frame cost no longer have the late page that hid it (`korb3` `P2[2]` `-3` to `-6`, `conc2` `P2[12]` `2` to `-5`).

<a id="where-the-press-is-read"></a>

### Input read

The pager reads the frame's newly pressed buttons once, at the start of the call (`lw s1,-0x478c(a0)` at `0x801D85B4`, the edge word `_DAT_8007B874` the pad builder latched as the frame before ended), and acts according to the state at that moment. 

- A press is the entering state's. Every arm that stores the wait `0x19` jumps to the common end of the routine (`0x801D8AD0`, `0x801D8CF4`, `0x801D8F40`), so the wait's press test (`0x801D8FB4..0x801D8FD4`) first runs on the next call. A press on the frame whose call types or scrolls the last row in is that arm's: it raises the skip speed and turns nothing. If the player taps the button repeatedly, a page therefore waits for the press after the one its scroll read (`kor5` `P2[5]`: `0x0E` to `0x19` on vsync 870, state `4` on 879, nine vsyncs under a press every eight).
- A page turn is dispatched in the call that reads it. The wait's call stores the next state and the dialog SM behind it in the walk steps that on, so the next call loads the line: `town01` `P1[16]` leaves the wait on vsync `23` and types from `25`. The port turns the page inside the call (`OwnedDialogPanel::advance_page_in_call`); left to the next one, each page cost a game frame.
- A skip acts in the call that reads it. A press over a typing page stores `0x0D` in that call, two vsyncs after the frame whose builder latched it at step 2.
- Which call reads a press depends on the frame before's cost. The pad builder samples the pad as the frame body ends ([`pad_latency`](../../crates/engine-core/src/world/pad_latency.rs)), so a press that starts on a frame's opening vsync is in the next frame's edge word when the frame costs a vsync or more (`263` hblanks) and one frame later when it costs less. Under a mash that decides which arm spends the press.

  `nilboa` `P2[85]`'s box at vsync `1612` opens on a press: retail's frames there cost `271` to `277` hblanks, the opening call (state `2`) reads the press and spends it, and the page types on to the next press (`0x0D` on `1622`, `0x19` on `1628`). A frame priced under `263` reads it a frame later, over the typing page, which skips (`0x0D` on `1616`), and the record runs on a mash period early. The close law is the same on both sides, so the port turns this box on retail's vsyncs only with those frames [priced by path](../subsystems/engine/derived-frame-cost.md).

The port keeps both on retail's pad pipeline (`WorldToggles::immediate_pad` off): the typing press is handed to the panel ahead of the vsync's call (`OwnedDialogPanel::confirm_while_typing`), and a confirm on the call that stored the wait is spent (`OwnedDialogPanel::take_wait_entered`). With the immediate pad a press is delivered on its own vsync and read by the call after, the frame the pipeline would have cost.

Films under a Cross mash ([walk film](../tooling/walk-film.md#the-musics-columns), the `pager` column on both sides): a three-page town talk (`town01_npc16_dialogue_first_page`) reaches every page wait within a vsync of retail's over three talks, and `garmel`'s pre-Zeto beat rings its cue on retail's vsync.

<a id="the-picker-slide-states-0x11--0x13--0x15--0x17"></a>

### Picker slide

No picker is usable on the press that opens it. The odd picker states are a **slide**: the box moves from off screen to its rect over a fixed span, and only the even state after it takes input. The box does not change size. The jump table at `0x801CEBC0` sends `0x11` to `0x801D92F4`, and `0x13` / `0x15` / `0x17` to one shared handler at `0x801D9350`; the input states `0x12` / `0x14` / `0x16` / `0x18` all go to `0x801D941C`.

- The press: every confirm in `0x19` stores the marker `+0x54 = 0x309` and clears `+0x14` / `+0x16` / `+0x18` on the pager actor (`0x801D90A0..0x801D90B8`), for every control byte, so a page turn also leaves the sentinel behind as well.
- The first call in the odd state sees `+0x54 == 0x309` and initialises the slide: span `+0x50 = 0x18`, count `+0x54 = 0x18`, start `(+0x3C, +0x3E)`, target `(+0x14, +0x16)`, size `(+0x24, +0x26)`. For `0x2A` that is start `(0x150, 0x4A)`, target `(0xD8, 0x4A)`, size `(0x58, 0x1A)` (`0x801D9314..0x801D934C`): the box enters from the right edge. For `0x27` / `0x28` / `0x29` it is start `(0x26, 0xF0)` and the N-option rect above (`0x801D9398..0x801D93F0`): the box rises from the bottom edge.
- Every later call subtracts the frame step from the count; the call that takes it to zero or below stores 0 and changes to the even state (`0x801D93F4..0x801D9418`).
- The draw (`0x801D9A08..0x801D9ADC`) skips the picker box while the count is the marker value, and otherwise places it at `target + (start - target) * count / span` per axis (signed division, truncating), with the labels at `x + 0x10` and a 15-px pitch - the labels travel with the box. The option hand (`FUN_8002B994` kind 0) is drawn only once the count is 0 (`0x801D9BB4..0x801D9BE4`).

A PCSX-Redux capture from `retock_inn_stay_prompt` - the retock innkeeper's offer of a stay, at the page that ends with `0x2A` - shows it at frame step 2 (`autorun_dialog_picker_open.lua`, which logs the pager actor's slide fields and the box origin the draw formula gives them):

| Pager call | State | Count | Box origin |
|---|---|---|---|
| the press | `0x19` -> `0x11` | `0x309` | not drawn |
| 1 | `0x11` | 24 | `(336, 74)` - past the right edge |
| 2 .. 12 | `0x11` | 22, 20, .. 2 | `(326, 74)`, `(316, 74)`, .. `(226, 74)` - 10 px a call |
| 13 | `0x12` | 0 | `(216, 74)`, hand drawn; input read from call 14 |

So the menu takes input thirteen pager calls - 26 vsyncs - after the press, and screenshots taken at the same time show the box entering from the right. The same capture from `retock_innkeeper_talk_open` (a re-talk after the stay) repeats the sequence call for call. The `0x27` / `0x28` / `0x29` slide has the same count sequence, and a capture of the 4-option case confirms that the box rises. The state `town01_tetsu_topic_prompt` is at the page wait before Tetsu's `0x29` topic list; one press gives:

| Pager call | State | Count | Box origin |
|---|---|---|---|
| the press | `0x19` -> `0x17` | `0x309` | not drawn |
| 1 | `0x17` | 24 | `(38, 240)` - below the bottom edge |
| 2 .. 12 | `0x17` | 22, 20, .. 2 | y `232, 224, 217, 209, 201, 194, 186, 178, 171, 163, 155` at x 38 |
| 13 | `0x18` | 0 | `(38, 148)`, hand drawn; input read from call 14 |

The box is the full 244 x 56 four-row rect from the first drawn call, and its labels move with it; y falls by 92 x 2/24 a call, truncated, so the steps run 8, 8, 7 px and repeat. The state changes one vsync after the press, the slide's first call follows on the next pager call, and input opens 26 vsyncs after the state change - the same timing as the `0x2A` slide. The 2- and 3-option lists share the start `(0x26, 0xF0)` and the count sequence; only the target rect differs (the formula above), so each rises `0xF0 - y_target` pixels over the same twelve calls. Repeating the run from the same state gives the same sequence.

The call that takes the count to zero steps to the even state and branches straight to the draw (`j 0x801D95AC` at `0x801D9414`), past the cursor handler, so the first call that can read Up / Down or confirm is the one after it. The option hand is already up on the zeroing call.

The slide is in `engine-dialog::dialog_picker_slide`: the press stores the marker, each pager call it runs while the menu is open advances the count at the frame step, and `OwnedDialogPanel::picker_rect` / `picker_hand_drawn` / `picker_takes_input` return the box, whether the hand is drawn, and whether input is accepted. Both hosts (the native window's `dialog_stage_layout` and the play page's `play_dialog`) draw the box and its labels at that rect and the hand only after the slide; the panel ignores Up / Down and confirm until the slide rests, and a `0x2A` cursor clamps. The final rects come from `legaia_mes::picker_box_rect` and the starts from `picker_slide_start`. The simplified `--simple-dialogue` panel, which opens its menu without a press, opens it without the slide.

### Picker control-region layout

Relative to the open byte at index `O`, a picker occupies:

```text
[ .. 0x1F prompt segment .. 0x00 ]   the box text shown above the menu
O                                     open byte (0x27 / 0x28 / 0x29)
O+1 .. O+N*2                          N option entries, 2 bytes each (i16 LE)
O+N*2+1                               continuation byte (0x24/0x25/0x48/0x4C 0xFF)
                                      OR the first label's 0x1F (immediate-labels)
[ optional 0x4C 0xFF terminate ]
N * [ 0x1F label segment 0x00 ]       the on-screen option labels
```

The on-screen **option labels are standard `0x1F`-lead glyph segments located after the continuation byte** (the pager render loop at `FUN_801D84D0` ~lines 2166-2185 measures each with `FUN_8003CA38` and draws it with `FUN_80036888`). The 2-byte entries between the open byte and the continuation are the per-option **jump table**, not the labels.

Two continuation forms: the byte at `O+N*2+1` is either a post-page dispatch byte (`0x24`/`0x25`/`0x48`/`0x4C`) before the labels, or the first label's `0x1F` lead directly - an **immediate-labels** menu with no post-page continuation. The `izumi` book menu uses the dispatch-byte form; **Rim Elm's Tetsu spar menu** (and town01's other pickers) use the immediate-labels form (open `0x29`, 4 jump entries, then the labels - option 2 "I want to practice with you." is the training fight). `parse_picker_at` accepts both; pinned live by `scripts/pcsx-redux/autorun_tetsu_picker_data.lua` (the spar dialogue buffer) + disc-gated `tetsu_spar_picker_disc`.

Each 2-byte entry is a **signed 16-bit little-endian relative jump**. The inline-script control handler `FUN_80038050` (the per-actor `actor[+0x90]` script stepper, distinct from the pager) applies it on confirm: it reads the cursor at `DAT_801C6EA4+0xC` and sets the script PC `actor[+0x9E]` to

```text
new_pc = (O + 1 + index*2) + i16_LE(entry[index])
```

i.e. the displacement is relative to the **start of that option's own 2-byte entry**. Pinned empirically: the `izumi` book menu occurs four times, for different points in the story. From one copy to the next, all four option entries change by the same amount (-518 / -564 / -549), as expected for relative jumps to fixed targets, and every decoded option across the field corpus jumps to a byte inside its own script. Parser `legaia_mes::picker` (`scan_pickers` / `parse_picker_at` + `Picker::jump_target`); disc-gated regression `field_dialog_pickers_disc`.

### The option cursor

There is one cursor word for every box, `*(DAT_801C6EA4 + 0xC)`; the pager's Up / Down handler at `0x801D941C` moves it but never resets it. The script runner resets it: each time `FUN_80039B7C` passes a line to the pager, it copies the preset word `+0xE` into the cursor and clears the preset (`lhu v1,0xe(v0)` / `sh zero,0xe(v0)` / `sh v1,0xc(v0)` at `0x80039F90..0x80039F98`).

So every picker opens on row 0, unless op `4C E0 <n>` with `n >= 100` set the preset to `n - 100` before it - `izumi`'s statue pages do (`4C E0 65` .. `67`), the only carriers on the disc.

A box continued by a `0x24` keeps its rows, but the cursor is still reset: `teien`'s "You're the ones who got rid of the Mist, right?" is asked again after No, and the cursor then starts on Yes. Port: `OwnedDialogPanel::seat_picker_cursor`, called with the preset from `World::apply_dialog_window_format` on every line load.

The engine consumes this directly: `engine_dialog::dialog::OwnedDialogPanel::from_inline_dialog` attaches the picker when it immediately follows the box's prompt segment; `legaia-engine play-window` draws the option labels under the prompt with an Up/Down cursor, and a confirm press runs `OwnedDialogPanel::confirm_menu` - the engine port of `FUN_80038050`: it applies the chosen option's relative jump, resumes typing at that branch's reply segment, and attaches a nested menu if one follows.

For the **faithful** path, `engine_field::inline_dialogue` (`World::step_inline_dialogue`, the port of the dialog SM `FUN_80039B7C`) runs the whole inline interaction script through the real field VM: it executes the control bytecode between text segments (story-flag tests, `SET`/`CLEAR` flag ops, scene changes) and pauses only at each `0x1F` segment to show a box. The script of a chosen option therefore runs before the reply is shown. It is gated by `World::toggles.use_vm_dialogue` (default `false` at the engine-core level; `legaia-engine play-window` enables it **by default**, and `--simple-dialogue` selects the simplified typewriter instead).

## CLI

```
mes info       <PATH>              # size, line leads, whether it is the empty section
mes disasm     <PATH> [--start H]  # walk the bytecode, print decoded tokens
mes events     <PATH> [--start H]  # walk the interpreter over one line
mes boxes      <PATH> [--start H]  # group a branch's lines into dialog boxes
```

## Related

- [`dialog-font.md`](dialog-font.md) - proportional dialog font in VRAM.
- [`reference/functions.md`](../reference/functions.md) - the four MES interpreter functions. (`FUN_8001FD44` is not one of them - it is the scene-change packet. Field dialogue has no dedicated opcode: it is the actor's inline interaction-script MES text, shown by the actor-dialog SM `FUN_80039b7c` + pager `FUN_801D84D0`, triggered by the touch / button-press interaction, not by an opcode (op `0x3E` with `op0 < 100` is the scripted-battle install) - see [`subsystems/script-vm.md` § Field dialogue](../subsystems/script-vm.md#field-dialogue-has-no-opcode).)
- [`subsystems/script-vm.md`](../subsystems/script-vm.md) - field-VM opcode reference. Note `0x3F` is the named scene-change, not a dialog op.
