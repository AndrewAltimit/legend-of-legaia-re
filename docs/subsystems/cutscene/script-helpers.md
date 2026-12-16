# Cutscene: script-cutscene helpers

Part of [cutscenes](../cutscene.md): `overlay_cutscene_dialogue`: the leader swap, the colour-word rotation, the tween and the emitter.

The actor-scripted `op*` / `ed*` scenes run in the overlay that shares the town field-VM binary,
and four per-frame steps in that overlay do work for them. They are byte-identical to the
`overlay_cutscene_mapview` capture (and `FUN_801D27E0` also to the world-map overlay), so scripted
scenes share them and they are not dialogue-only code.

| Address | Role |
|---|---|
| `FUN_801D27E0` | **party-leader swap** state machine (6 states, actor `+0x54`). It *changes* `DAT_80084597`; see below. |
| `FUN_801D5C08` | the hop-arc helper's tick: accumulates `+0x9c += (+0x9e) * DAT_1F800393`, evaluates the quadratic Bezier start (`+0x14`) / control (`+0x3C`, preloaded into `a0`) / end (`+0x24`) at `t = +0x9c` via `FUN_801E45BC`, writes the result onto the linked actor (`+0x90`) plus `-y` into its `+0x8E` unless it is the player context `_DAT_8007C364`, and snaps to the end + sets done bit `8` at `t >= 0x1000`. Ported as `field_ledge_hop_arc::advance_hop_arc` |
| `FUN_801D5D60` | the hop-arc release watcher: eases the follow camera (`FUN_801DB510` + `FUN_801DAA50`) when armed, and once the arc helper's done bit `8` is set clears mask `+0x74` out of the `+0x94` context's flags and, with `+0x50` set, the player's. Ported as `field_ledge_hop_arc::release_watcher_tick` |
| `FUN_801D6058` | ambient particle emitter (gated on `_DAT_8007B854`, optional `fog_set` trace): with actor `+0x1a == 0` occasionally spawns one particle at the actor position + random jitter via `FUN_801D629C`; otherwise loops 0x18 times spawning random bursts across the scene bounds (`DAT_1F8003E8..EB`) |

`see ghidra/scripts/funcs/overlay_cutscene_dialogue_<addr>.txt` for each.

<a id="fun_801d6058-is-a-scene-wide-field-element-not-a-cutscene-only-step"></a>
## Ambient particle emitter (`FUN_801D6058`)

The emitter belongs to the whole scene and is not a cutscene-only step. It is the `+0x08` handler
word of the `0x18`-byte plain-template descriptor at `0x801F271C` in the *field* overlay's
template table - the same table and shape as the floor-ladder oscillator (`0x801F27EC`), the eased
move (`0x801F2840`) and the shutter bars (`0x801F2858`). Its one spawn site is field MAIN INIT
`FUN_801D6704`: `lui $a1,0x801f; addiu $a1,$a1,0x271c` then `jal 0x80024c88` at `0x801D6FD8`,
followed by `sh $s0,0x1a($v0)` - `+0x1A = 1`, the emitter's **scene** arm. The whole site sits
behind a `bnez` on `_DAT_8007B8B8` at `0x801D6FB0`, so it runs once per scene entry while that
global is clear. The port hosts it as an element channel
(`engine-core::world::cutscene_elements`), produced by `World::install_field_scene_elements`.

Scripts turn the emitter on and off through its master gate `_DAT_8007B854` (`lw v0,-0x47ac(v0)`
at `0x801D605C`). The gate has six references disc-wide:

- two SCUS clears (`0x800259AC`, `0x8003B690`);
- one SCUS reader in the field render pass (`0x80026EBC`, which stages a 16-byte-stride table
  into scratchpad `0x1F8002D0` only when the game mode is `3` and the gate is set);
- the emitter's read;
- two field-VM writers, `0x801E0F38` (set) and `0x801E0F44` (clear) - the sub-`0` and sub-`1`
  arms of the op-`0x4C` outer-nibble-`3` jump table at `0x801CEEB8`
  ([`script-vm-menuctrl.md`](../script-vm-menuctrl.md)).

The emitter therefore exists for the whole scene and the script decides when it emits.

<a id="fun_801d5c08-and-fun_801d5d60-belong-to-the-ledge-hop--op-0x43-arc-family"></a>
## Hop-arc helpers (`FUN_801D5C08` and `FUN_801D5D60`)

These two belong to the ledge-hop and op-`0x43` arc family. Every spawn site is in `FUN_801D2404`,
`FUN_801D25EC` or the unreferenced `FUN_801D5780`. Nothing names the handler VAs directly; the
field overlay names their `0x18`-byte templates `0x801F227C` and `0x801F22AC`, as `lui 0x801F` +
`addiu` pairs feeding `FUN_80020DE0(descriptor, *(0x8007C34C))`: the arc helper at `0x801D245C`
(`addiu $a0,$a0,0x227c` in the delay slot), `0x801D2634` and `0x801D57C0`; the watcher at
`0x801D2760` (`addiu $a0,$a0,0x22ac`). Both sites store the driven object into the returned
actor's `+0x90` immediately afterwards - the linked-object back-link the handlers gate on. (A
word-form scan classifies those template hits as `incidental-code`, so a scan for the handler
addresses alone reports them unreferenced.)

<a id="fun_801d27e0-swaps-the-party-leader"></a>
## Party-leader swap (`FUN_801D27E0`)

`FUN_801D27E0` changes which party member leads. It moves the camera onto the party actor
`DAT_80084597`, but only after writing a *new* index there, so it is a leader swap and not a
camera focus.

Story flags `0x10`, `0x11` and `0x12` are the leader encoding: `801d2b04`..`801d2b1c` clears all
three (`func_0x8003CE34`) and sets `0x10 + new` (`func_0x8003CE08`), while
`801d2aec`..`801d2b08` writes the same index to `_DAT_8007B8F8`, `DAT_80084597` and
`DAT_80084598`. The new index is found by stepping forward from the current one, wrapping at
three, until a presence flag `ctx[+0x50] + n` reads **clear**.

```mermaid
stateDiagram-v2
    [*] --> S0
    S0: 0 - cache party poses, arm gate
    S1: 1 - hold 0x20 frames, fade out
    S2: 2 - swap leader, re-anchor camera, spawn fade-in
    S3: 3 - release fade object
    S4: 4 - hold 0x20 frames, clear camera busy bit
    S5: 5 - retire
    S0 --> S1
    S1 --> S2
    S2 --> S3
    S3 --> S4
    S4 --> S5
    S5 --> [*]
```

- State `0` caches the three party actors' `x/y/z/facing` into the `0x800845E4` table and runs
  the arm gate. The gate refuses when all three presence flags are set - a full party has
  nothing to swap to - and when only two are set it additionally requires the leader's own flag.
  Arming raises the player's engaged bit `+0x10 & 0x80000` (`801d29b0..801d29c8`) before the
  fade-out spawns, so the player stands locked, and its follow ease idle, until state 4 lowers
  the bit (`801d2ce4..801d2cf8`). State 2's own `FUN_801DB8EC` snap is what moves the camera.
- The controller is an actor, ticked once a game frame, so its two `0x20` holds add the frame step a frame. With the player's engaged bit already up - any stepping script context raises it - the gate arms on the leader's presence flag alone: `nilboa`'s Delilas intro clears Vahn's flag on vsync `281`, arms on `283`, swaps on `316` and its fade-in ends on `323` (a watch of `+0x54`, the flag bank and the player's `+0x10`).
- The swap also rebuilds the battle party table `DAT_8007BD10` from the list (`FUN_801DE190` at `801d2b24`) and restarts the battle pre-stage's loader (`sb zero` to `DAT_8007B648` at `801d2b3c`), so the next leader's `PLAYER` file is what the field pre-loads.
- State `2` performs the swap and re-anchors the camera and field grid on the incoming leader,
  then spawns the talk's own record: `FUN_8003BDE0(x, z, +0x72, 1)` at `801d2c58..801d2c78`.
  `+0x72` is the `43 02` instruction's record byte less the MAN header's first two partition
  counts (`FUN_801D2D38`, `801d2da8..801d2dd0`), and the spawner's index mode adds those counts
  back, so the record is the byte as a global index - the op-`0x44` space.
- State `4` clears the camera's busy bit `0x80000`.
- Both fades are kind `2`, `0x20` frames, black-to-white then white-to-black, so the swap
  happens behind a white flash.

Port: `legaia_engine_field::leader_swap::LeaderSwap` (defined in
`crates/engine-field`), hosted by `World::tick_three_actor_talk` on game
frames. The engine keeps the script runner's hold on the player apart from
the player's flag word, so the host raises the kernel's busy bit from
`World::script_context_engages_player` as well as from the word itself.

<a id="a-script-hands-control-on-by-raising-the-leaders-flag"></a>
### Scripted hand-over

A record can swap the leader with no press, by setting the leader's own presence flag, because
every stepping context raises the engaged bit. `nilboa` is built on it. Each tunnel end (P2[1],
P2[2], P2[3]) sets its member's flag (`0x451`, `0x452`, `0x453`) and waits `0x40` frames, the two
fades' length, so the next member whose flag is clear takes over where they stand. The last end
clears `0x451`, sets the other two, waits `0x21` and spawns the Delilas intro P2[7], so the swap
lands on Vahn one frame before the intro's first op.

P2[30] and P2[31] set a flag, wait `0x40`, move the member they just left and clear the flag
again. That forces the hand-over and leaves the member free to be swapped back to. Regression:
`three_actor_talk_arms_on_the_leaders_flag_under_a_script_context` (`engine-core`).

<a id="the-request-is-a-pad-edge-which-makes-it-player-reachable"></a>
### Player request

The player can ask for the swap with Square. `801d2998..801d29a8` is
`lw _DAT_8007B874; andi 0x80`, the newly-pressed word AND packed bit `0x80`, which is Square (the
same bit [`minigame-fishing.md`](../minigame-fishing.md) pins as reel B). The engine reads it
inside `World::tick_three_actor_talk`, not in a host key handler: every host drives
`World::set_pad`, so one read reaches all three. `World::request_talk_leader_switch` remains for
callers with no pad word - scripted timelines, replay fixtures, tests.

The word is the game frame's: retail samples the pad once a frame, so an edge
holds from one controller pass to the next. The hosts' edge lasts one vsync,
and the controller runs on game frames only, so `World` keeps a Square edge
that falls on a vsync between two passes for the pass that reads it
(`three_actor_talk_keeps_a_square_edge_for_the_next_game_frame`).

The choice of leader changes the scene. In `nilboa` the `43 02` that arms the talk names `0x5F`,
P2[17], which branches on the leader flags `0x10` / `0x11` / `0x12` and installs *that leader's*
ravine banner and tile walls. The entry script spawns it once when the scene opens with the talk
up; every swap spawns it again. Its Fire Ravine arm re-seats the Three Tunnels boulders (`4C C3`
on placements 13 / 14), and its Wind Ravine arm parks them at `(0x7F, 0x7F)`, so the boulders
stand, and can be pushed, only while the Fire Ravine member leads.

Port: the `SpawnFadeIn` arm of `World::tick_three_actor_talk` queues the byte as an op-`0x44`
spawn. Without it the dressing stays as the entry spawn chose it, and a scene entered under the
Wind Ravine leader keeps the boulders off the map. Regression:
`a_leader_swap_redresses_the_three_tunnels_for_the_incoming_ravine` (`engine-core`, disc-gated).

The port's field **run** mask defaults to retail's `Cross | R1`
([`field-locomotion/per-frame-flow.md`](../field-locomotion/per-frame-flow.md#base-step-selection-walk--run)), which does not
include the swap bit. Square is available as an alternate run binding; with it enabled, one
press inside an armed talk both runs and swaps.

<a id="fun_801d5e20-rotates-a-meshs-own-colour-words"></a>
## Colour-word grade (`FUN_801D5E20`)

`FUN_801D5E20` applies an HSV colour grade to a mesh by rewriting the TMD's packed colour words in
place. `FUN_801D8280` walks the resident-object table `DAT_8007C018` and calls it on each object's
primitive block. For every primitive it converts each colour to HSV (`func_0x8001A78C`), adds the
caller's `(dh, ds, dv)`, and converts back (`func_0x8001A6C8`).

- The hue folds modulo **`0x167`** (359), not 360, so a full turn of the shift walks the palette
  one step.
- How many colour words a primitive carries comes from a table at `0x801F26F0` indexed by
  `group.flags >> 1` - a *different* selector from the TMD renderer's per-mode table at
  `DAT_8007326C`, which uses `((flags >> 1) - 8) >> 1`. The table holds
  `[1, 1, 3, 4, 1, 1, 3, 4]` at indices `12..=19` and zero everywhere else, so the walker
  rewrites the baked-colour rows (flat, gouraud, flat-textured baked, gouraud-textured baked)
  and skips the light-source rows.
- The `ilen * 4` stride add runs once per primitive **and** once more after the group's loop
  (`801d5FF8` inside, `801d6010` after), and the `count == 0` arm jumps straight to the trailing
  add. That second add is the group's footer slot ([`tmd.md`](../../formats/tmd.md#primitive-section)):
  walked this way, every object of every TMD on the disc sums its groups' counts to its
  `n_primitive`.
- Within a primitive the colour words are the record's first words, so a gouraud triangle's
  three are rewritten and its vertex indices are not. Each written channel is capped at `0xF8`
  by `FUN_8001A6C8`; the fourth byte of a colour word, the GP0 code, is left alone.

The disc's only callers are the prologue's six `4C E6` sites; what their two-op pair does to a
word is under [the sepia grade](tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look).

Port: `legaia_engine_field::primitive_colour_grade::shift_primitive_colours` for the object
walk and `shift_resident_tmds` for `FUN_801D8280`, both held to the routines over the disc's own
TMDs by the [retail kernel differential](../../tooling/retail-kernel-differential.md); the
renderers' `prologue_sepia_word` is the two-op result in closed form.

<a id="what-the-tween-and-the-emitter-do-beyond-the-one-line-role"></a>
## Tween and emitter details

Three details of these bodies are visible only in the disassembly, and the port
(`legaia_engine_field::ambient_emitter`, `leader_swap` and `primitive_colour_grade`) carries all
three.

- The tween's entry test is on the linked object. `0x801D5C1C` loads `linked[+0x10]` and branches
  on bit `8`, and the taken branch lands on the store that sets the *element's own* bit `8`. An
  element whose target has already finished retires itself without writing a position. Every
  position write is accompanied by a facing/sort write (`linked[+0x8E] = -y` of the value just
  applied), except for the camera object, compared by pointer identity against `_DAT_8007C364`
  (`0x801D5CA8` and `0x801D5D38`). Both the blend arm and the snap arm do it.
- The emitter picks between two parameter pairs on `_DAT_1F800394 & 1` (`0x801D60A0`): bit clear
  leaves `(2, 1)`, bit set replaces them with `(6, 0x0E)`. The first is added to the scene's Y
  span before it is halved, the second is subtracted from each particle's Y offset, so the bit
  widens the band and shifts it. Only the scene-wide burst arm reads them.
- The burst count is always `1..=4`. The decompiled C reads `if ((uVar1 & 3) != 0xffffffff)`, a
  decompiler artifact: the disassembly is `addiu s2,v0,0x1` then `beq s2,zero`. Every burst that
  passes the one-in-sixteen gate spawns at least one particle.
