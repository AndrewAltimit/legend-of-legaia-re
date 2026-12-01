# legaia-mod-sdk

The modding SDK: a mod is a directory of text files a person or a coding
agent edits, and `legaia-mod` builds it into the
[expansion-pack](../../docs/formats/expansion-pack.md) format the engine
loads. The guide is
[`docs/guides/modding-sdk.md`](../../docs/guides/modding-sdk.md); the
tool reference is [`docs/tooling/mod-sdk.md`](../../docs/tooling/mod-sdk.md).

A project is a pack's own source tree (`pack.toml`, the section TOML files,
`maps/`, `assets/`) plus two kinds of source-only file the bundle never
carries: event scripts (`events/*.event`), the readable form of
`cutscenes.toml`, and `mod.toml`, the SDK settings (output directory, the
disc patch a character mod needs). No Sony bytes: a pack names disc content
by coordinate, and the SDK writes nothing it reads from a disc.

## What lives here

| Module | Covers |
|---|---|
| `project` | A project read off disk (or out of a bundle) and sorted into pack files, event scripts and `mod.toml`. |
| `event` | The event script: lexer, the verb table, the compiler to `cutscenes.toml` steps (and generated `dialog.toml` lines, and the `on` hooks), and the decompiler back. |
| `build` | Compile, apply hooks, validate, and place every validator issue on the file and line that wrote it. |
| `locate` | A validator field path to its line and column in a TOML file. |
| `diag` | The `file:line:column: severity: message [field]` diagnostic. |
| `config` | `mod.toml`: build settings and `[disc_patch]` (the patcher's play-as-Delilas swap). |
| `schema` | JSON Schema for every source file, from the format's own types. |
| `reference` | The event-verb and source-file tables the docs carry. |
| `templates` | The `new` templates: the example mods under `packs/examples/`, compiled in. |
| `unpack` | A built pack back into a project, cutscenes as script. |
| `run` | (`cli` feature) The disc resolver and the headless engine run. |

## Why a binary of its own

`legaia-mod` spans crates no existing binary holds together: the format
and validator (`legaia-expansion-format`), the workbench's disc resolver
(`legaia-web-expansion`), the native engine session for `run`
(`legaia-engine-session`), and the patcher CLI it drives for
`patch-disc`. The disc-free half of pack tooling stays `asset expansion`
in [`legaia-asset`](../asset/README.md); the SDK is the authoring loop on
top of it.
