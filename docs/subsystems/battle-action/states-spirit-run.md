# Battle action states: spirit, done, run and capture

Part of [the battle action state machine](../battle-action.md): states `0x3C` to `0xFF` in detail. The states `0x3C..0x40` run item uses and the monsters' heal and buff spells. Other pages call them the Spirit / Item band, but a Spirit command does not enter them: it runs `0x46..0x48`. A **pass** is one call of the state machine.

<a id="state-0x3c---spirit--item---pre-arm"></a>

## State `0x3C` - Item - pre-arm

This state starts an item use or an applier-class spell. A party caster is framed at the near depth first (`ctx[+0x6D0] = 0x800`, `0x801E3B34..0x801E3B3C`), then posed with `FUN_801D5854(actor, 6)`. The state sets `actor[+0x1DA] = actor[+0x1E7]` (queued anim), the ring commit's [clip](../battle-action-helpers.md#the-commit-clip-actor0x1e7) (`9` for Item), and `ctx[+0x243] = 1` (the "action in progress" marker). It also seeds the `(class, tier)` pair `actor[+0x1E8]` / `+0x1E9`, described under [the class-tier seed](../battle-action-exit-gates.md#the-class-tier-seed-at-state-0x3c).

- **Item.** It writes the HUD label via `_DAT_80077332..+0x35C`. `actor[+0x1DF] == 0xFE` (the Point Card) uses the label `s_Points_returned_801CED34`.
- **Other actions.** It computes the MP cost and subtracts it from `actor[+0x150]` with a bare `subu`. The ability-bit half and quarter are read off a party member's record only, so a monster caster pays the record price. For `party_id < 3` it also calls `FUN_801D8DE8(7, 0)` (UI element).

Both cases end with `FUN_801D8DE8(0x4C, 0)` (HUD label).

**Next:** `0x3D`.

<a id="state-0x3d---spirit---wait"></a>

## State `0x3D` - Item - wait

This state waits for the queued clip to start and then raises the cast sound. It calls `FUN_801D5854(actor, 6)` and holds while `actor[+0x1DA] != actor[+0x1D9]`. `0x3C` staged that byte with neither `+0x1DC` commit bit, so the clip commits only at the idle's natural end. For example, an Orb's Heal waits `51` vsyncs here on the last `384` cursor units of its idle (port `World::spirit_stage_waits_for_cycle`).

When the two match, it clears `actor[+0x1DA]` and calls `func_0x801F3990`, the [cast audio-cue dispatcher](../battle-action-helpers.md#battle-helper-functions). No other state calls that dispatcher, and an ordinary item use reaches it; see [its caller](../battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state).

**Next:** `0x3E`.

<a id="state-0x3e---spirit---fire"></a>

## State `0x3E` - Item - fire

This state waits for the caster's clip to end, then shows the target panels and sets the delay before the effect lands. It calls `FUN_801D5854(actor, 6)` and holds while `actor[+0x1D9] != 0`. It then calls `func_0x800319A8(0x21)` and `FUN_801D8DE8(0x4C, 1)`. A party member's spell (`+0x1DE == 2`) also sends its name plate out, `FUN_801D8DE8(0x34, 1)` (`0x801E3E78`). Every path sets the post-cast timer `ctx[+0x6D8] = 0x20`.

**Item class 5** (gauge extension, `0x801E3E90..0x801E4018`) extends the target's gauge; it does no damage (`spirit::gauge_extend_fire`). This arm:

- raises HUD elements `0x0F` / `0x52`;
- draws one `rand()` (`0x801E3F2C`) for the camera variant `(rand % 2) * 2`;
- sizes the AP bar (record `0x0F`'s width `0x80076D7E`) off the target: its AGL `+0x154` less six, or `base * 7 / 5 + 8` with no ceiling when its `+0x1F9` byte is up or its spent turn (`+0x16C == 0`) was a Spirit action;
- stages the extended gauge `min(0x120, target base * 7 / 5 + 8)` into `ctx[+0x6DC]`, and the actor's spirit `+8` (`+10` with ability bit `0x200`) capped at 100 into `ctx[+0x6DE]`.

**Other classes** raise UI elements 6/0x4E/0x4F (monster effect) or 7 (party effect) again per slot. A queue head of `0xFE` (the Point Card, in any category) sizes the frame again (`FUN_801F0348`), brings it in to three quarters (`0x801E40A4..0x801E40B8`) and commits class `0x0E`.

**Next:** `0x3F`.

<a id="state-0x3f---spirit---wait--fire-damage"></a>

## State `0x3F` - Item - apply the effect

This state counts down and then applies the effect. It calls `FUN_801D5854(target, 6)` on the stacked `+0x1DD` (`lw a0,0x20(sp)` at `0x801E40D8`), so the camera turns from the caster to the target here. It uses the same arm as `0x40`.

When `ctx[+0x6D8]` runs out it calls `func_0x800402F4(actor[+0x1E8], actor[+0x1E9], target, party_id-1)`, the [applicator](../battle-formulas.md#applicator---fun_800402f4). This is the moment a committed item takes effect (port `World::fold_battle_item_action`). It then sets the cooldown `ctx[+0x6D8] = 0x80`.

The call does not test the actor's side. A monster's heal or buff (a spell record class under `0x14`) runs this band too, and the applier with the record's pair is its whole outcome. An Orb's Heal is `FUN_800402F4(0, 0, ..)`, `+200` with no popup, after its flight has already struck the same ally in `0x3E` ([the hit arm](../battle-action-helpers.md#fun_801e09f8---cast-effect-census--projectile-flight--impact)).

**Next:** `0x40`.

<a id="state-0x40---spirit---post-damage"></a>

## State `0x40` - Item - post-apply

This state holds on the target while the effect plays, with `FUN_801D5854(target, 6)` each pass.

For a gauge extension (class `5`) it grows the bar at `ctx[+0x1080]+0xE` one frame step toward `ctx[+0x6DC] - 6` and, on the same passes, steps the AP plate `_DAT_801F6968+0x10` toward `ctx[+0x6DE]` (`0x801E415C..0x801E4204`).

The countdown is tested before it steps. A `ctx[+0x6D8]` at or above `0` loses a frame step and the pass ends (`0x801E4210` into `0x801E53E8`), so the band leaves on the pass after it goes negative. A target in a table seat (`+0x1DD < 7`) that is alive, on a non-idle clip and lit (`+0x04 != 0`) still holds the band. Otherwise the state sets `actor[+0x1DE] = 0`, frames a party caster at `0x800` and leaves (`0x801E4268..0x801E4294`).

The framing call at the head runs on that last pass too, so the camera turns from the target to the caster only on the Done band's pass ([the band's exit](../battle-stage-camera/camera-action-shots.md#the-done-band-0x500x52)). The depth store comes after that call as well (`jal 0x801d5854` at `0x801E414C`, `sh v0,0x6d0(v1)` at `0x801E4294`). The exit pass therefore frames at the depth it found, and the Done band's call is the first to read `0x800`.

The late depth is visible when the band's depth is not already the near one. A Point Card thrown at a monster holds TR z `3686` through both `0x50` rows of its film and opens the glide to `3276` on the first `0x51` row, beside the yaw's. With the store read on the exit pass, the glide ran a pass ahead and the film's Done band read `exact` `.52` on a body beside the camera (`item_point_card` `.968`, `.994` with the correct order).

Port: `spirit::spirit_post_damage`, and `battle_cam_inputs::framing_depth` over `BattleState::sm_ran_frame_height`.

**Next:** `0x50`.

## State `0x46` - Spirit - entry

This state starts a Spirit turn. It writes the camera depth `ctx[+0x6D0] = 0x800` first (`0x801E52AC`, the Spirit close-up), then calls `FUN_801D5854(actor, 6)`. It then:

- sets `actor[+0x1DC] = 2`, which overrides the flags;
- stages anim `actor[+0x1DA] = actor[+0x1E7]`, the spirit clip `0x10` the Spirit commit wrote (`0x801D16A8`);
- stages the bar target `ctx[+0x6DC] = min(((actor[+0x156] * 7) / 5) + 8, 0x120)`;
- stages the gauge target `ctx[+0x6DE] = min(actor[+0x170] + 0x20, 100)` (`+0x28` / `+0x23` per ability bits `0x200` / `0x100`);
- starts the hold `ctx[+0x6D8] = 0x20` (`0x801E53A0`).

**Next:** `0x47`.

## State `0x47` - Spirit - sustain

This state waits out the hold and then raises the two gauges. It calls `FUN_801D5854(actor, 6)`, and clears `actor[+0x1DA]` when `actor[+0x1D9] != 0`. While `ctx[+0x6D8] > 0` it steps the hold and returns (`blez` at `0x801E53E0`, tested on every pass).

After the hold it ramps the gauge element (`*0x801F6968` `+0x10`) toward `ctx[+0x6DE]`. When `actor[+0x1F9] == 0` it also ramps the bar at `ctx[+0x1074]+0xE` toward `ctx[+0x6DC] - 6`, and returns while the bar moves.

**Next:** `0x48` once `actor[+0x1DC] == 0`, setting `ctx[+0x6D8] = 0x300` (`0x801E54E0`).

## State `0x48` - Spirit - flush

This state finishes the gauge ramp and waits for the clip. It leaves when `actor[+0x1DA] == actor[+0x1D9] == 0`, the hold is zero and the gauge element has reached its target.

The hold does not count down. The compare is the reverse of a normal drain (`0x801E572C..0x801E5760`): `slt v0,a0,v1` tests the hold below `8 * step`, and `beq v0,zero,0x801E5760` sends a hold at or above it to `sh zero,0x2(s7)`. Only a positive hold under `8 * step` is stepped down, past zero. The `0x300` that `0x47` sets is therefore cleared on the first pass, and the flush lasts only as long as the clip and the gauge need.

**Next:** `0x50`.

## State `0x50` - Done - cleanup phase

This state closes the action: it applies revives, recomputes the turn order if anyone is left, and credits the actor's AP gauge `actor[+0x170]` (the Spirit gauge). In order:

1. It calls `FUN_801E6968`, the Lost Grail **Final Heal** auto-revive (engine `World::apply_final_heal_revives`).
2. It counts living party and monster actors (`+0x14C != 0 && (+0x16E & 4) == 0`). With any survivors it calls `FUN_801DABA4`, which recomputes the battle ordering.
3. It settles the AP gauge `actor[+0x170]`. The action's accrued art cost `actor[+0x224]` is subtracted, and that byte is reloaded with the gain: `8`, or `0x20` for a Spirit action (`+0x1DE == 4`). A party member's ability bits `0x200` and `0x100` add a quarter and a tenth of the gain. The gain is then added and the gauge clamped at 100 (`0x801E5D60..0x801E5E8C`, [every writer](../battle-formulas.md#battle-ap-gauge)).
4. It sets `actor[+0x1DC] |= 4`.
5. It frames by category. A run (`+0x1DE == 5`) turns the orbit yaw by `2 * step` with no pose. An attack (`+0x1DE == 3`), or a party actor with a dead `s8`, takes pose 8. Anything else takes pose 6.
6. It sets `ctx[+0x6D8] = 0x3C` (or `0x96` when the level-up banner byte `ctx[+0x26]` is set). If `ctx[7] == 0x50`, it advances to `0x51`.

**Next:** `0x51`.

## State `0x51` - Done - fade-down

This state waits for the HP bars to settle and closes the action's HUD. It ramps `_DAT_8007B910` back up to `_DAT_8008457C` (the configured [audio level](../battle-action-helpers.md#the-_dat_8007b910-ramps-are-an-audio-duck)), updates the pose by category, calls `FUN_801E7250` ([the HP-bar settle gate](../battle-action-exit-gates.md#what-fun_801e7250-measures)) and decrements `ctx[+0x6D8]`. It leaves when the count is below 0 and `ctx[+0x276] == 0`: to `0x5A` if `ctx[+0x269] == 0`, else to `0x52`.

The state lasts `76` vsyncs at frame step `2` on every turn. The turn pick (`0x50`'s `FUN_801DABA4`) raises `ctx[+0x276]`, the applier's reads keep it up for about `64` vsyncs, and the [countdown floor](../battle-action-exit-gates.md#the-side-band-stage-sets-the-bands-length) holds `0xC` meanwhile.

Once the timer is below `0xC`, it calls `FUN_801D99BC` and sends these elements out on closing glides ([mode `1`](../battle-hud/action-phase.md#action-phase-records)):

- `FUN_801D8DE8(ctx[+0x18], 1)`, the readout bar `7` or the panels `6`, with `+0x4E/+0x4F` if that was 6;
- `ctx[+0x26]`, the level-up banner;
- `+0xF/+0x52`, the Spirit pair, under `ctx[+0x19]`;
- `+0x44`, the actor plaque.

It then raises `+0x59` (the capture banner), unloads `+0x51` / `+0x50`, and runs the multi-cast `(id, id-4)` loop off `_DAT_801F6974`; see [the sweep section](../battle-action-exit-gates.md#the-sweep-the-teardown-falls-into-0x801e62180x801e6368).

**Next:** `0x52` or `0x5A`.

## State `0x52` - Done - Seru-absorb banner hold

This state holds the "acquired the power of" banner (`0x59`) that the `0x51` sweep raised. `0x51` enters it only when the killing blow absorbed a Seru (`ctx[+0x269]` non-zero), with the countdown set to `0xB4`.

It calls `FUN_801D5854(actor, 8)` (action-end pose) and decrements `ctx[+0x6D8]`. A press shortens the wait: if the timer is above 0x13 and a button was newly pressed (`_DAT_8007B874`, the pad's newly-pressed edge, not a screen-shake word; `0x801E63A8`), the timer is clamped at 0x13. Below 0x14, with `ctx[+0x17]` non-zero (the `0x51` block's own latch, not an actor byte), it closes the banner: `FUN_801D99BC`, unload `0x59`, clear the latch. Below 0 it clears `ctx[+0x269]` and advances to `0x5A`. Port `done::done_seru_absorb`.

The pad builder latches the edge word once a battle frame, so a pass reads a press made on any vsync of the frame before it. In a step recording of `rim_elm_gimard_seru_capture_before` with Cross tapped every `40` vsyncs, the state opens on vsync `114`, the tap falls on `140` and the state ends on `164` (grade: capture). The port ticks once a vsync, so `World::live_battle_tick` gathers the presses since the state machine's last pass (`BattleState::sm_pressed`) for the pass to read. The level-up banner in `0x51` and the message of a failed run read the same word.

**Next:** `0x5A`.

## State `0x5A` - End-of-action gate

This state decides whether the battle is over and, if not, who acts next. It sets the finished actor's framing first (`0x801E6428..0x801E6470`): [case 8 for an Attack, nothing for a Run, case 6 otherwise](../battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen). That framing stays through the next actor's setup.

It then walks the first seven actor-table slots clearing per-actor anim flag bits (`+0x8 &= 0x7CFFFFFF`, `+0x21F = 0`). On a slot that is alive (`+0x14C != 0`) or a party seat (`s < ctx[+0x00]`) it also clears `+0x36`, `+0x21C` and `+0x225` (`0x801E64E4..0x801E64FC`). A dead monster therefore keeps its defeat fade, while a living actor's render flag and capture byte reset at the end of every action.

Finally it counts living actors per side ([plus a special-battle rule](../battle-formulas.md#the-flow-readers)):

- **One side is down.** It sets the battle-end signal `DAT_8007BD71 = 0xFE` and `_DAT_8007BD2C = 5` (party wipe) or `0` (monster wipe), and clears a bit with `DAT_8007BD60 &= 0x7F`.
- **Both sides stand.** It increments the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) `ctx[+0x1A]++`. Below `(party_count + monster_count - ctx[+0x25])` it advances to `0x0A` (next action), otherwise to `0xFF` (the round boundary, below).

**Next:** `0x0A` (next actor) / `0xFF` (round ends).

## State `0x64` - Run - flee anim begin

This state rolls the escape for the whole party. It calls `FUN_801E791C` ([the escape roll](../battle-action-helpers.md#the-escape-roll-fun_801e791c)), which decides the flee and writes `_DAT_8007726C`, and sets `ctx[+0x6D8] = 0x3C`. It raises the outcome line with `FUN_801D8DE8(0x43, 0)` and names it as the action's element (`ctx[+0x18] = 0x43` at `0x801E57F4`), so the Done band's teardown glides it out after a failed run.

One Run command is one roll for the party. The arm walks the party seats (`i < ctx[+0]`, `0x801E5810..0x801E58A4`) and takes every other member still owed a turn out of the round: not the acting seat (`ctx[+0x13]`), initiative key live (`+0x16C != 0`), alive (`+0x14C != 0`) and not the AI companion (`DAT_8007BD10[i] != 4`). Each one steps the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) and has its key zeroed, so a failed run uses up the party's round and the monsters still act.

If the roll succeeded (`_DAT_8007726C != ctx + 0x189`), the state shakes the screen and raises every party actor's live HP to at least 1 (`+0x14C == 0` → `1`, loop bound = party count). This is why an escape restores a Stoned member. On a failed roll it only shakes the screen.

Port: `run::run_begin` (the line, the party walk, the floor) + `StatusEffectTracker::cure_stone_on_escape`. The line's text is `battle_party_panel::EscapeText`, raised by `World::message_banner_ui_element`.

**Next:** `0x65`.

## State `0x65` - Run - wait

This state holds the outcome line on screen while the camera moves. `_DAT_8007726C == ctx + 0x189` means the run failed.

- **Failed.** The orbit yaw `_DAT_8007B792` turns `2 * step` a pass (an orbit, not a shake). A new press, or a button held for the whole 32-vsync ring (`_DAT_8007B874 | _DAT_8007B938`, `0x801E5978..0x801E59A0`), zeroes `ctx[+0x6D8]`.
- **Escape.** The eye Z `0x800840C0` moves back `32 * step` a pass, with no press test (port `run::run_wait`).

Both decrement `ctx[+0x6D8]` by the step `DAT_1F800393`. Below 0, a failed run goes to `0x50`, where the action is used up and the battle continues, and an escape goes to `0x66`.

**Next:** `0x50` (failed) or `0x66` (escaped).

The monsters are already gone from the stage during an escape. It raises the survived bit `0x8007BD60 & 0x80` (`0x801E8004..0x801E802C`, PROT 0925's `0x801F78CC`), and from the next pass the anim tick of every seat past the party halts its own node (`+0x10 |= 8`, `FUN_80047430` `0x80047484..0x800474C0`). A fight whose first formation cell is Cort's `0xB5` keeps them. Port: `World::clear_fled_stage`.

## State `0x66` - Run - successful-escape teardown

This state fades to black and ends the battle. It writes the fade template at `DAT_801C9070` (kind 2, time `0x40`, start `(0,0,0)`, end `(0xFF,0xFF,0xFF)`) and spawns it via `func_0x80024E80(&DAT_801C9070, 0)`. Kind 2 draws with ABR `B - F`, so the black→white ramp is a fade to black; `FUN_80020B00` loads and ramps it.

It also sets `DAT_8007BD71 = 0xFE`, the battle-end signal that the `0x5A` wipe gate uses, so the party leaves the battle. The failed-run path is `0x65 → 0x50`. Engine: `ActionState::RunEscape` → `BattleEndCause::Escaped`; the fade is the `engine_system::fade` kernel.

**Next:** `0x67`, a terminal hold with no case body (it falls through to the default no-op).

## State `0x68` - Monster flight - start

A monster whose category is Run enters here from the seed. The state clears the style `ctx[+0xD]` in the delay slot of the `rand()` call (`0x801E5AA4`), so the flight frames from the default side. It adds `0x780 + (rand%2)*0x80` to `ctx[+0x6DA]` (RNG via `func_0x80056798`). It then calls `FUN_801D5854(actor, 6)`, `FUN_801E7824(actor)` (the takedown, which also composes the line `<name> ran away.` and raises it on record `0x43`) and `FUN_801DABA4`, and sets `ctx[+0x6D8] = 0x1E`.

**Next:** `0x69`.

## State `0x69` - Monster flight - wait

This state waits out the `0x1E` count with `FUN_801D5854(actor, 6)` each pass. Below 0 it sets `ctx[+0x6D8] = 0x5A`, `actor[+0x225] = 2` and `+0x21C = 2`.

**Next:** `0x6A`.

## State `0x6A` - Monster flight - hold

This state holds while the monster runs and fades. It frames nothing. It decrements `ctx[+0x6D8]`. Only a count that has gone negative is tested against the stream: it is set back to `1` while `ctx[+0x276] != 0`, so for any frame step the band does not end while a stream is in flight.

Below 0 with no stream, it sets `ctx[+0x6D8] = 0x3C`, calls `FUN_801D99BC` and `FUN_801D8DE8(0x43, 1)` (run-UI close), sets `actor[+0x4] = 0` and calls `FUN_801D5854(0, 9)`. Case 9 is the group framing, a camera program that stores to no actor field (`0x801D6EF4..0x801D7134`).

**Next:** `0x6B`.

## State `0x6B` - Monster flight - end

This state waits out the second count on the group framing (`FUN_801D5854(0, 9)`), with the screen still rotating. Below 0 it goes to `0x5A` (end of action).

**Next:** `0x5A`.

## State `0x6E` - Magic-capture branch

This state starts a capture-class cast, which runs in its own code module. It calls `FUN_801D5854(actor, 6)` and waits on `func_0x8003DE7C(1)` (CD ready). When ready, it seeks the drive to the acting monster's voice file, `FUN_8003EAE4(0, clip)` (`CdlSetloc` + `CdlSeekL`, `0x801E4F40`) with `clip = 0x800787AF[DAT_8007BD09[seat]]` (`0x801E4F18..0x801E4F3C`), and stores `clip` in `_DAT_8007BDB0`.

The drive is not ready until the cast module's read has landed, and that read starts with a seek away from the voice file where the pre-action wait left the head. Three specials recorded on Mednafen spend `28` vsyncs here and `24` in `0x6F` (grade: capture, [audio](../audio/pcm-drive.md#the-capture-bands-seek)).

**Next:** `0x6F`.

## State `0x6F` - Magic-capture - fade

This state waits for the seek that `0x6E` issued (`func_0x8003F2B8(1)`). The port holds it for the drive law's seek from the module's head to that file ([audio](../audio/pcm-drive.md#the-capture-bands-seek)).

While it waits, it lowers the audio level if `ctx[+0x287] != 0`: `_DAT_8007B910 -= DAT_1F800393`, down to `(_DAT_8008457C * 0x4B) / 100`. It also drains the framing depth `ctx[+0x6D0]` by `16 * step` a vsync with no floor (`0x801E4FFC..0x801E5014`, `lhu` / `subu` / `sh`). A seek that outlasts the seed therefore passes the cast module a depth below zero, and the capture-camera differential runs every module on such a depth too.

**Next:** `0x70`.

## State `0x70` - Magic-capture - phase 2

This state runs the cast module until it finishes. It calls `func_0x801F2160` (the [magic effect-class dispatcher](../battle-action-helpers.md#battle-helper-functions), keyed on the spell's effect-class byte). For a capture-class action that is the paged **cast module**: the module's tick runs every frame and the state advances only when it returns zero, with no timer and no other exit ([cast-module.md](../cast-module.md)).

The state lowers the audio as `0x6F` does, behind the same `ctx[+0x287]` gate, and sets `ctx[+0xD] = 1` in the call's delay slot. When the module is done it calls `func_0x801F0348` (the [target-size camera framing](../battle-action-helpers.md#battle-helper-functions)).

Port: `magic::magic_capture_phase2` over `BattleActionHost::capture_stager_tick`. The `ctx[+0xD]` store reaches the host first (`BattleActionHost::camera_variant_pinned`), since a walk-in module frames case 6 inside the same tick ([cast-module.md](../cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)).

**Next:** `0x71`.

## State `0x71` - Magic-capture - finalize

This state waits for the struck targets to settle, then restores the scene. It calls `FUN_801D5854(actor, 6)` and tests the acting actor's target byte `+0x1DD` (`sp+0x20`, loaded at the SM's entry). Neither arm reads the caster, so the band does not wait out its own cast clip:

- **Target below `7`** (`sltiu v0,s0,0x7` at `0x801E50FC`): that seat alone is tested.
  - Clip `+0x1D9 == 0` has settled whatever the HP (`0x801E5124`).
  - A live seat on any other clip holds (`0x801E5134`).
  - A dead seat has settled on the down clip `8` (`0x801E513C`). Otherwise it holds while its prim word `+0x04` is non-zero (`0x801E514C`) or it is a party seat (`0x801E5154`). A dead monster settles once its defeat fade has run out.
- **Any other code** (`0x801E516C..0x801E5200`, slot `7` included): the party seats `0 .. ctx[+0x00]` are tested. A live one has settled on clip `0` and a dead one on clip `8`. No monster seat is read.

Once settled, it runs the target-size framing `FUN_801F0348` again (`jal` at `0x801E520C`, as `0x70`'s exit did), stores `0x50`, clears `ctx[+0x243]` / `ctx[+0x278]` and writes the 4-byte fade sentinel (`84 10 42 08`) to `ctx[+0x890]`. It walks seats `0..7` clearing `+0x21C` on every live seat and every party seat (`0x801E5254..0x801E526C`) and setting `+0x8 = 0x81000000` where `+0x04` is zero. A dead monster keeps its defeat-fade `+0x21C`.

**Port.** `magic::magic_capture_finalize` over `capture_finalize_settled` and `BattleActionHost::capture_settle_view`. Three points differ from retail:

- The engine holds a downed party seat on its defeat pose, not on entry `8`, so `World`'s view reads a dead party seat with no reaction left to play as clip `8`.
- Retail's wait has no bound. The port leaves after `CAPTURE_SETTLE_PASS_LIMIT` passes, as the cast band's settle waits do.
- The `+0x8 = 0x81000000` store is not ported. The engine's colour word rests at `0` where retail's rests at the neutral `0x20080200`, so it cannot carry the `+0x04 == 0` test, and an additive mode word on a resting seat would draw it full-bright.

**Next:** `0x50`.

## State `0xFD` - Idle hold

This state holds the action-end pose (`FUN_801D5854(actor, 8)`) and does not change state.

**Next:** (stays).

## State `0xFF` - End of round

This state ends the round. It sets `ctx[+0x6] = 0x14`, increments the round counter `ctx[+0x28A]` and calls `func_0x801F45A4` (the per-round status-`0x400` waker, see [battle-action-helpers.md](../battle-action-helpers.md#battle-helper-functions)).

**Next:** round boundary; the next round's actor selection follows.
