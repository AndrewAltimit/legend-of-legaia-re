# World map: the entity tick and encounters

Part of [the world map subsystem](../world-map.md): the entity tick, encounter records, the port, auto-engage, the crossing frame and talk-to.

## `FUN_801DA51C` - world map entity tick

Entry: `(entity_ptr)`. 724 bytes / 181 instructions (a 65-instruction print
stops at the `jr v0` and is a truncation). A 5-state dispatcher on
`entity[+0x8A]` (jump table at `0x801CEC28`), called once per entity per frame
through the actor list's tick pointer. It is the **encounter -> battle
hand-off**. Scene and town transitions are not here; they are the field-VM
`0x3F` op ([scene destinations](scenes.md#scene-destinations)).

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

With `_DAT_8007B868 == 0`, before it dispatches on the state, it calls
`FUN_800243F0` (`0x801DA548`) - the per-frame **BGM / asset poller**, which
resolves the pending BGM id to a PROT slot
([`asset-loader.md`](../asset-loader.md#music--sfx-selection-bgm-lookup)), not a
location resolver. Its return is the second argument of the state-0 roll
`FUN_801D9E1C`, which rolls only on a non-zero one (`0x801DA16C`). The
poller's return starts at `-1` (`0x80024400`) and is `0` on one arm only
(`0x80024C60`, after `FUN_80052770` answers `0`). The port is
`world_map_entity::step` (`WorldMapEntityHost::bgm_poll`), held to the
routine by the `world_map_entity` differential.

### Encounter-record installation

State 1 (`0x801DA620..0x801DA678`) populates the global formation cell from
the record at `entity[+0x94]`:

1. Clear the 4-slot formation array at `0x8007BD0C..0x8007BD0F` (slots 3, 2,
   1, then 0 - slot 0 in the delay slot of `JAL 0x801DE190`).
2. Read `monster_count = entity[+0x94][+0x3]`.
3. Copy `entity[+0x94][+0x4 .. +0x4 + monster_count]` into the cell.

The same invocation clears `entity[+0x94]`, sets `entity[+0x88] = 0`, advances
`entity[+0x8A]` to `2`, and **falls through** into the `case 2/3` arm, which
writes `_DAT_8007B83C = 8` (the game-mode hand-off that launches the battle),
sets `entity[+0x8A] = 4`, and clears the `0x80000` "encounter active" flag on
the player context (`_DAT_8007C364[+0x10]`, raised by state 1). So formation
install and battle launch happen in one tick.

State 0 reaches state 1 through the random roll `FUN_801D9E1C` (which sets
`+0x88` / `+0x8A` / `+0x94` from the rolled formation) or, in a 0%-random town
like `town01`, through a scripted advance from the scene's interaction
bytecode.

The carrier is a **dedicated field entity**, not the player context: the
routine reads `param_1[+0x8A]` / `param_1[+0x94]` but writes the `0x80000`
flag onto `_DAT_8007C364` separately, and the player object (`0x80083794`)
carries no `+0x8A` / `+0x94` state. It is one of the scene's MAN-placed
entities.

`entity[+0x94]` is set by field-VM op handlers in the dispatcher
`FUN_801DE840` ([`script-vm.md`](../script-vm.md)): the family at `0x801DEEDC` /
`0x801DEF08` / `0x801DEFA0` / `0x801DF038` / `0x801DF3FC` / `0x801E1C38` /
`0x801E1F44` / `0x801E21C0`. Each is a different "trigger encounter on
actor X" op, and all share the clause:

```mips
sw   <record_ptr>, 0x94(<actor>)
sh   $zero,         0x54(<actor>)
ori  $tmp, $tmp, 0x400      ; raise "encounter armed" flag in actor[+0x10]
sw   $tmp,         0x10(<actor>)
```

The record format is in [`formats/encounter.md`](../../formats/encounter.md). The
formation cell at `0x8007BD0C` is the input to the battle-scene loader
`FUN_800520F0`; the adjacent byte `0x8007BD11` selects between **raw TOC**
entries `0x367` and `0x36D` - extraction entries 869 and 875, the paired
battle stage packs
([`battle.md`](../battle.md#battle-scene-loader-fun_800520f0)).

### From-scratch port - both overworld and field

The port is `legaia_engine_field::world_map_entity::step` (host trait
`WorldMapEntityHost`). `legaia_engine_core::World` ticks it in two modes:

- **`SceneMode::WorldMap`** (`tick_world_map`): one `WorldMapEntityCtx` per
  installed overworld entity. The Idle state's encounter latches the
  configured formation, which the world resolves into a battle through the
  same `formation_table` machinery as a field encounter, tagged through
  `World::battle.return_mode` to return to the overworld.
- **`SceneMode::Field`** (`tick_field_carriers`): the scene's MAN-placed
  carriers, derived from the MAN (`man_field_scripts::derive_field_carriers`,
  `World::install_field_carriers_from_man`). A
  `FieldCarrierConfig::ScriptedEncounter { formation_id }` sits Idle (towns
  run a 0% rate, so it never self-fires). Talking to the carrier's placement -
  a button press, not a field-VM opcode - arms the engage, and accepting the
  prompt (the `0x4C` n5 sub-4 dialog dismiss) calls
  `World::engage_field_carrier`. The next tick runs the state-1 body
  (`on_activating`) and the `case 2/3` fall-through (`on_scene_transition`),
  resolving the carrier's MAN formation by index and flipping Field ->
  Battle. The Rim Elm Tetsu fight is `formation_id` 4: the carrier is
  `town01`'s `P1` placement at tile `(76, 65)`, model `0x6A`, installed by the
  scripted-battle op `3E FF 04`.

Each overworld entity carries an optional role
(`engine-core::world::WorldMapEntityConfig`, paired by index with the SM list,
installed via `install_world_map_entities_with_configs`). Entities without a
config fall back to the shared formation and a generic interaction.

- **`EncounterZone { formation_id }`** - spawns its own formation when it
  fires, instead of the map-wide shared one.
- **`MinigameDoor { sub_id, slot }`** - a placement whose record carries a
  genuine `0x3E` (`op0 - 100`, a *code-overlay* selector, never a map id). On
  the three overworld scenes the only such placements are the `map02` /
  `map03` fishing signboards (`sub_id 0`); `slot` is the placement index its
  interaction record is installed under. A door with a record is **talk-to**:
  the action button runs the record ([below](#talk-to-the-action-button)) and
  the record's own `0x3E` arms the mode-24 warp. Engaging the entity directly
  (`World::engage_world_map_entity`) drives the SM to its transition state,
  which arms the same warp (`World::arm_minigame_warp` +
  `World::minigames.pending_warp`); that path remains only for a door with no
  record and for the simplified-dialogue mode, which has no runner. It raises
  no transition event.
- **`OverworldPortal { scene_name, index, entry_x, entry_z, dir }`** - a town
  or dungeon entrance, sourced from the `.MAP` walk-on tile trigger -> MAN
  `P2` record -> `0x3F` bridge (`man_field_scripts::overworld_portal_sites`).
  The kingdom hubs have **no** partition-1 door placements: each gate-1 kind-1
  tile trigger references a `P2` record whose `0x3F` carries the destination
  scene name and arrival tile. Engaging it surfaces
  `FieldEvent::WorldMapTransition { dest_index, slot }` (its only producer),
  where `slot` points back at the config and `dest_index` echoes the `0x3F`
  index. No `MapIdResolver` is involved on any overworld path.
- **`Npc { interact_id, text_id, inline }`** - surfaces
  `FieldEvent::FieldInteract`. `inline` is the record's inline dialog-text
  block ([NPC dialogue text source](entrance-gating.md#npc-dialogue-text-source)). With the field-VM dialogue
  runner on, an NPC is talked to through the action-button probe like any
  other placement ([below](#talk-to-the-action-button)). The simplified
  dialogue mode instead opens `inline` (sets `World::dialog.current` and emits
  `FieldEvent::OpenDialog`) when the player presses confirm within one tile of
  the entity's static spawn, and dismisses it on the next confirm / cancel.
  `text_id` is `None` from the MAN classifier; the inline block is the text
  source.

`WorldMapTransition` is emitted by the SM's `on_scene_transition` and
**drained by `SceneHost::tick`**, which loads the portal's `scene_name` (field
or world map) and seats the player at the entry tile - the same arrival
semantics as the named warp.

The "player walking" gate that suppresses the talk / interaction path reads
the d-pad direction bits, the same bits locomotion consumes - not the face
buttons.

### Auto-engage on walk-over

Portals fire themselves. `World::auto_engage_world_map_portals` runs each
`tick_world_map`, after locomotion and before the entity-SM step: any walk-onto
entity (`OverworldPortal`, or a `MinigameDoor` with no interaction record to
run) whose placement tile (`pos >> 7`) matches the player's tile is driven to
its transition state, so the same tick's SM step surfaces the transition and
the host loads the destination. Only `Idle` portals are engaged, so a portal
fires once per visit. NPCs and record-bearing doors are talk-to and are not
auto-engaged. This is the port's stand-in for retail's per-tile trigger
lookup.

### The crossing frame

Retail spawns the entrance's `P2` record on the pass the player lands on the
trigger tile, and a simple entrance record (`flags, B1 F8 13, 34 05 FF FF FF
41 00, 3F .., 26 FF FF`) runs straight to its `0x3F` in that same pass. A
per-vsync film of a `map01` -> `town0c` crossing
([`autorun_entrance_film.lua`](../../../scripts/pcsx-redux/autorun_entrance_film.lua),
state `overworld_into_town_man_load`, Down held throughout) reads:

| Vsync after the crossing | Retail |
|---|---|
| `0` | Player at `z = 3198`, the first seat inside tile `24`; engaged bit `+0x10 & 0x80000` up; the colour tween's actor at `_DAT_8007B62C`; scene label already `town0c` |
| `3` | The streaming actor seeds its countdown (`gp+0x710 = 0x46`), down `3` a pass |
| `12` | The subtractive white wash starts to darken the frame |
| `33` | The frame is black |
| `~76` | The countdown goes negative and MAIN INIT runs (game mode `2`) |

The player does not move again after the crossing: the parked record keeps
the engaged bit up, so `FUN_801D01B0` refuses every frame of the held d-pad.

The port follows the same timeline. The crossing tick's SM step raises the
transition; `SceneHost::tick` parks it behind the streaming actor and runs the
record's exit fade (the last op-`0x34` sub-0 on the record's path,
`RecordPathTrace::fades`, through `World::run_screen_effect_colour`) on that
tick; and `step_world_map_locomotion` refuses while
`World::scene_change_in_flight`. On the same state and pad the engine stands
at `z = 3198` from the crossing tick to the commit, the wash reaches full
`57` ticks later, and the scene commits `72` ticks after the crossing (the
hold's countdown, without the disc stream). Pin:
`overworld_entrance_stops_the_player_and_fades_on_the_crossing`
(`crates/engine-scene-host/tests/scene_round_trip_disc.rs`). Without the gate
and the fade the port walked on under the parked change and cut to the town
with no fade.

### Talk-to: the action button

The overworld frame driver `FUN_801D1344` runs the field overlay's pad
controller `FUN_801D01B0`, so the overworld's action button is the field's
interaction probe `FUN_801CF9F4`: one compass point 64 units ahead of the
player along its facing, box-tested at ±72 against every placed actor. A hit
hands the touched placement's own partition-1 record to the dialog SM
`FUN_80039B7C`, which resumes it past its spawn section's `0x21` - the same
dispatch a town NPC or a casino cabinet gets
([`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)).

The port runs the same path. On a confirm press with no box up,
`World::world_map_record_talk_slot` asks `World::field_interact_probe_slot`
for a placement carrying an installed interaction record; a hit posts
`World::trigger_field_interact` on it and `tick_world_map` steps
`World::drive_inline_dialogue`, the field's talk runner. The probe reads the
placements' **live** seats (`World::npcs.positions`), not their static
spawns: most overworld talk placements spawn in the off-map hide box and are
seated or left parked by their spawn section, and `map02` `P1[6]` (a
direction sign) is seated by its own `23 53 49`.

The fishing signboards are records of this shape, and stand as placed actors
beside their pools: drawn while the actor cull `FUN_801D79E8` keeps `+0x10`
bit 1 down, as the carts and the floating castle are. `map03` `P1[19]`, from
its interaction cursor:

| Step | Ops | Effect |
|---|---|---|
| Frozen lake | `73 78 ..` | System flag `0x378` clear: a two-line refusal, then the talk ends. Set: on to the tackle checks. |
| Rod | `4C DC A0..A2` | Party holds no rod `0xA0..0xA2` (bag or equipment): a refusal. |
| Lure | `4C DC 9D..9F` | No lure `0x9D..0x9F`: a refusal. |
| Prompt | `1F ..`, `2A` | The fishing-spot line and a two-row picker. The second row ends the talk. |
| Fade | `34 01 FF FF FF 28`, `4A 30` | A white screen fade, then a 48-frame wait. |
| Warp | `3E 64` | Mode-24 door warp, `sub_id 0` (fishing). |

`map02` `P1[7]` is the same record without the frozen-lake gate. Each
refusal ends on a jump back to the interaction entry, so the next press asks
again. Pins: `world_map_fishing_signboard_runs_its_record_into_fishing` and
`world_map_fishing_signboard_refuses_frozen_lake_and_no_rod`
(`crates/engine-session/tests/world_map_live.rs`).

`SceneHost::enter_world_map_scene` seeds one portal per bridge site at its
trigger-tile centre.
