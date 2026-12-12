# Battle states: clips, hits, shots and rewards

Part of the [retail comparison corpus](../retail-compare.md): the keyframe each body stands on, landed hits, the previous actor's shot, granted rewards and field script state.

## The keyframe each body stands on

A looping clip - every idle stance - is a clock of its own, and the replay
reaches a capture's phase on the pad path's clock, not retail's. A seat that
lands the right phase still draws each body mid-sway at whatever keyframe the
replay left it on; a drive that commits a member's Spirit instead of an Attack
reaches the same surface four ticks sooner and moves every idle by a quarter
of a keyframe (`arts_bar_ideal_noa_fangs`).

`RetailBattle::clip_cursors` reads each pool slot's playing clip `+0x1D9` and
its anim node's cursor `*(+0x22C) + 0x68` (12.4 sixteenths of a keyframe), and
takes the cursor back to the frame on the screen: the display shows the frame
built two game frames before the RAM's (`display_lag_vsyncs`), and each frame
advances the cursor by `(frame step * +0x21D * entry +0x78) >> 1` (`>> 2` for
a Slowed member's idle; `FUN_80047430`, `0x800476D8..0x80047764`). Where the
record ring `+0x234` holds the node's own record back to the displayed slot,
the cursor ring `+0x17A` names that frame's cursor outright
(`ram_read::displayed_clip_cursor`; the anim tick stamps both,
`0x80047E58..0x80048060`). The walk back cannot see two things the ring does:
a natural-end re-commit inside the lag, which zeroes the node cursor and drops
the overshoot (`0x8004B068`), and a state saved inside the draw tick, whose
node word holds a ghost's older ring cursor (`0x8004950C`, restored at
`0x80049568`). A RAM cursor is never below zero - the tick only adds, and the
commit, the set-up's random idle phase (`rand() % frames << 4` at
`0x80051574`) and the loop window store none - so a walked-back cursor below
zero is the arithmetic crossing a commit, never a state of the clip player.
A node cursor off the ring's newest stamp marks a state saved inside the pass
that body's tick or draw is running in: the tick stamps after its commit (`jal
0x8004AD80` at `0x80047A3C` and `0x80047B54`, the stamp at
`0x80047EF8..0x80047F0C`), and the draw tick swaps a ghost's ring cursor into
the node word (above). There the frame on screen shows the cursor a slot nearer.
`battle_jou_gala_finisher_results_retail`'s Gala holds node `0` over ring `36,
24, 12` while Vahn and Noa hold node and ring alike: walked back Gala reads
`-24`, on the ring's displayed slot `12` (`exact` `.8828`), on the slot nearer
`24` (`.9992`), and Vahn and Noa a slot nearer read `.983`. No other battle
still holds such a node. Grade `capture`: which of the two left the node word
is not pinned (`LEGAIA_DIAG_S4_NO_RING_STALE` turns the rule off). The image
child lands each slot on that cursor on the capture frame
(`LEGAIA_SEAT_BATTLE_CLIPS`, `World::seat_battle_clip_cursor`) when it plays
the same clip and the clip loops. Left on the replay's clock: a one-shot,
which started with its action, and - while an action is in flight, ahead of
the Done band `0x50..=0x5A` - the acting seat and its target, whose clips run
with the action the seed has already placed. The capture-class band
`0x6F..=0x71` seats them all the same while they idle (clip `0`): its slot-B
module paces itself on its own countdown and stages no clip on either seat, so
the loop's cursor is time since the loop began. The setup passes `0x0A` / `0x0B`
ahead of the seed have staged nothing yet and count as out of flight
(`rikuroa_caruban_pre_fire_breath`'s Caruban fills the frame: `.675` to `.938`). The summon band's invoke and
freeze (`0x32..=0x34`) are seated the same way: they stage no clip on the
victim before the module's hit, so `gimard_summon_start`'s idling Gobu Gobu
reads its loop's own clock (`.955` to `.979` on the battle-frame cadence,
where the replay's loop phase had drifted two keyframes). `zeto_big_wave_mid_cast`'s
caster idles through PROT 0946's band in a close-up the sway fills, and seated
on retail's cursor the frame reads `.959` against `.520`. Outside the band an
idle seat in flight may have just come off the action's own clip - seating it
cost a block each on `nivora_duel_mid_blazing_slash`,
`player_steal_skeleton_banner` and `vera_summon_mid_cast`. A party target
already on its reaction (`2`, `3`, `4`, `5` or `0x0B`) is seated too, on the
reaction channel it plays: the reaction starts on the hit, which the replay
lands on its own clock, and a knockdown carries the whole body in the two game
frames the display lags the RAM by. `battle_gimard_tail_fire_b`'s Vahn reads
knockdown cursor `72` in the RAM and `56` on the displayed frame; retail's own
RAM-frame ordering table already draws him sprawled (his packets at screen
rows `126..174`) where the frame on screen shows him upright mid-fall. Seated
on `56` the frame reads `.809` against `.782`. A displayed cursor below zero
predates the hit and is left alone. The action's own clips start with the
approach `0x14` stages, so on the seed's own passes - the seed `0x0C`, and an
Attack arm `0x14` whose body has not run (the yaw counter still on the seed's
`0x200` rung) - both bodies still sway on their idle loops and are seated
too (`super_queue_replace_*` `image` `.926` to `.938`). So does a monster
melee's target from the approach `0x14` through the strike loop `0x1E` while
it idles: the hit that stages its reaction has not landed, and nothing else
in the action touches its loop (`battle_korb2_warhalf_strike`'s Vahn, walked
onto at idle cursor `0` on the displayed frame). So does a party strike's
monster target (`battle_ropeway_party_noa_sonic_javelin_open`'s
Orb, whose idle bob stood it a sphere's height off retail's: `.794` to `.854`), past
the first swing's commit too: the attacker stands on its seeded ground, so the
commit's range step onto the target's body pair (`0x8004BF7C..0x8004C118`) no
longer decides where the body is drawn (`battle_ropeway_party_gala_flying_knee_mid`'s
Killer Bee on idle cursor `24`, `.985` to `.992`;
`minigame_muscle_dome_retail_red_piura_vahn_strike` `.988` to `.996`). So does a monster cast's
party target idling through the cast band `0x28..=0x2F`, which stages nothing
on the victim before the hit (`battle_nilboa_aluru_v2_aluru_cannon_mid_cast`'s
Vahn, a close-up, `.874` to `.964`; `battle_deene_ironman_jagged_earth_mid_cast`
`.871` to `.961`, `battle_tower_guardian_windhash_mid_cast` `.930` to `.997`). So does the patient
of a Spirit / Item band action `0x3C..=0x3F` while it idles: `0x3C` stages the caster's
commit clip alone, `0x3D` and `0x3E` wait on that clip, and the first clip the band can
stage on the target is the flight hit's reaction (`+0x1DC |= 4`, `0x801E19D8`)
(`battle_nilboa_amethyst_heal_mid_cast`'s Amethyst A under its twin's Heal, `.984` to
`1.000`; the Spoon Hyper Heal stills rise too). So does the acting monster
idling in the strike loop `0x1E` with its first swing staged: the idle runs
from the end of its walk or close-in.

A monster target is seated on one reaction: the get-up a killed monster
rises on for the absorb, with a Seru staged in `ctx[+0x269]` (the commit's
death arm, `0x8004B688..0x8004B6A0`). Its knockdown started on the replay's
hit too, and the replay's can still be falling where retail's has ended:
`rim_elm_gimard_seru_capture_before` holds Gimard sixteen keyframes into
its get-up (`+0x1D9 = +0x1DA = 4`, `+0x1DC = 4`, the history ring at
`+0x17A` showing the knockdown's last keyframe seventeen frames back) where
the replay's knockdown had two keyframes left. The seat runs the
knockdown's natural end first - the death arm, the fade's arm `2`, the
get-up commit - and then lands the get-up's cursor (`.971` to `.981`, with the fade's additive draw
[restored](../../subsystems/battle-actor-rendering.md#how-the-tint-words-reach-the-pixel)). A monster's other reactions stay on the
replay's clock: seated on its knockdown, `rim_elm_gimard_victory` read
`.888` to `.883`.

A seat that moves a body's pair moves what rides on it, and the Mystic Shield's
sphere rides Cort's a pass late. The shield arm copies its seat's trio
`+0x3C..+0x43` in the actor pass (`FUN_8004CE2C`, `0x8004D578..0x8004D5A8`), and
the pose decode `FUN_8004998C` stores that trio only inside the battle draw
`FUN_80048A08`, later in the frame, so every pass draws the sphere on the trio
the pass before decoded. `cort_guilty_cross_mid_cast`'s RAM holds the sphere node's
`+0x14` at `(6, -424, 827)` beside Cort's trio `(4, -423, 829)`. After the seat the
sphere therefore stands on the pair Cort's seated clip held one pass's cursor
advance back (`World::settle_mystic_shield_a_pass_back`); on the seated pair itself
the still drew it a pass ahead of retail's, its scrolled texture smeared across the
frame in rows (`image` `.614` to `.958`; `battle_chitei2_cort_guilty_cross_mid_cast`
`.951` to `.999`, `cort_mystic_circle_mid_cast` `.844` to `.866`).

A downed party member holds entry `8`, the kneel that re-commits itself at
every natural end ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)),
with `+0x1D9 = 8`. The bar seed lands its HP at zero without the fall that
leads there, so the body stood on its idle and the cursor seed, which lands
only on the clip a body plays, never applied: `zora_glare_petrify_pre`'s Noa
stood behind Vahn where retail's kneels. The bar seed now puts a party member
it lands at zero HP on the kneel (`World::seat_downed_kneel`), on the headless
side as in the child, and a clip seed of `8` lands its cursor. The kneel's pose
centroid moves the body pair the framings read: Noa's stands at `(920, -461)`,
retail's `(920, -463)`, where her idle stood at `(803, -313)`. The member also sits out every replayed
round, so the heading its fall left it on is seeded with its ground pair, as
a spent combatant's is (`RetailBattle::seeded_facing`): Noa's kneel faces
`3723`, and drawn along the engine's `0` it spread across the frame.

## Hits already landed

A capture inside an action after its hits holds the victims' HP with those hits
taken. The drive (and a replayed cast) plays the action from its prompt and
deals them again, so a bar seeded with the capture's HP reads every landed hit
twice: `battle_gimard_tail_fire_a` showed Vahn's `154` less a second Tail Fire.

The damage-number ring says which hits are the action's own. The action seed
`0x0C` zeroes its push count `ctx[+0x273]` and cursor `ctx[+0x262]`
(`0x801E2C3C` / `0x801E2C40`), and every push (`FUN_801F44A0`, inlined in the
monster cast tick and the melee kernel) stores the amount at
`ctx[+0x83C + i*4]` and the pool slot at `ctx[+0x318 + i*2]`. So past the seed
entries `0..count` are this action's hits, and the seed adds each back onto
its slot's bar (`RetailBattle::action_hits`, `pre_action_hp`). A push is not
always on the bar yet: the monster cast tick stores the HP beside its push
(`0x801E1960`), but the melee kernel banks each swing in the victim's word
`+0x00` (`0x801EDB40`) and takes the whole bank off `+0x14C` later
(`0x801EEA3C`, zeroed at `0x801EEA74`), so what the bank still holds is not
added back (`battle_vahn_tri_somersault_super`: `242` pushed, `442` banked,
the monster at full HP). Ahead of the
seed (the round states and `0x0C` itself) the ring is the previous action's,
and a count past the ring's eight entries has lost its first hits; both are
left alone. A slot the action left at `0` keeps its HP: reviving a kill is
[`action_victims`](battle-drive.md)' job. The HP channels still score the
seed against the capture, so the snapshot they read is taken with the hits
landed.

The replay deals those hits again on its own stream, and its damage rolls
are not retail's. The amounts move more than the bars: a combo's closing hit
commits the defender's knockdown `+0x1F1` when the string's total passes a
quarter of a survivor's maximum ([battle-action-helpers](../../subsystems/battle-action-helpers.md)),
and the knockdown's get-up ends on a root step of hundreds of units.
`noa_levelup_fight_pre`'s Noa totals `19` on Gobu Gobu's `76` - no more than
the quarter, so he flinches and stands - where the replay rolled `21`,
knocked him down and stood the fight 300 units and 74 yaw units off. So a
party melee capture seeds the replay with its hits
(`legaia_engine_capture::melee_hits`, `LEGAIA_BATTLE_MELEE_HITS` for the
image child): the ring's pushes in order, each landing its amount where the
ring still holds it (an amount reads `0` once its number has left the
screen), and the string's total `DAT_8007BD14` - the `TOTAL` the combo
cluster draws, which the melee kernel's HP write stores - which the hit that
lands the total completes (`BattleState::forced_melee_total`). The rolls
still draw, so the stream advances as retail's did. `noa_levelup_fight_pre`
reads `camera` `.970` to `1.000` and `image` `.790` to `.996`.

A party **row-aimed** cast (Theeder's `0x82`, and `0x86` / `0x8D` / any
every-enemy cast) pushes each struck seat on the ring with a `0` amount and
adds the hit to its row's halfword in the value window `0x801F6980` instead
(rows listed at `0x801F6978`, [battle-hud](../../subsystems/battle-hud.md)). Where
every push of the action reads `0`, `action_hit_sequence` and `action_hits`
take each listed seat's amount off the window, so the bars are seeded ahead of
the hits and the replay's cast lands retail's amounts: the seed rides an
in-flight cast too (`SeedPlan::Cast`, seeded with `LEGAIA_BATTLE_INFLIGHT` on
both sides), and the module's own roll (`World::summon_module_roll`) or the
fold takes the struck seat's push wherever it sits, the module's push order
(`3 / 5 / 4`) not being the fold's. `theeder_summon_value_rows_rising` read
rows `279 / 274 / 280` against retail's `270 / 270 / 283` and `enemy_hp` `.75`;
seeded, the rows match and `enemy_hp` is `1.0`. A harness seat: the rolls
still draw.

An unknown amount ahead of a known one leaves the known tail its room, and
the last unknown hit ahead of a tail the ring still holds whole takes what
the total leaves after it, so that tail lands its own captured amounts.

A string longer than the ring has wrapped it: push `i` sits in entry
`i mod 8`, the cursor `ctx[+0x262]` folding from the seed's zero, so the
newest eight are read there and each older push is an unknown amount on the
slot its overwriter struck. The count still names the string and the total
still lands. `gaza2_card_pre_neo_star_slash` (nine pushes, Noa's Hyper Art)
replayed `5 HIT` / `TOTAL 507` unseeded against retail's `9 HIT` /
`TOTAL 766`, and `cort_evolved_card_pre_doomsday` (ten) `TOTAL 1897` against
`1978`.

The ring also counts the string. A blocked swing skips the melee kernel's
damage body (`bne s7,zero,0x801EE6D4` at `0x801ECB60`) and with it the push,
so the ring holds one entry per hit that connected, and the block itself is a
`rand()` roll ([battle-formulas](../../subsystems/battle-formulas.md#block-roll)).
`battle_melee_hit_spark`'s Vahn queues three swings and Somersault against a
Gimard that can block, and the ring holds three pushes - two expired, then
the art's `15` of `29`: one swing was blocked. A replay that connected all
four handed the third swing the `15` and the art the `2` left of the total,
drew `2` on screen and knocked Gimard `28` units further. A party melee
capture therefore wants a stream whose drive pushes as many party hits as
the ring holds (`EngineBattle::action_pushes`, the engine's
`BattleState::party_melee_pushes` across the drive): a stream that reaches
the phase on another count is kept as the fallback while the rest are tried,
and the first such run is kept when none matches. On the matching stream the
frame draws `15` and Gimard stands on his captured `(-6, 405)`.

The ring's timers also say which pushes the capture's own clip landed: an
entry's timer gains `0x10` a vsync and the close-up accumulator `ctx[+0x87C]`
`8` since the acting clip's commit, so a push under twice the accumulator is
the clip's (`battle_melee_hit_spark`: accumulator `256`, the `15` at `288`,
the two expired pushes at `608`). The seed carries that count with the clip
id (`MeleeHitSeed::own_clip`, `@clip:pushes` on the env form), and a hit from
another clip that reaches those entries takes an unknown amount instead
(`BattleState::forced_melee_own_clip`). So where the image child's stream
connects a swing retail's Gimard blocked, the Somersault still lands its `15`.

A monster's cast (`+0x1DE == 2` on a monster seat) pushes its hits on the
same ring, and its replay seeds them the same way: the cast's hit on the
ring's front slot takes the pushed amount (`World::cast_spell_on_slots`).
`battle_gimard_tail_fire_*` push `16` on Vahn, which the replay rolled as
`14` per vsync and `17` on retail's cadence, and the `DAMAGE` readout and
the HP bar in the frame now read retail's.

## The shot an earlier actor left

A pre-cast capture parks in `0x0A` behind whoever acted before the caster, and
the camera still [frames that actor](../../subsystems/battle-stage-camera.md#how-a-frames-camera-is-chosen),
landed. The drive runs a spent party member's Spirit ahead of the caster in its
own key order and sits a spent monster out, so its last actor is often not
retail's and sometimes cannot be. When the seat `ctx[+0x13]` reads a spent key
(`camera_align::prior_framing`; a live key means the prompt's case 9 has framed
since), the steer token `e` stands the camera on the framing law over the
capture's inputs: category, target, style and depth, on the captured ground. The
score still tests the engine's case 6 and case 8: no pose is read from retail
but the orbit's yaw clock. Nothing else writes a heading ahead of the seed, so
every placed combatant takes its captured one (`seeded_facing`).

The child's frame takes one more step. The bits read clear in RAM (the `0x5A`
sweep, and no ghost below state `0x0B`), yet the displayed frame is two passes
older, from the last actor's Done tail, so a monster near the camera draws as a
[near-camera ghost](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)
(`World::refresh_prior_action_ghost`). `ropeway_curry_devil_pre_cross_beam` read
`.540` with the Curry Devil solid across the frame and `.883` with it ghosted.

| State | `camera` | `image` |
|---|---|---|
| `kor_ghost_knight_pre_v_windhash` | `.593` to `1.0` | `.254` to `.925` |
| `chitei2_kemaro_v2_pre_lava_breath` | `.638` to `1.0` | `.256` to `.887` |
| `ropeway_curry_devil_pre_cross_beam` | `.655` to `1.0` | `.266` to `.883` |
| `deene_garnet_pre_heal` | `.590` to `1.0` | `.363` to `.932` |
| `rugi_rogue_pre_rogue_wind` | `.564` to `1.0` | `.507` to `.959` |

## Rewards already granted

A capture on the results frame or after it (`SpanGate::Results` / `Exit`) holds
the party past the EXP grant and the level-up applier `FUN_801E9504`. The seed
replays the fight, which grants again, so `RetailObs` takes the grant back first.

| Grant | How the capture shows it | Take-back |
|---|---|---|
| EXP + level-up | every living member holds the share `gp+0xA04`; a levelled member carries its level-up byte `ctx[+0xE + k]` (the level-up window's mask) and a record stat window `+0x11C..+0x12D` apart from the live window it is mirrored into one phase later | `retail_compare_battle::ungrant_results_rewards`: remove the share; on a member with its byte raised, restore the live values and lower the level byte by one (`noa_levelup_banner`) |
| Magic level-up | the summon return's level check `FUN_801E70BC` bumps the cast spell's level byte and stores the banner element `0x65` on `ctx[+0x26]` (`0x801E723C`), which the next action seed clears | `retail_compare_battle::ungrant_magic_level_up`: lower that spell's level on the acting member's record by one, leave its XP so the replayed cast levels it again (`shiny_refactor_gimard_levelup`) |

Without the take-back the replay grants nothing the second time and the engine
frame shows no "level increased" line or banner. The windows alone are no
witness: they part for good on a member the applier never touched, whose live
window carries what the record's never sees.
`battle_jou_noa_finisher_hold_retail`'s Noa, level 99, holds `+0x124 = 398`
against the live `+0x112 = 477` from the fight's opening on, and read off the
windows she went back to 98 for the replay to level again, under a "Noa's level
increased!" line retail's frame never showed.

The drop is the report's own: the drop roll draws `rand()` behind the members'
level-ups (`0x8004F3D8..0x8004F5A0`), on a stream the replay does not share. A
won capture on the results frame or past it reads the report buffer
`ctx + 0xA9` for the drop row's item escape `0xC2 <item>`, or the `G.` it ends on
without one (`RetailBattle::results_drop`), and the drive seeds that outcome
(`ActionSteer::loot`, `BattleState::forced_drop`): the roll still draws. Rolled on
the replay's own stream, `battle_jou_gala_finisher_hold_retail` showed a Healing
Flower row retail's report does not have. With the level-up gate the two
finisher holds read `image` `.841` to `.991` (Gala) and `.861` to `.994` (Noa),
harness only.

## Field script state and surprise openings

- **A parked dialogue.** A settled field carries its script state into the
  fight: in `nilboa` the settle leaves the Nivora duel's dialogue parked on a
  text page when the encounter is forced. Retail cannot show that box over a
  fight - its pager `FUN_801D84D0` lives in the field overlay (PROT 0897, slot
  A), which the battle overlay replaces. The engine matches:
  `World::script_dialog_panel`, which both hosts draw the box from, answers
  `None` in battle mode.
- **Render-coupled clip ends.** A battle clip's end is read off the window's
  pose sampling, so an effect-script spawn can land a few ticks apart between
  the headless seed and the child (the Delilas Spirit band `0x47`). Compare a
  per-tick trace of `World::rng_state` and the action SM from both sides to
  find such a split.
- **Surprise openings.** A seed whose entry rolled a formation advantage
  (`ctx+0x290` / its latch `+0x291`: a back attack or a pre-emptive strike) is
  passed over, except on an opening capture
  (`EngineBattle::surprise_opening`). A capture of a running fight is not its
  opening round, and a surprise opening hands one side a round of swings
  between the HP / MP the seed wrote and the replayed action, which reads as an
  HP miss.
  A scripted back attack (`formation_ambush_scripted`, `FUN_80051D84`'s two override
  arms: monster `0xA7` Lapis anywhere, `0x3D..=0x3F` on maps `0x0C` / `0x15`) is not
  a draw. Retail's fight opened on the same round, every stream takes it, and
  passing them all over scored the first stream at the ambush's prompt. It does
  not count as a surprise; the party instead stands back on its seeded HP and MP
  at the first prompt (`battle_deene_lapis_strike`: Vahn `5420` against the
  capture's `9999`). The capture's initiative keys are a later round's
  remainder, so they stay off the party for that round: the side lockout
  (`FUN_801DA780`, `0x801DAA40`) zeroes the party's keys, and the capture's
  live ones seeded over it gave each member a no-input swing retail's ambush
  never runs (Vahn's took Lapis `144` below the capture's `64800`, `enemy_hp`
  `.750`). Unless the capture stands inside the ambush round, the party's keys
  are seeded `0`.
- **The harvest probe's restores.** A capture whose party maximum the probe raised
  (`LEGAIA_TOUGH=2`, `RetailBattle::party_seat_pool_raised`) carries the probe's HP,
  restored at every round prompt. A drive that runs rounds ahead of the capture's own
  makes the same writes at its round prompts (`ActionSteer::tough`,
  `tough_round_restore`), or the monsters' swings in those rounds stand on the
  capture's party.

A capture can also stand inside the ambush round the entry rolled: a monster on its action
with `ctx[+0x291]` latched and every party key the zero the round's seeder left
(`RetailBattle::in_formation_round`, `battle_deene_lapis_lapis_wave_mid_cast`, whose monster
`0xA7` always ambushes). No prompt comes ahead of that action, so the seed samples the
combatant channels at the sweep's end instead of at a prompt the cast has already passed.
