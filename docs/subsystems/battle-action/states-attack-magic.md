# Battle action states: attack, magic and summon

Part of [the battle action state machine](../battle-action.md): states `0x00` to `0x38` in detail.

One subsection per handled state: what runs on a frame in that state, and where it goes. All citations are to `ghidra/scripts/funcs/overlay_battle_action_801e295c.txt`.

## State `0x00` - Action begin

Resets ctx counters at `+0x6DA..+0x6DB`; seeds the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) `ctx[+0x1A]` from the formation-advantage byte `ctx[+0x290]`; **latches** `ctx[+0x290]` → `ctx[+0x291]` and *then* clears `ctx[+0x290]` (`0x801E2B30`). The latch is what the escape roll reads all battle - see [the escape roll](../battle-action-helpers.md#the-escape-roll-fun_801e791c). It also faces the actor at its target, [the cast-begin facing store](turn-cursor.md#the-cast-begin-facing-store).

**Next:** `0x0A` (or `0x0B` if `ctx[+0x276] != 0` is set, the side-band applier still streaming).

## State `0x0A` - Pre-action wait

Calls `func_0x8003F2B8(1)`, the `CdSync(1)` poll of the drive's last command, and stays while it answers busy: the command in flight is the `CdlSeekL` the battle seek-ahead selector `FUN_8004DA00` issues for the acting seat's voice file ([audio](../audio/pcm-drive.md#the-pre-action-wait-polls-the-selectors-seek)). Arms no camera framing; while it waits the yaw turns, by the orbit's `-2 * step` on the round's first turn (`0x801E5BE4..0x801E5C04`) and by the yaw counter's `4 * step / 3` behind an earlier one, the fork on the turns-begun counter `0x801F69D0` at `0x801E2B9C` ([battle-stage-camera](../battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen)). Port: `World::tick_voice_seek_selector` runs the selector every battle frame and `World::voice_seek_busy` answers this poll.

**Next:** `0x0C` when ready, else stays.

## State `0x0B` - Action queued from menu

Holds while `ctx[+0x276] != 0` (the side-band applier stage, `FUN_801F12D0`, still streaming).

**Next:** `0x0A` once cleared.

## State `0x0C` - Action seed

Reads `actor[+0x1DE]` (action category) and dispatches into the appropriate band. Calls `FUN_801EED1C` (the arts queue-builder; slot < 3) or, for a monster slot with the `+0x16E & 0x380` bits, `FUN_801E7320` (random-retarget: the rolled action - including a Magic cast - is kept, only its target re-rolls to the opposite side; see the [`0x380` notes](../battle-action-helpers.md#ai-delegated-0x380-party-members---what-is-and-isnt-pinned)). Reads RNG via `func_0x80056798()`.

Calls `FUN_801EFE44` (the [formation recentre](../battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre), which puts an Attack's target on the stage origin) and `FUN_801D5854(actor_id, 6)` (idle pose) unless `+0x1DE == 5` (run). The inner switch on `actor[+0x1DE]` is the "action category" dispatch - see [Inner dispatch](inner-dispatch.md).

Ahead of the coin the seed spends the acting seat's initiative key (`sh zero,0x16c(s3)` at `0x801E2CDC`), zeroes the stream cursor `ctx[+0x15]` and seeds the `ctx[+0x6DA]` clock at `0x800` (`0x801E2CF0..0x801E2CF8`); the SM prologue steps that clock by `dt * 4 / 3` every pass. Every category leaves with the countdown `ctx[+0x6D8] = 6` (`0x801E2D5C`); the Attack arm re-seeds the clock at `0x200`, and the cleared action's arm (category `0`) frames at the near depth `ctx[+0x6D0] = 0x800` on its way to `0x50`. Category `6` and above has no arm and would leave the state byte alone, but no writer of `+0x1DE` stores one.

**Next:** `0x14`/`0x28`/`0x3C`/`0x46`/`0x50`/`0x64`/`0x68` per category.

## State `0x14` - Attack - face target

`FUN_801D5854(actor, 6)` (ready pose); computes target bearing via `func_0x80019B28(s8 X/Z, actor X/Z)` and writes facing into `actor[+0x46]`; iterates the pool writing each bystander's [make-way heading](../battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail) at `ctx[+0x6E6 + i*2]` and seeds the make-way countdown `ctx[+0x6D6]` with the melee monster's size class; calls `FUN_8004E2F0(actor, target)` for [range/LOS](../battle.md). If range = 0 → `0x1E` (skip approach). Party arm: stages approach anim `+0x1DA = 1` (the walk entry) → short-step. Monster arm: first-byte tag search over its action-record array (`FUN_80050E2C`, tag `0x20`, retry `1`) stages the returned entry index.

Both approach exits raise `actor[+0x1DC]` bit 0 with the staged clip (`ori v0,v0,0x1` in the delay slot of `j 0x801e35c4`, `0x801E32D8`); the in-range exit narrows `ctx[+0xD]` to its bit 0 instead. The facing it stores also seeds the melee's angle term `ctx[+0x6D2]` (the [angle and distance terms](../battle-formulas.md#angle-and-distance-terms)).

**Next:** `0x15` (monster, tag-0x20 found); `0x19` (party, **or** a monster whose action table has no tag-`0x20` walk - the fallback stages tag `1` and skips the walk chain entirely); `0x1E` (in range).

## State `0x15` - Attack - windup

Same idle pose + facing update; waits until the staged `actor[+0x1DA]` matches the committed `actor[+0x1D9]` (the pre-approach clip has started), then stages the monster's tag-`1` walk (`FUN_80050E2C` at `0x801E3340`).

**Next:** `0x16`.

## State `0x16` - Attack - advance

Pose + facing recompute; range recheck. Out of range → stalls (`0x801E35D0`) - **no attacker movement here**; the walk is the clip's root motion in the anim tick (`FUN_80047430` `0x80047D20..0x80047E18`, gated on the same range check). On range 0: stages the tag-`0x21` close-in, then the **arrival shove** (`0x801E33EC..0x801E3490`): steps the *target's* live `+0x34`/`+0x38` **and** body `+0x3C`/`+0x40` pairs along the attacker's facing by `sin/cos >> 9`, looping while still in range - pushing the target back out to the range boundary. (An earlier revision read this as the attacker's advance loop; all four stores go through `s8`, the target.)

**Next:** `0x17`.

## State `0x17` - Attack - close-range

Pose + facing recompute; holds until `actor[+0x1DA] == actor[+0x1D9]` (the close-in has committed), then stages idle behind it (`sb zero,0x1da(s3)` at `0x801E3508`).

**Next:** `0x18`.

## State `0x18` - Attack - strike

Pose + facing recompute; holds until the idle `0x17` staged has committed (`0x801E3534..0x801E3540`), which is the close-in's natural end. A walking monster therefore opens the strike loop on idle, with the first strike byte staged over it: `battle_rikuroa_caruban_strike` reads `+0x1D9 = 0`, `+0x1DA = 8`, `+0x1DC = 2` on `0x1E`.

**Next:** `0x1E`.

## State `0x19` - Attack - short-step (party attackers, and walk-less monsters via the `0x14` fallback)

Idle pose + facing + range recheck. While range > 0 → stays (no movement code, no timeout - see the park section below). Range == 0 → bumps `actor[+0x1DC] |= 1` (windup-done flag) and clears the **context** byte `ctx[+0x16]`, the Attack x2 pass counter (`sb zero,5(s5)` at `0x801E35B4`, `s5 = ctx + 0x11`).

This is the counter's only clear: the in-range exit of state `0x14` (`0x801E320C`) and the monster walk chain's entry from `0x18` (`0x801E3550`) reach `0x1E` without it. Only six monster records carry the tag-`0x20` walk entry that selects that chain (Caruban, Caruban $2, Caruban $3, Evil Shadow, Shade, Nightmare); every other monster comes through `0x19` and clears the counter whenever its melee starts out of reach.

The byte is not private to the strike loop: the arts-entry gauge build writes the Low command's AP cost to it at `0x801D3B3C` on every manual command entry, so it is non-zero (30 for a single-width command) at the start of each such round. A War God Icon wearer whose attack starts in reach before any attacker has passed the `0x19` exit therefore meets a non-zero counter and is refused the second pass at `0x801E3A18`.

**Next:** `0x1E`.

## State `0x1E` - Attack chain - strike loop

Per-strike counters (`+0x15`/`+0x16`) advancing the attack-script byte stream at `actor[+0x1DF + +0x15]`, with counter-attack redirect and ability-flag impact-step physics. Re-faces the attacker every pass ([the strike band re-faces the attacker every pass](melee-sound.md#the-strike-band-re-faces-the-attacker-every-pass)). Full step body: [Attack chain - strike loop (`0x1E`)](state-table.md#attack-chain---strike-loop-0x1e).

The swap at the head runs only on a pass whose attacker `+0x1DC` reads `0`; while it is not yet clear (the approach clip's commit still owed under bit 0), the head keeps the counterattack latch `0x801F6970` and the latch holds the stage as the in-flight bit does (`0x801E3720..0x801E372C`), so the monster stages no swing until a later pass has run the swap.

**Next:** `0x1F` once the strike-script terminator is hit.

## State `0x1F` - Attack - recovery wait

`FUN_801D5854(actor, 7 or 8)` (recover-pose; pose 8 if target's anim matched a counter trigger at `s8[+0x1F1]/+0x1F2`). Re-faces the attacker every pass. Waits for `actor[+0x1DC] & 2 == 0`.

**Next:** `0x20`.

## State `0x20` - Attack - return

Two holds, then `0x50`. First the **attacker's** committed id: while `actor[+0x1D9] != 0` (`0x801E54EC`) it only re-poses and holds - the wait for the last swing's clip to end, since `0x1F`'s gate opens when that clip *commits* and its hit events (and the combo-total apply) all land after. Then the **target's reaction**: see [the reaction hold](../battle-action-helpers.md#the-state-0x20-reaction-hold). Each held pass re-poses `FUN_801D5854(actor, 7 or 8)`. Every exit is the one `0x50` store at `0x801E5588`; there is no counter-attack route out.

**Next:** `0x50` (done) or stays.

## State `0x28` - Magic / Item - cast begin

Resolves bearing + facing, sets the cast timer, looks up the spell-name HUD label, and deducts the (ability-bit-scaled) MP cost; capture-class spells route to `0x6E`. Full step body: [Magic / Item - cast begin (`0x28`)](state-table.md#magic--item---cast-begin-0x28).

**Next:** `0x29` (or `0x6E` for capture).

## State `0x29` - Magic - pre-cast wait

Decrements `ctx[+0x6D8]` by the frame dt. When negative: party_id < 3 → `FUN_801DBF9C(party, spell_id)` ([the cast trigger](inner-dispatch.md#the-party-cast-trigger-fun_801dbf9c) - anim stream, not outcome). `actor[+0x1E0] == 9` → `0x32` (summon). Then **bumps the stream cursor before reading** (`0x801E4644..0x801E4650`) and stages the byte at `+0x1DA` (`0x801E4664`) - the first anim byte is `+0x1E0`, behind the spell id; a `-1` there clears the stage → `0x50`. Else if spell_id < 0x81: a second bump, `FUN_801DC0A0(party, byte)` (the cast-effect driver), and the id-keyed cues (`0x14C / 0x144 / 0x15E` for ids `0x3F / 0x2C / 0x6A`).

**Next:** `0x2A`, or `0x32` (summon), or `0x50` (done).

## State `0x2A` - Magic - animation chain

Looks one byte **past** the cursor, `actor[+0x1DF + ctx[+0x15] + 1]` (the queue is `(clip, shot)` pairs). Not the terminator: while the clip latch `+0x1FA` is clear, steps the cursor onto the clip, stages it at `+0x1DA`, steps onto its shot and raises the latch; then calls `FUN_801DC0A0` with the byte two behind the cursor and holds. Terminator (`-1`): if the cursor is `2`, raises `+0x1FA` and `+0x1DC |= 4`.

The terminator pass calls neither `FUN_801DC0A0` nor `FUN_801D5854` (`0x801E4774..0x801E479C`), so neither prologue adds to `ctx[+0x26E]` / `ctx[+0x87C]`, while the anim tick still advances the clip the `0x29` exit committed. The two clocks therefore part by that one pass: rate-`1` clips read cursor `36` beside accumulator `48` three step-`3` passes past the commit (`battle_tower_guardian_windhash_mid_cast`, `battle_retona_viguro_lv2_thunder_break_mid_cast`, `battle_rugi_barra_windcutter_mid_cast`, `battle_chitei2_kemaro_lv2_lava_breath_mid_cast`, `battle_rugi_slippery_poisonous_breath_mid_cast`), and cursor `32` beside `32` two step-`4` passes past it (`battle_korb2_aluru_cannon_mid_cast`). Port: `BattleCamera::observe_chain_exit_pass`.

**Next:** `0x2B`.

## State `0x2B` - Magic - sustained anim

`FUN_801DC0A0` on `+0x1E1` while the cursor is `2` (else two behind it), until the commit `FUN_8004AD80` counts `+0x1FA` down at the clip's boundary.

**Next:** `0x2C` (and OR's `actor[+0x1DC] |= 4`).

## State `0x2C` - Magic - hit-frame loop

`FUN_801DC0A0` per frame on the byte under the cursor; condition: `actor[+0x1D9] == 0` OR `(ctx[+0x24C] >= actor[+0x21B] && actor[+0x21B] != 0)` (hit-counter reaches script bound).

**Next:** `0x2D`.

## State `0x2D` - Magic - recovery

While `ctx[+0x24D] != 0`, `FUN_801DC0A0` on the byte under the cursor. Once `0`: clears `actor[+0x176]` and `actor[+0x21B]`. Item-class spells (target == 9) set `DAT_8007B64C = 0x78` (UI flash).

**Next:** `0x2E` once `+0x24D == 0`.

## State `0x2E` - Magic - exit

Gated on `ctx[+0x249] == 0`, so a victim's knockdown and get-up clips hold the band (`battle_korb2_aluru_strike` replayed with Aluru Cannon: clip `4` then `5` on the victim for `85` vsyncs, `0x2E` for `60`, leaving on the pass after the victim's clip reads `0`). A cast camera left pitched past `400` (`_DAT_8007B790`, `slti 0x191` at `0x801E4964`) snaps back: pitch `0`, eye Y `0x800840BC = 0x500`. Camera words, not a screen shake.

**Next:** `0x50`.

## State `0x32` - Summon - invoke

`FUN_801D5854(actor, 6)` + waits on `func_0x8003DE7C(1)` (sound bank ready). When ready, computes summon-frame index `bVar5` from `actor[+0x1DF]` (if < 0x9A: `(actor[+0x1DF] + 0x7F) * 3 + 0x80`, else `actor[+0x1DF] * 4 + 99`); writes `ctx[+0x277] = bVar5`, `ctx[+0x276] = 1`, `ctx[+0x278] = 1`, and the caster's target byte to `ctx[+0x6DC]` (`0x801E4A10`). Sets `actor[+0x1DA] = 9`, `actor[+0x1DC] |= 1`, `actor[+0x1FA]++`.

The poll holds while the drive's read is in flight (`gp+0x988`, `0x8003DF70`), and the framing call above keeps walking: `14` or `16` vsyncs on every party summon recorded from `party_basic_attack_vs_gobu_gobu` (step `2`), and `15` on the full-party recordings from `battle_kor_spoon_strike` and `battle_tower_swordie_strike` (step `3`, five passes). The read runs on the wall clock, not on passes. The port has no read, so `SUMMON_INVOKE_DRIVE_VSYNCS` holds the arm until its passes have waited out `15` vsyncs, a constant fitted to those recordings; without it `0x33`'s close-up cuts in on a shorter walk, and counted as eight passes it ran a full party's arm `24` vsyncs.

The read is the cast's own module, which loader B pages a few states earlier, and its length splits the recordings: the nine summons whose PROT entry is `4096`, `6144` or `8192` bytes hold `14` vsyncs and the twenty of `10240` bytes or more hold `16`, with no exception over the 29. The port reads the module image's length off the disc and holds `13` vsyncs for one of four sectors or fewer (`summon_invoke_drive_vsyncs`), seven passes at step `2` and still five at step `3`. Grade `capture` (the read time is PCSX-Redux's CD model).

**Next:** `0x33`.

## State `0x33` - Summon - fade in

`FUN_801DC0A0(party, 0x12)` - the cast-effect driver on the `0x12` the trigger staged, while the caster stays on clip `9`; its case `0x12` also arms the summon cast close-up camera (see [the summon cast close-up camera](cast-cameras.md#the-summon-cast-close-up-camera)). When `actor[+0x1F5] != 0` (anim cue): writes the flash-in template at `DAT_801C9070` (kind `1` = additive, ramp `0x14`, black → white, start delay `0x14`, hold `-1`), spawns it with id `1` via `func_0x80024E80`, then fires cue `0x63` through `FUN_8004FCC8` (`0x801E4AA8`). The `-1` hold is why the white persists until `0x34` kills the actor.

The new actor ticks on its spawn pass. The action SM runs inside the battle frame driver `FUN_80046A20` (`jal 0x801E295C` at `0x80047048`), which is the head node of actor list `0x8007C34C` (spawned from the template at `0x800767DC` by `0x80055FC0`); the spawner links the fade at that list's tail (`FUN_80020454`), and the walk `FUN_8002519C` reaches it later in the same pass. The first `0x34` row of a step-`3` cast already holds delay `17`, so the port steps a fade it spawns here by the pass (`spawn_screen_fade`), and records the step for the capture gate (`ScreenFxState::fade_spawn_step`).

A cast module's tick runs inside the same SM pass, so its fades take the same step: Fatal Decision's landing flash, spawned on a one-vsync pass, reads `0x4F` in retail's table seven step-`3` passes on (ramp step `22`, not `21`), and the port seats both through `World::spawn_battle_pass_fade`.

**Next:** `0x34`.

## State `0x34` - Summon - actor freeze

`FUN_801DC0A0(party, 0x12)`. When `actor[+0x1D9] == 0`: OR's the fade actor's bit `8` (kills the flash-in), clears `ctx[+0x278/+0x279]`, sets `ctx[+0x6D8] = 0x78` (timer), calls `func_0x801F1ED4` (the [player-summon stager dispatch](inner-dispatch.md#the-engines-summon-stager), keyed on the summon id `actor[+0x1DF]` - phase 0 seats the creature), iterates the 8-actor table clearing `actor[+0x4]` and setting `+0x21C = 0xFF` on every party seat and every **living** monster (`lhu +0x14C` / `sltiu s0,3`, `0x801E4B30..0x801E4B6C`). Writes the flash-out template (additive, ramp `0x78`, white → black, no delay, hold `1`) and spawns it with id `1`.

**Next:** `0x35`.

## State `0x35` - Summon - sustain

Decrements `ctx[+0x6D8]` by the frame step (`0x801E4BCC..0x801E4BDC`; `s7 = ctx + 0x6D6`, set at `0x801E29B4`); ducks the live **audio level** `_DAT_8007B910` down by `DAT_1F800393` per frame, clamped at `(_DAT_8008457C * 0x4B) / 100` (75% of the configured level) for spells < 0x99 or 50% for higher. If `+0x6D8 < 0` and `ctx[+0x276] != 0`, force-clamp `+0x6D8 = 1`. Then it calls the stager `FUN_801F1ED4` (`0x801E4C7C`) and **re-reads** `+0x6D8` after the call (`lh v0,0x2(s7); bgez` at `0x801E4C84`).

**Next:** `0x36` once the word reads negative after the stager call; the exit zeroes it (`sh zero,0x2(s7)`, `0x801E4C9C`).

The re-read is what holds the band. PROT 0904 (Theeder), 0907 (Nighto), 0908 (Zenoir) and 0916 (Aluru) keep their arm countdown in `ctx[+0x6D8]` itself, so each re-seed from inside the stager call keeps the SM in `0x35`, and the SM's step drain adds to the module's own while it does. Retail's casts leave `0x35` on Theeder's arm 7, Nighto's arm 9, Zenoir's arm 11 and Aluru's arm 5, not after the `0x78` frames. Port: `summon_sustain` with the host seam `summon_band_word_in` / `_out`; `World` shares the word with the director's countdown for those four modules (`cast_band/code_run/band_word.rs`).

## State `0x36` - Summon - return-from-fade

Runs `func_0x801F1ED4` and **holds while it returns non-zero** (`bne v0,zero,<exit>` at `0x801E4CB0`) - the stager's own phase machine paces this state. Calls `FUN_801F3C34` at `0x801E4CB8` - the [queued-magic follow-up guard](../battle-action-helpers.md#the-queued-magic-follow-up-guard-fun_801f3c34). Then iterates 8-actor table clearing `+0x21C = 0` and resetting `+0x8 = 0x81000000` for actors with `+0x4 == 0`. Calls `FUN_801E70BC` (the summon-magic level-up check - see [`reference/functions.md`](../../reference/functions.md); engine `World::accrue_summon_spell_xp` + `battle_formulas::summon_magic_levels_up`).
The check runs only after the stager has returned, so the "magic level increased" banner rises after the module's last arm, not on the pass its hit banked the XP.
The engine holds a band hit's XP (`CastFxState::pending_level_check`) and runs the check from this state's host call (`BattleActionHost::summon_magic_level_check`); banked at the hit, the banner covered the last arms of every film that levels.
Finally cuts the timed message's hold `*(0x801F6964)` (the Seru side-effect line, `0xB4`; the counter line, `0x78`) to `1` when it is non-zero, so no line outlives the summon (port: `BattleActionHost::cut_timed_message_hold`, `World`'s message banner).

**Next:** `0x37`.

## State `0x37` - Summon - settle wait

Every pass stores style `ctx[+0xD] = 1` and calls `FUN_801D5854(actor, 6)`, then holds until the summon's target has settled, keyed on the caster's target byte `+0x1DD` (`0x801E4D70..0x801E4E60`):

- **A seat (`< 7`):** settled once its clip `+0x1D9` is `0`, its prim word `+0x04` is `0`, or its HP `+0x14C` is `0`. A live, drawn seat still in a reaction holds.
- **A group code (`8`, `9`):** the monster seats `3 .. 3 + ctx[+0x01]`. A live monster holds while it plays a clip, a dead one while its prim word is non-zero (its defeat fade has not run out). The party-wide code takes this arm too, so a heal on the party waits on the monsters.

The exit stores `ctx[+0x6D0] = 0x800`, clears `ctx[+0x243]` / `ctx[+0x278]`, writes the fade-back sentinel `0x08421084` at `ctx[+0x890]`, and on seat `7` (the creature) clears the prim word and raises `+0x21C`. The hide and restore loops of `0x34` / `0x36` walk seats `0..7`, so the creature the stager seats at `7` stays drawn through the band. Port: `summon_verify_settled`, with the capture band's pass bound (`CAPTURE_SETTLE_PASS_LIMIT`) on the wait.

**Next:** `0x38`.

## State `0x38` - Summon - done

OR's the fade primitive bit `8`; clears `DAT_801C938C[+0x22C]`.

**Next:** `0x50`.
