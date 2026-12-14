# Battle action states: spirit, done, run and capture

Part of [the battle action state machine](../battle-action.md): states `0x3C` to `0xFF` in detail.

## State `0x3C` - Spirit / Item - pre-arm

A party caster is framed at the near depth first (`ctx[+0x6D0] = 0x800`, `0x801E3B34..0x801E3B3C`). `FUN_801D5854(actor, 6)`. Sets `actor[+0x1DA] = actor[+0x1E7]` (queued anim), the ring commit's [clip](../battle-action-helpers.md#the-commit-clip-actor0x1e7) (`9` for Item). Sets `ctx[+0x243] = 1` ("action in progress" marker). **Seeds the `(class, tier)` pair `actor[+0x1E8]` / `+0x1E9`** ([below](../battle-action-exit-gates.md#the-class-tier-seed-at-state-0x3c)).

Item leg also writes HUD via `_DAT_80077332..+0x35C`; `actor[+0x1DF] == 0xFE` (the Point Card) → label = `s_Points_returned_801CED34`. Non-Item computes MP cost (with ability-bit half/quarter, read off a party member's record only - a monster caster pays the record price), subtracts from `actor[+0x150]` with a bare `subu`; for party_id < 3 fires `FUN_801D8DE8(7, 0)` (UI element). Always fires `FUN_801D8DE8(0x4C, 0)` (HUD label).

**Next:** `0x3D`.

## State `0x3D` - Spirit - wait

`FUN_801D5854(actor, 6)`. Holds while `actor[+0x1DA] != actor[+0x1D9]`, and `0x3C` staged that byte with neither `+0x1DC` commit bit, so the idle's natural end commits it: an Orb's Heal stands `51` vsyncs here on the last `384` cursor units of its idle (port `World::spirit_stage_waits_for_cycle`). When matched, clears `actor[+0x1DA]`, calls `func_0x801F3990` (the [cast audio-cue dispatcher](../battle-action-helpers.md#battle-helper-functions)). This is the **only** state that reaches that dispatcher, and an ordinary item use is the door into it - see [the one caller](../battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state).

**Next:** `0x3E`.

## State `0x3E` - Spirit - fire

`FUN_801D5854(actor, 6)`. Holds while `actor[+0x1D9] != 0`. Calls `func_0x800319A8(0x21)` and `FUN_801D8DE8(0x4C, 1)`. A party member's spell (`+0x1DE == 2`) also sends its name plate out, `FUN_801D8DE8(0x34, 1)` (`0x801E3E78`). For item class 5 (gauge extension, `0x801E3E90..0x801E4018`) it raises HUD elements `0x0F` / `0x52`.

The class-5 arm also draws one `rand()` (`0x801E3F2C`) for the camera variant `(rand % 2) * 2`, sizes the AP bar (record `0x0F`'s width `0x80076D7E`) off the target - its AGL `+0x154` less six, or `base * 7 / 5 + 8` with no ceiling when its `+0x1F9` byte is up or its spent turn (`+0x16C == 0`) was a Spirit action - stages the extended gauge `min(0x120, target base * 7 / 5 + 8)` into `ctx[+0x6DC]` and the actor's spirit `+8` (`+10` with ability bit `0x200`) capped at 100 into `ctx[+0x6DE]`, a gauge extension rather than damage (`spirit::gauge_extend_fire`).

Otherwise re-fires UI elements 6/0x4E/0x4F (monster effect) or 7 (party effect) per slot, and a queue head of `0xFE` (the Point Card, whatever the category) re-sizes the frame (`FUN_801F0348`), pulls it in to three quarters (`0x801E40A4..0x801E40B8`) and commits class `0x0E`. Sets `ctx[+0x6D8] = 0x20` (post-cast timer).

**Next:** `0x3F`.

## State `0x3F` - Spirit - wait & fire damage

`FUN_801D5854(target, 6)` on the stacked `+0x1DD` (`lw a0,0x20(sp)` at `0x801E40D8`), so the camera turns from the caster to its patient here, on the same arm `0x40` runs. Decrements `ctx[+0x6D8]`. On expiration: calls `func_0x800402F4(actor[+0x1E8], actor[+0x1E9], target, party_id-1)` - the **damage application primitive**, and the moment a committed item takes effect (port `World::fold_battle_item_action`). Sets `ctx[+0x6D8] = 0x80` (post-damage cooldown).

The call does not test the actor's side: a monster's heal or buff (a spell record class under `0x14`) runs this band too, and the applier with the record's pair is its whole outcome. An Orb's Heal is `FUN_800402F4(0, 0, ..)`, `+200` with no popup, after its flight has already struck the same ally in `0x3E` ([the hit arm](../battle-action-helpers.md#fun_801e09f8---cast-effect-census--projectile-flight--impact)).

**Next:** `0x40`.

## State `0x40` - Spirit - post-damage

`FUN_801D5854(target, 6)`. For a gauge extension (class `5`) it grows the bar at `ctx[+0x1080]+0xE` one frame step toward `ctx[+0x6DC] - 6` and, on the same passes, steps the AP plate `_DAT_801F6968+0x10` toward `ctx[+0x6DE]` (`0x801E415C..0x801E4204`). The countdown is tested before it steps: a `ctx[+0x6D8]` at or above `0` loses a frame step and the pass ends (`0x801E4210` into `0x801E53E8`), so the band leaves on the pass after it goes negative. Then a target in a table seat (`+0x1DD < 7`) that is alive, on a non-idle clip and lit (`+0x04 != 0`) holds the band; otherwise it sets `actor[+0x1DE] = 0`, frames a party caster at `0x800` and leaves (`0x801E4268..0x801E4294`).
The head's framing call runs on that last pass too, so the camera turns from the patient to the caster only on the Done band's pass ([the band's exit](../battle-stage-camera/camera-action-shots.md#the-done-band-0x500x52)). Port: `spirit::spirit_post_damage`.

The depth store sits behind that call as well (`jal 0x801d5854` at `0x801E414C`, `sh v0,0x6d0(v1)` at `0x801E4294`), so the exit pass frames at the depth it found and the Done band's call is the first to read `0x800`. It shows when the band's depth is not already the near one: a Point Card thrown at a monster holds TR z `3686` through both `0x50` rows of its film and opens the glide to `3276` on the first `0x51` row, beside the yaw's. Port: `battle_cam_inputs::framing_depth` over `BattleState::sm_ran_frame_height`; with the store read on the exit pass the glide ran a pass ahead and the film's Done band read `exact` `.52` on a body beside the camera (`item_point_card` `.968`, `.994` with it).

**Next:** `0x50`.

## State `0x46` - Spirit - entry

Writes the camera depth `ctx[+0x6D0] = 0x800` first (`0x801E52AC`, the Spirit close-up), then `FUN_801D5854(actor, 6)`. Sets `actor[+0x1DC] = 2` (overrides flags). Stages anim `actor[+0x1DA] = actor[+0x1E7]` - the spirit clip `0x10` the Spirit commit wrote (`0x801D16A8`). Stages the bar target `ctx[+0x6DC] = min(((actor[+0x156] * 7) / 5) + 8, 0x120)` and the gauge target `ctx[+0x6DE] = min(actor[+0x170] + 0x20, 100)` (`+0x28` / `+0x23` per ability bits `0x200` / `0x100`), and arms the hold `ctx[+0x6D8] = 0x20` (`0x801E53A0`).

**Next:** `0x47`.

## State `0x47` - Spirit - sustain

`FUN_801D5854(actor, 6)`. When `actor[+0x1D9] != 0`, clears `actor[+0x1DA]`. While `ctx[+0x6D8] > 0` it steps the hold and returns (`blez` at `0x801E53E0` - level-triggered, not an edge). Then ramps the gauge element (`*0x801F6968` `+0x10`) toward `ctx[+0x6DE]` and, when `actor[+0x1F9] == 0`, the bar at `ctx[+0x1074]+0xE` toward `ctx[+0x6DC] - 6`, returning while the bar moves.

**Next:** `0x48` once `actor[+0x1DC] == 0`, re-arming `ctx[+0x6D8] = 0x300` (`0x801E54E0`).

## State `0x48` - Spirit - flush

Finishes the gauge ramp, then updates the hold `ctx[+0x6D8]` with a compare the other way round from a drain (`0x801E572C..0x801E5760`): `slt v0,a0,v1` tests the hold below `8 * step`, and `beq v0,zero,0x801E5760` sends a hold at or above it to `sh zero,0x2(s7)`. Only a positive hold under `8 * step` is stepped down, past zero. The `0x300` that `0x47` arms is therefore spent on the first pass, and the flush lasts only as long as the clip and the gauge keep it. Leaves when `actor[+0x1DA] == actor[+0x1D9] == 0`, the hold is zero and the gauge element sits on its target.

**Next:** `0x50`.

## State `0x50` - Done - cleanup phase

Calls `FUN_801E6968` (the Lost Grail **Final Heal** auto-revive; engine `World::apply_final_heal_revives`), counts living party + monster actors (`+0x14C != 0 && (+0x16E & 4) == 0`); if any survivors → `FUN_801DABA4` (recompute battle ordering). Resets `actor[+0x224] = 8` (or `0x20` for spirits/`+0x1DE == 4`). Adjusts `actor[+0x170]` (HP-bar target) by ability-flag bits `0x100`/`0x200`. Clamps `actor[+0x170]` at 100. OR's `actor[+0x1DC] |= 4`. Per category: `+0x1DE == 5` (run) → orbit yaw `2 * step` turn, no pose; `+0x1DE == 3` (attack) or party with dead s8 → pose 8; otherwise pose 6. Sets `ctx[+0x6D8] = 0x3C` (or `0x96` when the level-up banner byte `ctx[+0x26]` is set). If `ctx[7] == 0x50`, advances to `0x51`.

**Next:** `0x51`.

## State `0x51` - Done - fade-down

Ramps `_DAT_8007B910` back up to `_DAT_8008457C` (the configured [audio level](../battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck)). Per-category pose updates. Calls `FUN_801E7250` ([the HP-bar settle gate](../battle-action-exit-gates.md#what-fun_801e7250-measures)); decrements `ctx[+0x6D8]`. When < 0 and `ctx[+0x276] == 0`: `ctx[+0x269] == 0` → `0x5A`, else `0x52`. The turn pick raises `ctx[+0x276]` (`0x50`'s re-pick `FUN_801DABA4`), the applier's reads keep it up about `64` vsyncs, and the [countdown floor](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length) holds `0xC` meanwhile: `76` vsyncs of `0x51` at frame step `2`, every turn.

Under `timer < 0xC`, calls `FUN_801D99BC` and sends out on closing glides ([mode `1`](../battle-hud/action-phase.md#action-phase-records)): `FUN_801D8DE8(ctx[+0x18], 1)` (the readout bar `7` or the panels `6`), `+0x4E/+0x4F` if that was 6, `ctx[+0x26]` (the level-up banner), `+0xF/+0x52` (the Spirit pair, under `ctx[+0x19]`), `+0x44` (the actor plaque); then **raises** `+0x59` (the capture banner) and unloads `+0x51` / `+0x50`, plus the multi-cast `(id, id-4)` loop off `_DAT_801F6974` - see [the sweep section](../battle-action-exit-gates.md#the-sweep-the-teardown-falls-into-0x801e62180x801e6368).

**Next:** `0x52` or `0x5A`.

## State `0x52` - Done - Seru-absorb banner hold

Entered from `0x51` only when the killing blow absorbed a Seru (`ctx[+0x269]` non-zero), with the countdown re-seeded to `0xB4`; it holds the "acquired the power of" banner (`0x59`) the `0x51` sweep raised. `FUN_801D5854(actor, 8)` (action-end pose). Decrements `ctx[+0x6D8]`. If timer > 0x13 and a button was newly pressed (`_DAT_8007B874`, the pad's newly-pressed edge - not a screen-shake word; `0x801E63A8`), clamps timer at 0x13: a press shortens the wait. When < 0: clears `ctx[+0x269]`, advances to `0x5A`. When < 0x14 and **`ctx[+0x17]`** (the `0x51` block's own latch, not an actor byte) is non-zero: `FUN_801D99BC`, unload `0x59`, clear the latch - the close of the banner the `0x51` sweep raised. Port `done::done_seru_absorb`.

**Next:** `0x5A`.

## State `0x5A` - End-of-action gate

Arms the finished actor's framing first (`0x801E6428..0x801E6470`): [case 8 for an Attack, nothing for a Run, case 6 otherwise](../battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen). It stands through the next actor's setup.

Iterates the first seven actor-table slots clearing per-actor anim flag bits (`+0x8 &= 0x7CFFFFFF`, `+0x21F = 0`). On a slot that is alive (`+0x14C != 0`) or a party seat (`s < ctx[+0x00]`) it also clears `+0x36`, `+0x21C` and `+0x225` (`0x801E64E4..0x801E64FC`), so a dead monster keeps its defeat fade while a living actor's render flag and capture byte reset at every action's end.

Counts living actors per side ([plus a special-battle rule](../battle-formulas.md#the-flow-readers)): if all party or all monsters dead, sets `DAT_8007BD71 = 0xFE` (battle-end signal) + `_DAT_8007BD2C = 5` (party wipe) or `0` (monster wipe), AND's `DAT_8007BD60 &= 0x7F`. Otherwise, picks the next active actor: bumps the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) `ctx[+0x1A]++`; if it is `< (party_count + monster_count - ctx[+0x25])`, advances to `0x0A` (next action); else → `0xFF` (round boundary - see below).

**Next:** `0x0A` (next actor) / `0xFF` (round ends).

## State `0x64` - Run - flee anim begin

Calls `FUN_801E791C` ([the escape roll](../battle-action-helpers.md#the-escape-roll-fun_801e791c) - decides the flee, writes `_DAT_8007726C`). Sets `ctx[+0x6D8] = 0x3C`. Raises `FUN_801D8DE8(0x43, 0)`, the outcome line, and names it as the action's element (`ctx[+0x18] = 0x43` at `0x801E57F4`) so the Done band's teardown glides it out after a failed run.

**One Run is one roll for the party.** The arm walks the party seats (`i < ctx[+0]`, `0x801E5810..0x801E58A4`) and takes every other member still owed a turn out of the round: not the acting seat (`ctx[+0x13]`), initiative key live (`+0x16C != 0`), alive (`+0x14C != 0`) and not the AI companion (`DAT_8007BD10[i] != 4`). Each one steps the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) and has its key zeroed, so a failed run spends the party's round and the monsters still act.

If party-side ran (`_DAT_8007726C != ctx + 0x189`, the run roll succeeded): screen-shake, and **floors every party actor's live HP at 1** (`+0x14C == 0` → `1`, loop bound = party count) - the mechanism behind "escape restores a Stoned member". Else screen-shake only. Ported: `run::run_begin` (the line, the party walk, the floor) + `StatusEffectTracker::cure_stone_on_escape`; the line's text is `battle_party_panel::EscapeText`, raised by `World::message_banner_ui_element`.

**Next:** `0x65`.

## State `0x65` - Run - wait

Two camera arms on the outcome (`_DAT_8007726C == ctx + 0x189` = failed). **Failed:** the orbit yaw `_DAT_8007B792` turns `2 * step` a pass (an orbit, not a shake), and a new press or a button held the whole 32-vsync ring (`_DAT_8007B874 | _DAT_8007B938`, `0x801E5978..0x801E59A0`) zeroes `ctx[+0x6D8]`. **Escape:** the eye Z `0x800840C0` backs off `32 * step` a pass; no press test (port `run::run_wait`). Both decrement `ctx[+0x6D8]` by the step `DAT_1F800393`. When < 0: **failed run** → `0x50` (Done band - the action is consumed, the battle continues); **successful escape** → `0x66`.

**Next:** `0x50` (failed) or `0x66` (escaped).

The monsters are off the stage by then. The escape raises the survived bit `0x8007BD60 & 0x80` (`0x801E8004..0x801E802C`, PROT 0925's `0x801F78CC`), and from the next pass the anim tick of every seat past the party halts its own node (`+0x10 |= 8`, `FUN_80047430` `0x80047484..0x800474C0`). A fight whose first formation cell is Cort's `0xB5` keeps them. Port: `World::clear_fled_stage`.

## State `0x66` - Run - successful-escape teardown

Writes the fade template at `DAT_801C9070` - kind 2, time `0x40`, start `(0,0,0)` → end `(0xFF,0xFF,0xFF)` (a black→white ramp drawn with kind 2 = ABR `B - F`, i.e. a fade to **black**; ramped by the `FUN_80020B00` fade-state loader) - and spawns it via `func_0x80024E80(&DAT_801C9070, 0)`. Sets `DAT_8007BD71 = 0xFE` - the **battle-end signal**, the same byte the `0x5A` wipe gate sets - so the party leaves the battle (the failed-run path is `0x65 → 0x50`). Engine: `ActionState::RunEscape` → `BattleEndCause::Escaped`; the fade is the `engine_system::fade` kernel.

**Next:** `0x67` (terminal hold; no case body - falls through to default no-op).

## State `0x68` - Capture - start

Clears the style `ctx[+0xD]` (in the delay slot of the `rand()` call, `0x801E5AA4`), so the flight frames from the default side. RNG via `func_0x80056798`. Adjusts `ctx[+0x6DA] += 0x780 + (rand%2)*0x80`. `FUN_801D5854(actor, 6)`, `FUN_801E7824(actor)` (the captured-monster takedown), `FUN_801DABA4`. Sets `ctx[+0x6D8] = 0x1E`.

**Next:** `0x69`.

## State `0x69` - Capture - wait

`FUN_801D5854(actor, 6)`. Decrements `ctx[+0x6D8]`. When < 0: sets `ctx[+0x6D8] = 0x5A`, sets `actor[+0x225] = 2`, `+0x21C = 2`.

**Next:** `0x6A`.

## State `0x6A` - Capture - sustain

Decrements `ctx[+0x6D8]`; only a count that has gone negative meets the streaming clamp, which pins it back at `1` while `ctx[+0x276] != 0`, so the band never leaves while a stream is in flight, whatever the frame step. When < 0 with no stream: ctx[+0x6D8] = 0x3C, calls `FUN_801D99BC`, `FUN_801D8DE8(0x43, 1)` (run-UI close), `actor[+0x4] = 0`, `FUN_801D5854(0, 9)` (case 9, the group framing - a camera program that stores to no actor field, `0x801D6EF4..0x801D7134`). Screen rotates.

**Next:** `0x6B`.

## State `0x6B` - Capture - end

`FUN_801D5854(0, 9)`; screen rotates; decrements timer. When < 0 → `0x5A` (end-of-action).

**Next:** `0x5A`.

## State `0x6E` - Magic-capture branch

`FUN_801D5854(actor, 6)`; waits on `func_0x8003DE7C(1)` (CD ready). When ready: seeks the drive to the acting monster's voice file, `FUN_8003EAE4(0, clip)` (`CdlSetloc` + `CdlSeekL`, `0x801E4F40`) with `clip = 0x800787AF[DAT_8007BD09[seat]]` (`0x801E4F18..0x801E4F3C`), and latches `clip` in `_DAT_8007BDB0`.

**Next:** `0x6F`.

## State `0x6F` - Magic-capture - fade

If `ctx[+0x287] != 0`: duck the audio level `_DAT_8007B910 -= DAT_1F800393`, clamp to `(_DAT_8008457C * 0x4B) / 100`. Drains the framing depth `ctx[+0x6D0]` by `16 * step` a vsync with no floor (`0x801E4FFC..0x801E5014`, `lhu` / `subu` / `sh`), so a seek that outlasts the seed hands the cast module a depth below zero; the capture-camera differential runs every module on such a depth too. Waits on `func_0x8003F2B8(1)`, the seek `0x6E` issued: the port holds it for the drive law's seek from the module's head to that file ([audio](../audio/pcm-drive.md#the-capture-bands-seek)).

**Next:** `0x70`.

## State `0x70` - Magic-capture - phase 2

Same audio duck as `0x6F`, behind the same `ctx[+0x287]` gate. Pins `ctx[+0xD] = 1` in the call's delay slot. Runs `func_0x801F2160` (the [magic effect-class dispatcher](../battle-action-helpers.md#battle-helper-functions), keyed on the spell's effect-class byte) - for a capture-class action this is the drive loop of the paged **cast module**: the module tick re-enters every frame and the state advances only on a zero return, with no timer and no bail-out ([cast-module.md](../cast-module.md)). When done, calls `func_0x801F0348` (the [target-size camera framing](../battle-action-helpers.md#battle-helper-functions)).

Ported as `magic::magic_capture_phase2` over `BattleActionHost::capture_stager_tick`; the pin reaches the host first (`BattleActionHost::camera_variant_pinned`), since a walk-in module frames case 6 inside the same tick ([cast-module.md](../cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)).

**Next:** `0x71`.

## State `0x71` - Magic-capture - finalize

`FUN_801D5854(actor, 6)`, then a settle test keyed on the acting actor's target byte `+0x1DD` (`sp+0x20`, loaded at the SM's entry). The caster is not read on either arm, so the band does not wait out its own cast clip:

- **Target below `7`** (`sltiu v0,s0,0x7` at `0x801E50FC`): that seat alone. Clip `+0x1D9 == 0` has settled whatever the HP (`0x801E5124`); a live seat on any other clip holds (`0x801E5134`); a dead seat has settled on the down clip `8` (`0x801E513C`), and otherwise holds while its prim word `+0x04` is non-zero (`0x801E514C`) or it is a party seat (`0x801E5154`). A dead monster settles once its defeat fade has run out.
- **Any other code** (`0x801E516C..0x801E5200`, slot `7` included): the party seats `0 .. ctx[+0x00]`, a live one on clip `0`, a dead one on clip `8`. No monster seat is read.

Once settled: re-runs the target-size framing `FUN_801F0348` (`jal` at `0x801E520C`, as `0x70`'s exit did), stores `0x50`, clears `ctx[+0x243]` / `ctx[+0x278]`, writes the 4-byte fade sentinel (`84 10 42 08`) to `ctx[+0x890]`, and walks seats `0..7` clearing `+0x21C` on every live seat and every party seat (`0x801E5254..0x801E526C`) and setting `+0x8 = 0x81000000` where `+0x04` is zero. A dead monster keeps its defeat-fade `+0x21C`.

**Port.** `magic::magic_capture_finalize` over `capture_finalize_settled` and `BattleActionHost::capture_settle_view`. The engine holds a downed party seat on its defeat pose, not on entry `8`, so `World`'s view reads a dead party seat with no reaction left to play as clip `8`. Retail's wait has no bound; the port lets go after `CAPTURE_SETTLE_PASS_LIMIT` passes, as the cast band's settle waits do. The `+0x8 = 0x81000000` store is not ported: the engine's colour word rests at `0` where retail's rests at the neutral `0x20080200`, so it cannot carry the `+0x04 == 0` test, and an additive mode word on a resting seat would draw it full-bright.

**Next:** `0x50`.

## State `0xFD` - Idle hold

`FUN_801D5854(actor, 8)`. No state change.

**Next:** (stays).

## State `0xFF` - End of round

Sets `ctx[+0x6] = 0x14`, increments `ctx[+0x28A]` (round counter), calls `func_0x801F45A4` (the per-round status-`0x400` waker, see [battle-action-helpers.md](../battle-action-helpers.md#battle-helper-functions)).

**Next:** round boundary; the next round's actor selection follows.
