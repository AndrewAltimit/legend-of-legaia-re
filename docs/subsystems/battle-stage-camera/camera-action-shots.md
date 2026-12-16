# Battle camera: action and post-strike shots

Part of [battle stage and camera](../battle-stage-camera.md): the action framing (case 6), post-strike shots (cases 7 and 8), the Done band, the per-art camera, the cast clip clock and the Battle Camera option.

## The action framing (case 6)

The action SM arms case 6 before anything else in states `0x0C`,
`0x14`..`0x19`, `0x32`, `0x37`, `0x3C`..`0x40`, `0x46` and `0x47`. Because it
is re-armed every pass, the framing chases the actor: `0x14` stages the
approach walk and `0x19` runs it, and a party member crosses most of the gap to
its target before the swing. (At the close-up depth `prescale(0x500)` = 2048 a
focus pinned to the vacated seat would frame bare ground.)

Case 6 forks on `DAT_8007BD71 == 0xFE && slot < 3`
(`0x801D5CEC..0x801D5CFC`). `DAT_8007BD71` is the **battle-end signal**
([battle-action.md](../battle-action/state-table.md#state-table)): the `0x5A` wipe scans and
the `0x66` escape teardown raise `0xFE`, SCUS `0x80056014` zeroes it at battle
init, and it reads `0xFF` for the whole of a running fight. Twelve battle save
states (five Begin/Run prompts, two mid-strike frames, three mid-approach
parks, the arts-input close-up and the tutorial open) all carry `0xFF`.

**In-fight arm (`0x801D64C4`)** - every action, party or monster, while a fight
runs. It frames the live position `actor[+0x34/+0x38]` with the focus height
left at the stage floor, on the case-table pose. The style byte `ctx[+0xD]`
selects three tweaks, and character id `4` overrides the whole translation.
Three PCSX-Redux captures parked in `ctx[7] == 0x19` with Gaza acting pin it
byte-exact: `TR (0, 1280, 5324)` from `ctx[+0x6D0] = 0xD00`, the focus trio the
negated `+0x34/+0x38` pair, the `ctx[+0xD] == 2` capture at pitch `0x80` over
`TR.y = 0x400`, and the live yaw eight units behind the counter.

**Battle-over arm (`0x801D5CFC`)** - the end-of-battle framing. It frames from
behind the actor (`yaw = 0x800 − actor[+0x46]`) at a height of
`−5 × actor[+0x3E]`, floored at `0x280`, with a quarter of the shortfall added
to the pitch so the camera tilts down instead of sinking (`0x801D6494`).
Between the base pose and that floor runs a per-character script dispatched at
`0x801D5D50` (`0x801D5DAC` / `0x801D5FC0` / `0x801D61E8` / `0x801D6440`,
rejoining at `0x801D645C`), which reads `actor[+0x1DB]` over the win-pose band
`0x11..=0x18` (bias `-0x11`, bound `8`). The port carries it behind
`ActionFraming::battle_over`, raised only by the battle-end sequence
([the victory camera](../battle-round-loop.md#the-victory-camera)). `0xFE` is not
the in-battle state; see
[re-do-not-re-walk.md](../../reference/re-do-not-re-walk/battle-presentation.md#the-case-6-party-arm-is-the-battle-over-framing).

**The yaw counter `ctx[+0x6DA]` is a per-action ladder:**

| Event | Value | Code |
|---|---|---|
| `0x00` round-begin arm | `0` | `0x801E2B40` |
| `0x0C` seed arm | `0x800` | `0x801E2CF8` |
| seed's Attack branch entering `0x14` | `0x200` | `0x801E2F20` |
| party attacker's first swing-clip commit | `(rand() % 2) × 0x800 + 0x280`, and `ctx[+0xD] = 0` | `FUN_8004E13C` `0x8004E288..0x8004E2B4` |
| every SM pass | `+= max(1, 4 × frame_step / 3)` | `0x801E29E4..0x801E2A24` |

The swing-clip re-seed is reached from the anim commit `FUN_8004AD80` at
`0x8004BE28`, gated on the clip header byte `+0x87 == 2`, the previous commit's
not being `2`, and `ctx[+0x13] < 3`. So a monster's melee is filmed from the
`0x200` base and a party member's from `0x280` or `0xA80` - a three-quarter
view with both combatants in frame - while a spell or item keeps the seed's
`0x800`. The drift is about one unit per display frame; the
`battle_melee_hit_spark` capture reads `0x298`, `0x280` plus 24 frames.

A cast module's arm is inside the switch too: its framing calls read the pass's
drifted counter (`BattleCamera::action_yaw_in_pass`), and a word it stores stands
that pass undrifted (`store_action_yaw_in_pass`). Read a drift short, the walk-in
of Koru's three casts eased its yaw two units off wherever the gap was a multiple
of `12`.

The prologue's drift runs ahead of the state switch, so a rung an arm stores
overwrites its own pass's drift: the pass that runs `0x0C` ends on `0x800`
exactly, and the next pass adds the first drift. Every enemy cast film reads
`2048` on its `0x28` frames; a rung stored on the edge into `0x0C` and drifted
after reads `2052` there. Where a framing's endpoint sits a half turn from the
live yaw, those units pick the arc. Zeto's Poisonous Bubbles opens its `0x29`
turn at yaw `1205` with the endpoint `0x800 + 2 - facing`, `0x800` away, and the
tween builder adds the full turn only past `0x800` (`build_camera_angle_tween`),
so retail turns the positive way. The `2` is the `0x28` pass's drift at step
`2`: the garmel fight's frames cost about `355` hblanks there, under the
full-party rows of [the frame step](frame-step.md), and a pass at step `3`
adds `4` and turns the camera the other way.

Port: `BattleCamera::observe_action_state` applies the state-edge rungs. It
sees the state the newest pass ran (`World::battle_camera_state`), so a store
of that pass's own arm (round begin, the seed) lands after the pass's drift
(`pending_yaw_seed`), and the Attack entry's `0x200`, which the earlier `0x0C`
pass stored, lands before it. The
swing-clip re-seed is drawn by the world at the clip commit
(`crates/engine-core/src/world/actors/battle_anim.rs`, which also zeroes
`battle_ctx.camera_variant`) and applied by
`BattleCamera::observe_swing_reseed`. Both hosts get the style byte through
`battle_cam_inputs::battle_action_framing`, which reads
`World::battle_ctx.camera_variant` into `ActionFraming::style`. The action SM
writes the byte at its seed and narrows it per category arm, per
[`ctx[+0xD]`](battle-action/inner-dispatch.md#ctx0xd---the-per-action-camera-angle-variant).

## Post-strike shots (cases 7 and 8)

**Case 7** is the only framing that orbits both combatants. Its base
(`0x801D65DC..0x801D6694`) is the case-6 pose with the focus at the midpoint of
the acting actor and its target (`actor[+0x1DD]` through the actor table
`0x801C9370`), each component `(a + b) >> 1` and negated. Then:

- the shared `ctx[+0xD]` style fork: `1` / `3` add half a turn, `2` / `3` drop
  `TR.y` to `0x400` and tilt the pitch by `0x80`;
- a **one-way** yaw unwrap at `0x801D6700`: `yaw = (yaw - 0x700) & 0xFFF`, plus
  a full turn when that lands below the live `_DAT_8007B792`, so the swing
  never takes the short arc back;
- a pull-in at `0x801D6780` (pitch levelled, `TR.y += 0x40`, `TR.z = 3z/5`),
  gated on `_DAT_800846C0 == 0` and then per seat: a party member on the art
  slot `+0x1D9 == 0x11`, a monster on `ctx[+0x243]`, the solo byte `+0x87` of
  its committed clip (`0x801D6738..0x801D6778`). The commit stores that byte
  after its pass's arm, so the pull-in opens one pass later. The latch stands
  until `FUN_801E93C8` clears it, which the strike band's tail runs on nearly
  every pass and which a monster's `+0x87` holds shut for as long as its seat
  sits on that clip (`0x801E9458..0x801E94A4`). The arm reads the latch before
  that tail runs (`jal 0x801D5854` inside the state body, the tail at
  `0x801E5F64`), so the pass whose tail drops it still frames pulled in and the
  release opens a pass later. The port's camera runs after the whole pass, so
  the SM keeps the byte its strike arm read (`BattleActionCtx::strike_arm_latch`)
  and case 7 tests that copy. Read live, a monster's two-shot let go of the
  pull-in a pass early on every strike film that pulls in: TR z `3440` on
  `chitei2_kemaro_lv2_strike`'s first `0x20` pass where retail holds `2948`, and
  Gi Delilas' `0x1E` release `3561` against `3066`. Grade `disassembly` for the
  order, `capture` for the films.

**Case 8** is the same shape aimed at the target alone: an extra `-0x100` on
the yaw base, `focus.y` forced to the stage floor, a `-0x600` unwrap, and a
focus fork that falls back to the acting actor when `actor[+0x1DD] >= 8` or the
target's node is dead (`0x801D6870`). The focus fork tests the target's node
word `+0x4` (`0x801D682C`), not its HP, so a target killed but still drawn
stays framed. Both cases read the body pair `+0x3C` / `+0x40` for X / Z (the
live `+0x36` for case 7's Y), not the live pair case 6 reads.

**Which states arm them** is `FUN_801E295C`'s own fork:

| State | Entry | Case |
|---|---|---|
| `0x1E` strike loop | `0x801E35F0` | `7` every pass (`li a1,0x7` at `0x801E36EC`) |
| `0x1F` recovery wait | `0x801E3A88` | `7`; `8` when the target's anim `+0x1D9` is its knockdown `+0x1F1` or non-zero get-up `+0x1F2` |
| `0x20` return | `0x801E54EC`, fork `0x801E5660..0x801E56C0` | as `0x1F`; also `8` when a party slot faces a target in a death clip (anim `7` / `8`) |
| `0x52` / `0xFD` | `0x801E5F74` | `8` unconditionally |

States `0x1E` and `0x1F` arm the framing before they re-face the attacker
(`jal 0x801D5854` at `0x801E36E8` / `0x801E3AC8`, the new heading stored at
`0x801E371C` / `0x801E3AFC`), so the case-7 / case-8 yaw, and the per-art
attack camera's seed in the same call, subtract the heading the pass before
stored. The port ticks its camera after the action SM, so the SM keeps that
heading as `BattleActor::strike_arm_facing` and the camera inputs read it for
the acting seat while the camera frames `0x1E` / `0x1F`
(`ropeway_party_gala_flying_knee_mid`: `camera` `.985`, `image` `.952`;
without the kept heading, `.981` and `.910`).
The pair they frame is the pass's opening one too: the strike loop's drift
(`0x801E37C0..0x801E3994`) and the separation both follow the arm, so the port takes the
pass's drift steps back off the live pair the camera reads (`BattleState::drift_nudges`,
`World::battle_pre_separation_live`). The last swing of `battle_jou_party_noa_ark_open` cuts
to a shot aimed at `z` `822`, where Noa stood, not `819`, where the drift left her.
The approach poll `0x19` has the same order: its case 6 (`jal 0x801D5854` at
`0x801E3560`) precedes the re-face (`sh v0,0x46(s3)` at `0x801E3588`) and the
range poll that stores `0x1E`. On the arrival pass the camera therefore frames
on the walk's heading, not the turn onto the target the pass then makes, and
the port keeps that heading the same way while it frames `0x19` and the
arrival's `0x1E`. `battle_nilboa_lu_delilas_strike` arms yaw `564` on counter
`564` over the walk's `2048` where the RAM holds `2080` (`camera` `1.000`,
`.992` without the kept heading), with `battle_cave01_theeder_strike` and
`battle_jou_slippery_forced_strike` (`1.000`, against `.998` / `.993`).

Put together, case 7's yaw endpoint is `ctx[+0x6DA] + 0x900 - heading`, half a
turn on for an odd style, where `heading` is what the pass before stored. PCSX-Redux
films of three party strikes read it exactly on every pass: Gala's chain on the
jou stage arms `2821` on counter `646` over a stored `129` while the pass stores
`157`, Vahn's on `3185` over `3857`, and the stored heading is the bearing from
the attacker's live pair onto the target's body pair on that pass. A strike's
re-face turns the attacker up to `28` units a pass (Gala's swing, the target
knocked back), so the endpoint moves by the counter's drift plus that turn
between two arms. Grade `capture`.

The pass on which `0x20` lets go arms nothing: it stores `0x50` (`0x801E5590`)
and jumps to the state tail at `0x801E5F64` before the fork, so the walker steps
the increments the last held pass armed, and case 8 is armed by the Done arm a
pass later. An Attack's Done band therefore opens with one un-re-armed step of
whatever the last held pass armed between the two framings.

The fork reads the target's clip inside the state arm, ahead of the pass's node
ticks, so the last held pass sees the get-up still playing and arms case 8 even
when that pass's anim tick ends it. Read after the tick, the last held
pass arms case 7, the exit pass steps case 7's increments, and the Done band's
live-target arm (a monster not animating keeps the live `TR.y` and pitch) holds
the stepped height for the rest of the band: `battle_garmel_party_vahn_hyper_elbow_mid`
stands at `TR.y 832`, `TR.z 3809` on the Done arm's pass where retail's film holds
`768` / `3440` throughout. The SM pass records the two clip tests as it leaves
the target (`BattleState::sm_ran_target_clip`), and `battle_done_band` reads them
for the seat that pass ran on, on retail's cadence. Over the arts films the Done
band's camera reads retail's to the unit, and the films read Sonic Javelin
`.881` (`.832` with the clip read after the tick), Hyper Elbow `.852` (`.820`), Lizard Tail `.909` (`.882`), Noa's
chain `.886` (`.874`). Grade `capture`: the films' target clip
and camera rows, beside the same read order the cast driver's case `0xA` shows
([the clip clock](#the-cast-drivers-clip-clock)).

That pass is also the one on which the change that ended the return happened:
the target's get-up finished, or its defeat fade reached black (the `0x20`
arm's own exit test reads the node's colour word, `0x801E5530..0x801E5544`).
The engine's camera reads the target after the pass's anim and tint ticks, so
re-arming there framed the new state a pass early: on the Flying Knee that
kills the Killer Bee, the stand-off arm for the gone node pulled the pitch from
`84` to `63` on the exit pass, where retail's film holds `84` and moves on the
Done arm's pass. The port holds the framing for that pass
(`BattleCamInputs::return_exit_pass`, `BattleCamera::observe_return_exit_pass`:
the newest pass ran `0x20` and stored `0x50`), stepping only the tween that
stands. Over the party-strike films the Done band's first pair reads `.980`
with the hold against `.668` without (Gala's Flying Knee), `.824` against `.677` (Vahn's chain) and `.729`
against `.713` (Noa's Lizard Tail). Grade `disassembly` for the exit pass, `capture`
for the films.

The Spirit / Item band's exit frames the patient. `0x3F` and `0x40` arm case 6 on the
stacked target (`lw a0,0x20(sp)` at `0x801E40D8` / `0x801E4148`), and `0x40`'s head arms
it on the pass that leaves as well: the exit stores `0x50` (`0x801E4270`) and jumps to the
state tail, so the Done band's case 6 on the caster (`lbu a0,0x2(s5)` at `0x801E5EEC`) is
armed a pass later. The port read the framed seat off the live state byte, which already
reads `0x50` on that pass, and turned to the caster a pass early: on
`ropeway_orb_pre_heal`'s recording steps the Done band's camera ran one pass ahead of
retail's from `0x50` to the band's end. `battle_cam_inputs::spirit_band_framed_slot` keeps
the patient for the pass that ran `0x40` and stored `0x50`. Grade `disassembly` + `capture`.

### An all-target item frames the group

`0x3F` and `0x40` pass the target byte through unchecked, so an all-ally or all-enemy item
hands `FUN_801D5854` a group code. The routine's guard turns case 6 on an actor `>= 8` into
case 9 (`0x801D58C8..0x801D58F0`), and case 9 sends the codes `8` and `9` to an arm of
their own (`0x801D6EF4..0x801D6F60`):

- the focus is the row's centroid off `FUN_801DCEAC`;
- TR y is `0x300` and raw TR z three times the row's extent (floored at `0x400`);
- pitch is `0x20`, yaw `0x800` less the acting seat's facing;
- the tween runs `0xE` frames, case 9's length, not case 6's `0xC`.

The port is `battle_cam_script::GroupFraming`, held to the retail code by
`the_group_framing_is_retails` in
[`battle_framing.rs`](../../../crates/retail-exec/tests/battle_framing.rs). Grade
`disassembly`, with the Healing Bloom film of
[`item.txt`](../../../scripts/ci/film-sets/item.txt) as its capture.

`player_steal_skeleton_pre` (`0x1E`) reads case 7's tween targets;
`player_steal_skeleton_banner` (`0x20`, the skeleton on its knockdown at HP
`0`) reads case 8's death re-frame at the ramp cap.

### Case 8 on a dead target

Case 8's tail from `0x801D69A8` forks on the framed target's live-HP halfword
`+0x14C`. The dead arm (`0x801D6A20`) lands three literals unconditionally at
`0x801D6AF8` - `TR.y = 0x300`, `pitch = 0x140`, `TR.z = ctx[+0x6D0]` - and
zeroes the yaw ladder beside them (`sh zero,0x4(t0)`, `t0 = ctx + 0x6D6`, so
the store is `ctx[+0x6DA]`): a death shot does not inherit the swing's orbit.
It then forks on the target's anchor height `+0x36` (`lh v0,0x36(v0)` at
`0x801D6B38`):

| target `+0x36` | Pose | `ctx[+0x270]` |
|---|---|---|
| `0` (body on the stage floor) | the three literals, unchanged | re-zeroed (`sb zero,0x270(a0)`, `0x801D6B4C`) |
| non-zero (still falling) | `TR.z = ctx[+0x6D0] - 4r`, `TR.y = 0x300 - r`, `pitch = 0x180 - (3r >> 1)` | left to ramp |

`r` is `ctx[+0x270]`, a byte ramp `FUN_801D5854`'s prologue advances beside
`ctx[+0x26E]` on every call: `8 x frame_step` per call, ceiling `0xC8`
(`0x801D5960..0x801D59B8`), no per-action reset, so a fight's second death
reads a ramp already at the cap. At the cap the re-frame is `TR.z - 0x320`,
`TR.y = 0x238`, `pitch = 0x54`: the camera drops, levels off and pushes in on
the falling body, then snaps to the flat pose the frame the body lands.

The lone-monster defeat fork above it (`ctx[+0x287]` / `ctx[+0x288]` /
`_DAT_8007BD0D` at `0x801D6AC8..0x801D6AF0`; `+0x288` is the
[defeat-fade latch](../battle-action-helpers.md#ctx0x287-is-the-scripted-fight-flag-and-0x288-is-the-lone-monster-defeat-latch))
sends a scripted fight's lone monster, dying in place, to the same stand-off
arm as a gone node.

The falling arm opens two passes after the death arm, on retail and on the
engine alike. A `--watch` on Thunder Punch's killed target
(`battle_garmel_party_gala_thunder_punch_open`) reads the death arm's
`+0x21C = 2` at `0x8004B66C` inside the knockdown's natural-end commit, the
first sink (`+0x36 = 13`, `0x800504A8`) on the next pass, since
`FUN_80050120` runs ahead of the node ticks in the frame, and the camera's first
falling pose on the pass after that, since the state arm frames ahead of the
sink. The engine's death arm, sink and re-frame land on three consecutive passes
the same way. Where a film opens the ramp a pass early the knockdown ended a pass
early: Thunder Punch's replay kept a step-`4` frame where retail's dropped to `3`
(`into` 124), its knockdown cursor ran `8` ahead, and the clip ended a pass
sooner. Slash Kick's lead is one vsync of pass phase, left by two such step-`4`
frames, and its ramp opens on the pass after the killing hit as retail's does.
Both are the frame step's cost, not the fade's order.

Port: `battle_cam_script::apply_death_reframe`, applied by
`BattleCamera::action_end_pose` whenever the post-action target reads dead; the
ramp is `battle_attack_camera::AttackCamCtx::death_ramp`, and the lone-defeat
fork is `PostActionTarget::lone_defeat`.

### Case 8 on a live target (`0x801D6BFC`)

A target still standing takes a re-aim sized by how it stands:

| Target | `TR.z` (raw) | `TR.y` | Floor |
|---|---|---|---|
| party seat, animating (`+0x1D9 != 0`) | `0x600` | `-4y` level, `-7y/2` tilted | `0x280` |
| party seat, idle | `0x600` | `height[char] - 0x140` level, `- 0xC0` tilted | `0x280` |
| monster, animating (or `_DAT_8007BD84` set) | by formation id: `0xB4` `9z/10`, `0xA2` / `0xA7` `z`, `0x1F..=0x21` `8z/10`, else `7z/10` | `-7y/2` level, `-3y` tilted | `0x300` |
| monster, idle | as above | the live camera's `TR.y` and pitch, held | - |

`y` is the target's display height `+0x3E`, `z` is `ctx[+0x6D0]`, "tilted" is a
non-zero staged pitch (the style-2/3 tweak), and a floor raises `TR.y` to
itself while adding a quarter of the shortfall to the pitch. The
`battle_melee_hit_spark` capture (a swing on a monster held on its knockdown)
reads tween target `TR.z` `prescale(0x866)` = `3440` exactly and `TR.y` within
a few units of `-7y/2`.

Port: `battle_cam_script::apply_live_target_reframe`; `recover_framing` /
`action_end_framing` are the two cases, armed by the `Recover` / `ActionEnd`
phases, and `post_strike_phase` runs the fork on `World::battle_on_knockdown` /
`battle_current_anim`.

<a id="a-modules-call-into-case-8"></a>

**A module's call into case 8.** A cast module's settle arm calls
`FUN_801D5854(ctx[+0x13], 8)` on every pass (Water Column's arm 7, `jal` at `0x801F7614`).
Each call builds the table over case 8's `0xC` display frames, `ceil(|gap| / 12)` a frame,
and the walker `FUN_8002149C` adds `increment * step` a pass: a step-`4` pass covers
`4 * ceil(gap / 12)`, not the `ceil(gap / 3)` of a glide over three passes.
`vozz_gizam_water_column` reads TR z increments `615`, `410`, `273` on gaps of `7373`, `4913`,
`3273`. The action SM's prologue drifts `ctx[+0x6DA]` ahead of the state switch that calls the
module, so the table's yaw endpoint is built on the pass's own counter (`2219` on the pass the
counter stands at `2699`). Port: `BattleCamera::arm_module_end_frame`, on the module shots'
walker and built again on the camera step, after the pass's drift. Grade `disassembly` +
`capture`.

## The Done band (`0x50..=0x52`)

The `0x50` arm seeds a tail timer `ctx[+0x6D8] = 0x3C` and leaves for `0x5A`
when the frame step drives it negative, so the per-action framing survives ~60
display frames past the strike. A non-zero `ctx[+0x15]` raises the seed to
`0x96` (150 frames) at `0x801E5F2C..0x801E5F3C`.

The framing forks on the action category, in the `0x50` arm
(`0x801E5E90..0x801E5EF4`) and identically in the `0x51` arm
(`0x801E5FC0..0x801E6018`):

| Condition | Framing |
|---|---|
| `actor[+0x1DE] == 5` (Run) | no framing call; the yaw orbit runs |
| `actor[+0x1DE] == 3` (Attack) | case `8` (`li a1,0x8`) |
| the target is a party seat whose live HP `+0x14C` is zero | case `8` |
| everything else | case `6` (`li a1,0x6`) |

The seat test reads the spill `sp+0x20`, which the prologue fills from
`lbu t2,0x1dd(s3)` (`0x801E29B0`): the **target** index, beside `s8`, the
target actor - not the acting seat `ctx[+0x13]`. A party caster whose spell
killed a monster therefore keeps case 6 on itself through the tail
(`shiny_refactor_gimard_levelup`: target slot `3` at `0` HP, step-table
endpoints case 6's; a patched-disc capture - the `shiny-seru` build also
rewrites PROT 0898 - so it illustrates the disassembly's reading rather than
grounding it). `zora_glare_petrify_post` (`ctx[7] == 0x51` after a
monster's spell) reads pitch `0`, `TR (0, 1275, 4820)` - one tween step short
of case 6's `(0, 0x500, prescale(0xC00) = 4915)` - with the focus on the
caster's own seat and the yaw `ctx[+0x6DA] − actor[+0x46]`.

The other bands, for reference: the setup band (`0x00`, `0x0A`, `0x0B`) arms
nothing and runs the orbit over the last framing; the Run band (`0x64..=0x67`) arms case `9` plus the orbit.

Port: `battle_cam_script::done_band_phase` over `DoneBandInputs`, which both
hosts fill from the acting actor; the Done band films per category and the tail
is bounded by the same `0x3C`-frame timer. Note the far framing at a collapsed
formation's `0x800` floor (`z = 3276`) is a closer shot than the in-fight arm's
`4915`. Guards: `the_done_band_owns_the_action_framing_until_end_of_action`,
`a_monster_spell_done_tail_reads_the_zora_capture` and
`a_real_turn_films_its_done_tail_and_hands_back_at_end_of_action`.

## The per-art attack camera (`FUN_801D71B8`)

`FUN_801D71B8` is an override, not part of case 6. Its only call site is
`FUN_801D5854`'s shared tail (`0x801D7180`), after whichever case has handed
its pose to the tween builder, gated on `_DAT_800846C0 != 2` and the acting
actor's `+0x1DD < 8` (`0x801D7138..0x801D7178`). It therefore overrides cases 7
and 8 as well as case 6, which matters because the strike loop, where most art
swings are filmed, is case 7. Its first test is the target's live HP
(`0x801D71E8..0x801D7208`), so a death re-frame is never overridden.

The routine seeds a **fresh** pose from the actor - pitch `0`, yaw
`−actor[+0x46]`, `TR = (0, 0x400, 0x400)` (`0x600` height for character `3`),
look-at the negated actor position - runs a per-character / per-art arm over
the second band `0x1A..=0x2D`, and calls the same tween builder again with a
much shorter duration (`1`, `3` or `6` display frames). The last call owns the
step table that frame. An art id with no arm returns without arming anything,
and the case's framing stands. Both the seed depth and the arms' folds make the
swing close-up tighter than case 6's `0x500`, ramping as `ctx[+0x26E]` climbs.

The arm offsets come from the disc table
[`battle-attack-camera-table.md`](../../formats/battle-attack-camera-table.md),
whose two columns are a per-action coin flip rather than two swing phases; that
page carries the row map, the ramp counters and the `actor[+0x1DB]` id space.

Port: `battle_attack_camera` runs the thirteen arm bodies and owns the ramp
quartet; `battle_cam_script`'s Action phase steps the live pose toward whatever
the arms produce, each frame, on the arm's own duration. Both hosts feed it the
same three per-actor channels: `actor[+0x1DB]` as `BattleActor::latched_anim`,
`actor[+0x21B]` (the clip's loop counter: the Hyper Art arms fork their shots on the
loops still to run, read off the animation player's window budget), and `actor[+0x22C][+0x68]` as the battle
animation player's cursor in retail's own sixteenths, sub-keyframe bits included
(`cursor_sixteenths`). The cast driver's case `0xA` reads the same word
([below](#the-cast-drivers-clip-clock)).

A pass that frames nothing still walks the table. The exit from `0x20` to `0x50` builds no pose,
but the walker runs every pass, so an attack shot short of its endpoint takes another step
there. The port's `step_toward_attack_pose` leaves its glide standing for that pass
(`garmel_noa_frost_breath_open`). Grade `disassembly` + `capture`.

## The cast driver's clip clock

`FUN_801DC0A0`'s case `0xA` aims its yaw at `node[+0x68] * 2 + 0x700 - facing`
(`0x801DC8B8..0x801DC8CC`) on every pass of the magic band, so the endpoint climbs
with the clip: `24` units a pass at the usual cursor step of `12`. The arm reads the
word before the pass's anim tick, so a table holds the cursor of the ring's slot `1`,
one step behind the live word. `battle_noaru_slippery_v2_poisonous_breath_mid_cast`
holds endpoint `3368` under cursor `72`, and `3368` is `60 * 2 + 0x700 - 2640`.
Rounding the cursor down to a keyframe aims up to `30` units short
(`battle_rugi_slippery_poisonous_breath_mid_cast`).

The driver's shots are re-armed like every other framing: each pass of the magic
band rebuilds the table from the live pose, and the walker adds
`ceil(gap / frames) * frame_step` a pass, clamping on the endpoint. So a six-frame
shot covers two thirds of its gap on a step-`4` pass, not all of it, and a group
shot that takes over from case `0xA` walks in over several passes.
Caruban's Fire Breath on a full party shows it: case `0xA` hands on to the group
shot `0xB` on the first hit, on step `4`, and retail's table reads yaw `26` and TR z
`825` a vsync over gaps of `156` and `4950`, the camera landing four passes later
(`battle_rugi_caruban_2_fire_breath_mid_cast`'s film). Port:
`BattleCamera`'s magic-band arm steps the shot as a `Glide::chase`; stepped as a
glide over `frames / step` passes, the step-`4` pass halved six frames to one step
and cut straight to the group shot.

## The Battle Camera option

The options screen's Battle Camera row (Close / Normal / Far, config word
`_DAT_800846C0`, [field-menu](../field-menu.md)) is not a distance. Retail reads
it in four places, each making the action shots calmer as it rises:

| Site | Close (`0`) | Normal (`1`) | Far (`2`) |
|---|---|---|---|
| action SM prologue `0x801E29D4`: `ctx[+0x6DA]` drift and the setup-band orbit | run | run | skipped |
| case 7 pull-in `0x801D6724` | allowed | - | - |
| case 8 `0x801D6958..0x801D69EC`: yaw | built | built | the live `_DAT_8007B792` |
| case 8's dead- / live-target arms | run | skipped | skipped |
| case 8 yaw at the battle-over signal | built | live `_DAT_8007B792` + `4 * step / 3` | live |
| `FUN_801D71B8` call `0x801D7138` | run | run | skipped |

Case 8 keeps its arms on Normal / Far in a scripted fight (`ctx[+0x287]`) once
the results phase word `_DAT_8007BD2C` is non-zero. A scripted fight off Close
also takes the tail at `0x801D6E84`: at the battle-over signal the shot holds
the live pitch and height over the fixed depth `0x600`.

Port: `World::toggles.battle_camera`, pushed by `engine-core::options::apply_to_world`
on both hosts and read through `BattleCamera::set_camera_option`. One part is
not carried: the skipped setup-band orbit store (the port runs one orbit for
both of retail's writers).

<a id="the-battle-frame-step-is-the-frames-own-cost"></a>
