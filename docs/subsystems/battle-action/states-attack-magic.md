# Battle action states: attack, magic and summon

Part of [the battle action state machine](../battle-action.md): states `0x00` to `0x38` in detail.

Each section below covers one handled state: what runs on a frame in that state, and which state follows. All citations are to `ghidra/scripts/funcs/overlay_battle_action_801e295c.txt`. A **pass** is one call of the state machine (SM), which can cover several vsyncs.

## State `0x00` - Action begin

This state resets the per-action counters and turns the actor to its target ([the cast-begin facing store](turn-cursor.md#the-cast-begin-facing-store)). It clears `ctx[+0x6DA..+0x6DB]` and seeds the [turn cursor](turn-cursor.md#the-turn-cursor-ctx0x1a) `ctx[+0x1A]` from the formation-advantage byte `ctx[+0x290]`.

It then copies (**latches**) `ctx[+0x290]` into `ctx[+0x291]` before clearing `ctx[+0x290]` (`0x801E2B30`). [The escape roll](../battle-action-helpers.md#the-escape-roll-fun_801e791c) reads the latched copy for the rest of the battle.

**Next:** `0x0A` (or `0x0B` if `ctx[+0x276] != 0` is set, the side-band applier still streaming).

## State `0x0A` - Pre-action wait

This state waits for the CD drive to finish its last command. It calls `func_0x8003F2B8(1)`, the `CdSync(1)` poll, and stays while the answer is busy. The command in flight is the `CdlSeekL` that the battle seek-ahead selector `FUN_8004DA00` issues for the acting seat's voice file ([audio](../audio/pcm-drive.md#the-pre-action-wait-polls-the-selectors-seek)).

It sets no camera framing. While it waits the camera yaw turns: by the orbit's `-2 * step` on the round's first turn (`0x801E5BE4..0x801E5C04`), and by the yaw counter's `4 * step / 3` on later turns. The choice is made on the turns-begun counter `0x801F69D0` at `0x801E2B9C` ([battle-stage-camera](../battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen)).

The seek of a round's first turn normally runs under the command menu. The selector declines only while the action state reads `0x5A` (`beq v1,v0` at `0x8004DA68`), and a round's end leaves `0xFF` there until the next round executes. In a step recording of `overworld_battle_bg_angle_a` the drive takes the seek at vsync `758` with the menu open, and the round's first turn spends one pass in `0x0A` at `860`.

Port: `World::tick_voice_seek_selector` runs the selector every battle frame and `World::voice_seek_busy` answers this poll. The port's state byte rests on `0x5A` under the menu, so the selector is given `0xFF` in the command band (`World::voice_seek_phase`).

**Next:** `0x0C` when ready, else stays.

## State `0x0B` - Action queued from menu

This state holds while `ctx[+0x276] != 0`, that is, while the side-band applier stage `FUN_801F12D0` is still streaming.

**Next:** `0x0A` once cleared.

## State `0x0C` - Action seed

This state reads the action category `actor[+0x1DE]` and dispatches to the matching band of states (see [Inner dispatch](inner-dispatch.md)). In order:

1. It calls `FUN_801EED1C` (the arts queue-builder) for a party slot (`< 3`), or `FUN_801E7320` for a monster slot with the `+0x16E & 0x380` bits. The latter picks a new target on the opposite side at random and keeps the rolled action, a Magic cast included; see the [`0x380` notes](../battle-action-helpers.md#ai-delegated-0x380-party-members---what-is-and-isnt-pinned).
2. It clears the acting seat's initiative key (`sh zero,0x16c(s3)` at `0x801E2CDC`), zeroes the stream cursor `ctx[+0x15]` and seeds the `ctx[+0x6DA]` clock at `0x800` (`0x801E2CF0..0x801E2CF8`). The SM prologue steps that clock by `dt * 4 / 3` every pass.
3. It draws the framing coin from the RNG via `func_0x80056798()`.
4. Unless the category is `5` (run), it calls `FUN_801EFE44`, the [formation recentre](../battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre) that puts an Attack's target on the stage origin, and `FUN_801D5854(actor_id, 6)` (idle pose).

Every category leaves with the countdown `ctx[+0x6D8] = 6` (`0x801E2D5C`). The Attack arm seeds the clock again at `0x200`. The arm for a cleared action (category `0`) frames at the near depth `ctx[+0x6D0] = 0x800` on its way to `0x50`. Category `6` and above has no arm and would leave the state byte alone, but no writer of `+0x1DE` stores one.

**Next:** `0x14`/`0x28`/`0x3C`/`0x46`/`0x50`/`0x64`/`0x68` per category.

## State `0x14` - Attack - face target

This state turns the attacker to its target and decides whether it has to approach. It poses the actor (`FUN_801D5854(actor, 6)`, ready pose), computes the bearing via `func_0x80019B28(s8 X/Z, actor X/Z)` and writes the facing into `actor[+0x46]`. That facing also seeds the melee's angle term `ctx[+0x6D2]` (the [angle and distance terms](../battle-formulas.md#angle-and-distance-terms)).

It walks the pool writing each bystander's [make-way heading](../battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail) at `ctx[+0x6E6 + i*2]`, and seeds the make-way countdown `ctx[+0x6D6]` with the melee monster's size class.

It then calls `FUN_8004E2F0(actor, target)` for the [range](../battle.md):

- **Range 0.** The approach is skipped (`0x1E`). This exit narrows `ctx[+0xD]` to its bit 0.
- **Party attacker.** It stages the walk entry `+0x1DA = 1` and takes the short step.
- **Monster attacker.** It searches its action-record array for a first-byte tag (`FUN_80050E2C`, tag `0x20`, retry `1`) and stages the returned entry index.

Both approach exits raise `actor[+0x1DC]` bit 0 with the staged clip (`ori v0,v0,0x1` in the delay slot of `j 0x801e35c4`, `0x801E32D8`).

**Next:** `0x15` (monster, tag-`0x20` entry found); `0x19` (party, or a monster whose action table has no tag-`0x20` walk, which stages tag `1` and skips the walk chain); `0x1E` (in range).

## State `0x15` - Attack - windup

This state waits until the pre-approach clip has started, then stages the monster's walk. It repeats the idle pose and facing update each pass. When the staged `actor[+0x1DA]` matches the committed `actor[+0x1D9]`, it stages tag `1` (`FUN_80050E2C` at `0x801E3340`). The pre-approach clip is a wind-up: its entry's root speed `+0x0C` is `0` for Caruban and the Evil Shadow family, so the body stands through it (`rikuroa_approach_m073_080606`, `kor_approach_m120_080808`).

**Next:** `0x16`.

## State `0x16` - Attack - advance

This state waits for the walking monster to come within range. It recomputes pose and facing and checks the range each pass. Out of range it stays (`0x801E35D0`) and does not move the attacker itself: the walk is the clip's root motion in the anim tick (`FUN_80047430` `0x80047D20..0x80047E18`, gated on the same range check).

On range 0 it stages the tag-`0x21` close-in and then runs the **arrival shove** (`0x801E33EC..0x801E3490`), which pushes the target back out to the range boundary. The shove steps the target's live `+0x34`/`+0x38` and body `+0x3C`/`+0x40` pairs along the attacker's facing by `sin/cos >> 9`, looping while still in range. All four stores go through `s8`, the target.

**Next:** `0x17`.

## State `0x17` - Attack - close-range

This state holds until the close-in clip has committed (`actor[+0x1DA] == actor[+0x1D9]`), recomputing pose and facing, then stages idle behind it (`sb zero,0x1da(s3)` at `0x801E3508`). `0x16` staged the close-in under neither `+0x1DC` bit, so it commits at the walk's natural end: the Shade arrives on walk cursor `72`, plays the cycle out to `216` while the in-range back-off steps it away, and lunges eighteen vsyncs later. Port: `World::bare_stage_waits_for_cycle`.

**Next:** `0x18`.

## State `0x18` - Attack - strike

This state holds until the idle that `0x17` staged has committed (`0x801E3534..0x801E3540`), which is the close-in's natural end. It recomputes pose and facing each pass. A walking monster therefore opens the strike loop on idle, with the first strike byte staged over it. For example, `battle_rikuroa_caruban_strike` reads `+0x1D9 = 0`, `+0x1DA = 8`, `+0x1DC = 2` on `0x1E`.

**Next:** `0x1E`.

## State `0x19` - Attack - short-step

Party attackers, and monsters with no walk entry (the `0x14` fallback), approach in this state. It repeats the idle pose, the facing and the range check. While the range is above 0 it stays; it has no movement code and no timeout. At range 0 it sets `actor[+0x1DC] |= 1` (windup-done flag) and clears the context byte `ctx[+0x16]`, the Attack x2 pass counter (`sb zero,5(s5)` at `0x801E35B4`, `s5 = ctx + 0x11`).

No other code clears that counter. The in-range exit of state `0x14` (`0x801E320C`) and the monster walk chain's entry from `0x18` (`0x801E3550`) reach `0x1E` without clearing it. Only six monster records carry the tag-`0x20` walk entry that selects that chain (Caruban, Caruban $2, Caruban $3, Evil Shadow, Shade, Nightmare). Every other monster comes through `0x19` and clears the counter whenever its melee starts out of reach.

The byte is also written outside the strike loop. The arts-entry gauge build stores the Low command's AP cost in it at `0x801D3B3C` on every manual command entry, so it is non-zero (30 for a single-width command) at the start of each such round. A War God Icon wearer whose attack starts in reach, before any attacker has passed the `0x19` exit, therefore meets a non-zero counter and is refused the second pass at `0x801E3A18`.

**Next:** `0x1E`.

## State `0x1E` - Attack chain - strike loop

This state plays the queued strikes one at a time. Its per-strike counters (`+0x15`/`+0x16`) advance through the attack-script byte stream at `actor[+0x1DF + +0x15]`, with the counter-attack redirect and the ability-flag impact-step physics. It turns the attacker to its target again every pass ([facing in the strike band](melee-sound.md#the-strike-band-re-faces-the-attacker-every-pass)). The full step body is under [Attack chain - strike loop (`0x1E`)](state-table.md#attack-chain---strike-loop-0x1e).

The attacker/target swap at the head runs only on a pass whose attacker `+0x1DC` reads `0`. Until then, while the approach clip's commit is still owed under bit 0, the head keeps the counterattack latch `0x801F6970`. That latch holds the stage as the in-flight bit does (`0x801E3720..0x801E372C`), so the monster stages no swing until a later pass has run the swap.

**Next:** `0x1F` once the strike-script terminator is hit.

## State `0x1F` - Attack - recovery wait

This state waits for the last swing to commit (`actor[+0x1DC] & 2 == 0`). It poses the actor with `FUN_801D5854(actor, 7 or 8)` (pose 8 if the target's anim matched a counter trigger at `s8[+0x1F1]/+0x1F2`) and turns it to its target every pass.

**Next:** `0x20`.

## State `0x20` - Attack - return

This state has two holds and then goes to `0x50`:

1. **The attacker's clip.** While the committed id `actor[+0x1D9] != 0` (`0x801E54EC`) it only re-poses. This waits for the last swing's clip to end: `0x1F`'s gate opens when that clip commits, and its hit events and the combo-total apply all land after that.
2. **The target's reaction.** See [the reaction hold](../battle-action-helpers.md#the-state-0x20-reaction-hold).

Each held pass re-poses `FUN_801D5854(actor, 7 or 8)`. Every exit is the one `0x50` store at `0x801E5588`, so no counter-attack starts from here.

**Next:** `0x50` (done) or stays.

## State `0x28` - Magic / Item - cast begin

This state starts a cast. It resolves bearing and facing, sets the cast timer, looks up the spell-name HUD label and deducts the MP cost, scaled by the ability bits. Capture-class spells go to `0x6E`. The full step body is under [Magic / Item - cast begin (`0x28`)](state-table.md#magic--item---cast-begin-0x28).

**Next:** `0x29` (or `0x6E` for capture).

## State `0x29` - Magic - pre-cast wait

This state decrements `ctx[+0x6D8]` by the frame dt and acts when it goes negative:

1. For a party caster (`party_id < 3`) it calls `FUN_801DBF9C(party, spell_id)`, [the cast trigger](inner-dispatch.md#the-party-cast-trigger-fun_801dbf9c), which sets up the anim stream and not the outcome.
2. If `actor[+0x1E0] == 9`, it goes to `0x32` (summon).
3. Otherwise it advances the stream cursor before reading (`0x801E4644..0x801E4650`) and stages the byte at `+0x1DA` (`0x801E4664`). The first anim byte is therefore `+0x1E0`, behind the spell id. A `-1` there clears the stage and goes to `0x50`.
4. For `spell_id < 0x81` it advances the cursor again, calls `FUN_801DC0A0(party, byte)` (the cast-effect driver) and raises the id-keyed cues (`0x14C / 0x144 / 0x15E` for ids `0x3F / 0x2C / 0x6A`).

**Next:** `0x2A`, or `0x32` (summon), or `0x50` (done).

## State `0x2A` - Magic - animation chain

This state plays the cast's queue of `(clip, shot)` pairs. It looks one byte past the cursor, at `actor[+0x1DF + ctx[+0x15] + 1]`.

- **Not the terminator.** While the clip latch `+0x1FA` is clear, it steps the cursor onto the clip, stages it at `+0x1DA`, steps onto its shot and raises the latch. It then calls `FUN_801DC0A0` with the byte two behind the cursor and holds.
- **Terminator (`-1`).** If the cursor is `2`, it raises `+0x1FA` and `+0x1DC |= 4`.

The terminator pass calls neither `FUN_801DC0A0` nor `FUN_801D5854` (`0x801E4774..0x801E479C`). Neither prologue therefore adds to `ctx[+0x26E]` / `ctx[+0x87C]` on that pass, while the anim tick still advances the clip that the `0x29` exit committed, so the two clocks differ by one pass from then on. Port: `BattleCamera::observe_chain_exit_pass`.

The difference shows in the recordings. Rate-`1` clips read cursor `36` beside accumulator `48` three step-`3` passes past the commit (`battle_tower_guardian_windhash_mid_cast`, `battle_retona_viguro_lv2_thunder_break_mid_cast`, `battle_rugi_barra_windcutter_mid_cast`, `battle_chitei2_kemaro_lv2_lava_breath_mid_cast`, `battle_rugi_slippery_poisonous_breath_mid_cast`), and cursor `32` beside `32` two step-`4` passes past it (`battle_korb2_aluru_cannon_mid_cast`).

**Next:** `0x2B`.

## State `0x2B` - Magic - sustained anim

This state waits for the commit `FUN_8004AD80` to count `+0x1FA` down at the clip's boundary. Meanwhile it runs `FUN_801DC0A0` on `+0x1E1` while the cursor is `2`, or on the byte two behind the cursor otherwise.

**Next:** `0x2C` (and OR's `actor[+0x1DC] |= 4`).

## State `0x2C` - Magic - hit-frame loop

This state runs `FUN_801DC0A0` each frame on the byte under the cursor. It leaves when `actor[+0x1D9] == 0`, or when the hit counter reaches the script's bound (`ctx[+0x24C] >= actor[+0x21B] && actor[+0x21B] != 0`).

**Next:** `0x2D`.

## State `0x2D` - Magic - recovery

This state runs `FUN_801DC0A0` on the byte under the cursor while `ctx[+0x24D] != 0`. At `0` it clears `actor[+0x176]` and `actor[+0x21B]`. Item-class spells (target == 9) set `DAT_8007B64C = 0x78` (UI flash).

**Next:** `0x2E` once `+0x24D == 0`.

## State `0x2E` - Magic - exit

This state waits for `ctx[+0x249] == 0`, so a victim's knockdown and get-up clips hold the band. In `battle_korb2_aluru_strike` replayed with Aluru Cannon, the victim plays clip `4` then `5` for `85` vsyncs, `0x2E` lasts `60`, and it leaves on the pass after the victim's clip reads `0`.

Cort's hit reaction reaches the port on two channels, the reaction clip and the action channel his shield's break writes. The port drops the action copy as it stages the reaction (`outcome_fold.rs`), or the copy would play in place of his get-up and its cue would never sound.

On the way out, a cast camera left pitched past `400` (`_DAT_8007B790`, `slti 0x191` at `0x801E4964`) snaps back to pitch `0` and eye Y `0x800840BC = 0x500`. These are camera words, not a screen shake.

**Next:** `0x50`.

## State `0x32` - Summon - invoke

This state waits for the summon's module to load and then starts the cast animation. It calls `FUN_801D5854(actor, 6)` and polls `func_0x8003DE7C(1)`. When the poll answers ready:

- it computes the summon-frame index `bVar5` from `actor[+0x1DF]` (if < 0x9A: `(actor[+0x1DF] + 0x7F) * 3 + 0x80`, else `actor[+0x1DF] * 4 + 99`);
- it writes `ctx[+0x277] = bVar5`, `ctx[+0x276] = 1`, `ctx[+0x278] = 1`, and the caster's target byte to `ctx[+0x6DC]` (`0x801E4A10`);
- it sets `actor[+0x1DA] = 9`, `actor[+0x1DC] |= 1`, `actor[+0x1FA]++`.

The poll holds while the drive's read is in flight (`gp+0x988`, `0x8003DF70`), and the framing call above keeps the camera moving. The read is the cast's own module, which loader B pages a few states earlier, and it runs on the wall clock, not on passes. Its length depends on the module's size: the nine summons whose PROT entry is `4096`, `6144` or `8192` bytes hold `14` vsyncs and the twenty of `10240` bytes or more hold `16`, with no exception over the 29. Those are the recordings from `party_basic_attack_vs_gobu_gobu` (step `2`). The full-party recordings from `battle_kor_spoon_strike` and `battle_tower_swordie_strike` (step `3`) hold `15`, five passes.

The port has no read. It holds the arm until its passes have waited out a vsync count taken from the module image's length off the disc (`summon_invoke_drive_vsyncs`). The count is `13` for four sectors or fewer, which is seven passes at step `2` and five at step `3`, and `SUMMON_INVOKE_DRIVE_VSYNCS = 15` otherwise and disc-free. Grade `capture` (the read time is PCSX-Redux's CD model).

**Next:** `0x33`.

## State `0x33` - Summon - fade in

This state plays the summoning animation and starts the white flash. It calls `FUN_801DC0A0(party, 0x12)`, the cast-effect driver on the `0x12` the trigger staged, while the caster stays on clip `9`. Case `0x12` also starts [the summon cast close-up camera](cast-cameras.md#the-summon-cast-close-up-camera).

When `actor[+0x1F5] != 0` (anim cue), it writes the flash-in template at `DAT_801C9070` (kind `1` = additive, ramp `0x14`, black → white, start delay `0x14`, hold `-1`), spawns it with id `1` via `func_0x80024E80`, and fires cue `0x63` through `FUN_8004FCC8` (`0x801E4AA8`). Because the hold is `-1`, the white stays until `0x34` removes the fade.

The new fade ticks on the pass that spawns it. The action SM runs inside the battle frame driver `FUN_80046A20` (`jal 0x801E295C` at `0x80047048`), which is the head node of actor list `0x8007C34C` (spawned from the template at `0x800767DC` by `0x80055FC0`). The spawner links the fade at that list's tail (`FUN_80020454`), and the walk `FUN_8002519C` reaches it later in the same pass. The first `0x34` row of a step-`3` cast already holds delay `17`, so the port steps a fade it spawns here by the pass (`spawn_screen_fade`) and records the step for the capture gate (`ScreenFxState::fade_spawn_step`).

A cast module's tick runs inside the same SM pass, so its fades take the same step, and the port spawns both through `World::spawn_battle_pass_fade`. For example, Fatal Decision's landing flash, spawned on a one-vsync pass, reads `0x4F` in retail's table seven step-`3` passes on (ramp step `22`, not `21`).

**Next:** `0x34`.

## State `0x34` - Summon - actor freeze

This state waits for the caster's clip to end, then hides the fighters and starts the summon's own module. It calls `FUN_801DC0A0(party, 0x12)` each pass. When `actor[+0x1D9] == 0` it:

- sets the fade actor's bit `8`, which removes the flash-in;
- clears `ctx[+0x278/+0x279]` and sets the timer `ctx[+0x6D8] = 0x78`;
- calls `func_0x801F1ED4`, the [player-summon stager dispatch](inner-dispatch.md#the-engines-summon-stager) keyed on the summon id `actor[+0x1DF]`, whose phase 0 seats the creature;
- walks the 8-actor table clearing `actor[+0x4]` and setting `+0x21C = 0xFF` on every party seat and every living monster (`lhu +0x14C` / `sltiu s0,3`, `0x801E4B30..0x801E4B6C`);
- writes the flash-out template (additive, ramp `0x78`, white → black, no delay, hold `1`) and spawns it with id `1`.

**Next:** `0x35`.

## State `0x35` - Summon - sustain

This state runs the summon module while its timer lasts. Each pass:

1. It decrements `ctx[+0x6D8]` by the frame step (`0x801E4BCC..0x801E4BDC`; `s7 = ctx + 0x6D6`, set at `0x801E29B4`).
2. It lowers the live audio level `_DAT_8007B910` by `DAT_1F800393` per frame, down to `(_DAT_8008457C * 0x4B) / 100` (75% of the configured level) for spells < 0x99 or 50% for higher.
3. If `+0x6D8 < 0` and `ctx[+0x276] != 0`, it sets `+0x6D8 = 1`.
4. It calls the stager `FUN_801F1ED4` (`0x801E4C7C`) and then reads `+0x6D8` again (`lh v0,0x2(s7); bgez` at `0x801E4C84`).

**Next:** `0x36` once the word reads negative after the stager call; the exit zeroes it (`sh zero,0x2(s7)`, `0x801E4C9C`).

The second read lets a module extend the state. PROT 0904 (Theeder), 0907 (Nighto), 0908 (Zenoir) and 0916 (Aluru) keep their arm countdown in `ctx[+0x6D8]` itself, so each time the stager call seeds it again the SM stays in `0x35`, and the SM's step drain adds to the module's own while it does. Those casts leave `0x35` on Theeder's arm 7, Nighto's arm 9, Zenoir's arm 11 and Aluru's arm 5, not after the `0x78` frames.

Port: `summon_sustain` with the host seam `summon_band_word_in` / `_out`. `World` shares the word with the director's countdown for those four modules (`cast_band/code_run/band_word.rs`).

## State `0x36` - Summon - return-from-fade

This state waits for the summon module to finish, then restores the fighters. It runs `func_0x801F1ED4` and holds while that returns non-zero (`bne v0,zero,<exit>` at `0x801E4CB0`), so the stager's own phase machine sets the length. It then:

1. calls `FUN_801F3C34` at `0x801E4CB8`, the [queued-magic follow-up guard](../battle-action-helpers.md#the-queued-magic-follow-up-guard-fun_801f3c34);
2. walks the 8-actor table clearing `+0x21C = 0` and resetting `+0x8 = 0x81000000` for actors with `+0x4 == 0`;
3. calls `FUN_801E70BC`, the summon-magic level-up check (see [`reference/functions.md`](../../reference/functions.md); engine `World::accrue_summon_spell_xp` + `battle_formulas::summon_magic_levels_up`);
4. cuts the timed message's hold `*(0x801F6964)` (the Seru side-effect line, `0xB4`; the counter line, `0x78`) to `1` when it is non-zero, so no line outlasts the summon (port: `BattleActionHost::cut_timed_message_hold`, `World`'s message banner).

Because the level check runs only after the stager has returned, the "magic level increased" banner rises after the module's last arm, not on the pass whose hit credited the XP. The engine holds a band hit's XP (`CastFxState::pending_level_check`) and runs the check from this state's host call (`BattleActionHost::summon_magic_level_check`).

**Next:** `0x37`.

## State `0x37` - Summon - settle wait

This state holds until the summon's target has settled. Every pass stores style `ctx[+0xD] = 1` and calls `FUN_801D5854(actor, 6)`. The test depends on the caster's target byte `+0x1DD` (`0x801E4D70..0x801E4E60`):

- **A seat (`< 7`)** has settled once its clip `+0x1D9` is `0`, its prim word `+0x04` is `0`, or its HP `+0x14C` is `0`. A live, drawn seat still in a reaction holds.
- **A group code (`8`, `9`)** tests the monster seats `3 .. 3 + ctx[+0x01]`. A live monster holds while it plays a clip, and a dead one holds while its prim word is non-zero, that is, until its defeat fade has run out. The party-wide code takes this arm too, so a heal on the party waits on the monsters.

The exit stores `ctx[+0x6D0] = 0x800`, clears `ctx[+0x243]` / `ctx[+0x278]` and writes the fade-back sentinel `0x08421084` at `ctx[+0x890]`. On seat `7` (the creature) it clears the prim word and raises `+0x21C`. The hide and restore loops of `0x34` / `0x36` walk seats `0..7`, so the creature the stager seats at `7` stays drawn through the band. Port: `summon_verify_settled`, with the capture band's pass bound (`CAPTURE_SETTLE_PASS_LIMIT`) on the wait.

**Next:** `0x38`.

## State `0x38` - Summon - done

This state removes the flash (sets the fade primitive's bit `8`) and clears `DAT_801C938C[+0x22C]`.

**Next:** `0x50`.
