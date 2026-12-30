# Playing from a terminal

The command-line side of the port: starting the game with options, going
straight into a scene or a battle, taking screenshots from a script, recording
a session, and the tools that show single assets, movies and scripts. To play
the game you do not need any of this: see [playing the
game](playing-and-viewing.md).

## Starting the game

The game is the program `legaia-engine`. Its `play-window` command opens the
game without the launcher:

```bash
./legaia-engine play-window --disc "/path/to/Legend of Legaia (USA).bin" --boot-ui
```

`--boot-ui` starts at the title screen. Without it, the game starts in Rim Elm
(the scene `town01`), and `--scene` starts in [another
scene](#scenes-battles-and-the-party). The launcher and the browser run the
same engine:

### Where the programs are

`legaia-engine` and `asset-viewer`, which shows single textures, meshes and
sound banks, are in the release's `command-line-tools` folder. Commands on
this page are written as `./tool`, run in that folder. In a source build the
programs are in `target/release/`.

Every command that reads game data takes your disc image with `--disc`.
Without it, the command reads a folder made by `legaia-extract` ([getting
started](getting-started.md)). That folder is `extracted` in the current
directory unless you pass `--extracted-root`.

### Files of a terminal run

A game started this way reads its options, keys and saves from the current
directory, not from the folder the launcher uses. Use the same directory each
time, or pass `--save-dir` (and `config set --config-file` for the keys).
`LEGAIA_ENGINE_CONFIG_DIR` and `LEGAIA_ENGINE_DATA_DIR` change the launcher's
two folders, and take priority over
[`portable.txt`](playing-and-viewing.md#portable-mode).

## Options of `play-window`

### Encounters and battle control

- `--no-live-loop` turns random encounters off, which is useful for looking
  around a scene. A battle that has already started still continues.
- `--no-player-battle` attacks automatically on each party turn instead of
  opening the command menu.

### Options for the port's keys

These start the game with a setting that a
[key](playing-and-viewing.md#keys-of-the-port) also changes:

| Option | Key | Setting |
|---|---|---|
| `--no-dynamic-lighting` | `I` | Enhanced lighting off |
| `--no-dyn-shadows` | `Y` | Shadows from the enhanced lights off |
| `--no-occlusion-fade` | `F4` | See-through walls off |
| `--no-volumetric-fog` | `F9` | Ground fog off |
| `--no-ssao` | `Home` | Ambient occlusion off |
| `--no-script-walk` | - | A scene that moves your character slides them in a standing pose, as the original does |
| `--temporal-aa` | `Insert` | Temporal anti-aliasing |
| `--no-audio` | `F2` | Sound off |
| `--fullscreen`, `--windowed` | `F11` | Fullscreen or a window |
| `--expansion-watch` | `End` | Reloads the expansion pack whenever one of its files changes |

### Changing the keys: the `config` command

```bash
./legaia-engine config show
./legaia-engine config set --binding Space=Cross
./legaia-engine config set --binding Enter=Start
```

`config show` prints the current keys. `KEY=BUTTON` takes key names such as
`Z`, `Up`, `Enter` and `RShift` in any case, or browser key codes such as
`KeyZ` and `NumpadEnter`, and the button names `Cross`, `Circle`, `Start`,
`L1` and so on. If a key cannot be used (`Tab`, `T`), the command lists the
names that can.

The desktop version stores the keys in `legaia-input.toml`, with the
controller buttons under `[gamepad]`. The browser keeps both in its own
storage.

#### Development keys

These keys start parts of the game that a script normally starts. `Ctrl`+`N`
opens the name-entry screen for the lead character. `F5`, `Ctrl`+`F`,
`Ctrl`+`G`, `Ctrl`+`H` and `Ctrl`+`J` show a debug effect, effect model,
summon, battle move effect or field effect at an actor.

## Scenes, battles and the party

To start in any scene:

```bash
./legaia-engine list-scenes --disc "/path/to/disc.bin"
./legaia-engine play-window --disc "/path/to/disc.bin" --scene town01
```

`list-scenes` prints every scene name, with the range of PROT entries that
contain it. An entry number is also the start of the file names in
`extracted/PROT/`.

If no save is loaded, a chosen scene starts with Vahn, Noa and Gala at level
1. `--seed-party` starts with Vahn alone, as a real New Game does. [Party and
story in a chosen
scene](playing-and-viewing.md#party-and-story-in-a-chosen-scene) has the other
rules.

### Starting a battle

`--battle` starts a battle from the scene and chooses the fight:

```bash
# DISC is the path to your disc image: DISC="/path/to/disc.bin"
# The scene's lowest formation row that carries monsters.
./legaia-engine play-window --disc "$DISC" --scene map03 --battle first

# A specific MAN encounter-table row (rikuroa row 17 = the lone Caruban boss).
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17
```

The number is a row of the scene's encounter table, the same number that
walking in that area would choose. If the row does not exist, the command is
refused and the log lists the rows that do. The battle starts through the
normal transition, about 40 ticks after the game starts. `--battle` turns
encounters on even with `--no-live-loop`.

#### Screenshots from a script

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --screenshot /tmp/battle.png --screenshot-tick 200
```

A `--screenshot` picture leaves out the key hints, setting notices and quit
message. `--screenshot-chrome` keeps them, but they depend on real time, so
the picture can differ between runs. The `F12` panel does not pause the game
during such a run.

### Choosing the party

`--party` names the members in battle order (`vahn`, `noa`, `gala`, `terra`,
or roster indices), up to three. A member who is not in the party yet starts
with their own level-1 stats. A member from a loaded save keeps their stats.

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --party vahn,noa,gala
```

### Cheat options

These apply when the scene loads. [Cheats](playing-and-viewing.md#cheats)
describes what each one does.

| Option | Cheat |
|---|---|
| `--cheat-level N` | Level |
| `--cheat-restore` | Restore |
| `--cheat-max-ap` | Max AP (`F6`) |
| `--cheat-seru N` | Grant Seru, every spell at level `N` (1-9) |
| `--cheat-arts` | Learn all arts |
| `--cheat-max-items` | Max items |
| `--no-live-loop` | No encounters (`F7`) |
| `--cheat-noclip` | Walk through walls |
| `--cheat-travel` | Unlock all Travel maps |
| `--cheat-gold N` | Gold, up to 9,999,999 |
| `--cheat-coins N` | Casino coins, up to 9,999,999 |
| `--cheat-fishing N` | Fishing points, up to 999,999 |
| `--cheat-item ITEM[:QTY]` | Item. `ITEM` is an id or a name (`healing-leaf:5`). Repeatable |
| `--cheat-file PATH` | Codes: GameShark lines or a Mednafen `.cht` file |

```bash
./legaia-engine play-window --disc "/path/to/disc.bin" --scene vell \
    --cheat-level 20 --cheat-gold 50000 --cheat-item "healing leaf:20"
```

Raising a level leaves the current HP and MP as they are. Add
`--cheat-restore` to fill them.

### Debug options

These options set up a situation that you would otherwise need a save for. They
are for testing, not for normal play.

#### `--learn-spell <ID>`

Adds a spell at level 1 to the start of the lead character's list. The id is
decimal or `0x` hexadecimal, and the player's Seru magic is `0x81..=0x8B`
([spell table](../formats/spell-table.md)). You can repeat the option. In
battle, Magic does not accept a spell that the character has not learned, so a
new party needs this before it can cast. Use it with `--seed-party`:

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --learn-spell 0x85 --learn-spell 0x88
```

The environment variable `LEGAIA_LEARN_SPELLS=0x81,0x9e` does the same, after
any `--learn-spell`.

#### `--set-flag <N>`

Sets a system or story flag before the scene loads. The number has the same
formats, and you can repeat the option. The flags are the original's at
`DAT_80085758`, which the script operation `0x07` writes and `FUN_8003CE64`
reads. During the game, use the *Story flag* row on the `F12` Tools page (Left
/ Right choose the flag, Square steps by `0x40`, Cross sets or clears it) or
the play page's *Flag* box.

For example, the Muscle Dome's courses are unlocked by the flags `0x536`,
`0x537` and `0x538`, and the last one that is set applies. `0x538` selects
`0x321`, which is course 2 without the Ra-Seru command ([Muscle
Dome](../subsystems/minigame-muscle-dome.md)):

```bash
# `M` opens the dome from any field scene; the round is an ordinary battle,
# and its command ring has the Ra-Seru chip crossed out because flag 0x538
# seeded the word to 0x321 (Item is crossed out on every unlocked course).
# Cross skips the announcer cards; the last one opens the ring.
./legaia-engine play-window --disc "$DISC" --scene town01 --seed-party \
    --set-flag 0x538 --key-script "60:Ctrl+M" \
    --pad-script "300:Cross,400:Cross,500:Cross,600:Cross,1000:Cross" \
    --screenshot /tmp/dome-ban.png --screenshot-tick 1060
```

## Expansion packs and online rooms

Pass `--expansion` with the id of a pack or the path to an `.lxpack` file or
pack folder, once for each pack. `legaia-engine packs` lists the packs it
finds: those in the release's `packs/` folder, which contains
`packs/sample.lxpack` ([releases](../tooling/releases.md)), and in `packs/` in
your saves folder.

```bash
legaia-engine play-window --disc "Legend of Legaia (USA).bin" --boot-ui \
    --expansion sample                 # New Game and Continue play with it
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion sample --map genesis_1f          # straight onto a map
```

With `--map` you can look around the sample pack before level 30, when its
entrance opens. `--cheat-travel` lists every map under Travel in the Journal.

### Editing a pack while you play

`End` reloads the pack. If you are on one of its maps, the map is rebuilt
around you. On the play page it reloads the installed copy. On the desktop,
`--expansion-watch` reloads the pack whenever one of its files changes. This
example runs from the root of a source checkout, where the sample pack is the
folder `packs/sample`:

```bash
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion packs/sample --map genesis_1f --expansion-watch
```

- If the new version has an error, the game keeps the old one and shows the
  reason (*Reload pack refused: ...*). The log has the full message.
- During a fight, a menu or one of the pack's cutscenes, the reload waits
  until you are back on the map.

The play page reads the sample pack from `packs/sample.json`, which each site
build makes from `packs/sample/`, so it is always the site's current version.
The launcher stores the packs that are on as `expansion = "..."` and
`expansion_stack` in `launcher.toml`, and shows the manifest's `short_name`.
The [pack format](../formats/expansion-pack.md) describes the files.

### Hosting and joining a room

[Playing online](playing-online.md#from-a-terminal) has the commands: `--host`
opens a room in the game window, `--join` with `--room` joins one, and
`legaia-relay` hosts rooms without a game window.

## Playing the movies

To play one of the game's movies on its own:

```bash
./legaia-engine play-str MOV/MV1.STR --disc "/path/to/disc.bin"
```

With `--disc`, the path is the movie's path inside the disc image, and it
plays with its sound. Without it, the command plays an extracted `.STR` file,
without sound. To save frames as PNGs, use `mdec` ([extracting
assets](extracting-assets.md)).

## Recording and replaying

```bash
./legaia-engine record --disc "/path/to/disc.bin" --out session.toml
./legaia-engine replay --input session.toml
```

`record` opens the game like `play-window` and writes your input to a
`j-replay-v1` TOML file, about once a second and when you close the window. If
the session is interrupted, the file is valid up to the last write.

`replay` runs the file without a window and needs no disc. The same file
always gives the same engine trace, bit for bit.

`legaia-engine --help` lists the other subcommands. Its `COMMAND GROUPS`
section separates the ones for players from the development diagnostics.

## Browsing assets with `asset-viewer`

`asset-viewer` shows one texture, mesh or sound bank at a time. The archive
browser reads your disc image directly. The other views read the `extracted/`
folder, so run `legaia-extract` first for those.

### Views

| Command | Shows |
|---|---|
| `./asset-viewer "Legend of Legaia (USA).bin"` | The archive browser on a disc image (`.bin` or `.cue`) |
| `./asset-viewer` | The archive browser on `./extracted`, or a screen to choose a disc |
| `./asset-viewer prot extracted/PROT.DAT` | The archive browser on an extracted archive |
| `./asset-viewer tim extracted/tim_scan/<entry>/<tim-file>` | One texture |
| `./asset-viewer tmd extracted/tmd_scan` | Every 3D mesh in a directory, one at a time |
| `./asset-viewer vab extracted/PROT/<entry>.BIN --sample 0` | One sample from a sound bank, played |
| `./asset-viewer field town01` | The playable field demo |

`field`, `world` and `dialog` take the scene name directly, without `--scene`.
The `tim` view also takes `extracted/PROT.DAT` with `--offset` and `--clut`,
for the system textures that are outside any entry.

### Extra files for some views

The `field`, `world` and `tmd` views also need `extracted/tmd_scan/` and
`extracted/tim_scan/`, which a default extraction does not write. Without
`tmd_scan/` the field view opens with no characters and shows no error. Make
both once (extracting with `--all-textures` writes the second):

```bash
./asset tmd-scan extracted/PROT --out extracted/tmd_scan
./asset tim-scan extracted/PROT --out extracted/tim_scan
```

The `field` and `dialog` views need the dialog font in `extracted/font/`. The
extraction writes it, and `font-extract --disc` makes it again.

### Keys in the archive browser

| Key | Does |
|---|---|
| `N` / `P`, or the arrows | Next / previous entry |
| `PgDn` / `PgUp` | Jump 10 |
| `Home` / `End` | First / last |
| A number, then `Enter` | Jump to that PROT index. The window title shows what is typed; `Esc` cancels it. |
| `O` | Open another disc or folder |
| `H` | Show the keys |
| `Esc` | Quit |

With a controller, the D-pad steps through the entries and the shoulder
buttons jump 10. The top button shows the keys, Start opens another disc, and
the right button quits.

Each entry's format is detected and its first viewable part is shown. The step
keys skip the entries with nothing to show, which are about two in three. A
typed number opens any entry. Entry names come from the `CDNAME.TXT` beside
`PROT.DAT`, or from `--cdname`. `tmd`
and `stage` use the same keys when you give them a folder, and a typed number
is the position shown in the title.

On a graphics driver that builds its shaders slowly, the first `field`,
`world` or `battle-scene` demo shows *Preparing graphics* and a percentage.
The viewer shares the game's shader cache, so a machine that has played the
game skips most of the wait.

### Starting it with a double-click

Without arguments, `asset-viewer` opens `extracted/PROT.DAT` in the current
folder or beside the program, or the disc it showed last. If there is none, a
screen offers the disc the game or Legaia Explorer already uses, a disc image
or an unpacked folder of your choice, and Legaia Explorer. You can also drop a
disc image on the window. The window opens where it last closed, on the entry
it showed; `--start 0` on the `prot` command begins at the first.

In `cmd.exe` on Windows the prompt returns while the viewer is open. Use
`start /wait asset-viewer ...` to wait for it.

## Reading the game's scripts

Scripts decide who says what, where each door leads and what a chest contains.
They are bytecode for the [field script VM](../subsystems/script-vm.md). To
print one scene's scripts from your disc:

```bash
./legaia-engine man-scripts --scene town01 --disc "/path/to/disc.bin"
```

The `asset` tool works on extracted files. `field-op-census` counts each
operation in every scene, or with `--only` shows one operation in place.
`field-disasm file` reads one raw script from start to end:

```bash
./asset field-op-census extracted/PROT --cdname extracted/CDNAME.TXT     # every opcode, per scene
./asset field-op-census extracted/PROT --only '4C E2' --context          # one op (here: FMV triggers), in place
./asset field-disasm file <extracted-script-body>                        # walk one raw script linearly
```

The scripts are LZS-compressed inside the scene's MAN sub-asset, so you have to extract a
raw script first.

## Running the browser version locally

From the root of a clone of the repository, build the WebAssembly files, serve
the site, and open `/play.html`. The first build takes about nine minutes and
needs `wasm-pack`:

```bash
scripts/ci/build-wasm.sh
python3 -m http.server -d site
```

The output, `site/wasm/`, is not in the repository. Build it again after you
change anything the page uses, which is most of the workspace and not only the
`crates/web-*` crates. The play page's bundle is `web-play-bundle`, which
contains `web-play` and `web-minigames`; the tool pages use `web-viewer`. To
check that the bundles match your sources:

```bash
python3 scripts/ci/check-wasm-freshness.py
```

Run this check before you decide whether a change worked in the browser,
because an old bundle still runs the old code.
[`tooling/shipped-bundle-freshness.md`](../tooling/shipped-bundle-freshness.md)
has the background.

## Technical notes

- *Play* runs `play-window --disc <bin> --boot-ui` in a child process, with
  `--card` for a second memory card, `--expansion` for each pack, and an
  option such as `--psx-render`, `--retail`, `--no-entry-pulse`,
  `--no-smooth-motion` or `--smart-monsters` for each setting that needs one.
  The launcher hides when the game's window shows its first frame, or after 20
  seconds.
- File types are recognised by `psx_iso::sniff`.
- A chosen scene's party comes from `World::seed_picker_party`, which reads
  the starting-party template in the executable, and wears the Ra-Seru the
  story has reached there (`World::fit_picker_ra_seru`). The cheats are in
  `legaia_engine_cheats::cheats`.
- A panic on any of the game's threads, such as the audio mixer or the
  controller reader, ends the process, so that the launcher can report it.
- Settings files are written to a temporary file that then replaces the old
  one, so a crash during a write does not damage them.
- The port's own keys are read before the controller keys, so they cannot be assigned to a
  button.
- Sound effects use the cue ids of the original and start at the point where the original
  writes them to its sound ring. They come from the executable's descriptor table and the
  resident program bank.
