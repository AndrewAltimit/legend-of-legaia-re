# Randomizer / disc patcher

`legaia-patcher` makes a modified copy of the user's own retail disc image.
Given a `.bin` and a seed, it changes gameplay data such as monster drops, chest
contents, where doors lead and how hard enemies hit. It writes a small PPF patch
that contains no game data and can be shared. The patched disc runs on an
emulator or a console, and in the project's own engine.

The patcher also tests the format documentation, because the retail game only loads a re-packed
record if every byte of its format is right.

```bash
# Shuffle drops, chests and encounters; write run.ppf plus a playable image.
legaia-patcher randomize --input "Legend of Legaia (USA).bin" --seed myrun \
    --drops shuffle --chests shuffle --encounters shuffle \
    --patch run.ppf --output patched.bin

# The recipient checks the patch against their own disc.
legaia-patcher verify --input "Legend of Legaia (USA).bin" --patch run.ppf
```

There is also a [browser build](#in-the-browser), which does not upload the disc.

## Where to start

- To randomize a disc and play it, use the browser patcher on the site's
  `tooling/rom-patcher.html`. `tooling/rom-patcher-options.html` explains every option in everyday
  words.
- To run it from a terminal or a script, read [the CLI reference](randomizer/cli.md).
- To see how a feature changes the disc, read [randomizer internals](randomizer-internals.md).

## Shuffle, Randomize, None

Most options that move things around take one of three modes. `none` leaves the data alone.
`shuffle` deals the same values out again, so totals stay the same. `random` draws each one from
everything that is valid there, so a value can appear twice or not at all. The same chests under
each mode:

| Chest | `none` | `shuffle` | `random` |
|---|---|---|---|
| 1 | Healing Leaf | Phoenix | Life Ring |
| 2 | Healing Leaf | Magic Leaf | Magic Leaf |
| 3 | Magic Leaf | Healing Leaf | Life Ring |
| 4 | Phoenix | Power Ring | Healing Bloom |
| 5 | Power Ring | Healing Leaf | Fury Boost |
| 6 | A key | A key | A key |

Quest items never move.

## At a glance

| | |
|---|---|
| Binary | `legaia-patcher` ([`crates/patcher`](../../crates/patcher/README.md)) |
| Input | a raw Mode 2/2352 `.bin` (or the `.cue` that names it) of the USA disc, `SCUS-94254` |
| Output | a PPF 3.0 patch (default `<input>.ppf`), optionally a patched `.bin` + `.cue` and a TOML manifest |
| Reproducible | the same seed and options give a byte-identical patch |
| Game bytes shipped | none - the crate is code only, and a PPF holds only deltas against the user's own disc |
| Other discs | `randomize` and `verify` refuse a non-USA disc unless `--allow-region-mismatch` is passed |

Every edit takes the same path to the disc. Most values are inside a compressed
(Legaia LZS) stream inside a `PROT.DAT` entry, so an edit is
decompress, change, recompress, write back in place, then repair the CD sector's
error-correction bytes:

```mermaid
flowchart LR
    disc["user's disc .bin"] --> plan["seeded plan"]
    plan --> edit["edit decoded record"]
    edit --> lzs["LZS re-pack"]
    lzs --> prot["write PROT entry in place"]
    prot --> ecc["re-encode sector EDC/ECC"]
    ecc --> diff["diff against original"]
    diff --> ppf["PPF 3.0 patch"]
    ecc --> bin["patched .bin + .cue"]
```

Almost every edit is same-size in place, so no sector address, PROT table-of-contents row or ISO
9660 directory record changes. Scene-transition doors are the exception: they change size inside
an entry, and the [MAN relocation engine](../formats/man-relocation.md) handles them within the
entry's existing footprint. The few features that need more room than their slot has store data in
the unused `DMY.DAT` annex. The image's total size never changes.

This page is the feature and flag reference. Two companion pages hold the
implementation detail:

- [`randomizer-internals.md`](randomizer-internals.md) - the write path
  (LZS encoder, sector write-back, PROT addressing), the code-injection arenas,
  the design of every machine-code hook, and the test catalogue.
- [`randomizer-delilas.md`](randomizer-delilas.md) - the Delilas Challenge
  dome course, the custom items, and the Delilas party swap.

The same crate also carries the [translation packs](translation/index.md) and
the manual per-record edits of the
[modding guide](../guides/modding-and-translation.md).

## What it can change

- **Loot** - monster item drops, treasure-chest contents, per-monster steal
  items, and an optional low-chance bonus equipment drop.
- **Fights** - random-encounter formations, monster combat stats, a global enemy
  difficulty multiplier, an experience multiplier, the Seru catch rate, enemy
  attack count, special-attack power, the element-affinity matrix and spell MP
  costs.
- **Economy** - what town stores sell, the casino prize exchange, fishing prize
  prices and the Earth Egg coin threshold.
- **Navigation** - scene-transition doors, intra-town (house / interior) doors,
  `.MAP` intra-scene teleports, and the world-map location names.
- **The party** - Tactical-Arts button combos and damage, AP costs and gains,
  equipment stat bonuses and equip masks, each character's favored weapon class,
  and the new game's starting items and level.
- **Mechanics retail has no table for**, added as machine-code hooks: experience
  for running away, enemy HP bars, charming an enemy onto your side, shiny Seru,
  Seru trading, Super Arts on the move list, and two retail-defect fixes.
- **New content** - the [Delilas Challenge](randomizer/added-mechanics.md#delilas-challenge) dome course,
  three custom items, the [Delilas party swap](randomizer/added-mechanics.md#delilas-party-swap), ZetaPhoenix's
  [Super Arts Pack](randomizer/equipment-arts.md#super-arts-pack-by-zetaphoenix), and the unused enemies and
  items that are on the disc but do not appear in the game.
- **Art** - replace any TIM texture with a user-authored PNG
  ([texture replacement](randomizer/content-art.md#texture-replacement)) or a monster's model
  ([custom monster models](randomizer/content-art.md#custom-monster-models)).

## In the browser

The same patcher runs in the browser. `legaia_web_patcher::rom_patcher` (`patch_rom`) compiles the
crate to WebAssembly, and the site's `tooling/rom-patcher.html` page takes a disc image and offers
the randomizer passes, the tuning sliders, the code-hook features, the Delilas features, texture
replacement and translation packs. It downloads the patched `.bin` with a matching `.cue`, and *Download the
patch (.ppf) to share* gives the PPF. The disc is not uploaded. The page's change report avoids spoilers: for a
random starting bag it prints only the number of items, where the CLI lists them.

For the same seed and settings the page writes the same image as `legaia-patcher randomize` with
the matching flags, byte for byte, although the two run their stages in a different order. Every
MAN re-pack fills its whole footprint (`legaia_disc_patch::compress_within`), so no pass leaves
part of a longer stream from an earlier one.

These options are available only in the CLI and run at their defaults on the page:
`--equipment-drop-chance`, `--flee-exp-pct`, `--enemy-ally-pct`, `--shiny-pct`,
`--seru-trade-offers`, `--solo-strong-threshold`, `--start-with`, `--keep-static-items`,
`--no-model-transplant`, `--allow-relayout` and `--delilas-che-hammer`. A CLI run that turns
encounters on without `--no-solo-strong-encounters` matches the page with *Solo strong fights*
ticked.

## CLI: `legaia-patcher`

- [Randomizer: the `legaia-patcher` CLI](randomizer/cli.md) - the subcommands, what `randomize` does, its options and reading a disc without patching it.

## Loot and economy

- [Randomizer: loot and economy](randomizer/loot-economy.md) - keep-static items, drops, chests, shops, the casino, steals, fishing prizes and the Earth Egg threshold.

## Battles

- [Randomizer: encounters and monster stats](randomizer/encounters.md) - random encounters and monster combat stats.
- [Randomizer: battle tuning](randomizer/battle-tuning.md) - the difficulty scale, EXP and gold multipliers, catch rate, attack count, special-attack power, element affinity and spell costs.

## Equipment

- [Randomizer: equipment, Arts and AP](randomizer/equipment-arts.md#equipment) - equipment stats, equip masks, weapon specialty, the equipment editor, Arts combos and power, Super Arts and AP.

## Arts and AP

See [Randomizer: equipment, Arts and AP](randomizer/equipment-arts.md#arts-and-ap).

## Added mechanics

- [Randomizer: added mechanics and fixes](randomizer/added-mechanics.md) - the mechanics and softlock fixes the patcher adds.

## Navigation

- [Randomizer: navigation](randomizer/navigation.md) - scene doors, house doors, map doors and location names.

## The new game

- [Randomizer: the new game](randomizer/new-game.md) - starting items, starting-bag toggles and starting level.

## Content and art

- [Randomizer: content and art](randomizer/content-art.md) - unused content, texture replacement and custom monster models.

## How a patch is written

[`randomizer-internals.md`](randomizer-internals.md) describes the write path: the LZS encoder,
the Mode 2/2352 sector write-back with EDC/ECC re-encode, the `DiscPatcher` bridge through the
PROT table of contents, the space a scene MAN may re-pack into, the injected-code arenas and the
test catalogue.

The crate never embeds, commits or redistributes game bytes. A patched `.bin` contains Sony data
and is never committed. Share the seed and options or the PPF instead; a PPF is useless without
the original image.

## See also

- [`randomizer-internals.md`](randomizer-internals.md#see-also) - write path, code hooks, tests.
- [`randomizer-delilas.md`](randomizer-delilas.md#see-also) - Delilas Challenge, custom items, party swap.
- [`crates/patcher`](../../crates/patcher/README.md#see-also) - the crate.
- [Modding guide](../guides/modding-and-translation.md) - task-oriented walkthroughs.
- [Translation packs](translation/index.md) - the other patcher track.
- [LZS compression](../formats/lzs.md#see-also) - the encoder this builds on.
- [PSX disc geometry](../formats/disc.md#see-also) - the Mode 2/2352 sector layout.
- [PROT.DAT TOC](../formats/prot.md#see-also) - entry → LBA addressing.
- [Monster animation](../formats/monster-animation.md) and
  [encounter records](../formats/encounter.md) - the data the randomizer edits.
