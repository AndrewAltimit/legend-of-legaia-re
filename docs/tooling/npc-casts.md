# NPC casts

A scene's placements are laid out when the scene loads: each placement's record runs its spawn section,
which reads the story flags and seats, turns, hides or parks the actor.
[`npc-casts.py`](../../scripts/ci/npc-casts.py) compares the result with the original game, for every
placement of a scene and over many stories.

```bash
scripts/ci/npc-casts.py --plan            # choose the entries
scripts/ci/npc-casts.py --record          # retail side, only what the cache lacks
scripts/ci/npc-casts.py                   # engine side, then the table
scripts/ci/npc-casts.py --only rayman     # one scene, or one state or cast by name
scripts/ci/npc-casts.py --check           # against the baseline
scripts/ci/npc-casts.py --propose /tmp/casts.json
```

The still corpus of [`retail-compare`](retail-compare.md) also scores positions and headings, but it
copies the seats an earlier cutscene left, leaves out the placements a motion stream walks, and takes
the animation of a still from the recording. This check copies none of them.

## The two kinds of entry

A **state** is a field state of the save library. The port loads the state's game data, enters the
scene at the position the original entered it at (`0x80073EF4`), and is compared at the point the
state was saved. The entry position matters because a scene can test it: `balden2`'s `P1[0]` retires
the chests of whichever half of the map the player did not come in by.

A **cast** is a scene entered fresh on both sides. The library holds most scenes on one story only, so
the retail side is made by [`autorun_scene_cast_sweep.lua`](../../scripts/pcsx-redux/autorun_scene_cast_sweep.lua):

1. It loads a state that is one held press away from a scene change and holds the press until the
   game posts the change.
2. It replaces the destination (`0x8007050C`, `0x80084548`, `0x800915C8` and the scene index), the entry
   position (`0x80073EF4`) and the live game state (`0x80084140`, `0x1A18` bytes) with another state's.
3. The game loads the scene by itself. The probe saves a state 90 vsyncs after the field starts.

Nothing of the scene is written by the probe, so its placements stand where the game's own loader and
records put them. A cast has no history, and a difference in one is a difference in the port.

The port enters the scene from the same seat with the same story flags and is measured at the same age,
90 vsyncs. The entry seat matters: a scene may open a record by a box test on it. The flags that the
scene's own scripts write as it loads stay written, on a cast as on a state.

`scripts/ci/film-sets/npc-casts.txt` lists the casts. `--plan` enters each scene in the port on every
distinct story of the library and keeps one entry for each different result. It then turns over, one
at a time, each system flag that the scene's records test, which reaches story beats nobody saved on;
`story^0380` is a story with flag `0x380` turned over.

## Events the player has already played

A cutscene that ended before the state was saved leaves the people it moved where it put them, and
the port has not played it. For each placement that differs, the port therefore plays the finished
events that name it, one at a time, each in a fresh copy of the scene:

1. The candidates are the partition-2 records that name the placement and whose one-shot flags the
   save holds. Those flags are lowered first, so the record runs as it did the first time.
2. The record runs to its end, with its text boxes paged by Cross.
3. The placement counts as the same when every compared part then equals the original's.

The summary line counts these placements ("where a finished event left them"), and `rows.json` names
the record for each. The check also covers the port's own playing of those events.

A placement still differs when its event cannot be found this way: the event raises no flag, its flag
has been cleared since, or two events each changed a part of it.

## Scenes with a script running

When a script is running in the saved state, the port runs until its own script is at the same
instruction. A walk or a turn beside it can still be on another vsync of the same game frame. The
port's cast is kept for four vsyncs either side, the longest field frame, and a placement is the same
when it equals one of those or lies on the step between two of them. A larger distance is a
difference.

A placement that a script keeps turned to a walker is compared with the direction of the walker on
its own side, since the walker's path is random (`geremi` 53 watches 55).

## What is compared

| Part | Compared |
|---|---|
| `parked`, `seat`, `y` | Whether the placement is on the map, its tile position, and its height |
| `heading` | The heading word |
| `clip`, `rate` | The animation and the step it advances by each tick |
| `scale`, `tint` | The render scale, and the draw tint with its blend |
| `hidden`, `height`, `shadow` | The flag bits that hide the actor, hold its height and drop its shadow |
| `sort`, `near` | The draw-order bit the floor sampler writes, and the bit that forces it |
| `talk`, `bit20`, `bit22`, `bank` | The remaining class bits a record sets, and the animation bank |

Values are compared exactly. A placement that its own motion stream walks is not compared on position,
heading or animation, because those follow the random sequence; the [NPC talks](walk-film.md#npc-talks)
and the walk films cover it. A placement parked off the map is compared on its park position only, and
not at all when a motion stream carries it, because it drifts around its park tile. A placement that
only one side has is reported as `absent`. A hidden one is not
compared on its tint. The draw-order bit is compared on a drawn placement whose
height a script holds: on the others the game's own tick rewrites it.

The animation phase is not compared. The game draws a random phase for each placement as it spawns,
and a cast's random sequence is its own.

## Differences that remain

| Entry | Placements | Cause |
|---|---|---|
| `bylon_mist_*` | 65 | Seated by flag `0x2A7` (`P1[30]`), which a later record clears |
| `conc3_mist_night_free` | 38 | `P1[4]` tests flag `0x3E5`, which the running `P2[10]` raised after the scene loaded |
| `garmel_zeto_defeat_pre_line` | 29 | `P2[12]` drops its shadow, ahead of the running `P2[14]` |
| `koin3_disco_king_points_box_displayed` | 49, 75 | Moved by `P2[5]`, which raises no flag |
| `kor5_p2_5_pre_raise` | 9 to 13 | Turned by `P2[4]`, ahead of the running `P2[5]` |
| `nilboa_*`, `nivora_cutscene_delilas_intro` | 39, 40, 49, 50 | Several events, one of them on a flag cleared since (`0x00D`) |
| `conc2_room_116_68`, `urudre2_room_116_68` | 41, 33 | A mirror image (`4C 86`) that holds the pose it had before the recorder moved the player |
| `credits_edson_*` | 8 | One heading unit, turning to a walker |
| cast `izumi` | 11 | Four heading units, turning to the walking player |
| cast `korout^0017` | 9, 10 | The original starts the record 17 vsyncs later in the entry |
| cast `geremi^01c7` | 33, 60 | Two entry events at once, which no played story opens together |
