# Capture coverage

This report lists which parts of the game the [retail comparison
corpus](retail-compare.md) does not show yet. The corpus scores the engine only at
captured moments, so a good score says nothing about scenes and monsters without a
save state. The report takes every item that the disc defines and checks whether at
least one corpus state shows it, as [disc coverage](disc-coverage.md) does for code.
Its output is a ranked list of what to capture next.

| Piece | Lives in | Role |
|---|---|---|
| census | [`retail_coverage.rs`](../../crates/parity/src/retail_coverage.rs) | Read every corpus state's RAM (no engine run) and the disc's monster, spell and formation lists |
| `legaia-engine retail-compare --census <json>` | [`retail_compare_cli.rs`](../../crates/parity/src/retail_compare_cli.rs) | Write the census and exit |
| driver | [`scripts/ci/capture-coverage.py`](../../scripts/ci/capture-coverage.py) | Build, run the census, join it with the scene table and the baseline, write the report |

```bash
scripts/ci/capture-coverage.py                # build, census, report under captures/capture-coverage/
scripts/ci/capture-coverage.py --no-build     # reuse target/release-test/legaia-engine
scripts/ci/capture-coverage.py --census F     # report from an existing census JSON
scripts/ci/capture-coverage.py --summary      # the headline table only
```

The census and the report carry monster and spell names read off the disc, so
both stay under the gitignored `captures/` directory. Like the corpus driver,
the script exits 0 with a `[skip]` line when the save library or the extracted
disc is missing.

<a id="what-counts-as-covered"></a>

## Covered items

Three tiers, per item:

- **held** - some corpus state made on a retail disc shows the item. A state
  with a `resident_patch` ([the ratchet](retail-compare.md#the-ratchet))
  replays a modified executable and never covers anything.
- **scored** - that state is in
  [`retail-compare-baseline.json`](../../scripts/ci/retail-compare-baseline.json)
  with an `image` channel, so the corpus median already measures it.
- **filmed** - a film of the action sets (`ACTION_FILM_SETS` in the script, under
  [`scripts/ci/film-sets/`](../../scripts/ci/film-sets/)) plays the item, so its motion,
  pacing and sound are measured and not one instant of it. It applies to the attack, cast,
  art, item and module rows, and the report lists what has no film beside what has no
  state.

A held item that is not scored is a capture the corpus cannot yet seed: its
class is one the [seeding model](retail-compare.md#the-corpus) does not reach,
or its frame is a fade.

## The dimensions

| Dimension | Denominator (disc source) | A state covers an item when |
|---|---|---|
| scenes | every `town` / `field` / `world_map` block of [`scenes.toml`](../reference/scene-names.md) | its loaded scene `0x80084540` is the block, in any class |
| scenes walked | the same blocks | a `field` / `world_map` state stands in it |
| monsters | every populated monster record in PROT 0867 | the formation cell `0x8007BD0C` holds the id |
| enemy attacks | per monster: its physical attack, plus each magic attack id its record carries (`+0x21..=+0x23`) | the acting seat `ctx[+0x13]` is that monster's, with category `3` in the attack band, or category `2` with that spell id queued at `+0x1DF` |
| enemy magic attacks | the distinct ids of the row above | as above, any monster |
| player casts | the named summon-band spells `0x81..=0xA0` of the [spell table](../formats/spell-table.md) | a party member acts with that id queued, category `1` or `2` |
| party strikes | each character's direction chain and Hyper Art | a party seat in the attack band, category `3`: the first queued byte a swing (`0x0C..=0x0F`, a chain) or the Hyper Art starter (`0x1A`) |
| party arts | every Regular, Hyper, Super and Miracle Art of the three characters | a party member in an attack state has the art in its action queue; a Super or Miracle Art is named by its replaced queue |
| enemy swings | every distinct swing entry of the monster records that the AI's physical pick can roll and pay for | a drawn monster seat has the entry committed; a film covers every entry its recording's `seats.csv` shows |
| enemy clips | the same for the walk, cast, taunt, flinch, knockdown, get-up and block entries | as above |
| party swings | every distinct direction swing of the three player battle files, by the item in its equipment section | a party seat wearing the item plays the direction |
| battle items | every item the battle item window can use | a party seat acts with category `1` and that item id |
| side effects | the nineteen Seru casts of `0x81..=0x95` less `0x85` and `0x8E`, each at the magic levels `3`, `5`, `7` and `9` its side effect steps at | films only: the film's `--learned` level reaches the step |
| monster deaths | every monster a formation of the disc seats | films only: the monster's HP reaches `0` in the recording's `meta.csv` |
| status effects | the ailment bits a retail writer sets in a battle actor's `+0x16E` | films only: a living seat holds the bit in the recording's state or cast-begin RAM |
| battle situations | pairs of an action kind (party attack, cast, item, Spirit turn, enemy attack, enemy cast) and a situation that can occur with it, from `SITUATIONS` in [`film_situations.py`](../../scripts/ci/film_situations.py) | films only: the recording's `meta.csv`, `seats.csv` and RAM show the situation, for example a target that falls, a party member who is down, a status on the actor or a blocked hit. The outcomes in `OUTCOMES` are items too: a run, an absorbed Seru, one that falls without being absorbed, a boss that changes form, a wipe |
| player casts with three members standing | the player casts above | films only: the cast is played with all three party members standing |
| cast modules | the slot-B images PROT `0903..=0966` | a cast in progress loads the module ([below](#which-module-a-cast-pages)) |
| mode classes | the corpus classes | a state of the class |
| cutscenes | every partition-2 record that stages the camera (op `0x45`) over a text or two or more other actors, less those system flag `7` blocks, which every played state holds raised | a field state has the record's context running (`+0x10 & 0x100`) with that flat index at `+0x50` |
| menu screens | every player-reachable id of the [sub-screen table](../subsystems/save-screen.md#sub-screen-function-pointer-table), the title family (word clear) and the map display (game mode `0x0D`) | a menu state's sub-screen word `DAT_801E46A4` |
| battle screens | the [command flow](../subsystems/battle-command-flow.md)'s surfaces and the results window | a battle state's `ctx[+0x06]`, or `ctx[+0x07] = 0x5A` past the hand-off |

A heal-class spell runs the Spirit / Item flow `0x3C..=0x40`
([the magic arm's override](../subsystems/battle-action.md#outer-dispatch---ctx7-action-state-cursor)),
so a category `2` action in that band counts as well; the harvester saves it at
`0x3E`, and the oracle begins its recording there.

An action counts only while it is on screen: the action-state cursor
`ctx[+0x07]` sits in the attack chain `0x14..=0x20`, the magic / item flow
`0x28..=0x2E`, the summon flow `0x32..=0x38` or the module sequence
`0x6E..=0x71` ([battle-action](../subsystems/battle-action.md#outer-dispatch---ctx7-action-state-cursor)).
A prompt, a commit screen or the clean-up band after the hit covers the
monsters on the field but no attack.

A monster's scripted cast - one of the picker's per-monster arms in
`FUN_801E9FD4`, or a duel's fixed script - names an id the monster's record
does not carry. The report takes the switch's casts from the table the monster
animation sweep holds (`SCRIPTED_AI_CASTS` in
`crates/engine-core/tests/monster_special_anim_sweep_disc.rs`) and marks them
`(scripted)`. A duel's own script is in no table, so its casts join the
denominator when a capture shows one. Two pairs of the table are left out: Iota's
Paralyzing Wave, whose arm asks for 200 MP where his record holds 160, and Zora's
Clone, which only Jette's id passes the test for in the arm the two share.

### Cutscenes and scene parts

The scenes row says a state stands in the block, not that any of its beats was
seen. The census reads every field scene's MAN and lists its partition-1 and
partition-2 records with their texts, camera ops, cast, waits, story-flag gates
and walk-on tiles. A cutscene counts as filmed when
[`film-sets/cutscene.txt`](../../scripts/ci/film-sets/cutscene.txt) opens it
([cutscene films](walk-film.md#cutscene-films)), which scores its timing,
camera, cast and cues; a filmed one leaves the worklist.

The worklist ranks a cutscene by its length on screen (its waits, and a second a
line) and names what opens it: a state of the scene whose raised flags pass the
record's gates, and the world position of its walk-on tile.

The report ends on a **scene parts** table, one row a scene: its stills, its
placements and those with a motion stream, the tracks its scripts name, its
palette fades, morphs, lights and tints, the story flags its spawn sections
test, and how many settings of those flags the corpus holds.

<a id="field-situations"></a>

### Field situations

A still or a film of a scene says little about its lift or its lever. [`scripts/ci/field-situations.py`](../../scripts/ci/field-situations.py)
answers for the field's mechanisms what the census answers for battles:

```bash
scripts/ci/field-situations.py                             # the situations, with the films that show each
scripts/ci/field-situations.py --ops                       # every field-VM op: sites, scenes, and how many a film runs
scripts/ci/field-situations.py --records jiji              # one scene's records, run or not
scripts/ci/field-situations.py --without field-situations  # the same without one set's recordings
```

It takes every instruction of every scene from `asset field-op-census --sites` and the record cursors (`+0x9E`) that
the scored recordings log for each placement and event. An instruction counts as run when it lies on the shortest way
from one logged cursor to the next. A record at rest on its first cursor or behind its `21` yield has run nothing,
so a screen that opens from that resting place leaves no trace; the list names the film itself for those.

[`film-sets/situations.toml`](../../scripts/ci/film-sets/situations.toml) holds the list: a name, and the records,
offsets, ops or films that show it. A new mechanism gets a row there before it gets a film.
[`film-sets/field-situations.txt`](../../scripts/ci/film-sets/field-situations.txt) is the set that films them, scored by
[`motion-films.py`](walk-film.md) like the walking films. Most of its films start with the player put beside the
mechanism (`poke`), which moves him in retail's RAM and in the engine alike and leaves the scene's own script to do the rest.

### Filmed one way

A film shows an action once: on one battle stage, from one seat, on one target, with so many
members and monsters standing. Each of them can change the picture, so the dimensions above can
read full while an action has never been compared on a second stage. The report's
**Filmed one way** section counts it
([`film_variety.py`](../../scripts/ci/film_variety.py)): it groups the action films by the attack,
spell or art they play and reads each film's scene, actor, target, living seats and Seru level off
its recording. The table gives, for each kind of action, how many have been seen on one scene only,
on one target only, or at one party size only. The list under it names the actions, those of the
monsters in the most formation rows first.

[`film-sets/enemy-seats.txt`](../../scripts/ci/film-sets/enemy-seats.txt) holds enemy casts filmed
a second way, and the rows at the end of `seru-level.txt` and `monster-death.txt` do the same for
Seru casts and deaths. A cast that sweeps the whole party is the one to film with another number of
members, because every member's bolts, numerals and reactions then share the same few passes.

The recorder keeps a capped number of pictures, and a long cast can run on past the last one. The
arms behind it look filmed and have never been compared. The **Films cut short** section lists the
recordings that end this way, with the arm the pictures stop at, and says whether another film shows
the end. [`film-sets/summon-whole.txt`](../../scripts/ci/film-sets/summon-whole.txt) holds Juggernaut
and the Ra-Seru to the last frame of the cast.

<a id="which-module-a-cast-pages"></a>

### Modules of a cast

`spell_module_prot` mirrors the two loader paths of the
[cast-module](../subsystems/cast-module.md) page:

- the summon band `0x81..=0xA0` pages `FUN_8003EC70(id - 0x79)`, extraction
  entry `id - 0x79 + 0x37F` (`0903..=0934`) - by id and not by the record's class byte,
  so the ally-side Vera (`0x83`) and Orb (`0x89`), whose class is
  not the summon class, still land on their own module;
- a capture-class record (`+0 == 0x63`) pages `record[+1] + 0x28 + 0x37F`
  (`0935..=0966`).

Summon-band id `0x98` has no named record, so its module `0926` shows an
empty spell column: an uncovered module with no spell is not necessarily a
cast the game reaches.

## Ranking the worklist

Each dimension's uncovered items are listed most valuable first:

- **monsters and enemy attacks** by how many MAN formation rows across all
  scenes hold the monster (`encounter_man::formation_defs_from_man` over every
  CDNAME scene), with the scenes it is met in - the scenes to walk to capture
  it. A monster no row holds is a scripted or battle-id fight.
- **enemy magic attacks** by how many monster records contain the id.
- **cast modules** by how many spells share the module.
- **scenes** in the order towns, fields, overworlds, each in CDNAME order.

The report ends with every held item and the states that show it.

## Filling the worklist

The three clip rows compare data, not names. Entries are the same row when their effect
script, cues, hit beats, motion, tint class and keyframes match, so a family of three
monsters that share a clip needs one film; the power bytes and the gauge cost are left out.
[`film-sets/reaction.txt`](../../scripts/ci/film-sets/reaction.txt) holds the films made for
these rows. Its states come from the harvester's `LEGAIA_PARTY_ARTS`, each member's
direction swings against one monster family, and from `LEGAIA_APPROACH`, an attack saved two
vsyncs into its walk-in.

[`film-sets/enemy-clips.txt`](../../scripts/ci/film-sets/enemy-clips.txt) holds one film for each
block, flinch, walk, get-up and knockout taunt that no other set shows. Its states come from the
harvester's `LEGAIA_WANT_CLIPS`, below.

A Seru cast changes its side effect with its level.
[`film-sets/seru-level.txt`](../../scripts/ci/film-sets/seru-level.txt) films the tiers, the Seru
named by the most formation rows first.

The enemy-attack rows are filled by
[`autorun_battle_harvest.lua`](../../scripts/pcsx-redux/autorun_battle_harvest.lua)
([catalogue](pcsx-redux-automation/catalogue-battle.md#battle-flow-camera-ui-and-animation)):
from a retail field state it walks until an encounter, plays the rounds with
Spirit so the monsters act, and saves a raw state whenever a monster's action
is mid-way. A dungeon state the worklist names (its "where to capture"
column) is the source to start from; a town has no encounters. From a
probe-poked pre-cast state (`koru_pre_*`) it saves the forced cast mid-module
instead, and the new state inherits that state's poke.

A fight need not wait for the walk to find it. `LEGAIA_WANT=147+18;15+120` names
formations by their monster ids. In the field the probe finds the scene's row
holding exactly those ids, points every region of the live MAN's region table at
that row alone, and runs the step counter `0x8007B5FC` down, so the next step rolls
it through retail's own `FUN_801D9E1C`: the stage id, the world-map return point and
the battle flags stay the scene's. Those region rows are the only RAM it writes
before the fight, and they stay resident in the saved states. `LEGAIA_TOUGH=1` keeps
a low-level party alive (live HP, readout and pending delta together: the readout
alone parks state `0x51`; `LEGAIA_TOUGH=2` also raises each seat's maximum to 9999, for a party one hit would wipe, which the state keeps on its HUD; the seed reads the seat word against the character record and stands the raised maximum on the engine's seat (`RetailBattle::party_seat_pool_raised`), since the fight and the HUD read it), `LEGAIA_WOUND=<round>` cuts the monsters to a third of
their HP so a heal arm has a patient (`LEGAIA_WOUND_EVERY=1` repeats the cut each round), and `LEGAIA_FINISH=1` ends the fight after the
Spirit rounds. The action in each state is the AI's own, and `LEGAIA_SAVE_PRE=1`
keeps the whole emulator state from that action's `0x0A`, ahead of the pick, which
replays the same cast for the [cast-sequence oracle](cast-sequence-oracle.md). A
cast the AI will not pick in the rounds given still needs `--monster-pick`.

A run can be told what to wait for. `LEGAIA_WANT_CASTS=133:70` names monster ids with a
hexadecimal spell id, `LEGAIA_WANT_SWINGS=149:6` monster ids with a swing entry, and either
passes over every other action. `LEGAIA_WANT_CLIPS=60:2;104:5` names monster ids with a clip entry
that no command stages on demand, such as a block or a get-up. The probe keeps one emulator state
per action, taken `LEGAIA_CLIP_LEAD` vsyncs into it (default 2), and writes it out if a monster of
that id commits the entry before the action ends. Four more knobs open a pick's gate, and each belongs in the
state's `ram_poked`:

- `LEGAIA_WOUND_DIV` sets the share the wound cut leaves.
- `LEGAIA_MONSTER_MP=1` refills monster MP at each round prompt, up to the maximum.
- `LEGAIA_PARTY_SPD` slows the party, so a monster acts while its target still holds a turn.
- `LEGAIA_ROUND_COUNTER` writes `ctx[+0x28A]` for a pick that a round gates.

A held still shows a frame a pass or two older than its RAM, and a word the RAM no
longer holds can leave that frame's camera open. A harvested state with no pre-cast
state behind it gets one by resuming the harvest from an earlier state of the same
fight: `LEGAIA_ROUNDS_START` and `LEGAIA_RING_START` give the round count and the
Attack-arm cursor the run had there, and `LEGAIA_HOLD_EXTRA` saves the passes inside
the action band ahead of the held capture. Under `--fast` the resumed run takes the
same rounds, but its vsync phase can drift from the original's, so it is a near twin
of the fight and not its own run: it can show which word a still's frame stood on,
and it cannot stand in as that still's `displayed_source`.

A one-swing monster sits in the strike loop `0x1E` for a single pass: the loop stages
its last byte and leaves for `0x1F` together
([battle-action](../subsystems/battle-action/state-table.md#attack-chain---strike-loop-0x1e)), so the
default `LEGAIA_HOLD` of 8 vsyncs is too long to catch it, and the attack stays uncovered. `LEGAIA_HOLD=1` saves it on the pass after the band opens
(`battle_map01_hornet_strike`). The sparring tutorial's prompts take Attack and refuse
Spirit, so its fight wants `LEGAIA_SPIRIT_ROUNDS=0` (`battle_town01_tetsu_strike`, from
`s5_tetsu_battle`).

`LEGAIA_WANT` points every region at the row but keeps each region's tile box, so if a scene's
active
[condition group](../formats/encounter.md#the-condition-array-story-flag-gated-region-groups)
covers only tiles that the walk never reaches, there is no encounter roll. `LEGAIA_WANT_WIDE=1` also widens
every box to the whole map; the state's description says so. A source state whose player
carries the movement-disabled bit `0x80000` at `+0x10` (an event holds it) takes no steps, so
there is no roll in either case (`concnow_field_door_hop_settled`,
`chapter2_garmel_pre_zeto`).

Party strikes are the least covered dimension, so a harvest adds the most there: a command ring with `LEGAIA_PARTY_ARTS` set (per seat, a
`,` list of arts as art-data tokens, `1` Left, `2` Right, `3` Down, `4` Up, cycled
over the rounds) takes Attack, enters the art and commits, and each seat's strike
loop `0x1E` is captured at `LEGAIA_PARTY_HOLDS` vsyncs in. `LEGAIA_PARTY_ONLY=1` saves
no monster action, so the capture budget goes to the arts. `LEGAIA_MONSTER_TOUGH=1`
restores the monsters at each round prompt so a fight outlasts the list, and
`LEGAIA_PARTY_TRACE=1` writes `party_trace.csv` (state, cursor, committed and staged
clip, close-up accumulator, yaw) per vsync of a party's attack chain. The states
register as `battle_<scene>_party_<char>_<art>_{open,mid,late}`.

Runs that make states can be faster than real time, because the way a state was reached does
not affect it. Use `run_probe.sh --fast --turbo`: no display, several at once, well above 1x
([headless runs](pcsx-redux-automation.md#headless-runs)).

The scene rows are filled the same way: with `LEGAIA_SCENES=1` the probe also
saves one field state per scene its walk reaches, once the loaded scene has
run a settle window and the player has moved in it. A save point in an
uncovered scene is reached cold: `isolate_card_save.py` stages the one save
on a scratch card, `autorun_boot_continue.lua` loads it from the title, and
the walk starts from that state.

A random walk finds the doors near where it starts and few beyond. A scene
two or three doors from any save point, a minigame cabinet, or a room behind
a guard is reached by a **planned** walk instead:

1. `asset scene-nav <scene>...` writes each scene's navigation facts as JSON:
   the `.MAP` collision grid and trigger tables
   ([field-map](../formats/field-map.md)), the MAN's door sites with the
   partition-2 slot each trigger names, and the placements.
2. [`plan_walk_route.py`](../../scripts/pcsx-redux/plan_walk_route.py) searches
   the wall sub-cells of each leg (`scene:start:goal`, a goal being a door's
   trigger tile, a point, or `far:N` steps) with the kind-0 teleports as edges,
   and writes a route file. Other doors' tiles are walls and are named on an
   `AVOID` line; an event tile is crossed only when nothing else connects.
3. [`autorun_walk_route.lua`](../../scripts/pcsx-redux/autorun_walk_route.lua)
   walks it on the retail disc, pad only: it steers on the live player
   position through the scene's pad octant, fights a random encounter with
   the harvester's hand, and saves a state in every scene the route enters.
   An `ACT` line presses Cross at a cabinet or a sign-up counter and saves
   the minigame that opens at chosen vsyncs; a `TALK` line opens and pages a
   conversation that must be had to pass (the Gold Card guard at `koin3`).
   The hand only attacks, so a story fight runs one logged battle-flow cycle
   (`0x14` .. `0xFF`) a round for as long as it lasts. `vozz` P2[13]'s
   Viguro pair (formation `10`, two foes at 1280 HP) after Songi's arrival
   cycles every ~2200 vsyncs and reads like a battle that restarts; it is
   one fight, and an ACT line's shot window does not fight at all.

The planner sees walls, trigger tiles and spawn points only. A door actor, a
moving NPC or a story-gated paint can block a planned leg; the probe then
sidesteps, and a leg that stays blocked ends the run with the states it
already saved.

A scene change need not be a door. `conc3` is `conc` after the inn's stay: the
innkeeper (`conc` P1[9]) loads it from the Yes of the stay picker, so
`asset scene-nav` lists it under the partition-1 record with no partition-2 slot,
and a route reaches it with a `TALK` line (`conc3_field_inn_night`).

When the walk is not the point, [`autorun_door_hop.lua`](../../scripts/pcsx-redux/autorun_door_hop.lua)
crosses a chain of doors by holding the player on each door's walk-on tile
(the `.MAP` kind-1 gate-1 records `plan_walk_route.py` reads). The door's own
record runs with its gates and its flag writes, so a door that the story has not opened ends
the run; nothing is poked but the position, and the
scenario says so. It saves one state per scene it arrives in, once the pad
moves the player there.
`LEGAIA_REFUSE` sets how long a door gets before it counts as refused: a bed
or cutscene door runs a long record first. A door whose record tests a story
flag the source state lacks takes `LEGAIA_FLAGS_SET` / `LEGAIA_FLAGS_CLEAR`,
written once at the start, and the scenario names them in `ram_poked`.

A screen behind a conversation or a menu path takes
[`autorun_screen_walk.lua`](../../scripts/pcsx-redux/autorun_screen_walk.lua): a
`LEGAIA_STEPS` list of waits, presses, door or NPC pokes and saves, each stop
gated on the game mode or the sub-screen word, so a shop's lists come from a town
state and one run. A step that stays unmet ends the run with what it saved.

### Rooms of a scene

A scene with one still has one room compared, and a map holds up to a few dozen
behind its own doors.
[`autorun_room_sweep.lua`](../../scripts/pcsx-redux/autorun_room_sweep.lua) goes
through a list of them from one field state (`LEGAIA_DOORS`,
`name:src_x:src_z:land_x:land_z` per door) and saves a state with its
displayed-frame sidecar where each lands. The state is reloaded before every
door.

- The player is stood a tile beside the door first, for the region's arm of the
  scene's system record to run. Poked straight onto it from a far region he
  lands with that region's floor ladder, which no walk brings there: `retona`'s
  room at `(16, 48)` stood on rungs of `64` units where its own are `32`.
- A door that does not carry a player standing on it is walked into from each
  side, with a press. What still refuses him tests a story flag or needs a real
  approach, and `rooms.log` names it `REFUSED`.
- For a scene no save stands in, `LEGAIA_FOLLOW=1` follows a door out of another
  scene and saves where it lands. That state then starts the sweep of the new
  scene. It keeps the first save's story flags, so the arrival may be earlier or
  later in the story than any real visit.
- A capture whose screen is still black scores no picture. It covers nothing.
- Runs may take `--turbo`. A still needs no frame timing.

A harvested state is a candidate, not a corpus state, until:

1. its census row (`retail-compare --census` over a scratch manifest naming
   it) shows the acting seat, category and queued id its label will claim;
2. its retail frame, from a scratch `retail-compare --images` run, shows that
   attacker and, for a cast, the spell's name banner;
3. it is backed up with `manage-states.py backup` and its `[[scenarios]]`
   block names the source state, the probe and the vsync, and any poke it
   inherits.

The scores of that scratch run are what the state adds to the corpus; the
baseline takes them at the next reviewed bless.

## Attacks and clips the game never plays

Some records hold an attack or a clip that no fight reaches. The film counts leave these out, and
the report lists each with its reason under "Never played by the game". The list is
[`never_played.py`](../../scripts/ci/never_played.py).

**Monsters no fight seats.** Comm (`78`), Evil Bat (`140`, `176` to `178`) and four copies of Cort
(`183` to `186`) are in no MAN formation row of any scene and not in the Muscle Dome roster
(PROT 0977, `0x801D1920`). The formation cell `0x8007BD0C` has three writers: the encounter roll
`FUN_801DA51C`, `FUN_801D1510`, and `FUN_8005567C`, whose own choice comes from the debug menu
(`_DAT_8007B7FC`). The copies' clips count as filmed when a seated record holds the same data.

**Two physical attacks the AI never picks.** Rogue's (`168`) picker arm stores the magic category
every round (`0x801EB910..0x801EB95C`), and Cort's (`180`) forces a cast
(`0x801EA18C..0x801EA198`). Neither walks to a target, so their walk clips do not play either.

**Clips behind a cast that plays another one.** A monster's cast module writes the caster's clip
`+0x1DA` itself, or leaves it at the idle. The entry tagged for the spell is then unused.

| Monsters | Entry | What the cast plays instead |
|---|---|---|
| `122` to `124` | 7, 8 | entry 9 (module 0935) |
| `159` to `161`, `164`, `165` | 9; 11; 11 | entries the module names itself (0952, 0957) |
| `31` to `33`, `55` to `57` | 7 | the idle |
| `92` to `94` | 9, 10 | the idle |
| `119` to `121` | 11 | the idle |
| `153` to `155` | 10 | the idle |
| `167` | 8 to 11 | the idle |
| `75`, `151`, `152` | 10 | the last entry tagged for a cast; the picker's scan `0x801EA4A8..0x801EA96C` keeps the last match |
| `28` | 8 | nothing: the record has no spell |

The evidence is the constants each module stores and the caster's clip column in the retail
recordings of those casts (`seats.csv`), which holds the same entry from start to end.

**A close-in without a walk.** Entry 6 of the worm family (`34` to `36`) carries tag `0x21`. State
`0x14` searches the record for the walk tag `0x20` (`0x801E3268`) and goes straight to `0x19`
without it. Tag `0x21` is searched only in state `0x16` (`0x801E33D0`), which follows the walk.

The taunt of a monster that fights a lone member, or that only casts, does play: the results
sequencer stages it when the party is wiped
([battle round loop](../subsystems/battle-round-loop.md#camera-after-a-wipe)).

## See also

- [retail-compare](retail-compare.md) - the corpus this report measures.
- [pcsx-redux-automation](pcsx-redux-automation.md) - how a new retail state is
  captured and registered.
- [full-game-ladder](full-game-ladder.md) - the story-order anchors a capture
  can start from.
