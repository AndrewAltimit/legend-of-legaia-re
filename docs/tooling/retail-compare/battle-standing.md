# Battle states: where the combatants stand

Part of the [retail comparison corpus](../retail-compare.md): the positions, headings, colours and
HUD glides that a battle capture holds from earlier rounds, and how they are copied to the
replayed fight.

<a id="where-the-combatants-stand"></a>

## Positions of the combatants

Retail does not move anybody home after an action
([battle-action.md](../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)),
so in a capture of a running fight the combatants are wherever earlier rounds left them.
`zora_glare_petrify_pre`'s Zora casts from `(649, -47)`, beside the party, and the Delilas duels'
monsters are at the party's row. Every framing case of the battle camera aims at those positions:
case 6 at a caster, case 0 at a member, case 9 at the formation box.

### Ground

The first battle tick puts every combatant on its captured live pair `+0x34` / `+0x38`
(`RetailBattle::seeded_ground`, passed as the `:x:z` tail of each `LEGAIA_BATTLE_BARS`
entry).
This applies to every plan except an opening capture, which is sampled before any round ran. The
acting seat is placed too, even on a captured Attack whose pair is a point on the walk that the
drive replays, because the walk ends at its target from any starting point.

### A party strike before its first swing

The captured pair of a party attacker is the point where its walk and the strike loop's
first commit step left it. That is within reach of the target, so state `0x14`'s range poll
would skip the walk and the loop would start some frames early.

While the first swing has not committed (`+0x1D9` still `0`) and the position ring still has the
walk (ring id `1`), the attacker is therefore put on the ring's pair in the slot just older than
the walk: the seed pass `0x0C`, after its recentre (`RetailBattle::approach_start`). The walk's
arrival then depends on the target's body pair, which its idle sway moves by tens of units. The
drive sets the target's idle loop to the cursor that the ring holds for the pass that entered the
seed, once, on the first tick on which the driven seat is in `0x0C` (`ActionSteer::approach_idle`,
token `i<seat>/<cursor>`).

`battle_rikuroa_party_vahn_chain_open` then matches every position in retail's ring: two
walk steps
`(-206, -384)` to `(-167, -310)` to `(-128, -237)`, and the first commit's step back to
`(-128, -258)`. Past the first swing the captured pair stays, because the whole walk replayed
under a later capture scores lower (`battle_ropeway_party_vahn_slash_kick_mid`: `.375`, against
`.676` with the pair kept).

### Positions on the displayed frame

The displayed frame is two passes older than the RAM. The anim tick keeps a per-actor position
ring (`+0x4C`, slot 0 the live pair, one slot a battle frame), so the pairs with which the
displayed frame was drawn are in RAM two slots further back. The image child uses the RAM's
pair by default and the
ring's pair in the cases below. Except on the action seed's pass and for a struck monster, the
move is made after the camera is aligned on the RAM's ground
(`RetailBattle::engine_image_displayed_seats`, `LEGAIA_BATTLE_DISPLAYED_SEAT`), so the
framing still follows from the RAM's ground.

| Case | Who is moved | Example |
|---|---|---|
| **The action seed's own pass** (`0x14` with the yaw counter still on `0x200`): its formation recentre (`jal 0x801EFE44` at `0x801E2D44`) has moved every combatant after that frame was built | everyone (`RetailBattle::engine_image_ground_snaps`) | `super_queue_replace_*` `1.000` |
| **A swing committed inside the lag.** In the strike loop (`0x1E..=0x20`) each clip commit polls the range law and steps the acting seat's live pair along the bearing to its target in one pass (`FUN_8004AD80`, `0x8004BF7C..0x8004C118`). The ring ids `+0x1FB` or the cursor ring `+0x17A` show it (`RetailBattle::displayed_recommit`) | the acting party seat | `rim_elm_gimard_victory`'s Vahn shows the `0x0F` swing at cursor `144` on `(12, -217)`, while the RAM has the `0x0E` commit on `(3, -154)`. Moved before the alignment, the body changed the framing too (`.870`) |
| **A swing that moved the seat without a commit.** The clip-end root step (`FUN_80047430`, `0x80047950` / `0x80047A68`) reads the entry's `+0xE`, `0` on these swings and arts, so the replay never moves the pair | the acting party seat | `battle_ropeway_party_vahn_slash_kick_mid`'s Vahn backs off his target `(111, -285)` -> `(119, -303)` -> `(122, -310)` on one `0x0F` swing; `battle_melee_hit_spark`'s follows Gimard `+5` a frame on Somersault; `battle_vahn_tri_somersault_super` `.994` |
| **A monster strike that moved on the clip it showed** (no commit in the window, not a walk) | the monster (`RetailBattle::displayed_monster_strike_seat`) | `battle_jou_cort_181_strike`: Cort backed off his target, `(-201, 530)` displayed against `(-206, 546)` live; its child had scored best `10` yaw units past the walk back, and this was the cause |
| **A struck monster on its body pair** (reaction clip `2..=5` / `0x0B`, not the acting seat): the hit pushes it, and its pose centroid is constant across the two frames | the monster, on the RAM's body pair moved by the ring's delta | `super_queue_replace_*`'s Gimard is pushed `+11` a frame; his body pair `(-2, 492)` is at `(-2, 470)` on the displayed frame |

In the strike loop and in a monster special's `0x2B..=0x2D` the target of the hit also takes the
ring's displayed pair, after the alignment (`RetailBattle::displayed_target_seat`). The ground
snap puts it on the body pair and takes the live pair by the centroid of its own pose, so a
reaction one frame off retail's would move the whole body. `battle_melee_hit_spark` and
`battle_deene_lapis_strike` read `1.000`, `battle_noaru_slippery_v2_strike` `.999`.

### After-image ghosts

The ghost walk
([`FUN_80049348`](../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348))
poses each ghost from the history ring's cursor `+0x17A` and live pair `+0x4C` at `step` and
`2 * step` slots back. A replay's ring follows the engine's frame steps, so at these depths
it has other keyframes of the swing. The image child sets each party seat's two ghosts from
the capture's
ring, two slots further back for the display lag, if the ring has the clip that the body
plays
(`RetailBattle::ghost_ring`, `LEGAIA_SEAT_GHOST_RING`, `World::seat_battle_ghost_ring`).
`battle_melee_hit_spark`'s Vahn ran step-`3` passes, so his displayed ghosts are at cursors `80` /
`56` where the step-`2` replay's read `84` / `68`.

- **Undrawn ghosts.** If the ring id at a depth fails the ghost walk's test, that ghost is
  seeded as undrawn and disabled in the replay's ring (`World::close_battle_ghost_ring`).
  `battle_vahn_tri_somersault_super`'s art
  begins one slot past the walk's first depth, so retail draws one ghost, and the replay, whose
  art committed earlier, drew two.
- **Monsters.** A monster's ring id is `record[+0x77] + 0x10`, not a clip, so its ghosts
  are set if the clip-record ring `+0x234` has the entry that the displayed frame shows,
  resolved
  through the record's entry array as the displayed clip is. `battle_nilboa_gi_delilas_strike`'s
  walker had cut its live pair back at a loop end inside the walk's depths, so retail's two ghosts
  trail the body by pairs that the replay's ring never had. Seventeen other battle states
  score higher with this rule, Jewel Beam's Orb and the Tail Fire Gimards among them, and
  none scores lower.

### Heading

| Capture | Who takes its captured heading `+0x46` (a `:facing` field after `:x:z`) | Why |
|---|---|---|
| past the end signal | each placed combatant | the attack band stores the heading every frame of a swing and nothing turns the actor back; case 6's battle-over yaw is `0x800 - actor[+0x46]` |
| a running fight | nobody by default | the replayed rounds set the headings |
| the same, turn already taken | [combatants with a finished turn](battle-walks.md#combatants-that-had-already-acted) | they do not act in the replayed round, so nothing restores the heading |
| the same, the action's target | only until the first strike connects | the hit turns it onto the attacker (`0x801EEC34..0x801EECBC`), and the replay makes that turn itself |
| a [replayed cast](battle-casts.md#replayed-casts) | each placed combatant except the caster and any target (the target byte's seat, or its whole side for `8` / `9`) that the cast has already put on a reaction clip | it is dispatched at the fight's first prompt with no earlier round; `0x28` recomputes the caster's heading alone, from the target bearing (`0x801E4334..0x801E43A4`) |

- **When a hit turns the target.** The turn is part of the melee kernel `FUN_801EC3E4`, which the
  anim tick's hit event calls partway into the swing (SCUS `0x800478A0`), not of the swing's
  commit. In a capture on the action's first swing, a target that is still idle in the RAM
  has not been turned yet (`battle_ropeway_party_gala_flying_knee_mid`: Gala on `0x0E` at
  cursor `2`, the Killer
  Bee on the `2592` that its own last turn left).

- **The heading moves the approach.** The range law `FUN_8004E2F0` measures the attacker's live
  pair against the target's body pair, which is the live pair plus the facing-rotated pose
  centroid. `player_steal_skeleton_pre`'s target skeleton is at heading `0x900`, turned by its own
  swing at Vahn a turn earlier. At the default `0x800` its centroid was a few units nearer, and
  Vahn walked one root-motion step past retail's stop. The strike framing (case 7) then aimed at a
  pair `30` units off, and the near-camera ghost pass, which measures from the framing's point,
  drew the skeleton opaque where retail draws it as a ghost.
- **Not every heading.** Seeding every combatant's heading, the target included after the strike,
  raises some scores and lowers others: `rim_elm_gimard_victory`'s Gimard, struck twice,
  scores `.792` that
  way and `.909` without.

- **Casts.** With the rule `theeder_summon_mid_cast` scores `.867` (`.857` without) and
  `orb_summon_mid_cast` `1.0` (`.995`). It lowers `shiny_refactor_gimard_levelup`'s `camera` by a step
  if it also covers a target that the cast has turned. A target that is still idle in the
  RAM has not been turned. In `flute_lippian_midcast` and `flute_spikefish_midcast` the
  Gobu Gobu's heading is `2138` and `2136`. A newly seeded seat has `0x800`, which draws
  the whole body a few degrees off.

### Colours and tints

The tint state `+0x21C` of a body eases its colour lanes `+0x04` and blend `+0x0C`. The
replay starts these phases at other times than retail did, so the capture's values are
copied, less the display lag:
- **Defeat fade.** A body in this state takes its colour lanes (a `:d<hex>` field). A
  monster killed earlier has faded to black and is no longer drawn. Without the field, a
  `0`-HP body with neutral lanes appears in the frame (`noa_levelup_banner`'s results
  camera is inside the dead
  Gobu Gobu).
- **A flash that is fading** (`LEGAIA_SEAT_TINT_BLENDS=slot:blend[:lanes]`,
  `World::seat_battle_tint_blend`). The cue-group expander `FUN_801E22C8` sets a body's blend
  `+0x0C = 0x2000` beside a non-neutral colour word (`0x801E24EC..0x801E24F0`). The lanes
  first return to neutral by `8` a vsync under that blend, and the tint state machine then
  lowers the blend by `0x20` a vsync. While it is non-zero the tint pass `FUN_8004A908`
  weights the body by it instead
  of the distance fade (`0x8004AA04`), so a far body is drawn undimmed. Any seat in that phase
  (`+0x21C == 0`), party or monster, takes its blend less what it lost during the lag, and
  its lanes if they are still easing.
- **A bystander dim that is easing** (`LEGAIA_SEAT_DIM_LANES=slot:blend:lanes`,
  `World::seat_battle_dim`, `ram_read::displayed_dim_lanes`). A clip commit whose header byte
  `+0x87` is set sets the dim state (`+0x21C = 1`) on every live body but the actor and its
  target
  (`FUN_8004E13C`), and `FUN_80050120`'s arm 1 eases the lanes toward `0x20` a channel at scale
  `4` under weight `0x1000`: `32` lane units a vsync. The lanes are walked back toward the neutral
  `0x200`. If they reach neutral or run past it, the displayed frame drew the body undimmed, 
  and the harness puts it in the decay state with neutral lanes and no blend
  (`DIM_PREDATES_BLEND`). If the result is exactly neutral, the lanes have eased only
  during the lag's passes, so the displayed pass was drawn before the first ease. The dim
  state with neutral lanes at full weight would draw a flat `0x80` on every packet, which
  the screen does not show
  (`battle_jou_spoon_v3_hyper_heal_mid_cast`: `.9998` undimmed, `.8644` flat, `.9302` on the
  RAM's lanes; `battle_bubu2_spoon_heal_mid_cast` `.9996` from `.9675`).
  `LEGAIA_DIAG_S4_NO_DIM_LANES` turns this off.
- **A bystander dim that landed inside the lag** (`ram_read::dim_commit_dated_lanes`). Lanes on
  their home `0x80` do not say when they got there, but the acting seat's clip-record ring
  (`+0x234`) and cursor ring (`+0x17A`) do: the live clip, if its entry raises the dim
  (`+0x87`, read at `0x8004BE18`), committed on the oldest slot of its run, at cursor `0`. The
  lanes eased `32` a vsync on each pass after that one, on each pass's own step, so the displayed
  frame drew the lanes of the passes from the commit to its own. The date is used only where it
  gives back the RAM's lanes and the commit is older than the displayed pass: on the displayed
  pass itself the stills disagree on whether the commit's pass drew its first ease.
  `battle_jou_orb_v3_grand_beam_displayed_pass` has the two dimmed Orbs on `0x80` four step-`3`
  passes after Grand Beam's commit, and draws them at `0x140` (`image` `.9652` to `.99999`).
  `LEGAIA_DIAG_NO_DIM_COMMIT_DATE` turns this off.
- **A fixed-colour arm that is easing** (`LEGAIA_SEAT_ARM_LANES=slot:lanes`,
  `World::seat_battle_arm_lanes`, `ram_read::displayed_arm_lanes`). The arms `3`, `4` and `6..=10`
  of `+0x21C` ease each lane toward the arm's colour at `8 * scale` lane units a vsync (the scales
  of `battle_formulas::colour_arm`) under weight `0x1000`. The lanes are walked back away from
  that colour, and a lane already on it stays.

| State | Values | Score |
|---|---|---|
| `battle_menu_rugi_barra_retail` | Vahn glows yellow at `743 / 743 / 280` of a flash `1023 / 1023 / 0` | |
| `koru_pre_*`, after Gala's Lightning Storm | Koru has `0x1A8 / 0x1A8 / 0x357`; the screen, six vsyncs back, drew `0x178 / 0x178 / 0x387`; the replay was at `0x190` | `.9274`, `.9988`, `.9470` at a lag of `4`, `6`, `8` |
| `battle_jou_zenoir_v3_strike`, `koru_*_mid_cast` | monster seats with a fading hit flash | `.9996`; up to `.987` |
| `battle_bylon_gimard_v2_strike` | every seat's blend `0` on neutral lanes; the replay's own flash still had `0xA0` on three seats, which weights a body by the blend in place of the distance fade. If the blend in the RAM has run out, it is set to zero in the replay too | `.9841` to `1.0000` |
| `taiku_topaz_pre_hyper_heal`, `rugi_berserker_3_pre_spore_gas` | `0x17C0` on all three seats on the first | `1.000` |
| `battle_taiku_topaz_hyper_heal_mid_cast` | retail draws far Vahn with the near-camera ghost's mode bits, which the engine's frame does not raise; without the dim he is brighter than the dimmed body was | down `.011` |
| `battle_nilboa_aluru_v2_aluru_cannon_mid_cast` | two ghost Alurus at `0x180`, four vsyncs of dim, behind a longer lag. The state's older ordering table (`ot-soft`, record 1) draws them in their own colours (`0x808080`, `0x4F794F`, `0x497949`: the green-lit ribbons); the RAM's record 0 draws the dim's flat `0x606060`, as the replay did | |
| `battle_ropeway_orb_heal_mid_cast` | `0xC0` on the three party seats; the displayed table ghosts Vahn and Gala in a flat `0x4F`; seated seven vsyncs back (`0x1A0`) | `exact` `.9923` |
| `battle_cave01_theeder_thunderbolt_mid_cast`, `battle_dolk_drake_ghost_windhash_mid_cast` | dim easing; no other battle still changes | `.9999`, `.9993` |
| `battle_nilboa_neo_grude_power_up_mid_cast` | Power Up's arm 1 raises the soft red `7` on its caster: `928 / 96 / 96` in RAM, `864 / 160 / 160` on screen eight vsyncs back, `832` in the replay; no other battle still changes | `exact` `.9995` (`.9457` at `856`, `.9359` at `872`) |

<a id="hud-glides-the-capture-had-landed"></a>

## HUD glides

The battle HUD's plates rise over sixteen vsyncs from the action seed (`FUN_801D9BBC`'s records at
`ctx[+0x11B4]`; a finished record reads `total == 0`). A combatant placed on its captured
ground skips the approach that took this time in retail. A drive can therefore reach an
attack capture's phase while the engine's plates are still rising and retail's had finished
long before (`battle_gaza2_park_0x19_summon_melee`, `player_steal_skeleton_pre`). The image
child sets the
glides in four cases:

- **All finished.** When every retail record has finished, the child finishes the engine's at the
  capture (`LEGAIA_SEAT_HUD_GLIDES_LANDED`, `BattleState::land_battle_hud_glides`).
- **In flight.** The record sets its widget (`LEGAIA_SEAT_HUD_GLIDES`,
  `World::seat_battle_hud_glide`, the cluster's age on the host's HUD). Its target position
  (`+0x04` / `+0x06`) names the widget: `(16, 12)` the actor plaque, `(16, 192)` the readout bar,
  another position on the bar's row the target plaque, `x = 168` the anchor of the combo
  counter's group of widgets (the cluster). Its
  `elapsed` byte, less the display lag, is how far the displayed frame shows it (`FUN_801D9BBC`
  adds the frame step a pass, so the byte counts vsyncs).
- **Closing.** The Done band's closing glides end off screen: `(16, -26)` the actor plaque,
  `(16, 234)` the bar (or the AP bar beside an AP plate on `(328, 172)`), another `x` on row `234`
  the roster panels
  ([battle-hud](../../subsystems/battle-hud/action-phase.md#action-phase-records)). They
  belong to the previous action, which can differ in the replay, so the child is also given
  their contents (`LEGAIA_SEAT_HUD_CLOSE`, `World::seat_battle_hud_close`): the finished
  actor
  `ctx[+0x13]`, still set through the next actor's `0x0A`, and the bar's member `ctx[+0x20]`.
  Three `*_pre_*` monster-cast states get their
  bottom rows from it (`noaru_barra_v2_pre_multi_cutter`). The two Slippery states,
  whose replay ends on the same Spirit turn as retail, get theirs from the engine's own
  closing code.
- **The combo cluster leaving.** The `0x51` close sends the cluster's anchor (record 80) from
  `(168, 168)` back to `(328, 168)`, and the readout pass `FUN_801E805C` draws the cluster there
  while `ctx[+0x271]` is non-zero (`0x801E88E0..0x801E88E8`): `DAMAGE` on a hit count
  `ctx[+0x273]` of one, `HIT` / `TOTAL` otherwise, over the value `DAT_8007BD14`. The glide
  continues after the action, so the next actor's `0x0A` still shows the label leaving at
  the right edge. A replay that starts on that actor never counted the hits, so the child
  is given them (`LEGAIA_SEAT_COMBO_CLOSE=hits:total`) and
  uses the glide's elapsed. `deene_ironman_pre_jagged_earth`, `taiku_thermo_pre_void_accessories`
  and `chitei2_kemaro_v2_pre_lava_breath` read `1.000`.

### Records that finished inside the display lag

A record that is finished in RAM may still have been moving on the displayed frame, two
frame steps earlier. The stepper ends a record by clearing only `total`
([battle-hud](../../subsystems/battle-hud/round-glides.md#a-retired-record-keeps-its-last-elapsed)),
so the record still has its target, its start and the `elapsed` of its last moving pass.

The two ordering tables show whether that pass is the older table's. The table being built draws
the widget at rest, and the older one draws its sprites displaced by the glide's offset at
that `elapsed` (`total` limited by the snap rule to `elapsed + 1 ..= elapsed + step`). If
two or more sprites confirm this for a record, it is set to that `elapsed` less one frame
step (`landed_glide_pool_seats`) and not to its finished position. A record that both
tables draw at rest stays finished.

Example: `delilas_gi_spirit_artifact` reads plaque, AP bar and AP plate ended at `13`. The older
table draws the plaque eight pixels above its position, the bar eight below and the plate
twenty-three right, thirteen of sixteen, and the displayed frame shows ten.
`battle_noa_miracle_art_combo`'s plaque and bar are the same case.

The tables cannot place a capture saved on the pass right after the last moving one: the displayed
frame still shows the last `elapsed`, and both tables draw the rest position. For these
widgets the age comes from another counter:

- **Attack: the yaw counter** (`attack_arm_glide_seats`). The seed stores state `0x14` and
  sets the counter to `0x200`. On the same pass it opens the readout bar for a party target
  (`0x801E2F14..0x801E2F44`) and the actor plaque. Every later pass adds its
  step to each `elapsed` and moves the counter by `(step * 4) / 3` (`0x801E29E4..0x801E2A24`). In
  the approach and strike states (`0x14`, `0x19`, `0x1E`) the counter's distance from `0x200`
  therefore gives the number of passes since they opened, and the displayed frame drew both
  at the elapsed value of those passes without the newest two.
  `battle_nilboa_aluru_v2_strike` reads the counter at `0x212`
  (nine step-`2` passes), bar and plaque ended at `14` with both tables at rest, and the screen
  shows them six and five pixels short.

- **The target plaque** (record `0x51`, `x = 304 - w` on both positions, row `234` to `192`) rises
  on the same pass. The seed's code for every category calls `FUN_801E6D84` (`jal` at
  `0x801E3028`),
  which raises the actor plaque and, for a monster target, the target plaque, so it is set beside
  the actor plaque (`target_plaque_rise`). `battle_jou_party_gala_guillotine_open` ends
  both at `15`, and the screen shows the plate three rows short.

- **A cast: the seed's own value `0x800`.** Every seed clears the glide table and stores `0x800`
  in that call's delay slot (`0x801E2CEC..0x801E2CF8`), and only the Attack arm overwrites it with
  `0x200`. A `--watch` film of Gomboo's Steal reads records `0` / `1` cleared and spawned on the
  seed pass and ended eighteen vsyncs later in `0x6E`, so `battle_map01_gomboo_steal_mid_cast`'s
  counter `0x81C` (seven step-`3` passes) shows that the three-pixel shortfall is from the
  last moving pass. The engine's replay opens them on its own seed, and its frame already
  draws them on retail's rows.

- **Spirit, Item and capture-class bands: the backdrop weight** (`spirit_band_glide_seats`). 
  The pass before the band (or the cast begin of the capture route) sets the action latch
  `ctx[+0x243]`, and
  from that pass the depth-cue pass `FUN_80050120` adds `step << 6` to the backdrop pair's `+0x78`
  while the plaques rise. `battle_jou_vera_v3_heal_mid_cast` has both plaques in flight at `15`
  beside weight `960`, fifteen vsyncs. `battle_deene_garnet_heal_mid_cast` needs this
  counter: both plaques ended at `13`, both tables draw them at rest, and the weight is
  `0x500` (twenty vsyncs:
  the `13`, its step-`3` finishing pass and the step-`4` pass in which the state was saved). 
  The weight less the display lag gives the age of the rising plaques on screen. A weight
  at its ceiling gives no age and is not used. The replay's own plaques have finished by
  then, because its `0x3D` waits for a longer idle clip than retail's.
  `battle_jou_spoon_v3_hyper_heal_mid_cast` scores `.996` and
  `battle_bubu2_wailing_bird_power_up_mid_cast` `1.000`.

### Roster panels and the Spirit gauge

The roster panels that a monster's party-wide seed raises (records 6 / `0x4E` / `0x4F`, row `168`
from `234`) open on the actor plaque's pass, so the same counter gives their age. Inside an
action the image child applies a `(x, 168)` record to the action's panels glide, not to the
round prompt's. The
glide itself is game code ([battle-hud.md](../../subsystems/battle-hud.md)):
`battle_nilboa_koru_dead_end_crisis_mid_cast` scores `1.000`, with the panel nine rows short on
both sides.

A Spirit turn's AP bar and AP plate are set by value as well (`LEGAIA_SEAT_SPIRIT_GAUGE`,
`spirit_gauge::retail_spirit_gauge`): the bar's width from its widget's `+0x0E` (taken back by the
display lag while the band grows it past the AGL seed) and the plate's value from its `+0x10`. 
A replay reaches the band with other sizes (`delilas_gi_spirit_distortion_v3`: the engine's
bar
was some sixty pixels short of retail's `199`).

The values are also set past the band. The teardown's mode-`1` close keeps both records
(positions swapped) on the widgets into the next action's `0x0A`, and the turn order
decides which member's Spirit turn closed last. `chitei2_cort_pre_mystic_circle`,
`nilboa_rock_lizard_pre_earthquake`
and `rugi_rogue_pre_rogue_wind` drew another member's bar (`283` / `263` / `260` against retail's
`262` / `282` / `227`) until the closing widgets were read as well.

### Menu captures younger than the lag

A menu capture can be younger than the display lag. `arts_input_start_gala_nail` was saved on the
pass that pressed `Command`: the RAM has the arts entry `0x50` with every glide record at
`elapsed 0` (the `Auto` / `Command` chips leaving, the directional chips arriving), while the
displayed frame is still the `Auto | Command` prompt at rest. If the table has records and
the `elapsed` of each is less than the lag, every glide was started after the displayed
frame was built. The image child then drives to the surface before it, the prompt `0x78`
under Select Attack
`0` (`RetailBattle::displayed_menu_flow`, `image_drive`), and finishes its glides. The `phase`
channel still scores the RAM's `0x50`.

### Limit

The time that a replayed cast or strike takes to reach its phase does not match the time of
these glides. In `nivora_duel_mid_blazing_slash` plaque and bar are ten vsyncs into their
rise (six on screen). In `battle_melee_hit_spark` the cluster is twelve vsyncs into its
slide (eight on screen), so it is still off the right edge.
