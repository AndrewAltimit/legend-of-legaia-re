# Expansion pack: cutscenes

`cutscenes.toml` contains an expansion pack's scripted scenes. A scene can move the camera, make an NPC walk to the party, show a line or a choice, fade the screen, or start a fight. It is parsed by `legaia_expansion_format::cutscene`, run by the sequencer `legaia_engine_expansion::cutscene`, and wired to the `World` by `engine-core`'s `world::expansion_cutscene`. The camera and screen layer reach both play hosts through `legaia_engine_world_views::camera_view::pack_cutscene_view` and `legaia_engine_screens::screen_layers::expansion_cutscene_prims`.

Every hook is the identity with no pack active: no cutscene can start, nothing locks the player, and the camera, the screen layer and the save gates read as before.

<a id="why-a-step-list-not-field-vm-bytecode"></a>

## Step lists and field-VM bytecode

Retail's own cutscenes are field-VM records (MAN partition 2, [`cutscene.md`](../subsystems/cutscene.md#in-engine-3d-opening-the-five-scene-new-game-chain)): camera moves through op `0x45`, actor moves through op `0x23`, inline dialogue, flag ops. A pack could contain such bytecode and run it on the ported VM. Pack cutscenes use a list of named steps and their own small sequencer instead, for three reasons:

- A pack never writes a retail story flag. Field-VM bytecode can change the flag bank, the scene control block and every placement's script state directly. A step list has no op for any of them; its flags are pack flags ([`expansion-pack-quests.md`](expansion-pack-quests.md#ids-and-namespaces)), like those of a pack dialogue line.
- It can be checked as a whole. Every actor, line, label, track, flag, fight and tile in a cutscene is known before it runs, so the validator can refuse one with errors ([Validation](#validation)). Field-VM records reference placements by slot and branch by byte offset; a mistake shows up only when the record runs.
- It is written by hand and edited in the workbench. The name of a step says what it does (`move`, `say`, `camera`), and the workbench's step-list editor is a form for the same data.

Retail's own scenes still run from their bytecode. Pack cutscenes do not use it.

## `cutscenes.toml`

```toml
[cutscenes.tower_intro]
title = "The Tower Wakes"
map = "genesis_1f"
letterbox = true

[[cutscenes.tower_intro.steps]]
do = "camera"
focus = { tile = [7, 11] }
pitch = -14.0
zoom = 0.55

[[cutscenes.tower_intro.steps]]
do = "start_track"
track = "crane"

[[cutscenes.tower_intro.steps]]
do = "say"
line = "intro_hall"

[[cutscenes.tower_intro.tracks.crane.steps]]
do = "camera"
focus = { tile = [7, 1] }
zoom = 2.3
frames = 300
```

A step list can also be written inline, one step per line: `steps = [ { do = "wait", frames = 30 }, ... ]`. Both forms give the same result.

| Key | Meaning |
|---|---|
| `title` | Display title (workbench, logs). |
| `map` | The pack map it plays on. Tiles are then that map's local tiles, actors that map's NPCs, and the engine refuses to start it elsewhere. Without it, tiles are the running scene's field-grid tiles and the actors are the player and `retail:<slot>` placements. |
| `skippable` | `true` (default): Start skips it once it has been seen. |
| `lock_player` | `true` (default): the player cannot move from the first frame to the last. |
| `letterbox` | Cinematic bars slide in while it runs. |
| `steps` | The main track. The cutscene ends when it does. |
| `tracks.<name>.steps` | Named tracks that a `start_track` step runs in parallel with the main one. |

## Steps

Each step is a table whose `do` key gives its name. The [modding SDK](../guides/modding-sdk.md)'s event scripts have the same steps, one per line. Frames are display frames, 60 a second. A step that can take time (`move`, `camera`, `camera_reset`, `fade`) takes `wait = false` so that the next step starts at once.

| `do` | Fields | What it does |
|---|---|---|
| `wait` | `frames` | Waits. |
| `say` | `line`, `on_choice` | Shows a `dialog.toml` line and waits for it to close. `on_choice` gives a label for each option (`""` continues with the next step). |
| `move` | `actor`, `to` / `path`, `speed`, `run`, `clip`, `wait` | Walks an actor through the tiles in order. |
| `face` | `actor`, `facing` / `toward` | Turns an actor to a compass sector (`0..8`) or toward another actor. |
| `clip` | `actor`, `clip`, `frames` | Plays a clip; with `frames`, waits and puts the idle clip back. |
| `teleport` | `actor`, `tile`, `facing` | Puts an actor on a tile at once. |
| `show` / `hide` | `npc`, `tile` | Shows a pack NPC (optionally on a given tile) or hides it. |
| `camera` | `focus`, `yaw`, `pitch`, `zoom`, `frames`, `wait` | Moves the shot ([Camera](#camera)). |
| `camera_reset` | `frames`, `wait` | Eases back to the follow camera. |
| `shake` | `amplitude`, `frames` | Shakes the camera, with decreasing strength. |
| `fade` | `to` (`black` / `white` / `clear`), `frames`, `wait` | Fades the screen. |
| `flash` | `color`, `frames` | An additive flash that fades out. |
| `tint` | `color`, `frames`, `mode` (`add` / `subtract`) | Lays a colour over the frame; `[0, 0, 0]` clears it. |
| `banner` | `line` | A title in the place-name banner's balloon: the line's first page, rows joined. Does not wait. |
| `set_flag` / `clear_flag` | `flag` | A pack flag. |
| `counter` | `counter`, `add` | Adds to a pack counter. |
| `label` | `name` | A jump target. |
| `goto` | `label` | Jumps. |
| `branch` | `requires`, `counter`, `at_least`, `goto`, `otherwise` | Jumps when the condition is true (written like a quest prerequisite, with an additional counter test). |
| `start_track` / `join` | `track` | Starts a named track; waits for one to finish. |
| `lock` / `unlock` | - | Stops or frees the player during the cutscene. |
| `battle` / `boss` | `formation` / `boss` | Ends the cutscene on a `battle.toml` fight. |
| `warp` | `to`, `then` | Ends the cutscene and leaves like a map exit: `{ kind = "map", map, spawn }` or `{ kind = "retail", scene, tile, facing }` ([exits](expansion-pack-maps.md)); `then` plays a cutscene once the player has arrived. |
| `give_item` / `take_item` | `item`, `count` | A retail id or a pack item key ([item references](expansion-pack-items.md#item-references)). |
| `gold` | `amount` | Gives (or takes) gold. |
| `give_card` | `card` | A `cards.toml` card. |
| `start_quest` | `quest` | Starts a quest (its start line and fight follow as usual). |
| `sfx` | `id` | A sound effect from the static table ([`sfx-table.md`](sfx-table.md)). |
| `bgm` | `bgm` | Switches the music (`{ kind = "bgm", id = N }`). |
| `sound` | `sound` | A retail cue or a pack sound ([`expansion-pack-audio.md`](expansion-pack-audio.md)). |
| `music` | `music`, `fade` (30) | Cross-fades to a retail cue, a pack track or silence, which takes priority over the map's music zones (`World::expansion_set_music`). |
| `music_release` | - | Returns the music to the map and its zones. |
| `end` | - | Ends the cutscene. |

### Actors

An actor is `"player"` (the party leader the field draws), a pack NPC id of the cutscene's `map`, or `"retail:<slot>"` for a retail scene's placement. The player walks at normal walking speed (8 world units a frame, 12 with `run`) and plays its walk clip; an NPC walks each leg on the motion VM at its own glide speed.

A walk goes straight from stop to stop if no wall is in the way. If the line would cross a wall, the actor goes around it on the collision grid (an A* search over the grid's open 64-unit sub-cells, shortened to the fewest straight legs: `World::field_walk_path`), so naming a tile across the room walks the actor round the table. If there is no way around (the end is on a wall, or in a region that is not connected), the actor walks in a straight line, so the author can still set any route with `path`.

A pack NPC with a `present` condition ([`expansion-pack-maps.md`](expansion-pack-maps.md#npcs)) is not on the map until the condition is true; a `show` step shows it for the current visit. `hide` moves it to the off-map position that retail uses for hidden actors (`FIELD_OFFMAP_HIDE_XZ`). There it is not drawn, cannot be talked to and has no collision box, on both hosts.

### Camera

The camera steps change the view relative to the follow camera, so a cutscene with no camera steps looks like the field:

- `focus` replaces the follow focus: `{ tile = [c, r] }` a tile's centre, `{ actor = "id" }` an actor, followed while it moves.
- `yaw` and `pitch` are degrees added to the follow shot's yaw and pitch (positive pitch looks further down). A shot with a `yaw` is moved in to stay inside the map's walls and ceiling; without one the camera looks in over the map's open front. Quest and card messages wait until the cutscene ends.
- `zoom` scales the eye-space translation, so the camera moves back along its line of sight (`> 1` is further out).

A step moves the camera from the current pose to the new one over `frames` with a smoothstep curve (slow at both ends); `frames = 0` cuts. When the cutscene ends the shot is the follow camera's again.

### Choices and branches

A `say` waits until the box closes. When its line ends with a menu, the option the player chose selects a label from `on_choice`; the option's own effects (`set_flags`, `next`, a fight) apply as they do for any pack line, before the branch runs. `branch` uses the same conditions as a quest's prerequisites, so a cutscene can play differently after a boss is beaten.

## Hooks

| Hook | Where | Plays |
|---|---|---|
| `kind = "cutscene"` trigger | a map's `[[triggers]]` | when the player steps into the zone (`once` and `requires` as for any trigger). |
| `enter_cutscenes` | a map | on arrival: the first entry whose `requires` is met and which is unseen (or has `repeat = true`). A save resumed on the map plays none. |
| `cutscene` | a pack NPC | when the player talks to it, in place of its line. |
| `start_cutscene`, `complete_cutscene` | a quest | after the quest's start or completion line, once the player is back in the field. |
| `intro`, `outro` | a `battle.toml` boss | when the boss's fight is started (the fight begins when the cutscene ends); after a won fight, back on the field ([battle](expansion-pack-battle.md#bosses)). |

The key puts the cutscene in a queue. It starts on the first field frame with no dialogue box open, no fight waiting and no scene change in progress.

## Runtime

The sequencer (`CutsceneRun`) is a deterministic interpreter. Each frame it advances its clocks by the display frames the world ran, clears the waits that are over, and runs each track forward to its next wait; it reads the world only through `CutsceneEnv` (is this actor walking, is the box closed, which option was picked, is this condition met) and changes it only through `Command`s, so the same input gives the same commands frame for frame. If a track runs `STEP_BUDGET` steps in one frame without waiting, the cutscene ends, so that the game does not hang.

What each command does to the world uses a path the world already has: a line is the faithful inline runner's (`World::expansion_say`), an NPC leg the motion VM's (`World::start_field_npc_motion`), the player's walk moves its anchor and binds its walk clip as the in-world mode stage does, a fight is the pack's queued fight. While a cutscene stops the player, `World::script_context_engages_player` returns `true`, and walking, talking, the menu button and the encounter roll all check it. The pack map's zones and exits do nothing during a cutscene (`ActiveMap::observe`), its NPC patrols pause, and the tile the player is on at the end of the cutscene counts as already visited.

The camera pose, shake, fades, flash, tint and letterbox are part of the sequencer's state. Both hosts read them through the shared frame resolver and screen-layer builder; no part of the view is specific to a host.

### Skipping

A cutscene that has been seen to the end (or skipped) once sets the pack flag `cutscene.<id>` (`seen_flag`), saved with the pack's progress. From then on Start skips it, if `skippable`: every track runs to its end at once. A walk or camera movement jumps to its end position, a line not yet shown is not shown, and every flag, item and quest step still happens. The skip stops at a line that ends with a menu, because the player must choose; the cutscene then plays on normally. The skipped cutscene does not end until Start is released, so the same press does not open the pause menu.

### Saves

A save never resumes in the middle of a cutscene. `World::host_save_allowed` refuses a host save while one runs, and the pause menu cannot open (the player is held), so no save is made during a cutscene. A loaded save starts outside any cutscene; the seen flags record which ones were watched.

## Validation

Errors stop the pack loading; warnings do not.

| Check | Severity |
|---|---|
| An actor that is not `player`, a `retail:<slot>` (without `map`), or an NPC of the cutscene's map | error |
| A tile off the cutscene map's grid | error |
| A line, formation, boss, quest or card that does not exist | error |
| `on_choice` on a line with no menu, or more labels than options | error |
| A jump to a label the track does not define, or a label defined twice | error |
| A step that is never reached (after a `goto`, `end`, `warp` or fight with no label) | error |
| A loop that never waits a frame | error |
| `start_track` / `join` of a track that does not exist | error |
| A `face` with both or neither of `facing` / `toward`; a facing past `7` | error |
| A zoom outside `0.25..=4`, a pitch outside `-60..=60`, more than ten minutes in one step, a shake over 64 | error |
| A track no `start_track` starts | warning |
| A key with a cutscene that does not exist, or an arrival cutscene that belongs to another map | error |
| A boss `intro` or `outro` that starts a fight or a warp of its own | error |
| A `warp` to a map or spawn the pack lacks, or to a retail target an exit could not take; a `then` that does not exist or plays on another map | error |
| A `banner` line past 40 characters | warning |

## Gaps

- The field draws the party leader only, so the other party members cannot be moved.
- The path around a wall uses the collision grid: an actor walks through a prop with no wall bits under it (a pack prop without a wall in the map).
- A cutscene plays on one scene: a scene change ends it, so a `warp` is always its last step; its `then` (or the next map's arrival cutscenes) can continue the scene.
- `clip` on the player selects a clip base of the party bank (idle, walk, run, ...), not any animation.
