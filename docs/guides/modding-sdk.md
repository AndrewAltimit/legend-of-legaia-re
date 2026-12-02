# The modding SDK

`legaia-mod` builds a mod for the port from a directory of text files - the
[expansion-pack](../formats/expansion-pack.md) TOML a pack is made of, plus
readable event scripts - so a mod can be written in any editor, kept in git,
and written or iterated by a coding agent, with no workbench in the loop.
It compiles to the same `.lxpack` the [expansion workbench](../tooling/expansion-workbench.md)
exports and every host loads, and it opens any `.lxpack` back into source.
The crate is [`crates/mod-sdk`](../../crates/mod-sdk/README.md).

## From nothing to a working pack

A release archive carries `legaia-mod` in `command-line-tools/`, beside
`legaia-engine`; from source, `cargo build --release -p legaia-mod-sdk`
builds it.

```bash
cargo build --release -p legaia-mod-sdk         # target/release/legaia-mod
legaia-mod new my-harbor --template event      # a project, schemas and AGENTS.md
legaia-mod validate my-harbor                  # every problem as file:line
legaia-mod build my-harbor                     # my-harbor/build/<id>-<version>.lxpack
legaia-mod run my-harbor --disc game.bin       # played headless against your disc
legaia-engine play-window --disc game.bin --expansion my-harbor/build/my_harbor-0.1.0.lxpack
```

`legaia-mod new --list` shows the templates. Each is one of the committed
example mods:

| Template | Example | What it shows |
|---|---|---|
| `event` | [`packs/examples/harbor-quest`](../../packs/examples/harbor-quest/README.md) | A map, an NPC, a quest offered in a scripted talk, an ambush, a reward, a warp |
| `party` | [`packs/examples/delilas-road`](../../packs/examples/delilas-road/README.md) | Playing as the Delilas siblings (`party.toml`), with a quest of its own |
| `tuning` | [`packs/examples/hard-mode`](../../packs/examples/hard-mode/README.md) | A harder game in one `progression.toml` |
| `minimal` | - | A manifest and nothing else |

Each example carries a cover image (`assets/cover.png`, named by `cover` in
its `pack.toml`), which a new project from its template starts with: replace
it with your own. The examples' covers are original art drawn by
`scripts/packs/example-covers.py`. A test builds every example clean (no
warning, a missing cover included) on each change, and, with
`LEGAIA_DISC_BIN` set, resolves each against the disc and runs each in the
engine (`crates/mod-sdk/tests/examples.rs`).

## A project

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

Everything in the pack layout goes into the bundle as written; the files
marked source only never do. A pack shared as an `.lxpack` therefore holds
only the data the [format](../formats/expansion-pack.md) defines - no script
reaches a player, and the [sharing gates](../formats/expansion-pack.md#sharing-and-trust)
apply unchanged.

`mod.toml`:

| Key | Meaning |
|---|---|
| `[build] out` | Where `build` writes the bundle (`build`) |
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

Every problem prints as `file:line:column: severity: message [field]`, the
shape editors and agents already parse, and `--json` prints the same list as
JSON. The line is the one that wrote the problem: a script step, the `on`
line that hooked a cutscene, or the TOML key the validator's field path
names (`quests.toml:8:1` for `quests[1].objectives[0].formation`). An error
stops `build`; a warning does not, unless `--strict`.

Without `--disc` a coordinate is range-checked only (monster `1..=186`, PROT
`0..=1232`). With it, each one is resolved against the disc - the scene
exists, the placement is there, the monster record is populated - by the
same resolver the workbench uses.

### Checking a set of packs

`legaia-mod validate my-mod --with sample.lxpack --with other-pack/` checks
the project beside packs it is meant to play with, the way the launcher and
the play page compose a set: the load order, a missing `requires`, an active
`conflicts`, the same id in two packs, and two packs changing the same game
data under different ids - the encounters of one scene, an art on the same
arrows, entrances on the same tiles
([clashes by target](../formats/expansion-pack.md#clashes-by-target)). A
clash that refuses the set is an error on the project's own file
(`battle.toml: error: my_mod (battle.toml [[encounters]]) and sample ...
both change the encounters of scene "chitei2"`); an override the set plays
with is a warning.

### Schemas

`legaia-mod schema` writes one JSON Schema per source file, generated from
the parser's own types, so a schema accepts exactly what the engine loads.
Each key's description is the format's own documentation. The templates
open every TOML file with a [taplo](https://taplo.tamasfe.dev/) schema line
(`#:schema schema/battle.schema.json`), which gives completion and
checking in editors with a TOML language server.

### Running headless

`run` boots the engine on the player's disc (a New Game standing in Rim
Elm, no audio), activates the built pack, enters every map at every spawn,
and plays every cutscene to its end on its own map, paging dialogue with
Cross. A cutscene with menus (`ask`) plays once per branch: first with
every first option, then again from a fresh New Game for every other
option of each menu it met, so `harbor_master_talk [2]` is the run that
took the second option at the first menu. Menus past the eighth in one
play take their first option, and `--branches N` (default 32) caps the
plays per cutscene. Each check reports what the cutscene ended on and the
options it took (`(options 2), stays on map harbor`, `then in a battle`);
one that does not finish in `--frames` frames (default 3600, a minute), a map that does not load,
or an engine refusal fails the run. The last line is the coverage: how
many cutscenes branch, how many branches were walked over how many menus
and options, and how many the bound left unwalked.

### Unpacking

`unpack` writes the pack's files as they are, and each cutscene as event
script in `events/cutscenes.event` - only when that script compiles back to
exactly the same steps; any other stays in `cutscenes.toml`. The whole
sample pack converts. Comments in the original `cutscenes.toml` do not carry
over; the `.lxpack` still has them.

## Event scripts

An event script is the readable form of [`cutscenes.toml`](../formats/expansion-pack-cutscenes.md):
one step per line, the same steps, compiled through the format's own types.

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

A line is a verb, its values in order, then `key=value` pairs; a value is
TOML (`12`, `true`, `"text"`, `[7, 9]`, `{ kind = "map", map = "deck" }`) or a
bare word, read as a string. `#` starts a comment.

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

### Hooks: what plays it

| Line | Compiles to |
|---|---|
| `on talk <npc>` | The NPC's `cutscene` |
| `on arrive [repeat] [requires={...}]` | The map's `enter_cutscenes` entry |
| `on zone [c0, r0, c1, r1] [once] [press] [id=...] [requires={...}]` | A trigger zone on the map playing it |
| `on quest_start <quest>` | The quest's `start_cutscene` |
| `on quest_complete <quest>` | The quest's `complete_cutscene` |

`arrive` and `zone` use the cutscene's `map`, or `map=<id>`. `requires`
takes the [prerequisite shape](../formats/expansion-pack-quests.md) of
quests, flags, story flags, bosses and level.

### Steps

The step reference, generated from the SDK's verb table
(`legaia-mod reference events`):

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

### Readable forms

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

### What events can and cannot do

They can show dialogue and menus, branch on pack flags, counters, completed
quests, beaten bosses, retail story flags and party level, give and take
retail and pack items, gold and cards, start quests, walk and turn actors, move the
camera, fade, flash, tint and shake the screen, play sounds and music, start
a fight or a boss, and leave for another map or a retail scene.

They cannot write a retail story flag or run field-VM bytecode: a pack's
cutscenes run on the engine's own sequencer, so a pack cannot reach a
retail script's state ([why](../formats/expansion-pack-cutscenes.md#why-a-step-list-not-field-vm-bytecode)).
They cannot move the other party members: the field draws the leader only,
in retail and in the port, so there is no follower to move (pack NPCs and a
retail scene's placements, `retail:<slot>`, move with `move`). A cutscene
plays on one scene, so `warp` is always its last step; `then=` on the warp
names the cutscene that carries the scene on once the player has arrived.
There is no general scripting: each step is a fixed verb, and a
loop must wait a frame.

## Character mods

A pack's [`party.toml`](../formats/expansion-pack.md#partytoml) dresses the
heroes in other models, and the engine applies it when it boots with the
pack: the patcher's play-as-Delilas swap runs over the boot files in memory,
from the player's own disc, writing nothing to it.

```toml
moves = "hybrid"            # or "delilas": the whole arts kit from the sibling

[[slots]]
hero = "vahn"
wears = { kind = "monster", id = 162 }   # Gi
name = "Gi"
# ... noa wearing 164 (Lu), gala wearing 163 (Che)
```

The heroes wear the siblings in the field and in battle, with their names on
a new game, their victory poses and clips, grunts, signature art and save
portraits; `legaia-mod run` checks the new game's party names. In the native
port the voices come too - the pass runs over the whole disc image and the
rewritten XA banks replace the disc's - so the pack matches the patcher's
`--delilas-party`, and the pass is cached after the first boot (`legaia-mod
run` keeps its cache in the project's `build/party-cache`, never commit it).
The play page runs the pass over the files it holds and keeps the disc's XA
banks. `arts_voice` (`original`, the default, `adjusted` or `removed`)
picks the arts shouts, `moves` defaults to `hybrid`, and `che_hammer = true`
keeps Che's welded hammer on his mesh. A slot's `name` is at most 9
characters and defaults to the worn sibling's. The transform is built for the
three siblings' rigs, so `wears` takes monsters 162, 163 and 164, and the
three heroes swap together: the validator wants a slot for each of `vahn`,
`noa` and `gala`.

`mod.toml` can still declare the patcher's swap for a patched disc image (for
an emulator, say), which `legaia-mod patch-disc` applies to a copy:

```toml
[disc_patch]
delilas_party = "gi,lu,che"        # Gi on Vahn, Lu on Noa, Che on Gala
delilas_moves = "hybrid"           # or "delilas"
delilas_arts_voice = "original"    # or "adjusted", "removed"
delilas_che_hammer = false
```

`legaia-mod patch-disc --disc game.bin --out-dir DIR` runs
`legaia-patcher randomize --delilas-party ...` with the PPF and the patched
image in `DIR` (refusing the disc's own directory, since an emulator applies
a `.ppf` beside an image); `--print` shows the patcher command instead. On a
patched disc a `party.toml` finds its swap already applied and leaves it.

The pack shapes the rest of a party mod through the ordinary sections:
quests, cutscenes, the level curve, level-up rewards, items, arts and Seru
magic.

## Rules for agents

`legaia-mod new` writes these into the project as `AGENTS.md`:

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

- [Expansion-pack format](../formats/expansion-pack.md) - every section file the SDK builds.
- [Cutscenes](../formats/expansion-pack-cutscenes.md) - the steps an event script compiles to.
- [Making an expansion pack](making-expansion-packs.md) - the same packs in the browser workbench.
