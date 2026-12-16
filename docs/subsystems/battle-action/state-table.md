# Battle action: the outer dispatch and its state table

Part of [the battle action state machine](../battle-action.md): the `ctx[7]` action-state cursor and the table of its states.

`ctx[7]` is the **execution phase** byte at `_DAT_8007BD24[7]`. The value range is sparse: the handled states fall into contiguous bands, one per action category. The dispatcher is a single MIPS `jr` jump table at `0x801CED44 + (ctx[7] << 2)` (`sltiu` bound `0x100` → 256 word slots, no `default` case). Every state byte indexes the table, and any slot outside the handled set points at the shared post-switch epilogue (see [Open work](../battle-action.md#open-work)).

| State band | Phase | Action category |
|---|---|---|
| `0x00`, `0x0A`–`0x0C` | Init / re-entry | (any) |
| `0x14`–`0x20` | Attack chain | Attack (`+0x1DE == 3`) |
| `0x28`–`0x2E` | Magic flow | Magic (`+0x1DE == 2`), or Item (`+0x1DE == 1`) for ids `0x98` / `0x99` |
| `0x32`–`0x38` | Summon flow | Magic with summon flag |
| `0x3C`–`0x40` | Item band (the Spirit / Item band) | Item (`+0x1DE == 1`), or Magic of a class below `0x14` and an id below `0x65` |
| `0x46`–`0x48` | Spirit band | Spirit (`+0x1DE == 4`, unconditionally - `li v0,0x46` at `0x801E2F5C`) |
| `0x50`–`0x52`, `0x5A` | Done / cleanup / end-of-action | (any) |
| `0x64`–`0x6B` | Run / Defend / capture-fail | Flee (`+0x1DE == 5`) |
| `0x6E`–`0x71` | Capture sequence - drives the paged [cast module](../cast-module.md) | Magic with capture flag |
| `0xFD`, `0xFF` | Idle hold / round boundary | (any) |

## State table

One line per handled state; the full per-state behaviour is under [State detail](states-attack-magic.md).

| `ctx[7]` | Name | What it does | Exits |
|---|---|---|---|
| `0x00` | Action begin | Resets counters, seeds the turn cursor from the formation-advantage byte, latches it for the escape roll | `0x0A`, or `0x0B` while the menu is open |
| `0x0A` | Pre-action wait | Waits for the previous action to clear | `0x0C` |
| `0x0B` | Queued from menu | Holds while `ctx[+0x276] != 0` | `0x0A` |
| `0x0C` | Action seed | Builds the queue, rolls the camera variant, dispatches on the action category | `0x14` / `0x28` / `0x3C` / `0x46` / `0x50` / `0x64` / `0x68` |
| `0x14` | Attack - face target | Faces the target, range check, stages the approach clip | `0x15` (monster walk), `0x19` (party / walk-less monster), `0x1E` (in range) |
| `0x15` | Attack - windup | Waits for the pre-approach clip to commit, stages the walk | `0x16` |
| `0x16` | Attack - advance | Holds until in range (root motion walks), stages the close-in, shoves the target to the range boundary | `0x17` |
| `0x17` | Attack - close-range | Waits for the staged clip to commit | `0x18` |
| `0x18` | Attack - strike | Holds for the close-in's natural end (idle committed) | `0x1E` |
| `0x19` | Attack - short step | Holds until range is 0; no movement code, no timeout | `0x1E` |
| `0x1E` | Strike loop | Stages one queue byte per swing, handles the counter-attack swap, re-faces the attacker | `0x1F` on the `0x00` terminator |
| `0x1F` | Attack - recovery wait | Recovery framing, waits for the stage latch to clear | `0x20` |
| `0x20` | Attack - return | Holds for the attacker's last clip, then the target's reaction | `0x50` |
| `0x28` | Cast begin | Faces the target, sets the cast timer, raises the monster spell label, debits MP | `0x29`, or `0x6E` for a capture-class spell |
| `0x29` | Pre-cast wait | Counts the timer down, runs the party cast trigger, stages the first clip | `0x2A`, `0x32` (summon), `0x50` |
| `0x2A` | Animation chain | Walks the `(clip, shot)` queue pairs | `0x2B` |
| `0x2B` | Sustained anim | Runs the cast-effect driver until the clip latch counts down | `0x2C` |
| `0x2C` | Hit-frame loop | Runs the effect driver until the clip ends or the hit count is reached | `0x2D` |
| `0x2D` | Recovery | Holds while an effect child is live, then clears cast scratch | `0x2E` |
| `0x2E` | Cast exit | Snaps a pitched cast camera back | `0x50` |
| `0x32` | Summon - invoke | Waits for the drive, computes the streaming slot, stages clip `9` | `0x33` |
| `0x33` | Summon - fade in | Close-up camera; on the clip's first effect record, white flash-in and cue `0x63` | `0x34` |
| `0x34` | Summon - actor freeze | Hides party and living monsters, seats the creature, starts the flash-out | `0x35` |
| `0x35` | Summon - sustain | Band word drain, audio duck, stager tick; holds while the stager keeps the word non-negative | `0x36` |
| `0x36` | Summon - return | Holds while the summon stager is busy, un-hides actors, spell level-up check | `0x37` |
| `0x37` | Summon - verify | Waits for every actor to settle, writes the fade sentinel | `0x38` |
| `0x38` | Summon - done | Kills the fade primitive | `0x50` |
| `0x3C` | Item - pre-arm | Stages the commit clip, seeds the `(class, tier)` pair, labels the HUD, debits MP for a non-item | `0x3D` |
| `0x3D` | Item - wait | Waits for the clip to commit, fires the cast audio cue | `0x3E` |
| `0x3E` | Item - fire | Waits for the clip to end, raises result elements, arms the post-cast timer | `0x3F` |
| `0x3F` | Item - apply | On timer expiry calls the applier `FUN_800402F4(class, tier, target, ...)` | `0x40` |
| `0x40` | Item - post-apply | Holds on the target; for a gauge extension, ramps the AP bar and gauge to their targets | `0x50` |
| `0x46` | Spirit - entry | Close-up depth, stages the Spirit clip and the gauge targets | `0x47` |
| `0x47` | Spirit - sustain | Ramps the gauge and bar | `0x48` |
| `0x48` | Spirit - flush | Finishes the ramp, drains the hold | `0x50` |
| `0x50` | Done - cleanup | Final Heal revive, re-orders the round, action-end pose, arms the fade-down timer | `0x51` |
| `0x51` | Done - fade-down | Restores audio level, waits on the [HP-bar settle gate](../battle-action-exit-gates.md), unloads HUD elements | `0x5A`, or `0x52` after a Seru absorb |
| `0x52` | Seru-absorb banner hold | Holds the "acquired the power of" banner; a press shortens it | `0x5A` |
| `0x5A` | End-of-action gate | Clears per-actor flags, tests for a wipe, advances the turn cursor | `0x0A` (next actor), `0xFF` (round over), or the battle-end signal |
| `0x64` | Run - begin | Runs the escape roll; a success floors party HP at 1 | `0x65` |
| `0x65` | Run - wait | Camera orbit (failed) or back-off (escaped) while the timer runs | `0x50` (failed), `0x66` (escaped) |
| `0x66` | Run - escape teardown | Fade to black, raises the battle-end signal | `0x67` (no body: terminal hold) |
| `0x68` | Monster run - start | Captured-monster takedown `FUN_801E7824`, re-orders the round | `0x69` |
| `0x69` | Monster run - wait | Timer, then marks the actor captured | `0x6A` |
| `0x6A` | Monster run - sustain | Timer, closes the run UI, hides the actor | `0x6B` |
| `0x6B` | Monster run - end | Timer | `0x5A` |
| `0x6E` | Capture module - load | Waits for the drive, pages the cast module in | `0x6F` |
| `0x6F` | Capture module - fade | Audio duck, waits for the load | `0x70` |
| `0x70` | Capture module - run | Ticks the paged [cast module](../cast-module.md) every frame until it returns zero | `0x71` |
| `0x71` | Capture module - finalize | Waits for the seat the cast targeted (or the party row) to settle, resets render flags | `0x50` |
| `0xFD` | Idle hold | Action-end pose only | stays |
| `0xFF` | Round boundary | `ctx[+0x06] = 0x14`, bumps the round counter | back to the command flow |

Unhandled values are listed under [Unhandled states](../battle-action.md#unhandled-states).

### State `0xFF`: round end

<a id="0xff-is-the-round-boundary-not-the-battles-end"></a>

State `0xFF` hands the round back to the command flow. Only the non-wipe arm of `0x5A` writes it, when every living actor has acted and both sides still stand.

Battle end is signalled through a separate byte. The wipe arms write no state byte; they raise the battle-end signal `DAT_8007BD71 = 0xFE` (with `_DAT_8007BD2C` = `5` party wipe / `0` monster wipe), which the successful-escape teardown `0x66` also raises.

Slot `0xFF` of the jump table at `0x801CED44` points at `0x801E67E8`. Its body makes two context writes: `ctx[+0x06] = 0x14` (`0x801E67F4`), which selects the command-flow SM's round-start arm, and `ctx[+0x28A] += 1` (`0x801E6810`) around a call to `FUN_801F45A4` (the per-round status-`0x400` waker). The only way in is the `jr v0` at `0x801E2AAC`, so a decompiler pass that does not resolve the table reports `Removing unreachable block (ram,0x801E67E8)` and the round bump is absent from the C.

The command-flow side of the handoff is in [`battle-command-flow.md`](../battle-command-flow.md#the-round-loop---what-re-arms-0x1e). `0x14` then stores `0x1E` unconditionally, so the `Begin` / `Run` prompt opens every round and not only the first.

**Port.** `engine_battle_vm::battle_action` maps `0xFF` to `ActionState::RoundEnd`, whose handler rewinds the turn cursor and returns control through `EndOfAction`, the state the driver starts the next turn from. The retail `0xFF` body (`ctx[+0x28A]` bump, `FUN_801F45A4` wake sweep) runs host-side in `engine-core`'s live loop at its round boundary. The rewind is the engine's own: retail seeds the cursor again by re-entering `0x00`.

The state names differ from retail around this point, with the same frame count. The engine's turn cycling acts on `0x5A` on the pass the state is reached: it dispatches the next pick, which rewrites the state byte to `0x00` (the arm path to `0x0A`). A digest of the engine shows `0x51 -> 0x00 -> 0x0A` where retail shows `0x51 -> 0x5A -> 0x0A`, and the engine then shows `0x5A` through the command band where retail shows `0xFF`.

At the round's end the engine holds `3` passes (`0x5A`, `0xFF`, the flow byte's first pass at `0x14`) before the next round's `0x14` pick and prompt. The last of them waits while the menu SM's glide gate is shut, which the Done band's closing glides can extend by a pass ([`RoundFlow::boundary_hold`](../../../crates/engine-battle-loop/src/round_flow.rs); [the closing glides and the round boundary](../battle-hud/step-glides.md#the-closing-glides-and-the-round-boundary)). `battle_end(..)` is raised only by the paths that raise `DAT_8007BD71 = 0xFE` in retail: the `0x5A` wipe arms and the escape teardown. Regressions: `engine-vm` `full_round_with_both_sides_alive_does_not_end_the_battle`, `engine-core` `round_boundary_state_is_not_a_spurious_victory`.

### Attack chain - strike loop (`0x1E`)

State `0x1E` walks the attacker's queued strikes and stages one swing per clip. Two counters drive it: `ctx[+0x15]`, the per-strike index, and `ctx[+0x16]`, the Attack x2 pass counter (a byte shared with the arts-entry gauge's Low-command cost).

**Staging.** The step reads the per-actor attack-script byte stream at `actor[+0x1DF + +0x15]`, writes `actor[+0x1DA] = next_anim_id` and sets `+0x1DC |= 2`. The read is gated on `+0x1DC` bit `0x2` being clear (`0x801E370C`: `lbu +0x1DC; andi 0x2; bne -> skip`). While the previous staged swing is still in flight, the step does only the per-frame physics. Strikes therefore play one per clip, and the anim system clears the bit at the end of each clip. Staged ids `>= 0x10` are remapped to the dynamic art slots `0x10`/`0x11` by the anim commit `FUN_8004AD80` at install (see [battle-data-pack.md § Battle animations](../../formats/battle-data-pack.md#battle-animations-record0)).

**Stream alphabet.** For a party attack the bytes are direction swings `0x0C..0x0F`, art starters `0x19`/`0x1A`, and art action constants `0x1B+` (see [art-data.md](../../formats/art-data.md)). The War God Icon's Attack x2 refill (`0x801E39B4..0x801E3A64`) rewinds the cursor, steps `ctx[+0x16]` and demotes each build-loop starter in the first sixteen entries to `0x19` before walking the stream again.

**Leaving the loop.** The attack stream ends on `0x00` (the magic band's ends on `-1`). The terminator test sits after the drift block (`0x801E3998..0x801E39AC`), which the stage path falls into, so it reads the cursor the stage has just advanced: the last byte stages and the band leaves for `0x1F` on the same pass. A pass held by an in-flight swing reaches the same block, so a pass that stages nothing still runs the test. A one-swing stream therefore leaves the loop from a cursor of `0` (`battle_map02_lip_kid_strike`: queue `05 00`, `0x1E` to `0x1F` in one pass with `+0x1DA = 5`), and only the cursor after the pass distinguishes it from a stream that was never seeded.

**Physics.** Each frame the target and attacker drift along the bearing, scaled by `actor[+0x21D]` (impact-step magnitude), when ability flags `0x10/0x20` are set in the character record at `0x80084708 + (party_id-1)*0x414`.

**Counterattack.** The turn picker `FUN_801DABA4` can set the latch `_DAT_801F6970` (counterer seat + 1) after a monster's physical pick on a party seat (`0x801DAF74..0x801DB050`). It requires a `rand & 1` coin, no `0x380` status on the monster, the target's key unspent, and the Counterattack passive (record `+0xF4` bit `0x8000`).

The strike loop reads the latch on the attacker's first frame (`+0x1DC == 0`, `0x801E35F0..0x801E36E0`) and clears it either way. If the target's committed category is Attack (`s8[+0x1DE] == 3`), the target takes over the action. The loop:

1. points record `0x66` at `s_Counterattack_successful_801CED18`, holds it `0x78` frames (`0x801F6964`) and raises it with `FUN_801D8DE8(0x66, 0)`;
2. zeroes the attacker's staged id and increments its `+0x1DC`;
3. aims the counterer at the attacker, makes it the active actor and builds its queue (`FUN_801EED1C`);
4. clears the counterer's initiative key (`+0x16C = 0`) and the target plaque's string and width (record `0x51`), and steps `ctx[+0x1A]`.

Port: `battle_action`'s counter head and the engine's `world::battle::counterattack`.

### Magic / Item - cast begin (`0x28`)

State `0x28` resolves the target, faces it, shows the spell name and charges the MP. In order:

1. **Target re-route.** A group code that has only one living target becomes that target's slot. The test is on the target byte `actor[+0x1DD]`, not the category (`lw t2, 0x20(sp)` at `0x801E4298` reloads the byte the prologue read out of `+0x1DD`). A target of `9` takes `ctx[+0x24B]`, the lone living monster; a target of `8` takes `ctx[+0x24A] - 1`, the lone living party slot (1-based). Each applies only when that byte is non-zero; both are written by the cast census. The two checks run in sequence on the rewritten value (`0x801E42E8`), so a `9` that resolves to `8` falls into the second arm.
2. **Facing and timer.** It [faces the target](turn-cursor.md#the-cast-begin-facing-store), writes `actor[+0x46]` and sets `ctx[+0x6D8] = 0x14` (frame timer).
3. **Spell-name banner, monster casters only** (`ctx[+0x13] >= 3`). It looks up the name string via `&DAT_800754D0 + actor[+0x1DF]*0xC`, computes the centered X for the HUD, writes `_DAT_80077332/+0x33A/+0x344/+0x352/+0x35C` (the element `0x4C`/`0x4D` descriptor slots) and raises UI element `FUN_801D8DE8(0x4C, 0)`. The gate is `lbu v0,0x2(s5); sltiu v0,v0,3; bne v0,zero,0x801E4460` at `0x801E43D0`, and the taken branch skips the block.
4. **Capture-class spells.** If the spell's first table byte is `'c'`, it sets `ctx[7] = 0x6E` (capture path) and queues the capture archive load via `func_0x8003EC70`. It then sets `ctx[+0x243] = 1` (`0x801E44FC`), the action-in-progress marker that the stage ambient dims under until the `0x71` exit clears it.
5. **MP cost.** It reads the cost from the spell record's `+3` byte (`lbu s0,0x3(v1)` at `0x801E451C`, record base `DAT_800754C8 + spell_id*0xC`, loaded at `0x801E4464`). `DAT_800754D0` is the same table viewed `+8`, which is how the name lookup reaches the record's `name_ptr`. Ability bit `0x20` ("MP-half") reduces the cost to `cost - cost>>1`, and bit `0x10` ("MP-quarter") to `cost - cost>>2`. `0x20` is tested first and applies when both are set (`0x801E4568`). The applied cost is stored at `actor[+0x178]` and subtracted from `actor[+0x150]` (MP).

The MP fold is inlined twice with identical behaviour. The copy at `0x801E4568` is this state's, immediately after the capture-archive `jal 0x8003EC70` at `0x801E44EC`. The copy at `0x801E3D0C` is state `0x3C`'s, immediately after that state's Point Card (`+0x1DF == 0xFE`) special case at `0x801E3C4C`.

The banner's descriptor slots have five other writer sites (see [name-centering.md](../../reference/glitches/name-centering.md)):

- `FUN_8004AD80`'s two: the per-art name chase at anim install, with `FUN_8004C650`, and its monster move-name write at `0x8004AF44`;
- state `0x3C`'s item leg (`0x801E3BF8..0x801E3C68`, including the fixed `x = 0x7C` "Points returned" case) and spell leg (`0x801E3D54..0x801E3D9C`, raised for any caster at `0x801E3DC4`);
- PROT 0954's option label (`0x801F7C88..0x801F7CD8`).
