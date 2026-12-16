# Battle states: entering the fight

Part of the [retail comparison corpus](../retail-compare.md): what a battle capture holds, and how
the engine is put into the same fight.

Both halves of the comparison (the headless run that scores the state channels, and the image
child that draws the frame) replay the fight from its start to the capture's *phase*, the point of
the action state machine at which the state was saved. A *seat* below is either a combatant's slot
in the fight or, as a verb, writing a captured value over the engine's. All of these writes belong
to the harness.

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

The seed replays the fight from a running field and then brings it to the capture's phase. Each
step below is needed, because leaving it out changes a channel for a reason that is not a fault of
the port:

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

The bar step `FUN_80047430` moves a quarter of the accumulator `+0x10`, rounded away from zero,
off both the readout `+0x172` and the accumulator each pass. `+0x172 - +0x10` therefore stays
fixed while the number rolls, and the roll can be walked back exactly: each earlier accumulator is
the `a` with `a - q(a)` equal to the later one (of two such, the smaller).

The displayed frame is two passes older than the RAM, and the seat is written before the capture
tick's own pass, which steps the bar once more before the frame is drawn. The image child
therefore sets the readout three steps back (`battle_run::displayed_readout`).
`battle_menu_rugi_barra_retail` holds Vahn's readout at `1604` with the accumulator at `-10`. Its
frame draws `1595`, the RAM's roll two steps back (`1595, -19` -> `1600, -14` -> `1604, -10`);
with the RAM's words the engine drew `1607`.

## Seeding the fight

The scene is entered through the card-load path, and the field settles for the same window as a
field state. The fight is entered from a running field, as retail's was, so the scene's track has
started.

- **Formation.** The formation cell is matched against the scene's registered MAN rows. A cell
  that no row carries (a fight installed from another table) is registered as a formation of its
  own, with the scripted bit and the monster archive's stats for its ids. Bosses and duels are
  such cells (Cort, Zeto, the Delilas duels at `jou`, Zora at `town01`), and so is every showcase
  fight staged on a scene whose rows never held it (the summon captures on `map03`). The image
  child registers the same cell through `play-window --battle cell:[s:]ids`, so both sides arm the
  same formation id with the same monsters.
  - The scripted bit is read from the byte that battle setup latched, `ctx[+0x287]`
    ([`FormationCell`](../../../crates/engine-capture/src/formation_cell.rs)). Its source
    `0x8007BD60 & 0x80` is cleared by the action SM's `0x5A` wipe scans at the end of an action,
    so a state saved past the first action reads it clear on a scripted fight. A Muscle Dome leg
    read that way entered as an ordinary fight, and its Hyper Art film's camera was `78` px off
    retail's through the return (`.748`; `.868` on the latched byte).
- **Party.** Retail's present list `0x8007BD10` becomes the engine's active party. A guest seat,
  or a battle-id fight whose init re-seeds the trio, differs from the save window's field party.
- **Stage.** The stage variant `0x8007BD60 & 0x1F` and battle init's keep-object-1 byte
  `0x8007B64B` are set (`World::seed_battle_stage_variant` / `seed_battle_backdrop_keep_object_1`;
  `play-window` reads both as `LEGAIA_BATTLE_STAGE=variant,keep`). In a battle capture the player
  actor is no longer the field walker whose tile names them, so both come from the region reader.
  The keep byte matters in nilboa's Thunder Ravine region, which keeps the backdrop shell's object
  1, the horizon mist ribbon.
  The ribbon's angle `0x800891D2` is set too (`LEGAIA_BATTLE_BACKDROP_YAW`), less half of each of
  the display lag's two passes' own steps (`RetailBattle::displayed_backdrop_slot_1_yaw`). By the
  history's single step `battle_korb2_aluru_cannon_mid_cast`'s mist band was two units off
  (`.9629`; `.9995` with the passes' own). The map id `0x80084540`, to which the variant is added, is set too
  (`World::seed_battle_map_define`, the third `LEGAIA_BATTLE_STAGE` field), because a fight start
  can point it away from the current scene. The Muscle Dome captures are in `koin1` with the word
  at `0x4C6`, the arena data file, so the stage is the arena backdrop (extraction 1225) and not a
  `koin1` stream.

`World::force_encounter` then arms the row through the ordinary transition, the path that
`play-window --battle` takes, including the scripted carrier's replayed tutorial arm and its
replayed BGM words ([the track word in battle](battle-casts.md#the-track-word-in-battle)). When
the mode changes to battle, the retail combatants' live HP and MP are written over the engine's,
and the session is brought to the capture's phase.

<a id="the-seat-order-is-the-captures"></a>

## Seat order

Battle init reorders a two-species formation on an odd `rand()` (`FUN_80055B6C`,
`0x80055C7C..0x80055D2C`: the other species opens in front) and rewrites the formation cells in
place. Battle setup draws each body's opening clip phase (`FUN_800513F0`). A capture was saved
after both, so its cells hold the rolled order and its anim nodes the running phases. An entry
that rolled again would use the other order half the time and score the roll instead of the port
(`enemies` `0.000`, `enemy_hp` `0.500` on a two-seat fight).

- Both sides pass the entry the capture's ids in seat order (`legaia_engine_capture::seat_pin`:
  `EncounterState::seat_pin` on the headless seed, `LEGAIA_BATTLE_SEATS=<hex,hex..>` to the image
  child). `World::enter_battle_from_formation` takes the pin: each id goes to the first authored
  seat of its species, and neither the roll nor the opening phases draw. A played fight never sets
  it.
- The bodies' phases come from the capture instead
  (`LEGAIA_SEAT_BATTLE_CLIPS`, each anim node's cursor).
- The scene's MAN row is matched on the capture's ids as authored, and failing
  that as the rebuild would leave them (`seat_pin::rebuilt_order`), so a
  capture that holds the rolled order still enters through its row.

<a id="the-stream-at-the-entry"></a>

## Random stream at the entry

The capture holds retail's random state at the save (the BIOS seed word `0x80009010`,
[battle-formulas](../../subsystems/battle-formulas.md#rng-primitive)), not at the start of the
fight. The entry state cannot be recovered from it. The generator steps back exactly, so a seed
`k` steps earlier would replay retail's own draws if the drive took exactly `k` draws to the
phase, but the engine's draw count depends on the stream itself: `noa_levelup_fight_pre` takes
`545` to `579` over the first seeds, `447` where the swing lands early, and no `k` from `530` to
`580` gave a run that drew exactly `k`. The engine also does not draw what retail drew between the
two (the intro hold alone differs).

Without a fixed seed the engine would enter on whatever the field settle happened to draw. Every
channel that depends on a draw (a monster's pick and target, the battle camera, the frame) would
then change whenever a change to the field altered its number of draws. The stream is therefore
pinned:

- **Start of the stream.** The pinned stream is the one that battle init left. Init's own draws
  (the species-order roll and each body's opening clip phase) came before every capture, so the
  entry takes neither ([the seat order](#the-seat-order-is-the-captures)), and the fight's first
  draw is the stream's first.
- **Setting it.** The world stream is set to a fixed seed just before `World::force_encounter`, in
  the headless seed and the image child alike (`LEGAIA_BATTLE_RNG_SEED`).
- **Holding it.** It is held there at the start of every tick of the field-side intro transition
  (`EncounterState::rng_hold`), because the field's NPC programs keep drawing until the fight is
  in battle mode. The draws of the tick that opens the fight still reach the fight's stream.

<a id="the-search-over-seeds"></a>

### Search over seeds

The seeds in `BATTLE_RNG_SEEDS` are tried in order. The first one is scored under which the fight
is still on, its opening reached a prompt, and the drive or replayed cast reached the capture's
phase. If no seed does, the state keeps the first seed's run, `never reached`.

A run that seats a monster the capture does not hold is another fight. The gate reads only the
acting seat, so a run in which an earlier round cast Divide or Clone still reaches it, with the
twin on the field. The search keeps such a run only as a fallback (`EngineBattle::seated_monsters`
against the capture's seat count), and an
[undrift](battle-walks.md#a-push-the-capture-already-holds) re-run that seats more than the first
run did is refused. `battle_map01_green_slime_strike`, a lone Green Slime, reached its phase with
one slime; its re-run, seeded on other ground, had the slime divide two rounds earlier (plaque
"Green Slime A"). `LEGAIA_RC_SEED_TRACE=1` prints the count as `seated=`.

### Pins of single states

`BATTLE_RNG_PINS` names a seed that is tried before the list (`LEGAIA_RC_PIN_SEED` replaces it in
a sweep, and the report's `stream` detail names the one used). A state is pinned only in two
cases: its first reaching stream frames the phase worse than the baseline holds, or its image
child never reaches the phase and writes no frame. The pin is then the first stream in list order
that reaches the phase headlessly, gets a frame from the child, and scores the camera, then the
frame, no worse. A pin whose state scores the same without it is dropped.

Search the pins again whenever the draws before the phase change (a change to the world stream, or
a toggle that the seed and the child now share):

- `LEGAIA_RC_NO_PINS=1` runs the corpus without the table and shows which states need a pin.
- `LEGAIA_RC_SEED_SCAN=1` (with `LEGAIA_RC_SEED_TRACE=1`) runs a state's whole list headlessly and
  lists every stream that reaches the phase and on which tick.
- Each candidate is then run with its frame under `LEGAIA_RC_PIN_SEED`, in list order.

A headless reach implies the child's only while the two halves replay the fight tick for tick
([below](#the-image-child-plays-the-same-fight)). While they differed, the `korb3` Gaza park
states reached the phase headlessly on stream after stream whose child ended the fight elsewhere
(`phase gate not met`), and their pins were the streams that happened to give a frame. With the
halves in step, each reaches on its first stream and needs no pin.

### Win pose

A capture past the end signal also needs retail's win pose. The results sequencer draws it from
the stream (`victory_pose_id`), and the results camera is that pose's own script
(`battle_over_script`). The pose actor's latched `+0x1DB` is read (`RetailBattle::win_pose`), and
a seed that reaches the phase on another pose is kept only as the fallback (`noa_levelup_banner`).

If no seed draws retail's pose, the fallback's stream runs again with retail's pose written over
the pick (`RetailBattle::pose_seat`, `BattleState::forced_victory_pose`), as retail's held-button
select does after the pick's two draws. A change of frame pacing that ends the replayed fight on
other streams then no longer changes the shot: `battle_jou_gala_finisher_hold_retail`'s reaching
streams all drew `0x11` or `0x12` for Gala's `0x14` (`.994` with the seat, `.600` without).

The pose also has to be on the capture's seat. The results sequencer poses the acting slot
`ctx[+0x13]` that the victory arm left, the member who finished the fight. A drive that puts the
beaten monster at the HP it reads lets whichever member acts first end the fight. In
`noa_levelup_banner` that was Gala, whose pose framed another shot (`camera` `.995`, `image`
`.942`), where Vahn poses in retail. The drive therefore names the capture's seat as the pose seat
(`BattleState::forced_victory_seat`, set by `BattleDrive::prime`), and the state reads `1.000` on
both.

<a id="the-image-child-plays-the-same-fight"></a>

## Image child

The frame is useful only if the `play-window` child replays the fight of the scored channels tick
for tick. This needs the following:

| Coupling | Why it matters | Mechanism |
|---|---|---|
| Settle before arming | An encounter armed at boot owns the first tick, so the scene's entry scripts never run. On an overworld that leaves the ambient-particle gate clear, and the emitter that draws the stream once a frame never draws | The child settles `SETTLE_TICKS` first (`LEGAIA_BATTLE_SETTLE`) and installs the fight's roster after the settle, since a scripted duel's entry can re-seat the party |
| Fog render step | It is not presentation-only: it writes the live count and depth view the next tick's spawns read, and a spawn draws the stream | The headless seed runs `BootSession::fog_render_tick` after every tick; the child is tick-locked (one tick per redraw) |
| Field VRAM effects | A cross-context CLUT-cell fade (`CC <id> 61 ..` with a frame count) halts the context that issued it until its last row is written, and the fades are stepped from the hosts' VRAM pass | The headless seed runs `BootSession::field_vram_tick` after every field tick, and the child's settle loop does the same |
| Mid-fight bars | A child on full bars has its monster AI pick from a different table | The seeded HP / MP reach the child on the same first battle tick (`LEGAIA_BATTLE_BARS`) |
| The drive's clock | A drive presses on every other tick of its own count. Counted on the window's tick, a prompt that opened on an odd window tick put every press one tick late, and the fight dealt its draws onto other ticks | The child starts its drive where the headless seed does (past the entry sweep, on the first tick the command flow leaves `Idle`), arms the drive's world seed there, counts presses from it, and reads each press before the steer, in the seed's order |
| The compass | The battle camera opens on the field's compass azimuth (`battle_entry_yaw`). A seed whose field camera lacked the play hosts' render bias opened the idle orbit hundreds of units round from the child's, and a menu drive's glide-landed hold parted on it | The headless seed gives its field camera the hosts' bias (`retail_compare::seat_host_camera`) |
| Capture-frame aligns | An align the child applies between ticks is world state the seed never had | The idle orbit's yaw (`LEGAIA_BATTLE_ORBIT_YAW`) is aligned on the captured frame alone, gated or fixed-tick, as the seed aligns it where it samples |

### Checking the two halves

With `LEGAIA_DIAG_TICK_DIGEST=<path>` set, every session tick appends one line: process, session
frame, mode, pad word, stream, action-SM context, field compass, battle camera, and each
combatant's ground, HP and clip cursor. The parent and its child, which inherits the variable,
write into the same file. `scripts/ci/tick-digest-diff.py` splits it on the process and on the
frame counter's restarts. A child's lines equal one headless run's up to the capture, or the first
unequal line names the tick and the channel where they differ. A child that differs on purpose (a
menu capture driven to the displayed surface, `displayed_menu_flow`, instead of the RAM's) differs
only from that point on.

### Monster strikes

The replay reaches a striker's turns on its own `rand()` count, so it can meet the phase on
another target, turn or round than the capture's. Three rules on the drive prevent that, and both
halves read all three:

- **Target.** One unit of an earlier walk or separation nudge can aim the strike at another member
  than the capture's `+0x1DD`. A child that exits with "phase gate not met" is run again with
  `LEGAIA_BATTLE_STRIKE_AIM=1`: from the seed pass to the Attack arm, the striker's physical turns
  aim at the capture's target while that member stands (`BattleDrive::steer`). If that misses too,
  the child uses the default step, first unaimed and then aimed. Only a missed gate is run this
  way, because aiming every turn from the start lets an earlier turn than retail's meet the gate,
  which lowered `battle_jou_gola_gola_v3_strike`'s camera from `1.000` to `.873` (`.127`).
- **Target, in the search.** The headless search uses the same aim once no stream reached the
  phase on the targets the replay picked itself (`RetailBattle::strike_aim_steer`,
  `ActionSteer::strike_aim`). `battle_balden_verial_strike`'s replay aimed at Gala where retail's
  Verial walked to Noa, and `battle_ropeway_curry_devil_strike`'s at Noa for Vahn.
- **Bystanders.** In a later round a party swing can leave another monster on its knockdown when
  the striker's turn comes up again. The drive names the other monster slots that the capture
  holds on clip `0` (`ActionSteer::idle_bystanders`, the drive's `B<mask>` token,
  `RetailBattle::idle_bystanders`), and the gate waits for a turn that finds each of them idle or
  down. `battle_dohaty_nova_v2_strike`'s replay met the gate some `2400` ticks in with the second
  Nova off its ground on clip `8`, where the capture's stands idle on its pair and is drawn as the
  near-camera ghost above the striker. The party's seats are not named: a film's party stands on
  its guard clip from the first prompt (`LEGAIA_BATTLE_GUARD`), which is never clip `0`.
- **Round.** The drive carries the capture's round, `ctx[+0x28A]` (`ActionSteer::round`, the
  drive's `R<round>` token). Past the first round the phase is met only on a round at least that
  late, because a replay whose first round already put the swing on the capture's seat framed the
  opening formation (`battle_deene_lapis_strike`). A first-round capture is met only in the first
  round: `battle_garmel_zenoir_strike`'s first reaching stream met it some `2500` ticks in
  (`image` `.988`, `camera` `.997`), and a stream that reaches it in the first round reads `1.000`
  on both. The search tries every stream with the round held, then again without it when none
  reaches (`RetailBattle::round_pin`): `battle_rugi_puera_v2_strike`'s Puera strikes Gala in the
  first round on no listed stream (on most it casts there) and keeps a later round's swing.

### Party attacks

The replay plays the earlier members' swings of the capture's round again. A harvest's raised HP
pool kept retail's target standing where the replay's swings strike it down, so the acting
member's art lands on the next monster. In `jou_gala_heavens_drop_strike_h6` Noa killed slot `3`,
Gala's Heaven's Drop struck slot `5`, and its camera read `.850`. A run whose acting seat is on
another target than the capture's `+0x1DD` is kept only as a fallback, and the streams run again
with the other members on Spirit (`RetailBattle::party_spare`, the drive's `spare`), as a film
does when it is recorded again. Both Heaven's Drop states then read `camera` `1.000`.

### Prompt captures

The child of a prompt capture runs past the seed's sample. The seed samples sixty ticks after the
first prompt (`BATTLE_SETTLE_TICKS`), while the intro's enemy-name banner is still up. Retail's
prompt frame was taken after the player had waited on it, with the banner gone, which the child's
later fixed tick (`BATTLE_CAPTURE_TICK` past the prompt) shows. Taken at the seed's tick, the
prompt frames read `0.92`-`0.97` on that banner, against `1.000` at the later tick.
