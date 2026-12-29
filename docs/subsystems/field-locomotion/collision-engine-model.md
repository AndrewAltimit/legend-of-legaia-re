# Field locomotion: the port's collision model

Part of [field locomotion](../field-locomotion.md): how the port models the probes.

The port's collision is the same per-axis stepper over the same tables. What each host runs by default, and what is still approximate:

| Retail piece | Port | Status |
|---|---|---|
| Sub-cell derivation, `FUN_801D56C4` | `World::field_tile_is_wall` | Exact, including both `& 0x7F` wraps. The quadrant formula is verified against the decomp for all four parities. |
| Three-probe wall footprint | `World::field_dir_blocked` over `DAT_801f2214`, enabled by `World::locomotion.leading_edge_wall_probes` | On in `play-window` and the browser play page. `play-window --no-edge-collision` (and the bare `World` default the oracles and BFS nav drivers use) falls back to a single candidate-centre test, which walks deeper into walls. |
| Moving-actor arm of `FUN_801cfc40` | `World::field_actor_dir_blocked`: the three `DAT_801f21b4` probes against every placement channel whose `+0x10 & 1` is clear and which the cull kernel leaves visible (`World::field_moving_actor_centres`), at its live position, +-40 box | Gated by `World::npcs.solid`, on in both play hosts; `play-window --no-solid-npcs` clears it. The player rests 102 units short of an NPC head-on. |
| Static-prop arm | One `FieldPropCollider` row per `.MAP` placement, built by `SceneHost::install_field_props` | Always on. A head-on press rests 142 units short of a prop centre. |
| `flags & 3` skip | `FieldPropCollider::solid = false` once the prop's script runs `31 00` | Modelled. |
| Bit-4 auto-post | `World::props.pending_touch` on the refused step | Modelled. |
| Facing interact probe | `World::field_interact_probe_slot` (radius-64 compass point, +-72 box), driven by `World::tick_field_interaction_probe`, which opens the dialogue through `World::trigger_field_interact` | Modelled. The sector index adds a half-turn for the engine's heading convention. The face-the-NPC turn (`World::face_field_npc`) uses float `atan2` where retail uses its arctan LUT. A `World::dialog.input_consumed` per-tick guard keeps the dismissing press from racing the field VM's `0x4C` dialog poll. |
| Touch post `FUN_801d5b5c` | engaged flag, parked-script resume (`world/prop_interact.rs`), facing save / restore | Modelled except the touch counters (see [Parts the port does not model yet](../field-locomotion.md#open)). |
| `FUN_801cfc40`'s `+0x98` link bookkeeping and the table-full delegation | - | Not modelled; no return value depends on them. |

<a id="captures-the-wall-model-rests-on"></a>

## Captures behind the wall model

Two cheat-free Rim Elm wall-press captures (scenarios `rimelm_wall_press_left` / `rimelm_wall_press_down`, parked in the `town0c` variant, whose `.MAP` is byte-identical to `town01`'s) pin the derivation; disc-gated `parity/tests/field_collision_discriminator.rs`:

- **Down press** (world `Z-`): the player rests at `(3386, 2606)`, whose plain floor-indexed cell `(26, 20)` is an all-quads wall byte. Under the biased read that byte covers `z` in `[2432, 2560)`, one tile north, exactly where the `Z-` probe (`z-48 = 2558`) blocks: blocked while `z <= 2607`, resting at 2606 on the even step parity. Plain floor indexing is refuted.
- **Left press**: the player rests at `(1838, 2526)` against the full-height wall column at grid col 13; the probe `x-47 = 1791` reads the column's last wall sub-cell, and one 2-unit step shallower reads clear.
- With `leading_edge_wall_probes` set, the engine stepper over each capture's live grid reproduces the retail rest **byte-exactly** (`*_engine_rest_matches_retail`), and so does a real `BootSession::enter_field_live` scene entry walked through the pad path (`*_full_scene_rest_matches_retail`). The candidate-centre fallback demonstrably walks deeper.
- **`rimelm_npc_press_tetsu`** pins the NPC class: with the player pressed into the sparring partner, the mutual `+0x98` link is live both ways and Tetsu's `+0x10 = 0x08020884` carries the `0x20000` moving-class bit. Village NPCs take the bit-1 arm. `npc_press_pins_moving_actor_arm` asserts the link, the class, and the rest; the captured press-rest position also talks to Tetsu through the interact probe (`interaction_probe_matches_tetsu_capture_geometry` in `engine-core`'s world tests).

## Placed props

`Scene::field_object_placements` returns exactly the collision-actor spawns (the placed flag `0x4` is the spawn gate; flag `0x11` / `0x12` / `0x13` records are the terrain layer), each with its `collider_x` / `collider_z` box centre (`legaia_scene_formats::field_objects::collision_footprint_offset`).

Each row is classed by its bind record's spawn-prologue `0x31` ops (`interact` / `moving_box` / born-exempt). A placement the **window sweep** creates (anchor cell without `CELL_BIND_OWNED`) is built non-solid: `FUN_801D7B50` puts it on the `+0x24` list, which no collision routine reads, so retail walks through it. Octam's gondola is one - `ropeway` `P2[6]` seats the player on its footprint.

<a id="prop-bind-records-run-through-the-field-vm"></a>

## Prop bind records

A static-class touch or an interact-class confirm press (`World::field_interact_prop_anchor`) starts `World::start_prop_interaction`: the bind record runs through the inline field-VM runner from the prop's parked cursor (`PropAnimState::parked_pc`, the engine's `actor+0x9E`), with the context bridged to the prop actor - `ctx.local_flags` is `+0x62`, `ctx.flags` is `+0x10`, `ctx.field_6a` is `+0x6A`.

Waitable ops (`2D 08` until the anim tick latches the clip end, `4A` frame waits) park the run; `0x1F` segments open the real dialog panel (name escapes via `OwnedDialogPanel::substitutions`); `39` GIVE_ITEM grants through the host; the raw `21` ends the interaction and re-parks the record. The player's movement lock is held for the run.

A touch's run takes its first slice in the tick that posted it. Retail's player tick runs ahead of every placed object in the pass (scene init tail-appends partition-1 actors, then the props: `0x8003B8D4`, `0x8003B908`), so the touched object's dialog SM `FUN_80039B7C` runs later in the pass whose walk posted the touch, and a record that ends on its first `0x21` clears the lock (`0x80039EF8`) before the next walk.

The engine walks every vsync and steps records on game frames, so a touch can land between game frames; its first slice runs there anyway. Left to the next game frame, the lock held that frame's walk, and sliding along `town01`'s door at `(22, 18)` (bind record `P0[4]`, `25 21 21`, which pushes back and ends) went at half speed. Disc-gated: `engine-session/tests/town01_door_slide_disc.rs`.

The record's own MOVE_TO (`23 <x> <z>`, no target byte) seats the prop actor itself - the op's non-player arm stores the tile into the executing actor (`0x801DECAC`). Retail's executing actor is the object, so the one write moves what is drawn and what is collided with. The port runs the record on a context of its own, so the seat goes onto the object's bind channel, which the draw reads, and the contact box and collider rows follow it (`World::seat_own_object`).

`vozz` P0[1] is bound to every thicket of Crystal Grass across East Voz's paths: examined while `0x079` (the Weed Hammer) is up, it plays its cue, waits and runs `23 7F 7F`, and the thicket is on the hide tile, out of the draw and out of the player's way. Each placement is its own actor, so each thicket is cut on its own. Nothing latches the cut, so a thicket stands again when the scene is entered again. A seat that moved only the collider rows let the player walk through a thicket still drawn where it stood. Disc-gated: `engine-scene-host/tests/vozz_crystal_grass_disc.rs`.

A move made **from another context** carries the box too. `FUN_801CFC40` centres a static-class box on the actor's live `+0x14` / `+0x18` plus the record's footprint offset (`0x801CFCF4..0x801CFD6C`), so whatever seats the object's actor - a cross-context `A3 <obj> <x> <z>`, a `4C C3` re-seat, a park at the hide box - moves what the player collides with on the same frame it moves what is drawn. The engine carries each placement's rows by its object-bind channel's displacement from the bind seat, the displacement the draw reads (`World::sync_prop_colliders_to_object_actors`, once per field tick).

`nilboa`'s ice gate `P0[4]` is an example: the beat that raises `0x456` re-seats it off the walkable map, and a row left at the `.MAP` seat kept the way west to Koru shut until the scene was entered again.

Disc-gated `engine-scene-host/tests/field_prop_anim_disc.rs`: a closed door blocks at the retail standoff, opens on the blocked step's touch and stops blocking via its `31 00`; the cupboard blocks silently, opens only on interact, grants once under its `70 xx` guard, and swings shut when the box is dismissed.

## Walk-touch events

`man_field_scripts::placement_walk_touch_event` classifies each non-parked placement's script: a genuine `0x3E` door-warp (`Warp`, gated by `is_genuine_warp` to `op0` in `100..=106`, the mode-24 minigame sub-ids - see [`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)), or a cross-context `0x23` into the player channel `0xF8` (`PlayerMoveTo` - an intra-scene teleport).

`World::check_field_walk_touch` tests contact with the **same forward probe points that block movement** (plus a stand-inside fallback) against the placement's +-80 box and posts once per contact through `trigger_field_interact`, so a solid doorway object fires while the player stands pressed against it.

The contact posts on the probe's result bit `4` alone (`0x801D0750`), and every partition-1 actor carries `0x20000`, which answers bit `1` ([collision.md](collision.md)). So a placement whose live flags hold `0x40020000` blocks the step and posts nothing: its record waits for the button. A casino clerk, a cabinet and `cave01`'s Piuras, whose records move the player or enter a minigame, all belong to that class *(disassembly)*. The class is read on every step, so an actor whose record drops it under a player already pressed against it is touched at once, without a step back.

A `.MAP` object bind applies no decoded effect at all: every one is a bank entry, and its contact resumes its record through the prop runner (see [Engine port of the doors](doorways.md#engine-port-of-the-doors)). What is left to the decoded effect is the contact of a placement whose script has dropped that class. There, `PlayerMoveTo` and `SpawnRecord` apply; a `Warp` applies none, because retail's contact only resumes the record. The warp runs when the record's own `0x3E` arm is reached from the button probe.

Disc-gated: `engine-core/tests/field_walk_touch_disc.rs` (koin1 cabinets and cave01 Piuras, neither of which posts) and `engine-shell/tests/casino_floor_softlock.rs`, which walks the player into every koin1 cabinet and NPC from four sides and asserts the scene mode never leaves the field. (koin1 seats its NPCs inside neighbouring cabinets' +-`0x50` boxes, so the two inputs overlap; leaving a minigame is an engine affordance, [`engine.md`](../engine.md#fidelity-and-enhancements).)

<a id="door-placements-are-probe-able"></a>

## Door placements

Retail runs the touched placement's record through the dialog SM whatever it contains ([`script-vm/dialogue.md`](../script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)), so `install_field_carriers_from_man` seeds a `World::npcs.dialog_prologue` entry for every genuine `0x3E` placement as well as every talk NPC, and `field_interact_probe_slot` admits those slots off their walk-touch anchors. Disc-gated: `engine-core/tests/placement_interact_disc.rs`.

<a id="a-talk-proxy-answers-for-the-actor-it-touches"></a>

## Talk proxies

An undrawn placement can stand in for a speaker the probe cannot reach: its interaction raises the other actor's touched mark (`B1 <id> 08`), and the context runner `FUN_80039B7C` then steps that actor's record. The port reads such placements at scene entry (`placement_talk_proxy_target`). `concnow` P1[26] is the gate guards' proxy. Disc-gated: `engine-scene-host/tests/talk_proxy_disc.rs`.

Some proxies hand the talk on only when a test holds. `ropeway` P1[22], [23], [26], [27], [56] and [57] and `ropeway2` P1[21], [22], [25], [26], [63] and [64] test the player's tile against two boxes first, so a press from the wrong side of the counter does nothing. `balden` and `balden2` P1[24] test story flag `0x5AB`, and `uru` P1[8..=14] carry text of their own on the other arm; those run as ordinary talk records. The proxy's box stands where the actor stands, not on the tile its record header names: a spawn section can have moved it.

<a id="a-shop-counter-is-a-talk-proxy-too"></a>

## Shop counters

Market keepers stand a tile behind their counters, out of the probe's reach from the front, and the counter is a placed object of the interact class (`31 1E`) whose bind record carries the same `B1 <keeper> 08`. The probe meets the counter's own 80-unit box, the touch post runs the counter's record, and the mark it raises makes the context runner step the keeper's conversation, so the shop opens from in front of the counter. `dolk2` P0[26..=28] serve P1[11..=13] (arms, items, inn); `geremi`, `retock`, `ropeway` and `station` carry the same shape. Port: a prop run hands the press to the marked placement (`FieldPropState::proxy_talk`). Disc-gated: `engine-session/tests/dolk2_counter_talk_proxy_disc.rs`.

<a id="a-prop-record-that-walks-the-player-carries-them"></a>

## Prop records that walk the player

A cross-context walk-to-tile on the player (`C7 F8 <tx> <tz> <mode>`) parks the calling record until the walk kernel lands the player (`FUN_801DE840` `0x801DF034..0x801DF044`, `FUN_8003774C` case `0x47`); the prop run arms the same player leg the cutscene timeline does and resumes on arrival.

`taiku` P0[6], Zora Castle's lift, walks the player onto its platform and off the far side this way. A door bind whose record also teleports the player keeps its decoded `MoveTo` and plays no walk leg on top of it (`tower`'s floor doors). Disc-gated: `engine-scene-host/tests/prop_ride_player_walk_disc.rs`.

<a id="a-prop-record-that-turns-the-player-turns-them"></a>

## Prop records that turn the player

An acquire on the player (`CC F8 85|8E|8F <lo> <hi> <bind>`) hands the player the walk kernel's FaceTarget leg toward the actor bind and lets the record run on; the record's next op on the player waits until the leg's terminal frame (`0x801E2148..0x801E21DC`, the halted-target early-out `0x801DE90C..0x801DE944`). A turn on the player (`B8 F8 <dir> <frames>`) with a budget parks the record on the RotateToAngle leg; a zero budget writes the compass heading at once. The prop runner arms the talk runner's legs (`InlineDialogue::face_ramp`, `InlineDialogue::player_turn`).

`vell`'s Bridge Grass turns Vahn toward the grass (`CC F8 85 14 00 01`) after the walk-in and toward Noa (`CC F8 85 1A 00 09`) during the first examine, and the growth shot turns him to compass `4` (`B8 F8 84 34`). Stepped on a stand-in context, he kept the heading the walk-in left him with for the whole cutscene. Disc-gated: `engine-session/tests/vell_bridge_grass_disc.rs`.

The census `engine-scene/tests/prop_record_actor_ops_disc.rs` lists every object-record body that turns the player or writes its own object: `B8 F8` turns in Rim Elm's and Uru's doors, `tower`'s floor doors, `balden`, `bylon` and others, `CC F8 85` acquires at `jiji`'s and `dolk`'s counters, `nilboa`, `stone` and `taiku`, and the own `4B` arms of `stone`'s four keys (`P0[2..=5]`). `engine-session/tests/prop_player_turn_spot_disc.rs` plays two of them: `taiku` `P0[9]` turns the player to compass `4` over 15 frames and then toward an actor, and `jiji`'s inn counter turns the player toward the keeper before the greeting.

<a id="a-prop-record-that-walks-or-turns-another-actor-runs-on-past-it"></a>

## Prop records that move another actor

A walk on an NPC (`C7 <id> <tx> <tz> <mode>`, a `B7` / `C1` compass leg), a timed turn (`B8 <id> <dir> <frames>`) or an acquire (`CC <id> 85 ..`) parks that actor (`+0x10 |= 0x400`) and lets the caller run on; the caller's next op on the same actor waits at the dispatcher's halted-target early-out (`0x801DE90C..0x801DE944`) until the walk kernel's terminal frame clears the bit (`FUN_8003774C`).

The prop runner plays the leg on the placement the id resolves to (`World::run_placement_motion_op`): a compass walk on its glide leg, a walk-to-tile on its scripted walk (the mode byte's speed and approach; the hide tile `(127, 127)` seats at once), a turn or face-at on its rotate or face leg. The record runs on, and an op aimed at a placement with a leg still in flight - or landed on this game frame - parks the run until the kernel lands it (`World::npc_leg_in_flight`; the halt clear `B2 <id> 0A` is exempt).

A seat aimed at a placement (`A3 <id> x z`, `CC <id> 51 ..`) runs on the placement's context and moves it at once, and so does every `CC <id> ..` sub-op on the [resolved actor](../script-vm-menuctrl.md#which-sub-ops-act-on-the-resolved-actor) - scale, height, look turn, tint, the player copy - in the prop runner and the talk runner alike. An op whose id no placement or object answers still runs on the record's own context, keeping the record's own halt state across it.

`jiji`'s counters (P0[5], P0[7], P0[8]) open on a box test of the player, walk and turn their keeper, and then greet. When the prop runner stepped the walk on the record's own context, the keeper never moved and the walk's halt bit landed on the record: the record held at its next op on the keeper until the park timeout, and each touch held the player for the timeout and greeted no one. Disc-gated: `engine-scene-host/tests/prop_run_npc_walk_disc.rs`, which greets with the keeper at the counter tile `(88, 30)`, runs the greeting to its end and greets again.

<a id="a-prop-record-that-animates-another-actor"></a>

<a id="a-prop-record-that-animates-another-actor-writes-that-actors-words"></a>

## Prop records that animate another actor

An `A2 <id> <clip>` ExecMove, a clip-control `AB` / `AC` / `AD <id> <bit>` and a class-bit `B1` / `B2 <id> <bit>` aimed at a placement resolve, as every cross-context id does, to the actor whose `+0x50` holds it (`FUN_8003C83C`), so they write the NPC's `+0x5C`, `+0x62` and `+0x10`, and an `AD <id> 08` waits on the NPC's own clip latching its end (`FUN_800204F8`). The prop runner steps them on the placement's channel context with the channel marked executing, as a spawned record does; the retire (`3`), engage (`8`) and halt (`0xA`) bits keep their own paths, and an end-latch wait on an NPC with no clip cursor is taken as a clip of no length.

`koin3`'s dance-hall door is the case that shows it. The door object (`P0[3]`) tests `0x428` / `0x42F`: either set, it swings itself open (`2C 07`, `2C 01`, `2B 03`, `31 00`) and the doorman (`P1[2]`, id `0x26`) steps aside; both clear, the doorman steps into the doorway (`A2 26 35`), the player is glided back (`C1 F8 00 C1`), the doorman steps back (`A2 26 33`), and the door does not move.

That arm carries no text: the Gold Card exchange is the doorman's own talk, whose Yes arm checks the bag for item `0x9C` (`4C DC 9C ..`) and raises `0x42F`. The doorman's `AC 26 01` (hold off) and `AC 26 03` (clamp off) must land on the doorman: stepped on the door's own context they would land on the door's clip, and without the card the door would swing open and loop its swing while the doorman stood still.

The same shape - an object record driving a placement's clip or legs - is in `dolk`, `jiji`, `nilboa`, `stone`, `taiku` / `taiku2`, `vell` and Rim Elm's `P0[1]` (census: `engine-scene/tests/object_record_placement_ops_disc.rs`). Disc-gated: `engine-scene-host/tests/koin3_gold_card_door_disc.rs`, with and without the card.

## NPC motion

A villager's free-roam movement is its MAN tail-section-1 ambient stream (`FUN_80038158`); script-started legs step through the ported pursue VM (`FUN_8003774C`) in `World::tick_field_npc_motions`, one step per field tick, writing the live position back into `World::npcs.positions` so the collision and interact boxes follow. A placement's own `4C 51` ops are story-branch seats the entry pre-run applies, not a route. See [`motion-vm.md`](../motion-vm.md#field-npc-walking). Disc-gated: `engine-scene-host/tests/field_npc_motion_disc.rs`.

## Auto-navigation

`World::nav_step_toward(tx, tz, tol)` steps the player one frame toward a world target with the same per-axis collision but a world-space direction, returning `true` on arrival. A driver loops it along a BFS route over the collision grid - the v0.1 oracle's Battle leg walks from the spawn to the sparring partner and talks to it through the probe, which starts the Tetsu fight through the dialogue-accept auto-arm. (The partner's placement tile `(76,65)` is its post-tutorial spot; the opening repositions it next to Vahn - `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`.)
