# Battle action: the per-action effect script

Part of [the battle action state machine](../battle-action.md): `FUN_801DEA50`, the script each action's effects run from.

Every battle action places its visual effects from a script of per-frame records attached to its animation clip. The walker is `FUN_801DEA50`, and it is not part of the action state machine. Its only caller is the per-frame anim-node tick `FUN_80047430` (`jal` sites `0x800478B8` / `0x80047C08`, both gated on the effect-VM ready byte `DAT_8007BD71 == 0xFF` and paired with `FUN_801EC3E4` on the same arguments). A five-form reference scan finds no other caller in the corpus, the battle-action overlay included.

### Two walks per tick

One tick can walk the script twice. The first walk runs after the cursor advance, over the clip that was playing. The tick then makes its commits (the `+0x1DC` bit-0 / bit-1 cut at `0x80047A3C`, the natural end at `0x80047B54`, each counted in `s4`). When any landed (`beq s4,zero,0x80047c3c` at `0x80047BC4`), it runs `FUN_801EC3E4`, this walker and the cue walk `FUN_800508DC` again over the clip just installed, at the cursor `FUN_8004AD80` zeroed. A clip's frame-0 records therefore fire on the pass that commits it.

The second walk reads keyframe 0 even when the advance overshot a loop's end by a whole keyframe or more, because the commit's `sh zero,0x68` (`0x8004B068`) lands before the walk reloads `+0x68` (`0x80047BE4`, `0x80047C28`). A record or cue on keyframe 1 therefore waits for the pass after the wrap. The Lippian Flute creature's walk loop shows it: at step `3` and rate `8` every other wrap lands a keyframe past the end, and the footstep cue on keyframe 1 sounds on the next pass, three vsyncs after the wrap, in retail and in the port (`item_lippian_flute_gobu`, every cue on its vsync).

A struck monster is an example. The melee kernel stages the reaction on the attacker's tick, and the monster's own tick later in the same pass commits it, so the reaction's ray burst (code `0` / `9` below) appears on the pass the blow lands, with the damage numeral. `battle_melee_hit_spark` holds the burst's ramp level `0x900` and the numeral timer `0x120`, both six step-`3` passes old. A reaction staged on a seat whose tick has already run waits for that seat's next tick.

Port: `World::tick_battle_anim_pass` walks every actor that committed inside its own tick again at its new clip's frame (the advance's commits, and the hit walk's in seat order, `World::tick_battle_hit_events`).

### Inputs

The walker reads these fields:

- **block**: the committed anim record (`node[+0x4C]`, shadowed from
  `actor[+0x234 + i*4]` by `FUN_80049348`). On disc it is the action entry whose
  `+0x14..+0x53` region holds the script. Layout:
  [`monster-animation.md` § Effect-script records](../../formats/monster-animation.md#effect-script-records-entry-0x140x53).
- **cursor**: actor `+0x1F5`, zeroed by every anim commit
  (`FUN_8004AD80`, `0x8004B060`).
- **frame**: the node's 12.4 anim cursor (`node[+0x68] >> 4`), as the rate
  advance left it; see [records past the last keyframe](#records-past-the-last-keyframe).
- **facing**: actor `+0x46`, from the state machine's bearing writes
  ([the cast-begin facing store](turn-cursor.md#the-cast-begin-facing-store) and the
  attack-band's `FUN_80019B28 + 0x800` stores).
- **rotation LUTs**: `_DAT_8007B81C` / `_DAT_8007B7F8`, both into the one
  SCUS sine table at `0x80070A2C` (`FUN_80026BE0`; 5120 `i16` of
  `trunc(sin(i*2pi/4096)*4096)`, the second pointer a quarter revolution in).

On a `0x7F` terminator record it installs the acting actor's [move-power record](../../formats/move-power.md) at `ctx[+0x1014]` (`map[0x801F4E64 + action - 1]`, stride `0x1A` into `0x801F4F5C`). It also seeds every targeted slot's homing state (`+0x24E` phase, `+0x1144` launch position, `+0x1166` bearing, `+0x252` target index) over the `+0x1DD` scope band.

### Records past the last keyframe

A record gated one past a clip's frame count fires as the clip ends. The walk runs before the natural-end test (`0x80047A48`), so on the tick a clip ends it reads the frame count, not the last keyframe, and the walker tests `frame + 1 >= gate`. Several clips use this:

- the get-up of monsters `0x53..0x55` spawns its three effect-`130` records at gate `29` over 28 keyframes, and `0x4B`'s entry 3 one effect-`133` record;
- `0xB5`'s walk spawns one effect-`131` record at gate `13` over 12 keyframes once a cycle, on the ending cycle's walk ahead of the commit that zeroes `+0x1F5`;
- party reaction entries have the same shape: the get-up (entry 5) spawns a direct effect `7` (`0x87`) at frame 28, and the flinches (entries 2 and 3) one at frame 9.

A walk cycle that ends on the pass its actor arrives does not fire its first record a second time. The arrival's staged idle cuts the walk there (`+0x1DC` bit 0, `0x800478F4`), so the commit is the idle's and the walk's gate `1` does not fire beside it. A recording of the evolved Cort's approach shows the stomp on frame `12`, on the pass he arrives ([which frame the walk reads](../../reference/re-settled-threads/battle/actions.md#which-frame-the-effect-script-walk-reads-as-a-loop-ends), [the arrival stomp](../../reference/re-settled-threads/battle/actions.md#a-walk-that-arrives-on-its-crossing-stomps-once)).

Port: `MonsterAnimPlayer::crossing_frame`, census `actor-formats/tests/monster_cue_track_end_frame_real.rs`. A loop's natural end in `World::tick_battle_animations_walk` commits again only when no bit-0 cut is staged.

### Spawn routing

The record's effect byte selects one of two spawn arms. Bit `0x80` set goes to the battle overlay's 2D spawn `FUN_801DFDF0` with the actor's facing. Otherwise `0x801F6324[effect]` names a move-VM part prototype, spawned through the effect-actor pool allocator `FUN_80050ED4` after a **CLUT-row copy** keyed by `0x801F6418[effect]` ([`move-power.md`](../../formats/move-power.md) documents both tables). Neither arm submits a sound; see [the CLUT-row map](#0x801f6418-is-a-clut-row-map-not-an-sfx-map).

#### Table arm

The table arm (bit `0x80` clear, `0x801defa0..0x801df234`) spawns a move-VM part:

- **CLUT copy.** The `0x801F6418` read is gated `code < 0x32` (`sltiu` at `0x801df0d8`), so a code at or above `0x32` reads nothing whatever the map holds. A non-zero map byte builds the four-halfword `RECT` `[map[code], 0x1DC, 0x10, 1]` passed to `FUN_80058490`.
- **Prototype.** The read `0x801F6324 + code*4` is unbounded: a code past the table's 61 entries reads into the SFX map. For the spreadsheet's `0x4C` "hit effect" constant the word at `0x801F6454` is zero, so `FUN_80050ED4` stages a part from a NULL record and no authored visual exists for it.
- **Special codes.** Code `0` substitutes `9` when the active actor's `+0x1D9` reads `0x11` ([ray colours](#ray-burst-colours)). Code `0x7F` terminates. Codes `0xA` / `0x2D` / `0x2E` also store the spawned part at `ctx[+0x1028]` and the record's raw XYZ at `ctx[+0x1184..+0x1188]` (the [follow handle](#follow-handle)). Codes `4..=6` spawn two extra parts from the fixed prototypes `0x801F5E28` / `0x801F5E6C`.
- **Scale.** The spawn scale is a running value the arm keeps in `s7` for the whole call. It is seeded `0x1000` once ahead of the record loop (`0x801DEC74`; the loop's back edge lands at `0x801DEC88`), and set to `0xC00` by code `4` and `0x2000` by code `6`. Every table record multiplies it by the actor's mesh-header `+0x72` over `0x1000` and keeps the product (`move s7,a3` at `0x801DF168`). Under a node scale other than unity a call's second table spawn is therefore scaled twice.

#### Direct arm

The direct arm (bit `0x80` set, `0x801ded54..0x801def54`) spawns a 2D effect:

- Codes `0x93` / `0x84` pass the scaled Z offset (record `+6`, the forward reach) through `FUN_801DF570` before the rotation (`0x801DEDC0..0x801DEDD0`), clamping it into `[3d/4, d]` of the attacker-to-target-seat separation `d` (engine: `action_effect_script::step_effect_script`).
- `0xFF` terminates.
- Codes `0x81..=0x83` follow the pool spawn with the floor ring `0x801F5EB0` through `FUN_80050ED4`, on the actor's body pair `+0x3C..+0x43` with the height zeroed, at scale `node[+0x58] << 1` (`0x801DEEC0..0x801DEF08`), then a screen-shake global write when the word `0x800845C8` is clear. Engine: `action_effect_script::seats_floor_part` and `World::seat_effect_floor_part`; the shake is not carried.

A seated summon creature runs the walk too, on the clip that `FUN_801F19EC` put on its node without a commit (PROT 0913's landing ring).

### CLUT-row map `0x801F6418`

<a id="the-clut-row-map-0x801f6418"></a>

<a id="0x801f6418-is-a-clut-row-map-not-an-sfx-map"></a>

The byte table at `0x801F6418` recolours an effect; it holds no sound ids. Each byte is the VRAM x of a 16-entry palette row. Two callers read it, the effect-script walker's table arm above and the cue-group expander `FUN_801E22C8`, and both pass it to `FUN_80058490`, which is `MoveImage`.

Three pieces of evidence support this:

- **The routine's name.** It opens with `FUN_80058170(0x800156EC, self)`, the debug-name registration every PsyQ primitive wrapper in this band performs, and the bytes at `0x800156EC` are the ASCII `MoveImage`. Its shape agrees: `(RECT *rect, int dest_x, int dest_y)`, an early-out when `rect->w` or `rect->h` is zero (`lh v0, 4(s0)` / `lh v0, 6(s0)` at `0x800584C0` / `0x800584D0`), then `(dest_y << 16) | dest_x` packed into one word and the rect pushed through the GPU DMA table.
- **The call site.** `FUN_801E22C8` at `0x801E2400..0x801E2450` bump-allocates eight bytes out of the scratchpad cursor `0x1F8003A0`, fills them as `{ x = map[id], y = 0x1DC, w = 0x10, h = 1 }`, and calls `MoveImage(rect, 0xE0, 0x1DC)`. `0x1DC` is VRAM row **476** and `0x10` is sixteen pixels, so the call copies a 16-entry CLUT row from `(map[id], 476)` to `(224, 476)`.
- **The values.** Over the table's `0x32` live entries the whole value set is `0x00`, `0xB0`, `0xC0` and `0xD0`. Each non-zero value is a plausible VRAM x and none is a plausible cue id.

Port: `legaia_engine_battle_vm::battle_cue_group` (`CueTables::clut_map`, `CueSpawn::Effect::clut_x`) carries the table as a CLUT source x. The effect-script drain queues one stage per table-form spawn (`World::drain_battle_effect_spawns` -> `World::drain_battle_clut_stages`), and the native window applies each through `battle_effect_clut::stage_effect_clut` against its battle VRAM.

### Follow handle

Table codes `0xA` / `0x2D` / `0x2E` make their part follow the actor. The walker's prologue (`0x801DEA50..0x801DEBEC`) services the `ctx[+0x1028]` handle. It drops the handle when the part's `+0x10` flags carry bit `3`. Otherwise, only for the context's active actor, it places the part at the actor's position again, with the stored raw offsets rotated by the current facing `+ 0x800` (Y minus `ctx[+0x1186]`). The part does not seek a target; the per-target homing state is in the `+0x1144` quads the terminator seeds and the move-power `+0x0E` list consumes.

The handle carries a cast clip's ray burst. In a PCSX-Redux recording of `battle_garmel_songi_hyper_wave_mid_cast`, Songi's Hyper Wave places code `0xA` (record `0x801F55F8`) and steps forward through its clip, and the burst node moves with Songi's `+0x34` pair, `(-32, +160)` over the cast. A burst placed once and left there would stay behind the caster (the film reads `.985`).

On the pass a clip commits, the post-commit walk runs the prologue ahead of that pass's back-off and root motion (`0x80047BF0..0x80047C34` before `0x80047C3C..0x80047E18`), so the part stays where the body stood and takes the clip's first step a pass later. A parts recording of Maximum Blow holds the burst at `(-231, 556)` on the commit pass and at `(-228, 549)` on the next.

Port: `World::reseat_effect_follow_handle` runs ahead of every stepper call, from the stand the walk is given, (`action_effect_script::follow_reseat` on the scene whose `follow_legs` the route set for a follow code, `FOLLOW_HANDLE_CODES`). The differential `the_effect_stepper_follow_handle_is_retails` drives retail's prologue and table arm against it.

### The heading of a reaction's first records

A commit's walk runs inside the committing seat's own node tick, so its records take the heading
that tick had. The seats tick in order, the party first. A monster clip that strikes twice a pass
apart turns its target on the second hit, in the pass the first hit's reaction commits, and that
turn comes after the target's tick: the reaction's ray burst stands on the first hit's heading.
Speed Wolf, Wolf, Killer Wolf and Spoon strike this way. Port: the walk takes
`World::battle_node_yaw` whenever it is given a stand.

### Skipped records after a miss

A second prologue test skips the whole call when `ctx[+0x263]` is non-zero: it clears the flag and advances the actor's `+0x1F5` and `+0x1F6` cursors without spawning. Its one writer is the melee kernel's limb-vs-height miss (`0x801EC554`, [battle-formulas.md](../battle-formulas.md#the-limb-vs-height-miss)), ported with it as `World::consume_effect_skip_strobe`.

### Ray burst colours

A plain swing throws red rays and an art throws purple ones. The table arm reads the record's code `+0x01` into `s1`. When it is `0` and the context's active actor (`ctx[+0x13]`, not the stepped one) has the dynamic art slot `0x11` committed in `+0x1D9`, it replaces the code with `9` (`0x801DF054..0x801DF094`). The CLUT map, the scale arms and the prototype table all read the substituted code.

Codes `0` and `9` are the same ray-burst mesh in the PROT 0871 pool, index `8` baked red-to-yellow and index `9` purple-to-pale. `battle_melee_hit_spark`'s Somersault draws pool `9`'s colours, `(120, 0, 255)` cued to the captured `(52, 0, 111)`. The port applies the substitution where the walk queues the spawn (`World::step_actor_effect_script`).

### Engine port

The kernel is `action_effect_script` in `crates/engine-effects` (stepper, rotation, terminator maths, `RetailRotationLut`), driven per battle frame by `World::tick_battle_animations`. Spawn requests drain via `World::drain_battle_effect_spawns`. The direct form goes into the effect pool and the table form to `World::spawn_action_table_effect`, and the drain queues the table arm's `0x801F6418` CLUT stage under the retail `< 0x32` gate.

The table spawn carries the arm's pose, its running scale (`action_effect_script::table_effect_scale`, computed in record order by `step_effect_script`) and the two extra records for codes `4..=6` (`engine-core` `world/effects/move_fx.rs`). The terminator's `ctx[+0x1014]` / `+0x1144` block is consumed by the afterimage streak (`action_effect_script::MoveFxStreak`) and the homing slots.
