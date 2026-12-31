# Translation / language packs

`legaia-patcher translate` exports the text of a retail disc you supply as an
editable YAML language pack, and applies a filled pack to a copy of that disc.
It is made for community translations: export the pack, fill in its
`translation:` fields in any text editor, and import it. The port's launcher
and play page also take the `.yaml` itself, without a patched disc
([installing mods](../../guides/installing-mods.md#playing-in-another-language)).

The pack comes from your own disc, and no game data is redistributed. To share a
translation, share a PPF patch or a distributable pack
([below](#two-pack-shapes)).

If you are new to this, start with the beginner guide,
[Translating the game](../../guides/translating.md). The pages in this folder are
the reference:

| Page | Covers |
|---|---|
| [`index.md`](index.md) (this page) | Pack shapes, the workflow, what may be committed, the site, coverage, and the full CLI reference. |
| [`pack-format.md`](pack-format.md) | The YAML schema, sections and key shapes, text markup and encoding, line granularity. |
| [`space-and-budgets.md`](space-and-budgets.md) | How much room each kind of text has, where that room comes from, and what happens when a line does not fit. |
| [`dialog-import.md`](dialog-import.md) | How scene dialog is rewritten and recompressed, rollback, relayout, streaming dungeon scenes, the dialog-carrier gate, and the ordering around the randomizer. |
| [`ui-strings.md`](ui-strings.md) | The overlay `ui_menu` pools, strict pools, `system_text`, and the battle command chips. |
| [`textures-and-fonts.md`](textures-and-fonts.md) | Text baked into textures, and the scope of a font patch. |

Implementation: [`crates/translate/src/`](../../../crates/translate/src/)
(the module docs cover the internals). Writes go through
[`legaia_disc_patch::disc::DiscPatcher`](../randomizer.md): every touched sector's
EDC/ECC is re-encoded. No LBA moves unless you opt into the whole-sector
relayout ([`dialog-import.md`](dialog-import.md#disc-relayout---allow-relayout)).

## Two pack shapes

A pack comes in two shapes that share one schema:

| Shape | `source:` | Holds | Lives |
|---|---|---|---|
| working | yes | the disc's own text (for the translator to read) | your machine only |
| distributable | no | only the *new* translated text, keyed by disc coordinates | shareable / committable |

`translate strip` turns a filled working pack into a distributable one. It
drops every `source:` and `context:` field and every unfilled entry. What is left is
a list of keys and translations with their byte-budget hints.

The `key` (`scus:str:0x<va>`, `scus:party:<n>`, `man:<prot>:0x<off>`,
`raw:<prot>:0x<off>`, ...; all shapes in
[`pack-format.md`](pack-format.md#sections-and-key-shapes)) is a disc
coordinate, not text, so a distributable pack carries none of the original
script. Commit or publish only this shape. The
packs in [`site/lang/`](../../../site/lang/) have it, and a disc-free
test (`translation_shipped_packs.rs`) fails the build if any tracked pack
still carries a `source:` field.

The game's text can also get into a pack without a `source:` field. For example,
an automatic fill can return the English line with its words in reverse order,
and a test without a disc has nothing to compare it with. The same test file
therefore has a disc-gated check
(`shipped_translations_are_not_the_source_reversed`), which reads the source
from the disc and fails on a translation that is its own line reversed, whole or
with words dropped. A line that nobody has translated is left out of the pack
and not filled with English. The importer leaves such a line byte-identical.

A distributable pack has no source to check against, so its `budget` is only a
hint. `import` (and `translate stats --input`) measures every target on the disc
being patched, by the string's own span or the segment's own `0x1F .. 0x00`
framing. It rejects an entry that does not fit, or whose length on the disc
disagrees with the hint. The length check detects a wrong disc, as the `source`
does for a working pack.

## Workflow

Every disc argument takes a raw Mode 2/2352 `.bin` or a `.cue` sheet
(resolved to the `.bin` it references). `stats` and `import` summarize
skipped / over-budget entries per reason; pass `--verbose` to print every
entry individually.

```bash
# 1. Dump the source text into a working pack (once).
legaia-patcher translate export --input "Legend of Legaia (USA).bin" -o legaia_en.yaml

# 2. Make a skeleton for your language (fr de es it pl pt-BR ja ru zh ko ...).
#    --resume seeds it from an already-published pack so you can keep editing a
#    shipped translation without anyone redistributing the source.
legaia-patcher translate init --lang fr --from legaia_en.yaml \
    --contributor "you" [--resume site/lang/fr.yaml] -o legaia_fr.yaml

# 3. Fill `translation:` fields (editor, script, AI pass - your choice).
#    --chunk N splits the skeleton into N-entry files for a parallel bulk fill.
#    Recombine them onto the base pack (--pack repeatable, applied in order;
#    every input is read before the output is written, so -o may be the base).
legaia-patcher translate merge --base legaia_fr.yaml \
    --pack legaia_fr.001.yaml --pack legaia_fr.002.yaml -o legaia_fr.yaml

# 4. Check coverage + encodability/budget. Add --input to dry-run the pack
#    against a real disc (the only way to validate a distributable pack).
legaia-patcher translate stats --pack legaia_fr.yaml [--input DISC.bin]

# 5. Publish: strip the source to make the distributable, committable pack.
legaia-patcher translate strip --pack legaia_fr.yaml -o site/lang/fr.yaml

# 6. Apply to a scratch copy (and/or emit a shareable PPF).
legaia-patcher translate import --input "Legend of Legaia (USA).bin" \
    --pack legaia_fr.yaml --output legaia_fr.bin --patch legaia_fr.ppf
```

Entries with an empty `translation:` are left byte-identical on the disc, so a
partially filled pack is always playable.

Running the same pack again on a patched image changes nothing. To add to a
translation, fill in more entries and import onto a fresh copy. What import does when a scene's lines have moved, or when a
scene's dialog no longer fits, is on
[`dialog-import.md`](dialog-import.md).

<a id="what-may--may-not-be-committed"></a>

### What may be committed

- Distributable packs may be committed. They contain new text and a table of
  disc positions, and the `site/lang/*.yaml` packs are tracked.
- Working packs may not, because they contain the game's script. `/translations/`
  and `legaia_*.yaml` are gitignored; keep every pack with `source:` text there.
- No bytes from the disc, the executable or the assets may be committed.

### On the site

The in-browser ROM patcher ([`site/js/rom-patcher-app.js`](../../../site/js/rom-patcher-app.js))
offers the shipped packs directly (a language dropdown, default **None**), plus
an *import my own pack* path and an *export a starter pack from my disc*
button. The page's controls map onto the CLI:

| Page control | Does | CLI / WASM equivalent |
|---|---|---|
| Export a starter pack from my disc | a fresh working pack of your disc's text | `translate export`; WASM `export_lang_pack` |
| Export a working copy of this pack | with a pack chosen: its filled lines copied onto a fresh export, English beside each | `init --resume`; `export_lang_pack`'s `resume` argument |
| Make a shareable pack | shown for an imported pack; strips the English out | `translate strip`; `strip_lang_pack` |
| Check pack against my disc | disc-measured dry run with the coverage report | `stats --input`; `validate_lang_pack` |
| Give translated dialog more room | the whole-sector relayout | `import --allow-relayout`; `patch_rom`'s `lang_relayout`, `validate_lang_pack`'s `relayout` |
| Download skipped lines (.csv) | every skipped line of the last check or patch | the `issues` array of the report |
| Translation from another disc I own | lifts a second disc's text in the tab | `translate lift-official`; `lift_official_pack` |

The relayout checkbox runs in the dialog phase, before every randomizer pass,
and the check dry-runs it too, so the check predicts what the patch lands. The
download is then the larger `.bin`.

The skipped-lines CSV has three columns: `key`, `reason` and `message`. A
translator editing the YAML in their own tools can find each line by its key.
The `reason` column is the grouped reason the coverage report counts (see
[Lines that stay in English](../../guides/translating.md#why-did-my-line-stay-english)).

The page applies the language pack in two phases, before and after the randomizer
passes ([ordering](dialog-import.md#ordering-dialog-before-the-randomizer-names-after))
via `patch_rom`'s `lang_pack` argument, and validates a chosen pack against
the user's disc with `validate_lang_pack` before patching.

The *translation from another disc I own* path takes a second user-supplied
disc - an official PAL localization or a fan-patched disc of any Latin build
(see [`pal-localizations.md`](../pal-localizations.md#lifting-a-fan-translation)).
It runs `translate lift-official` in the tab via `lift_official_pack` -
neither disc is uploaded - then feeds the lifted pack through the same
`lang_pack` argument. Most of the official dialog
does not fit the USA disc's sector-aligned scenes. The coverage report
says how much was applied and why the rest was not. See
[`pal-localizations.md`](../pal-localizations.md#in-the-browser).

After a patch (and on validate) the page shows a coverage
report for each section: applied / skipped counts per section plus a skip-reason breakdown
(over budget, scene does not recompress, not on this disc, not encodable),
from the `lang` / `report` object `patch_rom` / `validate_lang_pack` return.
Nothing is uploaded; the packs are static assets fetched from `site/lang/`.

## Coverage

A pack covers:

- the SCUS name tables: items, item types, spells, Tactical Arts, accessory
  passives, party names;
- the `0x1F`-segment dialog corpus (scene bundles + raw event-script carriers):
  NPC dialog, cutscene dialog and narration, picker labels, chest flavor text;
- the overlay-resident UI strings (`ui_menu`) and the SCUS system strings
  outside the name tables (`system_text`), described on
  [`ui-strings.md`](ui-strings.md);
- the world-map place-name cells (`place_names`);
- the enemy names (`monster_names`).

A pack does not cover:

- textures with baked-in text (title screen, save/load UI, boot logos, the
  opening's `It was the Seru.` caption); these are enumerated with their
  footprint constraints on [`textures-and-fonts.md`](textures-and-fonts.md);
- the world-map label table trailing each kingdom MAN and each scene MAN's
  section-2 banner name ([`place-names.md`](../../formats/place-names.md)) -
  two of the three carriers a place name has; only the SCUS quick-travel
  cells are in the pack;
- raw lines the segment scanner declines. Outside a walked MAN the scanner is
  conservative: a raw line that fails its quality gate is simply
  not exported and stays English
  ([dialog segments](pack-format.md#which-segments-count-as-dialog)).
  Junk entries the scanner does export (dev-debug strings, menu-chrome labels
  such as `=Next=`) are harmless: leave them untranslated;
- a shop's vendor name (the plate over the shop window), which an op-`0x49`
  shop record carries NUL-terminated after its item ids rather than as a
  `0x1F` line ([`shop.md`](../../subsystems/shop.md#gold-shop-stock-source));
- blank spacer rows (`1F 20 00`), which draw nothing.

### Measuring coverage

Every line that a scene script reaches should be in the pack. To check that,
coverage is measured against the scripts and not against the exporter's own scanner. For each
scene MAN and each streaming dungeon scene's MAN chunk, every partition
record's script is decoded from its first opcode to its end, and every
instruction that carries a line - a bare line, an op-`0x49` sub-0 inline MES,
an op-`0x4C` `E1` balloon - names that line. `translate coverage` compares that
set with the keys the export writes and prints, per scene, what is missing
and why. It also counts three things that the scripts do not decide:

- text-shaped lines past the byte where a record's walk stops (what a decoder
  gap could hide);
- Japanese-framed lines left inside a Latin build's MAN (`other7`, `edbylon`
  and `edretoin` carry them; the Latin text engine cannot draw them);
- shop vendor names.

On the retail discs the only missing walked lines are the blank spacer rows,
no walk stops before its record's end, and the Japanese disc misses only a
handful of leads the walk reaches over operand bytes. The disc-gated test
`crates/patcher/tests/translation_export_coverage_real.rs` checks this on
each build it is given: `LEGAIA_DISC_BIN` (USA), `LEGAIA_DISC_BIN_JP` (the
Japanese `SCPS_100.59` disc) and `LEGAIA_DISC_BIN_PAL` (any PAL `SCES_*`
disc). It also checks that every Japanese source re-encodes to its disc bytes
and that importing a pack whose translations equal their sources leaves each
image byte-identical. Each gate skips and passes when its variable is unset.

`export` works on every retail build; a PAL or Japanese export carries that
disc's dialog only ([packs from other builds](pack-format.md#packs-from-other-builds)).

## CLI reference

Every subcommand lives under `legaia-patcher translate`. `--help` on any of
them prints the same flags with their full descriptions.

### `export`

Exports every cataloged user-facing string from a disc into a working pack
with empty `translation:` fields. The output carries the game's text: keep it
local, never commit it. Any retail build is accepted; a PAL or Japanese disc
exports its dialog only ([packs from other builds](pack-format.md#packs-from-other-builds)).

| Flag | Meaning |
|---|---|
| `--input <DISC>` | the retail disc image (`.bin`, or a `.cue` resolved to its `.bin`) |
| `-o, --output <PACK>` | where to write the pack (YAML) |

### `coverage`

Measures the export against the script walk
([measuring coverage](#measuring-coverage)): walked lines, exported lines and
each missing line's reason, per scene. Counts and offsets only, no text, so it
is safe to run and log. Any retail build.

| Flag | Meaning |
|---|---|
| `--input <DISC>` | the disc image |
| `--json` | print the full report as JSON |
| `--verbose` | list every scene, not only those with something to report |

### `init`

Produces an empty per-language skeleton from an exported pack: same keys,
sources and budgets, cleared translations, stamped header. Give it either
`--from` or `--input`.

| Flag | Meaning |
|---|---|
| `--lang <CODE>` | target language code (`fr`, `de`, `es`, `it`, `pt-BR`, ...); accented Latin draws with the [accent font](pack-format.md#accents), non-Latin scripts are [out of reach](textures-and-fonts.md#font-patch-scope) |
| `--from <PACK>` | an existing exported pack to derive from |
| `--input <DISC>` | ...or export straight from a disc image |
| `--contributor <NAME>` | contributor names for the header (repeatable) |
| `--resume <PACK>` | pre-fill from an existing working or distributable pack, matched by key (e.g. a shipped `site/lang/*.yaml`) |
| `--chunk <N>` | also split the skeleton into chunk files of at most N entries (`<output stem>.001.yaml`, ...); recombine with `merge` |
| `-o, --output <PACK>` | where to write the skeleton |

### `merge`

Merges the filled entries of several packs into the first one, matched by key
(chunks of a bulk fill, or a shipped pack plus your edits). Every input is
read before the output is written, so `-o` may name the base.

| Flag | Meaning |
|---|---|
| `--base <PACK>` | base pack; defines the entry set (keys, sources, budgets) |
| `--pack <PACK>` | a pack whose translations merge onto the base (repeatable, applied in order) |
| `-o, --output <PACK>` | where to write the merged pack |

### `stats`

Coverage and validation report: per-section translated / total counts, plus
encodability and budget checks on every filled entry. Without `--input` it is
an offline check against the pack's own budgets. With `--input` it is a full
dry run: every entry is planned exactly as `import` would, in memory, and
nothing is written. That is the only way to validate a distributable pack.
Both forms also list every character that will not draw as typed under the
pack's [accent mode](pack-format.md#accents), with its key and character
index; with `--input` the check knows which cells the disc's font draws.

| Flag | Meaning |
|---|---|
| `--pack <PACK>` | the language pack |
| `--input <DISC>` | dry-run the pack against this disc image |
| `--verbose` | print every skipped / over-budget entry instead of the per-reason summary |

### `space`

Room report: how much room every translatable string has, how much English
uses, and - with `--pack` - how much the pack uses and what `import` does with
each line (a dry run; nothing is written). Keys and numbers only, plus - with
`--pack` - every character of the pack's own text that will not draw as typed
(`characters` in the JSON). See
[space report](space-and-budgets.md#seeing-your-space).

| Flag | Meaning |
|---|---|
| `--input <DISC>` | the disc image |
| `--pack <PACK>` | dry-run this pack against the disc |
| `--section <NAME>` | report only this pack section (`items`, `scene_dialog`, ...) |
| `--allow-relayout` | dry-run with the whole-sector relayout, as `import --allow-relayout` |
| `--scene <PROT>` | re-fit one scene MAN with the pack's lines only, with its timing |
| `--json` | print the full report as JSON (schema `legaia-space-v1`) |
| `--verbose` | print every row instead of the tightest few per table |

### `strip`

Strips a filled pack down to the distributable shape: filled entries only,
keys + translations + the budget hint, every `source:` / `context:` removed.

| Flag | Meaning |
|---|---|
| `--pack <PACK>` | the filled working pack |
| `-o, --output <PACK>` | where to write the distributable pack |
| `--notes <TEXT>` | overwrite the pack's `notes:` header line |

### `import`

Applies a filled pack to a copy of a disc. Untranslated entries stay
byte-identical, and each touched sector's EDC/ECC is re-encoded. The tool
never writes to `--input`.

| Flag | Meaning |
|---|---|
| `--input <DISC>` | the retail disc image |
| `--pack <PACK>` | the filled language pack |
| `--output <BIN>` | write the patched image here (contains Sony bytes - local play only) |
| `--patch <PPF>` | write a portable PPF 3.0 patch here (safe to share) |
| `--allow-relayout` | let overflowing scene dialog grow its scene by whole sectors ([relayout](dialog-import.md#disc-relayout---allow-relayout)); grows the image, so it needs `--output` and refuses `--patch` |
| `--accents <MODE>` | override the pack's `accents:` header: `strict`, `fold` (write `Epee` for `Épée`) or `font` (also write the [accent font](pack-format.md#accents) so accents draw) |
| `--verbose` | print every skipped entry instead of the per-reason summary |

### `lift-official`

Lifts the text of another Latin-script disc into a USA-keyed working pack:
name tables id-for-id, dialog by the script instruction that prints each line. The source is an
official PAL localization or a fan-patched disc of any Latin build; JP discs
are refused. The output carries the game's text - keep it local. Full
reference: [`pal-localizations.md`](../pal-localizations.md#lifting-an-official-translation).

| Flag | Meaning |
|---|---|
| `--from <DISC>` | the disc to lift from (a PAL SCES build, or a fan-patched disc - USA included) |
| `--target <DISC>` | the USA disc whose coordinate space the pack is keyed to |
| `-o, --output <PACK>` | where to write the filled working pack |
| `--fold-accents` | ASCII-fold the accented glyphs the NTSC font lacks ([accent folding](../pal-localizations.md#accent-folding)); without it the pack keeps them and is stamped `accents: font` |
| `--language <CODE>` | language code to stamp; defaults to the source build's own, so a fan patch names it here |
| `--baseline <DISC>` | the retail disc a fan patch was built on; every line that disc also carries is blanked, leaving only the translator's own text |
| `--allow-custom-font` | write the pack even if the source disc draws its own font in the accent cells; without it such a disc is an error and nothing is written |

### `diff-disc`

Cross-region alignment report between the disc the importer patches and an
official localization: how well the dialog corpus aligns id- and
order-for-order, and how much of the official text fits the same-size budget.
Counts and byte values only, no game text, so it is safe to run and log.

| Flag | Meaning |
|---|---|
| `--input <DISC>` | the target disc the importer patches |
| `--other <DISC>` | the official-localization disc to align against |

### `fit-report`

Measures how much of an official localization fits the USA target under the
per-string versus per-MAN (generalized rewriter) budget, and how many scene
MANs remain sector-crossers. Counts only, safe to log.

| Flag | Meaning |
|---|---|
| `--from <DISC>` | the official-localization disc |
| `--target <DISC>` | the USA target disc |

## AI example packs

Machine-translated packs made with this tool are only starting points. The tool is
meant for translations made by people. Prefer community packs, treat an
AI-filled pack as a draft to correct, and credit editors in `contributors`.
