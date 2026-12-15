# Cutscene: per-actor channels of the vignette actors

Part of [cutscenes](../cutscene.md): the per-actor channels the vignette actors run.

The "characters doing things" during the narration are **per-actor script channels**.

## Retail

Scene setup `FUN_8003AEB0` calls `FUN_8003A1E4` once per MAN partition-1 placement
record `1..N1`, spawning one script context each: the record base becomes the context's
bytecode buffer (`actor[+0x90]`), its first opcode the entry PC (`actor[+0x9E]`), and its script
id (`actor[+0x50]`) is `partition-0 count + placement index` - the id space the cross-context
(`0x80`-bit) ops resolve through `FUN_8003C83C`.

The `opdeene` timeline drives them. After the camera-configure opening it **halt-acquires**
channels `0x05..0x0F` (a sweep of `4C 85` = op `0x4C` n8 sub-5 against each target), then pokes
them beat by beat - a `4C 45` (n4 sub-5) parameter write, a `4B` morph-lane arm, an `A3`/`23`
MoveTo. The poke itself does the work (the morph envelope runs on the actor's anim clock and the
walk kernel moves it), and the timeline waits on a context flag. The channel's own placement
script does not respond: it runs only while a touch engages it.

```mermaid
sequenceDiagram
    participant T as Timeline record
    participant C as Actor channel
    T->>C: 4C 85 halt-acquire, sets 0x400
    T->>C: poke: 4C 45, 4B or MoveTo
    Note over C: anim clock + walk kernel<br/>carry out the beat
    T->>C: B2 id 0A resume
    T->>C: B3 id bit, flag test
    Note over T: PC holds while the bit is set
    C-->>T: bit clears
    Note over T: timeline advances
```

## Port

[`legaia_engine_field::field_channels`](../../../crates/engine-field/src/field_channels.rs):
`spawn_channels` builds one `FieldChannel` per placement (with the retail script-id rule),
spawned alongside a cutscene timeline in
[`World::install_cutscene_timeline_record`](../../../crates/engine-core/src/world.rs).

- A channel's own script runs only in the load-frame spawn pre-run
  (`World::pre_run_field_channel_prologues`, one `FUN_80039B7C` slice: ops until a yield, a
  park, or a `0x21` NOP). After that it stays parked, because retail steps a placement context
  only while a touch holds its `+0x10 & 0x100` up and a poke does not raise it (see
  [`script-vm/engagement.md`](../script-vm/engagement.md)).
- The timeline's cross-context pokes run against the resolved channel context (the acquirer
  clears the target's halt bit - the poke from the owner is the resume signal). Scripted moves
  write through to `World::npcs.positions`, so the field render and interact probes follow.
  The other way round, the op reads the placement where it stands: retail has one `+0x14` /
  `+0x18` per actor, which its walks write and the op's `s5` reads, so a placement's walked,
  wandered or eased position is taken onto its context before any op on it runs
  (`World::seat_ctx_on_live_npc`; a seat the same slice already wrote stays). Without it a `CD <id>` box
  test from a timeline, a talk or a placement slice reads the seat the context last took
  and misses an actor that has walked into the box.
- A `0x4B` poke is not a clip cue: the arm writes the actor's VDF morph lanes (the sub-entry
  bytes at `+0xB0`, the ramp velocities at `+0xB8` / `+0xC8`) and never touches `+0x5C`, so it
  lands on `World::npcs.morphs`
  ([`field-ambient-fx`](../field-ambient-fx.md#the-vdf-vertex-morph-chain)). The clip re-targets
  the hosts play come from the `A2` ExecMove pokes and the `4C 51` run's move-anim id
  (`World::npcs.anim_cues`, `record = anim id - 1`, the same rule as the placement anim byte).
- Channels are cutscene-scoped: they drop when the timeline completes.

Disc-gated `crates/engine-scene-host/tests/opdeene_field_channels.rs` cold-boots `opdeene`, asserts 13
channels spawn with the right ids, and observes them execute, raise animate cues and take
timeline pokes.

## Placement-default idle clips

A halt-acquired channel keeps playing its clip: retail's
per-actor animation tick (`FUN_8003BC08 → FUN_80021DF4`) advances each actor's keyframe
interpolation every frame, independent of the parked script PC. The play-window render builds a
looping [`FieldClipPlayer`](../../../crates/engine-field/src/field_anim.rs) from each on-screen
placement's default anim id (`record = anim id - 1`) and ticks it every frame, gated only on
Field mode. The clip source is the **per-scene ANM bundle** (`player_anm::find_in_entry`, the
type-`0x05` section of the scene's first PROT slot), and its descriptor count is **not
uniform**: `town01`'s bundle surfaces at count `3`, while `opdeene` (PROT 749), `opstati` (754)
and `opurud` (764) only surface at count `≥ 5`. The lookup searches
`SCENE_BUNDLE_DESCRIPTOR_COUNTS = [3, 5, 6, 7]` and takes the first bundle any entry yields; a
hardcoded `3` resolves no bundle for the three prologue scenes and renders their actors as a
frozen tableau. Disc-gated `opening_scene_anm_bundle.rs` pins the invariant.

## Channel-completion handshake

A cross-context `CFLAG_TST` (`B3 <id> <bit>` = op `0x33` with
the `0x80` bit, targeting a channel's `ctx[+0x50]` id and testing `ctx.flags & (1 << bit)`) is
the beat-completion wait. Retail's op-`0x33` arm holds the PC on a set bit and advances once it
clears (`0x801DEE44`). `step_cutscene_timeline` models it: on a failing cross-context `0x33` it
**parks** (`CutsceneTimeline::channel_wait`), re-tests the awaited bit each tick, and resumes
past the op once it is clear. The park is bounded by `CHANNEL_WAIT_PARK_TIMEOUT`: a channel the
port cannot advance to drop the flag falls back to a by-width step-past, so the prologue never
stalls. Bit 10 (`0x400`, the halt/busy bit the acquire sweep toggles) is a suspension *verify*
(`B3 <id> 0A`), not a completion wait, so it steps past by width; so do a bare
(non-cross-context) `0x33` and the `0x2D` / `0x30` flag-tests. Unit-covered by
`cutscene_timeline_parks_on_channel_wait_until_flag_clears` plus the timeout fallback.

## Player-channel (`0xF8`) ExecMove / halt-acquire

Door-cutscene records drive the **player**
through the same handshake: `A2 F8 <move_id>` (ExecMove) pokes a move-table clip onto the
player, then `C3 F8 <sub> …` (op `0x43` sub-0/1/A/B halt-acquire) waits for the motion (jou's
castle-door record `P2[5]` at `+0x60`; the record's terminal `0x3F` to `jouina` sits at
`+0xD0`). Retail resolves `0xF8` to the live player object (`_DAT_8007C364`, `FUN_8003C83C`,
`li v0,0xf8` / `lw v0,-0x3c9c(v0)`; the same compare is inlined twice more in the halt-resume
kernel `FUN_8003774C`, at `0x800377A0` and `0x80037E04`). What the retail arms do, from the
disassembly:

- **ExecMove arms nothing.** The `0x22` arm at `0x801DE998` writes only the target's `+0x5C` /
  `+0x5E` / `+0x56`, calls the clip selector `FUN_800204F8` and advances. It never sets the
  `0x400` halt bit or a wait field.
- **The halt-acquire creates the wait object.** `0x801DF384` saves the op pointer into `+0x94`
  and ORs `0x400` into `+0x10` for the target (and, when the target is the player, for the
  calling record too, `0x801DF404`), then `0x801DF5AC jal 0x801d25ec` spawns the glide actor
  plus a release helper (handler `0x801D5D60`) carrying `watch` / `owner` / `mask = 0x400`. The
  helper polls the glide actor's done bit (`0x801D5DB4 andi v0,v0,8`) and clears the halt
  (`0x801D5DD4`, plus the player's own at `0x801D5DFC`).
- **The record does not park on the acquire.** The acquire advances (`0x801DF5B8 addiu
  s8,s8,0x8`: 9 bytes extended for sub-0/1, 11 for sub-A/B; a failed predicate advances 0). The
  park happens at the *next* cross-context op, through the VM prologue's generic busy gate
  `0x801DE90C..0x801DE944`, which returns the unadvanced PC that the run loop reads as "stop
  this frame" (`0x8003CFF0`). There is no backward resume PC: the two halfwords at operand
  `+3` / `+5` are `FUN_801D25EC` tween arguments read by `FUN_8003CE9C`, not a jump target.

The engine spawns no player channel, so
[`field_channels::resolve_target`](../../../crates/engine-field/src/field_channels.rs) returns
`None` for `0xF8` and `run_spawned_record_slice` models the two ops directly. The ExecMove emits
the `ExecMove` field event and arms an in-flight countdown
([`CutsceneTimeline::player_move_frames`](../../../crates/engine-field/src/cutscene_timeline.rs),
standing in for the playout, since engine player pokes complete synchronously). The halt-acquire
**parks** at the op (`CutsceneTimeline::player_wait`) until the countdown drains, then steps
past it by encoded width, so the record flows on to its trailing scene change. A halt-acquire
with no move in flight completes at once; the op-`0x38` halt-acquire variant resumes forward at
its post-instruction PC. The engine parks at the acquire itself, where retail parks at the next
cross-context op. Unit-covered by
`cutscene_timeline_player_channel_door_reaches_scene_change`; the disc-gated
`chapter1_hub_depth_oracle` drives the jou castle door through this path to
`SceneEntered("jouina")`.

## An arced NPC parks the next op aimed at it

Against a placement the halt-acquire is the
scripted arc (`World::start_field_script_arc`), and the busy gate is modelled as retail runs
it: a cross-context op whose target placement still carries the arc's halt bit holds the record
at that op until the arc lands (`World::script_arc_halts`). `eddoman` `P2[7]` arcs placement
`0x16` over 36 frames (`C3 16 01 68 63 46 00 24 00`) and then verifies it with `B3 16 0A`; held
there, its white flash stays up as long as the retail film's.

The gate reads the bit (`+0x10 & 0x400`, `0x801DE90C`), not the arc. The halt clear `32 <id> 0A`
is exempt from it (`0x801DE8E0..0x801DE904`) and lowers the bit while the arc helper flies on, so
the ops after it drive the actor mid-flight (`World::clear_script_arc_halt`). `edson` `P2[0]`
flies both Seru across its aerial shot on 470- and 370-frame arcs, waits for the 320-frame glide
(`4C CD`), then clears both halts (`B2 0C 0A`, `B2 0D 0A`) and re-stages them at once: the shot
lasts the glide, about 300 vsyncs in the retail film, not the arcs (disc-gated
`edson_aerial_shot_disc`).

The player's own leg takes the same exemption and keeps walking. A record's compass leg on the player (`C1 F8 ..`) parks its next op on him until the leg lands, but `32 F8 0A` lowers the bit and the ops after it run at once while the player tick plays the leg out: `deroa` `P2[9]` clears it under a `C1 F8 00 54` leg, re-seats Vahn with `A3 F8 0F 75` and the leg walks on from the seat, a step past it on the seat's own frame since the kernel steps after the slice (`CutsceneTimeline::player_halt_cleared`). The retail film has every frame of it.

## Two more spins hold the record

Besides the clip end latch (`AD <id> 08`), a record spins on
an actor's morph envelope ADVANCE bit (`AD <id> 0B`, `+0x62 & 0x800`), which the ramp envelope
`FUN_80020740` raises when the lanes have drained; the record holds there while the world runs
that actor's envelope (`MORPH_ADVANCE_SPIN_TIMEOUT` bounds it). `edlast`'s lily closes that way
(`AC 00 0A`, `AB 00 0D`, `AC 00 0B`, `AD 00 0B`) and holds the shot about 520 vsyncs. And the
clip a `4C 51` seat names is bound at the op, as `A2` ExecMove's is, so a seat followed by
`AD <id> 08` waits for that clip: `edkorout` `P2[0]` seats placement 9 on move `21` and waits
about 95 vsyncs for it before move `22` ([`script-vm-menuctrl.md`](../script-vm-menuctrl.md#sub-1-the-seat-binds-its-move-clip)).
The end-latch spin on a placed object waits on that object's own clip: `edbylon` `P2[19]` swings
the dojo door (`AC 04 07`, `AC 04 01`, `AB 04 03`, `B1 04 00`) and holds the door shot with
`AC 04 08` / `AD 04 08` for the 30-frame swing, about 60 vsyncs, before the pull-back
(`World::object_prop_clip_running`; disc-gated `edbylon_door_spin_disc`). The record closes the
door with the same spin (`AB 04 07` reverses the clip, `AD 04 08` at `+0x393`), so the `AC 04 08`
before it has to clear the latch the opening swing left. Retail's clip tick and script ops share
one actor word; the port keeps the prop's cursor word apart from the channel's context word, and
carries the end latch across before each op (`World::mirror_object_tick_bits`). A retail film of
the chain holds this shot `380` vsyncs against the engine's `380` ticks with both spins in place.
The tick also consumes a restart request (`0x200`) on that word, so the same mirror carries its
clear: `bylon` `P2[12]`, the dinner's opening, opens the meal hall door with `CC 04 36` (`|= 0x28A`,
re-seat on the last frame and hold), and a context word still holding the spawn's `4C 35` restart
moved only the reverse bit, leaving the door shut through the dinner (disc-gated
`bylon_dinner_disc`).

The restart is seated before the frame draws. `FUN_800204F8` binds a new clip (cursor `0`),
consumes the request (`0x800205F8..0x80020630`: frame `0`, or the last frame under the reverse
bit) and steps the cursor in one call, all ahead of the draw that reads `+0x68`, and it runs once
a game frame with its step multiplied by the frame step (`0x80020660`). The New Game opening's
walk-out shows each part of that: Vahn raises a hand to his head (scene record 45, clamped),
holds it there (record 46), and lowers it by binding record 45 again with restart and reverse
raised. A PCSX-Redux film from `s2_rimelm_town01` draws record 45 from cursor `8` on its bind
frame, steps it `8` on every second vsync at frame step `2`, and draws the reversed clip from
cursor `136`. The player's clip (`FieldPlayerAnim::tick_scaled`) steps on the same grid and
emits the pose after the step; a scene pick whose clip the frame tail resolves takes the bind
frame's step when it lands (`World::drain_field_anim_cues`). Emitted before its step, it drew
record 45's frame `0`, the hand at Vahn's side, for one vsync between the hand on his head and
the hand coming down (disc-gated `opening_hand_on_head`), and every pose a vsync behind retail.

An NPC re-target follows the same call. An ambient walker's stream requests its walk or its
standing move, and the field-actor driver runs `FUN_800204F8` after the stream on the same frame,
so the new clip draws one step in on the frame it binds (a walk film of
`town01_npc16_dialogue_first_page`: cursor `8` on each villager's switch). The port binds the
request in the frame tail's cue drain, after the frame's anim tick, and steps it there. A
cross-context poke takes a second step when the target's own tick runs later in the same walk
(`World::bind_npc_scene_clip`). A party-bank clip, which the hosts bind at the frame tail's cue
drain, takes both steps there (`FieldNpcState::poked_cues`): `vozz_ozma_hatching_hover`'s
`P2[17]` seats flat `7` on party clip `16` with `CC 07 51 .. 80 10`, and retail draws it from
cursor `16` on the seat's pass. An ambient stream's own request keeps its one step.

The player's tick leads the frame. Retail's actor-list walk (`FUN_80016444` -> `FUN_8002519C`)
runs list 0 first, and the player's node (tick `FUN_801D1344`: the pad step `FUN_801D01B0`, the
settle `FUN_801D1BA0` with the clip tick `FUN_800204F8` at its tail, the touch dispatch and the
camera update) is that list's first live node. The dialogue pager, the system channel
(`FUN_801DA51C`) and the scene's record contexts follow it on list 0, then the ambient parts
(list 1) and the placements (list 2) - a RAM walk of the lists in `town01`'s opening. So a record
reads the player as this frame left it: the spin on Vahn's hand-raise (`AD F8 08`) sees the end
latch the frame record 46 lands its last step and binds record 47 on that frame (vsync `1558`).
The port runs the player's step, settle, motion test and clip tick ahead of the field scripts in
the same order, and a record's poke or seat of a scene clip binds and steps it the frame it is
made (the op calls the consumer). The poke of the idle base that ends the hand-lowering binds the
party clip at cursor `0` on the poke frame, as retail's `+0x5E = 2`, `+0x68 = 0` at vsync `1628`.
The opening's three beats then hold `38`, `34` and `36` vsyncs on both.

A helper record's shot frames through the follow arm (`camera_view::field_follow_view`), which
for a follow shot folds a negative eye depth into its magnitude. Under a scripted shot it keeps
the sign, as GTE `TR` does: the same window shot glides the depth through zero, the lens passing
through the wall to the sky.
