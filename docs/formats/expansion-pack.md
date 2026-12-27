# Expansion packs

An expansion pack is a modder-authored bundle of new content for the port - custom maps, battles and bosses, a level curve, quests, dialogue, trading cards, game modes - that the engine loads beside the player's own disc. It is the port's own format, not a disc format: nothing here is decoded from retail, so the page carries no confidence labels. The parser is `legaia_expansion_format` ([`crates/expansion-format`](../../crates/expansion-format/README.md)); the runtime that applies a pack is `legaia_engine_expansion`.

A pack contains **no bytes from the disc**. It refers to every disc asset by a coordinate (a [`DiscRef`](#disc-references)) and resolved against the disc the player supplies, the same rule a shareable [language pack](../tooling/translation/index.md) follows. The sample pack, [`packs/sample/`](../../packs/sample/README.md), uses the format and tools on this page.

## At a glance

| Property | Value |
|---|---|
| Source form | A directory: `pack.toml` plus optional section files, `maps/`, `assets/` |
| Shareable form | One `.lxpack` file ([bundle](#the-lxpack-bundle)) |
| Text encoding | UTF-8 TOML for every manifest, section and map |
| Schema version | `3` (`manifest::SCHEMA_VERSION`); schemas `1` to `3` load |
| Disc | NA release only, `SCUS-94254` |
| Parser | `ExpansionPack::from_files` (one parser for directory, bundle and browser input) |
| Writer | `ExpansionPack::to_files`, `bundle::write_bundle` |
| Validator | `validate::validate`, `validate::validate_files` |
| Sharing | `share::import_bundle` (the import gates), `diff::diff_packs` (versions compared) |
| CLI | `asset expansion validate / bundle / unbundle / info / diff`, `legaia-engine packs`, the [modding SDK](../guides/modding-sdk.md)'s `legaia-mod` |

## Layout

Paths are relative to the pack root with `/` separators. Every file but `pack.toml` is optional.

```text
pack.toml          manifest (required)
battle.toml        monsters, formations, encounter overrides, bosses
progression.toml   level curve, XP and rewards
quests.toml        quests and challenges
dialog.toml        dialogue lines
cards.toml         trading cards
cutscenes.toml     scripted scenes
modes.toml         game modes
items.toml         items, equipment, sets and shops
audio.toml         music tracks, sounds, music picks
arts.toml          Tactical Arts and their chains
spells.toml        Seru magic
party.toml         heroes wearing other models
maps/<id>.toml     one custom map per file; the file stem is the map id
assets/...         the modder's own files (art, models, sound, text)
README.md, LICENSE, LICENSE.md, LICENSE.txt, CHANGELOG.md
```

The loader reads the files above and ignores anything else; the validator reports an ignored file as a warning, so a misspelt section name is noticed. A section file that is absent is the section's default (empty). `maps/` is flat: `maps/a/b.toml` is not a map.

The whole tree is one `PackFiles` value (`BTreeMap<path, bytes>`). The directory reader, the bundle reader and the browser workbench each produce one, so a pack is parsed in the same way in every form.

## The manifest

`pack.toml` is `manifest::PackManifest`. Unknown keys are an error, so a typo is reported.

| Key | Type | Required | Meaning |
|---|---|---|---|
| `id` | string | yes | Machine id, `[a-z0-9_-]`, at most 48 characters, starting with a letter or digit. Namespaces every content id in the pack. |
| `name` | string | yes | Display name. |
| `short_name` | string | no | A label for narrow places (the launcher's Mods button): one line of at most 24 characters; unset, those places show `name`. Schema 3. |
| `version` | string | yes | Semantic version, `MAJOR.MINOR.PATCH[-pre][+build]`. |
| `authors` | string list | no | Who made it. |
| `description` | string | no | What the pack adds. |
| `schema` | integer | no | Pack-format version the pack is written against; defaults to the current one. |
| `disc` | string | no | The disc the coordinates point into; defaults to `SCUS-94254`, the only value accepted. |
| `license` | string | no | Licence for the pack's own content: an SPDX expression or free text. |
| `homepage` | string | no | Where the pack is published, an `http(s)` URL. |
| `tags` | string list | no | Discovery tags, pack-id syntax. |
| `requires` | string list | no | Packs that must be loaded alongside this one: `id`, or `id@range` ([dependencies](#dependencies)). |
| `conflicts` | string list | no | Packs that must not be, in the same form; a range limits the conflict to those versions. |
| `cover` | string | no | The cover image: a PNG under `assets/`, written from the pack root (`assets/cover.png`). Schema 2. |
| `min_engine` | string | no | The oldest engine version the pack runs on, semver. Schema 2. |

A minimal manifest:

```toml
id = "tower"
name = "The Tower"
version = "0.1.0"
```

## Versions and compatibility

Three versions are compared when a pack loads: the pack's own `version`, the **pack format** it is written in (`schema`), and the **engine** reading it (`manifest::ENGINE_VERSION`, the workspace version every engine crate shares).

| Gate | Passes when | Refusal |
|---|---|---|
| Pack format | `schema` is in `MIN_SCHEMA_VERSION..=SCHEMA_VERSION` (`1..=3`) | "written in pack format N, newer than this engine reads ... update the engine" |
| Engine | `min_engine` is absent, or not newer than `ENGINE_VERSION` | "needs engine X or newer; this engine is Y" |

`ExpansionPack::from_files` runs both version checks first, on a lenient read of `pack.toml` (`manifest::ManifestPeek`), before the strict parse. A pack from a newer format may have keys this build does not know, and `deny_unknown_fields` would otherwise report the first of them as a typo. With the version check first, the error gives the real reason. Since every reader parses through `from_files` - the native `--expansion`, the launcher, the play page, the workbench - every host refuses the same way. Old packs keep loading: schemas 2 (`cover`, `min_engine`) and 3 (`short_name`) only added optional keys, so an older pack is a valid newer one with them absent. The validator warns when a manifest uses a key newer than its `schema`, because an older engine would reject it.

### Dependencies

A `requires` or `conflicts` entry is a pack id, optionally followed by `@` and a version range (`manifest::PackDep`). A range is one or more comparators, all of which must be true, separated by commas or spaces (`version::VersionReq`). The operators are cargo's:

| Entry | Matches |
|---|---|
| `base` | any version of `base` |
| `base@1.2.3`, `base@^1.2.3` | `>=1.2.3, <2.0.0`; below `1.0.0` the caret keeps the leftmost non-zero part fixed (`^0.2.3` is `<0.3.0`) |
| `base@~1.2.3` | `>=1.2.3, <1.3.0` |
| `base@=1.2`, `base@1.2.*` | any `1.2.x` |
| `base@>=1.2 <2` | both bounds; a missing part reads as the whole range of it |

A pre-release (`2.0.0-rc.1`) satisfies a range only when a comparator names a pre-release of the same `MAJOR.MINOR.PATCH`. Content ids of another pack (`base:thing`) resolve against the id part of the entry. `manifest::check_dependencies` checks a manifest against a list of installed `(id, version)` pairs and names each missing pack, out-of-range version and installed conflict.

The play page's pack library runs that check on every installed pack against the rest of the library (`LegaiaRuntime::expansion_library_check`) and lists, under each pack, an unmet requirement (missing, or the wrong version installed) and a conflict with an installed pack, and marks a conflict with the active pack.

### One active pack

The runtime activates **one pack**: `World::activate_expansion` replaces the active one, and every part of the runtime (the compiled battle tables, the formation and item slots, the arts bank, the audio track table, the map slot, the save block) uses that pack. To play several packs at once, the engine combines them into one pack before activation: `stack::compose` takes the members' file trees, orders them, merges them into one tree, and the parser, validator and activation read that tree like any pack. One pack is passed through unchanged. Every host composes the same way: `play-window` with `--expansion` given more than once, the launcher's Mods page (which passes the set that way), and the play page's library (`LegaiaRuntime::expansion_set_check` / `expansion_set_bundle`).

Load order is the `requires` graph's topological order; where that leaves a choice, the player's order is used. A requirement missing from the set or at the wrong version, a cycle, or a `conflicts` entry naming another member refuses the set before anything activates, each reason named.

| What two packs both carry | Result |
|---|---|
| A content id (a table under a section key: `[lines.x]`, `[sounds.x]`), an array entry with the same `id`, a map file, an asset with other bytes | The set is refused, with both packs and the id in the message, unless the later pack `requires` the earlier; then the later one is used, with a warning |
| A setting (a value, or a section table of values such as `[xp_curve]`) | The setting of the later pack in load order is used in full, with a warning that names the pack it overrides |
| Arrays of tables (`[[cards]]`, `[[rewards]]`) | All are kept, in load order |
| A party override (`party.toml`) | One per set: the last pack in load order that has one supplies it, and each one not used is reported (*only one party applies: b's party.toml replaces a's*) |

After the merge, the members share one namespace, so a reference qualified with a member's id (`base:thing`, or a pack's own `sample:thing`) is rewritten to the bare id and resolves. The merged manifest is the first pack's in load order, with the members' names joined and their authors; its `requires` and `conflicts` are cleared, having been checked. A save made with a set therefore keeps its pack progress in the first pack's `LXP1` block.

The merged tree also contains `stack.toml`, the members in load order (`[[members]]`, `id` and `version`), and a block saved under any member's id is accepted for the set: the packs can be reordered between saving and loading. `compose` ignores a `stack.toml` that is part of a pack. A set's allocated id spaces (formations and tracks from `0xE000`, queue bytes from `0x33`) are numbered once, for the merged pack.

### Clashes by target

Two packs can change the same game data under ids of their own, and the merge by id keeps both. After merging, `compose` therefore compares the members' changes by their target, not the id (`stack::Clash`, in the report's `clashes` as well as its errors or warnings):

| Target | Key | When the later pack `requires` the earlier |
|---|---|---|
| `battle.toml` `[[encounters]]` | The `scene` (a retail scene or a pack table name) | The later override replaces the earlier one in the merged tree |
| `arts.toml` art | The character and its arrows (`L R U` and `LRU` are one input) | The set is refused: the arts bank matches one art per input |
| A map's `[[entrances]]` | The retail scene, the rectangles overlapping | Both kept, with a warning: the engine takes the first map in id order on the shared tiles |

If neither of the two packs requires the other, the set is refused, with the target and both packs' entries in the message (*a (battle.toml [[encounters]]) and b (battle.toml [[encounters]]) both change the encounters of scene "town01"*). Two arts with the same id are the by-id merge's, as are two copies of one map file. The launcher's Mods page and the play page's library show each clash on the packs it involves, and `legaia-mod validate --with <pack>` checks a project beside the packs it is meant to play with.

Additions that do not replace retail data are all kept: quests given by the same retail NPC, card rewards on the same retail monster, spells built on the same base cast.

### Per-pack state (design, not built)

A set saves as one pack: its progress is the first member's `LXP1` block, and its allocated ids are numbered over the merged tree. So if a save made with `base + addon` is loaded with `base` alone, the add-on's flags and quests are treated as `base`'s, turning off the first member makes the whole block dormant, and adding a member can renumber another's formations. The rest of the layering design solves this in three steps, each useful without the others:

1. Ownership: `compose` already knows which member set each merged path (its `owners` map). It writes that into `stack.toml`, beside the member list there now: per content kind, the owning member of each id. The xref model (`xref`) gives pack flags and counters, which have no definition, an owner too: the first member in load order that writes them.
2. Per-pack progress: `quest_save` writes one `LXP1` block per member instead of one per set, each holding the quests, flags, counters, challenge records and tail records its member owns, under that member's id and version. The save layer's `LGXD` holds the list. On load each member restores its own block by id, in any order; the block of a member not in the set stays dormant, as a single pack's does today, and a new member starts fresh. A set save read by a build without per-member blocks sees the first block as today's single block.
3. Per-pack id spaces: the numeric spaces (formations and pack tracks from `0xE000`, queue bytes from `0x33`) are allocated member by member in load order, each member's run starting where the previous one ended rounded up to a fixed stride, so adding a member at the end never renumbers the ones before it. Saves keep string keys, so the numbering is a runtime matter (logs, replays, netplay rooms that must agree), and both peers of a room compose the same set in the same order.

The smallest useful slice is step 1 with the member list written into the save block as a tail record (`6 = set members`, `u16` count then `str` id and `str` version each), so a loaded save can name the set it was made with and say which member is missing, before any progress is split.

## Content ids and namespacing

Content a section defines (a monster, a quest, a card, a map) has a local id: `[a-z0-9_]`, at most 48 characters, unique within its kind across the whole pack. The pack id is its namespace, so `tower_king` in pack `sample` is `sample:tower_king` to the engine and to other packs.

A reference to pack content takes one of three forms:

- `tower_king` or `sample:tower_king` (the pack's own id): must be defined somewhere in this pack.
- `other:thing`: content of pack `other`, which must be listed in `requires`. It is resolved by the engine once that pack is loaded, not by the validator.

A `:` in a definition is an error.

## Disc references

`refs::DiscRef` is the only way a pack names disc content. It is a TOML inline table tagged by `kind`:

```toml
boss_model = { kind = "monster", id = 77 }
arena      = { kind = "scene", name = "town01" }
mesh       = { kind = "tmd", prot = 874, index = 3 }
```

| `kind` | Fields | Coordinate space | Range checked without a disc |
|---|---|---|---|
| `monster` | `id` | 1-based monster record id in the PROT 867 archive ([battle.md](../subsystems/battle.md)) | `1..=186` |
| `scene` | `name` | CDNAME scene name ([scene-names.md](../reference/scene-names.md)) | `[a-z0-9_]`, at most 32 characters |
| `tmd` | `prot`, `index` | PROT extraction index ([prot.md](prot.md)), `index`th TMD object | `prot` in `0..=1232` |
| `tim` | `prot`, `index` | PROT extraction index, `index`th TIM in its pack | `prot` in `0..=1232` |
| `item` | `id` | Retail item id ([item-table.md](item-table.md)); a pack item is named by its key instead ([items](expansion-pack-items.md#item-references)) | the `u8` range |
| `bgm` | `id` | Sound-test id ([music-tracks.md](../reference/music-tracks.md)) | `0..=80` |
| `npc` | `scene`, `index` | A retail NPC placement: the scene's MAN partition-1 record `index` ([maps](expansion-pack-maps.md#npcs)) | scene-name syntax; `index` not `0` (the scene controller) |

PROT numbers are **extraction** indices, the `NNNN` in `extracted/PROT/NNNN_*.BIN`, not raw TOC indices ([cdname.md](cdname.md#numbering-space)).

Checking happens in two halves. `DiscRef::check_range` needs no disc and rejects a coordinate no NA disc can satisfy. The engine implements `refs::DiscResolver`: `resolve(&DiscRef) -> Result<(), String>` over the player's disc (does entry 874 hold a TMD with an object 3), and `validate::validate_with` runs every coordinate a section recorded through it.

## Sections

Each content section is a TOML file whose type lives in its own module of `legaia_expansion_format`. Every key in a section is optional (`#[serde(default)]`), so a pack writes only what it uses. The subsections below summarise each one; the battle, quest and map sections have pages of their own.

| File | Type | Module |
|---|---|---|
| `battle.toml` | `BattleSection` | `battle` |
| `progression.toml` | `ProgressionSection` | `progression` |
| `quests.toml` | `QuestSection` | `quest` |
| `dialog.toml` | `DialogSection` | `dialog` |
| `cards.toml` | `CardSection` | `cards` |
| `cutscenes.toml` | `CutsceneSection` | `cutscene` |
| `modes.toml` | `ModeSection` | `modes` |
| `items.toml` | `ItemSection` | `items` |
| `audio.toml` | `AudioSection` | `audio` |
| `arts.toml` | `ArtSection` | `arts` |
| `spells.toml` | `SpellSection` | `spells` |
| `party.toml` | `PartySection` | `party` |
| `maps/<id>.toml` | `MapDef` | `map` |

### battle.toml

Monsters derived from a retail record (set or scaled stats, drop, steal, element, spells), formations of up to four monsters, per-scene encounter overrides and named bosses. Formations compile to engine ids from `0xE000`; a once-only boss's victory is recorded in the save's expansion block. Declares `monster`, `formation` and `boss` ids. Reference: [`expansion-pack-battle.md`](expansion-pack-battle.md).

### progression.toml

The XP curve (retail, scaled, banded or explicit), EXP and gold multipliers, enemy level scaling and level-up item rewards. Declares no ids. Reference: [`expansion-pack-battle.md`](expansion-pack-battle.md).

### quests.toml

Quests (giver, prerequisites keyed to retail system flags, party level and other quests, ordered or unordered objectives, rewards, repeat rules, a battle or boss started on the quest's start) and challenges (rule sets over one battle with a score). Declares `quest` and `challenge` ids; references `quest`, `line`, `formation` and `boss`. Reference: [`expansion-pack-quests.md`](expansion-pack-quests.md).

### dialog.toml

Dialogue lines in the translation markup, as rows and pages, with two- to four-option menus that set pack flags, chain a line or start a fight. Every line is compiled at validation, so text with no glyph is an error. Declares `line` ids; references `line`, `formation` and `boss`. Reference: [`expansion-pack-quests.md`](expansion-pack-quests.md#dialogtoml).

### cutscenes.toml

Scripted scenes: step lists (walks, turns, clips, camera moves, fades, lines with branches on the option picked, flags, items, a closing fight) on a main track and named tracks beside it, run by the engine's own sequencer. A map trigger, a map's arrival list, a pack NPC or a quest's start or completion plays one; Start skips one already seen. Declares `cutscene` ids; references `line`, `formation`, `boss`, `quest` and `map`. Reference: [`expansion-pack-cutscenes.md`](expansion-pack-cutscenes.md).

### cards.toml

This file defines trading cards, the boosters that contain them, the dealers that sell them and the rules that give them to the player. Card, booster and dealer ids belong to this section only (cards keep hyphenated ids such as `mist-wisp`, because save files use them), so the section checks them and does not declare pack-wide ids; it references `formation` and `boss`, and records each card's art and each monster reward source as a disc coordinate.

| Key | Meaning |
|---|---|
| `[[cards]]` | `id`, `name`, `flavor`, `rarity` (`common` / `uncommon` / `rare` / `legendary`), optional `element`, `sides = [top, right, bottom, left]` (each `1..=10`), `art` (a `DiscRef`; a monster is drawn as the card's portrait), optional `sell` (gold) |
| `[sell_prices]` | Gold per sold card by rarity; a card's own `sell` overrides; omitted, a built-in table |
| `starter` | Card ids given once, the first time the collection opens, as a first duel deck |
| `[[boosters]]` | `id`, `name`, `cards_per_pack`, `pool` (card ids; empty = every card), `weights` by rarity, `guaranteed` (the last slot's minimum rarity), `price` (a booster with no price is never sold) |
| `[[dealers]]` | `id`, `name`, `stock` (booster ids; empty = every priced booster), `buys_cards` (default true), `sell_percent` of a card's sell value (default 100) |
| `[[rewards]]` | `source`, then `booster` and / or `card`, `chance_percent` (default 100) and `count` (rolls, default 1) |

A reward `source` is one of:

| Source | Rolls when |
|---|---|
| `{ kind = "monster", id = N }` | Retail monster `N` was in a won fight. The rule is rolled once for each such monster, in any fight while the pack is active, including retail fights. A pack monster fights on its retail base, so its base id is the key |
| `{ kind = "formation", id = F }` | The pack formation `F` was won |
| `{ kind = "boss", id = B }` | The pack boss `B` was beaten |
| `{ kind = "mode", id = M }` | The player won mode instance `M` (`modes.toml`) |

The validator rejects a repeated or empty id, a side outside `1..=10`, a booster pool, starter, reward or dealer stock with a card or booster that does not exist, a booster whose weights are all zero, a reward with neither a booster nor a card, a chance over 100 and a mode source no `modes.toml` instance has; it warns on a dealer stocking an unpriced booster and on a dealer paying over the sell value. The runtime is in [`expansion-modes.md`](../subsystems/expansion-modes.md#trading-cards).

### modes.toml

Instances of the port's own game modes: a pack sets the numbers and the layout, and the rules are in `legaia_engine_modes` ([`expansion-modes.md`](../subsystems/expansion-modes.md)). Each instance has an `id` (used by a `cards.toml` reward source of `kind = "mode"`), a display `name` and, where the mode is staged somewhere, an optional `location` (`DiscRef`).

| Table | Keys (defaults) |
|---|---|
| `[[poker]]` | `seats` (4, `2..=6` with the player), `buy_in` (1000), `small_blind` (10), `big_blind` (20), `currency` (`gold` / `coins`), `chip_value` (1), `ai_tier` (`novice` / `regular` / `expert`), `max_hands`, `blind_double_every` |
| `[[card_duels]]` | `deck` (the opponent's five `cards.toml` ids), `ai_tier`, `elemental_cells`, `chain`, `stakes`, `win_booster`, `map`, `spawn`, `[card_duels.table]` |
| `[[golf]]` | `[[golf.holes]]`, each `par` (3), `rows` (tile strings), `heights` (digit strings of the same shape), `max_strokes` (0 = `par + 5`); `rivals` (the other golfers' names); `ai_tier` (`regular`, a round alone's one rival) |
| `[[races]]` | `course` (`circuit` / `sprint`), `laps` (3, circuits), `points` (centerline, world units), `half_width` (64), `boost_segments`, `pickups`, `racers` (4), `ai_tier`, `rivals` (the AI racers' names in seat order; stock names past the list) |
| `[[prop_hunt]]` | `props` (`id`, `mesh`, `radius`), `decoys` (`prop`, `x`, `y`), `bounds`, `blockers`, `rounds` (3), `hunters` (1), `players` (4), `hide_frames`, `round_frames`, `hunter_health` (100), `miss_penalty` (10), `ai_tier`, `rivals` (names) |
| `[[party_nights]]` | `order` (`fixed` / `shuffle`), `points` ([10, 6, 4, 2]), `last_place_picks` (false), `double_final` (true), `players` (4, a night alone's seats), `rivals` (names), `ai_tier`, `podium`, `[[party_nights.rounds]]`, `[[party_nights.prizes]]` |
| `podium` | `map` (a pack map), `tile` (the first-place block), `facing` (compass sector), `bodies` (map NPCs that play the rivals, in rival order): where a night played alone ends, in the world ([expansion-modes.md](../subsystems/expansion-modes.md#the-podium-in-the-world)) |
| `[[party_nights.rounds]]` | `mode` (an instance id), `name`, `hands`, `stack` (poker), `holes` (golf, 1-based), `laps` (race), `rounds` (prop hunt), `double`, `wager` (0..=50 percent) |
| `[[party_nights.prizes]]` | `place` (1-based), `gold`, `coins`, `boosters`, `cards` |

A golf hole's tile legend is one character per tile: `.` fairway, `,` rough, `s` sand, `w` water, `#` wall, space out of bounds, `T` tee, `O` cup, and `^` `v` `<` `>` fairway sloping downhill that way.

The validator checks the party nights (ids, that each round has a valid instance and only the settings for its kind, hole numbers, wager range, the prizes' boosters and cards), the duel tables (the `map` exists, the `tile` is on it, the `facing` is a compass sector, every NPC seated is one of the map's) and the races (below). It does not check the rest of the section; the rules of a night are in [expansion-modes.md](../subsystems/expansion-modes.md#party-night). An instance is built when it is entered (`legaia_engine_modes::active`): an instance with unusable data (a hole with no tee, a duel deck with an unknown card) is refused at that point, and the mode picker shows the reason as its last entry error.

A golf course or a race may have a `map`, and is then played in the 3D field scene of that pack map; a race may instead have a kingdom overworld (`scene`) and run across it ([in-world golf and racing](../subsystems/expansion-modes.md#in-world-golf-and-racing)):

| Key | On | Meaning |
|---|---|---|
| `map` | `[[golf]]`, `[[races]]` | The id of the map (the `<id>` in `maps/<id>.toml`) on which the instance is played |
| `spawn` | `[[golf]]`, `[[races]]` | The map spawn at which the host enters; the map's first when empty |
| `surfaces` | `[[golf]]` | Map legend character -> `fairway`, `rough`, `sand`, `water`, `wall` or `out` |
| `tee`, `cup` | `[[golf.holes]]` | Map tiles `[column, row]` of the tee and the cup; both required on a map course |
| `area` | `[[golf.holes]]` | Inclusive map-tile rectangle `[col0, row0, col1, row1]` of the hole; the whole map when left out |
| `scene` | `[[races]]` | A kingdom overworld (`map01`, `map02`, `map03`) for the race; cannot be used together with `map` |
| `waypoints` | `[[races]]` | The centerline as map tiles (on an overworld, its 128-unit tiles), in driving order. A circuit returns to the first tile. Replaces `points` |
| `bodies` | `[[golf]]`, `[[races]]` | Map NPC ids (`[[npcs]]` of the map) that play the other seats, in seat order with the player's skipped |

#### Courses and power-ups

A race's `course` is a `circuit`, a closed loop run for `laps`, or a `sprint`, run once from the first point to the last; every point is a checkpoint, which the racers pass in order, and a sprint's last is its finish line. `pickups` are the power-ups on and beside the course ([racing](../subsystems/expansion-modes.md#power-ups)):

| Key (default) | Meaning |
|---|---|
| `kind` (`boost`) | `boost`, `hop`, `shield` or `slow` |
| `at` | Its position: a tile `[column, row]` (its centre) on a map or overworld race, world units on a board race |
| `respawn` (0 = 600) | Frames until it appears again after it is taken |

```toml
[[races]]
id = "drake-dash"
scene = "map01"
course = "sprint"
half_width = 70
waypoints = [[91, 20], [94, 28], [98, 31], [92, 36], [70, 40]]
pickups = [{ kind = "hop", at = [96, 30] }, { kind = "boost", at = [80, 37] }]
```

The validator checks each race: `map` and `scene` are not both set, a `scene` is a kingdom overworld, a circuit has at least three points and a sprint two, no two consecutive points coincide, `half_width` is at least 20, `racers` is `1..=8`, every boost segment exists, and every waypoint and pickup is on its map. It warns on `points` given beside `waypoints`, `bodies` on an overworld race (it has no map NPCs; its rivals are drawn with placeholder models), a pickup farther from the course than a hop can reach (twice the half-width), and a party round's `laps` on a sprint.

A Grid Duel may have a pack map and a table on it, and is then played on a board on that table in the 3D field scene ([Grid Duel at a table](../subsystems/expansion-modes.md#grid-duel-at-a-table)). `map` and `spawn` work as above; `[card_duels.table]` places the table:

| Key (default) | Meaning |
|---|---|
| `tile` | Map tile `[column, row]` at the centre of the board |
| `offset` (`[0, 0, 0]`) | World units from the tile centre, `[x, y, z]`, y up; `y` raises the whole table |
| `facing` (0) | Compass sector `0..8` (as for an NPC's facing) in which the player looks across the board |
| `height` (64) | The table top above the floor, world units |
| `board` (132) | The board's width, world units; its depth is 1.36 times that |
| `seat_distance` (120) | Each seat's distance from the board's centre; with `draw_table` it is increased if necessary (`DuelTableFrame::from_duel`), so that no character stands inside the drawn table |
| `draw_table` (true) | Draw the built-in wooden table under the board; set it to off when a prop of the map is the table |
| `hide` (`[]`) | Prop ids of the map (`[[props]] id`) that are hidden during the duel, for example a decorative table that the built-in one replaces ([Hidden props](../subsystems/expansion-modes.md#hidden-props)) |
| `opponent` | `{ npc, name, think, cheer, slump, sit }`: the map NPC across the board, its name in the banners and on the results card, and the clips it plays while thinking, on a win or a big capture, and on a loss; with `sit` it sits in a chair at its seat ([Seated NPCs](#seated-npcs)) |
| `spectators` | The same keys, for NPCs that watch from their own positions. Each turns to the board, cheers when the player does well and slumps when the player does badly. A spectator never sits |
| `chair_height` (34) | The height of a seated NPC's chair seat, world units above the floor |
| `surface` | `{ tpage, clut, uv = [u, v, w, h] }`: a texture in the base scene's VRAM for the board's cells, used instead of the built-in felt |
| `sfx` | `{ deal, place, flip, win, lose }`: sounds, each a retail cue (`{ kind = "sfx", id = N }`) or a pack sound (`{ kind = "sound", id = "..." }`); menu cues by default |

A poker table has a map and a table in the same way (`map`, `spawn`, `[poker.table]`):

| Key (default) | Meaning |
|---|---|
| `tile`, `offset`, `facing`, `height` (64), `draw_table` (true), `hide`, `surface`, `sfx` | As for a duel table; `sfx` plays `deal` per card, `place` for chips pushed out, `flip` per board card, `win` / `lose` for a pot |
| `radius` (130) | The felt's half depth toward the player, world units; its half width is 1.35 times that |
| `players` | The other seats' NPCs, `{ npc, name, think, cheer, slump, fold, all_in, sit }`, in seat order with the player's seat skipped; a seat with none stays empty |
| `chair_height` (34) | As for a duel table |
| `spectators` | NPCs watching from their tiles; they cheer when the player wins a pot |

#### Seated NPCs

A table NPC with `sit` sits down: a wooden chair is drawn at its seat (seat, legs, a back on the side away from the table, in the table's wood) and the NPC plays the `sit` clip in place of its idle while the game is seated, back to its own clip and tile when the seat closes. The chair is part of the stage, like the built-in table, so it needs no prop on the map and stands only while someone sits on it. `sit` is a clip id of the NPC's retail placement (the `clip` numbering) that the [posture table](expansion-pack-maps.md#npc-clip-postures) lists as `seated`; the validator warns on any other, and on `sit` given to a spectator.

A reaction clip still plays over `sit`, so a seated NPC's `think` / `cheer` / `slump` / `fold` / `all_in` should be seated clips too, or left out; a standing NPC's should be standing clips. The validator warns about a reaction clip that the posture table lists with the other pose (or as a walk), and about one that the NPC's model does not play. The posture table cannot see a clip that flings the limbs while keeping the head, so a reaction is picked from the table's close-up: the duel's reaction shot frames the opponent at the end. The party leader stands at the player's side: the party's field bank has no seated clip, and no scene bank that a pack map can use has one for the party's rig.

A table prop of the map should not be standable (`top`): the board is `height` above the floor height that the sampler returns at the table's centre. Sample: the `duel_table` test pack, `crates/engine-modes/tests/fixtures/duel_table/`.

A map hole needs no `rows`: its walls, void and heights are the map's tiles. A legend character missing from `surfaces` has the surface given by its style's `label` (rough; sand or bunker; water or pond; lava, chasm or pit as out of bounds), or else is fairway. A map race's `half_width` is in race units, two field world units each. Sample: the `links` test pack, `crates/engine-modes/tests/fixtures/links/`.

### items.toml

New consumables and equipment beside the retail item id space, equipment sets with tiered bonuses, and the pack's shops. A consumable runs one of the retail item handlers; equipped gear changes the battle stats like retail gear; a drop, steal, reward or shop row uses a retail id or a pack item key. Declares `item`, `item_set` and `shop` ids. Reference: [`expansion-pack-items.md`](expansion-pack-items.md).

### audio.toml

The pack's own music tracks and sounds (WAV / Ogg Vorbis under `assets/`, with loop points and normalisation) and its music picks: the battle and boss themes of its fights, victory music, the music of each game mode. A map's `[audio]` table adds its music, music zones and positional ambient sources. Declares `track` and `sound` ids. Reference: [`expansion-pack-audio.md`](expansion-pack-audio.md).

### arts.toml and spells.toml

New Tactical Arts, played with the hero's own retail art clips and the pack's power bytes, damage percent, element and added status effect; chains that end a turn's arts in a pack finisher; and new Seru magic that is cast like a retail Seru spell with the pack's MP, power, element, targets and added status effect, learned by capturing a pack monster. Declare `art`, `art_chain` and `spell` ids. Reference: [`expansion-pack-arts.md`](expansion-pack-arts.md).

### party.toml

Who the party is: each slot names a hero (`vahn`, `noa`, `gala`) and the monster record whose model the hero `wears`, by coordinate, with an optional new-game `name` (at most 9 characters). `moves` (`hybrid`, the default, or `delilas`) and `che_hammer` set how many of the worn model's arts the hero gets. Declares no ids.

```toml
moves = "hybrid"

[[slots]]
hero = "vahn"
wears = { kind = "monster", id = 162 }   # Gi Delilas
name = "Gi"
# ... a slot each for noa and gala
```

The transform behind it is the play-as-Delilas swap ([`randomizer-delilas.md`](../tooling/randomizer-delilas.md#delilas-party-swap)), measured on the three siblings' rigs, so the validator takes only monsters 162 (Gi), 163 (Che) and 164 (Lu), each worn once, and a slot for each of the three heroes; anything else is an error. 

`arts_voice` (`original`, the default, `adjusted` or `removed`) selects the voices for the arts shouts, as the patcher's `--delilas-arts-voice` does.

The section works at **boot**, through `legaia_engine_session::party_override`, and nothing is written to the player's disc:

- Native (`NativeSession::open_disc_with_party`): the swap runs over the whole disc image in memory, every pass included, so the result is the patcher's `--delilas-party` down to the XA voice banks: the XA files the pass rewrote (the grunt, bark and fanfare banks the sibling voices fill) come back as an overlay the audio staging reads in place of the disc's. The result is cached under the data directory (`party-cache/`, keyed by a hash of the whole disc image, the section and the engine version, the two newest kept), so only the first boot with a disc and party is slow.
  A cached boot is found without reading the image: a fast key over the image's path, size and modification time maps to the full key (`PartyCache::get_or_apply_path`), and one boot in `FULL_CHECK_EVERY` (16), as well as any boot whose image the fast key does not know, reads and hashes the image again.
- Browser (the play page): the swap runs over a disc assembled from the three files the page holds (`PROT.DAT`, `SCUS_942.54`, `CDNAME.TXT`) and skips the XA passes. Every PROT edit lands; the XA banks stay as on the disc. The swap is a module of its own (`legaia-web-party`, `site/wasm/party/`) that the play bundle does not link: the pack's first load answers `party_needed`, the page fetches the module, runs the swap over the runtime's boot files and hands them back (`install_party_files`), and loads the pack again. The session re-installs over the rewritten files, the game in progress ends as with a new disc, and the load's warnings say so.

Every PROT edit of the swap lands on both: battle and field models, the duel monsters wearing the heroes, victory poses and clips, the SPU grunts, the signature art and its cast route, the save portraits, the sibling-name dialogue, the new-game names. A loaded save keeps the names stored in it.

A pack library shows the party before boot: `share::PackSummary::party` (`PartySection::summary`) carries a one-line `Plays as Gi (Vahn), ...`, each hero with what they wear, and `applies_at_boot`.

### maps/&lt;id&gt;.toml

One custom map per file, with the file name (without `.toml`) as its id: a tile grid with walls and floor tiers laid over a retail base scene, props, NPCs borrowed from retail placements, spawns, exits, trigger and encounter zones, and the entrances that lead into the map from the retail game. Declares `map` ids and the pack-wide NPC ids; references `formation`, `boss`, `line`, `quest`, the `items.toml` shops and the `cards.toml` dealers. Reference: [`expansion-pack-maps.md`](expansion-pack-maps.md).

## The `.lxpack` bundle

The shareable form of a pack is one file: `bundle::write_bundle` archives a `PackFiles` tree and `bundle::read_bundle` restores it. The bundle adds no metadata (the manifest is `pack.toml`, one of the files) and no timestamps, so the same tree always gives the same bytes. All integers are little-endian.

| Offset | Size | Field |
|---|---|---|
| `0x00` | 8 | Magic `LXPACK\x1A\n` (`4C 58 50 41 43 4B 1A 0A`) |
| `0x08` | 2 | Bundle format version, `1` |
| `0x0A` | 2 | Flags, `0` |
| `0x0C` | 4 | Entry count |
| `0x10` | | Entry table, then data, then trailer |

Each entry-table record, in path-byte order with no duplicates:

| Offset | Size | Field |
|---|---|---|
| `+0x00` | 2 | Path length in bytes |
| `+0x02` | 1 | Method: `0` stored, `1` raw DEFLATE (RFC 1951) |
| `+0x03` | 1 | Reserved, `0` |
| `+0x04` | 4 | Raw (decompressed) length |
| `+0x08` | 4 | Stored length |
| `+0x0C` | 32 | SHA-256 of the raw bytes |
| `+0x2C` | path length | Path, UTF-8 |

The data region follows the table: each entry's stored bytes back to back in table order, with no padding. The file ends with a 32-byte SHA-256 of every byte before it.

The writer deflates an entry only when that makes it smaller. The reader checks the magic, the file size against `MAX_BUNDLE_LEN`, the version (before the checksum, so a bundle from a newer writer says so whatever else changed), the flags and the trailer before trusting the table, refuses unsorted or duplicate paths, unknown methods, a stored entry whose lengths differ and trailing bytes, inflates each entry to exactly its declared length, and checks each entry's digest.

A path must be relative, `/`-separated, at most 255 bytes, with no empty, `.` or `..` component and none of `\`, `:` or NUL, so that an unpacked bundle stays inside its output directory on every host. Limits: 16384 entries, 64 MiB per entry and 512 MiB in total once decompressed.

Every error contains a `bundle::BundleErrorKind` - `not_a_bundle`, `corrupt`, `unsupported_version`, `too_large` or `bad_path` - so a reader can word it for a person rather than print the parser's message. `asset expansion bundle` writes only the files of the [layout](#layout), which is everything the loader reads, so a bundle unpacks to the editable tree, and an import and export in the workbench reproduces it byte for byte.

## Validation

`validate::validate_files` checks a raw tree (paths, layout, parse errors) and then the parsed pack; `validate::validate` checks a parsed pack alone. Both return every issue rather than stopping at the first. An issue has a severity, the file it is in, a dotted field path, and a message. An **error** stops the engine loading the pack and stops `asset expansion bundle`; a **warning** does not.

| Rule | Severity |
|---|---|
| `pack.toml` missing or unparsable, or any section or map unparsable | error |
| `id`, `version`, `tags`, `requires` or `conflicts` malformed; empty `name`; `short_name` empty, over 24 characters or more than one line | error |
| `schema` outside the formats this build reads; `disc` other than `SCUS-94254` | error |
| `min_engine` malformed or newer than this engine; a `requires` / `conflicts` entry or its range malformed | error |
| `cover` not a `.png` under `assets/`, absent from the pack, or over 1 MiB | error |
| A file anywhere named like a program, script or scriptable document ([trust](#sharing-and-trust)) | error |
| A pack in its own `requires` / `conflicts`, or one pack in both | error |
| Content id malformed, pack-qualified at its definition, or defined twice | error |
| Reference to undefined content, or to a pack not in `requires` | error |
| `DiscRef` out of range, or rejected by the supplied resolver | error |
| Any [no-disc-bytes](#the-no-disc-bytes-rule) violation | error |
| Empty `description`, `authors` or `license`; no `cover`; non-URL `homepage`; a repeated list entry; a manifest key newer than the manifest's `schema` | warning |
| A file outside the [layout](#layout) | warning |
| A [flow lint](#flow-lints): a pack flag or counter read and never written, or written and never read; a map, quest or challenge the player cannot reach; a quest prerequisite cycle; a card, booster or pack item nothing (reachable) grants | warning |

### Flow lints

The flow lints (`flow::lint`) run over the pack's reference model (`xref`): one walk over the pack's JSON form that records every place a pack id is defined, written, read or used, the nearest definition holding each place (the quest a reward is in, the map a trigger is on, the line a choice is in) and the gates on its way down. The model follows engine flags named after an id (`cutscene.<id>`, `map.<id>.<trigger>`) to that id, and is checked against every declaration and reference the section rules resolve.

Reachability starts at the maps with an entrance from a retail scene and the `auto_start` quests, and repeats until nothing changes: a place takes effect once its containing definition is reached and its conditions are met, and then reaches what it names; a `talk` event counts as talking to its NPC, so it offers that giver's quests. A condition is met once the quests and bosses it needs are reached and its flags are written by something reached. A condition that a flag is clear is met from the start.

The computation is optimistic (a reached quest is taken as completed, a reached boss as beaten), so what it reports unreachable is unreachable on every route. A booster with an empty pool grants every card. A flag or counter written and never read is one warning per id, at its first writer; one read and never written is a warning at each reader.

### Adding a section's checks

A section implements `validate::SectionRules`, whose two methods default to doing nothing. Validation calls `declare` on every section first, then `check` on every section, then resolves references, so a quest may refer to a boss from `battle.toml` in any section order. The `Checker` passed in knows which file is under check:

| `Checker` method | Use |
|---|---|
| `declare(kind, id, field)` | Pass 1: register a content id the section defines. |
| `reference(kind, id, field)` | Pass 2: refer to content of `kind`, resolved after both passes. |
| `disc_ref(field, &DiscRef)` | Pass 2: range-check a coordinate and queue it for the resolver. |
| `error` / `warning(field, msg)` | Report against the current file. |
| `pack()`, `qualified(id)` | Read the whole pack; form `pack:id`. |

Every section type is in the section list in `validate.rs`, and every one implements the trait in its own module: `battle`, `progression`, `quest`, `dialog`, `cards`, `cutscene`, `modes`, `items`, `audio`, `arts` and `spells`, with a map's rules in `map_rules`.

Three sections override `check` alone, because they declare no pack-wide ids: progression has no ids, and the card and mode sections keep ids of their own, which they check themselves. The mode section's `check` covers the party nights, the duel tables and the races; the rest of an instance is checked when it is built.

## The no-disc-bytes rule

Every file under `assets/` must pass all of these:

1. Its extension is one of `png`, `gltf`, `glb`, `ogg`, `wav`, `txt`, `md`, `toml` (any case).
2. Its bytes have that type's signature: the PNG header, `glTF` version 2, `OggS`, `RIFF....WAVE`, or valid UTF-8 text with no NUL (a `.gltf` must open with `{`).
3. Its bytes do not start like a disc format: TIM (`0x00000010`), Legaia TMD (`0x80000002`), Sony TMD (`0x00000041`), VAB (`pBAV`), SEQ (`pQES`), VAG (`VAGp`), a PS-X executable, a raw CD sector's sync pattern, or an ISO 9660 volume descriptor; and contain no PS-X EXE header or sector sync pattern anywhere.
4. It is at most 8 MiB, and all assets together at most 64 MiB.

Anywhere in the pack, a file named like a disc file is refused: `PROT.DAT`, `DMY.DAT`, `SCUS_942.54`, `SYSTEM.CNF`, `CDNAME.TXT`, a disc image (`.bin`, `.iso`, `.cue`, `.img`, `.ccd`, `.sub`, `.mdf`, `.mds`, `.chd`, `.ecm`, `.pbp`), streamed media (`.str`, `.xa`), or a retail format's extension (`.dat`, `.exe`, `.tim`, `.tmd`, `.vab`, `.vag`, `.seq`, `.lzs`, `.man`, `.mes`, `.anm`, `.mdt`, `.dpk`, `.spk`, `.pch`).

The rule exists because packs are made to be shared, and sharing the game's data is not allowed. With a coordinate, the engine reads the mesh, texture or cue from the player's own disc, and the pack can be posted publicly. The type allowlist catches most cases: an LZS stream, a DATA_FIELD chunk or a headerless table has no PNG or Ogg signature, so it fails rule 2 even though it has no magic number that rule 3 could detect. The checks prevent accidents. They cannot prove that a pack contains no game data, and text that a modder copies from the game is the modder's responsibility.

## Sharing and trust

A pack is downloaded from strangers and opened in a browser tab or beside a game, so its contents are **data only**. Nothing in a pack is ever executed or interpreted as code: the engine reads TOML into typed structures, decodes PNG, glTF, Ogg and WAV with its own decoders, and shows text as text. There is no scripting language in the format - a cutscene, a boss script or a quest uses a fixed set of steps that the engine's own code runs, within limits set by the validator - and no field contains a URL that the engine fetches; `homepage` is only shown.

`share::import_bundle` checks every shared `.lxpack`, in every reader (the workbench's Open and drop, the play page's library and its install, the launcher's check), in this order:

| Gate | Refuses | Kind |
|---|---|---|
| Bundle | Not an `.lxpack`; a newer bundle format; a file, entry or tree over its size limit; a bad checksum, length or table; a path that could leave the pack directory | `not_a_bundle`, `unsupported_version`, `too_large`, `corrupt`, `bad_path` |
| Trust (`validate::trust_issues`) | A disc file or disc format by name; a program, script or scriptable document (`.js`, `.html`, `.svg`, `.wasm`, `.exe`, `.sh`, `.py`, `.lua`, ...) anywhere in the tree; an asset outside the type allowlist, without its type's signature, containing disc bytes, or over the asset size limits | `unsafe` |
| Format | A newer pack format, or a newer engine than this one | `newer_format`, `older_format`, `newer_engine` |
| Parse | `pack.toml` or a section that does not parse | `unparsable` |

A pack that passes them is opened; ordinary validation errors (a reference to something undefined, a value out of range) are shown by the workbench and stop the engine from activating the pack. The play page also checks its own stored copy: every activation runs the checks and the validator on the bytes again.

The checks catch accidents and obvious attempts to disguise a file. They do not detect data hidden in a valid PNG or Ogg file, and they cannot tell whether pasted text came from the game. The author is responsible for a pack's content. The engine ensures that opening a pack only adds content to the game. The browser pages store packs only in the viewer's own IndexedDB and upload nothing.

## Save compatibility

The save's expansion block ([`expansion-pack-quests.md`](expansion-pack-quests.md)) records the pack version it was written under and names pack content by id. A save made with one version of a pack and loaded with another goes through `legaia_engine_expansion::save_compat::reconcile` whenever its progress is restored for the active pack: on a load with the pack active, or when the pack is activated after the load. Entries that the new version no longer has are treated like this:

| Saved entry | When the pack no longer defines it |
|---|---|
| Quest, challenge, once-only boss | Removed. A kept quest's objective progress is resized to its current objective count (new objectives start at zero). |
| Pack-map location | Removed; the game resumes in the map's base scene. |
| Card, booster set | Removed with all copies; the duel deck and seen marks keep the cards that remain. |
| Pack item held or worn, art, spell | Removed; a worn slot becomes empty (the retail record's byte under pack gear is already `0`). |
| Pack flags and counters | Kept: free-form names, not definitions. |

The load always succeeds, and missing entries get no substitute. The report (`CompatReport`) is logged line by line and shown as one message on both hosts (`Saved with sample 0.1.0: 3 saved entries are gone from the pack and were dropped`), and the play page's expansion status repeats it (`World::expansion_compat_report`). The next save writes the adjusted progress under the new version.

## Diff and changelog

`diff::diff_packs(old, new)` compares two versions of a pack through each file's TOML value, so it ignores comments, key order and layout. Within a file every top-level key that contains a table of entries (`monsters`) or an array of tables with an `id` (`quests`, `cards`) is a collection, its entries matched by key or id and reported added, removed or changed; a change lists each differing field as a dotted path with its old and new value. Other top-level keys are entries of the file's `settings`; each map file is an entry of `maps`, each asset of `assets` (by content), and the manifest one entry of its own.

`PackDiff::bump` gives the version step for the change according to semver: a removal is major (it can break saves and dependent packs; below `1.0.0` it bumps the minor), an addition minor, a change alone a patch, and the manifest's own fields do not count. `suggested_version` applies it to the old version, and `changelog` drafts a Markdown section (`## 0.2.0`, then Added / Changed / Removed lines naming each entry and its file) for the top of `CHANGELOG.md`. The workbench's Share panel and `asset expansion diff` both run it.

## Tooling

```bash
asset expansion info                                   # schema, bundle version, layout
asset expansion validate packs/sample [--strict]      # a directory or an .lxpack
asset expansion bundle packs/sample -o sample.lxpack # refuses a pack with errors
asset expansion unbundle sample.lxpack -o out/        # out/ must be empty or absent
asset expansion info sample.lxpack [--json]
asset expansion diff old.lxpack packs/sample [--changelog | --json]
legaia-engine packs [--dir DIR] [--json]                # the installed packs
legaia-engine play-window --expansion sample           # an installed pack, by id
```

`validate` exits non-zero on any error, and with `--strict` on any warning. None of these reads a disc. The native host's installed packs live in `packs/` under its data directory (`launcher::packs_dir`): `legaia-engine packs` lists each `.lxpack` and pack folder there with its version, authors, pack format and whether it plays, `--expansion` takes a pack id as well as a path, and the launcher's pack picker opens in that folder.

## See also

- [`packs/sample/`](../../packs/sample/README.md) - the sample pack.
- [Language packs](../tooling/translation/index.md) - the same coordinate-only rule for translated text.
- [Engine](../subsystems/engine.md) - the fidelity model packs sit inside: with no pack loaded, the engine is retail.
