# Field script VM: op 0x43 ACTOR_CTRL and the 0x45 camera widths

Part of [the field script VM](../script-vm.md): arc jumps, the deformation, the camera-register ramp and the screen-widget family.

## 0x45 CAMERA arm widths

The four `op0 & 0xC0` arms are dispatched at `0x801DF0A4` and each exits by
adding its own width to the PC cursor `s8`
(`ghidra/scripts/funcs/overlay_0897_801de840.txt`):

| `op0 & 0xC0` | arm | exit | width |
|---|---|---|---|
| `0x00` | CONFIGURE | `0x801DF0EC` `addiu s8,s8,5` then `+2` per set mask bit | `5 + 2 * set_bits` |
| `0x40` | LOAD | `0x801DF298` `addiu s8,s8,0x14` | 20 |
| `0x80` | SAVE | `0x801DF20C` `addiu s8,s8,2` | 2 |
| `0xC0` | APPLY | `0x801DF288` `addiu s8,s8,4` | 4 |

The APPLY arm is **not** a jump. Its `s16` at `operand + 1` is read through
`FUN_8003CE9C` at `0x801DF26C` and handed to `FUN_801DE084(0x801C6EA8, s16,
mode)` - the identical call the CONFIGURE arm makes with its own `s16` at
`operand + 2`, i.e. the apply trigger. `mode` is `(op0 >> 2) & 0xF` on both
arms.

What the APPLY arm commits is the **follow shot**. Before the call it composes
the zone camera for the player into the staging block (`jal 0x801DAB90` at
`0x801DF228`, player `*0x8007C364`, staging `0x801C6EA8`), swaps the staged
focus X / Z into the focus globals around the edge clamp (`jal 0x801DAA50` at
`0x801DF24C`) and stores the clamped pair back into staging. `FUN_801DE084`
then clears focus Y and either spawns the camera mover (`jal 0x801DD310`, a
non-zero trigger: a glide of that many frames on curve `mode`) or cancels the
live movers and copies all ten staged axes into the camera globals, `H`
through `FUN_8003D254`. No camera mode changes and nothing latches: the follow
ease keeps running from the player's handler afterwards. APPLY is therefore how
a script releases a shot it staged, and scenes such as `rugi` run it from a
looping record every frame, which pins the camera on the composed follow pose.
The engine ports it as `Camera::apply_follow_shot`. Because the compose
overwrites the staging block, no scripted shot survives APPLY, and the port
drops its mirror of the staged slots (`camera.state.params`) there too: kept,
it handed the frame back to the stale shot through the release glide and on
every later camera-less record of the scene (`taiku` P2[4]'s security-door
shot reappearing on the P2[0] / P2[1] bulkhead toggles). If APPLY is implemented as "commit the staged shot and go cinematic", such a scene's camera freezes on the
terrain-less fallback pose (`H = 512`, the zone-miss depth) instead of the
region's own shot.

A zero trigger copies inside the op, so the cut lands on the frame the record
runs it, whoever holds the shot. The engine composes and copies there too:
leaving the copy to the follow camera's snap waited for a tick that does not
run while a record holds the camera, and `bylon` `P2[6]`'s `45 C0 00 00`
opened "Noa: Vahn!" over the previous stair shot where a retail recording has
cut to the follow pose (pitch `215`, yaw `-80`, `H` `768`) twenty frames
earlier.

A record that issues **no** `0x45` leaves the camera globals as the field camera set them, so the follow shot is shown. The engine's scripted
camera (`camera_view::cutscene_view`) therefore controls the camera only once a script has staged a slot (`camera_view::cutscene_owns_camera`, the gate both
hosts use): a running timeline alone is not enough. `garmel`'s Songi taunt
(`P2[62]`: three BGM ops and the text) is captured on the walk framing;
a host that switched to the per-slot fallbacks with nothing staged framed an
invented low shot across the room.

A shot that no record releases is still released, by the follow ease. Retail
keeps no "a script owns the camera" state: `FUN_801DB510` runs at the head of
the player's handler (`jal` at `0x801D22B8` in `FUN_801D2298`) and tests only
the camera switch `0x8007B606`, the freeze bit `0x1F800394 & 0x400` and whether
the player moved (`0x801DB550..0x801DB5A4`). While a record holds the player
nothing moves him, so its shot stands; once it lets go, the shot stands until
the first pass the player walks, and that pass composes and eases toward the
follow pose. Many records end without releasing their shot: talks (`koin4` P1[1]
glides to a shot, waits on it with `4C CD`, prints its line and ends on
`21`; `bubu1` P1[22] stages five), door records (`balden` P0[7] / P0[14]
snap the arrival shot behind a fade and loop) and named records (`town01`
P2[25], `uru` P2[30..37], `dream` P2[1..4], `town0d` P2[29..31]). The engine
drops its focus latch (`Camera::release_unheld_shot`) once no glide is in
flight, no timeline runs and the player is free, without the hand-back snap,
and drops its mirror of the staged slots there as APPLY does. A latch kept
past the record freezes the follow camera on the shot for the rest of the
scene. The same applies to the shot of a cutscene timeline: when the timeline ends with no glide in flight, the camera keeps the shot and the follow ease
starts from it on the player's first step. When the port snapped to the zone pose at that point, the focus in `vozz`'s Genesis Tree record (a glide, `4C CD`, `21`) was about 700 units away from retail's for the rest of the film. The census is
`engine-core/tests/field_camera_shot_census_disc.rs`; the executing checks
are `engine-session/tests/talk_shot_release_disc.rs` and
`record_shot_release_disc.rs`.

The `s16` of APPLY is not a jump target. `urudre2`'s only door
record carries `45 C0 00 00` about `0x670` bytes before its `0x3F` -> `map01`
tail; read as a jump, a target of zero would restart the record.

## 0x43 ACTOR_CTRL - sub-dispatcher

22+ sub-ops, keyed on operand byte 0:

### 0x43 sub-0/1/A/B - scripted arc jump

```c
// Acquire halt if not already halted (or if system channel can override):
if (((ctx[+0x94] != 0) || ctx == _DAT_8007C364) &&
    (((ctx[+0x10] & 0x400) == 0) || (_DAT_801C6EA4[+8] != 0))) {
    ctx[+0x94] = pc;            // save resume PC
    ctx[+0x54] = 0;
    ctx[+0x10] |= 0x400;        // set HALT flag
    if (ctx == _DAT_8007C364) { // system channel: also halt caller
        caller[+0x94] = pc;
        caller[+0x54] = 0;
        caller[+0x10] |= 0x400;
    }
}
```

If `pbVar47[1] == 0 && pbVar47[2] == 0`: use ctx's current position (read `+0x14/+0x16/+0x18`); store negated-Y at `ctx[+0x8E]`. Else: decode target XZ from operand bytes via `(b & 0x7F) * 0x80 + 0x40` (or `+0x80` if high bit set); call `func_0x80019278(ctx)` for collision lookup of Y.

The halt bits do not stop the context that issued the op. The arm exits past the op (`0x801DF5B8`) and the record keeps stepping: only an **extended** op naming the halted actor waits, through the dispatcher prelude (`0x801DE90C..0x801DE944`), and `B2 F8 0A` clears the bit itself. `town01` P2[12] runs `C3 F8 01 ..` and then `4A 18 00` the same game frame, its wait counting while the player flies (a breakpoint on the VM slice entry, capture).

None of the operand halfwords is a resume PC. All three go through the
unaligned signed-16 reader `FUN_8003CE9C` and end up as arguments to the arc-hop
spawner `FUN_801D25EC`:

- `+3` and `+5` are its `a2` / `a3` (read at `0x801DF54C` / `0x801DF558` on the
  non-player arm and `0x801DF57C` / `0x801DF588` on the player one).
- `+7` exists only on **sub-A / sub-B** and is **negated into the Y** of the
  coordinate triple at `sp+0x30` (`0x801DF524..0x801DF530`).

Widths, from the arm's own exits: the shared tail at `0x801DF5B4` leaves
`j 0x801E3624` with `addiu s8, s8, 8` in the delay slot, and the `sub >= 0xA`
path adds a further `+2` at `0x801DF534`. So **sub-0 / sub-1 are 8 bytes and
sub-A / sub-B are 10** (`+1` each for the extended `0x80` header, which the
prologue at `0x801DE948` has already added to `s8`). See
`ghidra/scripts/funcs/overlay_0897_801de840.txt`.

`urudre2` `P2[9]`'s `C3 2B 0A 76 70 50 00 32 00 A0` therefore means `Y = -160`, not `PC = 160`.

If halt was *not* acquired: `j 0x801DEE4C`, which restores `s8` from the
invocation's entry PC (`s4`) instead of advancing.

<a id="the-op-is-a-scripted-jump"></a>

#### Arc motion

`FUN_801D25EC(actor, &landing, apex = +3,
frames = +5, release_ctx, 0x400, follow)` (`jal` at `0x801DF5AC`) builds the
same quadratic-Bezier clip as the player's ledge hop - peak `apex` units above
the higher endpoint, cursor step `0x1000 / frames` - on a helper ticked by
`FUN_801D5C08`, which writes the curve into the actor's `+0x14..+0x18` (and
`-Y` into `+0x8E` for a non-player actor). The chained record is a **release
watcher** (`FUN_801D5D60`): when the arc lands it clears `0x400` - the halt
bit this arm's acquire raised - from the arced actor, or, when the actor is the
player, from the calling context and the player both. `follow` is `1` for
sub-`1`/`0xB` and makes the watcher run the follow-camera ease on the player
while the arc flies. The disc has 492 clean sites across the four sub-ops
(`asset field-op-census`: `43 01` 293, `43 0A` 124, `43 00` 68, `43 0B` 7).
All 492 are extended: 323 move the player (`0xF8`) and the rest an NPC channel, and all but six are in partition-2 cutscene records.

The engine runs the arc. `legaia_engine_vm::field_ledge_hop_arc::ScriptArcRequest`
decodes the operand from the arm's loads; the cutscene timeline's `C3 F8` arm
and `FieldActorHost::spawn_arc_jump` (NPC channels) both reach
`World::start_field_script_arc`, and `World::tick_field_script_arcs` advances
the clip and the watcher. An NPC's height lives in
`World::script_actors.npc_heights` for as long as it stands where the arc put
it - the NPC position map carries X / Z only - and both play hosts place NPCs
through `World::field_npc_render_y`.

#### The follow camera during an arc

`FUN_801DB510(player)` is the whole
free-roam follow step, not just an ease: on a frame the player moved it
re-composes the shot (`jal 0x801DAB90` at `0x801DB5B4`), eases the live globals
toward it, and pins the focus to `-player` unless the zone's mode nibble is `5`
(`0x801DB724..0x801DB734`, `0x801DB820..0x801DB83C`). Because the watcher calls it every frame, the camera follows the player during a sub-`1` / `0xB` player arc, even in a cutscene. The engine does the same:
`World::script_arc_follow_camera` is true during such an arc, and for those frames the camera's tick runs its follow writeback and zone step even in a cutscene. It does not snap as at the end of a cutscene, because the watcher never calls `FUN_801DB8EC`. A camera glide that is still running keeps control of the camera.

The step belongs to the player's own tick, which the walk reaches ahead of the objects he touches and of a walk-on record's first slice. So a block that a record loads with `45 40` on the pass he steps onto its band shapes the ease of the next pass, and a glide a touched object arms starts from the pose this pass's ease left *(disassembly + capture: `kor5` `P2[1]`, `tower` `P0[4]`)*.

The step moves the projection distance `_DAT_8007B6F4` and loads nothing into the GTE. The main loop loads `H` at the top of a frame (`0x80016170..0x80016174`), and the snap (`0x801DB998`), a script's commit (`0x801DE170`) and a glide's tick (`0x801DD230`) load their own. A pass on which `H` was eased is therefore drawn with the angles it eased to and the `H` of the pass before *(disassembly)*; `Camera::gte_h` is that value.

<a id="the-acquire-refuses-an-actor-already-mid-arc"></a>

#### An actor already in an arc

The arm cannot take over the actor (`0x801DF384..0x801DF40C`) when the target has the halt bit set, `0x400`
and the scene word `*(_DAT_801C6EA4) + 8` is zero, and a failed acquire
leaves the PC on the instruction (`beqz v0, 0x801DEE4C`; `0x801DEE4C` is
`move s8, s4`) - the op waits and retries, it is never skipped. The scene word
is non-zero only while a placement's spawn section is being pre-run (set and
cleared around the spawn loop at SCUS `0x8003B73C` / `0x8003B928` and around
the two field-VM re-runs at `0x801E2820` / `0x801E2BBC`). The engine reads the
halt it can see - an arc still in flight on that actor
(`World::script_arc_target_halted`, the `FieldHaltHost::arc_target_halted`
hook) - and the VM returns `Halt` at the op on any refusal. The acquire's
other clause (an NPC target with no `+0x94` owner) is not modelled.

<a id="a-second-arc-flies-beside-the-first"></a>

#### Two arcs at once

`FUN_801D25EC` allocates a fresh
helper and watcher pair (`0x801D2634`, `0x801D2760`) and looks for no helper
already on the parent, and each helper writes its parent's position every
frame until it retires. The acquire refuses only a target that still carries
`0x400`, so a record that drops the bit with `32 <id> 0A` can arc the actor
again mid-flight. `edson` `P2[0]` sends flat `12` on a 470-frame arc at
`+0xF7`, clears its halt at `+0x127`, seats it with `4C 51` at `+0x13F` and
arcs it onto that seat with a 146-frame drop at `+0x1E7`; the long arc
outlives the drop and lands it on its own tile `(23, 58)`. A PCSX-Redux state in the middle of the sequence (`credits_edson_fullscreen_pcsx`) shows one live helper on flat `12`, its cursor `+0x9C` at 96% of the long flight and the flat's `+0x94` on
the drop's `C3 0C 0A`; a later one (`credits_edson_panel_pcsx`) has it on
`(3008, 7488)`. The engine keeps every arc it starts
(`World::start_field_script_arc`) and steps them in start order, so during
an overlap the later arc writes last. Retail does the same: `FUN_801D25EC` links
each helper at the tail of list `0`, and the walk runs from the head.

The pair is first visited a frame late, and outlives its landing.
`FUN_801D25EC` links the helper and the watcher on list `0`
(`FUN_80020DE0` with `_DAT_8007C34C`), at its tail (`FUN_80020454`). The
walk `FUN_8002519C` reads a node's next pointer before it runs the node
(`0x800251D8`), so if a record links the pair while it is the last node, the walk ends before the pair, and the pair's first step is on the next game frame. A
placement's or a talk's record runs on list `2`, after list `0`, and its pair also waits one frame. On the landing frame the helper and the watcher both set
their dead bit `8`; the next walk marks each freed (`0x2000000`) and the one
after unlinks it (`0x800251E8..0x800252A8`), so for those two frames, as for
the whole flight, the pair is a node behind the records and a node a record
links then (a camera mover, `FUN_801DD310`) is reached on the frame that
links it. A node the same slice linked ahead of it does not count: the walk
read the record's next pointer before the record ran.

Breakpoint films of the walk show each case. `tunnelc_field_route_walk`'s
`P2[6]` arcs the player (`C3 F8 01 17 2F 19 00 1C 00`) on the pass that shows
vsync `44`, and the player and the follow camera first move on `46`.
`jouinb_field_door_hop`'s `P2[6]` arms a glide on the pass after its player
arc landed and the mover `FUN_801DC0BC` runs on that pass, behind the dead
pair. `deroa_field_route_walk`'s `P2[9]` arms a glide with flat `23`'s arc
in flight and the mover runs behind the helper and the watcher on the arming
pass. The engine keeps the rule in `World::arc_pair_waits_a_frame`
(`FieldScriptArc::fresh`), `World::glide_armed_after_walk` and
`FieldVmState::dead_arc_slices`.

A pool actor spawned by a record is removed in the same way: an op-`0x34` colour tween
(`FUN_801DDC20`) that sets its dead bit stays in the list for the two walks that free it, and a pair linked in that time is reached in the frame that creates it. `nivora_cutscene_delilas_intro`'s flat-`85` record arcs flat `32` at
vsync `1886` with its tween still linked dead (`+0x10 = 0x02000008` on the
state at `1885`, `retail-exec actor-ticks`), and the one-step arc lands on the
arming frame; the record moves on at `1888`
(`FieldVmState::dead_pool_slices`).

The watcher calls the follow ease before it tests for the end
(`0x801D5D70..0x801D5DA0`, then `0x801D5DB4`), so the camera also follows on
the landing frame (`FieldScriptActorState::follow_landed`), with the focus on the landed player and not on the player's position at the start of the pass
(`tunnelc` `P2[6]`: focus X `-3008` on vsync `74`).

A glide started in the same slice before the arc is also linked after the end of the walk, so the pair is still not reached in that frame
(`FieldVmState::mover_linked_tick`): `deroa` `P2[9]` runs `45 0B .. 45 00` and starts the arc of flat `23` in one slice, and the arc takes its first step a frame later.

#### Retail capture of a player arc

`town01`'s walk-on tiles `(30..32, 19)`
spawn `P2[12..14]`, each a player arc `C3 F8 01 <x> 10 60 00 18 00` (sub-`1`,
apex `0x60`, frames `0x18`) behind a pad-direction test. From
`s3_rimelm_freeroam` with a position poke to `(3904, 2700)` and Down held
([`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)),
the crossing onto `(30,19)` spawns `P2[12]` (`FUN_8003BDE0(0x1E, 0x13, 12, 1)`
from `ra 0x801D218C`), `FUN_801D25EC` runs six vsyncs later with `a2 = 0x60`,
`a3 = 0x18` from `ra 0x801DF5B4`, and `FUN_801D5C08` / `FUN_801D5D60` tick
once per field tick for thirteen ticks. The player's `(Y, Z)` per tick is
`(-235, 2519) (-267, 2482) (-288, 2445) (-299, 2408) (-299, 2371)
(-289, 2334) (-268, 2298) (-236, 2261) (-194, 2224) (-141, 2187)
(-78, 2150) (-4, 2113) (0, 2112)` from a start of `(-192, 2556)` - every
sample equal to `bezier_at` over `build_hop_arc`'s control point with the
cursor stepping `2 * (0x1000 / 0x18)` a tick. The landing is the decoded
tile's centre, `(3904, 2112)` = tile `(30, 16)`, on the floor at `0`. The
peak is `-299`: `96` above the higher endpoint at `t = 0.5`, as the
construction states, and `107` above it at the curve's true minimum
(`t = 0.375` for these endpoints), so "peaks `apex` above" is the midpoint
height, not the extremum.

### 0x43 sub-2/3-6/7/8/9/C/D/E/F - actor / sound / face / position cluster

| Sub | Encoding | Effect |
|---|---|---|
| 2 | `[43, 2, a1, a2, a3, lo, hi, b6]` (8 bytes) | 3-actor talk via `FUN_801D2D38`. |
| 3..6 | 10 bytes (`[43, sub, x_lo, z_lo, x_hi, z_hi, start:i16, end:i16]`) | **Camera-register zone ramp** into `_DAT_8007B610` (sub-6) / `B614` (sub-4) / `B60C` (sub-5) / `B618` (sub-3) - see below. |
| 7 | 17 bytes | Spin-and-shrink deformation - [below](#0x43-sub-7--8---the-spin-and-shrink-deformation). |
| 8 | 2 bytes | Deformation reset: clears `+0x6D` and `+0x7A`. |
| 9 | 10 bytes (`[43, 9, x, y, z, ticks]`) | Explicit position. `ticks == 0` writes immediately (skipping the `0xFFFF` sentinel); otherwise `FUN_801DE698` spawns a `0x801F2840` actor whose tick `FUN_801DD4C4` eases the target from its **live** position by `t^2/d^2`. Port `legaia_engine_field::field_actor_timers::EasedMove`. |
| 0xC | 5 bytes `[43, 0C, close, hold, open]` | **Shutter blackout.** `FUN_801DE754` → `FUN_80020DE0(&DAT_801F2858, _DAT_8007C34C)`, whose tick `FUN_801DD784` emits two black quads whose height envelope closes / holds / opens over the three operands. At full envelope the two bars cover the whole 320x224 screen, so the beat is a shutter blackout rather than a letterbox crop. 31 sites land at real opcode boundaries disc-wide, in two flavours - see [`runtime-libs.md`](../../reference/functions/runtime-libs.md#fun_801dd784---the-shutter-blackout). Port `legaia_engine_field::field_actor_timers::ShutterBars`. |
| 0xD / 0xF | 6 bytes `[43, 0D\|0F, w, r, g, b]` | **Screen frame.** `FUN_801DE7BC` spawns template `0x801F2870` (`+0x72 = w`, `+0xB8/BA/BC = r g b`, `+0x50` = OT entry `3` for 0xD, `0` for 0xF), whose tick `FUN_801DD9D4` draws eight opaque `POLY_F4`: a `w`-wide band round the screen with an 8-unit bevel at each inner corner. `town0c` issues `43 0D 11 64 64 64`, a 17-unit grey frame, behind a scene fade. Port `ScreenFxState::screen_frames`, drawn by `screen_prim::screen_frame_prims` on both hosts. |
| 0xE | 2 bytes | Retire the first live screen frame: `FUN_8003CF04(_DAT_8007C34C, FUN_801DD9D4)` finds it by handler and `+0x10 \|= 8` kills it. |
| 0x16+ | - | No `case` arm in the original `case 0x43` inner switch; falls through with `iVar45 = param_2` (the dispatcher-default initialiser at line 4511 of the dump) - halts at PC. |

### 0x43 sub-7 / 8 - the spin-and-shrink deformation

`[43 07 id flags:u32 h0 h1 h2 h3 frames:s16]` (arm `0x801DF6F8`) writes row
`id` of the table at `DAT_8007BE60` (12-byte stride: the four halfwords at
`+0..+6`, `flags` at `+8`), stores `id` into the actor's `+0x6D`, and ramps
`+0x7A` through `FUN_8003C5F0(+0x7A, 2, ..)`: `0 -> 0x1000` over `frames`, or
`0x1000 -> 0` over `-frames` (`0x801DF75C..0x801DF79C`). `43 08`
(`0x801DF7AC`) zeroes `+0x6D` and `+0x7A`.

While `+0x7A` is non-zero the object draw (`FUN_8001B964` on the field,
`FUN_80048A08` in battle) hands each object to the shatter renderer
`FUN_80029888` with `+0x7A | row[+8] << 16` instead of the plain dispatcher.
It breaks the model into its triangles: each one spins about its own centroid
(`RotMatrix(a, 0, a)`, `a = +0x7A << 4`, none under flag `0x10000`), shrinks by
`0x1000 - +0x7A` under flag `0x40000`, and is pushed away from the burst
centre `-off` by `+0x7A / 128` of its distance, so as the ramp reaches
`0x1000` the body flies apart and vanishes. Flag `0x20000` keeps the triangles
in place, and the sweep flags break the body up behind a moving front. The
per-triangle maths and the flag table are in
[`renderer.md`](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8).
`town0b`, `uru`, `rugi`, `noaru`, `nilboa` and a dozen more scenes run it; the
shipped flag words are `1`, `4`, `5`, `6`, `7` and `0xC`.

Port: `World::npcs.face_rows` / `faces` / `face_ramps`, read back as
`World::field_npc_shatter`, which both hosts pass to the shatter kernel
(`legaia_render_kernels::shatter`) to break the NPC's mesh into its
triangles; the draw pose is untouched. A placed object keeps the level on its own
context (`FieldCtx::field_7a`, read back as `World::object_shatters`), so a record
that names one (`C3 05 07 ..`) breaks up that object: `rugi`'s warp pads lose their
light this way after a landing, and `noaru`, `taiku`, `jou`, `conc3` and `vozz` use
it on scenery. A player target writes the row and draws undeformed. The sweep's view frame is not modelled
([`renderer.md`](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
The battle reads the same row table: the Jette hook writes row `2` there.

### 0x43 sub-3..6 - the camera-register zone ramp

The arm at `0x801DF628` (one copy per sub-op) calls
`FUN_8003C6A4(dest, 4, x_lo, z_lo, x_hi, z_hi, start, end)`, which allocates
an actor from the descriptor pool at `&DAT_80074304`. That descriptor's `+8`
word is `0x80037018`, so the actor's per-frame `+0x0C` handler is the
**player-zone ramp** ([motion-vm.md](../motion-vm.md#fun_80037018-is-not-a-slot-of-this-pool)):
while the player stands inside the tile rectangle, `dest` lerps from `start`
to `end` on his **Z**. X is a gate only. The four byte operands are tile
coordinates (`tile * 0x80 + 0x40` in world units); both halfwords come through
`FUN_8003CE9C` and are sign-extended, so the end value may be below the start value.

All four destinations are **field camera-configuration registers**, read by
the field-overlay camera composer (`0x801DABA4` in PROT 0897) into the same
camera descriptor whose ten fields are the retail camera globals:

| register | sub-op | store site | camera role | zone-miss default |
|---|---|---|---|---|
| `_DAT_8007B60C` | 5 | `0x801DAF28` | pitch (`_DAT_8007B790`) | `0x1B8` |
| `_DAT_8007B610` | 6 | `0x801DAF4C` | yaw (`_DAT_8007B792`) | `0` |
| `_DAT_8007B614` | 4 | `0x801DAF3C` | eye-space Z (eye-back depth); sign picks the orbit side | `0x4000` |
| `_DAT_8007B618` | 3 | `0x801DAFEC` | GTE `H` (`_DAT_8007B6F4`) | `0x300` |

The pitch default is the same `0x1B8` `FUN_80025C24` seeds at field entry, and that
identifies the register. Every decoded on-disc site is sub-3,
i.e. a **projection ramp** - the field of view opens or closes as the player
crosses the zone. Ports: `engine-field::register_ramp` (spawn + record) +
`World::tick_register_ramps` (the handler) + `Camera::tick_globals` (the
consumer).

Nothing counts down, so a ramp lives until the scene does. The MAN loader's
second retire sweep (`0x8003B414..0x8003B43C` in `FUN_8003AEB0`) ORs the
kill bit into every node whose `+0x0C` is `0x80037018`, and the next scene's
camera-zone record load (the loader `FUN_801DBC20`, stores at
`0x801DBD90..0x801DBE84`, reached through the query `FUN_801DE3E0` at
`0x801DE3F8`) rewrites all four registers. The port does both in `World::man_load_actor_reset`: the
records go and the register file returns to its zone-miss set. The two
decoded sites are `retockin` (Ratayu) `P1[0]` and its ending version `edretoin` `P1[0]`, both `43 03 0E 5A 13 5F 58 01 A0 00`.

Not a "sound register ramp" writing four target values over a `ticks`
duration with a `curve`; see
[re-do-not-re-walk.md](../../reference/re-do-not-re-walk.md).

### 0x43 sub-0x10..0x15 - screen-widget family + VRAM blit

These sub-ops are the script-side drivers of the PROT-0900 **screen-effect
widget family** ([move-vm.md § consumers](../move-vm.md); engine port
`engine-effects::screen_fx`) plus one VRAM rect-copy op. Dispatch: the op-0x43
arm (`0x801DF354`, main-JT slot for opcode 0x43 at `0x801CECC0`)
bounds-checks the sub-op (`< 0x16`) and jumps through the 22-entry JT at
`0x801CEDA8` (PROT 0897 file `0x590`, base `0x801CE818`); entries
0x10..0x15 land on the arms below.

| Sub-op | Encoding | Callee (PROT 0900 unless noted) | PC delta |
|---|---|---|---|
| 0x10 | `[43, 0x10][x][y][w][h][tex_x][tex_y][clut_x][clut_y]` i16s + `rgb` u24 | `FUN_801F8004(operand+1)` - **sprite-widget spawn** (inline 19-byte record; the widget script at record `+0x13` is the `0x40` run *after* this op, which the VM steps over as data) | +21 |
| 0x11 | `[43, 0x11][l][t][r][b][dur]` u16s | `FUN_801F8D4C(l,t,r,b,dur)` - **screen-mask (iris) rect tween** | +12 |
| 0x12 | `[43, 0x12][src_x][src_y][w][h][dst_x][dst_y]` s16s | `FUN_800468A4(6, …)` (SCUS) - **GP0 `0x80` VRAM→VRAM rect copy** into OT slot 6 (packet builder `FUN_80057914`; `src_y += 0xF0` under the back-buffer flag `DAT_8007B74C`); **dual call** when `w > 0xFF` with offset shifts `(+0xF0, _, -0xE0, _, +0x100, _)` and a 0x100 clamp - the same >256-wide two-page split as the panel widget. Nine ending scenes issue it, once before each `0x13` panel (below). | +14 |
| 0x13 | `[43, 0x13][x][y][w][h][tex_x][tex_y]` i16s | `FUN_801F88FC(operand)` - **image-panel spawn** (record read from operand+1) | +14 |
| 0x14 | `[43, 0x14][x][y][scale][dur]` s16s | `FUN_801F8E6C(x, y, scale, dur)` - **panel move/scale** (`scale` 4.12 fixed) | +10 |
| 0x15 | `[43, 0x15][x_left][x_right][y0][y1][y2][y3]` i16s | `FUN_801F8F28(operand+1)` - **letterbox config** | +14 |

On disc the family is exclusive to the **ten** ending-sequence scenes
(`edteien`, `edbylon`, `edbalden`, `edlast`, `edretoin`, `edkorout`,
`edson`, `edstati3`, `edbubu`, `eddoman`), all but one site in partition-2
(cutscene-timeline) records. Decoding every partition record of every MAN of every CDNAME scene (124 scene blocks, 101 of them with a MAN, 103 MANs in total: 90 bundle MANs and 13 streaming variants) finds 311
**widget** sub-op sites among 1081 decoded op-`0x43` sites. The disc-gated
test `crates/engine-core/tests/screen_fx_widgets.rs` re-runs that census and
**prints** it, asserting only that each spawn sub-op is carried by some scene
and reaches a draw list - so the count and the ten-scene list are a
measurement, not a gate. The one exception to "partition-2" is
`edlast` `P1[0]`, the scene's system script: it ends with a sub-`0x11` letterbox mask (`+0x4C`, rect `0, 16, 320, 204`), decoded with no error from
the record's start to its idle tail. The choreography:
mask-to-black (`0x11` with the degenerate rect `[0x20,0x20,0x20,0x20]`) →
fullscreen photo panel (`0x13`, every retail record `[0,0,0x140,0xE0,
0x200,0]` - the >0x100-wide two-page split is exercised by every use) →
shrink-to-corner (`0x14`, scale `0x700`) → credit-name sprite strips
(`0x10`, all 218 records CLUT row 475); `edlast` is the credits crawl and
the only letterbox consumer.

The widgets are scene content. Each spawn is a node on actor list 0
(`FUN_80020DE0(descriptor, _DAT_8007C34C)`, `0x801F891C` for the panel), and
a scene load frees every scene node on that list. Walking the list in the
mednafen ending states: `ending_panel_corner` (`edteien`) holds the mask, the
panel and two credit sprites; `ending_scene_load_gap`, the load into
`edbylon`, holds only the three persistent head nodes; and
`ending_vignette_biron` holds the one mask spawned by `edbylon`'s own record. The
port drops the widget host in `World::man_load_actor_reset`; kept, a
vignette's corner panel drew the next scene's VRAM at `(512, 0)` over it. Sub-0x12 is not a widget op, so the 311 above
leave it out; `asset field-op-census --only "43 12"` finds twelve clean
sites over eleven MAN carriers - every ending vignette but `edlast` - each
directly before a `0x13` panel with the same payload, so it is what stages
the panel's source image (the grab described at the end of this section).

Sub-0x12 detail (the only one with non-trivial logic):

```c
c = signed16(operand[5..7]);
if (c > 0xFF) {
    func_0x800468a4(6, signed16(operand[1..3])+0xF0, signed16(operand[3..5]),
                       signed16(operand[5..7])-0xE0, signed16(operand[7..9]),
                       signed16(operand[9..11])+0x100, signed16(operand[11..13]));
    c_clamped = 0x100;
} else {
    c_clamped = c;
}
func_0x800468a4(6, signed16(operand[1..3]), signed16(operand[3..5]),
                   c_clamped, signed16(operand[7..9]),
                   signed16(operand[9..11]), signed16(operand[11..13]));
```

The shifted call is issued **first**, so the unshifted copy comes on top of it in the ordering table. The three shifts are deliberately asymmetric - the
source advances `0xF0`, the destination `0x100`, and the width shrinks by
`0xE0` rather than the `0x100` an even split would use.

`FUN_800468A4` itself guards `0 < slot && slot < _DAT_1F8003A6`, so
**slot 0 is rejected** along with any overrun, and the guard runs before
the primitive buffer is advanced - a rejected call allocates nothing. On success it adds `0xF0` to the **source** Y when the back-buffer flag
`DAT_8007B74C` is set (the second framebuffer page starts 240 lines
down; the destination corner is never biased), then builds the packet.

`FUN_80057914` assembles the six-word primitive - the shape libgpu calls
`DR_MOVE`:

| Word | Contents |
|---|---|
| `+0x00` | OT tag; only byte `+3` is written here (packet length, `5` or `0`) |
| `+0x04` | constant `0x01000000` |
| `+0x08` | constant `0x80000000` - GP0 command `0x80` |
| `+0x0C` | source corner, `y << 16 \| x` |
| `+0x10` | destination corner, `y << 16 \| x` |
| `+0x14` | extent, `h << 16 \| w` |

The length byte is `0` when **either** extent is zero. Both this builder
and its sibling MoveImage queue `FUN_80058490` kill on the same
predicate, `w == 0 || h == 0`; in each the disassembly is a pair of
branches (`beq w,0` to the dead path, then `bne h,0` to the live path),
which the decompiler renders as short-circuit `||` in one and nested
`if`s in the other. They differ only in **failure behaviour**:
`FUN_80057914` still writes the whole packet body and merely tags it
zero-length, while `FUN_80058490` queues nothing and returns `-1`.

With a zero-length tag the GPU skips the packet, although it still occupies its ordering-table slot. The coordinate words are written in both cases.

Engine port: `legaia_engine_vm::vram_rect_copy` (`build_packet` /
`enqueue` / `op43_sub12_calls`). The VM arm calculates the split and passes the one or two calls to the host in order.

Nine of the ten ending scenes (`edteien`, `edbylon`, `edbalden`,
`edretoin`, `edkorout`, `edbubu`, ... - all but the `edlast` credits crawl) each issue
`43 12 00 00 00 00 40 01 E0 00 00 02 00 00` just before the image panel
`43 13` with the same payload: copy the frame the GPU has drawn (`(0, 0)`,
`320 x 224`) to `(512, 0)`, which the panel then shows as the vignette's
photo, shrinking it into a corner beside the credit names. On the console
the framebuffer is VRAM; the port's frame lives in a GPU attachment, so the
copy waits on a frame-grab handshake (`World::framebuffer_grab_pending` /
`land_framebuffer`, `crate::world::FrameGrab`): a play host reads its drawn
frame back into the display page (`legaia_render_kernels::vram_capture::land_display_frame`),
and the next drain (`World::apply_vram_rect_copies`) runs the copy. The frame
read back is the finished one, as the console's copy reads the displayed
framebuffer: the native window re-renders the target it presents (screen
layers and enhancement passes included), the browser page reads its canvas
after the volumetric fog and both screen-prim passes. One layer is left out of
that frame: anything textured from the copy's own destination
(`World::framebuffer_grab_dests`, filtered in the shared
`screen_layers::compose_screen_prims`). On the console the copy runs in the
frame it is queued, before the image panel over `(512, 0)` draws; here it
waits for the readback, so the panel would draw the stale destination and be
read back into its own photo. Both play hosts take part; a host that cannot
read back leaves the handshake off and the copy runs at once.
