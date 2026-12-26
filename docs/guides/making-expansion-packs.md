# Making an expansion pack

An expansion pack adds maps, quests, monsters, cards and cutscenes to the
port. It is a folder of TOML files, usually shared as a single `.lxpack`
file. There are two ways to make one:

- The expansion workbench, an editor that runs in the browser (the site page
  `tooling/expansion-workbench.html`, reference
  [`expansion-workbench.md`](../tooling/expansion-workbench.md)). It lists
  your disc's monsters, items and scenes to pick from, checks the pack after
  every edit and exports the `.lxpack`. Nothing is uploaded.
- Any text editor, with the command-line tools to check and bundle the folder.

Both produce the same files and use the same checks. The format is described
in [`expansion-pack.md`](../formats/expansion-pack.md).

The site page `guides/making-expansion-packs.html` mirrors this guide, with
screenshots of the workbench.

## Your first expansion pack

This walkthrough uses the workbench to make a small harbour map with a
character who talks, a quest, a monster and a boss, and a trading card, then
checks, plays and exports the pack. You need a disc image and a browser.

1. **Start from the template.** Choose your disc. Under the three starting
   points, click *a new pack with options*. Give the pack an id
   (`harbor_tales`) and a name, and start from the *minimal template*. The
   template has a monster based on one from the game, a fight with it, a line
   of dialogue, a quest to win the fight, and a map of 14 x 10 tiles with an
   exit to Rim Elm and two trigger zones: one shows the line, the other starts
   the fight. The pages are grouped into areas (*Build*, *Story*, *Battle*,
   *Items & cards*, *Modes & music*, *Pack settings*), and each page edits one
   file. The button beside *Save .lxpack* shows the result of the checks
   (*Pack checks out*) and opens the list of problems. The list also suggests
   what to fill in before you share the pack: a description, authors, a
   licence and a cover, under *Pack settings*, *Pack details*.
2. **Place objects, paint the map and add a character.** A map opens in
   *Place objects*, with the 3D view above a palette of pictures of your disc's
   objects. Click a picture, then click the ground to put the object down. `R`
   turns it, and `Esc` or a right click stops placing. Click a placed object to
   move, turn, copy or delete it. *+ New map* starts another map from a small
   sample that you can test-play at once. *Map settings* opens the tile painter
   and the map's forms in a drawer. In its *Map settings* box, pick a base
   scene: the map uses that scene's textures, meshes and characters on your own
   floor. Paint with the legend's characters (`#` wall, `.` floor), then pick
   the *NPC* tool and click a tile. In the NPC's form, choose its model from the
   base scene's characters, its line (`welcome`) and its id (`harbor_master`,
   which a quest's talk objective refers to). The *NPCs* mode of the 3D view
   places the same characters. *Story*, *Dialogue* edits the line and shows the
   length of each text-box row.
3. **Write a quest.** The *Quests* page, under *Story*, contains the template's
   quest: an objective (win `first_fight`), a reward (100 gold) and whether it
   starts by itself. Add a talk objective on `harbor_master` to make the player
   speak to your NPC first.
4. **Make a monster and a boss.** Under *Battle*, *Monsters & fights*, a
   monster is one from the game with new stats. Each stat keeps the original
   number, takes a new value or takes a multiplier, with the original number
   shown beside it. *+ Boss* turns a formation into a boss fight that happens
   once, with its own music, an intro and outro cutscene and rewards. *Boss
   script* on its monster adds phases. *Fight in 3D* starts the fight in the
   preview.
5. **Add a card.** Under *Items & cards*, *Trading cards*, *+ Card* makes a
   card with four sides, an element, a rarity and a portrait. Add boosters,
   drops or a dealer so that players can collect it. Until you do, a warning
   says that nothing grants it.
6. **Read the checks.** The checks run after every edit, against your disc.
   For example, if you delete the fight, the boss, the quest's objective and
   the map's trigger still name it, and three errors appear. Each check names
   its file and field; click it to open the page on that field, or press `F8`
   to step through them. A pack with an error does not export. If you change an
   id in its own field, the workbench changes every reference to it as well.
7. **Play it.** *Play this map* (under *More* on the *Build* area) opens the
   play page on the map you are editing.
   While that page is open, clicking *Play this map* again reloads the pack in
   place, without a fade and with the player where they stand. *Live* does the
   same after every edit. The 3D view draws the map the way the engine builds
   it, and *Fullscreen* (`F11`) enlarges it.
8. **Export and share.** *Save .lxpack* (`Ctrl+S`) writes the pack file.
   Anyone with their own disc can drop it on the play page or the launcher
   ([installing-mods.md](installing-mods.md)), or pass it to the native
   port with `--expansion`. [contributing-mods.md](contributing-mods.md) is
   the checklist for sharing it. *Share* sets a cover image, compares the pack
   with an older `.lxpack` to write a changelog and raise the version,
   downloads the editable sources as a zip, and adds the pack to the play
   page's library. *Files* opens the *Pack files* page, which downloads
   each TOML file separately, for a pack kept as a folder.

Each page and section heading has a *?* that links to the format reference for
what it edits.

<a id="on-the-workbench"></a>

## Workbench features

- **Disc data.** The workbench reads the monsters, items, scenes and music from
  your disc for its pickers. A pack stores the number, such as
  `{ kind = "monster", id = 109 }`, and no name from the disc.
- **Starting points.** Load the sample pack (the project's example), a
  `.lxpack` or a pack folder of your own, or start a new pack: empty, from the
  minimal template, or as a copy of the sample pack.
- **Editing.** There is one page per file, grouped into areas. Undo and redo
  cover the whole pack, and *Find* lists every place an id or a disc number is used.
- **Maps.** Paint tiles, and place spawns, exits, trigger and encounter zones,
  props and NPCs. *Heights* shows which cells the floor slopes across. The
  detail layer under the painter adds decorations, scatter brushes, edge runs,
  decals, animated materials, lights, fog and particles. For an outdoor map,
  the *Terrain* box and the *Sculpt* tool shape hills, ridges and a shoreline
  ([terrain](../formats/expansion-pack-maps.md#terrain)).
- **3D preview.** The preview rebuilds a moment after each edit. It shows walls,
  zones, triggers, spawns and NPCs as see-through volumes, and clicking in it
  selects the tile in the painter.

The browser saves the pack as you work, so closing the tab loses nothing. A
file you did not edit exports byte for byte as it was loaded, comments
included.

<a id="by-hand"></a>

## Writing the files by hand

### What is in a pack folder

```text
harbor_tales/
  pack.toml                      id, name, version, authors (required)
  maps/first_map.toml            one file for each new place
  battle.toml                    monsters, fights and bosses
  quests.toml                    quests and challenges
  dialog.toml, cutscenes.toml    what people say, and scripted scenes
  cards.toml, modes.toml         trading cards and game modes
  items, arts, spells, audio, progression, party (.toml)
  assets/                        your own PNG, glTF, Ogg, WAV and text files
```

*Save .lxpack* on the workbench, or `asset expansion bundle` in a terminal,
puts them into one file to share.

### The smallest pack

The smallest pack is a manifest, `pack.toml`, with an `id`, a `name` and a
`version`. Leaving out `description`, `authors` or `license` gives a warning.
Every other part of a pack is optional and has its own file:

| To add | Write | Reference |
|---|---|---|
| Monsters, fights, bosses | `battle.toml` | [battles](../formats/expansion-pack-battle.md) |
| A level curve, rewards, enemy scaling | `progression.toml` | [progression](../formats/expansion-pack-battle.md#progression) |
| Quests and challenges | `quests.toml` | [quests](../formats/expansion-pack-quests.md) |
| Things people say | `dialog.toml` | [dialogue](../formats/expansion-pack-quests.md#dialogtoml) |
| Scripted scenes | `cutscenes.toml` | [cutscenes](../formats/expansion-pack-cutscenes.md) |
| Trading cards and dealers | `cards.toml` | [cards](../formats/expansion-pack.md#cardstoml) |
| Poker, duels, golf, races, prop hunt | `modes.toml` | [modes](../formats/expansion-pack.md#modestoml) |
| A new place | `maps/<id>.toml` | [maps](../formats/expansion-pack-maps.md) |

Ids are lowercase `[a-z0-9_]` (cards and mode instances may use `-`),
unique within their kind across the pack. A file under `assets/` must be a
PNG, glTF, Ogg, WAV or text file, and nothing in it may come from the disc
([the rule](../formats/expansion-pack.md#the-no-disc-bytes-rule)).

### UI layout

A pack can rearrange the widescreen HUD with a `ui_layout.toml` in its
`assets/` folder. The file has a section for each preset it changes: `[wide]`
for *Wide* and `[wide_large]` for *Wide Large*. The *Original* preset is the
PlayStation's layout and cannot be changed. Within a preset, rules are set per
group: `battle`, `field_hud`, `dialogue`, `menu`, `shop` or `save` (the pause
menu's Save and Load screen). A group you include replaces the port's own
rules for it, and a group you leave out keeps them.

A rule applies to the screen elements whose centre lies in its `region`
(`[x, y, w, h]` on the 320x240 picture). It places them by an anchor (`h`:
`left`, `centre`, `right`; `v`: `top`, `middle`, `bottom`), a `pull` toward
the screen edge, an `offset` and a `scale`.

The file is read when the pack loads. If a preset or group name is misspelt,
the log reports the line and the file is ignored. An unknown key inside a group
or a rule has no effect; the load log, `legaia-mod validate` and `asset
expansion validate` each report it as a warning, for example
`wide_large.battle.rules[0].scal`. To try a layout for a single session, pass
the file with `play-window --ui-layout-file`, which refuses to start if a name
is misspelt. How the presets use the rules is in
[the renderer notes](../subsystems/renderer-port/ui-layout-presets.md).

| Key | Where | Default | Meaning |
|---|---|---|---|
| `join` | group | `overlap` | How draws join into elements: `overlap` (over half the smaller quad) or `touch` (sharing an edge) |
| `fit_height` | group | `false` | Drop the group's scale on a screen not tall enough for it |
| `fit_width` | group | `false` | Drop the group's scale on a screen not wide enough for the whole 320-pixel stage at it |
| `rules` | group | none | The rules, in order. The first rule whose region contains an element's centre applies to it |
| `name` | rule | empty | A name for diagnostics |
| `region` | rule | the whole picture and past it | `[x, y, w, h]` an element's centre must fall in |
| `min_size` | rule | `[0, 0]` | The smallest element `[w, h]` the rule applies to |
| `h`, `v` | rule | `centre`, `middle` | The anchor: `left` / `centre` / `right`, `top` / `middle` / `bottom` |
| `pull` | rule | `1` | How far a `left` / `right` rule moves toward the screen edge, as a fraction of the extra width |
| `pull_unscaled` | rule | `pull` | The pull while the screen has no room for the rule's scale |
| `offset` | rule | `[0, 0]` | A shift after the pull, in 320x240 pixels |
| `snap` | rule | none | Place the elements this many pixels from the top or bottom edge (with `v = "top"` / `"bottom"`) |
| `scale` | rule | `1` | Scale about the anchor |
| `keep` | rule | none | `[x, y, w, h]` kept inside the screen in place of what is drawn, for windows that slide in pieces |
| `fit` | rule | `false` | Draw at the original scale where the kept box does not fit the screen's height at `scale` |

```toml
# The battle HUD down the left edge in Wide Large.
[wide_large.battle]
join = "overlap"
[[wide_large.battle.rules]]
name = "everything-left"
h = "left"
v = "middle"
scale = 1.25
```

## Check and bundle from the command line

```
asset expansion validate my-pack            # every issue, with file and field
asset expansion validate my-pack --strict   # warnings fail too
asset expansion bundle my-pack -o my-pack.lxpack
asset expansion info my-pack.lxpack [--json]
asset expansion unbundle my-pack.lxpack -o my-pack-copy/
asset expansion diff old.lxpack my-pack.lxpack [--changelog] [--json]   # what changed
```

These commands do not read a disc. They check that each disc number is in
range, and the engine and the workbench check it against a real disc. To play
the pack, run `legaia-engine play-window --disc <image> --expansion my-pack`,
and add `--map <id>` to start on one of its maps.

The [modding SDK](modding-sdk.md) (`legaia-mod`) is for packs kept as text. It
writes cutscenes as readable event scripts, reports errors as `file:line`,
provides JSON Schemas for editors, and can run the pack against your disc
without a window. It builds the same `.lxpack`.

<a id="things-that-catch-people-out"></a>

## Limits and common mistakes

- A fight can include only one version of each base monster. A pack monster uses its base
  monster's id, so a formation cannot include both a pack variant and the original it is
  based on.
- A battle has four monster positions. More enemies arrive in
  [waves](../formats/expansion-pack-battle.md#waves).
- Tile heights are set at tile corners, so a raised block of tiles slopes down
  along its high-X and high-Z edges. The *Heights* overlay shows where
  ([tiers](../formats/expansion-pack-maps.md#tiers-and-corner-heights)).
- An NPC's model is one of the base scene's characters. If the base scene has
  none, the checks report it on the NPC.
- A pack's entrance needs a tile the player can walk to in the original game
  and that no original door uses
  ([entrances](../formats/expansion-pack-maps.md#entrances)).
- The game's text boxes do not wrap. Keep each row of dialogue within
  36 characters.
