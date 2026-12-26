# Field script VM: per-frame scheduling

Part of [the field script VM](../script-vm.md): the slice loop, a touch's first slice and which context an op runs on.

There is no scheduler above the VM: retail walks its actor lists in full every
frame and gives **every** live context one slice.

`FUN_8002519C` iterates the five lists at `_DAT_8007C34C..._DAT_8007C36C` once
per frame, dispatching each node through `jalr node[+0x0C]`. Field actors land
on `FUN_8003BC08`, which routes by the node's flag word `+0x10`: bit `0x100`
runs the field-VM slice (`FUN_80039B7C`), bit `0x400` the walk kernel
(`FUN_8003774C`), a non-zero `+0x80` the motion VM (`FUN_80038158`), and
`+0x5C > 0` / bit `0x1000` the animation clip driver (`FUN_800204F8`).

A "frame" here is a **game frame**, not a vsync. The walk runs once per pass of
the frame loop, and a pass spans the adaptive frame step `DAT_1F800393` vsyncs
(2 in a town or dungeon, 3 on the overworld and in heavy scenes, 4 at the
worst). A PCSX-Redux count of `FUN_801DE840` entries against vsyncs
([`autorun_field_script_cadence.lua`](../../../scripts/pcsx-redux/autorun_field_script_cadence.lua))
finds every dispatcher entry on a vsync the walk ran on, one walk every
`DAT_1F800393` vsyncs, across `bubu2`, `dolk2`, `jiji`, `map01`, `nilboa`,
`stone` (whose step moves between 3 and 4 inside the capture) and `town0b`. A
field scene never runs at step 1: the scene loader `FUN_801D6704` sets a minimum of 2. A script context therefore runs one slice every `DAT_1F800393`
vsyncs, and an op that times itself credits the step's worth at each visit
(op `0x4A` adds `DAT_1F800393` to `ctx[+0x54]`).

The port steps every script runner - the system script, spawned records, the
prop runner and the talk runner - on the game frames only
(`FrameClock::script_slice_due`). Three things run on the tick that comes, as
retail runs them inside the frame that caused them: a freshly loaded system
script's install slice, a freshly spawned record's first slice, and the
dialog box, which reads the pad every vsync. A park a record sits in (a
player arc, a walk leg, a halt-bit wait) resumes on the next game frame, not
on a vsync between two.

A record the install slice spawns inside a held field init is the exception
to the second: it gets no first slice there. The spawner `FUN_8003BDE0` only
links the record onto the actor list (`FUN_80020DE0`), and the record's first
slice is the actor walk `FUN_8002519C` reaching it; the field init
`FUN_801D6704` runs the slice from the MAN loader (`FUN_8003AEB0` ->
`FUN_8003AB2C`) and calls no actor walk, so the record first runs on the
first mode-`3` frame. The films read it so: the credits record `map01`
spawns behind `town0e` `P2[6]` leaves the player at `(16320, 16320)` while the screen is black and teleports him to `(12352, 3264)` on the first field frame, and
`uru` -> `urudre1` holds him at `(8256, 8256)` until its first frame. The port
installs such a record during the hold and steps it first on the field's
first tick (`SceneHost::install_pending_record_spawns`). Its words then land
behind the install slice's, which the hold parks until that tick
(`World::run_install_slice_in_load`), as retail's scratchpad writes land:
`map01`'s system script sets the overworld window (`46 24 EE F4 12 20`) and
the credits record widens it (`46 24 D7 F6 10 28`) for the walk-away, whose
`4020`-cell sweep runs every frame at step `4`
([a kingdom overworld's frame](../engine/frame-cost-terms.md#a-kingdom-overworlds-frame)).

The slice itself is the run-until-yield loop inside `FUN_80039B7C` (its
run-to-**text** sibling is `FUN_8003CF7C`): call `FUN_801DE840`, write the
returned PC back to `ctx[+0x9E]`, and repeat while the opcode byte still has
`(byte & 0x7F) >= 0x20`, stopping on opcode `0x21`, on a PC that did not
advance, or on a byte below the opcode range. So one frame runs *many* ops per
context, and a script yields for the frame only when an op says so.

The **scene system script** (the per-scene `P1[0]`, context id `0xFB`) is one
of those contexts, not an exception to them. `FUN_8003AB2C` allocates its
context at scene load, seats `ctx[+0x90]` on the record's script start and
`ctx[+0x9E]` on its first opcode, and then runs the same three-condition loop
inline - so a scene's whole entry prologue executes inside the load frame, and
its per-frame body (the tail that jumps back over a `0x21`) executes once per
frame thereafter. The install slice carries one extra gate the per-frame runner
does not: `0x8003AD18` enters the loop only when that first opcode is `0x24` or
`0x25`, so a record that starts with any other byte runs no slice in the load frame.
`town01`'s is the readable example: the prologue starts BGM
2016, clears the two story-flag banks, and 32 instructions later stops the BGM
again on a first visit, all before anything is drawn; the body that follows is
a 20-instruction loop of player bbox tests choosing the scene's camera
parameters. Stepping the system script one instruction per frame is therefore
wrong on both counts: the track would be audible and the camera zones would
update at 3 Hz. Port: `World::step_field_frame_slice`.

The same kind of install slice runs for every **placement** record (`FUN_8003A1E4`,
same `0x24`/`0x25` first-opcode gate), and its consequence for actors is
positional: a spawn prologue's `SysFlag.Test` chain picks an arm, and an arm
ending in an own-context move (`0x4C 0x51` NPC run, or a bare `0x23`) teleports
the actor off its header tile before the first frame draws. The header tile of
such a **flag-dispatched spawn** is only a staging square - town01 stages its
two running kids on the standing kids' exact tiles and immediately dispatches
them across town, and parks its dev flag-controller record the same way. A
consumer that reads the header tile without the pre-run draws coincident actor
pairs and dev records retail never shows. Static resolver (branch-following,
cold or supplied flags): `man_field_scripts::placement_spawn_relocation`,
applied by `npc_catalog`; the result is checked against the actor list of a live capture of a new game (`_DAT_8007C354`).

A spawn section can also end in a **compass walk on its own actor**. The
`0x37` / `0x41` arm halts the context and seats the op on `+0x94`, but it
hands back the PC past the op, and the load slice stops only on an executed
`0x21`, an unmoved PC or a sub-`0x20` byte (`0x8003A4C4..0x8003A4F4`), so it
runs on into the ops after the walk. The walk itself is the kernel's:
`FUN_8003BC08` runs `FUN_8003774C` on every tick the halt bit holds, and the end of the walk clears it. Shop and counter staff use it to stand on a tile corner
the `0x23` grid cannot name: `dolk` `P1[21]` is `25`, `23 64 4D`, `41 06 01`,
`38 80 00` - seated on tile `(100, 77)` at `(12864, 9920)`, then `0x40` units
along `+X` to `(12928, 9920)`, then turned to compass index `0`. The
ropeway's two shopkeepers (`41 05 01`, `+X +Z`) and `izumi` `P1[1]`
(`41 01 01` from its header tile, `-X -Z`) do the same. In retail RAM each node is at the walked position while `+0x8C` / `+0x8D` still contain the original tile. A parked placement's walk lands it one step short of the park seat:
`town01` `P1[36]` parks on `4C 51 7F 7F` and then runs `41 00 01`, so
retail holds it at `(16320, 16256)`. A talk record's own walk is the same
leg on the talker, and there the record does wait: the dispatcher refuses an
extended op whose resolved target carries `0x400` (`0x801DE90C..0x801DE944`;
a plain op branches past the test at `0x801DE88C`), so the talk's next op on
itself waits until the kernel lands it (`tunnelc`
`P1[4]`, Xain's `41 07 C1`). Port: the pre-run and the talk runner start the walk (`FieldNpcState::glide_legs`), `World::tick_field_npc_face_legs` steps it, and a talk waits on `InlineDialogue::own_turn` until it ends.

The load slice itself does not wait on its own walk. The refusal reads the
scene word `*(_DAT_801C6EA4) + 8` before the caller's id
(`0x801DE920..0x801DE930`) and lets the op through while it is non-zero, and
`FUN_8003AEB0` holds it at `1` around the whole spawn loop and the object
binds (`0x8003B73C`, dropped at `0x8003B928`); op `4C D2`'s respawn and op
`4C C3`'s re-seat raise it the same way. `suimon`'s Water Gate Controller
(`P1[4]`) depends on it: `41 05 01`, then `CC 0E 40 00 00 00 00` (render
scale `0`) and `B1 0E 15` (no drop shadow) on its own id, then the `0x21` that ends the slice before the talk text at `+0x28`. A retail capture
of the scene shows no figure at the controller. Port:
`FieldHaltHost::spawn_bracket`, set while `entry_prerun` or `object_prerun` is set; disc-gated test in `engine-scene-host/tests/suimon_controller_disc.rs`.

Two other spawn sections on the disc poke their own halted actor inside the
bracket, and both reach the same state a later frame would have given them.
`jagaroom`'s six statue triggers (`P1[2..=7]`) seat themselves with a
run-to-tile, aim the halt-acquire at their own id (`CC <self> 85 00 00 26`,
facing flat `0x26`) and raise their no-shadow bit (`B1 <self> 15`);
`jagaroom_field_door_hop` shows all six with `+0x10` bits 21 and 22 set and the halt bit clear, each facing that figure
(`engine-scene-host/tests/jagaroom_statue_spawn_disc.rs`). `geremi` `P1[58]`,
with `0x1C3` up, steps a compass leg (`41 02 01`) and then clears its
party-bank bit and binds scene clip `31` on its own id. A sweep of every
scene's entry under five flag sets finds no fourth record.

The partition-1 spawn loop itself runs only when the scene load actually
loaded a MAN. The field-scene initializer (`FUN_801D6704` in PROT 0897) passes
`a0 = loader mask & 4` to `FUN_8003AEB0` (`0x801D6D98`; bit `4` is the MAN
dispatch's return bit, [`asset-type.md`](../../formats/asset-type.md)), and
`FUN_8003AEB0` skips the `FUN_8003A1E4` loop at `0x8003B8A0` when it is zero,
while the scene system script (`FUN_8003AB2C`, `0x8003BAD8`) and the object
binds (`FUN_8003A55C`) run either way. So a spawn section's story-flag write
lands on every MAN-loading entry and on no same-scene reload that keeps the
MAN resident. `kor5`'s `P1[2]` `SET 0x619` shows both halves in captures: set
at the card-boot entry, then cleared by `P2[4]` and not set again in two reloads after battles.

Three consequences:

- **No budget, no round-robin.** Contexts are not time-sliced against each
  other; the list length is the only bound. A live capture of the opening
  chain shows ~30-40 nodes across the two populated lists, of which the ones
  carrying bit `0x100` each run their own slice every frame.
- **Text crawl and camera movers are separate actors.** The narration crawl roller
  (`FUN_80037174`) and the cutscene camera mover (`FUN_801DC0BC`) are ordinary actors in `_DAT_8007C34C` with their own tick functions, so they run in parallel with the script that spawned them - the script never blocks on
  either. See [`cutscene.md`](../cutscene.md).
- **Durations are display frames.** Op-`0x4A` `WAIT_FRAMES` adds
  `DAT_1F800393` - the adaptive frame-skip factor, i.e. the logic tick's `dt`
  in display frames - to `ctx[+0x54]` per visit, including the first, and passes on the first visit where the sum reaches the operand
  (`0x801E09CC..0x801E0A00`). A wait of `N` at step `s` therefore holds its
  context for `s * (ceil(N / s) - 1)` display frames: `N` to within one game
  frame, and never more. An engine that steps a context every vsync credits
  the step on the vsyncs that are game frames and nothing between them (see
  [`cutscene/record-pacing.md`](../cutscene/record-pacing.md)).

## A touch's first slice

The player's tick posts a touch and the touched record's context runs later in the same walk of the actor lists, so its first slice reads the held buttons of the same pass, `_DAT_8007B850`. `town01` P2[12] tests it first (`42 01 00 05 00`, Down) and makes the player hop off the ledge. The port runs that slice a tick after the touch, when the pad can have changed, so the record keeps the pad state of the touch tick (`CutsceneTimeline::touch_pad`) for its first slice.

The same walk puts the placements and the placed objects behind that slice. A spawned record links into list `0x8007C34C`, ahead of the placements' list `_DAT_8007C354` and the objects the scene init links behind them, so every actor the first slice binds or starts still takes its own tick in that pass.
The clip consumer `FUN_800204F8` re-points a new clip and steps it in the same call (`0x80020584..0x80020690`), and the `4C 51` op calls it (`0x801E1A98`) before `FUN_801D81E0` moves the actor to the end of the list, so the first frame of an actor placed this way shows two steps of its new clip.
`town01` P2[4] opens on a walk-on: its `CC 46 51 ..` seat reads cursor `32` on retail's first frame (rate `8`, step `2`), and its release of Vahn's front door (`AC 00 01`) puts the door's first step in the same pass, which times the record's `AD 00 08` spin on the door's end latch.

A touched record's poke of the player's clip (`A2 F8 <id>`) is the same consumer call (`sh v0,0x5e(s5)` then `jal 0x800204F8`, `0x801DEAAC..0x801DEAB4`), and the player's own tick has already run in that walk, so the bound clip takes exactly one step on the op's frame. `retock`'s innkeeper nods the player with `A2 F8 04` behind a picker confirm: retail's cursor reads `16` on that frame (rate `8`, step `2`) and the record's `AD F8 08` wait ends `14` vsyncs later. The talk runner steps the bound cursor and the drawn clip at the op (`World::step_inline_dialogue`); without the step the spin released a game frame late and the drawn clip trailed retail's through the nod.

The port runs a walk-on record's first slice after the world's frame, past the frame's clip ticks (`World::step_walk_on_first_slice`). A placement whose clip the slice binds takes the bind's step at the op and owes the frame's tick, which runs when the slice ends under the control word the slice left; a placed object the slice releases or binds takes its tick there too (`World::tick_late_started_props`). On a spawning crossing (`World::walk_on_spawn_due`) the placements' streams wait for that slice and run behind it, so a slice that raises the system lock or engages the player stands them on the spawn frame as retail's does ([NPC facing](../field-locomotion/npcs.md#which-writer-wins)).

A record op `44` spawns takes the same treatment in the frame that spawns it (`World::step_last_helper_in_spawn_pass`). `eddoman` `P2[7]`, the credits vignette, restarts flat `21`'s clip with `A2 15 0F` and waits on its end latch (`AD 15 08`). The op's own call of `FUN_800204F8` gives the clip one step and the placement's tick a second, so retail's cursor reads `32` on that frame (rate `8`, frame step `2`), and the pull-back behind the wait starts on retail's frame. Grade `disassembly` + `capture`.

## Which context an op runs on

Retail has one rule for every runner. The context runner hands the
dispatcher the executing actor's own context, and the prologue swaps an
extended op's resolved target into `s5` before the arm runs
(`0x801DE894..0x801DE8B4`). Every arm that touches an actor word addresses it
off `s5`, so the system script, a talk, a touched object's record and a
spawned record all write the actor the id byte names. A plain op writes the
executing actor; `0xF8` names the player object.

The port's runners route those ops case by case, and an op a runner does not
route runs on the context the runner stands on:

| Runner | Stands on | Ops redirected to the named actor |
|---|---|---|
| System script (`World::step_field`) | the `0xFB` context | seats, class bits, box tests, facings, and every actor-word op (`step_on_resolved_channel`) |
| Placement pre-run | the placement's own channel | every extended op with a resolved channel |
| Object-bind pre-run | the object's own channel | nothing |
| Talk (`World::step_inline_dialogue`) | a stand-in for the talker | the listed actor ops, object words, player legs, the talker's own actor words |
| Prop runner | a stand-in for the object | NPC actor words, object prop words, player legs |
| Spawned record / interaction | the record's own context | every extended op with a resolved channel |

The actor-word ops are the clip `22`, the clip-control word `2B` / `2C` /
`2D`, the morph arm `4B`, the ambient-tree install `34 3x` and the resolved-actor
`4C` sub-ops ([menu-ctrl table](../script-vm-menuctrl.md#which-sub-ops-act-on-the-resolved-actor)).
An op aimed at the player that no runner handles reaches the player through
`field_step_routed` or the VM's `player_cflag` hook: the scale `CC F8 40`,
the height and tilt words, the look turn, the clip rate `CC F8 41`, the
party-bank and height-law bits, the shadow-drop bit `B1 F8 15` and the
ambient install `B4 F8 3x`.

The disc-wide routing census
(`crates/engine-scene-host/tests/field_route_census_disc.rs`) enters every
field scene with an empty flag bank and with that of a late milestone (or all thirty-six flag
states), lets the system script and spawned records run, talks every talker
to the end of its talk and touches every prop, and lists each op a runner
stepped on its fall-through context. The routes it showed missing, each pinned
in `crates/engine-scene-host/tests/field_context_routing_disc.rs`:

- `koin1` `P1[0]` changes the models of six objects with `CC 02..07 50 <model>`, the
  stage's light rig over the hall (models `98..103`, none of them the mesh
  its object's `.MAP` draw carries); on the system context the objects kept
  their `.MAP` meshes and the stage stood dark.
- `town0e` `P1[0]` installs an ambient tree on each of four villagers
  (`B4 07 30 01` behind `CC 07 8C 05 00`); on the system context the trees
  staged at the system context's seat.
- `juui2`'s entry, `tunnelc`'s and the opening records of `opdeene`,
  `town01` and `cave01` raise or drop the player's shadow-suppress bit
  (`B1` / `B2 F8 15`, read by the shadow gate `0x8001BE20..0x8001BE48`);
  stepped on the issuing context, a collapsed player kept its blob. The field
  initializer allocates a fresh player on a load (`FUN_801D6704`
  `0x801D6D68..0x801D6D7C`), so the bit starts clear in every scene.
- A talk's `A2 <id> <clip>` re-points the named NPC's clip (`bubu1` `P1[22]`
  plays its helper's gestures with `A2 4F 09` / `A2 4F 17`); the talk timed
  the clip on a cursor nobody drew.
- A talk's own look turn (`bubu1` `P1[7]`, `CC 1E 45 ..` on its own id) turns
  the talker's head; keyed off the stand-in's party-bank bit it turned the
  player's.
- A talk's compass walk on the player (`C1 F8 02 82`, `bubu1` `P1[7]` and
  `doman` `P1[15]`) glides the player and pauses the talk until the glide ends.
- `suimon`'s Water Gate talk (`P1[4]`) plays the gate's clip with `A2 00 02`
  and moves the sluice objects with `CC 05..09 42 ..`.
- `bylon` `P1[47]`'s talk sets the player's clip rate with `CC F8 41 ..`.
- `town0b` `P1[36]`'s talk places object 8 with `CC 08 51 1C ..`, as the system script does.
- A talk's `AB` / `AC <id> <bit>` on a placement writes that placement's
  clip-control word, which its clip tick reads every frame, and not only the
  cursor the talk times its waits on (`balden` `P1[4]`, `AB 1C 01`). Behind
  the talker's own id it lands on the talker's bridged word, and a seat
  behind its own id (`balden` `P1[61]`, `A3 54 61 0F`) seats the talker.

- The player-aimed `B1 F8 0D` (the slow-fall class `0x2000`, which halves
  the floor glide; `town01` `P2[3]`) and `B1 F8 13` (the movement lock;
  `conc` `P1[9]` and `suimon` `P1[4]`, before a fade and a scene change) are written to the player's flag word.
- A talk's own clip rate (`4C 41`, `CC <own id> 41`; `doman` `P1[15]`,
  `koin3` `P1[25]`, `ropeway2` `P1[33]`) reaches the talker's channel, whose
  `+0x6A` its clip tick reads.

The one kind of site the census still lists is a talk's own `31 16` /
`32 16` (`+0x10 & 0x400000`), a bit nothing in the port reads.

The **install slice** comes first. When the scene loads, `FUN_8003AB2C`
runs `P1[0]` straight through the dispatcher (only when its first byte is
`0x24` / `0x25`) and leaves after the op it ran was `0x21`
(`0x8003AD58`), on a PC that did not move (`0x8003AD68`), or on a text byte
(`0x8003AD84`). The loader `FUN_8003AEB0` calls it (`0x8003BAD8`) after the
spawn loop, the object binds and the placing of the player (`0x8003BAA4..0x8003BAC4`, from `_DAT_80073EF4` / `_DAT_80073EF8`), so the
slice's `CD F8` box tests read the arrival seat. Everything after that `0x21` -
an entry's per-frame body, the region selector `0x19B..0x1AA`, an op-`0x44`
spawn placed in the body - waits for the SM's passes, and the first frame runs
the script's second pass.

The engine's scene entry hands the world on to its host's staging (the live
loop, a card load's hydration, a door's seat) before anything ticks, so the
slice runs at the head of the first tick
(`World::run_entry_script_install_slice`, from
`World::step_install_slice_ahead_of_records`), before the records and the player tick. That tick's own system pass is the script's second, as in the first frame of retail. Run as the tick's only pass, the engine stood one pass
behind retail for the whole visit. `balden`'s slice places `P1[62]` at tile
`(10, 105)` (`A3 55 0A 69`, `+0x1A8`) and sets `0x5B3` (`55 B3`, `+0x1F5`).
The three opening legs install their cutscene records at scene entry, so
`World::pre_run_entry_script` runs those legs' passes in the load frame up to
the one that spawns the record (`opdeene` ends at PC `0x99`, as the
`s1_newgame_field` capture does).

Port: `World::step_field_frame_slice` (the system-script gate,
`FieldVmState::system_pass_open`), `World::field_scripts_held_for_battle`,
`CutsceneTimeline::interaction_slot` (a boss-stager touch resumes the
placement's own context and ends at its `0x21`; it is the same dialog-SM
context, so the actor snaps to face the player in state 1 and keeps that pose until the `0x21` ends the interaction, `World::interaction_timeline_holds_talk_facing`),
`World::drive_script_dialog`
and `World::script_dialog_panel` (one box for the timeline and the helper
contexts), and
`World::pre_run_field_channel_prologues`, the only slice in which the engine
runs a placement channel's own script.

The writers of `+0x10 |= 0x100` are op `0x31` with bit 8 (`0x801DED9C..0x801DEDD4`,
normally cross-context as `B1 <id> 08`; it stores the bit and also makes the
`+0x26 -> +0x5A` copy), the
touch post `FUN_801D5B5C`, the record spawner `FUN_8003BDE0`
(`0x8003C0A4`, a new partition-2 context) and the system SM `FUN_801DA51C`
(`0x801DA7B8`); the placement install `FUN_8003A1E4` sets `0x01020000` (`0x8003A3A4..0x8003A3B4`) and leaves `0x100` clear. Any other cross-context op
runs on the caller's slice against the target's context. So a cutscene that pokes, walks
or places a townsperson never runs that townsperson's talk body: `dolk2`'s
Noa (`P1[2]`) would set `0x2FE`, and the `town01` opening's `P1[10]` /
`P1[11]` `0x20A` / `0x23D`, if it did.
