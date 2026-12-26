# Battle states: clips, hits, shots and rewards

Part of the [retail comparison corpus](../retail-compare.md): other values that a battle capture
holds from the rounds before it, and how they are copied to the replayed fight.

<a id="the-keyframe-each-body-stands-on"></a>

## Keyframe of each body

A looping clip, such as an idle stance, runs independently of the action, and the replay
reaches a capture's phase at another time than retail did. Without a correction each body
is drawn at the keyframe that the replay happens to be on. A drive that commits a member's
Spirit instead of an Attack reaches the same
surface four ticks sooner and moves every idle by a quarter of a keyframe
(`arts_bar_ideal_noa_fangs`).

The image child sets each slot's cursor on the capture frame (`LEGAIA_SEAT_BATTLE_CLIPS`,
`World::seat_battle_clip_cursor`) when it plays the same clip and the clip loops.

### Cursor of the displayed frame

`RetailBattle::clip_cursors` reads each pool slot's playing clip `+0x1D9` and its anim node's
cursor `*(+0x22C) + 0x68` (12.4 sixteenths of a keyframe) and takes the cursor back by the display
lag (`display_lag_vsyncs`). Each frame advances it by `(frame step * +0x21D * entry +0x78) >> 1`
(`>> 2` for a Slowed member's idle; `FUN_80047430`, `0x800476D8..0x80047764`).

If the record ring `+0x234` has the node's own record in every slot back to the displayed
one, the cursor
ring `+0x17A` gives that frame's cursor directly (`ram_read::displayed_clip_cursor`; the anim tick
writes both, `0x80047E58..0x80048060`). The ring shows two things that the walk back cannot: a
clip that ended and started again inside the lag, which zeroes the node cursor and drops the
overshoot (`0x8004B068`), and a state saved inside the draw tick, whose node word holds a ghost's
older ring cursor (`0x8004950C`, restored at `0x80049568`).

- **Below zero.** A RAM cursor is never below zero: the tick only adds, and the commit, the
  set-up's random idle phase (`rand() % frames << 4` at `0x80051574`) and the loop window store
  none. A walked-back cursor below zero therefore means that a commit was crossed.
- **Saved inside the pass.** A node cursor that differs from the ring's newest entry marks a state
  saved inside the pass in which that body's tick or draw is running. The tick writes the ring
  after its commit (`jal 0x8004AD80` at `0x80047A3C` and `0x80047B54`, the write at
  `0x80047EF8..0x80047F0C`), and the draw tick swaps a ghost's ring cursor into the node word. The
  displayed cursor is then one slot nearer. `battle_jou_gala_finisher_results_retail`'s 
  Gala has node `0` over ring `36, 24, 12`, while for Vahn and Noa node and ring agree. The
  walk back gives `-24` for Gala. With the ring's displayed slot, `12`, `exact` is `.8828`,
  and with the slot one nearer, `24`, it is `.9992`. One slot nearer for Vahn and Noa
  scores `.983`. No other battle still has such a node. It is not known which of the two
  left the node word (grade `capture`; `LEGAIA_DIAG_S4_NO_RING_STALE`
  turns the rule off).

### Which bodies are set

Two kinds of body keep the replay's cursor: one on a one-shot clip, which started with its
action, and, while an action is in flight (before the Done band `0x50..=0x5A`), the acting seat
and its target, whose clips run with the action that the seed has already placed. The
exceptions are the phases in which no clip has been started on those two yet:

| Phase | Who is set as well | Reason | Example |
|---|---|---|---|
| setup `0x0A` / `0x0B` | both | nothing staged yet; counted as no action in flight | `rikuroa_caruban_pre_fire_breath`'s Caruban fills the frame: `1.000` |
| seed `0x0C`, and an Attack arm `0x14` whose body has not run (yaw counter still `0x200`) | both | the action's clips start with the approach that `0x14` stages | |
| capture-class band `0x6F..=0x71` | both while idle (clip `0`) | its slot-B module runs on its own countdown and stages no clip on either | `zeto_big_wave_mid_cast`'s caster idles through PROT 0946's band in a close-up: `.959` against `.520` |
| summon band `0x32..=0x34` | the victim | no clip before the module's hit | `gimard_summon_start`'s Gobu Gobu `1.000`; the replay's loop had drifted two keyframes |
| module band `0x35` / `0x36` | the single victim while idle (clip `0`) | a module arm before its hit stages nothing on it either, and its loop advances by each pass's step | `mushura_summon_mid_cast`, PROT 0915's arm 3 with the victim alone on screen: ring `320` / `296` / `272`, the screen on `272`, `.9880` to `.9999` |
| a monster's strike, `0x14` to `0x1E` | the idle target | the hit that stages its reaction has not landed | `battle_korb2_warhalf_strike`'s Vahn, at idle cursor `0` on the displayed frame |
| a party strike | the idle monster target, past the first commit too | the attacker is on its seeded ground, so the commit's range step (`0x8004BF7C..0x8004C118`) no longer decides where the body is drawn | `battle_ropeway_party_noa_sonic_javelin_open`'s Orb, whose idle bob put it a sphere's height off: `1.000`; `battle_ropeway_party_gala_flying_knee_mid`'s Killer Bee, cursor `24`: `.996`; `minigame_muscle_dome_retail_red_piura_vahn_strike` `1.000` |
| a monster's cast, `0x28..=0x2F` | the idle party target | nothing staged on the victim before the hit | `battle_nilboa_aluru_v2_aluru_cannon_mid_cast`'s Vahn, a close-up, `1.000`; `battle_deene_ironman_jagged_earth_mid_cast` `.983`; `battle_tower_guardian_windhash_mid_cast` `1.000` |
| Spirit / Item band `0x3C..=0x3F` | the idle patient | `0x3C` stages the caster's commit clip alone, `0x3D` and `0x3E` wait on it, and the first clip staged on the target is the flight hit's reaction (`+0x1DC \|= 4`, `0x801E19D8`) | `battle_nilboa_amethyst_heal_mid_cast`'s Amethyst A under its twin's Heal: `1.000`; the Spoon Hyper Heal stills rise too |
| strike loop `0x1E`, first swing staged | the idle acting monster | the idle runs from the end of its walk or close-in | |

Outside these phases an idle seat in flight may have just left the action's own clip, and setting
it cost a block each on `nivora_duel_mid_blazing_slash`, `player_steal_skeleton_banner` and
`vera_summon_mid_cast`.

### Reactions and get-ups

A party target that is already on its reaction (`2`, `3`, `4`, `5` or `0x0B`) is set on the
reaction channel. The reaction starts on the hit, which comes at another time in the
replay, and a knockdown moves the whole body in the two frames of the lag.
`battle_gimard_tail_fire_b`'s Vahn
reads knockdown cursor `72` in the RAM and `56` on the displayed frame. Retail's RAM-frame
ordering table already draws him on the ground (packets at screen rows `126..174`), and the
displayed frame shows him upright mid-fall. On `56` the frame scores `.809` against `.782`. 
A displayed cursor below zero is from before the hit and is not used.

A monster target is set on one reaction only: the get-up of a killed monster for the
absorb, with a Seru staged in `ctx[+0x269]` (the commit's death arm,
`0x8004B688..0x8004B6A0`).
Its knockdown started on the replay's hit too, and can still be running where retail's has ended.
The harness then runs the knockdown's natural end first (the death arm, the fade's arm `2`,
the
get-up commit) and sets the get-up's cursor, with the fade's additive draw
[restored](../../subsystems/battle-actor-rendering.md#how-the-tint-words-reach-the-pixel).
`rim_elm_gimard_seru_capture_before` holds Gimard sixteen keyframes into its get-up
(`+0x1D9 = +0x1DA = 4`, `+0x1DC = 4`, the history ring at `+0x17A` showing the knockdown's last
keyframe seventeen frames back), where the replay's knockdown had two keyframes left. In
a party member's strike loop (`0x1E`) the struck monster is also set on its hit reaction, clip `2`:
the hit came on another pass in the replay than in retail, and the ring gives the keyframe
on screen
(`battle_garmel_party_gala_flying_knee_mid`, ring `72, 48, 24`: `1.0000` from `.9859`;
`battle_jou_party_vahn_chain_late` `.9992` from `.9897`). The knockdown `3` keeps the
replay's cursor, because `rim_elm_gimard_victory` loses `.005` when it is set.

### Mystic Shield sphere

The shield's sphere follows Cort's body one pass late. The shield arm copies its seat's trio
`+0x3C..+0x43` in the actor pass (`FUN_8004CE2C`, `0x8004D578..0x8004D5A8`), and the pose decode
`FUN_8004998C` stores that trio later in the frame, inside the battle draw `FUN_80048A08`. 
Every pass therefore draws the sphere at the trio that the pass before decoded:
`cort_guilty_cross_mid_cast`'s RAM has the sphere node's `+0x14` at `(6, -424, 827)` beside
Cort's trio `(4, -423, 829)`. When Cort's clip is set, the sphere is put on the pair that his clip
held one pass's cursor advance earlier (`World::settle_mystic_shield_a_pass_back`). At the
same pair as Cort it was one pass ahead of retail's, and its scrolled texture was
smeared across the frame in rows. `cort_guilty_cross_mid_cast`,
`battle_chitei2_cort_guilty_cross_mid_cast` and `cort_mystic_circle_mid_cast` read `image` `1.000`.

### Downed party members

A downed party member plays entry `8` (`+0x1D9 = 8`), the kneel that starts again at every
natural
end
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)).
The bar seed sets HP to zero without the fall that leads there, so the body would stay on its idle
and the cursor seed, which needs the same clip, would never apply. The bar seed therefore puts a
party member at zero HP on the kneel (`World::seat_downed_kneel`), on the headless side as in the
child, and a clip seed of `8` sets its cursor.

The kneel's pose centroid moves the body pair that the framings read. `zora_glare_petrify_pre`'s
Noa is at `(920, -461)`, retail's at `(920, -463)`, where her idle was at `(803, -313)`. 
The member also skips every replayed round, so its heading is seeded with its ground pair,
like that of a combatant who has already acted (`RetailBattle::seeded_facing`): Noa's kneel
faces `3723`, and drawn along
the engine's `0` it spread across the frame.

## Hits already landed

In a capture saved inside an action after its hits, the victims' HP already includes those
hits. The drive (and a replayed cast) plays the action from its prompt and applies them
again, so a bar seeded
with the capture's HP would count every hit twice: `battle_gimard_tail_fire_a` showed Vahn's `154`
less a second Tail Fire.

### Which hits belong to the action

The damage-number ring shows them. The action seed `0x0C` zeroes its push count `ctx[+0x273]` and
cursor `ctx[+0x262]` (`0x801E2C3C` / `0x801E2C40`), and every push (`FUN_801F44A0`, inlined in the
monster cast tick and the melee kernel) stores the amount at `ctx[+0x83C + i*4]` and the pool slot
at `ctx[+0x318 + i*2]`. Past the seed, entries `0..count` are therefore this action's hits, and
the seed adds each back to its slot's bar (`RetailBattle::action_hits`, `pre_action_hp`).

- **Not yet on the bar.** The monster cast tick stores the HP beside its push (`0x801E1960`). The
  melee kernel instead adds each swing to the victim's word `+0x00` (`0x801EDB40`) and takes the
  whole sum off `+0x14C` later (`0x801EEA3C`, zeroed at `0x801EEA74`), so what that word still
  holds is not added back (`battle_vahn_tri_somersault_super`: `242` pushed, `442` in the word,
  the monster at full HP).
- **Not used.** Before the seed (the round states and `0x0C` itself) the ring is the previous
  action's, and with more than eight pushes the ring has lost the first hits. In both cases
  nothing is added back.
- **Kills.** A slot that the action left at `0` keeps its HP; reviving a kill is done by
  [`action_victims`](battle-drive.md).

The HP channels still score the seed against the capture, so the snapshot they read is
taken after the hits.

### Amounts of the replayed hits

The replay applies the hits again with its own random stream, so the damage differs. The
amounts affect more than the bars: a combo's closing hit commits the defender's knockdown
`+0x1F1` when the
string's total passes a quarter of a survivor's maximum
([battle-action-helpers](../../subsystems/battle-action-helpers.md)), and the knockdown's get-up
ends on a root step of hundreds of units. `noa_levelup_fight_pre`'s Noa totals `19` on Gobu Gobu's
`76`, which is no more than the quarter, so he flinches and stands. The replay rolled `21`,
knocked him down and put the fight 300 units and 74 yaw units off.

The replay is therefore given the capture's hits. The damage rolls still draw random
numbers, so the stream advances as retail's did:

- **Party melee** (`legaia_engine_capture::melee_hits`, `LEGAIA_BATTLE_MELEE_HITS` for the image
  child). The ring's pushes are used in order, each with its amount where the ring still holds it
  (an amount reads `0` once its number has left the screen). The string's total `DAT_8007BD14`,
  the `TOTAL` that the combo cluster draws and the melee kernel's HP write stores, is
  completed by the last hit (`BattleState::forced_melee_total`).
  While the string is still running, that global does not belong to it yet: each hit adds
  to the victim's own `+0x00` word, and the kernel's HP write subtracts the word from the
  HP, clears it and stores it in the global (`0x801EEA60..0x801EEA78`). A state saved
  between two hits therefore has the sum of the hits so far in the victim's word, and a
  single amount missing from the ring is that sum less the amounts it kept
  (`capture_drive::restore_dropped_amount`). `battle_jou_party_vahn_chain_late`
  reads pushes `0` / `464` beside a sum of `810`: the first hit was `346`, and the replay's own
  roll of `386` left the chain's `TOTAL` at `2267` against retail's `2227`.

- **A party cast on a row** (Theeder's `0x82`, and `0x86` / `0x8D` / any every-enemy cast) pushes
  each struck seat on the ring with a `0` amount and adds the hit to its row's halfword in the
  value window `0x801F6980` (rows listed at `0x801F6978`,
  [battle-hud](../../subsystems/battle-hud.md)). Where every push of the action reads `0`,
  `action_hit_sequence` and `action_hits` take each listed seat's amount off the window. The seed
  also applies to an in-flight cast (`SeedPlan::Cast`, `LEGAIA_BATTLE_INFLIGHT` on both sides).
  The module's own roll (`World::summon_module_roll`) or the fold takes the struck seat's push
  wherever it is, because the module's push order (`3 / 5 / 4`) is not the fold's.
  `theeder_summon_value_rows_rising` read rows `279 / 274 / 280` against retail's
  `270 / 270 / 283` and `enemy_hp` `.75`; seeded, the rows match and `enemy_hp` is `1.0`.
- **A monster's cast** (`+0x1DE == 2` on a monster seat) pushes its hits on the same ring. The
  cast's hit on the ring's front slot takes the pushed amount (`World::cast_spell_on_slots`).
  `battle_gimard_tail_fire_*` push `16` on Vahn, which the replay rolled as `14` per vsync and
  `17` on retail's cadence.

- **Unknown amounts.** An unknown amount before a known one is limited so that the known
  amounts after it still fit into the total. If the ring still has every amount after the
  last unknown hit, that hit takes what the total leaves, so the later hits keep their
  captured amounts.

- **More than eight hits.** Push `i` is in entry `i mod 8`, with the cursor `ctx[+0x262]` starting
  from the seed's zero, so the newest eight are read there. Each older push is an unknown
  amount on the slot that was struck by the push that overwrote it. The count and the total
  are still correct.
  `gaza2_card_pre_neo_star_slash` (nine pushes, Noa's Hyper Art) replayed `5 HIT` / `TOTAL 507`
  unseeded against retail's `9 HIT` / `TOTAL 766`, and `cort_evolved_card_pre_doomsday` (ten)
  `TOTAL 1897` against `1978`.

### Blocked swings

The ring also gives the number of hits that connected. A blocked swing skips the melee kernel's
damage body (`bne s7,zero,0x801EE6D4` at `0x801ECB60`) and with it the push, and the block is a
`rand()` roll ([battle-formulas](../../subsystems/battle-formulas.md#block-roll)).
`battle_melee_hit_spark`'s Vahn queues three swings and Somersault against a Gimard that can
block, and the ring holds three pushes, two expired and then the art's `15` of `29`, so one swing
was blocked. A replay in which all four connected gave the third swing the `15` and the art
the remaining `2` of the total, drew `2` on screen and knocked Gimard `28` units further.

- **Choosing the stream.** A party melee capture needs a stream whose drive pushes as many party
  hits as the ring holds (`EngineBattle::action_pushes`, the engine's
  `BattleState::party_melee_pushes` across the drive). A stream that reaches the phase with
  another count is kept as the fallback, and the first such run is used when none matches.
  On the matching
  stream the frame draws `15` and Gimard is on his captured `(-6, 405)`.

- **Pushes of the capture's own clip.** An entry's timer gains `0x10` a vsync and the close-up
  accumulator `ctx[+0x87C]` `8` since the acting clip's commit, so a push under twice the
  accumulator belongs to the clip (`battle_melee_hit_spark`: accumulator `256`, the `15` at `288`,
  the two expired pushes at `608`). The seed carries that count with the clip id
  (`MeleeHitSeed::own_clip`, `@clip:pushes` on the env form), and a hit from another clip that
  reaches those entries takes an unknown amount (`BattleState::forced_melee_own_clip`). Where the
  image child's stream connects a swing that retail's Gimard blocked, the Somersault still lands
  its `15`.

## The shot an earlier actor left

A pre-cast capture waits in `0x0A` after the turn of the previous actor, and the camera
still [frames that
actor](../../subsystems/battle-stage-camera/camera-framing.md#how-a-frames-camera-is-chosen).
In the drive, a party member who has acted repeats its Spirit before the caster in the
drive's own order, and a monster that has acted skips its turn. The last actor is therefore
often not retail's, and sometimes cannot be.

If the key of seat `ctx[+0x13]` is `0` (`camera_align::prior_framing`; a non-zero key means
that the prompt's case 9 has framed since), the steer token `e` computes the camera by the
framing rule
from the capture's inputs: category, target, style and depth, on the captured ground. The score
still tests the engine's case 6 and case 8, because no pose is read from retail except the orbit's
yaw clock. Nothing else writes a heading before the seed, so every placed combatant takes its
captured one (`seeded_facing`).

The child's frame needs one more step. The near-camera ghost bits are clear in RAM (the
`0x5A`
sweep, and no ghost below state `0x0B`), but the displayed frame is two passes older, from the
last actor's Done tail, so a monster near the camera is drawn as a [near-camera
ghost](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)
(`World::refresh_prior_action_ghost`). `ropeway_curry_devil_pre_cross_beam` read `.540` with the
Curry Devil solid across the frame and `.883` with it ghosted.

| State | `camera` | `image` |
|---|---|---|
| `kor_ghost_knight_pre_v_windhash` | `1.000` | `1.000` |
| `chitei2_kemaro_v2_pre_lava_breath` | `1.000` | `1.000` |
| `ropeway_curry_devil_pre_cross_beam` | `1.000` | `1.000` |
| `deene_garnet_pre_heal` | `1.000` | `1.000` |
| `rugi_rogue_pre_rogue_wind` | `1.000` | `1.000` |

## Rewards already granted

A capture on the results frame or after it (`SpanGate::Results` / `Exit`) has the party
after the EXP grant and the level-up applier `FUN_801E9504`. The replay grants the
experience again, so `RetailObs` first removes the grant.

| Grant | How the capture shows it | Take-back |
|---|---|---|
| EXP + level-up | every living member has received the share `gp+0xA04`; a member who levelled up has its level-up byte `ctx[+0xE + k]` set (the level-up window's mask) and a record stat window `+0x11C..+0x12D` that differs from the live window, into which it is copied one phase later | `retail_compare_battle::ungrant_results_rewards`: remove the share; on a member with its byte raised, restore the live values and lower the level byte by one (`noa_levelup_banner`) |
| Magic level-up | the summon return's level check `FUN_801E70BC` bumps the cast spell's level byte and stores the banner element `0x65` on `ctx[+0x26]` (`0x801E723C`), which the next action seed clears | `retail_compare_battle::ungrant_magic_level_up`: lower that spell's level on the acting member's record by one, leave its XP so the replayed cast levels it again (`shiny_refactor_gimard_levelup`) |

Without this the replay grants nothing the second time, and the engine frame shows no "level
increased" line or banner. The stat windows alone do not prove a level-up. They can differ
permanently on a member whom the applier never touched, because the live window includes
values that never reach the record's. `battle_jou_noa_finisher_hold_retail`'s Noa, level
99, has `+0x124 = 398` against the live `+0x112 = 477` from the start of the fight. Judged
from the windows, she was put back to 98 and the replay levelled her up again, with a
"Noa's level increased!" line that is not in retail's frame.

The item drop is taken from the capture's report. The drop roll draws `rand()` after the members'
level-ups (`0x8004F3D8..0x8004F5A0`), on a stream that the replay does not share. For a won
capture on or past the results frame, the harness searches the report buffer `ctx + 0xA9`
for the drop row's item escape `0xC2 <item>`, or for the `G.` with which it ends if there
is no drop (`RetailBattle::results_drop`). The drive sets that outcome
(`ActionSteer::loot`, `BattleState::forced_drop`), and the roll still draws its random
number. On the replay's own stream `battle_jou_gala_finisher_hold_retail` showed a Healing
Flower
row that retail's report does not have. With the level-up rule the two finisher holds read `image`
`1.000`.

## Field script state and surprise openings

- **A waiting dialogue.** The script state of the field stays active when the fight starts.
  In `nilboa` the Nivora duel's dialogue is waiting on a text page when the encounter is
  forced.
  Retail cannot show that box over a fight, because its pager `FUN_801D84D0` is in the field
  overlay (PROT 0897, slot A), which the battle overlay replaces. The engine matches:
  `World::script_dialog_panel`, from which the desktop and browser versions draw the box,
  returns `None` in battle mode.
- **Render-coupled clip ends.** A battle clip's end is read from the window's pose sampling, so an
  effect-script spawn can come a few ticks apart between the headless seed and the child (the
  Delilas Spirit band `0x47`). Compare a per-tick trace of `World::rng_state` and the action SM
  from both sides to find such a difference.
- **Surprise openings.** A seed whose entry draws a formation advantage (`ctx+0x290` / its
  latch
  `+0x291`: a back attack or a pre-emptive strike) is skipped, except on an opening capture
  (`EngineBattle::surprise_opening`). A surprise opening gives one side a round of swings between
  the HP / MP that the seed wrote and the replayed action, which reads as an HP miss.
  - A scripted back attack is not a draw (`formation_ambush_scripted`, `FUN_80051D84`'s two
    override arms: monster `0xA7` Lapis anywhere, `0x3D..=0x3F` on maps `0x0C` / `0x15`). 
    It happens on every stream, as in retail's fight, so it does not count as a surprise.
    When these streams were all skipped, the first stream was scored at the ambush's
    prompt. The party is instead put back on its seeded HP
    and MP at the first prompt (`battle_deene_lapis_strike`: Vahn `5420` against the capture's
    `9999`).
  - The capture's initiative keys belong to a later round, so the party's are seeded `0`
    unless the capture is inside the ambush round. The side lockout (`FUN_801DA780`,
    `0x801DAA40`)
    zeroes them in that round, and with the capture's live keys each member made a swing
    that does not happen in retail's ambush (Vahn's took Lapis `144` below the capture's
    `64800`, `enemy_hp` `.750`).
- **The harvest probe's restores.** A capture whose party maximum the probe raised
  (`LEGAIA_TOUGH=2`, `RetailBattle::party_seat_pool_raised`) has the probe's HP, restored at
  every round prompt. A drive that runs rounds before the capture's own makes the same writes at
  its round prompts (`ActionSteer::tough`, `tough_round_restore`); otherwise the monsters' swings
  in those rounds would lower the capture's party.

- **A capture inside the ambush round.** Such a capture has a monster in its action with
  `ctx[+0x291]` latched, and every party key is still at the zero set by the round's seeder
  (`RetailBattle::in_formation_round`,
  `battle_deene_lapis_lapis_wave_mid_cast`, whose monster `0xA7` always ambushes). No prompt comes
  before that action, so the seed samples the combatant channels at the sweep's end.
