# World map: entity tick and encounters

Part of [the world map subsystem](../world-map.md): the routine that turns an encounter into a
battle, how the port runs overworld entities, and what happens when the player walks onto an
entrance or talks.

<a id="fun_801da51c---world-map-entity-tick"></a>

## Entity tick `FUN_801DA51C`

`FUN_801DA51C` is the **encounter -> battle hand-off**. It is called with `(entity_ptr)` once per
entity per frame through the actor list's tick pointer, and dispatches on `entity[+0x8A]`, a
5-state machine (jump table at `0x801CEC28`). It does not handle scene and town transitions, which
are the field-VM `0x3F` op ([scene destinations](scenes.md#scene-destinations)). The routine is
724 bytes / 181 instructions; a 65-instruction print stops at the `jr v0` and is a truncation.

```mermaid
stateDiagram-v2
    S0: 0 idle
    S1: 1 install formation
    S23: 2 / 3 battle hand-off
    S4: 4 done
    [*] --> S0
    S0 --> S1: region roll FUN_801D9E1C or scripted advance
    S1 --> S23: same tick, falls through
    S23 --> S4: game mode = 8
```

Before it dispatches on the state, with `_DAT_8007B868 == 0`, the routine calls `FUN_800243F0`
(`0x801DA548`), the per-frame **BGM / asset poller**, which resolves the pending BGM id to a PROT
slot ([`asset-loader.md`](../asset-loader.md#music--sfx-selection-bgm-lookup)). The poller's
return is the second argument of the state-0 roll `FUN_801D9E1C`, which rolls only on a non-zero
one (`0x801DA16C`). The return starts at `-1` (`0x80024400`) and is `0` on one arm only
(`0x80024C60`, after `FUN_80052770` answers `0`).

The port is `world_map_entity::step` (`WorldMapEntityHost::bgm_poll`), checked against the routine
by the `world_map_entity` differential.

<a id="encounter-record-installation"></a>

### Formation install

State 1 (`0x801DA620..0x801DA678`) copies the rolled encounter into the global formation cell,
from the record at `entity[+0x94]`:

1. Clear the 4-slot formation array at `0x8007BD0C..0x8007BD0F` (slots 3, 2, 1, then 0, with slot
   0 in the delay slot of `JAL 0x801DE190`).
2. Read `monster_count = entity[+0x94][+0x3]`.
3. Copy `entity[+0x94][+0x4 .. +0x4 + monster_count]` into the cell.

The battle launches in the same tick. The invocation clears `entity[+0x94]`, sets
`entity[+0x88] = 0`, advances `entity[+0x8A]` to `2`, and **falls through** into the `case 2/3`
arm. That arm writes `_DAT_8007B83C = 8` (the game-mode hand-off that launches the battle), sets
`entity[+0x8A] = 4`, and clears the `0x80000` "encounter active" flag on the player context
(`_DAT_8007C364[+0x10]`, raised by state 1).

State 0 reaches state 1 in one of two ways: the random roll `FUN_801D9E1C`, which sets `+0x88` /
`+0x8A` / `+0x94` from the rolled formation, or, in a town with a 0% rate like `town01`, op
`3E FF <row>` (`0x801E0740`).

The entity is the scene's **system context** (id `0xFB`), which the scene load binds to the
descriptor `0x80073EA0` (`FUN_8003AB2C`, `0x8003ACC0`). It is not the player: the routine writes the
`0x80000` flag onto `_DAT_8007C364` separately.

The field VM's halt opcodes also store to `+0x94`, but what they store is their own opcode
pointer, for the walk and wait code. They do not start a fight
([the halts](../../formats/encounter.md#writer-record-pointer-install)).

The record format is in [`formats/encounter.md`](../../formats/encounter.md). The formation cell
at `0x8007BD0C` is the input to the battle-scene loader `FUN_800520F0`. The adjacent byte
`0x8007BD11` selects between **raw TOC** entries `0x367` and `0x36D`, which are extraction entries
869 and 875, the paired battle stage packs
([`battle.md`](../battle.md#battle-scene-loader-fun_800520f0)).

<a id="from-scratch-port---both-overworld-and-field"></a>

## Port

The port is `legaia_engine_field::world_map_entity::step` (host trait `WorldMapEntityHost`).
`legaia_engine_core::World` runs it on the overworld and in the field:

- **`SceneMode::WorldMap`** (`tick_world_map`) has one `WorldMapEntityCtx` per installed
  overworld entity. When the Idle state starts an encounter it stores the configured
  formation. The world resolves it into a battle through the same `formation_table`
  machinery as a field encounter, and sets `World::battle.return_mode` so that the
  battle returns to the overworld.
- **`SceneMode::Field`** (`tick_field_carriers`): the scene's MAN-placed carriers, derived from
  the MAN (`man_field_scripts::derive_field_carriers`, `World::install_field_carriers_from_man`).
  A `FieldCarrierConfig::ScriptedEncounter { formation_id }` stays Idle, because towns run a 0%
  rate. Talking to the carrier's placement (a button press, not a field-VM opcode) arms the
  engage, and accepting the prompt (the `0x4C` n5 sub-4 dialog dismiss) calls
  `World::engage_field_carrier`. The next tick runs the state-1 body (`on_activating`) and the
  `case 2/3` fall-through (`on_scene_transition`), which resolves the carrier's MAN formation by
  index and changes Field to Battle. The Rim Elm Tetsu fight is `formation_id` 4: the carrier is
  `town01`'s `P1` placement at tile `(76, 65)`, model `0x6A`, installed by the scripted-battle op
  `3E FF 04`.

### Entity roles

Each overworld entity can have a role (`engine-core::world::WorldMapEntityConfig`,
paired by index with the SM list, installed via
`install_world_map_entities_with_configs`). Entities without a config fall back to the
shared formation and a generic interaction.

- **`EncounterZone { formation_id }`** fires its own formation and not the map-wide shared one.
- **`MinigameDoor { sub_id, slot }`** is a placement whose record contains a genuine
  `0x3E` (`op0 - 100`, a *code-overlay* selector, never a map id). On the three
  overworld scenes the only such placements are the `map02` / `map03` fishing signboards
  (`sub_id 0`); `slot` is the placement index its interaction record is installed under.
  The player uses a door with a record by **talking to** it: the action button runs the
  record ([below](#talk-to-the-action-button)) and the record's own `0x3E` arms the
  mode-24 warp. Engaging the entity directly (`World::engage_world_map_entity`) drives
  the SM to its transition state, which arms the same warp (`World::arm_minigame_warp` +
  `World::minigames.pending_warp`). That path is used only for a door with no record and
  for the simplified-dialogue mode, which has no runner. It raises no transition event.
- **`OverworldPortal { scene_name, index, entry_x, entry_z, dir }`** is a town or
  dungeon entrance, taken from the `.MAP` walk-on tile trigger -> MAN `P2` record ->
  `0x3F` chain (`man_field_scripts::overworld_portal_sites`). The kingdom hubs have
  **no** partition-1 door placements: each gate-1 kind-1 tile trigger references a `P2`
  record whose `0x3F` names the destination scene and arrival tile. Engaging it produces
  `FieldEvent::WorldMapTransition { dest_index, slot }` (its only producer), where
  `slot` is the index of the config and `dest_index` is the index from the `0x3F` op. No
  `MapIdResolver` is involved on any overworld path. `SceneHost::enter_world_map_scene`
  installs one portal per trigger site at its tile's centre.
- **`Npc { interact_id, text_id, inline }`** produces `FieldEvent::FieldInteract`. `inline` is the
  record's inline dialog-text block ([NPC dialogue text
  source](entrance-gating.md#npc-dialogue-text-source)). With the field-VM dialogue runner on, an
  NPC is talked to through the action-button probe like any other placement
  ([below](#talk-to-the-action-button)). The simplified dialogue mode opens `inline` (sets
  `World::dialog.current` and emits `FieldEvent::OpenDialog`) when the player presses confirm
  within one tile of the entity's static spawn, and dismisses it on the next confirm / cancel.
  `text_id` is `None` from the MAN classifier; the inline block is the text source.

The SM's `on_scene_transition` emits `WorldMapTransition`, and **`SceneHost::tick` drains it**,
loads the portal's `scene_name` (field or world map) and puts the player at the entry tile, as a
named warp does.

The test that suppresses talking while the player walks reads the d-pad direction bits, the same
bits locomotion consumes, and not the face buttons.

<a id="auto-engage-on-walk-over"></a>

## Entrances

A player enters a town or dungeon by walking onto its tile. `World::auto_engage_world_map_portals`
runs each `tick_world_map`, after locomotion and before the entity-SM step. Any walk-onto entity
(`OverworldPortal`, or a `MinigameDoor` with no interaction record to run) whose placement tile
(`pos >> 7`) matches the player's tile is driven to its transition state, so the same tick's SM
step produces the transition and the host loads the destination. Only `Idle` portals are engaged,
so a portal fires once per visit. NPCs and record-bearing doors are talk-to and are not engaged
this way. This replaces retail's per-tile trigger lookup.

<a id="the-crossing-frame"></a>

### Timing of a crossing

The player stops on the crossing, and the scene changes about 76 vsyncs later behind a fade.
Retail spawns the entrance's `P2` record on the pass the player reaches the trigger tile, and a
simple entrance record (`flags, B1 F8 13, 34 05 FF FF FF 41 00, 3F .., 26 FF FF`) runs straight to
its `0x3F` in that same pass. A per-vsync film of a `map01` -> `town0c` crossing
([`autorun_entrance_film.lua`](../../../scripts/pcsx-redux/autorun_entrance_film.lua), state
`overworld_into_town_man_load`, Down held throughout) reads:

| Vsync after the crossing | Retail |
|---|---|
| `0` | Player at `z = 3198`, the first position inside tile `24`; engaged bit `+0x10 & 0x80000` set; the colour tween's actor at `_DAT_8007B62C`; scene label already `town0c` |
| `3` | The streaming actor seeds its countdown (`gp+0x710 = 0x46`), which drops by `3` each game frame |
| `12` | The subtractive white wash starts to darken the frame |
| `33` | The frame is black |
| `~76` | The countdown goes negative and MAIN INIT runs (game mode `2`) |

The player does not move again after the crossing. The parked record keeps the engaged
bit set, and `FUN_801D01B0` ignores the held d-pad on every frame while it is. He stands
idle from the crossing pass on: the settle calls the walk-on dispatcher `FUN_801D1EC4`
just ahead of its clip tail (`0x801D1D80`), and in a scene that allows saving a hit writes
the idle clip base and the party-bank bit (`0x801D218C..0x801D21BC`). The port makes the
write in `World::field_walk_on_clip_reset`.

The port follows the same timeline. The crossing tick's SM step raises the transition. On that
tick `SceneHost::tick` parks it behind the streaming actor and runs the record's exit fade (the
last op-`0x34` sub-0 on the record's path, `RecordPathTrace::fades`, through
`World::run_screen_effect_colour`). `step_world_map_locomotion` refuses while
`World::scene_change_in_flight`. On the same state and pad the engine stays at `z = 3198` from the
crossing tick to the commit, the wash reaches full `57` ticks later, and the scene commits `72`
ticks after the crossing (the hold's countdown, without the disc stream). Pin:
`overworld_entrance_stops_the_player_and_fades_on_the_crossing`
(`crates/engine-scene-host/tests/scene_round_trip_disc.rs`).

The record is the node the crossing has just appended to the actor list, so the
colour tween it starts takes its first tick on the next pass. A breakpoint
recording of the `town0c` door has the spawn (`0x8003BDF0`) and the op
(`0x801DFCD4`) on vsync `59` and the first wash (`0x801DDE24`) on `62`
*(capture)*.

<a id="an-entrance-that-plays-a-scene"></a>

### An entrance that plays a scene

Some entrance records do more than fade before their `0x3F`. `map03` `P2[13]`,
the door to the Soren camp (`son`), flies the party there: camera moves, the
Soren growing from nothing (`4C 40`) and rising for `0x2D0` vsyncs (`4C 42`),
then the scene change. Retail runs it as it runs every entrance record, from the
crossing (`FUN_801D1EC4`, `FUN_8003BDE0`).

The port's entity SM keeps only the `0x3F`, so `SceneHost::tick` first checks the
record's path (`RecordPathTrace::staged`: any instruction besides flag
operations, jumps, music and colour tweens). A staged record is installed as the
scene timeline and its own `0x3F` leaves the overworld. Three things follow the
script there as they do in a town: the placements' generic ramps tick
(`World::tick_npc_heading_ramps`), the scene is drawn through the scripted shot,
and the ground mist takes that shot's depth scale (`World::field_fx_view`).
Pin: `the_entrance_to_the_soren_camp_plays_its_flight_first`
(`crates/engine-scene-host/tests/overworld_portal_branches_disc.rs`).

<a id="talk-to-the-action-button"></a>

## Talking with the action button

The action button works on the overworld as it does in a town. The frame driver `FUN_801D1344`
runs the field overlay's pad controller `FUN_801D01B0`, so the button is the field's interaction
probe `FUN_801CF9F4`: one compass point 64 units ahead of the player along its facing, box-tested
at ±72 against every placed actor. A hit passes the touched placement's own partition-1 record to
the dialog SM `FUN_80039B7C`, which resumes it past its spawn section's `0x21`. A town NPC or a
casino cabinet is dispatched the same way
([`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)).

On a confirm press with no box up, the port's `World::world_map_record_talk_slot` asks
`World::field_interact_probe_slot` for a placement carrying an installed interaction record. A hit
posts `World::trigger_field_interact` on it, and `tick_world_map` steps
`World::drive_inline_dialogue`, the field's talk runner. The probe reads the placements' **live**
positions (`World::npcs.positions`) and not their static spawns: most overworld talk placements
spawn in the off-map hide box and are moved or left there by their spawn section, and `map02`
`P1[6]` (a direction sign) is moved by its own `23 53 49`.

The [fishing signboards](case-notes.md#fishing-signboards) are the records this path mainly
serves.
