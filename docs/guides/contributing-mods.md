# Contributing a mod

You made something - a pack, a randomizer preset, a translation, a retexture -
and want others to play it. This page is what to share for each kind of mod,
the one thing a shared mod must never contain, and how a pack names the game
content it uses without carrying any of it. Players install what you share
with [installing-mods.md](installing-mods.md).

The site page `guides/contributing-mods.html` mirrors this guide.

## The one rule: no game data

Nothing you share may contain bytes from the disc. The game belongs to Sony;
every player supplies their own copy, and a mod is only ever the *difference*
from it or *new* content beside it. Concretely, never share:

- a disc image, patched or not (`.bin`, `.cue`, `.iso`, `.chd`, ...);
- files extracted from the disc (`extracted/`, `PROT.DAT`, `SCUS_942.54`,
  `.tim`, `.tmd`, `.vab`, `.seq`, `.str`, `.xa`, ...);
- a texture, model, sound or movie exported from the disc, as a PNG, glTF,
  WAV or anything else - even resized, recoloured or re-encoded;
- the game's text pasted into your own files (dialogue, item descriptions)
  beyond what a translation pack keys on by position.

What you share instead names disc content by **coordinate** - where it sits on
the disc - and the player's own disc supplies the bytes. Every format below is
built that way, and the tools refuse the obvious mistakes, but the checks are a
guard against accidents, not a proof: what is in your files is your
responsibility.

## What to share for each kind

| Kind | Share | Made with |
|---|---|---|
| Expansion pack | The `.lxpack` bundle | The expansion workbench, the modding SDK (`legaia-mod`), or `asset expansion bundle` |
| Randomizer run | The seed and options, or the `.ppf` | The ROM patcher page, or `legaia-patcher randomize --patch` |
| Translation | The stripped language pack (`.yaml`), or the `.ppf` | The ROM patcher page, or `legaia-patcher translate strip` / `import --patch` |
| Retexture | The texture pack (`.pack.json`), or the `.ppf` | The ROM patcher's *Texture replacement* section, or `legaia-patcher tim-replace --patch` |

A `.ppf` disc patch holds only the bytes that changed, so it is safe to share
and plays in the port (launcher and play page) and in emulators. The ROM
patcher page offers it after a run (*Download the patch (.ppf) to share*);
every `legaia-patcher` subcommand that edits the disc takes `--patch <file>`.
Prefer the source form (seed, `.yaml`, `.pack.json`) where you can: it can be
reviewed, re-applied after an update, and combined with other options in one
run.

## Expansion packs

A pack is a folder of TOML files plus your own assets, bundled into one
`.lxpack` to share.

1. **Make it** in the expansion workbench
   ([making-expansion-packs.md](making-expansion-packs.md)), or from text files
   with the modding SDK ([modding-sdk.md](modding-sdk.md): `legaia-mod`
   compiles a source folder, event scripts included, to an `.lxpack` and opens
   one back into source). The authoring format is
   [expansion-pack.md](../formats/expansion-pack.md).
2. **Fill in the manifest** (`pack.toml`): a lowercase `id` that stays the
   same forever (saves key on it), a `version` you raise on every release, your
   `authors`, a `description` and a `license`. A pack that builds on another
   names it in `requires` (`"other_pack@^1"`); one that cannot run beside
   another names it in `conflicts`. Players can turn several packs on at
   once: a pack that builds on yours must `requires` it to replace any of
   your content, or the set is refused as a clash (see
   [using several mods at once](installing-mods.md#using-several-mods-at-once)).
   Prefix your content ids with something of your own (`harbor_...`) so they
   do not collide with another pack's.
3. **Check it.** `asset expansion validate <dir>` runs the validator the engine
   runs; the workbench re-runs it after every edit with your disc resolving each
   coordinate. A pack with an error does not load.
4. **Bundle it.** `asset expansion bundle <dir> --out <id>.lxpack`, or the
   workbench's *Save .lxpack*. Bundling refuses a pack that fails validation.
5. **Test it** in the port: drop the `.lxpack` on the launcher or the play
   page, or run `legaia-engine play-window --disc <your disc.bin> --expansion <dir> --map <id>`
   to walk straight onto a map (`--expansion-watch` reloads it on every save).
6. **Share it.** Post the `.lxpack` wherever you like. For a one-click link,
   host the file somewhere that lets other pages read it (a static site, or a
   raw-file URL on a code host) and share
   `https://andrewaltimit.github.io/legend-of-legaia-re/play.html?pack=<url>`:
   the play page offers the pack when the link opens. File hosts that refuse
   cross-site reads still work as a plain download.

### How a pack names disc content

A pack refers to anything on the disc with a small table tagged by `kind`:

```toml
boss_model = { kind = "monster", id = 77 }         # monster record 77
arena      = { kind = "scene", name = "town01" }   # a scene by its CDNAME name
mesh       = { kind = "tmd", prot = 874, index = 3 } # TMD object 3 in PROT entry 874
music      = { kind = "bgm", id = 12 }             # a sound-test track
```

The engine resolves each coordinate against the player's disc when the pack
loads, and the workbench resolves them against yours while you edit, so a typo
shows up as an error rather than a missing model in game. PROT numbers are
*extraction* indices (the `NNNN` in `extracted/PROT/NNNN_*.BIN`). The kinds
and their ranges are listed in
[disc references](../formats/expansion-pack.md#disc-references).

### What may go in a pack's assets

Only your own work, in open formats: `png`, `gltf` / `glb`, `ogg`, `wav`, and
text. Each file must really be what its extension says, may not start like a
disc format, and stays under the size budgets. A file named like a disc file
or a retail format is refused anywhere in the pack, and so is anything
executable: a pack is data only, and nothing in it ever runs. The full list is
[the no-disc-bytes rule](../formats/expansion-pack.md#the-no-disc-bytes-rule)
and [sharing and trust](../formats/expansion-pack.md#sharing-and-trust).

### Releasing a new version

Keep the `id`, raise the `version`, and say what changed. The workbench's
*Share* compares against your previous `.lxpack` for a changelog and a version
bump. A player who installs the new bundle replaces the old one, and a save
made with the old version keeps whatever still exists in the new one
([save compatibility](../formats/expansion-pack.md#save-compatibility)).

## Disc patches

- **Randomizer runs.** The seed plus the option list reproduces the patch
  byte for byte, for anyone with the same disc. Share that, or the `.ppf`. See
  [randomizer.md](../tooling/randomizer.md).
- **Translations.** Share the language pack after `translate strip` (the ROM
  patcher's *Make a shareable pack* button): it keeps only your lines, keyed by disc
  position, and none of the English. See [translating.md](translating.md).
- **Retextures.** Share the texture pack the ROM patcher exports: your images
  plus a fingerprint of each texture they replace, never the original pixels.
  Do not share the PNGs you exported from the disc to paint over.
- **Hand edits** (`monster-block`, `tim-replace`, ...) are shared as the
  `.ppf` their `--patch` option writes.

Every patch targets the USA disc (`SCUS-94254`), and the tools refuse other
builds by default. Say so wherever you post a patch.

## Contributing to the project itself

A mod you would like to see shipped with the project - a pack beside the
sample pack, a translation among the shipped languages, a randomizer option -
is welcome as a pull request. The same rule applies there with no exceptions:
no Sony bytes in the repository, and disc-dependent tests skip without a disc.
The repository's README covers building and the checks a change must pass.

## Related

- [installing-mods.md](installing-mods.md) - how players add what you share.
- [making-expansion-packs.md](making-expansion-packs.md) - a first pack, step by step.
- [modding-sdk.md](modding-sdk.md) - a pack from text files, with `legaia-mod`.
- [expansion-pack.md](../formats/expansion-pack.md) - the pack format.
- [modding-and-translation.md](modding-and-translation.md) - the patcher's tools.
- [translation/](../tooling/translation/index.md) - what a language pack may contain.
