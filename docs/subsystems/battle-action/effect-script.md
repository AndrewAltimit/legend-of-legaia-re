# Battle action: the per-action effect script

Part of [the battle action state machine](../battle-action.md): `FUN_801DEA50`, the script each action's effects run from.

Every battle action places its visual effects through a small per-frame
walker that is **not** part of this state machine: `FUN_801DEA50`, called
only from the per-frame anim-node tick `FUN_80047430` (`jal` sites
`0x800478B8` / `0x80047C08`, both gated on the effect-VM ready byte
`DAT_8007BD71 == 0xFF` and paired with `FUN_801EC3E4` on the same
arguments). A five-form reference scan finds no other caller in the corpus -
in particular none inside the battle-action overlay itself.

The two sites are two walks of one tick, not alternatives. The first runs
after the cursor advance, over the clip that was playing. The tick then takes
its commits (the `+0x1DC` bit-0 / bit-1 cut at `0x80047A3C`, the natural end
at `0x80047B54`, each counted in `s4`), and when any landed
(`beq s4,zero,0x80047c3c` at `0x80047BC4`) it walks again - `FUN_801EC3E4`,
this walker and the cue walk `FUN_800508DC` - over the clip just installed,
at the cursor `FUN_8004AD80` zeroed. So a clip's frame-0 records fire on the
pass that commits it. A struck monster shows it: the melee kernel stages the
reaction on the attacker's tick, the monster's own tick later in the same pass
commits it, and the reaction's ray burst (code `0` / `9` below) is seated on
the pass the blow lands - the same pass the damage numeral is pushed
(`battle_melee_hit_spark` holds the burst's ramp level `0x900` and the numeral
timer `0x120`, both six step-`3` passes old). A reaction staged on a seat
whose tick already ran waits for that seat's next tick. Port:
`World::tick_battle_anim_pass` walks every actor that committed inside its
own tick again at its new clip's frame (the advance's commits, and the hit
walk's in seat order, `World::tick_battle_hit_events`); before it, the
reaction's burst seated a pass late and drew some three vsyncs short of
retail's growth.

Its inputs resolve entirely out of state this page already names:

- **block** = the committed anim record (`node[+0x4C]`, shadowed from
  `actor[+0x234 + i*4]` by `FUN_80049348`) - on disc, the action entry whose
  `+0x14..+0x53` region holds the script. Layout:
  [`monster-animation.md` § Effect-script records](../../formats/monster-animation.md#effect-script-records-entry-0x140x53).
- **cursor** = actor `+0x1F5`, zeroed by every anim commit
  (`FUN_8004AD80`, `0x8004B060`).
- **frame** = the node's 12.4 anim cursor (`node[+0x68] >> 4`), as the rate
  advance left it: the walk runs before the natural-end test (`0x80047A48`),
  so on the tick a clip ends it reads the frame count, not the last keyframe,
  and with the walker's `frame + 1 >= gate` test a record gated one past the
  count fires as the clip ends. The get-up of monsters `0x53..0x55` spawns its
  three effect-`130` records at gate `29` over 28 keyframes this way, `0x4B`'s
  entry 3 one effect-`133` record, and `0xB5`'s walk one effect-`131` record
  at gate `13` over 12 keyframes once a cycle, on the ending cycle's walk ahead
  of the re-commit that zeroes `+0x1F5`. A recording of the evolved Cort's
  approach holds that stomp on frame `12`, on the pass he arrives: the arrival's
  staged idle cuts the walk there (`+0x1DC` bit 0, `0x800478F4`), so the commit
  is the idle's and the walk's gate `1` does not fire beside it
  ([settled](../../reference/re-settled-threads/battle/actions.md#which-frame-the-effect-script-walk-reads-as-a-loop-ends)).
  Port: a loop's natural end in `World::tick_battle_animations_walk` re-commits
  only when no bit-0 cut is staged
  ([a walk that arrives on its crossing stomps once](../../reference/re-settled-threads/battle/actions.md#a-walk-that-arrives-on-its-crossing-stomps-once)). Party reaction entries carry the same
  shape: the get-up (entry 5) spawns a direct effect `7` (`0x87`) on its
  crossing (frame 28), and the flinches (entries 2 and 3) one on theirs (frame 9). Port:
  `MonsterAnimPlayer::crossing_frame`, census
  `actor-formats/tests/monster_cue_track_end_frame_real.rs`.
- **facing** = actor `+0x46`, the SM's bearing writes
  ([the cast-begin facing store](turn-cursor.md#the-cast-begin-facing-store) and the
  attack-band's `FUN_80019B28 + 0x800` stores).
- **rotation LUTs** = `_DAT_8007B81C` / `_DAT_8007B7F8`, both into the one
  SCUS sine table at `0x80070A2C` (`FUN_80026BE0`; 5120 `i16` of
  `trunc(sin(i*2pi/4096)*4096)`, the second pointer a quarter revolution in).
- On a `0x7F` terminator record it installs the acting actor's
  [move-power record](../../formats/move-power.md) at `ctx[+0x1014]`
  (`map[0x801F4E64 + action - 1]`, stride `0x1A` into `0x801F4F5C`) and seeds
  every targeted slot's homing state (`+0x24E` phase, `+0x1144` launch
  position, `+0x1166` bearing, `+0x252` target index) over the `+0x1DD`
  scope band.

Spawn routing splits on the record's effect byte: bit `0x80` set goes to the
battle overlay's 2D spawn `FUN_801DFDF0` with the actor's facing; otherwise
`0x801F6324[effect]` names a move-VM part prototype spawned through the
effect-actor pool allocator `FUN_80050ED4`, preceded by a **CLUT-row copy**
keyed by `0x801F6418[effect]`
([`move-power.md`](../../formats/move-power.md) documents both tables). No sound
is submitted on either arm - see
[what `0x801F6418` really is](#0x801f6418-is-a-clut-row-map-not-an-sfx-map).
The two arms carry per-code behaviour worth pinning:

- **Table arm** (bit `0x80` clear, `0x801defa0..0x801df234`). The
  `0x801F6418` read is gated `code < 0x32` (`sltiu` at `0x801df0d8`) - a code
  at or above `0x32` reads nothing whatever the map holds - and a non-zero map
  byte builds the four-halfword block `[map[code], 0x1DC, 0x10, 1]` handed to
  `FUN_80058490`. That is a **`RECT`**, not a sound packet: see
  [what `0x801F6418` really is](#0x801f6418-is-a-clut-row-map-not-an-sfx-map).
  The prototype read `0x801F6324 + code*4` is
  **unbounded**: a code past the table's 61 entries reads into the SFX map -
  for the spreadsheet's `0x4C` "hit effect" constant the word at
  `0x801F6454` is zero, so `FUN_80050ED4` stages a part from a NULL record
  and no authored visual exists for it. Code `0` substitutes `9` when the
  active actor's `+0x1D9` reads `0x11`; code `0x7F` terminates. The spawn
  scale is a running value the arm keeps in `s7` for the whole call: seeded
  `0x1000` once ahead of the record loop (`0x801DEC74`; the loop's back edge
  lands at `0x801DEC88`), reloaded with `0xC00` by code `4` and `0x2000` by
  code `6`, and multiplied by the actor's mesh-header `+0x72` over `0x1000`
  by every table record, which keeps the product (`move s7,a3` at
  `0x801DF168`). Under a node scale other than unity a call's second table
  spawn is therefore scaled twice. Codes `0xA` / `0x2D` /
  `0x2E` additionally store the spawned part at `ctx[+0x1028]` and the
  record's raw XYZ at `ctx[+0x1184..+0x1188]` (the follow-the-actor handle
  below); codes `4..=6` spawn two extra parts from the fixed prototypes
  `0x801F5E28` / `0x801F5E6C`.
- **Direct arm** (bit `0x80` set, `0x801ded54..0x801def54`). Codes `0x93` /
  `0x84` pass the scaled **Z** offset (record `+6`, the forward reach) through
  `FUN_801DF570` before the rotation (`0x801DEDC0..0x801DEDD0`), clamping it
  into `[3d/4, d]` of the attacker-to-target-seat separation `d` (engine:
  `action_effect_script::step_effect_script`); `0xFF` terminates;
  codes `0x81..=0x83` follow the pool spawn with a secondary part: the
  floor ring `0x801F5EB0` through `FUN_80050ED4`, on the actor's body pair
  `+0x3C..+0x43` with the height zeroed, at scale `node[+0x58] << 1`
  (`0x801DEEC0..0x801DEF08`), then a screen-shake global write when the
  word `0x800845C8` is clear. Engine: `action_effect_script::seats_floor_part`
  and `World::seat_effect_floor_part`; the shake is not carried. A seated
  summon creature runs the walk too, on the clip `FUN_801F19EC` hung on its
  node without a commit (PROT 0913's landing ring).

### `0x801F6418` is a CLUT-row map, not an SFX map

Two consumers read the byte table at `0x801F6418` - the effect-script walker's table arm above and the cue-group expander `FUN_801E22C8` - and both hand it to `FUN_80058490`, which is **`MoveImage`**, not a sound-driver call.

The routine names itself: it opens
`FUN_80058170(0x800156EC, self)`, the debug-name registration every PsyQ
primitive wrapper in this band performs, and the bytes at `0x800156EC` are the
ASCII `MoveImage`. Its shape agrees - `(RECT *rect, int dest_x, int dest_y)`,
an early-out when `rect->w` or `rect->h` is zero (`lh v0, 4(s0)` /
`lh v0, 6(s0)` at `0x800584C0` / `0x800584D0`), then `(dest_y << 16) | dest_x`
packed into one word and the rect pushed through the GPU DMA table.

The call site settles what the table holds. `FUN_801E22C8` at
`0x801E2400..0x801E2450` bump-allocates eight bytes out of the scratchpad
cursor `0x1F8003A0`, fills them as
`{ x = map[id], y = 0x1DC, w = 0x10, h = 1 }`, and calls
`MoveImage(rect, 0xE0, 0x1DC)`. `0x1DC` is VRAM row **476** and `0x10` is
sixteen pixels: this is a 16-entry CLUT row copied from `(map[id], 476)` to
`(224, 476)` - a palette swap that recolours whatever the cue draws.

The bytes confirm it. Over the table's `0x32` live entries the whole value set
is `0x00`, `0xB0`, `0xC0` and `0xD0` - four values, three of them non-zero,
every one a plausible VRAM x and none a plausible cue id. An SFX map would not
be three-valued.

Port: `legaia_engine_battle_vm::battle_cue_group` (`CueTables::clut_map`, `CueSpawn::Effect::clut_x`) carries the table as a CLUT source x. The effect-script drain queues one stage per table-form spawn (`World::drain_battle_effect_spawns` -> `World::drain_battle_clut_stages`), and the native window applies each through `battle_effect_clut::stage_effect_clut` against its battle VRAM.

The walker's prologue (`0x801DEA50..0x801DEBEC`) services the
`ctx[+0x1028]` handle those table codes installed: it drops the handle when
the part's `+0x10` flags carry bit `3`, and - only for the context's active
actor - re-seats the part at the actor's position with the stashed raw legs
rotated by the *current* facing `+ 0x800` (Y minus `ctx[+0x1186]`). It is a
follow-the-actor re-seat, not target-seeking motion; the per-target homing
state lives in the `+0x1144` quads the terminator seeds and the move-power
`+0x0E` list consumes.

What the handle carries is a cast clip's ray burst. Songi's Hyper Wave seats
code `0xA` (record `0x801F55F8`) and steps forward through its clip, and a
PCSX-Redux recording of `battle_garmel_songi_hyper_wave_mid_cast` reads the
burst node moving with Songi's `+0x34` pair, `(-32, +160)` over the cast;
seated once and left there, the burst stands behind a caster that has walked
on (the film reads `.960` without the re-seat, `.985` with it). Port:
`World::reseat_effect_follow_handle` runs ahead of every stepper call
(`action_effect_script::follow_reseat` on the scene whose `follow_legs` the
route set for a follow code, `FOLLOW_HANDLE_CODES`); the differential
`the_effect_stepper_follow_handle_is_retails` drives retail's prologue and
table arm against it.

A separate prologue lane: `ctx[+0x263]` non-zero
consumes the whole call, clearing the flag and bumping the actor's `+0x1F5`
and `+0x1F6` cursors without spawning. Its one writer is the melee kernel's
limb-vs-height miss (`0x801EC554`,
[battle-formulas.md](../battle-formulas.md#the-limb-vs-height-miss)), ported with
it as `World::consume_effect_skip_strobe`.

The table arm reads the record's code `+0x01` into `s1` and, when it is
`0` and the **context's active actor** (`ctx[+0x13]`, not the stepped one)
has the dynamic art slot `0x11` committed in `+0x1D9`, replaces it with `9`
(`0x801DF054..0x801DF094`); the CLUT map, the scale arms and the prototype
table all read the substituted code. Codes `0` and `9` are twins - the same
ray-burst mesh in the PROT 0871 pool, index `8` baked red-to-yellow and
index `9` purple-to-pale - so a plain swing throws red rays and an art throws
purple ones (`battle_melee_hit_spark`'s Somersault draws pool `9`'s colours,
`(120, 0, 255)` cued to the captured `(52, 0, 111)`). The port applies it
where the walk queues the spawn (`World::step_actor_effect_script`).

Engine port: kernel `action_effect_script` (in `crates/engine-effects`) (stepper, rotation,
terminator maths, `RetailRotationLut`), driven per battle frame by
`World::tick_battle_animations`; spawn requests drain via
`World::drain_battle_effect_spawns` and route into the effect pool (direct
form) / `World::spawn_action_table_effect` (table form), and the drain queues the table arm's `0x801F6418` CLUT stage under the retail `< 0x32` gate. The table spawn carries the arm's pose and its running scale (`action_effect_script::table_effect_scale`, computed in record order by `step_effect_script`) and the two twin records for codes `4..=6` (`engine-core` `world/effects/move_fx.rs`). The terminator's `ctx[+0x1014]` / `+0x1144` block is consumed by the afterimage streak (`action_effect_script::MoveFxStreak`) and the homing slots.

Not modelled: the prologue's follow-the-actor re-seat (`BattleEffectSpawn` carries no raw-offset channel, and a staged scene is not identified back to its record).
