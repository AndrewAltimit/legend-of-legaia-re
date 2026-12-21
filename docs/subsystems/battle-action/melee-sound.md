# Battle action: the sound a melee swing makes

Part of [the battle action state machine](../battle-action.md): the sounds a melee swing makes, and how the struck actor blocks, turns and slides. The reaction sections are here because the sound is gated on the same reaction byte.

## Melee swing sounds

<a id="the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has"></a>

An ordinary swing's whoosh, impact and knockdown sounds come from the cue tracks of the animation clips, walked per frame by `FUN_800508DC` ([audio.md](../audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)). The port walks them in `World::step_actor_anim_cues`. The melee kernel `FUN_801EC3E4` adds two sounds of its own, both tied to special cases: a block grunt and a Mystic Shield cue.

### Mystic Shield cue

The kernel makes one submit to the battle overlay's sound funnel: `li a0,0x10c` / `jal 0x8004fe5c` at `0x801EEBD8`. Its second argument is the target's actor-table index (`move a1,s1` with `s1 = s4 & 0xFF`, and `s4` is the ticked attacker's `+0x1DD`, `0x801EC450`). Because [`FUN_8004FE5C`](port.md) switches on `category < 3`, the two sides of a fight sound different:

| Target | Leg | Result |
|---|---|---|
| Party (`category < 3`) | CD-XA voice | `0x10C` → clip `26`, channel `4` - i.e. `XA27` |
| Monster (`category >= 3`) | high leg | ring id `0x10C + 0x19C = 0x2A8`, plus the struck monster's render-node `+0x80` byte (its `monster.snd` VAB slot, `7` or `8`) into that row's `+4` category |

Two tests come before the submit:

- The attacker must be playing a plain action-table clip (`lbu v0,0x1d9(v0)` off `0x801C9370[s6]`, `+0x1D9 < 0x10`, `0x801EEB88`), so a swing out of an art-bank animation is silent.
- `_DAT_8007BD84` must be non-zero. That cell is a pointer, not a mode word: an effect-instance handle whose only non-zero writer on the disc is the Cort "Mystic Shield" stager (PROT 0940 file `+0xCA0` = `0x801F7678`), dereferenced and released by `FUN_8004CE2C`. Every caller here tests it for null. Its only dumped stores are zeros (the battle-start sweep `FUN_80055B6C`, the round reset `FUN_8004CE2C`). Census in [`audio/normal-attack.md`](../audio/normal-attack.md).

When the word is non-zero, `bne v0,zero,0x801EEB70` at `0x801EEAC8` jumps over the grunt into the `0x10C` cue. Inside the funnel the cue also requires that no data stream read is in flight (`FUN_8003DE7C(1) == 0`, `0x8004FE9C`).

### Block grunt

While the word is zero the kernel can play the per-character grunt instead (`0x801EEAD0..0x801EEB44`, the call at `0x801EEB18..0x801EEB44`): `FUN_8003D53C(0x1D, chan, dur)`. Clip slot `0x1D` is `XA30.XA`, a ten-channel mono bank. The seat `s6` (`0x801EEA70`, not the `s4` seat the `0x10C` cue uses) picks the channel and duration through `DAT_8007BD10[slot]`: `(0, 0x26)` Vahn / `(4, 0x2E)` Noa / `(6, 0x1A)` Gala.

The grunt goes out when a strike commits the target's block reaction, so an ordinary directional swing has none. Two gates set this:

- **Reaction.** `s7` must be non-zero and equal the `s4` actor's `+0x1F3` (`0x801EEA88` / `0x801EEAA0`), tested per strike rather than latched. `s7` is the staged pose byte this routine commits to `+0x1DA` at `0x801EEC6C`. Of the fourteen definitions that reach the compare only `0x801EC884` loads `+0x1F3`, so the condition can fail, and the second read at `0x801EEB60` then skips the cue.
- **XA drive.** `_DAT_8007BC20 < 2` (`0x801EEAB8`, `slti v0,v0,0x2`), which keeps a voice clip from opening while the streamer is past level 1. It is not a character level. The executable prints the word as the **`xa_flag`** debug counter (`FUN_80016B6C` loads it at `0x80016EB8` and passes it to the debug printf at `0x80016EC0`, whose format string is at `0x80010238`), and `FUN_8004DA00` zeroes it on five arms. A capture read it as `2` in one fight and `0` in the other.

`+0x1EF`, `+0x1F0`, `+0x1F1` and `+0x1F3` are four reaction-pose ids on the defender, and the routine commits one of them to the defender's `+0x1DA`. The `+0x1EF` / `+0x1F0` pair is picked by the mod-10 test at `0x801EDE40` over the queue byte that the per-clip hit index `+0x1F4` selects. The `+0x1F3` load at `0x801EC884` sits behind `sltu s0,s1` at `0x801EC878`, with the `+0x16E & 0x400` guard-disable bit forcing `s0 = s1` first; that contest is the [block roll](#block-roll).

A probe confirms the ordinary case (`scripts/pcsx-redux/autorun_w4d_melee_grunt_gate.lua`, breakpoints on every `s7` definition, the gate, both emission sites and the `+0x1DA` commit). Across `party_basic_attack_vs_gobu_gobu`, `battle_gaza2_prompt` and `arts_bar_astral_sword_vahn`, four party-seat visits to `0x801EEA88` all skipped at the `+0x1F3` compare. `s7` read `0x04` / `0x02` / `0x03` / `0x03` against a defender whose `+0x1F3` read `0x06` three times and `0x00` once. The live reaching definition was `0x801EDE5C` / `0x801EDEA8` / `0x801EDE78` (`+0x1EF` / `+0x1F0`) or `0x801EE374` / `0x801EE3B4` (`+0x1F1`), never `0x801EC884`. Neither `FUN_8003D53C` nor `FUN_8004FE5C` was reached.

### Sounds in the port

`World::land_melee_hit` runs the kernel's two sites once per resolved hit event. The engine's compacted monster seating has to be mapped into retail's `0..=2` / `3..=7` index space first, or a monster seated at index 1 takes the party leg. `World::fire_melee_impact_cue` selects between the two on `MonsterAiState::flag_bd84`, the port's mirror of the Mystic Shield word (and the damage finisher's enemy-defender halve).

- **Grunt.** It is gated on the strike committing the defender's `+0x1F3` block entry, so a flinch or a knockdown raises none. It goes out as a `(clip, channel, dur)` request on `World::audio.battle_xa_cues`, unless a one-shot is still sounding. The drive word `_DAT_8007BC20 < 2` (`0x801EEAB4`) is held at `2` for `dur` vsyncs after a clip start, since `dur * 2.5` sectors at 150/s is `dur / 60` s. `AudioState::battle_xa_busy_frames` carries it: `2` while a one-shot plays, `1` only between a seek and its caller's reset.
- **`0x10C` cue.** `World::route_battle_cue` routes it through the shared funnel. Its voice leg is the `XA27` channel-4 sting and waits only on a data stream read (`World::battle_stream_read_in_flight`), with the `0x800788B8` duration table parsed off the user's SCUS (`legaia_game_tables::xa_cue_table`). The monster leg's `0x2A8` goes out on the SFX ring and resolves against the battle's `bse.dat` row, keyed through the struck monster's `monster.snd` slot, which both hosts stage per battle.

The native window plays the clip requests off a boot-staged `XaClipBank` (`XA27` / `XA30` demuxed and decoded, `crate::boot::read_battle_xa_clip_bank`) through the same XA mixing path as the arts shouts. On the browser play page, `play_xa` demuxes the raw sectors the page slices out of the visitor's own disc bytes and plays the cut clip through `WebAudioOut::play_xa_shout`.

## Block roll

Whether a hit is blocked is a contest between attacker and defender, run before any damage (`0x801EC5A8..0x801EC878`). The formula, its inputs and its ability modifiers are on [battle-formulas.md](../battle-formulas.md#block-roll). In short:

- It runs only when the defender has a block entry and still stands on the accumulated total, so a defender with no block clip draws no randomness.
- Each side sums SPD (`+0x164`), four fifths of the unfolded ATK (`+0x158`) and an approach term (`ctx[+0x6D2]` / `+0x6D4`). The attacker's sum is raised to the defender's if lower.
- The attacker adds `(rand() % s0) * table[(pb - 0x0C) % 5] / 2` with the 0898 table `0x801F64E4` = `[6, 4, 4, 4, 2]`, and the defender adds `rand() % s1`.
- Spirit on the defender and the attacker's art slot `0x11` scale by 3/2, and status `+0x16E & 0x1000` by 8/10. The `+0xF4` ability bits `0x80000` / `0x100000` / `0x200000` double, raise or equalise a side, and `+0x16E & 0x400` disables blocking.
- The defender blocks when the attacker's total is the smaller (`sltu s0,s1`).

Three overrides follow. A defender already holding its block pose with its reaction timer running keeps blocking (`0x801EC93C..0x801EC984`). One part-way through any other reaction cannot block (`0x801ECA20..0x801ECA68`). A party attacker with ability `0x4000` cancels the block (`0x801ECB44`).

A blocked hit jumps over the whole damage body (`bne s7,zero,0x801EE6D4` at `0x801ECB60`): no damage, no combo accumulation, no Spirit accrual and no tint. The attacker's anim cue cursor `+0x1F6` also steps over one cue, the impact sound a landed hit would have made.

**Approach terms.** State `0x14` seeds `+0x6D2` as the distance from face-on: `0` when the two face each other, `0x800` for a strike in the back, never negative ([angle and distance terms](../battle-formulas.md#angle-and-distance-terms)). It adds to the attacker's sum, so an opener from the side or back is harder to block. `+0x6D4` grows by the frame step each tick the attacker walks in and adds to the defender's sum. The first hit clears both, so the rest of a chain rolls with neither.

**Reaction window.** `+0x1F7` does not mean that a reaction is playing. The anim tick sets it every frame for every actor when the playing clip is before its first listed beat (`0x80047E28..0x80047E54`), so it is clear for an idle body and for a block clip whose list starts at `0`. A block pose committed by one hit does not change the window the next hit of the same combo sees, because the byte is only recomputed on the next anim tick.

**Port.** `battle_formulas::block_roll` and `World::roll_block`, wired ahead of the damage roll in `World::land_melee_hit`. The terms are `BattleState::attack_ramp` / `guard_ramp` (`World::track_block_approach_terms`). The window is `Actor::battle_juggle_window`, written by `World::tick_battle_animations` from `World::juggle_window_open` after each cursor advance. The damage roll reads the same two terms and the hit then clears them; a hit that the roll blocked clears them first. The blocked branch's own apply-mode walk (`0x801EE720..0x801EE918`) is the port's ordinary apply mode.

## Facing and knockback

### Attacker facing in the strike band

<a id="the-strike-band-re-faces-the-attacker-every-pass"></a>

During a melee string the attacker keeps turning to its target. States `0x1E` and `0x1F` each end their framing call with the same store the approach states make, `actor[+0x46] = (FUN_80019B28(...) + 0x800) & 0xFFF`, with a different first point (`0x801E36F0..0x801E371C` in the strike loop, `0x801E3AD0..0x801E3AFC` in the recovery wait):

| States | `a0`, `a1` (the target) | `a2`, `a3` (the attacker) |
|---|---|---|
| `0x14`, `0x15`, `0x16`, `0x18`, `0x19` | live pair `+0x38`, `+0x34` | live pair `+0x38`, `+0x34` |
| `0x1E`, `0x1F` | **body pair** `+0x40`, `+0x3C` | live pair `+0x38`, `+0x34` |

The store sits ahead of the `+0x1DC` bit-1 test (`bne v1,zero` with `sh v0,0x46(s3)` in its delay slot), so it runs on every pass, whether the pass stages a swing or holds. The attacker follows the target's pose rather than its feet: a body that the knockdown clip carries sideways turns the attacker with it. The heading also affects the root motion, which steps along it, and camera cases 7 and 8, which subtract it from the yaw counter.

For example, `player_steal_skeleton_pre` reads Vahn at `484` in `0x1E`, the bearing from his live pair `(-195, -214)` to the skeleton's body pair `(20, 20)`.

Port: `battle_action::attack`'s `update_strike_facing`, called by the
`AttackChain` and `AttackRecovery` arms through
`BattleActionHost::actor_anchor`.

### Turn of the defender

Every reaction a melee strike commits, a block included, turns the defender to face the attacker, and nothing turns it back until its own next action. The commit (`0x801EEC34..0x801EECBC`) skips a zero `s7` and a Stoned defender (`+0x16E & 0x4`). It stores `s7` into the defender's `+0x1DA`, ORs `5` into its `+0x1DC`, and stores `FUN_80019B28(defender[+0x40], defender[+0x3C], attacker[+0x38], attacker[+0x34]) & 0xFFF` into the defender's heading `+0x46`. That is the bearing from the defender's body pair to the attacker's live pair with no half turn, the opposite end of the attacker's own `+ 0x800` store, so the two face each other.

The defender's knockback root motion steps along the new heading, and the post-strike framings that read the target's `+0x46` (case 8's dead-target yaw) frame the body from it. `player_steal_skeleton_banner` shows its killed skeleton turned toward Vahn, and `rim_elm_gimard_seru_capture_after` its Gimard. Port: `World::commit_melee_reaction`.

### Slide of an interrupted reaction

A hit that interrupts a defender's block or flinch moves the body by the share of that clip it had played. Bit 0 of the `5` sends the defender's next anim tick (`FUN_80047430`) straight from `0x800478F4` to the cut at `0x80047940`, past the rate advance and ahead of the natural-end test. When the outgoing entry's `+0x76` event lock is clear and its `+0x0E` end displacement is non-zero, the live pair steps along the heading the commit has just stored by `trig * +0x0E * frame / frames >> 12`. The staged reaction then commits.

The cut reads the cursor the pass has just advanced, ahead of the natural-end test, so a hit that lands as the flinch crosses its last frame steps the body by more than the whole `+0x0E`: Iota's 23-frame flinch, cut at cursor frame `24`, moves it `24 / 23` of the displacement (`deene_party_gala_2143_vs_153_129`, target `(37, 181)` to `(79, 318)`). The natural end's own step is not taken as well. Port: `World::reaction_cuts_ahead_of_end`. Grade `disassembly` + `capture`.

In `jou_theeder_v3_strike`, Vahn is guarding, and each of Theeder's swings restarts his block at keyframe 6 and steps his live pair `(-39, -134)`, three times. Theeder's walk, which measures Vahn's body pair, follows him down the stage, and the strike camera's yaw climbs with it.

Port: `World::commit_melee_reaction` stages the reaction (`Actor::battle_reaction_stage`) and turns the defender. The defender's own slice of the anim walk makes the cut after its advance (`World::commit_staged_battle_reaction`). Off retail's frame cadence the reaction installs on the hit and takes the cut one advance ahead (`MonsterAnimPlayer::frame_after_vsyncs`).

### Seat order within a pass

A party member's reaction starts to move and turn one pass after the hit, and a monster's on the hit's own pass. The node walk ticks the party seats ahead of the monsters. A monster's hit walk therefore stages its reaction on a party seat that has already stepped this pass, while a monster struck by a party member ticks after its attacker. Three things follow from that order:

- **Backstep.** The root-motion term reads the entry the node holds once its own commits are made (`lw s3,0x4c(s5)` at `0x80047B60`, the speed `lh v0,0xc(s3)` at `0x80047D34`). On a party seat, the block's or flinch's backstep therefore starts a pass later, behind the cut. Port: `BattleState::anim_slice_roots`, the term each seat's slice of the anim walk left, which `drive_playing_root_motion` steps for a seat whose clip was committed after that slice.
- **Heading of the slide.** The hit walk turns a party seat (`0x801EEC34..0x801EECBC`) after that seat's root motion has stepped along the heading it held, so the turn steers the slide from the next pass. `drive_playing_root_motion` steps every seat along the heading its own slice left (`BattleState::anim_slice_roots`), whether or not a clip was committed after it.
- **Drawn heading.** The body draw does not read the seat's heading `+0x46`. `FUN_80048A08` builds its matrix from the draw node's own rotation trio (`addiu a0,s0,0x24` / `jal 0x80026988` at `0x80048A44..0x80048A60`), and the node tick fills that trio from the seat's `+0x44..+0x4B` at its tail (`lwl` / `lwr` / `swl` / `swr` at `0x80048084..0x800480A0`, beside the position copy at `0x80048064`). A party seat has made that copy before a monster's hit walk turns it. The pass therefore draws it on the old heading, while the pose decoder's body pair is already on the new one. Port: `BattleState::node_yaw_hold`, which `World::battle_draw_root` reads on both hosts. Grade `disassembly` + `capture`.
- **A flight's turn.** The homing flight's hit arm turns its victim from the draw tick, behind every node tick, and takes the same hold ([hit-arm details](../battle-action-helpers.md)).

The recordings behind this are in the [case notes](#case-notes).

## Case notes

- **Backstep, `battle_jouind_gilium_lv3_strike`.** Vahn's block reaches its natural end on the pass Gilium's fourth swing lands, and his node holds idle (`+0x1D9 = 0` with `0x0B` staged). His live pair moves by the block's `+0x0E` end step alone that pass, `(-1, -1)`, then `(-4, -12)` a pass from the next. Gilium's own root motion is gated on the range poll, so it holds one pass as well.
- **Heading, `battle_nilboa_neo_grude_strike`.** On the pass Neo Grude's swing turns Vahn, retail slides him `-7` units in x. Turning ahead of the slide would make it `-8`, and every later facing and camera row would read off the drift. The state reads `.9960` on `--retail-steps` with its camera on retail's every row, as do `korb2_mage` and `tunnelb_mush_mush`.
- **Drawn heading, `battle_deene_lapis_strike`.** Noa turns from `2048` to `3847` on the first hit, and retail's frame of that pass still shows her on `2048`. `kor_shade_strike` reads `.9974` with the port's hold, where drawing the turn on the hit's pass read `.9942`.


## Checked readings

<a id="three-readings-the-port-already-satisfied"></a>

Three behaviours look like port gaps and match retail (falsified-hypothesis index: [re-do-not-re-walk.md](../../reference/re-do-not-re-walk.md)):

- **Latched anim id `+0x1DB`.** It is written on the ordinary Attack path. Driving `town01 --battle 4` to a swing reads `+0x1DB` taking `0x01` (the approach walk), then `0x0D`, then `0x0C`, the two rolled arm swings the [no-directional-input queue](../battle-action-queue.md#the-no-directional-input-attack-queue) writes. A retail mid-swing Attack state reads the same band (`+0x1D9 = 0x0D`, `+0x1DA = 0x0C`, `+0x1DB = 0x0D`, `+0x1DE = 3`). The per-art attack camera does not start for that swing in retail either: its `0x1A..=0x2D` band is reached by action-constant queue bytes (a retail state reading `+0x1DB = 0x27` runs the arts chain `0f 0e 19 27 0f 19 1f 0e 1a 2b 2b 2b`).
- **`0x51` fade-down countdown.** It is bounded. `DoneCleanup` seeds `ctx[+0x6D8] = 0x3C`, `done_fade_down` decrements it, and the turn pick's side-band stage holds its floor of `0xC` until the stage drops: `76` vsyncs an action at frame step `2`, on both sides.
- **Command cursor in the sparring tutorial.** It moves. Stepping the live loop with Down moves it `0 -> 1 -> 2 -> 3 -> 4 -> 5 -> 0` under the standing prompts, because no 967 prompt holds the battle ([what a prompt holds](../battle-command-flow.md#what-a-prompt-holds)). `open_battle_command` runs only on a rejected resolution.
