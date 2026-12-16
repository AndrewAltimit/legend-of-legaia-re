# Cast modules: trampoline-arm and phase-chain bodies

Part of [cast modules](../cast-module.md): the fourteen trampoline-arm bodies and fourteen phase-chain bodies.

## Fourteen trampoline-arm bodies

<a id="the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies"></a>
<a id="the-fourteen-trampoline-arms-that-are-unported-tick-bodies"></a>

Ported as `cast_arm_ticks`, keyed on `(entry, body)`. Per-arm behaviour rows
are on [`functions/battle.md`](../../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966).

| Body | Owner | Action id | Size | Damage wrapper |
|---|---|---|---|---|
| `0x801F7240` | 940 `cast_glare_divide` | `0xAC` | 1656 B | none |
| `0x801F78B8` | 940 `cast_glare_divide` | `0x50` / `0xAE` | 2416 B | none |
| `0x801F730C` | 941 `cast_steal` | `0x51` | 2604 B | none |
| `0x801F6A04` | 941 `cast_steal` | `0xB9` | 2312 B | one |
| `0x801F6EF4` | 943 `cast_curse` | `0x40` | 1840 B | none |
| `0x801F6A04` | 943 `cast_curse` | `0xB5` | 1264 B | none |
| `0x801F6A04` | 944 `cast_guilty_cross` | `0x37` | 2668 B | one |
| `0x801F7470` | 944 `cast_guilty_cross` | `0x53` | 2636 B | none |
| `0x801F79F8` | 950 `cast_rolling_flare` | `0x5A` | 1944 B | one |
| `0x801F6A24` | 950 `cast_rolling_flare` | `0xAB` | 4052 B | one |
| `0x801F7298` | 956 `cast_water_hazard` | `0x71` | 2996 B | two |
| `0x801F7AE4` | 962 `cast_blade_breath` | `0xA2` | 1436 B | one |
| `0x801F74A0` | 962 `cast_blade_breath` | `0xA3` | 1604 B | one |
| `0x801F6D54` | 962 `cast_blade_breath` | `0xA4` | 1868 B | one |

Notes on individual arms:

- **PROT 0941 `0x51` (enemy Steal), records.** It seats none. Its caster walks into
  reach on arm 1 (halving `ctx[+0x6D0]` from arm 0 until the steal), turns its
  back, and each of arms 1 and 2 rings a voice through `FUN_8004FE5C` by the
  caster's monster id. Arm 0 is one pass: it stages the walk entry
  (`FUN_80050E2C(table, 1, count)` at `0x801F7564`) and bumps the phase
  (`0x801F7578..0x801F7584`), so the walk runs on phase `1`, where arm 1 turns
  the caster onto the victim and holds while `FUN_8004E2F0` reads non-zero
  (`0x801F75EC`). The band runs no approach leg ahead of it
  (`capture_module_walks`): a leg held the module on phase `0` for the whole
  walk and left arm 1 a two-tick pass, which paired every walk frame against
  one engine tick and missed both voice cues by up to 51 ticks.
- **Steal, framing order.** The framing comes ahead of the turns. Each of arms 0 to 3 calls case 6
  before it stores the caster's facing (arm 1: `jal 0x801D5854` at `0x801F75A8`,
  the turn's `sh` at `0x801F75D0`; arm 0 `0x801F7450` / `0x801F7478`, arm 2
  `0x801F7B54` / `0x801F7B78`), so retail's one call a pass frames the heading
  the pass before left. The port's module runs each display tick of a pass and
  its later ticks found the heading the first had turned; the walk-in's yaw
  endpoint read a unit over, its `ceil(gap / 12)` step `144` where retail steps
  `147`, and the whole frame sat three yaw units off for twenty vsyncs. The
  follow frames the seat the pass's opening tick saw
  (`CaptureCamArm::follow_ahead_of_writes`). The `0xFF` arm returns `0` and
  frames nothing (`0x801F7D00`), so the pass that leaves the module walks the
  tween arm 3 built. On retail's steps and words `retona_hells_rat_steal` reads
  `.985` (`.933` before) and `jou_kemaro_v3_steal` `.986` (`.959`), each camera
  on retail's pose to the unit.
- **Steal, framing style.** Arm 2 stores `ctx[+0xD] = 0` ahead of its
  case 6 on every pass (`0x801F7B44`) and the `1` back after it on its pass
  (`0x801F7BF8`), so the hold frames tight behind the thief on style `0`. No
  arm clears the style at exit (the module's `0xB9` body does, `0x801F72CC`),
  so the Done band's case 6 frames on style `1`, half a turn round
  (`capture_exit_clears_style` keys on the action).
- **Steal, arrival.** On arrival arm 1 turns the caster to
  `FUN_80019B28(victim, caster)`, its back to the victim, and steps it along
  that heading by its playing clip's stride (`*(+0x22C)+0x4C` entry `+0xC`, the
  entry the root-motion term `FUN_80047430` reads) x the frame step x `+0x21D`,
  `>> 15` per axis, until the range poll reads it out of reach - a step, then
  the poll, in one pass (`0x801F7620..0x801F76E4`; `World::steal_back_off`).
  Both ends of that heading are live pairs (`+0x34` / `+0x38`, `0x801F75F4..0x801F7600`), not
  the victim's body pair: `retona_hells_rat_steal`'s rat backs off on `737`, to `(466, -836)`.
- **Steal, depth.** It is halved before arm 0 frames. The halving store (`0x801F7434`) sits
  ahead of arm 0's case 6 (`jal 0x801D5854` at `0x801F7450`), so the walk's first table already
  heads for the halved depth (TR z `4792`, `4189`, `3736` toward `2380`), and arm 1's way out
  doubles it back after its own case 6 (`0x801F7B24`). Each case 6 call builds the table on the
  walker's per-frame increments, as [a module's case 8](../battle-stage-camera/camera-action-shots.md#a-modules-call-into-case-8)
  does. On `--retail-steps` the film reads `.9962` against `.9773`. Grade `disassembly` + `capture`.
- **Steal, damage.** It reaches no damage wrapper. Its ten
  distinct `jal` targets are `0x80019B28`, `0x8003CA78`, `0x8003CAC4`,
  `0x80042310`, `0x8004E2F0`, `0x8004FE5C`, `0x80050E2C`, `0x80056798`,
  `0x801D5854` and `0x801D8DE8`. The outcome is an inventory consume
  (`FUN_80042310`) or a roll against the static steal table
  ([`functions/cast-modules.md`](../../reference/functions/cast-modules.md)).
  The module's wrapper belongs to its `0xB9` body.
- **PROT 0943's `0xB5` body (Lapis Wave) zeroes every party seat's current
  and maximum MP and sits at `0x801F6A04`.**
  `0x801F69D8` there is the head table: eleven words holding two stacked
  five-arm tables (the `0xB5` body's at `0x801F69D8`, the `0x40` body's at
  `0x801F69F0`, one zero word between), with the first prologue at file
  `+0x2C`.
- **PROT 0940's `0x50` / `0xAE` body is the only routine in the band that
  allocates a battle seat** (the Glare split's clone, seated at
  `3 + ctx[+1]`, bounded `ctx[+1] < 5`). The clone takes the caster's HP
  (`0x801F8090`) before `0xAE` throws its one `rand()` (`0x801F8134`; `0x50`
  draws none), so when the coin weakens the caster the clone stands at full HP.
- **PROT 0956's Water Hazard draws seat by seat**: the `0xD0` wrapper, then the
  1-in-8 Venom `rand()` (`0x801F78D0`, `0x801F797C`), before the next seat. A
  target code that names a single monster seat still sweeps the whole monster
  row (`0x801F79D0..0x801F7B6C`), the caster's seat skipped.
- **PROT 0964's Element Change draws on demand**: one `rand() % 3`, re-drawn
  only while it equals the last roll `0x801C8FE4` (`0x801F89F0`, `0x801F8A3C`).
- **PROT 0940's `0xAC` is Cort's Mystic Shield.** It blanks
  `actor_table[3]`'s reaction-clip run through a reassigned `s0`, and stores
  the handle of the effect it spawns into `_DAT_8007BD84` (`0x801F7678`), the
  word's only non-zero writer. While the handle is non-null the damage
  finisher halves every hit on an enemy defender (`FUN_801DDB30`,
  `0x801DDB98..0x801DDBC8`), and the `0xB4` pick's Evil Seru Magic arm, which
  tests the word for null, stays shut. The shield breaks in the per-frame
  actor pass `FUN_8004CE2C` (`0x8004D534..0x8004D668`): with the first
  formation id `0x8007BD0C` at `0xB4`, once the first monster seat's HP falls
  to half its maximum, the pass restores the reaction run
  (`+0x1EF..+0x1F2 = 3, 2, 4, 5`), retires the effect, fires cue `0x10D` and
  clears the word. Engine: `MonsterAiState::flag_bd84`,
  `World::raise_mystic_shield`, `World::tick_mystic_shield`. It is the one
  module effect retail keeps alive across actions
  ([the Mystic Shield effect](camera.md#the-mystic-shield-effect)). The blanked reaction
  run has a second consequence: Mushura (PROT 0915, lockout load `0x801F7870`)
  and Theeder (PROT 0904, `0x801F7CF0`) use `+0x1D9 == 0` as their only re-hit
  lockout, a hit stages clip `0`, and the lockout never engages. Captured on a
  forced `0xB4` fight with injected casts: Mushura's run-over hits on every
  contact tick (28 against 4 unshielded) and Theeder hits at both centre
  crossings (2 against 1); restoring the run to `3, 2, 4, 5` with the handle
  still set returns both counts to normal. Mule (PROT 0929) tests the handle at
  `0x801F7E34` in front of its roll.
- **`0x40` (Curse) and `0x53` (Curse All) are cast by the AI switch, not by a
  record.** No monster record's `+0x21..+0x23` magic slots name them; the AI
  picker's per-id switch queues Curse for Skull Knight (`0x0E`) and Curse All
  for Dead Bone (`0x0F`) ([`spell-table.md`](../../formats/spell-table.md); both
  halves are disc-gated assertions in
  `crates/engine-cast/tests/cast_arm_retail_gating.rs`).
  `battle_kor_dead_bone_curse_all_mid_cast` is a retail Curse All. Arm 0 of
  both stages clip `0x0B` on the caster (`sb 0x0B, 0x1DA(s1)` at
  `0x801F6FBC`; Curse All's at `0x801F758C`), which only a monster record
  with twelve or more spell entries can resolve; both casters carry twelve
  (see [measured arm timing](timing.md#clip-index-overrun)).

## Fourteen phase-chain bodies

<a id="the-fourteen-phase-chain-bodies"></a>

Seven sit behind a trampoline arm: PROT 0942 `0xAA`, 0956 `0x75`, 0959
`0x7A`, 0960 `0xA6` (Neo Star Slash), 0961 `0xA1` / `0xB4`, 0963 `0xB3` and
0964 `0xB0..=0xB2`. Seven are called directly: PROT 0919 (Spoon), 0935, 0936,
0937, 0939, 0947 and 0948. Each is the band's skeleton and nothing more: a
head over the phase, arms that stage clips and set `+0x21D` rates and
`ctx[+0x278]`, one exit per arm, and at most one damage site per arm. The port
is therefore data. `cast_module_ticks::chain_bodies` holds one descriptor per
body, with every arm's landing VA and every stage, rate and wrapper site;
`run_chain_body` interprets them. The disc-gated
`crates/engine-cast/tests/cast_chain_bodies_real.rs` re-derives each descriptor
from the owning image.

Four need more than a descriptor:

- **PROT 0964** branches three ways inside the body. Its three ids run the same
  code, and nothing in it reads `+0x1DF`. Arm 1 picks one of three six-arm
  variants (phases `2..`, `0x32..`, `0x64..`) from `0x801C8FE4`, which holds
  the roll the module's own `0xAF` Element Change body last accepted.
- **PROT 0956 `0x75`** takes the victim's turn. After its hit it sets
  `+0x16E |= 0x400` on a live victim and runs the turn-steal idiom
  (`0x801F6FC4..0x801F70A8`). The record immunity bits
  (`+0x6BC & 0x18000000`) that spare a victim are not visible to the port.
- **PROT 0961's arm 2** draws a `rand()` word whose result is not used. Every pass, ahead of its countdown test,
  it draws one `rand()` into the cut's roll (`0x801F6ED8`) and the passing cut stores
  `0` over it (`0x801F7074`); only the stream moves. The port draws it once a battle
  frame (`capture_arm_pass_rands`). Final Crisis (`0xB4`) reads `.738` against `.704`
  with it.
- **PROT 0961 is two casts.** In formation `0xB5` (the evolved Cort) it rolls
  `FUN_801DD4B0(0x880)` per party seat. In any other formation (the one other
  caster is Koru, whose round-4 finisher is `0xA1`) arm 3 keeps the `9999` it
  loaded in the `bne` delay slot (`0x801F739C`), calls no wrapper and draws no
  RNG, so every party seat goes to zero. Arm 5 then finds no one standing and
  raises the party-wipe end itself (signal `0xFE`, cause `5`), the same end
  the action SM's `0x5A` gate raises. The port lands both through the fold
  (`World::dead_end_crisis_wipes`).
- **PROT 0961's party wipe** stops the fallen members' animation. Arm 5's count (`0x801F75B0..0x801F7618`)
  takes a seat with HP, or, in formation `0xB5` only, a fallen seat whose
  character record has bit `0x80` of its `+0xF8` word. With none, it stores rate
  `0` on actor rows `0..3` (`0x801F76E4..0x801F770C`) and raises the end
  (`0x801F7734..0x801F7740`), so the frame driver runs the results sequencer from the
  next frame and arm 6 never ticks. The seats the hit felled hold the fall they
  committed: a mednafen run from `cort_evolved_final_crisis_mid_cast` commits Vahn's
  and Gala's clip `7` and keys none of its cues in the `490` vsyncs it holds, and the
  phase stays `6`. The port raises the end on the arm's last pass with the same
  freeze (`World::dead_end_crisis_party_standing`); run through arm 6, the Done band and the `0x5A` scan, the fallen would play their falls and sound their cues. The `0xB5` branch also turns the evolved Cort's after-images off: arm 2's
  pass zeroes his ring ids (`0x801F7018..0x801F7028`) and the solo byte `+0x87`
  of clip `6` in his record (`0x801C9348[0]`, `lw v0,0x64(v0)`, `sb zero,0x87(v0)`
  at `0x801F7044`), and the `0xFF` arm stores `1` back (`0x801F786C`)
  (`CaptureCamArm::caster_clip_solo`).
- **PROT 0919 heals.** It writes `+0x14C` directly, with no wrapper.

The hit on every chain body is the fold's; the descriptor records the site
without applying it. Two runner rules:

1. **Caster stages.** A body with a `CAPTURE_CASTER_STAGES` row has its
   caster clips staged by the band - ahead of its arms, or on the pass of the
   arm the row places them in (PROT 0961's arm 1) - so the runner does not
   stage those literals again.
2. **Rates.** A `+0x21D` store on the caster or the views' victim is carried only
   when the body itself returns the actor to rate `8`. PROT 0942's `0xAA`, 0960's
   `0xA6`, 0961 and 0963 leave their caster slowed or frozen and rely on a reset
   outside the module. A rate on the seats a hit strikes (`ChainArm::hit_rate`) and
   an arm's per-pass party-row store (`party_rate_sweep`) are carried: they pace the
   reactions, and the Done tail's `FUN_801E93C8` puts them back. A store past a
   sweep's skip label lands on every party seat (`ChainArm::row_rate`, PROT 0963's
   arm `0x0E`), and Earthquake's `0xFF` arm restores `8` on every living seat of the
   actor table's first seven rows, monsters included (`live_seat_rate_sweep`).

### Arm gates

Every capture-class chain body opens its arms on the countdown
shape, and its table sits in `cast_module_camera::capture_countdown`, keyed
`(entry, body)` behind a trampoline and the entry alone otherwise. The drain
is the product on every body but PROT 0963, which drains the bare step and
re-arms literals. Four arms do not fit one word:

- PROT 0956's `0x75` arm 3 leaves on a ramp
  (`0x801F86A8 += (scalar * step) << 2`) reaching `0x1000` long before its
  countdown would; the row runs the arm at the ramp's rate.
- PROT 0937's arm 7 paces its four hits on a second word that arm 6 zeroes;
  the row carries that cadence on the main word, and the director names each
  hit as it lands ([split casts](#split-casts)). Arm 6 also re-arms the main
  word `scalar << 7` as it leaves (`0x801F7550..0x801F7564`), and arm 7 tests
  the hit count as the pass opens (`0x801F7588`), ahead of the drain that lands
  the pass's hit: at a frame step above 1 the cut onto the victim waits for the
  pass after the first hit (`ModuleCamState::pass_latch`).
- PROT 0936's arm 4 holds on its own tick counter reaching `6` while it
  drains the word untested; the row passes it at once and carries the six
  drains forward.
- PROT 0935's arms 1 and 3 hold on the caster's `+0x21B` and on its model's
  `+0x68`, which no table carries; the rows keep only their seeds.

**Slime Divide's camera** (`slime_divide_camera`, PROT 0940 `0x801F78B8`): arm 0 cuts to the caster over `0xC` frames at `TR (0, 0x300, 0x600)` (`0xAE`: `(0, 0x400, 0x800)`), and arm 1, once its gate passes, lifts to pitch `0x100` at TR z `0x1000` over `0x100`. Arms 2 and 3 frame nothing.

**Slime Divide's shake and split point** (`slime_divide_shake`) ride the same countdown. Arm 0 saves the caster's ground pair into the module words `0x801F865C` / `0x801F8660`, and arm 1's exit zeroes the counter `0x801F8650`.

Each pass of arm 2 stands the caster off that point by `axis * (0x200 - word) >> 12` along its side axis (the cosine view at `0xFFF - facing`, the sine base at `0x1000 - facing`), on the side the counter's parity names, then bumps the counter. The passing pass pushes the point by `axis / 8` and the body seats the clone there (the spawn-node builder at `0x801F7F44`). The clone's node wears the caster's heading, and its colour word is stamped `0x3FCFF3FC`, full white, which eases back to neutral. The caster stays where its last shake left it, so the two halves stand about a thousand units apart across the old seat.

The passing pass makes one shake step, on the counter as it stands, and pushes the point on the
counter that step bumped, so the caster and the clone always land on opposite sides. The port steps
the shake on the tick that opens a battle frame; stepped again on the tick the word runs out, inside
a frame already stepped, the caster crosses back and stands on its clone
(`battle_map01_green_slime_divide_mid_cast` and `battle_deroa_jette_clone_mid_cast` both read the
acting seat about `1025` units off through arm 3).

Which side each half takes is the parity of the passes the arm ran, and the word drains by twice the
frame step a pass, so the side follows the frame steps: on `--retail-steps` both films land retail's
way (`.990` and `.979`, against `.962` each stepped twice), and on the engine's own steps Divide does (`.972` against
`.955`) while Clone runs one pass more than retail and lands mirrored (`.949` against `.961`), which is
[the frame step's thread](../../reference/open-rev-eng-threads.md). Grade `disassembly` + `capture`.

Evidence: `battle_map01_green_slime_divide_mid_cast` played forward in PCSX-Redux. The caster faces `0x800` on `(26, -178)` and rocks out to `-485` by the passing pass. The point moves to `537`, where the clone (pool slot 6) is seated, and the two separate a few units more on the next frame. Arm 1's flag `10` eases the caster toward white from its neutral colour word. In the port the engine's resting word is `0`, which reads as a blacked-out body under a raised flag, so the host seeds the neutral word when the flag goes up.

**Spore Gas's camera** (`spore_gas_camera`): arm 0 eases in over `0x80` frames (pitch `-0x20`, `TR (0, 0x600, 0x800)`), arm 1 lifts to pitch `0x200` over `0x50`, arm 2 drops to `-0x40` over `0x40`, and arm 3 hides the caster, shows the victim turned on it, and cuts to it at `TR (0, 0x500, 0x400)`. Arm 4 adds `step * scalar` to the TR z global `0x800840C0` every pass ahead of its gate (`0x801F6FD0..0x801F7014`), so the shot pulls back through the hits. The finishing arm shows the caster again.

**Spore Gas's cloud** is arm 1's: on the gate the arm hides the victim and seats nine
records `0x190` ahead of the caster at height `-0x1C2` (`0x801F6C60..0x801F6E24`), stepping
one stack yaw between calls. Each of arm 4's hits adds a camera-locked burst (`0x801F74BC` at
`(0, 0, 0x100)`, `0x801F70C8`): a `128`-square draw-kind-4 sprite (`+0x52 = 0x780`, colour word
`0xC9000000`) stepping a `32`-texel flipbook and drifting `-32` in `z` toward the lens. It is the
purple cloud the victim stands in through the knockdown; the call is the hit's own, made in the
same pass after `FUN_801DD4B0(0x60)` (`0x801F70E0`) whenever the victim is up and not Stoned.

The port seats each burst on the tick its hit lands (`module_debris_with_hit`), not on the pass's
opening tick, which is where a held arm's per-tick calls are seated. On retail's steps the fourth hit
lands mid-pass, and seated by the opening-tick rule it was dropped: a `--retail-parts` recording of
`rugi_berserker_2_pre_spore_gas` holds four bursts through vsyncs `588..635` where the port held
three, and the frames there read `.70` with the cloud gone. Seated with the hit, the film reads
`.9996` against `.9918` on `--retail-steps` (min `.991` against `.695`); the plain seat, whose fourth
hit already landed on an opening tick, and `teien_berserker_pre_spore_gas` on both seats do not move.
Grade `disassembly` (the call) + `capture` (the parts table).

<a id="split-casts"></a>

### Casts with four hits

Two enemy bodies cut one cast into four wrapper hits on one victim, each
rolled for real and cut to a share, and the band lands each hit itself through one path
(`SplitHits`, `World::land_split_hit`); the fold owes the cast nothing. A hit rolls the
body's site, pushes its share as the popup (`FUN_801F44A0` ahead of the clamp), clamps, writes
HP and the bar, stages its reaction with `+0x1DC = 1` and turns the victim onto the caster; a
victim already down or Stoned takes nothing.

| Body | Site | Share | Clamp | Reactions | Pacing |
|---|---|---|---|---|---|
| 0937 `0x4C` Hyper Lightning arm 7 | `FUN_801DD4B0(0x26A)`, `0x801F76AC` | a quarter | hits 1..3 `HP - 1` (beside `sb zero,0x8007B64C`), hit 4 HP | `+0x1EF` x3, `+0x1F1` | the director's beat, `scalar << 3` apart; the arm holds until the count reads 4 (`0x801F77AC`) |
| 0939 `0x4F` Spore Gas arm 4 | `FUN_801DD4B0(0x60)`, `0x801F70E0` | a third | HP | `+0x1EF` x2, `+0x1F0`, `+0x1F1` | `SporeGasBeat`, plus each hit's Rot roll |

Folded as one, Hyper Lightning's cast landed one full roll on the arm's first pass, played one
reaction (cue `0x62`, none of the first hit's `0x60`) and left arm 7 on it:
`battle_retona_songi_hyper_lightning_mid_cast` read sound `.000`. Landed in quarters it
matches retail cue for cue and arm 7 runs `147` ticks to retail's `144` vsyncs. The other
multi-hit casts are not this shape: PROT 0959's three Megaton Press sites each bake their own
power (`hit_site`), and Swordie's four slashes (PROT 0910) and the summons' pre-hits are
player-summon state machines of their own.

Each bolt also moves its victim. The hit stages the reaction with `+0x1DC = 1`
(`0x801F775C..0x801F7764`), so the victim's own anim tick cuts the clip it is in and steps the
live pair by that entry's pro-rated `+0x0E` along the heading the arm turned it onto
([the end-of-clip step](../../formats/monster-animation.md#the-end-of-clip-step-0x0e)). A hit that
cuts the idle moves nothing; one that cuts the flinch before it slides the victim back, and
`retona_songi_hyper_lightning`'s Noa steps `(+12, +6)`, `(+25, +13)`, `(+25, +13)` on hits 2 to
4, the arm's re-cut on her display pair following her. With the step (`SplitHits::steps_on_cut`)
the film reads `.9989` against `.9831` on `--retail-steps` and its camera holds retail's to the
unit. Spore Gas stages the same way (`0x801F73C8..0x801F73D8`), and the module undoes each step a
pass later. Arm 0 copies the victim's live `+0x34..+0x3B` into `0x801F7B00`
(`0x801F6B70..0x801F6B94`) and every pass of arm 4 copies it back at its top, ahead of the hit
(`0x801F7018..0x801F703C`). A `--watch` recording of `rugi_berserker_2_pre_spore_gas` on Vahn's
pair holds exactly those two writers: the cut's `sh v1,0x38(s2)` (`0x800479CC`, `-80` on hits 2
and 3, `-53` on the knockdown's) and the module's restore. So each hit's flash and flinch stand
at the stepped-back seat for the pass it lands on, and the knockdown slides from the seat the
last restore left, holding `-207` where the port slid to `-343` without it. The port restores on
the pass head only (`CastFxState::spore_gas_pin`): Vahn's live and display pairs then read
retail's to the unit through the knockdown, and the film reads `.9918` against `.9842` on
`--retail-steps`, `.9828` against `.9762` plain. Grade `disassembly` +
`capture`.

**Spore Gas's four hits** do not go through the band's fold. Arm 3's pass seeds a beat word at `scalar <<
5`; arm 4 counts a hit each time it runs out and re-arms it at `scalar << 4`, so the hits
land `33`, `49`, `65` and `81` passes in (`SporeGasBeat`). Each rolls `FUN_801DD4B0(0x60)`,
keeps a third, stages `+0x1EF`, `+0x1EF`, `+0x1F0`, `+0x1F1` in turn, and hits 1 to 3 roll
Rot's left, right and low limb on `rand & 1`, `rand % 3 != 0` and `rand & 3 != 0` behind
the record's two immunity bits (`+0x6BC & 0x11000000`). A limb newly rotted clears the
head byte of both Auto command strings (record `+0x76F` / `+0x77F`,
`0x801F7348..0x801F73A0`), as the melee arm's Rot does. A victim already down or Stoned
takes nothing, though the hit still counts. A victim that dies takes the knockdown and
ends the count. Its caster stage sits on arm 1 (`0x801F6C54`).

**Water Column, Water Crystals and Rolling Flare's `0x5A`** gate on the same countdown shape
with no chain descriptor (`capture_countdown::WATER_COLUMN`, `WATER_CRYSTALS`, `ROLLING_FLARE`).
One hit lands as an arm passes, arm 5, arm 3 and arm 3, and the terminal arm then waits for the
victim to settle (`gated_hit_arm`). Chaos Breath, Chaos Flare, Melt Spray, White Shield and Power
Charge have the same shape: without their tables every arm took one pass, so Chaos Breath's sweep
landed `384` game frames early and a body that stepped off the end of its arms walked on to `0xFF`. Water Column runs its caster at half rate from arm 0 and halves the
victim's beside the hit, so the knockdown's cues sit twice as far apart, and doubles both
back in arm 7.

Arm 7's leaving pass also shows the caster outright: beside the two rate stores it writes the
neutral colour word and a clear render selector (`sw 0x20080200,0x4(s3)`, `sb zero,0x21c(s3)` at
`0x801F76C0..0x801F76C4`), so Gizam stands fully lit on the first frame of `0x51` with no fade.
Those stores sit on the one path that clears the arm's return: the arm first drains the
countdown arm 6 re-armed (`scalar << 6` on `0x801F7E5C`) and returns `1` while it stays
positive (`bgtz` at `0x801F764C`), then holds on the victim test (`0x801F7654..0x801F769C`), so
the caster keeps the band's hide on every pass the arm holds. The retail kernel differential
(`capture_cameras`, band seats) reads it there; a port that wrote on the first unheld-looking pass
showed the caster `(0x20080200, 0)` where retail's executed routine leaves `(0, 0xFF)`.
The arm calls case 8 on the caster every pass ahead of that test
([the module's end frame](../battle-stage-camera/camera-action-shots.md#a-modules-call-into-case-8)), and the shot
frames the victim's body pair through her knockdown. On `--retail-steps`
`vozz_gizam_water_column` reads `.9935` with the three (arm 7 `.990`, `0x51` `.984`). Grade
`disassembly` + `capture`.
Water Crystals hides the monster row by its count, a fifth monster at seat 7 included
(`0x801F6D98..0x801F6E04`), and its arm 5 lets a fallen victim through on clip `8` or once its
prim word `+0x04` reads `0` (`0x801F7460..0x801F7478`, `CaptureVictimSettle::RestOrFaded`).

Kemaro grows in on a spin: its seat leaves the creature at node scale `0`, and arm 6 adds
`4 * scalar * step` a pass up to `0x1000`, the facing six times the scale. Its arm `0x12` hit
stages no clip, a kill's knockdown included, so the victim stays frozen on its flinch until
arm `0x13`; in a scripted fight that arm lays a killed victim in front of the caster.

Nighto's instant death, once resisted, waits out its own countdown before the cast ends; that wait runs at the
pass's whole `scalar * step`, one tick's share a tick.

Gimard's walk-in hit (arm 11) skips a Stoned victim, as the hit loops in `STONE_SKIPPING_HITS` do
(`0x801F7494..0x801F749C`): no roll, no reaction and no turn onto the creature. Its arm 4 sinks the
creature by the pass's whole `step * scalar` before the gate, so the arm's leaving tick owes the rest of
its pass's sink.

### Settle waits

They are carried (`ChainSettle`, held by the band's caller). Each
tests a seat the same way: live (`+0x14C != 0`) once its playing clip `+0x1D9`
is back at `0`, dead once it reads the down clip `8`.

| Body | Arm | Seats | Dead monster settles on |
|---|---|---|---|
| PROT 0935 Earthquake | 6 | the row the caster's `+0x1DD` names | prim word `+0x04` at `0` |
| PROT 0936 Hyper Crush, 0960 `0xA6` | 8, 6 | party seats `0 .. ctx[+0x00]` | - |
| PROT 0937, 0939, 0956 `0x75` | 7, 5, 3 | the victim | clip `8` |
| PROT 0947, 0948 | 5, 5 | the victim | clip `8` or prim word `0` |

Retail's waits have no bound. The port lets go after `SETTLE_TICK_LIMIT`,
since an engine clip that never reports the id retail waits for would hold the
band for good. The engine's prim word is its colour word: a monster's defeat
fade has run out when it reads `0`. PROT 0919 (Spoon) stays ungated; it is a
summon-band module and the stager decides that band's length.
