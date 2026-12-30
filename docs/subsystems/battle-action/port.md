# Battle action: the engine port

Part of [the battle action state machine](../battle-action.md): staged-anim playback and where an action leaves its combatants.

Both play hosts run every battle action through the port of this state machine, a per-frame state machine in `crates/engine-battle-vm/src/battle_action.rs` and the `battle_action/` modules beside it (`legaia_engine_battle_vm::battle_action`). Its surface:

- `ActionState`: enum for every named state byte. `from_byte` returns `None` for unmapped values, so the dispatcher can report them as `StepOutcome::UnknownState` for engine logging.
- `ActionCategory`: enum for the action-category byte at `actor[+0x1DE]`.
- `BattleActor`: the per-actor fields the state machine reads or writes. Field names mirror the `+0xNNN` byte offsets.
- `BattleActionCtx`: the subset of the live ctx struct (`_DAT_8007BD24`-pointed) the state machine touches: `action_state`, `active_actor`, the `+0x6D8` countdown timer, etc.
- `BattleActionHost`: engine callbacks for every cited helper (`FUN_801D5854` → `pose`, `FUN_801D8DE8` → `ui_element`, `FUN_8004E2F0` → `range_check`, `FUN_801DABA4` → `recompute_battle_order`, `FUN_801EFE44` → `seed_formation_recentre`, `FUN_801EED1C` / `FUN_801E7320` → `party_setup` / `monster_setup`, `func_0x80056798` → `rng`, `func_0x8003F2B8` → `previous_action_cleared`, ...). All methods have default impls so a minimal host compiles.
- `step(host, ctx) -> StepOutcome`: runs one frame's worth of dispatch. It returns `Stay` (still waiting on a condition), `Transition { from, to }`, `BattleComplete` (terminal), or `UnknownState { state }` (an unmapped byte).

`engine-core`'s `World` composes this with the move VM and effect kernels; `World::step_battle` drives it once per battle frame.

## Staged animation playback

<a id="staged-anim-playback-the-attack-band-plays-in-engine"></a>

The state machine stages an animation id into `actor.queued_anim`, and the clip commit turns that id into a clip and plays it. The ladder from id to slot and record is retail's commit `FUN_8004AD80`, ported as `legaia_engine_vm::anim_vm::resolve_staged_anim`:

| Staged id | Plays |
|---|---|
| `< 0x10` | Its action-table entry directly: `0` idle, `1` walk/approach, `0xC..0xF` the equipment-spliced weapon swings |
| `0x10`, `0x1A` (SpecialStarter) and every art constant `>= 0x1B` | Art-bank record `id − 0x10` in dynamic slot `0x11` |
| `0x11..=0x19` (plain base ids) | Art-bank record `id − 0x10` in dynamic slot `0x10` |

For ids `>= 0x10` the staged id is rewritten to the slot number. The slots are read off the slot register's delay-slot stores at `0x8004B720` / `0x8004B76C` / `0x8004BB58` / `0x8004BBC0`. A live Tri-Somersault capture agrees: `+0x1D9 = 0x11` under `0x27`, `0x1F` and `0x2B`, and `0x10` under the `0x19` starter.

`World::commit_staged_battle_anims` (called from `step_battle` pre-step and from `tick_battle_animations`) applies the ladder per actor. A staged swing or art plays as a one-shot `MonsterAnimPlayer`, at the rate from the record's entry `+0x78` byte through the same `step_for_rate` path as the idle clips. The id pair converges on the committed value, and the playing clip takes priority over the SM's per-frame `pose()` requests, as hit reactions do.

A commit happens only at a clip boundary, as in retail: the natural end (`tick_battle_animations`, the `0x80047B54` call) or the event-path cut (`tick_battle_hit_events`, `0x80047900..0x80047948`). Either one zeroes the per-clip hit index `+0x1F4` and releases the stage latch `ADVANCE_DONE` (bit 1 of `+0x1DC`), which opens the `0x801E370C` read gate for the next byte. A byte staged over a still-playing one-shot waits for that boundary (`commit_staged_battle_anim`), and a natural end with a staged byte behind the clip commits it in the same tick.

<a id="the-locked-walk-at-arrival"></a>
### Arrival over a locked walk

A walk whose entry sets the lock byte `+0x76` is not cut when its actor arrives. State `0x19`'s arrival stages idle (`+0x1DA = 0`) and raises `+0x1DC` bit 0 (`0x801E35B4..0x801E35C8`). The anim tick normally takes a bit-0 stage at once (`0x800478F4`), but skips the cut when the playing entry's `+0x76` is set (`lbu v0,0x76(s3); bne v0,zero,0x80047a48` at `0x80047940..0x80047948`). The walk then plays on into the strike loop. The first `0x1E` pass stages the strike under bit 1 (`0x801E3758`), and the walk's next natural end (`0x80047B54`) installs it.

Four retail strike captures read `0x1E` on clip `1` (`battle_retona_king_frog_strike` at accumulator `168`, the frames since the walk's last loop commit). The port's `World::loop_cut_locked` keeps a bit-0 byte over a locked looping clip waiting in `commit_staged_battle_anim`, and the looping clip's natural-end commit installs it.

### Repeated bytes

A staged byte is detected from the latch, not from the id pair, so a repeated byte replays its clip. A monster stream such as `[5, 5, 0]` stages the second `5` while the first swing plays, when `+0x1DA == +0x1D9` already. Retail's natural end calls `FUN_8004AD80` regardless (`0x80047B30..0x80047B58`), and with the pair equal the clip replays from its first keyframe with its hit index zeroed.

The replay decides the damage. The strike loop has left for `0x1F` / `0x20` by then, so the replay's hit is the one that lands with the cursor parked and subtracts the accumulated total from live HP. An actor with no usable clip for a staged id releases the latch at once (a zero-length swing), so hosts without clips keep the pre-animation pacing.

### Clip sources

The clips are decoded at battle entry next to the mesh assembly (`play-window`). The record[0] action streams and `swing_battle_animations` (per equipped item, runtime slots `0xC..0xF`) feed `World::set_actor_battle_action_clips`. The art bank (`art_animation_bank`, streams resolved through the `readef.DAT` `"ME"` archives via `art_me_archive`/`art_animation`) feeds `World::set_actor_battle_art_bank`.

Monsters install no bank, so their staged ids stay plain archive entry indices across the whole range. Playback stepping follows the `+0x78` rate like every other entry (see [battle-data-pack.md § Art-animation bank](../../formats/battle-data-pack.md#art-animation-bank-record0-0x58)).

### Loop count `+0x84`

The entry byte `+0x84` is the number of times the clip loops its window, not a second playback rate. The commit `FUN_8004AD80` copies it into both `actor+0x21B` and `actor+0x176 << 4` (`0x8004BDEC..0x8004BE0C`), and the stream then cycles frames `[+0x85, +0x86]` that many times.

The animation tick `FUN_80047430` gates on `+0x176`. Once the 12.4 frame cursor `actor[+0x22C][+0x68]` reaches `entry[+0x86] << 4`, it rewinds the cursor to `entry[+0x85] << 4` and decrements `+0x176` by `0x10` (`0x80047828`), and it copies the remaining whole count back to `+0x21B` (`0x80047768..0x800477E8`). The span is subtracted from the cursor (`0x80047818`), not from the counter. `+0x176` holds the loop count in the same 12.4 units as the cursor, so one rewind costs it one whole unit.

The value `0xFF` additionally marks the eight base-archive records (`ArtAnimRecord::uses_base_archive`); the parser names the byte `rate_alt`. See `ghidra/scripts/funcs/8004ad80.txt` and `ghidra/scripts/funcs/80047430.txt`.

In the port, `MonsterAnimPlayer::new` seeds `loop_budget = count << 4` and the `[+0x85, +0x86]` window from the entry head (`MonsterAnimation::entry_loop_window`). `apply_loop_window` runs the window test before the natural-end test, as the tick does: a `start == end` window parks the cursor and spends the overshoot, and a real window rewinds by the span once per whole unit. `release_loop_window` is the `+0x176` / `+0x21B` clear a cast module performs to end an authored park early.

## Positions after an action

<a id="where-an-action-leaves-its-combatants"></a>

After an action each combatant stays where the action left it; nothing returns it to its formation seat. `World::tick_battle_locomotion` therefore drives only the approach and has no walk home.

The formation as a whole moves at three points: the action seed's recentre (an Attack's target to the stage origin), the round start's recentre, and the step that bystanders take out of the attacker's lane while it walks in ([the make-way step](../battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)). Those and the separation pass keep party members apart after an exchange.

Four save states of one solo fight show this. Two read the authored formation (party `z = -800`, monster `z = +800`, 1600 apart). Two later ones read the party member at `z ~ -540` and the monster at `z ~ -250`, ~300 apart and both far off the formation.

### Body pair

`+0x3C`/`+0x40` is the actor's **body pair**: the centre of its current pose on the floor, which every outside measurement uses. It is not a seat. Across every mid-battle state in the library it sits within ~110 units of the live `+0x34`/`+0x38` pair, so it cannot be a seat the actor has walked away from. The target side of the range law `FUN_8004E2F0` and both sides of the separation pass `FUN_80050BB8` read it. Because it follows the live pair, an overlap that the separation pass resolves stays resolved, and the next attacker walks to where its target stands.

Battle setup stores the formation seat in it (`FUN_800513F0`). From then on the pose decoder `FUN_8004998C`, called per actor from the battle draw callback `FUN_80048A08`, rewrites it on every drawn frame (`0x8004A3DC..0x8004A5F8`). It sums the decoded pose's per-part translations in halfwords, divides by the part count, rotates the `(x, z)` centroid by the facing `+0x46`, scales it by the render scale `+0x72`, and adds it to the live pair:

```text
+0x3C = +0x34 + ((sin[f]*cz >> 12) + (cos[0xFFF-f]*cx >> 12)) * s >> 12
+0x40 = +0x38 + ((sin[0xFFF-f]*cx >> 12) + (cos[f]*cz >> 12)) * s >> 12
```

(`sin` = `*0x8007B81C`, `cos` = `*0x8007B7F8`; a non-zero pitch `+0x44` re-derives `z` through a longer arm, `0x8004A534..0x8004A5F8`.)

**Part count.** The count is the playing stream's own, the byte at `*(entry + 0x88)` (`lbu v1,0x0(s4)` before each `div`), so the average runs over the stream's channels only. A party clip that the port expands per assembled object carries equipment channels past them that copy their attach bone's translation, and the port leaves those out. Counted in, they would put Vahn's invoke-clip centroid at `x = 30` against the stream's `39` on keyframes 2..5, which the summon close-up's focus reads.

The melee streams take the same count: recomputed from `battle_melee_hit_spark`'s RAM, Vahn's Somersault (`+0x1D9 = 0x11`, a 15-part stream the port draws over 17 channels) at cursor `128` and Gimard's reaction (an 11-part stream) at cursor `60` both reproduce the stored body pairs to the unit, `(-24, 95)` and `(-2, 492)`.

**Undrawn bodies.** Only a drawn body gets the store, so a body behind the camera, or one a cast module hid, keeps the pair it last drew with. The decode runs inside the battle draw `FUN_80048A08` (`jal 0x8004998C` at `0x80048A84`, no branch ahead of it). The draw tick `FUN_800480D8` reaches that draw only for a body whose node colour word `+0x74` is lit or greyed (`0x800481CC`, `jal 0x80048A08` at `0x800482E0` / `0x800482F8`). The render dispatcher `FUN_8001ADA4` calls the draw tick only for a node with `+0x10 & 0xA` clear at view depth `0xA1` or deeper (`slti v0,v0,0xa1` at `0x8001AEE8`).

The range law and the separation pass read that stale pair. After Doomsday's line-up, Noa stands behind the camera where the cast left her, and the separation pass pushes evolved Cort away from her (`(+10, +10)` a pass) until his own pair, refreshed on every drawn frame, clears the window. Two bodies that are both undrawn are pushed every pass until the camera draws one.

**Cast seat moves.** A cast module that moves a seat stores the live pair alone (PROT 0965's line-up `0x801F7778..0x801F7790` and restore `0x801F7A4C..0x801F7A6C`, PROT 0930's re-seat and restore, PROT 0961's line-up, PROT 0966's row and PROT 0938's shove), so the port's moves leave the body pair for the draw too. The capture modules' live-pair writes do the same (Blazing Slash, Megaton Press, Plasma Strike, Rolling Flare, Chaos Flare and Scythe Wind, Death Game, V-Windhash, Astral Slash / Bloody Horns, Glare Divide's shake). Across every cast module image (PROT 0935..0970) the only store into a seat's `+0x3C..+0x43` is PROT 0940's split clone (`swr t2,0x3c(v1)` at `0x801F7FF0`), a seat of its own.

**Port.** `World::refresh_battle_body_pairs` makes the same store at the head of the locomotion pass, from the stream's channels of the pose the actor's clip player last produced. An actor with no clip player has a zero centroid, so its pair is its live pair. Nothing moves the live pairs between retail's draw and the next anim tick, so only the pose is one frame newer. The render scale is the allocator's `0x1000`, and the pitch arm is not taken, since no battle actor the port models carries a pitch. The port's draw makes the store under the same gates as retail's (`World::refresh_drawn_battle_body_pairs`); harness seats and the per-vsync cadence take every pair.

### Separation order

Two orderings inside a pass, and one missing test, affect where the fighters walk:

- The separation gates on the colour word `+0x04`, and the tint tween `FUN_80050120` that raises a released word from `0` runs after it (`jal 0x80051078` at `0x80047050`, `jal 0x80050120` at `0x8004712C`). A body hidden by a cast is therefore separated one pass after the cast releases it. Cort's word, zeroed by the cast's hide, still reads `0` to the separation of the `0x71` pass that clears his `+0x21C` (`0x801E526C`), so his walk starts on the `0x50` pass after it (`BattleState::separation_tint_zero`).
- The Done band's case 8 frames the pairs the SM read, one `jal` ahead of the separation, so the focus trails the walk by a pass (`World::battle_pre_separation_live`).
- The separation reads no node flag, only that colour word. A granted flee halts each monster's node (`+0x10` bit `3`) and leaves its word lit, so the running party is pushed round the monsters it leaves (`BattleState::flee_halted`).

On `--retail-steps` evolved Cort walks `(-167, 648)` to `(-117, 698)` on retail's passes, with the focus on retail's words.

### Movement during a swing

Three mechanisms move an attacker while it strikes: the clip's own root motion, a back-off when it is too close, and a snap to its reach at each clip commit.

**Root motion.** `tick_battle_locomotion` drives every playing clip's own `+0x0C` root speed (`drive_playing_root_motion`, the signed `0x80047D20..0x80047E18` term). `bltz` routes a negative speed straight to the step with no range test. A positive speed steps only while the range poll fails. The `+0x1DC` bit-3 latch blocks both. The negative speeds in the player files belong to reactions (knockdown, block, some flinches), so a struck actor slides back; there is no recovery backstep. Entry 8 carries speed `0` in every file and is the downed party member's kneel ([battle.md](../battle-actor-rendering.md#the-commits-clip-tag-ladder)); the SM's pose `8` is a camera program.

**In-range back-off.** Just ahead of that term the same tick steps an attacker back while it is inside its reach (`0x80047C3C..0x80047D1C`). It measures each actor against its own target `+0x1DD` (`jal 0x8004E2F0` at `0x80047C40`). When the range law reads in range, the command flow `ctx[+0x06]` is `0xFF`, the category `+0x1DE` is `3` (Attack) and the actor is the acting seat `ctx[+0x13]`, it steps the live pair back along the heading: `+0x38 -= (cos[f] * DAT_1F800393 * +0x21D) >> 13`, `+0x34` the same with `sin`.

The shift is two less than the root term's, so this is a speed of `4` on the same law. The forward product is floored (`sra`) and then subtracted, so a fractional step rounds toward the target; flooring a negated product would round one unit further away on every fractional axis. The back-off holds an attacker whose strikes carry it into its target at the edge of its reach for as long as the attack runs. `player_steal_skeleton_pre` captures Vahn in the strike loop with the range law reading `361` against the skeleton's `352`, just outside. Port: `World::drive_in_range_backoff`, which has a separate truncation carry (`BattleActor::backoff_carry`).

The seed state `0x0C` stores the seat to act in `ctx[+0x13]` (`0x801E2C50..0x801E2C5C`). Over states `0x00`, `0x0A` and `0x0B` the word still names the seat that acted last, so a picked attacker who is already in reach stands still while the drive finishes its seek. The port's `active_actor` moves on at the pick, so the back-off reads `BattleState::seeded_seat`. On the played `dome` recording Vahn waits at `(-17, -129)` for the four passes of `0x0A`, and enters `0x14` within reach. Grade `disassembly` and `capture`.

**Reach snap.** Every swing of a string starts with the attacker one step either side of the edge of its reach. The previous clip's root motion and the target's knockback do not change this. When the acting actor commits any clip while the SM is in the strike loop `0x1E`, the tail of the commit `FUN_8004AD80` polls the range law against the actor's target (`0x8004BF7C..0x8004C118`). Out of range, it steps the live pair forward by `trig >> 10` (four units at full scale) along the bearing to the target's body pair, turning the actor on every step, until the law reads in range. In range, it steps back the same way until it reads out of range. Both loops run at least once and neither is bounded.

A retail trace of Vahn's `0x0D` -> `0x0F` commit against Gimard steps him 60 units forward inside one frame: the range poll's return address `0x8004C05C` repeats, its metric falling `393 -> 337 -> 0` (`scripts/pcsx-redux/autorun_melee_string_trace.lua`). Port: `World::commit_reach_snap`, from the commit's camera-reset point (`World::note_active_clip_commit`). The port bounds the loops at 4096 steps and skips a target slot `>= 8`, on which retail would hang.
