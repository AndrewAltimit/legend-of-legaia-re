# Battle states: entering the fight

Part of the [retail comparison corpus](../retail-compare.md): what a battle capture holds, and how the seed enters the same fight on the same stream.

A battle capture carries its encounter in RAM, all of it resident while the
fight runs ([battle](../../subsystems/battle.md)):

| Observable | Address |
|---|---|
| party / monster count | battle context `*0x8007BD24`, `+0x00` / `+0x01` |
| command-flow byte, action-state cursor | context `+0x06` / `+0x07` |
| monster ids | formation cell `0x8007BD0C[0..4]` |
| scripted-fight byte | `ctx[+0x287]` (latched from `0x8007BD60 & 0x80`) |
| present party | `0x8007BD10` (1-based roster ids) |
| combatant HP / max / MP / max | actor table `0x801C9370[slot]`, `+0x14C` / `+0x14E` / `+0x150` / `+0x152` |
| camera | the field's rotation / translation globals; `H` is `256` |

The seed replays the fight from a running field and then places it at the
capture's phase. Each step below exists because leaving it out moves a channel
for a reason that is not a port defect:

| Step | What is taken from the capture | Engine side / knob |
|---|---|---|
| [Enter the fight](#seeding-the-fight) | formation cell, present party, stage variant, keep-object-1 byte | `World::force_encounter`, `LEGAIA_BATTLE_STAGE=variant,keep` |
| [Hold a rolling HP readout](#a-rolling-readout-on-the-displayed-frame) | a prompt capture's party readout `+0x172` and bar-step accumulator `+0x10`, where they stand off the live HP | walked back to the displayed frame and stood on at the capture tick, `LEGAIA_BATTLE_READOUT=slot:word:acc` |
| [Seat the capture's order](#the-seat-order-is-the-captures) | formation cells `0x8007BD0C[0..4]` as battle init left them | `EncounterState::seat_pin`, `LEGAIA_BATTLE_SEATS` |
| [Pin the stream](#the-stream-at-the-entry) | nothing - the capture holds the stream at the capture, not at the entry | `LEGAIA_BATTLE_RNG_SEED`, `BATTLE_RNG_SEEDS`, `EncounterState::rng_hold` |
| [Match the image child](#the-image-child-plays-the-same-fight) | - | `LEGAIA_BATTLE_SETTLE`, `LEGAIA_BATTLE_BARS`, `BootSession::fog_render_tick` |
| [Stand the combatants](battle-standing.md#where-the-combatants-stand) | live ground `+0x34` / `+0x38`, heading `+0x46`, tint lanes `+0x04`, a draining blend `+0x0C` | `RetailBattle::seeded_ground`, the `:x:z[:facing][:d<hex>]` tail of `LEGAIA_BATTLE_BARS`, `LEGAIA_SEAT_TINT_BLENDS` |
| [Land the HUD](battle-standing.md#hud-glides-the-capture-had-landed) | glide records at `ctx[+0x11B4]` | `LEGAIA_SEAT_HUD_GLIDES_LANDED`, `LEGAIA_SEAT_HUD_GLIDES`, `LEGAIA_SEAT_HUD_CLOSE`, `LEGAIA_SEAT_COMBO_CLOSE` |
| [Take back double pushes](battle-walks.md#a-push-the-capture-already-holds) | - (measured from the engine's own replay) | `RetailBattle::undrift`, `ground_residual` |
| [Sit out spent turns](battle-walks.md#combatants-that-had-already-acted) | initiative keys `+0x16C` | `RetailBattle::engine_init_keys`, the `:k[<key>]` tail of `LEGAIA_BATTLE_BARS` |
| [Raise the Mystic Shield](battle-walks.md#the-mystic-shield-a-capture-already-holds) | the shield word `_DAT_8007BD84` | `World::raise_mystic_shield`, `LEGAIA_BATTLE_MYSTIC_SHIELD=1` |
| [Seat the per-pass parts](battle-effects.md#parts-a-module-seats-on-every-pass) | the live parts of every record a module seats on every pass | `SummonScene::install_part_snapshot`, `LEGAIA_SEAT_CAST_PARTS` |
| [Stand the effect billboards](battle-effects.md#the-effect-pools-billboards-are-stream-history) | the live effect-pool children `_DAT_8007BD30 + 0x10` | `World::install_effect_child_snapshot`, `LEGAIA_SEAT_EFFECT_CHILDREN` |
| [Land each body's clip](battle-history.md#the-keyframe-each-body-stands-on) | anim node cursor `*(+0x22C) + 0x68`, clip `+0x1D9`, rates `+0x21D` / entry `+0x78` | `World::seat_battle_clip_cursor`, `LEGAIA_SEAT_BATTLE_CLIPS` |
| [Take back landed hits](battle-history.md#hits-already-landed) | this action's damage-number ring pushes `ctx[+0x83C]` / `+0x318`, count `ctx[+0x273]` | `RetailBattle::pre_action_hp` |
| [Hold the last actor's shot](battle-history.md#the-shot-an-earlier-actor-left) | seat `ctx[+0x13]`, its category, target, style `ctx[+0xD]`, depth `ctx[+0x6D0]` | `RetailBattle::prior_framing`, `World::seat_prior_action_framing` |
| [Take back rewards](battle-history.md#rewards-already-granted) | EXP share `gp+0xA04`, stat window, banner element `ctx[+0x26]` | `ungrant_results_rewards`, `ungrant_magic_level_up` |
| [Place the phase](battle-phase.md#placing-the-phase) | command-flow byte `ctx[+0x06]`, cursor `ctx[+0x07]`, seat `ctx[+0x13]` | `SeedPlan` |

<a id="a-rolling-readout-on-the-displayed-frame"></a>

## Rolling HP readout

The bar step `FUN_80047430` moves a quarter of the accumulator `+0x10`,
rounded away from zero, off both the readout `+0x172` and the accumulator
each pass, so `+0x172 - +0x10` stays fixed through a roll and the roll walks
back exactly: each earlier accumulator is the `a` with `a - q(a)` equal to
the later one (of two such, the smaller). The frame on screen is the
double buffer's two passes older than the RAM, and the seat lands ahead of
the capture tick's own pass, which steps the bar once more before the frame
is drawn, so the image child seats the readout three steps back
(`battle_run::displayed_readout`). `battle_menu_rugi_barra_retail` holds
Vahn's readout at `1604` with the accumulator at `-10`; its frame draws
`1595`, the RAM's roll two steps back (`1595, -19` -> `1600, -14` ->
`1604, -10`), where the readout stood on the RAM's words drew `1607`.

## Seeding the fight

The scene is entered through the card-load path and the field settles the same
window a field state does. The fight is entered from a running field, as
retail's was, so the scene's track has started.

- **Formation.** The formation cell is matched against the scene's registered
  MAN rows. A cell no row carries (a fight installed from another table) is
  registered as a formation of its own, carrying the scripted bit, with the
  monster archive's stats for its ids. The bit is read from the byte battle
  setup latched, `ctx[+0x287]`, not from `0x8007BD60 & 0x80` it was latched
  from: the action SM's `0x5A` wipe scans clear that bit at the end of an
  action, so a state saved past the first action reads it clear on a scripted
  fight. Read from the bit, a Muscle Dome leg
  entered as an ordinary fight, and its Hyper Art film's camera stood `78` px
  off retail's through the return (`.748`; `.868` on the latched byte)
  ([`FormationCell`](../../../crates/engine-capture/src/formation_cell.rs)).
  The bosses and duels are such cells (Cort, Zeto, the Delilas duels at
  `jou`, Zora at `town01`), and so is every showcase fight staged on a scene
  whose rows never held it (the summon captures on `map03`). The image child
  registers the same cell through `play-window --battle cell:[s:]ids`, so
  both sides arm the same formation id with the same monsters.
- **Party.** Retail's present list `0x8007BD10` becomes the engine's active
  party. A guest seat, or a battle-id fight whose init re-seeds the trio, is
  not the save window's field party.
- **Stage.** The stage variant `0x8007BD60 & 0x1F` and battle init's
  keep-object-1 byte `0x8007B64B` are stamped
  (`World::seed_battle_stage_variant` / `seed_battle_backdrop_keep_object_1`;
  `play-window` reads both as `LEGAIA_BATTLE_STAGE=variant,keep`). A battle
  capture's player actor is no longer the field walker whose tile names them,
  so both come from the region reader. The second matters: nilboa's Thunder
  Ravine region keeps the backdrop shell's object 1, the horizon mist ribbon.
  The map id `0x80084540` the variant is added to is stamped too
  (`World::seed_battle_map_define`, the third `LEGAIA_BATTLE_STAGE` field):
  a fight start can point it away from the scene the state stands in, and a
  Muscle Dome leg does - the captures stand in `koin1` with the word at
  `0x4C6`, the arena data file, so the stage is the arena backdrop
  (extraction 1225) and not a `koin1` stream.

`World::force_encounter` then arms the row through the ordinary transition -
the path `play-window --battle` takes, including the scripted carrier's
replayed tutorial arm and the carrier's replayed BGM words
([the track word in battle](battle-casts.md#the-track-word-in-battle)). When the mode flips, the retail
combatants' live HP / MP are written over the engine's, and the session is
placed at the capture's phase.

<a id="the-seat-order-is-the-captures"></a>

## Seat order

Battle init reorders a two-species formation on an odd `rand()`
(`FUN_80055B6C`, `0x80055C7C..0x80055D2C`: the other species opens in front),
rewriting the formation cells in place, and battle setup draws each seated
body's opening clip phase (`FUN_800513F0`). A capture stands after both: its
cells hold the order as rolled and its anim nodes the phases as they ran on.
An entry that rolled again would seat the other order half the time and score
the roll, not the port (`enemies` `0.000`, `enemy_hp` `0.500` on a two-seat
fight).

- Both sides hand the entry the capture's ids in seat order
  (`legaia_engine_capture::seat_pin`: `EncounterState::seat_pin` on the
  headless seed, `LEGAIA_BATTLE_SEATS=<hex,hex..>` to the image child).
  `World::enter_battle_from_formation` takes the pin: each id is seated on the
  first authored seat of its species, and neither the roll nor the opening
  phases draw. A played fight never sets it.
- The bodies' phases come from the capture instead
  (`LEGAIA_SEAT_BATTLE_CLIPS`, each anim node's cursor).
- The scene's MAN row is matched on the capture's ids as authored, and failing
  that as the rebuild would leave them (`seat_pin::rebuilt_order`), so a
  capture that holds the rolled order still enters through its row.

## The stream at the entry

Retail's RNG state at the instant its fight began is not in the capture. Its
state at the capture is - the BIOS seed word `0x80009010`
([battle-formulas](../../subsystems/battle-formulas.md#rng-primitive)) - and the
recurrence steps back exactly, so an entry seed `k` steps before it would
replay retail's own draws if the drive took exactly `k` draws to the phase.
No such seed closes: the engine's draw count from the entry to the phase moves
with the stream it is dealt (`noa_levelup_fight_pre`: `545` to `579` over the
first seeds, `447` where the swing lands early), and stepping the capture's
word back by every `k` from `530` to `580` gave no run that drew exactly `k`.
The engine does not draw what retail drew between the two (the intro hold
alone parts them), so the capture's word names no entry. Left
alone, the engine's would be whatever the field settle happened to draw, so
every channel that rides a draw (a monster's pick and target, the battle
camera, the frame) would move whenever a field-side port changed how many
draws it takes.

- The pinned stream is the stream as battle init left it. Init's own
  draws - the species-order roll and each seat's opening clip phase - are
  behind every capture, so the entry takes neither
  ([the seat order](#the-seat-order-is-the-captures)) and the fight's first
  draw is the stream's first.
- A stream whose replay seats a monster the capture does not hold is another
  fight. The gate reads the acting seat alone, so a round ahead of the phase
  that cast Divide or Clone still reaches it, with the twin on the field. The
  search keeps such a run as a fallback while the remaining streams are tried
  (`EngineBattle::seated_monsters` against the capture's seat count), and an
  [undrift](battle-walks.md#a-push-the-capture-already-holds) re-run that seats more than the
  first run did is refused: `battle_map01_green_slime_strike`, a lone Green
  Slime, reached its phase with one slime and its re-run, seeded on other
  ground, had the slime divide two rounds earlier (plaque "Green Slime A").
  `LEGAIA_RC_SEED_TRACE=1` prints the count as `seated=`.
- The world stream is set to a fixed seed just before `World::force_encounter`,
  on the headless seed and in the image child alike (`LEGAIA_BATTLE_RNG_SEED`).
- It is held there at the head of every tick of the field-side intro transition
  (`EncounterState::rng_hold`): the field's NPC programs keep drawing until the
  fight is in battle mode. The hold is applied at the head of a tick, so the
  draws of the tick that opens the fight still reach the fight's stream.
- A capture of something a draw decides is still one realisation of the stream.
  The seeds in `BATTLE_RNG_SEEDS` are tried in order, and the first under which
  the fight is still on, its opening reached a prompt, and the drive or replayed
  cast reached the capture's phase is the one scored. A state no seed satisfies
  keeps the first seed's run, `never reached`.
- Which stream that is, is a search result, and so is a state's pin
  (`BATTLE_RNG_PINS`, tried ahead of the list; `LEGAIA_RC_PIN_SEED` stands in
  for it in a sweep, and the report's `stream` detail names the one used).
  A state is pinned only when its first reaching stream frames the phase
  worse than the baseline holds, or its image child never reaches the phase
  and writes no frame; the pin is then the first stream in list order that
  reaches the phase headlessly, gets a frame from the child, and scores the
  camera, then the frame, no worse. A pin whose state scores the same
  unpinned is dropped.
- The pins are re-searched whenever the draws a seed takes before its phase
  change (a world-stream move, a toggle the seed and the child now share).
  `LEGAIA_RC_NO_PINS=1` runs the corpus with the table dropped, which names
  the states that need one; `LEGAIA_RC_SEED_SCAN=1` (with
  `LEGAIA_RC_SEED_TRACE=1`) runs a state's whole list headlessly instead of
  stopping at the first reaching stream, so one run lists every stream that
  reaches and on which tick; each candidate is then run with its frame under
  `LEGAIA_RC_PIN_SEED`, in list order. A headless reach implies the child's
  only while the two halves replay the fight tick for tick
  ([below](#the-image-child-plays-the-same-fight)). When they parted, the
  `korb3` Gaza park states reached the phase headlessly on stream after
  stream whose child ended the fight elsewhere (`phase gate not met`), and
  their pins were the frame-checked streams that happened to survive it;
  with the halves in step, each reaches on its first stream and needs none.
- A capture past the end signal also wants retail's win pose. The results
  sequencer draws it from the stream (`victory_pose_id`), and the results camera
  is that pose's own script (`battle_over_script`). The pose actor's latched
  `+0x1DB` is read (`RetailBattle::win_pose`); a seed that reaches the phase on
  another pose is kept only as the fallback, and the remaining seeds are tried
  for one that draws retail's (`noa_levelup_banner`). When none does, the
  fallback's stream runs again with retail's pose seated over the pick
  (`RetailBattle::pose_seat`, `BattleState::forced_victory_pose`), as retail's
  held-button select stands over it after the pick's two draws: a change of
  frame pacing that finishes the replayed fight on other streams no longer
  turns the shot (`battle_jou_gala_finisher_hold_retail`, whose reaching
  streams all drew `0x11` or `0x12` for Gala's `0x14`: `.994` seated, `.600` without).
- The pose stands on the capture's seat. The results sequencer poses the
  acting slot `ctx[+0x13]` the victory arm left (the member who finished the
  fight), and a drive that seats the capture's beaten monster at the HP it
  reads lets whichever member acts first close the fight: in
  `noa_levelup_banner` that was Gala, whose pose framed another shot
  (`camera` `.995`, `image` `.942`) where retail's Vahn poses. The drive
  seeds the capture's seat as the pose seat (`BattleState::forced_victory_seat`,
  primed by `BattleDrive::prime`), and the state reads `1.000` on both. A
  harness seat: the engine's own pose pick is unchanged.

<a id="the-image-child-plays-the-same-fight"></a>

## Image child

The frame is only evidence about the state the channels scored if the
`play-window` child replays that fight tick for tick. These couplings make that
true:

| Coupling | Why it matters | Mechanism |
|---|---|---|
| Settle before arming | An encounter armed at boot owns the first tick, so the scene's entry scripts never run. On an overworld that leaves the ambient-particle gate clear, and the emitter that draws the stream once a frame never draws | The child settles `SETTLE_TICKS` first (`LEGAIA_BATTLE_SETTLE`) and installs the fight's roster after the settle, since a scripted duel's entry can re-seat the party |
| Fog render step | It is not presentation-only: it writes the live count and depth view the next tick's spawns read, and a spawn draws the stream | The headless seed runs `BootSession::fog_render_tick` after every tick; the child is tick-locked (one tick per redraw) |
| Field VRAM effects | A cross-context CLUT-cell fade (`CC <id> 61 ..` with a frame count) halts the context that issued it until its last row is written, and the fades are stepped from the hosts' VRAM pass | The headless seed runs `BootSession::field_vram_tick` after every field tick, and the child's settle loop does the same |
| Mid-fight bars | A child on full bars has its monster AI pick from a different table | The seeded HP / MP reach the child on the same first battle tick (`LEGAIA_BATTLE_BARS`) |
| The drive's clock | A drive presses on every other tick of its own count. Counted on the window's tick, a prompt that opened on an odd window tick put every press one tick late, and the fight dealt its draws onto other ticks | The child starts its drive where the headless seed does (past the entry sweep, on the first tick the command flow leaves `Idle`), arms the drive's world seed there, counts presses from it, and reads each press before the steer, in the seed's order |
| The compass | The battle camera opens on the field's compass azimuth (`battle_entry_yaw`). A seed whose field camera lacked the play hosts' render bias opened the idle orbit hundreds of units round from the child's, and a menu drive's glide-landed hold parted on it | The headless seed gives its field camera the hosts' bias (`retail_compare::seat_host_camera`) |
| Capture-frame aligns | An align the child applies between ticks is world state the seed never had | The idle orbit's yaw (`LEGAIA_BATTLE_ORBIT_YAW`) is aligned on the captured frame alone, gated or fixed-tick, as the seed aligns it where it samples |

Whether the halves agree is measured, not assumed. With
`LEGAIA_DIAG_TICK_DIGEST=<path>` set, every session tick appends one line
(process, session frame, mode, pad word, stream, action-SM context, field
compass, battle camera, and each combatant's ground, HP and clip cursor),
and the parent and its child, which inherits the variable, write into the
same file. Split on the process and on the frame counter's restarts
(`scripts/ci/tick-digest-diff.py`), a child's lines equal one headless run's
up to the capture, or the first unequal line names the tick and the channel
where they parted. A child that differs on purpose (a menu capture driven
to the displayed surface, `displayed_menu_flow`, rather than the RAM's)
parts where that choice takes effect and nowhere earlier.

A monster strike's child can miss its gate outright. The replay reaches the
striker's turns on its own `rand()` count, so one unit of an earlier walk or
separation nudge can aim each of them at another member than the capture's
`+0x1DD`. A child that exits with "phase gate not met" is run again as a rescue
with `LEGAIA_BATTLE_STRIKE_AIM=1`: from the seed pass to the Attack arm, the
striker's physical turns aim at the capture's target while that member stands
(`BattleDrive::steer`, harness only). Only a missed gate takes it. Aiming every
turn from the start lets an earlier turn than the one retail stands on meet the
gate, which cost `battle_jou_gola_gola_v3_strike`'s camera `1.000` to `.873`. If
the rescue misses too, the child drops to the default step, unaimed and then
aimed.

A later turn than retail's can open the phase as well. The replay runs rounds
the capture's history may not hold, and a party swing in one of them can leave
another monster on its knockdown when the striker's turn comes up again:
`battle_dohaty_nova_v2_strike`'s replay met the gate some `2400` ticks in with
the second Nova off its ground on clip `8`, where the capture's stands idle on
its pair and draws as the near-camera ghost above the striker. So a monster
strike's drive also names the other monster slots the capture holds on clip
`0` (`ActionSteer::idle_bystanders`, the drive's `B<mask>` token,
`RetailBattle::idle_bystanders`), and the gate waits for a turn that finds
each of them idle or down. Both halves read it, so the headless search and
the child miss the same turns and take the same rescue. The party's seats are
not named: a film's party stands on its guard clip from the first prompt
(`LEGAIA_BATTLE_GUARD`), which is never clip `0`.

A monster strike's drive also carries the capture's round, `ctx[+0x28A]`
(`ActionSteer::round`, the drive's `R<round>` token). Past the first round the
phase is met only on a round at least that late, since a replay whose first
round already put the swing on the capture's seat framed the opening
formation (`battle_deene_lapis_strike`). In the first round it is met only
there: a swing in a later round stands on rounds the capture never played.
`battle_garmel_zenoir_strike` is a round-`0` capture whose first reaching stream
met it some `2500` ticks in (`image` `.988`, `camera` `.997`), where a stream
reaching it in the first round reads `1.000` on both. The search tries every
stream with the round held, then again without it when none reaches
(`RetailBattle::round_pin`): `battle_rugi_puera_v2_strike`'s Puera strikes Gala
in the first round on no listed stream (on most it casts there) and keeps a
later round's swing.

The headless search takes the same aim once no stream reached the phase on the
targets the replay picked itself (`RetailBattle::strike_aim_steer`, carried on the
drive as `ActionSteer::strike_aim`), so a strike the replay only ever aims at another
member is scored at all: `battle_balden_verial_strike`'s replay aimed at Gala where
retail's Verial walked to Noa, and `battle_ropeway_curry_devil_strike`'s at Noa
for Vahn.

A party attack has the twin miss. The replay plays the earlier members' swings of the
capture's round again, and a harvest's raised pool kept retail's target standing
where the replay's swings strike it down, so the acting seat's art lands on the next
monster: `jou_gala_heavens_drop_strike_h6`'s Noa killed slot `3`, Gala's Heaven's Drop
struck slot `5`, and its camera read `.850`. A run whose acting seat stands on another
target than the capture's `+0x1DD` is kept only as a fallback, and the streams run
again with the other members on Spirit (`RetailBattle::party_spare`, the drive's
`spare`), the headless twin of the film's re-record. Both Heaven's Drop states then
read `camera` `1.000`.

A prompt capture's child runs past the seed's sample on purpose. The seed
samples sixty ticks after the first prompt (`BATTLE_SETTLE_TICKS`), while
the intro's enemy-name banner is still up; retail's prompt frame is a
surface the player sat on, banner gone, which the child's later fixed tick
(`BATTLE_CAPTURE_TICK` past the prompt) shows. Taken at the seed's own tick, the prompt frames read `0.92`-`0.97` on that banner, against `1.000` at the later tick.
