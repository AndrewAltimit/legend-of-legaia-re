# The modding SDK

`legaia-mod` is a command-line tool that builds an expansion pack from a folder
of text files: the [expansion-pack](../formats/expansion-pack.md) TOML files and
event scripts, which are a readable form of cutscenes. You can write a mod in
any editor, keep it in git, or have a coding agent work on it. The result is the
same `.lxpack` that the [expansion workbench](../tooling/expansion-workbench.md)
exports. The tool can also turn an `.lxpack` back into source files.

The crate is [`crates/mod-sdk`](../../crates/mod-sdk/README.md).

<a id="from-nothing-to-a-working-pack"></a>

## Getting started

The release archive has `legaia-mod` in `command-line-tools/`, beside
`legaia-engine`. To build it from source, run
`cargo build --release -p legaia-mod-sdk`, which writes
`target/release/legaia-mod`. These commands create a project, check it, build
it, test it and play it:

```bash
legaia-mod new my-harbor --template event      # a project, schemas and AGENTS.md
legaia-mod validate my-harbor                  # every problem as file:line
legaia-mod build my-harbor                     # my-harbor/build/<id>-<version>.lxpack
legaia-mod run my-harbor --disc game.bin       # played headless against your disc
legaia-engine play-window --disc game.bin --expansion my-harbor/build/my_harbor-0.1.0.lxpack
```

`legaia-mod new --list` shows the templates. Each is one of the repository's
example mods:

| Template | Example | What it shows |
|---|---|---|
| `event` | [`packs/examples/harbor-quest`](../../packs/examples/harbor-quest/README.md) | A map, an NPC, a quest offered in a scripted talk, an ambush, a reward, a warp |
| `party` | [`packs/examples/delilas-road`](../../packs/examples/delilas-road/README.md) | Playing as the Delilas siblings (`party.toml`), with a quest of its own |
| `tuning` | [`packs/examples/hard-mode`](../../packs/examples/hard-mode/README.md) | A harder game in one `progression.toml` |
| `minimal` | - | A manifest and nothing else |

Each example has a cover image, `assets/cover.png`, named by `cover` in its
`pack.toml`. A new project starts with its template's cover; replace it with
your own. The examples' covers are original art drawn by
`scripts/packs/example-covers.py`. The test `crates/mod-sdk/tests/examples.rs`
checks that every example builds with no warnings, and, with `LEGAIA_DISC_BIN`
set, that each one resolves against the disc and runs in the engine.

<a id="a-project"></a>

## Project files

```text
pack.toml            the manifest (required)
battle.toml ...      the section files of the pack format
maps/<id>.toml       one file per map
assets/...           your own PNG, glTF, Ogg, WAV, text
events/*.event       event scripts: compiled into cutscenes.toml (source only)
mod.toml             SDK settings (source only)
AGENTS.md            the rules for coding agents (source only)
schema/, build/      generated: JSON Schemas, built bundles
```

The files in the pack layout go into the bundle unchanged. The files marked
source only are never included, so a shared `.lxpack` holds only the data that
the [format](../formats/expansion-pack.md) defines, and no scripts. The [sharing
checks](../formats/expansion-pack.md#sharing-and-trust) are the same as for any
pack.

The optional `mod.toml` has two settings:

| Key | Meaning |
|---|---|
| `[build] out` | The folder `build` writes the bundle to (default `build`) |
| `[disc_patch]` | A disc patch the mod needs beside its pack ([character mods](#character-mods)) |

## Commands

| Command | Does |
|---|---|
| `new <dir> [--template T] [--id ID] [--name N]`, `new --list` | Writes a project from a template (`minimal` when none is named), with its schemas and `AGENTS.md`; `--list` shows the templates |
| `validate [dir \| .lxpack] [--disc BIN] [--with PACK]... [--strict] [--json]` | Compiles and checks; exits non-zero on an error. `--with` also checks the pack beside other packs ([sets](#checking-a-set-of-packs)) |
| `build [dir] [-o FILE] [--emit-dir DIR] [--disc BIN] [--strict] [--json]` | `validate`, then writes the `.lxpack` |
| `unpack <.lxpack \| dir> -o DIR [--keep-toml]` | A pack back into a project, cutscenes as event script |
| `schema [-o DIR]` | A JSON Schema per source file, into `schema/` under the current directory by default |
| `reference events \| files` | The event verbs, or every source file's top-level keys |
| `run [dir] [--disc BIN] [--frames N] [--branches N] [--json]` | Loads the pack into the engine headless and plays it, down every menu branch; `--disc` defaults to `LEGAIA_DISC_BIN` |
| `patch-disc [dir] --disc BIN --out-dir DIR [--print]` | Applies `[disc_patch]` to a copy of the disc |

### Diagnostics

Every problem prints as `file:line:column: severity: message [field]`, a form
most editors can parse. `--json` prints the same list as JSON. The line is where
the problem was written: a script step, the `on` line that attaches a cutscene,
or the TOML key that the field path refers to (`quests.toml:8:1` for
`quests[1].objectives[0].formation`). An error stops `build`. A warning does
not, unless you pass `--strict`.

Without `--disc`, the tool only checks that each disc number is in range
(monster `1..=186`, PROT entry `0..=1232`). With `--disc`, it looks each one up
on the disc with the same code the workbench uses: the scene must exist, the
placement must be there and the monster record must hold data.

### Checking a set of packs

`legaia-mod validate my-mod --with sample.lxpack --with other-pack/` checks the
project together with other packs, the way the launcher and the play page load a
set. It checks the load order, missing `requires` entries, active `conflicts`,
ids used by two packs, and two packs that change the same game data under
different ids: one scene's encounters, an art on the same arrows, or entrances
on the same tiles ([clashes by
target](../formats/expansion-pack.md#clashes-by-target)).

A clash that would stop the set from loading is an error on the project's own
file. A clash where one pack overrides the other is a warning. For example:

```
battle.toml: error: my_mod (battle.toml [[encounters]]) and sample ... both change the encounters of scene "chitei2"
```

### Schemas

`legaia-mod schema` writes one JSON Schema per source file. The schemas are
generated from the parser's own types, so a schema accepts what the engine
loads, and each key's description comes from the format's documentation. Every
TOML file in a template starts with a [taplo](https://taplo.tamasfe.dev/) schema
line (`#:schema schema/battle.schema.json`), which gives completion and checking
in editors with a TOML language server.

<a id="running-headless"></a>

### Running without a window

`run` starts the engine on your disc without a window or sound, at a New Game
standing in Rim Elm. It activates the built pack, enters every map at every
spawn, and plays every cutscene to its end on its own map, pressing Cross
through the dialogue. The run fails if a map does not load, if the engine
refuses something, or if a cutscene does not finish within `--frames` frames
(default 3600, one minute).

A cutscene with menus (`ask`) plays once per branch. The first play takes every
first option; each further play starts from a fresh New Game and takes one other
option. `harbor_master_talk [2]` is the play that took the second option at the
first menu. Menus past the eighth in one play take their first option, and
`--branches N` (default 32) limits the plays per cutscene.

Each check reports what the cutscene ended on and the options it took, for
example `(options 2), stays on map harbor` or `then in a battle`. The last line
gives the branch coverage: how many cutscenes branch, how many branches were
played over how many menus and options, and how many the limit left out.

### Unpacking

`unpack` copies the pack's files unchanged and writes each cutscene as event
script in `events/cutscenes.event`. A cutscene whose script would not compile
back to the same steps stays in `cutscenes.toml`. Every cutscene in the sample
pack converts. Comments in the original `cutscenes.toml` are not carried over,
but the `.lxpack` still has them.

## Event scripts

An event script is the readable form of
[`cutscenes.toml`](../formats/expansion-pack-cutscenes.md). It has one step per
line and compiles to the same steps.

```text
cutscene harbor_master_talk {
    map harbor
    on talk harbor_master

    face harbor_master toward=player
    if quest harbor_bell goto thanks
    say "Raiders came off the water\nlast night." speaker="Harbour master"
    ask "Will you drive them off?" "Leave it to us." -> accept "Not now." -> refuse
    label accept
    set_flag harbor_accepted
    start_quest harbor_bell
    end
    label refuse
    say "Then keep clear of the east end."
    end
    label thanks
    say "The docks are quiet again."
}
```

Each line is a verb, its values in order, then `key=value` pairs. A value is
TOML (`12`, `true`, `"text"`, `[7, 9]`, `{ kind = "map", map = "deck" }`) or a
bare word, which is read as a string. `#` starts a comment.

### Blocks and properties

| Line | Meaning |
|---|---|
| `cutscene <id> {` ... `}` | One cutscene |
| `track <name> {` ... `}` | A named track inside it, run by `start_track` |
| `title "..."` | The journal title |
| `map <id>` | The pack map it plays on: its actors and tiles are that map's |
| `skippable false` | Start never skips it (default `true` once seen) |
| `lock_player false` | The player walks while it runs |
| `letterbox true` | Cinematic bars |

<a id="hooks-what-plays-it"></a>

### Hooks

A hook is an `on` line that sets what starts the cutscene. Without `map=<id>`,
`arrive` and `zone` use the cutscene's own `map`. `requires` takes the
[prerequisite form](../formats/expansion-pack-quests.md): quests, flags, story
flags, bosses and level.

| Line | Compiles to |
|---|---|
| `on talk <npc>` | The NPC's `cutscene` |
| `on arrive [repeat] [requires={...}]` | The map's `enter_cutscenes` entry |
| `on zone [c0, r0, c1, r1] [once] [press] [id=...] [requires={...}]` | A trigger zone on the map playing it |
| `on quest_start <quest>` | The quest's `start_cutscene` |
| `on quest_complete <quest>` | The quest's `complete_cutscene` |

### Steps

This table is generated from the SDK's list of verbs.
`legaia-mod reference events` prints it.

<!-- events:begin -->
| Verb | In order | As `key=value` | What it does |
|---|---|---|---|
| `wait` | `frames` | - | Wait `frames` display frames (60 a second). |
| `say` | `line` | `on_choice` | Show a dialog.toml line, or inline text in quotes, and wait for it to close. |
| `move` | `actor` | `to` `path` `speed` `run` `clip` `wait` | Walk an actor to a tile or along tiles. |
| `face` | `actor` | `facing` `toward` | Turn an actor to a compass sector 0..8 or toward another actor. |
| `clip` | `actor` `clip` | `frames` | Play an animation clip on an actor. |
| `teleport` | `actor` `tile` | `facing` | Put an actor on a tile at once. |
| `show` | `npc` | `tile` | Bring a hidden pack NPC on. |
| `hide` | `npc` | - | Take a pack NPC off the map. |
| `camera` | - | `focus` `yaw` `pitch` `zoom` `frames` `wait` | Move the camera; `tile=[c, r]` or `actor=id` sets the focus. |
| `camera_reset` | `frames` | `wait` | Ease the camera back to the follow camera. |
| `shake` | `amplitude` `frames` | - | Shake the camera. |
| `fade` | `to` `frames` | `wait` | Fade the screen to black, white or clear. |
| `flash` | `color` `frames` | - | A flash of colour that dies out. |
| `banner` | `line` | - | A title across the lower screen (a line id or inline text). |
| `tint` | `color` `frames` | `mode` | Hold a colour over the frame; [0, 0, 0] clears it. |
| `set_flag` | `flag` | - | Raise a pack flag. |
| `clear_flag` | `flag` | - | Clear a pack flag. |
| `counter` | `counter` `add` | - | Add to a pack counter. |
| `label` | `name` | - | A place to jump to. |
| `goto` | `label` | - | Jump to a label. |
| `branch` | - | `requires` `counter` `at_least` `goto` `otherwise` | Jump when a gate holds; `if ... goto` is the readable form. |
| `start_track` | `track` | - | Start a named track beside this one. |
| `join` | `track` | - | Wait for a named track to finish. |
| `lock` | - | - | Lock the player. |
| `unlock` | - | - | Unlock the player while the cutscene goes on. |
| `battle` | `formation` | - | End the cutscene and fight a battle.toml formation. |
| `boss` | `boss` | - | End the cutscene and fight a battle.toml boss. |
| `warp` | - | `to` `then` | End the cutscene and leave: `warp map <id> [spawn]` or `warp scene <name> [x z]`; `then=` plays a cutscene on arrival. |
| `give_item` | `item` `count` | - | Give an item: a retail id or a pack item key. |
| `take_item` | `item` `count` | - | Take an item: a retail id or a pack item key. |
| `gold` | `amount` | - | Give (or, negative, take) gold. |
| `give_card` | `card` | - | Give a cards.toml card. |
| `start_quest` | `quest` | - | Start a quests.toml quest. |
| `sfx` | `id` | - | Play a sound effect by its table id. |
| `bgm` | `bgm` | - | Switch the music to a sound-test track (`bgm 12`). |
| `sound` | `sound` | - | Play a retail cue or a pack sound. |
| `music` | `music` | `fade` | Cross-fade to a retail cue, a pack track or silence. |
| `music_release` | - | - | Hand the music back to the map. |
| `end` | - | - | End the cutscene here. |
<!-- events:end -->

<a id="readable-forms"></a>

### Short forms

These forms stand for longer steps. The compiler expands them:

| Write | Compiles to |
|---|---|
| `say "text"` / `banner "text"` | A generated `dialog.toml` line (`<cutscene>_<n>`, or `id=`), with `speaker=`; `\n` breaks a row |
| `ask "Q?" "A" -> label "B" -> label` | A line with a two- to four-option menu and a `say` jumping per option; `-> continue` goes on |
| `if <cond> [and <cond>] goto L [else M]` | A `branch` |
| `warp map <id> [spawn] [then=<cutscene>]` | `warp` to a pack map, the next cutscene played on arrival |
| `warp scene <name> [x z] [facing=N] [then=...]` | `warp` to a retail scene at a field-grid tile |
| `camera tile=[c, r]` / `camera actor=id` | `camera` with that `focus` |
| `nowait`, `run` | `wait = false`, `run = true` |
| `bgm 12` | `bgm = { kind = "bgm", id = 12 }` |

A condition is `flag X`, `not flag X`, `quest Q` (completed), `story_flag N`,
`not story_flag N`, `boss B`, `not boss B`, `level >= N` or
`counter C >= N`.

<a id="what-events-can-and-cannot-do"></a>

### Capabilities and limits

Event scripts can:

- show dialogue and menus
- branch on pack flags, counters, completed quests, beaten bosses, the game's
  story flags and party level
- give and take items (the game's or the pack's), gold and cards, and start
  quests
- walk and turn actors, and move the camera
- fade, flash, tint and shake the screen, and play sounds and music
- start a fight or a boss, and leave for another map or one of the game's scenes

They have these limits:

- They cannot write one of the game's story flags or run field-VM bytecode (the
  game's own script language). A pack's cutscenes run on the engine's own
  sequencer, so a pack cannot change the state of the game's scripts
  ([why](../formats/expansion-pack-cutscenes.md#why-a-step-list-not-field-vm-bytecode)).
- They cannot move the other party members. The field draws only the leader, in
  the original and in the port. `move` works on pack NPCs and on a scene's own
  characters (`retail:<slot>`).
- A cutscene plays in one scene, so `warp` is always its last step. `then=` on
  the warp names the cutscene that continues after the player arrives.
- There is no general scripting language. Each step is one of the verbs above,
  and a loop must wait at least a frame.

## Character mods

A pack's [`party.toml`](../formats/expansion-pack.md#partytoml) gives the heroes
other characters' models. The engine applies it when it starts with the pack. It
runs the patcher's play-as-Delilas change on the boot files in memory, from the
player's own disc, and does not write to the disc image.

```toml
moves = "hybrid"            # or "delilas": the whole arts kit from the sibling

[[slots]]
hero = "vahn"
wears = { kind = "monster", id = 162 }   # Gi
name = "Gi"
# ... noa wearing 164 (Lu), gala wearing 163 (Che)
```

The heroes use the siblings' models in the field and in battle. The siblings'
names on a new game, victory poses and clips, grunts, signature arts and save
portraits come with them. `legaia-mod run` checks the party names of the new
game.

| Key | Values |
|---|---|
| `moves` | `hybrid` (default), or `delilas` for the sibling's whole set of arts |
| `arts_voice` | Voices for the arts: `original` (default), `adjusted` or `removed` |
| `che_hammer` | `true` keeps the hammer that is part of Che's model |
| `wears` | Monster 162, 163 or 164. The change is built for these three models only |
| `name` | At most 9 characters; defaults to the sibling's name |

The three heroes change together, so the file needs a slot for each of `vahn`,
`noa` and `gala`.

In the native port the voices change too, because the rewritten XA voice banks
replace the disc's, and the result matches the patcher's `--delilas-party`. The
work is cached after the first start. `legaia-mod run` keeps its cache in the
project's `build/party-cache`, which must not be committed. The play page keeps
the disc's own voice banks.

For an emulator or a console, `mod.toml` can declare the same change as a disc
patch:

```toml
[disc_patch]
delilas_party = "gi,lu,che"        # Gi on Vahn, Lu on Noa, Che on Gala
delilas_moves = "hybrid"           # or "delilas"
delilas_arts_voice = "original"    # or "adjusted", "removed"
delilas_che_hammer = false
```

`legaia-mod patch-disc --disc game.bin --out-dir DIR` runs
`legaia-patcher randomize --delilas-party ...` and writes the PPF and a patched
copy of the image to `DIR`. It refuses the folder that holds the original disc
image, because an emulator applies a `.ppf` it finds beside an image. `--print`
shows the patcher command instead of running it. On a patched disc, the engine
finds the change already applied and skips `party.toml`.

The rest of a party mod uses the ordinary pack files: quests, cutscenes, the
level curve, level-up rewards, items, arts and Seru magic.

## Rules for agents

`legaia-mod new` writes these rules for coding agents into the project as
`AGENTS.md`:

<!-- agents:begin -->
- No bytes from the game disc, ever: no extracted files, no decompressed
  data, no text or tables copied out of the game. Name disc content by
  coordinate (`{ kind = "monster", id = 12 }`, `{ kind = "scene", name =
  "town01" }`, `{ kind = "npc", scene = "town01", index = 10 }`); the
  engine reads it from the player's own disc.
- Files under `assets/` are your own work: PNG, glTF, Ogg, WAV or text.
- Edit the source files (`pack.toml`, the section TOML files, `maps/`,
  `events/*.event`, `mod.toml`), never the built `.lxpack`.
- Loop: edit, run `legaia-mod validate`, fix every diagnostic at the
  `file:line` it names, repeat until it reports 0 errors. Use `--json` to
  read diagnostics programmatically.
- `legaia-mod schema` writes a JSON Schema for every file into `schema/`;
  `legaia-mod reference events` lists every event verb and its keys.
- With the player's disc available, `legaia-mod validate --disc <bin>`
  checks every coordinate against it and `legaia-mod run --disc <bin>`
  plays the pack headless; a check that fails names what did not resolve
  or did not finish.
- Ids are lowercase `[a-z0-9_]`; a dialogue row is at most 36 characters.
<!-- agents:end -->

## See also

- [Expansion-pack format](../formats/expansion-pack.md): every file the SDK builds.
- [Cutscenes](../formats/expansion-pack-cutscenes.md): the steps an event script compiles to.
- [Making an expansion pack](making-expansion-packs.md): the same packs in the browser workbench.
