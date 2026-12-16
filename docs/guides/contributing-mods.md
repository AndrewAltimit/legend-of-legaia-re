# Contributing a mod

What to share for each kind of mod, what a shared mod must not contain, and
how to release an expansion pack. Players install your mod with [Installing
and using mods](installing-mods.md).

<a id="the-one-rule-no-game-data"></a>

## No game data

The game belongs to Sony, and every player supplies their own copy. A mod that
you share must not contain anything copied from the disc. Do not share:

- a disc image, patched or not (`.bin`, `.cue`, `.iso`, `.chd` and so on);
- files extracted from the disc (`extracted/`, `PROT.DAT`, `SCUS_942.54`,
  `.tim`, `.tmd`, `.vab`, `.seq`, `.str`, `.xa` and so on);
- a texture, model, sound or movie exported from the disc in any format,
  including PNG, glTF and WAV, even if you resized, recoloured or re-encoded
  it;
- the game's text pasted into your own files.

Instead, mod formats refer to disc content by its position on the disc, and
the player's own disc supplies the data. The tools check for common mistakes,
but they cannot catch every case, so you are responsible for what your files
contain.

<a id="what-to-share-for-each-kind"></a>

## What to share

| Kind | Share | Made with |
|---|---|---|
| Expansion pack | The `.lxpack` bundle | The expansion workbench, the modding SDK (`legaia-mod`), or `asset expansion bundle` |
| Randomizer run | The seed and options, or the `.ppf` | The ROM patcher, or `legaia-patcher randomize --patch` |
| Translation | The stripped language pack (`.yaml`), or the `.ppf` | The ROM patcher, or `legaia-patcher translate strip` / `import --patch` |
| Retexture | The texture pack (`.pack.json`), or the `.ppf` | The ROM patcher's *Texture replacement* section, or `legaia-patcher tim-replace --patch` |

A `.ppf` disc patch contains only the bytes that changed, so you can share it.
It plays in the port and in emulators. After a run, the ROM patcher offers it
as *Download the patch (.ppf) to share*. On the command line, every
`legaia-patcher` subcommand that edits the disc takes `--patch <file>`.

Where you can, share the source instead: the seed, the `.yaml` or the
`.pack.json`. Others can review it, apply it again after an update, and
combine it with other options in one run.

## Expansion packs

A pack is a folder of TOML files and your own assets, bundled into one
`.lxpack` file.

1. Make the pack in the [expansion
   workbench](../tooling/expansion-workbench.md)
   ([guide](making-expansion-packs.md)), or from text files with `legaia-mod`,
   the [modding SDK](modding-sdk.md). `legaia-mod` builds an `.lxpack` from a
   source folder and can open one back into source. The [pack
   format](../formats/expansion-pack.md) is documented separately.
2. Fill in `pack.toml`, as described [below](#the-manifest).
3. Check the pack with `asset expansion validate <dir>`. This is the check
   that the engine runs, and a pack with an error does not load. The workbench
   repeats it after every edit, using your disc.
4. Bundle it with `asset expansion bundle <dir> --out <id>.lxpack`, or with
   *Save .lxpack* in the workbench. A pack that fails the check cannot be
   bundled.
5. Test it by dropping the `.lxpack` on the launcher or the play page. From a
   terminal, `legaia-engine play-window --disc <your disc.bin> --expansion
   <dir> --map <id> --expansion-watch` starts on one of your maps and reloads
   when you save a file.
6. Share the `.lxpack`. For a link that installs it, host the file where other
   pages may read it, such as a static site or a raw-file URL on a code host,
   and share
   `https://andrewaltimit.github.io/legend-of-legaia-re/play.html?pack=<url>`.
   If the host does not allow that, players can still download the file.

### The manifest

`pack.toml` needs:

- a lowercase `id`, which you must not change later, because saves refer to
  it;
- a `version`, which you raise with every release;
- your `authors`, a `description` and a `license`.

If your pack builds on another, list it in `requires` (`"other_pack@^1"`). If
it cannot run beside another, list that one in `conflicts`. Players can turn
several packs on at once. A pack can replace content in yours only if it
`requires` yours; otherwise the two are refused as a clash ([using several
mods at once](installing-mods.md#using-several-mods-at-once)). To avoid
accidental clashes, start your content ids with a prefix of your own, such as
`harbor_...`.

<a id="how-a-pack-names-disc-content"></a>

### Referring to disc content

A pack refers to anything on the disc with a small table that has a `kind`:

```
boss_model = { kind = "monster", id = 77 }            # monster record 77
arena      = { kind = "scene", name = "town01" }      # a scene by its CDNAME name
mesh       = { kind = "tmd", prot = 874, index = 3 }  # TMD object 3 in PROT entry 874
music      = { kind = "bgm", id = 12 }                # a sound-test track
```

The engine looks these up on the player's disc when the pack loads, and the
workbench looks them up on yours while you edit, so a mistake appears as an
error. PROT numbers are *extraction* indices (the `NNNN` in
`extracted/PROT/NNNN_*.BIN`). [Disc
references](../formats/expansion-pack.md#disc-references) lists every kind and
its range.

<a id="what-may-go-in-a-packs-assets"></a>

### Asset files

Include only your own work, as `png`, `gltf` / `glb`, `ogg`, `wav` or text.
The check refuses a file whose content does not match its extension or looks
like a disc format, a file named like a disc file or a retail format, a file
over the size limit, and anything executable. Nothing in a pack is ever run as
a program. See [the no-disc-bytes
rule](../formats/expansion-pack.md#the-no-disc-bytes-rule) and [sharing and
trust](../formats/expansion-pack.md#sharing-and-trust).

### Releasing a new version

Keep the `id`, raise the `version` and say what changed. *Share* in the
workbench compares the pack with your previous `.lxpack` and gives you a
changelog and a suggested version. The new bundle replaces the old one for
players who install it. Saves made with the old version keep whatever still
exists in the new one ([save
compatibility](../formats/expansion-pack.md#save-compatibility)).

## Disc patches

- Randomizer runs: the seed and the option list give anyone with the same disc
  the same patch, byte for byte. Share those or the `.ppf` ([randomizer
  reference](../tooling/randomizer.md)).
- Translations: share the language pack after `translate strip`, or after
  *Make a shareable pack* in the ROM patcher. It then contains only your
  lines, identified by their position on the disc, and none of the English
  text ([translating the game](translating.md)).
- Retextures: share the texture pack that the ROM patcher exports. It contains
  your images and a fingerprint of each texture they replace. Do not share the
  original textures you exported to paint over.
- Edits made by hand with `monster-block`, `tim-replace` and similar commands:
  share the `.ppf` that `--patch` writes.

Patches are made for the USA disc (`SCUS-94254`), and the tools refuse other
releases by default. Mention this where you post a patch.

<a id="contributing-to-the-project-itself"></a>

## Contributing to the project

If you would like your mod included with the project, such as a pack, a
translation or a randomizer option, open a pull request. The repository must
not contain any data from the game, and tests that need a disc must skip when
there is none. The repository's README covers building and the checks to run.

## Related

- [installing-mods.md](installing-mods.md) - how players add what you share.
- [making-expansion-packs.md](making-expansion-packs.md) - a first pack, step by step.
- [modding-sdk.md](modding-sdk.md) - a pack from text files, with `legaia-mod`.
- [expansion-pack.md](../formats/expansion-pack.md) - the pack format.
- [modding-and-translation.md](modding-and-translation.md) - the patcher's tools.
- [translation/](../tooling/translation/index.md) - what a language pack may contain.
