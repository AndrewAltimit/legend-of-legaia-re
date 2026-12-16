# Battle action: the sound a melee swing makes

Part of [the battle action state machine](../battle-action.md): the swing's sound cues and which half of them the port plays.

## Melee swing sounds

<a id="the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has"></a>

The melee kernel `FUN_801EC3E4` makes one submit to the battle overlay's sound funnel: `li a0,0x10c` / `jal 0x8004fe5c` at `0x801EEBD8`. Its second argument is the **target's** actor-table index - `move a1,s1` with `s1 = s4 & 0xFF`, and `s4` is the ticked attacker's `+0x1DD` (`0x801EC450`) - and because [`FUN_8004FE5C`](port.md) switches legs on `category < 3` the two sides of a fight sound different by construction:

| Target | Leg | Result |
|---|---|---|
| Party (`category < 3`) | CD-XA voice | `0x10C` → clip `26`, channel `4` - i.e. `XA27` |
| Monster (`category >= 3`) | high leg | ring id `0x10C + 0x19C = 0x2A8`, plus the struck monster's render-node `+0x80` byte (its `monster.snd` VAB slot, `7` or `8`) into that row's `+4` category |

Two gates guard the submit. The **attacker** must be playing a plain action-table clip (`lbu v0,0x1d9(v0)` off `0x801C9370[s6]`, `+0x1D9 < 0x10`, `0x801EEB88`), so a swing out of an art-bank animation is silent. And `_DAT_8007BD84` selects between this cue and the per-character `XA30` grunt immediately above it (`FUN_8003D53C(0x1D, ch, dur)` at `0x801EEB18..0x801EEB44`, channel and duration keyed on `DAT_8007BD10[slot]`). That cell is a **pointer**, not a mode word - an effect-instance handle whose only non-zero writer on the disc is the Cort "Mystic Shield" stager (PROT 0940 file `+0xCA0` = `0x801F7678`), dereferenced and released by `FUN_8004CE2C`; every caller here is testing it for null. Census in [`audio/normal-attack.md`](../audio/normal-attack.md).

Neither site is what an ordinary swing sounds like. The whoosh, the impact and the target's knockdown ride the committed clips' own cue tracks, walked per animation frame by `FUN_800508DC` ([audio.md](../audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)); the port walks them in `World::step_actor_anim_cues`. `World::land_melee_hit` runs the kernel's two sites once per resolved hit event. The engine's compacted monster seating has to be re-based into retail's `0..=2` / `3..=7` index space first, or a monster seated at index 1 takes the party leg.

**Which half that is.** The cue site is one of the kernel's two sound emissions, and
`_DAT_8007BD84` picks which. While the word is zero the routine takes the per-character
**grunt** (`0x801EEAD0..0x801EEB44`), `FUN_8003D53C(0x1D, chan, dur)` - clip slot `0x1D` =
`XA30.XA`, a ten-channel mono bank; the seat (`s6`, `0x801EEA70` - not the `s4` seat the
`0x10C` cue uses) picks `(0, 0x26)` Vahn / `(4, 0x2E)` Noa / `(6, 0x1A)` Gala, gated on
`_DAT_8007BC20 < 2` (`0x801EEAB8`) and on a per-strike equality rather than a latch: `s7` must
be non-zero **and** equal the `s4` actor's `+0x1F3` (`0x801EEA88` / `0x801EEAA0`). `s7` is the
staged pose byte this routine commits to `+0x1DA` at `0x801EEC6C`; of the fourteen definitions
that reach the compare only `0x801EC884` loads `+0x1F3`, so the condition can fail, and the
re-read at `0x801EEB60` then skips the cue. While the word is
non-zero, `bne v0,zero,0x801EEB70` at `0x801EEAC8` jumps over the grunt into the `0x10C` cue,
gated on the attacker clip test and, inside the funnel, on no data stream read
in flight (`FUN_8003DE7C(1) == 0`, `0x8004FE9C`). The word's only dumped stores are zeros (the
battle-start sweep `FUN_80055B6C`, the round reset `FUN_8004CE2C`), so the grunt is the
unflagged leg and the `XA27` channel-4 sting is the flagged case.

**Which arm an ordinary swing takes.** The per-strike equality usually fails. `scripts/pcsx-redux/autorun_w4d_melee_grunt_gate.lua` breakpoints every `s7` definition, the gate, both emission sites and the `+0x1DA` commit. Across `party_basic_attack_vs_gobu_gobu`, `battle_gaza2_prompt` and `arts_bar_astral_sword_vahn`, four party-seat visits to `0x801EEA88` all skipped at the `+0x1F3` compare: `s7` read `0x04` / `0x02` / `0x03` / `0x03` against a defender whose `+0x1F3` read `0x06` three times and `0x00` once. The live reaching definition was `0x801EDE5C` / `0x801EDEA8` / `0x801EDE78` (`+0x1EF` / `+0x1F0`) or `0x801EE374` / `0x801EE3B4` (`+0x1F1`), never `0x801EC884`. Neither `FUN_8003D53C` nor `FUN_8004FE5C` was reached.

So `+0x1EF`, `+0x1F0`, `+0x1F1` and `+0x1F3` are four reaction-pose ids on the **defender**, and this routine commits one of them to the defender's `+0x1DA`. The `+0x1EF` / `+0x1F0` pair is picked by the mod-10 test at `0x801EDE40` over the queue byte the per-clip hit index `+0x1F4` selects; the `+0x1F3` load at `0x801EC884` sits behind `sltu s0,s1` at `0x801EC878`, with the `+0x16E & 0x400` guard-disable bit forcing `s0 = s1` first. The grunt goes out exactly when a strike commits the `+0x1F3` (block) reaction; an ordinary directional swing is silent. The `s0` / `s1` contest that opens the `+0x1F3` arm is the block roll below.

**The block roll.** The `+0x1F3` arm is a contest between the two actors, run
before any damage (`0x801EC5A8..0x801EC878`) and only when the defender has a
block entry and still stands on the accumulated total - so a defender with no
block clip draws no randomness. Each side sums SPD (`+0x164`), four fifths of
the unfolded ATK (`+0x158`) and an approach term (`ctx[+0x6D2]` / `+0x6D4`);
the attacker's sum is raised to the defender's if lower, then the attacker adds
`(rand() % s0) * table[(pb - 0x0C) % 5] / 2` with the 0898 table `0x801F64E4` =
`[6, 4, 4, 4, 2]`, and the defender `rand() % s1`. Spirit on the defender and the
attacker's art slot `0x11` scale by 3/2, status `+0x16E & 0x1000` by 8/10, the
`+0xF4` ability bits `0x80000` / `0x100000` / `0x200000` double, raise or pin a
side, and `+0x16E & 0x400` disables blocking. The defender blocks when the
attacker's total is the smaller (`sltu s0,s1`). Two overrides follow: a defender
already holding its block pose with its reaction timer running keeps blocking
(`0x801EC93C..0x801EC984`), and one mid-way through any other reaction cannot
block (`0x801ECA20..0x801ECA68`); a party attacker with ability `0x4000` cancels
the block (`0x801ECB44`). A blocked hit jumps over the whole damage body (`bne
s7,zero,0x801EE6D4` at `0x801ECB60`): no damage, no combo accumulation, no
Spirit accrual, no tint - and the attacker's anim cue cursor `+0x1F6` steps over
one cue, the impact sound a landed hit would have made. The approach terms
decide most opening strikes: state `0x14` seeds `+0x6D2` as the folded facing
difference minus `0x800` - `0` face-on, down to `-0x800` - and `addu` adds it
unsigned, so an off-axis opener usually wraps the attacker's sum past any
defender sum and cannot be blocked; `+0x6D4` grows by the frame step each tick
the attacker walks in. Both are spent by the first hit, so the rest of a chain
rolls with neither. The `+0x1F7` window is not "a reaction is playing": the anim
tick sets it every frame for every actor as "the playing clip is before its
first listed beat" (`0x80047E28..0x80047E54`), so it is shut for an idle body
and for a block clip whose list starts at `0`. The kernel reads the byte, so a
block pose a hit commits does not move the window the next hit of the same
combo sees: that waits for the next anim tick. Port: `battle_formulas::block_roll`
and `World::roll_block`, wired ahead of the damage roll in
`World::land_melee_hit`; the terms are `BattleState::attack_ramp` / `guard_ramp`
(`World::track_block_approach_terms`), the window is `Actor::battle_juggle_window`,
written by `World::tick_battle_animations` from `World::juggle_window_open`
after each cursor advance. The damage roll still reads the two terms as zero,
and the blocked branch's own apply-mode walk (`0x801EE720..0x801EE918`) is the
port's ordinary apply mode.

### Attacker facing in the strike band

<a id="the-strike-band-re-faces-the-attacker-every-pass"></a>

States `0x1E` and `0x1F` each end their framing call with the same store the
approach states make - `actor[+0x46] = (FUN_80019B28(...) + 0x800) & 0xFFF` -
but with a different first point (`0x801E36F0..0x801E371C` in the strike loop,
`0x801E3AD0..0x801E3AFC` in the recovery wait):

| States | `a0`, `a1` (the target) | `a2`, `a3` (the attacker) |
|---|---|---|
| `0x14`, `0x15`, `0x16`, `0x18`, `0x19` | live pair `+0x38`, `+0x34` | live pair `+0x38`, `+0x34` |
| `0x1E`, `0x1F` | **body pair** `+0x40`, `+0x3C` | live pair `+0x38`, `+0x34` |

The store sits ahead of the `+0x1DC` bit-1 test (`bne v1,zero` with
`sh v0,0x46(s3)` in its delay slot), so it runs on every pass, staging or
holding. An attacker therefore keeps turning onto a target its own hits and
the separation pass move, and onto the target's pose rather than its feet: a
body the knockdown clip carries sideways pulls the attacker's heading with
it. The heading matters past the swing - root motion steps along it, and
cases 7 and 8 subtract it from the yaw counter.

`player_steal_skeleton_pre` reads Vahn at `484` in `0x1E`, the bearing from
his live pair `(-195, -214)` to the skeleton's body pair `(20, 20)`.

Port: `battle_action::attack`'s `update_strike_facing`, called by the
`AttackChain` and `AttackRecovery` arms through
`BattleActionHost::actor_anchor`.

**The commit turns the defender.** The commit itself (`0x801EEC34..0x801EECBC`)
skips a zero `s7` and a Stoned defender (`+0x16E & 0x4`), stores `s7` into the
defender's `+0x1DA`, ORs `5` into its `+0x1DC`, and then stores
`FUN_80019B28(defender[+0x40], defender[+0x3C], attacker[+0x38],
attacker[+0x34]) & 0xFFF` into the defender's heading `+0x46`: the bearing from
the defender's body pair to the attacker's live pair with no half turn, the far
end of the attacker's own `+ 0x800` recompute, so the two stand face to face.
Every reaction a melee strike commits turns its defender that way, a block
included, and nothing turns it back - a struck monster keeps the heading until
its own action recomputes it, its knockback root motion steps along it, and the
post-strike framings that read the target's `+0x46` (case 8's dead-target yaw)
frame the body from it: `player_steal_skeleton_banner` reads its killed skeleton
turned onto Vahn, `rim_elm_gimard_seru_capture_after` its Gimard. Port:
`World::commit_melee_reaction`.

**The re-commit cuts the clip it replaces.** Bit 0 of the `5` sends the
defender's next anim tick (`FUN_80047430`) straight from `0x800478F4` to the cut
at `0x80047940`, past the rate advance and ahead of the natural-end test: when
the outgoing entry's `+0x76` event lock is clear and its `+0x0E` end displacement
is non-zero, the live pair steps along the heading the commit just stored by
`trig * +0x0E * frame / frames >> 12`, the share of the clip it played, and then
the staged reaction commits. So a struck body slides by the part of its block or
flinch it got through, on every hit of a string. In `jou_theeder_v3_strike` Vahn
is guarding: each of Theeder's swings re-commits his block at keyframe 6, and
his live pair steps `(-39, -134)` three times. Theeder's walk, which measures his
body pair, follows him down the stage, and the strike camera's yaw climbs with
it. Port: `World::commit_melee_reaction` stages the reaction
(`Actor::battle_reaction_stage`) and turns the defender; the defender's own
slice of the anim walk makes the cut after its advance
(`World::commit_staged_battle_reaction`). Off retail's frame cadence the
reaction installs on the hit and takes the cut one advance ahead
(`MonsterAnimPlayer::frame_after_vsyncs`).

**The reaction slides from the defender's own next tick.** The root-motion term
reads the entry the node holds once its own commits are made (`lw s3,0x4c(s5)` at
`0x80047B60`, the speed `lh v0,0xc(s3)` at `0x80047D34`), and the node walk ticks
the party seats ahead of the monsters. A monster's hit walk therefore stages its
reaction on a party seat that has already stepped this pass on the entry it held,
and the block's or flinch's backstep starts a pass later, behind the cut. A
monster struck by a party member ticks after its attacker and takes the cut and
the new entry's step on the hit's own pass. `battle_jouind_gilium_lv3_strike`
shows the first: Vahn's block reaches its natural end on the pass Gilium's fourth
swing lands, his node holds idle (`+0x1D9 = 0` with `0x0B` staged), and his live
pair moves by the block's `+0x0E` end step alone that pass, `(-1, -1)`, then
`(-4, -12)` a pass from the next. Gilium's own root motion stands behind the range
poll, so it holds one pass as well. Port: `BattleState::anim_slice_roots`, the
term each seat's slice of the anim walk left, which `drive_playing_root_motion`
steps for a seat whose clip was committed after that slice.

The heading is the slice's too. The hit walk turns its defender to face the
attacker (`0x801EEC34..0x801EECBC`), and on a party seat it does so after that
seat's root motion has stepped along the heading it held, so the turn steers the
slide from the next pass. `drive_playing_root_motion` steps every seat along the
heading its own slice left (`BattleState::anim_slice_roots`), whether or not a
clip was committed after it. On the pass Neo Grude's swing turns Vahn, retail slides
him `-7` units in x (turning ahead of the slide would make it `-8`, and every later
re-face and camera row would read off the drift). `battle_nilboa_neo_grude_strike`
reads `.9960` on `--retail-steps` with its camera on retail's every row, as do
`korb2_mage` and `tunnelb_mush_mush`.

**The turn draws from the defender's next tick as well.** The body draw does not
read the seat's heading `+0x46`. `FUN_80048A08` builds its matrix from the draw
node's own rotation trio (`addiu a0,s0,0x24` / `jal 0x80026988` at
`0x80048A44..0x80048A60`), and the node tick fills that trio from the seat's
`+0x44..+0x4B` at its tail (`lwl` / `lwr` / `swl` / `swr` at
`0x80048084..0x800480A0`, beside the position copy at `0x80048064`). A party seat
has made that copy by the time a monster's hit walk turns it, so the pass draws it
on the old heading and the turn shows a pass later, while the pose decoder's body
pair is already on the new one. `battle_deene_lapis_strike` turns Noa from `2048`
to `3847` on its first hit: retail's frame of that pass still shows her on `2048`.
A monster a party member strikes ticks after its attacker and draws the turn on
the hit's own pass. Port: `BattleState::node_yaw_hold`, which
`World::battle_draw_root` reads on both hosts; `kor_shade_strike` reads `.9974`
under it, where drawing the turn on the hit's pass read `.9942`. Grade
`disassembly` + `capture`.

**The third gate is not a character level.** `slti v0,v0,0x2` at `0x801EEAB8` reads
`_DAT_8007BC20`, which the executable itself prints as the **`xa_flag`** debug
counter - `FUN_80016B6C` loads it at `0x80016EB8` and passes it straight to the
debug printf at `0x80016EC0` whose format string is at `0x80010238` - and which
`FUN_8004DA00` zeroes on five arms. It is XA-drive state, so the gate reads "don't
open a voice clip once the streamer is past level 1", not "mute at level 2". The
capture read it as `2` in one fight and `0` in the other. The port carries the gate on
`AudioState::battle_xa_busy_frames`: `2` while a one-shot plays, `1` only between a seek
and its caller's re-zero.

The port carries both halves. `World::fire_melee_impact_cue` selects on
`MonsterAiState::flag_bd84` (the port's mirror of the word - the damage finisher's
enemy-defender halve). The grunt is gated on the strike committing the defender's
`+0x1F3` block entry, so an ordinary swing - which commits the flinch or the
knockdown - raises none; it goes out as a `(clip, channel, dur)` request on
`World::audio.battle_xa_cues`, unless a one-shot is still sounding (the drive word
`_DAT_8007BC20 < 2` at `0x801EEAB4`, held `2` for `dur` vsyncs after a clip start:
`dur * 2.5` sectors at 150/s is `dur / 60` s). The cue arm routes `0x10C` through the
shared funnel seat `World::route_battle_cue`, whose voice leg waits only on a data stream
read (`World::battle_stream_read_in_flight`), with the `0x800788B8`
duration table parsed off the user's SCUS (`legaia_game_tables::xa_cue_table`). The native
window plays the clip requests off a boot-staged `XaClipBank` (`XA27` / `XA30`
demuxed + decoded, `crate::boot::read_battle_xa_clip_bank`) through the same XA
mixing path as the arts shouts; the browser play page's `play_xa` demuxes the raw
sectors the page slices out of the visitor's own disc bytes and plays the cut clip
through `WebAudioOut::play_xa_shout`. The monster leg's `0x2A8` goes out on the SFX
ring and resolves against the battle's `bse.dat` row, keyed through the struck
monster's `monster.snd` slot, which both hosts stage per battle.

## Checked readings

<a id="three-readings-the-port-already-satisfied"></a>

Three behaviours that look like port gaps and are not (falsified-hypothesis index: [re-do-not-re-walk.md](../../reference/re-do-not-re-walk.md)):

- **The latched anim id `+0x1DB` is written on the ordinary Attack path.** Driving `town01 --battle 4` to a swing reads `+0x1DB` taking `0x01` (the approach walk), then `0x0D`, then `0x0C`, the two rolled arm swings the [no-directional-input queue](../battle-action-queue.md#the-no-directional-input-attack-queue) writes. A retail mid-swing Attack state reads the same band (`+0x1D9 = 0x0D`, `+0x1DA = 0x0C`, `+0x1DB = 0x0D`, `+0x1DE = 3`). The per-art attack camera not arming for that swing is retail behaviour: its `0x1A..=0x2D` band is reached by action-constant queue bytes (a retail state reading `+0x1DB = 0x27` runs the arts chain `0f 0e 19 27 0f 19 1f 0e 1a 2b 2b 2b`).
- **The `0x51` fade-down countdown is bounded.** `DoneCleanup` seeds `ctx[+0x6D8] = 0x3C`, `done_fade_down` decrements it, and the turn pick's side-band stage holds its floor of `0xC` until the stage drops: `76` vsyncs an action at frame step `2`, on both sides.
- **The command cursor walks in the sparring tutorial.** Stepping the live loop with Down moves it `0 -> 1 -> 2 -> 3 -> 4 -> 5 -> 0`, under the standing prompts: no 967 prompt holds the battle ([what a prompt holds](../battle-command-flow.md#what-a-prompt-holds)). `open_battle_command` runs only on a rejected resolution.
