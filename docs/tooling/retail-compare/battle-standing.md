# Battle states: where the combatants stand

Part of the [retail comparison corpus](../retail-compare.md): ground, heading, tint and the HUD glides a battle capture had already landed.

## Where the combatants stand

Retail walks nobody home after an action
([battle-action.md](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)),
so a capture of a running fight stands its combatants wherever earlier rounds
left them: `zora_glare_petrify_pre`'s Zora casts from `(649, -47)`, beside the
party, and the Delilas duels' monsters stand at the party's row. Every framing
case aims at those positions - case 6 on a caster, case 0 on a member, case
9's formation box.

- **Ground.** The first battle tick places every combatant on its captured live
  pair `+0x34` / `+0x38` (`RetailBattle::seeded_ground`, carried as the `:x:z`
  tail of each `LEGAIA_BATTLE_BARS` entry), on every plan but an opening
  capture, which is sampled before any round ran. The acting seat is placed
  too, even on a captured Attack whose pair is a point on the walk the drive
  replays: the walk ends at its target whatever it starts from.
- **A party strike before its first swing.** Seated on its captured pair, a
  party attacker stands where its walk and the strike loop's first commit
  step left it, inside its reach, so state `0x14`'s range poll skips the walk
  and the loop opens frames early. While the first swing has not committed
  (`+0x1D9` still `0`) and the position ring still holds the walk (ring id
  `1`), the seat is the ring's pair on the slot just older than the walk: the
  seed pass `0x0C`, after its recentre (`RetailBattle::approach_start`). The
  walk's arrival then depends on the target's body pair, which its idle sway
  moves by tens of units, so the drive lands the target's idle loop on the
  cursor the ring holds for the pass that entered the seed, once, on the first
  tick the driven seat sits in `0x0C` (`ActionSteer::approach_idle`, token
  `i<seat>/<cursor>`). `battle_rikuroa_party_vahn_chain_open` then replays
  retail's ring to the unit: two walk steps `(-206, -384)` to `(-167, -310)`
  to `(-128, -237)`, and the first commit's step back to `(-128, -258)`.
  Past the first swing
  the captured pair stays: the whole walk replayed under a later capture puts `battle_ropeway_party_vahn_slash_kick_mid` at `.375`, against `.676` with the pair kept.
- **Ground on the displayed frame.** The anim tick keeps a per-actor
  position ring (`+0x4C`, slot 0 the live pair, one slot a battle frame),
  so the pairs the frame on screen drew are in RAM two slots down. On the
  action seed's own pass (`0x14` with the yaw counter still on `0x200`) the
  seed's formation recentre (`jal 0x801EFE44` at `0x801E2D44`) has moved
  every combatant since that frame was built, and the image child stands
  them on the ring's slot instead (`RetailBattle::engine_image_ground_snaps`;
  `super_queue_replace_*` `.938` to `.996`). Elsewhere the RAM's pair
  stands, except for the acting party seat in the strike loop
  (below). A struck monster stood on its body pair (reaction clip
  `2..=5` / `0x0B`, not the acting seat) is the exception. The hit's push
  carries it and its pose centroid holds across the two frames, so it
  stands on the RAM's body pair moved by the ring's delta. That
  capture's Gimard is pushed `+11` a frame, and his body pair `(-2, 492)`
  stands at `(-2, 470)` on the frame on screen.
- **A swing committed between the two frames.** In the strike loop
  (`0x1E..=0x20`) each clip commit polls the range law and steps the acting
  seat's live pair along the bearing to its target in one pass
  (`FUN_8004AD80`, `0x8004BF7C..0x8004C118`). When the ring ids `+0x1FB` or
  the cursor ring `+0x17A` show a commit inside the display lag
  (`RetailBattle::displayed_recommit`), the frame on screen still shows the
  previous swing on the pair before the step. The image child moves the
  acting party seat onto the ring's pair **after** the camera is aligned on
  the RAM's ground (`RetailBattle::engine_image_displayed_seats`,
  `LEGAIA_BATTLE_DISPLAYED_SEAT`), so the framing keeps what the RAM's
  ground arms. `rim_elm_gimard_victory`'s Vahn shows the `0x0F` swing at
  cursor `144` on `(12, -217)`, while the RAM holds the `0x0E` commit on
  `(3, -154)`. Stood there before the alignment,
  the body moved the framing too (`.870`).
- **A swing that moved the seat inside the lag.** The strike loop and the
  hit move the acting party seat on one swing as well, with no commit in
  the window: the clip-end root step (`FUN_80047430`, `0x80047950` /
  `0x80047A68`) reads the entry's `+0xE`, `0` on the swings and arts these
  captures play, so nothing the replay poses moves the pair. Wherever the
  ring's displayed pair differs from the live one, the image child stands
  the seat there the same way. `battle_ropeway_party_vahn_slash_kick_mid`'s
  Vahn backs off his struck target `(111, -285)` -> `(119, -303)` ->
  `(122, -310)` on one `0x0F` swing;
  `battle_melee_hit_spark`'s follows Gimard `+5` a frame on Somersault,
  and `battle_vahn_tri_somersault_super` reads `.987`
  to `.997`.
- **A monster strike that moved inside the lag on the clip it showed.** A
  monster in the strike loop whose displayed clip is the RAM's (no commit
  in the window, not a walk on the clock) but whose live pair the ring
  shows elsewhere stands on the ring's pair the same way
  (`RetailBattle::displayed_monster_strike_seat`).
  `battle_jou_cort_181_strike`'s idle committed on the displayed pass and
  the loop's passes since backed Cort off his target: `(-201, 530)`
  displayed against `(-206, 546)` live. The
  `10`-unit yaw its child peaked on past the walk back was that body.
- **The struck body.** A hit's push carries its target through its reaction,
  and the ground snap stands it on the body pair, from which the child takes
  the live pair by the centroid of its own pose. A frame of the reaction off
  retail's puts the whole body off with it. The target therefore takes the
  ring's displayed pair as well, after the alignment, in the strike loop and
  in a monster special's `0x2B..=0x2D` (`RetailBattle::displayed_target_seat`).
  `battle_melee_hit_spark` reads `.977` to `.999`, `battle_deene_lapis_strike`
  `.979` to `1.000`, `battle_noaru_slippery_v2_strike` `.986` to `.998`.
- **After-image ghosts on the displayed frame.** The ghost walk
  ([`FUN_80049348`](../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348))
  re-poses each ghost from the history ring's cursor `+0x17A` and live pair
  `+0x4C` at `step` and `2 * step` slots back, and a replay's ring is its
  own clock: it runs the engine's frame step where the capture's passes ran
  another, so the walk's depths reach other keyframes of the swing. The
  image child seats each party seat's two ghosts from the capture's ring,
  two slots down for the display lag, on the capture frame
  (`RetailBattle::ghost_ring`, `LEGAIA_SEAT_GHOST_RING`,
  `World::seat_battle_ghost_ring`), when the ring holds the clip the body
  plays. `battle_melee_hit_spark`'s Vahn ran step-`3` passes, so his
  displayed ghosts stand at cursors `80` / `56` where the step-`2` replay's
  read `84` / `68`. A depth whose ring id fails
  the walk's gate is seeded undrawn and closed on the replay's ring
  (`World::close_battle_ghost_ring`): `battle_vahn_tri_somersault_super`'s
  art begins one slot past the walk's first depth, so retail draws one
  ghost where the replay, its art committed earlier on its own clock, drew
  two. A monster's ring id is
  `record[+0x77] + 0x10`, not a clip, so a monster seat's depths are seated
  where the clip-record ring `+0x234` holds the entry the displayed frame
  shows, resolved through the record's entry array as the displayed clip is.
  `battle_nilboa_gi_delilas_strike`'s walker had cut its live pair back at a
  loop end inside the walk's depths, so retail's two ghosts trail the body by
  pairs the replay's ring, begun on the seat, never held;
  over the battle states seventeen others rise, Jewel Beam's Orb `.951` to
  `.996` and the Tail Fire Gimards `.984` / `.978` to `.990` / `.987`, and
  none falls.
- **Heading.** On a capture past the end signal each placed combatant takes its
  heading `+0x46` (a `:facing` field after `:x:z`). The attack band's recompute
  stores it every frame of a swing and nothing turns the actor back, so the
  member who struck last stands facing its target, and case 6's battle-over yaw
  is `0x800 - actor[+0x46]`. A capture of a running fight keeps the engine's
  own headings, which its replayed rounds set - except for a combatant whose
  turn the capture holds spent ([combatants that had already acted](battle-walks.md#combatants-that-had-already-acted)).
  It sits the replayed round out, so nothing restores the heading its earlier
  turn left, and it takes the captured one. The action's target does so only
  until the first strike lands, since the hit turns it onto the attacker
  (`0x801EEC34..0x801EECBC`) and the replay makes that turn itself. The turn
  rides the melee kernel `FUN_801EC3E4`, which the anim tick's hit event calls
  partway into the swing (SCUS `0x800478A0`), not the swing's commit: a capture
  on the action's first swing whose target still idles in the RAM has not been
  turned (`battle_ropeway_party_gala_flying_knee_mid`: Gala on `0x0E` at cursor
  `2`, the Killer Bee on the `2592` its own last turn left; `image` `.539` to
  `.598`).

  The heading moves the approach. The range law `FUN_8004E2F0` measures the
  attacker's live pair against the target's body pair, which is the live pair
  plus the facing-rotated pose centroid. `player_steal_skeleton_pre`'s target
  skeleton stands at `0x900`, turned by its own swing at Vahn a turn earlier.
  Faced at the default `0x800`, its centroid sat a few units nearer and Vahn
  walked one root-motion step past retail's stop. The strike framing (case 7)
  then aimed at a pair `30` units off, and the near-camera ghost pass, which
  measures from the framing's point, left the skeleton solid where retail ghosts
  it: `camera` `.852` to `.976`, `image` `.603` to `.786`. Seeding every
  combatant's heading, the target included after the strike, moves the corpus
  both ways: `rim_elm_gimard_victory`'s Gimard, struck twice, reads `.792` seeded so, `.909` without.

  A [replayed cast](battle-casts.md#replayed-casts) runs no earlier round at all: it is
  dispatched at the fight's first prompt. Every heading the cast itself does
  not write is then one nothing restores, so each placed combatant takes its
  captured heading except the caster (the cast's `0x28` recomputes it from
  the target bearing) and the cast's targets (the target byte's seat, or its
  whole side for `8` / `9`). With the rule `theeder_summon_mid_cast` reads `.867` (`.857` without) and `orb_summon_mid_cast` `1.0` (`.995`); it takes
`shiny_refactor_gimard_levelup`'s `camera` down a step while it also seats the cast's target, which the cast has turned.
- **Defeat tint.** A body whose tint state `+0x21C` is the defeat fade takes its
  colour lanes `+0x04` (a `:d<hex>` field). A monster killed earlier has stepped
  them to black and is no longer drawn; without the field a `0`-HP body with
  resting lanes stands in the frame (`noa_levelup_banner`'s results camera sits
  inside the dead Gobu Gobu).
- **A flash still draining.** The cue-group expander `FUN_801E22C8` stamps a
  body's tint blend `+0x0C = 0x2000` beside a non-neutral colour word
  (`0x801E24EC..0x801E24F0`), and once the lanes are home the tint state
  machine drains it `0x20` a vsync. While it is non-zero the tint pass
  `FUN_8004A908` weights the body by it instead of the distance fade
  (`0x8004AA04`), and with neutral lanes that is the body's own colour, so a far
  body draws undimmed. When the flash fired is the replay's own timing, so a
  seat in that phase (`+0x21C == 0`, `+0x04` neutral), party or monster, takes
  its blend, less the display lag's drain (`LEGAIA_SEAT_TINT_BLENDS=slot:blend[:lanes]`,
  `World::seat_battle_tint_blend`). Before that the lanes ease home by `8` a
  vsync under the stamped blend, and a seat still easing takes them taken back
  the same way, over the replay's own ease where its flash fired at another
  time: `battle_menu_rugi_barra_retail`'s Vahn glows yellow at
  `743 / 743 / 280` of a stamp `1023 / 1023 / 0`, and Koru after Gala's
  Lightning Storm holds `0x1A8 / 0x1A8 / 0x357` where the screen, six vsyncs
  back, drew `0x178 / 0x178 / 0x387` (the replay stood at `0x190`;
  `koru_pre_*` `.9196` to `.9988`, a sweep of the lag reading `.9274`, `.9988`
  and `.9470` at `4`, `6` and `8`). Monster seats draining a hit's blend take
  it the same way (`battle_jou_zenoir_v3_strike` `.9119` to `.9996`,
  `koru_*_mid_cast` `.925` to `.975`..`.987`). `taiku_topaz_pre_hyper_heal` holds `0x17C0`
  on all three seats and reads `.991` to `1.0`, `rugi_berserker_3_pre_spore_gas`
  `.994` to `1.0`. On `battle_taiku_topaz_hyper_heal_mid_cast` (`.988` to `.977`)
  retail draws far Vahn with the near-camera ghost's mode bits, which the
  engine's frame does not raise, and undimmed he stands out brighter than the
  dimmed body did. This is a harness seat.
- **A bystander dim still easing.** A clip commit whose header byte `+0x87` is
  set raises the dim arm (`+0x21C = 1`) on every live body but the actor and
  its target (`FUN_8004E13C`), and `FUN_80050120`'s arm 1 eases the lanes
  toward `0x20` a channel at scale `4` under weight `0x1000`: `32` lane units a
  vsync. How long ago that commit ran is the replay's own timing, so a seat in
  the arm takes its lanes walked back the display lag toward the neutral
  `0x200` (`LEGAIA_SEAT_DIM_LANES=slot:blend:lanes`, `World::seat_battle_dim`,
  `ram_read::displayed_dim_lanes`). A walk that reaches neutral exactly puts the
  commit on the lag's edge, where the frame may predate the dim, and seats
  nothing. A walk that runs past it puts the commit after the displayed frame,
  which drew the body undimmed: the seat stands it in the decay arm with its
  lanes home and no blend (`DIM_PREDATES_BLEND`).
  `battle_nilboa_aluru_v2_aluru_cannon_mid_cast` holds its two ghost Alurus at
  `0x180`, four vsyncs of dim, behind a longer lag; the state's older ordering
  table (`ot-soft`, record 1) draws their packets in their own colours
  (`0x808080`, `0x4F794F`, `0x497949`: the green-lit ribbons) where the RAM's
  record 0 draws the dim's flat `0x606060`, which the replay had drawn too.
  `battle_ropeway_orb_heal_mid_cast` holds `0xC0` on the three party
  seats and its displayed table ghosts Vahn and Gala in a flat `0x4F`: seated
  seven vsyncs back (`0x1A0`) it reads `exact` `.8850` to `.9917`,
  `battle_cave01_theeder_thunderbolt_mid_cast` `.9649` to `.9999`,
  `battle_dolk_drake_ghost_windhash_mid_cast` `.9909` to `.9993`, and no other
  battle still moves. `LEGAIA_DIAG_S4_NO_DIM_LANES` turns it off.
- **A fixed-colour arm still easing.** The arms `3`, `4` and `6..=10` of
  `+0x21C` ease each lane toward the arm's colour at `8 * scale` lane units a
  vsync (the scales of `battle_formulas::colour_arm`) under weight `0x1000`,
  and when a module raised the arm is its own timing. A seat in one of them
  takes its lanes walked back the display lag away from the arm's colour, a
  lane already on it staying (`LEGAIA_SEAT_ARM_LANES=slot:lanes`,
  `World::seat_battle_arm_lanes`, `ram_read::displayed_arm_lanes`). Power Up's
  arm 1 raises the soft red `7` on its caster: `battle_nilboa_neo_grude_power_up_mid_cast`
  holds `928 / 96 / 96`, the screen drew `864 / 160 / 160` eight vsyncs back
  (a sweep of the red lane in steps of `8` peaks there alone, `.9457` at
  `856`, `.9995` at `864`, `.9359` at `872`), where the replay stood at
  `832`: `exact` `.9995`, and no other battle still moves.

## HUD glides the capture had landed

The battle HUD's plates rise over sixteen vsyncs from the action seed
(`FUN_801D9BBC`'s records at `ctx[+0x11B4]`; a landed record reads
`total == 0`). A seat placed on its captured ground skips the approach retail
spent that time on, so a drive can reach an attack capture's phase with the
engine's plates still mid-rise while retail's had long since landed
(`battle_gaza2_park_0x19_summon_melee`, `player_steal_skeleton_pre`).

- **All landed.** When every retail record has landed, the image child lands the
  engine's at the capture (`LEGAIA_SEAT_HUD_GLIDES_LANDED`,
  `BattleState::land_battle_hud_glides`).
- **Still in flight.** A record in flight seats its widget instead
  (`LEGAIA_SEAT_HUD_GLIDES`, `World::seat_battle_hud_glide`, the cluster's age
  on the host's HUD). Its target seat (`+0x04` / `+0x06`) names the widget:
  `(16, 12)` the actor plaque, `(16, 192)` the readout bar, another seat on the
  bar's row the target plaque, `x = 168` the combo cluster's anchor. Its
  `elapsed` byte, less the display lag, is how far the displayed frame shows it
  (`FUN_801D9BBC` adds the frame step a pass, so the byte counts vsyncs).
- **Closing.** The Done band's closing glides land off screen: `(16, -26)` the
  actor plaque, `(16, 234)` the bar (or the AP bar beside an AP plate on
  `(328, 172)`), another `x` on row `234` the roster panels
  ([battle-hud](../../subsystems/battle-hud/action-phase.md#action-phase-records)). They
  belong to the action before the capture's, which the replay reached on its
  own history, so the child also names what they carry
  (`LEGAIA_SEAT_HUD_CLOSE`, `World::seat_battle_hud_close`): the finished actor
  `ctx[+0x13]`, still set through the next actor's `0x0A`, and the bar's member
  `ctx[+0x20]`. This is a harness seat. The three `*_pre_*` monster-cast states
  it moves read their bottom rows off it; the two Slippery states, whose replay ends on the same
  Spirit turn retail's did, gain theirs from the game-side close alone.
- **The combo cluster leaving.** The `0x51` close sends the cluster's anchor
  (record 80) back from `(168, 168)` to `(328, 168)`, and the readout pass
  `FUN_801E805C` draws the cluster off it while `ctx[+0x271]` is non-zero
  (`0x801E88E0..0x801E88E8`): `DAMAGE` on a hit count `ctx[+0x273]` of one,
  `HIT` / `TOTAL` otherwise, over the value `DAT_8007BD14`. The glide outlives
  the action, so the next actor's `0x0A` still shows the label leaving at the
  right edge, and a replay that starts on that actor never counted the hits.
  The child names them (`LEGAIA_SEAT_COMBO_CLOSE=hits:total`) and seats a
  closing cluster on the glide's elapsed. This is a harness
  seat.

**Landed on the frozen pass.** A table that reads every record landed is not
proof the frame on screen shows them landed: the displayed frame is two frame
steps older than the RAM. The stepper retires a record by clearing `total`
alone and never writes the snap's `elapsed`
([battle-hud](../../subsystems/battle-hud/round-glides.md#a-retired-record-keeps-its-last-elapsed)),
so a retired record still names its target, its start and the `elapsed` of
its last in-flight pass. The two ordering tables decide whether that pass is
the older table's: the table being built draws the widget at rest, the older
one draws its sprites displaced by exactly the glide's offset at that
`elapsed` (`total` bounded by the snap rule to `elapsed + 1 ..= elapsed +
step`). A record two or more sprites confirm is seated at that `elapsed` less
one frame step (`landed_glide_pool_seats`), on top of the landed seat.
`delilas_gi_spirit_artifact` reads plaque, AP bar and AP plate retired at `13`;
the older table draws the plaque eight pixels above its seat, the bar eight
below and the plate twenty-three right - thirteen of sixteen - and the frame
on screen shows ten. `battle_noa_miracle_art_combo`'s
plaque and bar are the same case. A record both tables
draw at rest landed before the older table was built and stays landed; the
one capture the tables cannot place is one saved on the pass right after the
landing pass, where the displayed frame still shows the last in-flight
`elapsed` and both tables draw the rest seat.

The yaw counter places that capture for the two widgets the action seed
raises on the Attack arm's pass (`attack_arm_glide_seats`). The seed stores
state `0x14` and the counter's `0x200` rung and raises the readout bar for a
party target on the same pass (`0x801E2F14..0x801E2F44`), the actor plaque
opening beside it; every later pass adds its step to each `elapsed` and
drifts the counter by `(step * 4) / 3` (`0x801E29E4..0x801E2A24`). So in the
approach and strike states (`0x14`, `0x19`, `0x1E`) the counter's distance
from the rung counts the passes since the raise, walked back over the
history's steps, and the frame on screen drew both at the elapsed those
passes less the newest two had built. `battle_nilboa_aluru_v2_strike` reads
the counter at `0x212` (nine step-`2` passes), bar and plaque retired at
`14` with both tables at rest, and the screen shows them six and five pixels
short of their seats.

The target plaque (record `0x51`, `x = 304 - w` on both seats, row `234` to
`192`) rises on the same pass: every category arm of the seed falls into
`FUN_801E6D84` (`jal` at `0x801E3028`), which raises the actor plaque and,
for a monster target, the target plaque in one call. So the walk seats it
beside the actor plaque (`target_plaque_rise`):
`battle_jou_party_gala_guillotine_open` retires both at `15`, and the screen
holds the plate three rows short of its seat.

A cast's seed raises the same pair off the seed's own rung. Every seed clears the
glide table and stores the counter's `0x800` rung in that call's delay slot
(`0x801E2CEC..0x801E2CF8`), and only the Attack arm overwrites it with `0x200`. A
`--watch` film of Gomboo's Steal reads records `0` / `1` cleared and spawned on the
seed pass and retired eighteen vsyncs on in `0x6E`, so
`battle_map01_gomboo_steal_mid_cast`'s counter `0x81C` (seven step-`3` passes) places
the three-pixel shortfall the screen shows on the last in-flight pass. The engine's
replay raises them on its own seed and its frame already draws them on retail's rows.

A Spirit / Item band and the capture-class band time their plaques off the
backdrop weight instead (`spirit_band_glide_seats`). The band's pre-arm (or the
capture route's cast begin) raises the action latch `ctx[+0x243]`, and from
that pass the depth-cue pass `FUN_80050120` adds `step << 6` to the backdrop
pair's `+0x78` while the plaques rise over the same vsyncs:
`battle_jou_vera_v3_heal_mid_cast` holds both plaques in flight at `15` beside
weight `960`, fifteen vsyncs. `battle_deene_garnet_heal_mid_cast` is the case
the tables cannot place: both plaques retired at `13`, both tables drawing them
at rest, weight `0x500` (twenty vsyncs: the `13`, its step-`3` landing pass and
the step-`4` pass the capture froze in). The weight less the display lag is the
rise's age on screen, and a weight on a ceiling seats nothing. It is a
harness seat: the replay's own `0x3D` waits out a longer idle than retail's, so
its plaques have landed.

The roster panels a monster's party-wide seed raises (records 6 / `0x4E` / `0x4F`,
seat B row `168` from `234`) open on the actor plaque's pass, so the same seat
times them; inside an action the image child lands a `(x, 168)` seat on the
action's panels glide rather than the round prompt's. The game-code half is the
glide itself ([battle-hud.md](../../subsystems/battle-hud.md)):
`battle_nilboa_koru_dead_end_crisis_mid_cast` reads `.933` to `.998`, the panel
nine rows short of its seat on both sides.

A Spirit turn's AP bar and AP plate are seated by value as well as by glide
(`LEGAIA_SEAT_SPIRIT_GAUGE`, `spirit_gauge::retail_spirit_gauge`): the bar's
width off its widget's `+0x0E` (taken back across the display lag while the
band grows it past the AGL seed) and the plate's value off its `+0x10`. A
replay reaches the band with its own sizing
(`delilas_gi_spirit_distortion_v3`: the engine's bar drew some sixty pixels
short of retail's `199`).
The seat holds past the band too: the teardown's mode-`1` close keeps both
records (seats swapped) on the widgets into the next action's `0x0A`, and which
member's Spirit turn closed last is the replay's turn order, not retail's. The
pre-cast stills `chitei2_cort_pre_mystic_circle`,
`nilboa_rock_lizard_pre_earthquake` and `rugi_rogue_pre_rogue_wind` drew
another member's bar (`283` / `263` / `260` against retail's `262` / `282` /
`227`) until the closing widgets were read as well.

A menu capture can be younger than the display lag outright.
`arts_input_start_gala_nail` was saved on the pass that pressed `Command`: the
RAM holds the arts entry `0x50` with every glide record at `elapsed 0` (the
`Auto` / `Command` chips leaving from their rest seats, the directional chips
arriving), while the frame on screen is still the `Auto | Command` prompt at
rest. When the table holds records and each one's `elapsed` is under the
display lag, every glide was spawned after the displayed frame was built, so
the image child drives to the surface before it - the prompt `0x78` under
Select Attack `0` (`RetailBattle::displayed_menu_flow`, `image_drive`) - and
lands its glides. The `phase` channel still scores the RAM's `0x50`.

The second limit: a replayed cast or strike reaches its phase on its own
clock, which the raise does not share:
`nivora_duel_mid_blazing_slash` holds plaque and bar ten vsyncs into the raise
(six on screen), and `battle_melee_hit_spark`'s cluster is twelve vsyncs into
its slide (eight on screen), which leaves it off the right edge.
