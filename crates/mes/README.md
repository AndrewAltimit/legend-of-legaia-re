# legaia-mes

The byte encoding of Legaia's dialog text (MES): the token walker, bytecode
interpreter, dialog pacer, option pickers and box grouping.

The encoding is read off the four SCUS text routines (`FUN_8003CA38` stride
walker, `FUN_80036044` glyph count, `FUN_80036888` renderer, `FUN_80036514`
substitution expander). There is no container to parse. Lines sit inline in
each scene's MAN, and the asset type named `MES` (`0x04`) is the same empty
40-byte section in every bundle (`is_empty_section`); see
[`docs/formats/mes.md`](../../docs/formats/mes.md#storage).

## Bytecode tokens

`iter_tokens` streams a message as `Token`s using the shared byte
classification of the four SCUS routines:

| Bytes | `Token` |
|---|---|
| `0x00..=0x1E` | `EndOfMessage` - the walker stops. |
| `0x1F..=0x7F` (not `0x5E`), `0xA0..=0xBF`, `0xD0..=0xFE` | `Glyph` - font tile index. |
| `0xC0` / `0xC6` / `0xC8..=0xCD` `XX` | `WideGlyph` (2-byte stride). |
| `0xC1..=0xC5` / `0xC7` `XX` | `Substitute` - character / item / magic / art / terrain name. |
| `0xCE XX` (alias `0x5E`) | `Spacing` - advance without a glyph. |
| `0xCF XX` (alias `0xFF`) | `SkipTwo`. |
| `0x80..=0x9F` | `Control` - glyphs to the walker, but the dialog pager `FUN_801D84D0` halts on them. |

The input aliases are normalised in the iterator. Per-byte detail and the
name tables each substitution reads: [`docs/formats/mes.md`](../../docs/formats/mes.md#bytecode-encoding).

## Out of scope

- Decode the bytecode to readable text itself. The glyph→character mapping
  *is* known - the proportional dialog font (glyph atlas + width table) is
  extracted by [`crates/font`](../font/README.md) (`font-extract --disc`, or
  the `legaia-extract` `font/` step), and the byte space `0x20..=0x7E` maps to
  plain ASCII. The text-decoding consumers live elsewhere: the engine's
  dialog renderer draws MES glyph streams through `legaia-font`, and the
  translation codec (`legaia-patcher translate export`, see
  [`docs/tooling/translation/`](../../docs/tooling/translation/index.md)) is the
  user-facing dialog-text path.

## Bytecode interpreter

`interp::Interpreter` (`FUN_80036514`) walks the bytecode from a byte offset
and emits a higher-level `MesEvent` stream
(`Glyph` / `WideGlyph` / `Substitute` with a `SubstituteKind` / `Spacing` /
`SkipTwo` / `Control` / `EndOfMessage`). `DialogPlayer` paces it a few glyphs
per frame and pauses on `Control` bytes. `Interpreter::render_summary` formats events as a printable
diff-friendly form; `EventStats` is a histogram. See
[`docs/formats/mes.md`](../../docs/formats/mes.md) for the event
catalogue.

## Option-picker decoder

`picker` decodes the multiple-choice menus embedded in field-VM inline
interaction scripts (open bytes `0x27`/`0x28`/`0x29` = 2/3/4 options). A
picker is `[open][N×2-byte i16 LE jump table][continuation][N × 0x1F label
segments]`; each 2-byte entry is a signed relative jump the inline-script
control handler `FUN_80038050` applies on confirm
(`new_pc = (open + 1 + index*2) + rel_jump`). `scan_pickers` finds every
genuine picker in an inline buffer (structural validation rejects coincidental
open bytes); `parse_picker_at` decodes one at a known offset;
`Picker::jump_target` resolves an option's branch. See
[`docs/formats/mes.md` § Picker control-region layout](../../docs/formats/mes.md).

## Dialog-box grouping

`dialog_box` groups a conversation branch's `0x1F` segments the way retail's
per-actor dialog SM (`FUN_80039B7C`) pages them: up to `LINES_PER_BOX` rows
per window, then the control byte after the last row decides what the pager
does next (`Dispatch`). `pack_box` / `pack_boxes` walk that grouping from a
starting lead - the view a caller editing a MAN's dialog needs, where what
matters is which lines share a window.

## CLI

```bash
mes info       <path>             # size, line leads, whether it is the empty section
mes disasm     <path> [--start H] # walk bytecode tokens
mes events     <path> [--start H] # walk one line via the interpreter
mes boxes      <path> [--start H] [--limit N] [--all] [--unfiltered]
```

## See also

- [`docs/formats/mes.md`](../../docs/formats/mes.md)
- [`docs/subsystems/script-vm.md`](../../docs/subsystems/script-vm.md)
  - opcode `0x3F` of the field VM is the dialog opener.
