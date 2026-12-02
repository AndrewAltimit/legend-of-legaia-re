# legaia-web-save-editor

The site's save editor, as `#[wasm_bindgen]` exports over
[`legaia-save`](../save/README.md). The visitor picks a memory card or a
single save; it is read and edited in WASM memory and downloaded back, and
nothing is uploaded. The page is `site/_content/tooling/save-editor.html`; the
player's guide is [installing mods](../../docs/guides/installing-mods.md#the-save-editor).

## What lives here

| Module | What it does |
|---|---|
| `names` | The inventory's item names, decoded from the boot executable the page reads out of the player's own disc image (`legaia_game_tables::item_names`), with the heroes' renamable weapons marked so the page can put the save's names in. The site carries no game text. |
| `editor` | The model: the fields of a retail SC block the editor shows (coins, gold, each party member's level, EXP, HP, MP and base stats, item counts), the game's range for each, the warnings an out-of-range value raises with the value its fix writes, targeted edits that restamp the block checksum, the diff between two copies, and export to another container format. |

The exports are `save_editor_open` (list saves, fields, warnings and export
targets as JSON), `save_editor_apply` (edits in, edited container out),
`save_editor_diff` (what changed), `save_editor_export` (write as a format)
and `save_editor_item_names` (the disc executable's item names, as JSON; an
inventory row in `save_editor_open` and `save_editor_diff` carries its `item`
id for them).

## The rules it keeps

- An edit writes its own field and the block's additive checksum, and
  nothing else - except a party member's level, HP and MP, whose copy in the
  load screen's save summary follows when that copy agreed with the record.
  `save_editor_diff` counts every changed byte outside those; the page shows
  it so a bug cannot hide.
- An edit outside the game's range is refused. Out-of-range values already in
  a save are warnings, each with the value its fix writes. The casino coin
  bank uses `legaia_save::coin_repair::plan_coin_fix`, which undoes the
  overflow an older Delilas Challenge build banked.
- Containers are detected by content (`legaia_save::emu::detect_any`), every
  format [`emu`](../save/src/emu.rs) knows. The signed ones (`.vmp`, `.psv`)
  are read and edited in memory but only written out as another format
  (`legaia_save::emu::convert`).

## What it must not depend on

**No engine crate.** It is a tool crate beside `web-patcher`, so
`scripts/ci/check-crate-layering.py` fails if it ever names one.

## The bundle

An `rlib`, linked into the tool bundle by
[`legaia-web-viewer`](../web-viewer/README.md)'s `extern crate` line, so the
exports reach the page through `legaia_web_viewer.js`.

## Tests

`src/tests.rs` builds synthetic cards (no disc data): listing, the round trip
in every unsigned format, edits that change only the field and checksum
words, conversion to every format and back, the coin-overflow warning and its
fix, the preview mirror, refused edits, and a signed card exported as a raw
one. `src/names.rs` decodes synthetic executables: the USA and a PAL table,
the party-named weapons, a patched name, and the builds it refuses. `cargo test -p legaia-web-save-editor`.
