# `legaia-font`

Loader and layout helper for the proportional dialog font.

The font itself is documented in [`docs/formats/dialog-font.md`](../../docs/formats/dialog-font.md). This crate consumes the artifacts produced by `font-extract` (below) at `extracted/font/`:

- `dialog_font_atlas.png` - 224×210 RGBA atlas (16 cols × 14 rows of 14×15-pixel glyph cells, packed without inter-cell padding). Glyph cell `c` (for `c in 0x20..=0xFF`) lives at column `c & 0x0F`, row `(c - 0x20) >> 4`.
- `dialog_font_widths.csv` - per-character pixel advance.
- `dialog_font_metadata.json` - VRAM provenance + escape-sequence table (informational).

`font-extract` writes two further files that the loader doesn't read:
`dialog_font_sheet.png` (the raw 256×256 tile page as it sits in VRAM, before
atlas packing) and `dialog_font_vram_4bpp.bin` (the literal packed 4bpp pixels,
for tooling that hunts the on-disc carrier of the font).

## API surface

```rust
use legaia_font::Font;

let font = Font::load_from_extracted("extracted")?;
let layout = font.layout("Hello world");
for g in &layout.glyphs {
    // g.dst_x, g.dst_y, g.width, g.height, g.atlas_x, g.atlas_y
}
let total_width = layout.advance_x;
```

### Measuring translated text

`Font::measure(bytes, &MeasureOptions)` returns the pen advance of an encoded string the way retail draws it: substitution tokens (`0xC1..=0xC5`, `0xC7`) are expanded through a caller-supplied resolver first, `0xCE` escapes take the escape table's advance (numeric ones `8` px per digit), `0xCF` is free, and each glyph advances `width + glyph_pad + 1`. `glyph_pad` is `1` for the field dialog box (`MeasureOptions::dialog()`) and `0` everywhere else. Tokens the resolver cannot answer are listed in `TextMeasure::unresolved`, so a caller can tell when a width is only a lower bound.

`limits::TEXT_LIMITS` holds the pinned per-context budgets (`TextLimit { context, max_px, max_lines, wraps, glyph_pad, provenance }`; `limit_for`, `TextLimit::fits`). No retail surface wraps. Derivations: [`docs/formats/dialog-font.md`](../../docs/formats/dialog-font.md#line-width-and-wrapping).

`escape_icons::EscapeIcons::from_disc(prot_head, scus)` decodes the sprite every `0xCE` escape draws (buttons, badges, equip-slot and element icons) off the boot-resident TIMs at the head of `PROT.DAT`, as RGBA; `Font::pen_items` reports each escape's operand so a preview can draw it. See [`docs/formats/dialog-font.md`](../../docs/formats/dialog-font.md#escape-table-0x80074050).

`button_pictures` holds the drawn Xbox and Nintendo cells for the eight button escapes (`0xCE` codes 0 to 7). `set_button_pictures` picks which picture each code draws on this thread; the default is the disc's own.

`Font::wrap_bytes` / `layout_wrapped` are engine conveniences with no retail counterpart.

`glyph_count::typewriter_glyph_count` ports retail `FUN_80036044`: the unit count the field dialog pager's typewriter reveal steps through (not a width). `Font::with_sprite_cells` attaches the menu sprite cells retail blits beside the font (menu numerals, the list page header and arrows), addressed by the `sprite_cell_ids` constants.

`Font::placeholder()` is the no-disc fallback: a hand-rolled 5x7 ASCII bitmap (`builtin`), so a first run before `font-extract` still draws readable text.

The crate does **not** depend on a renderer - it only produces glyph rectangles in atlas coordinates and screen-relative offsets. Renderer integration lives in `legaia-engine-render`.

### Accented Latin

`cell_text::display_name(raw, level_mark)` renders a disc string the way the font page draws it for a host showing it in a system font: cell `0x24` (`$`) is the level mark (`cell_text::level_mark(exe)`: `Lv`, `Nv` on the French page), so the monster archive's `Gimard $2` reads `Gimard Lv2`, and cell `0x2A` (`*`) is `×`. Stored strings stay raw; the font-atlas path needs no mapping.

`latin::LATIN_CELLS` is the byte layout for accented Latin (CP437 / CP850, the bytes the PAL discs write) with each cell's ASCII fold and glyph recipe; `latin::fold_for_char` / `fold_for_byte` / `drawn_byte_for_char` answer the lookups, and `LANGUAGE_SETS` lists the characters per language. `accent_font::build_accent_font(page, widths)` rebuilds every recipe cell from the page's own base letters plus a drawn mark, `accent_font_state` tells whether a disc already carries the result, and `cell_draw` classifies a byte as drawing, overprinting (ink, zero advance) or blank. See [`docs/formats/dialog-font.md`](../../docs/formats/dialog-font.md#the-accent-font).

### Disc-only construction (no save state)

`Font::from_disc_tim_and_scus(font_tim, scus)` builds the real proportional font straight from a disc: the glyph bitmaps come from the on-disc font TIM (`PROT.DAT` at `FONT_TIM_PROT_DAT_OFFSET` = `0x7F40`, a 4bpp 256×256 page at framebuffer `(896, 0)`), the advances from the SCUS width table. It yields the byte-identical whitewashed atlas `load_from_extracted` produces, so a disc-only consumer - the WASM site's pause menu - renders text exactly like native **without** shipping a save state. See [`docs/formats/dialog-font.md`](../../docs/formats/dialog-font.md#on-disc-carrier). The `font-extract --disc` CLI mode (below) is the same path.

## `font-extract` binary

The crate ships a `font-extract` binary that writes the `extracted/font/` artifacts from a disc-extracted `SCUS_942.54` plus **one** glyph source - either the disc itself or a mednafen save state. `--scus` defaults to `extracted/SCUS_942.54` and `--out` to `extracted/font` (both resolved against the current directory); both modes write the same five files:

```bash
# Disc-only mode: the font TIM is read straight off the disc image (or an
# already-extracted PROT.DAT) - no emulator or save state needed. This is
# also what the `legaia-extract` font step runs.
font-extract --disc "/path/to/Legend of Legaia (USA).bin"
font-extract --disc extracted/PROT.DAT

# Save-state mode: reads the live VRAM tile-page from a mednafen save state.
font-extract --save "$HOME/.mednafen/mcs/Legend of Legaia (USA).<hash>.mc0"

# Explicit form
font-extract \
    --scus extracted/SCUS_942.54 \
    --disc "/path/to/Legend of Legaia (USA).bin" \
    --out extracted/font
```

Save-state pipeline:

1. Parse the PSX-EXE header on `SCUS_942.54` for its t_addr; read the 256-byte width table at RAM `0x80073F1C` and the 38×4-byte escape table at `0x80074050`.
2. Open the mednafen save state, gunzip if needed, validate the `MDFNSVST` magic, find the `&GPURAM[0][0]` variable inside the `GPU` section, and slice out the 1 MB VRAM payload.
3. Read the dialog CLUT at VRAM (96, 510) and the 4bpp font tile-page at VRAM (896, 0)..(960, 256).
4. Decode 4bpp + CLUT to RGBA8 and write the artifacts.

Any in-game save state works; the font tile-page is byte-identical across captures - and byte-identical to what `--disc` reads from the on-disc TIM, so the two modes are interchangeable.

## Game data

Atlas pixels and widths are derived from a Sony executable + VRAM dump and are tracked in the gitignored `extracted/` tree, never checked in. This crate ships as code only; loading the runtime artifacts is a deployment concern.
