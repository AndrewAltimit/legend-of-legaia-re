# Cast-sequence oracle: the enemy set

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the enemy set's recordings, the
values that the harness sets on a physical film at its gate, and what the remaining differences
come from. All of these values ("seats") belong to the harness; play never sets one.

## The enemy set's recordings

The enemy set's lines name no recording, so a run uses whatever recording each film's directory
holds. The set's plain recordings are cached under `captures/w48-A2/rec/enemy/<film>/retail` and
`captures/w48-A2/rec/enemy2/<film>/retail` (each manifest naming the library state the set's line
does); a films directory links each film's `retail/` there and the batch driver reuses it.
`captures/film-retail/_w72-enemy/` holds the part-for-part recordings (`--retail-parts`) of Evil
Seru Magic, Final Crisis, Doomsday, Chaos Breath and Neo Star Slash, and three recordings with RAM
images (`LEGAIA_RAM_AT`, the `_ram` directories) for `battle-prim-diff.py`: Evil Seru Magic's arm
27, Doomsday's arm `0x0A` and Chaos Breath's arm 3.

## Reading the set with the rand track

[`film-sets/enemy.txt`](../../../scripts/ci/film-sets/enemy.txt) is read like the [Seru
set](seru-set.md#the-seru-set-on-three-seats). The plain-path casts (Multi Cutter, Windcutter,
Jagged Earth, the breaths) have no module band, so `--rand-track` has no word to set and the
driver refuses it. Run those films on `--retail-steps` alone.

### Counting draws per pass

For each module-band key, compare the generator steps from the word the track sets to the word the
engine's pass ends on with the steps between retail's frame-end words. A difference names an arm
that draws a constant number of words too few, or draws them a pass late, which a frame cannot
show. It found three:

- **Rogue Thunder's arm `0x69`** must run its spray loop two rounds a pass ([cast
  module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)).
- **Glare's arm 2** draws two words on the pass that counts it out: the Stone roll belongs to that
  pass, not to the start of the next ([cast
  module](../../subsystems/cast-module.md#the-cast-voice-cd-xa)).
- **Chaos Flare's arms 5..8** draw retail's words once the clip is right: the recording's
  `body.csv` has Songi's charge clip cycling the loop window arms 2 and 6 move, not running
  through to idle ([cast
  module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0951-chaos-flare)).

Still listed are the burning body of the Rogue Flame arms (open), Hyper Crush's ribbon arm 6 (its
counts follow the projection and step up one pass apart from retail's), Hyper Lightning's arm 7
and Rolling Flare's arm 4.

### Low scores without the rand track

Most films that score low on `--retail-steps` alone do so because their random stream differs:

- Megaton Press, Ultra Charge, Gigaton Press and Rogue Thunder place their rocks, rays and bolts
  from `rand()`, so a replay with its own stream places them elsewhere. Gigaton Press's first hit
  deals `403` against retail's `402`, and a rock is in front of the camera where retail's is not.
- Final Crisis (`cort_evolved_card_pre_doomsday__B4`) loses cues in a plain run. Noa's hit rolls
  `3090` or more, where retail's roll leaves her `203`, so her dead branch's reaction `7` sounds
  `0x10` in arm 6.
- Fatal Decision also loses cues in a plain run: its outcome takes arm 11's reaction and its three
  cues, where retail goes from arm 10 straight to arm 12.

On `--retail-steps` the last two match retail's rolls, HP and cues exactly. Hyper Crush's
difference is in the frame-step rule.

### The opening frame of a physical film

The driver stands the state's colour lanes on the bystanders (`LEGAIA_DIAG_FILM_TINT`) ahead of
the tick after the gate, so the one frame drawn on the gate's own tick still carries the lanes the
replay's lead-in left. `nilboa_aluru_v2_aluru_cannon` loses `3553` pixels there and almost nothing
else. With the state's `0x606060` forced on both bystanders (`LEGAIA_DIAG_TINT_SET`), the same
frame differs from retail's by `6` pixels, so the engine's drawing is not at fault.

### Plasma Strike's backdrop angle

A recording with no RAM image winds the backdrop's angle `0x800891D2` on from the state's, one wind
for each pass the frame counter `0x8007B798` counts. In a pass the counter turns a vsync ahead of
the wind (RAM images at vsyncs `42` and `43` read frame `891` with `6888`, then `6889`), so a state
saved between the two gives an angle one unit short. `nivora_duel_pre_plasma_strike` is such a
state. Its film stood on `6887` where a RAM image at the cast begin reads `6888`, and one unit moved
the cave's mist a pixel through every arm that shows it.

`--cast-ram` names a second capture of the same state, taken with `LEGAIA_RAM_AT=0`, and the
driver reads the angle from it while its rows up to the cast begin are the recording's own. The film
reads `exact` `.9999` with the angle and `.9919` without it. The change is to a harness seat and not
to the engine.

### The image at the cast begin

The same image gives the driver the body pairs, the turn keys, the near-camera ghost bits and the
effect pool. Without it the
bodies stand where the replay's own rounds pushed them: Dark Ogre's focus stood `7` units off
retail's through all of Power Charge, and Curse's caster turned `2` units short. Record a new
enemy cast twice, once with `LEGAIA_RAM_AT=0`, and name the second in `--cast-ram`.

### Target byte of Call Wave

`garmel_zeto_pre_call_wave_all` injects `--target 8`, which no retail pick writes for this spell.
Zeto's AI arm queues Call Wave on its own seat (`+0x1DD = s7 + 3` at `0x801EB9AC`) and only Big
Wave on the party (`+0x1DD = 8` at `0x801EBD24`). With the group code, retail draws the roster
panels and frames the cast from that code's depth: `FUN_801F0348`'s outer gate skips both size
lookups for a target byte of `8` or more, so the seed stores the bare `0x0C00` (TR z endpoint
`4915`, arm 0's cut `9523`), where the self-target film's Zeto is framed on his own size (`6553`,
`12800`). The engine's seed copies the group code to `+0x1DD` (`t8` on
`LEGAIA_BATTLE_MONSTER_CAST`).

<a id="the-track-coin-on-a-film"></a>

## Camera coin

`FUN_8004E13C` draws `ctx[+0x26D] = rand() % 2` at every commit of a clip whose `+0x87` byte is
set (`0x8004E2BC..0x8004E2DC`). Case 8's dead-target arm builds its yaw from this coin
(`-target[+0x46] - ((coin << 9) - 0x100)`, `0x801D6A20..0x801D6A98`), so a monster cast that fells
a party member frames its Done band from one side of the body or the other, half a turn apart.

A film's state is often saved a few instructions before a commit, and the replay reaches the
commit on its own random stream, so its coin can differ from retail's. A `--watch 0x80009010`
recording of `battle_jou_puera_v3_death_game_mid_cast` makes the draw at the moment of the save
(`ra` `0x8004E2C4`, vsync `0`, `1`).

The driver therefore applies the recording's `coin` column to every film that has it, with or
without `--strike-deal` (`LEGAIA_FILM_COIN`). The change points go to the lookahead that the
strike deal uses, and the first row's coin is set at the gate. Death Game's film names a recording
with the column (`captures/film-retail/jou_puera_v3_death_game`). The commit and its draw remain
the engine's own.

<a id="the-yaw-counter-on-a-physical-film"></a>

## Yaw counter

Case 6 and the Done band frame from `ctx[+0x6DA] - heading`. The counter drifts by `4 * step / 3`
a pass (`0x801E29E4..0x801E2A24`) from the last state that stored it, so a replay that reached a
mid-cast gate on other passes enters the cast with another value. The driver reads the counter off
the state's RAM, and the engine sets it on the camera when the gate opens (`LEGAIA_FILM_YAW`),
beside the state's `rand()` word.

The drive's `y` steer sets the counter only while the gate depends on it. A walk-in body past arm
0 stores its own value (`yaw_counter_reseeded_by`), and the steer is then left off.

<a id="the-victims-heading-through-a-monsters-band"></a>

## Victim's heading

A capture module places its effects by the victim's rotation as well as its position. Scythe
Wind's arm 3 places the wind's record with `FUN_80021B04(victim + 0x34, victim + 0x44, 0x801F8348,
0x1000)` (`0x801F7CEC..0x801F7D00`), and every ring that the record's emitter places afterwards
turns off the victim's heading `+0x46`. An earlier round of the replay can leave a party seat a
few units of heading off the capture's, and the gate's ground snap corrects it only after the
rings are placed. Five units of yaw on every ring move a third of the wind's corners by a pixel.

While a monster's cast runs its cast begin (`0x28` / `0x29`) or its capture band (`0x70`), the
party is therefore held on the capture's headings (`ground_snap::hold_cast_victims`). Positions
remain the replay's, and the band pins its victim itself. Nothing in the band before the captured
pass turns a party seat (Scythe Wind turns its victim on arm 4's exit).

<a id="the-approach-terms-on-a-physical-film"></a>

## Approach terms

The first hit's block roll (`FUN_801EC3E4`, `0x801EC5E4..0x801EC64C`) reads two terms that the
action state machine wrote during the approach. State `0x14` stores `ctx[+0x6D2]` from the
attacker's and target's facings, and every walking pass of state `0x19` adds its step to
`ctx[+0x6D4]`. A replay that walked in on other passes has other values. The driver reads both
words off the state's RAM, and the engine sets them when the gate opens
(`LEGAIA_DIAG_FILM_APPROACH`).

Example: `battle_map01_gobu_gobu_strike` holds `120` / `42` where the replay reaches the gate on
`100` / `44`. On the same seed and stat words retail's roll blocks (`173` against `208`) and the
replay's lands. The landed hit takes Vahn's single HP, skips the second hit's block pair (the
roll's `damage < HP` gate at `0x801EC5D0`) and puts the stream one draw ahead.

<a id="the-body-pairs-and-the-voice-line-at-a-physical-films-gate"></a>

## Body pairs and voice line at the gate

A strike's attacker turns every pass toward its target's body pair `+0x3C` / `+0x40` ([battle
action](../../subsystems/battle-action/melee-sound.md#the-strike-band-re-faces-the-attacker-every-pass)),
and the gate sets every other body's clip and cursor from the state's RAM. If the pairs stay on
the replay's poses, the attacker faces a keyframe that retail's bodies never held
(`battle_ropeway_party_gala_flying_knee_mid`'s Killer Bee at `(-3, -32)` for retail's `(5, -25)`).
On a gate in the strike band (`0x14..=0x20`) the engine therefore decodes the pairs again from the
seeded poses (`World::refresh_battle_body_pairs_now`). A cast module's gate keeps its pairs,
because the module sets its own body positions.

### Voice line still being read

A state saved while a voice line is being read holds the clip player's stop watch polling the
drive (`FUN_8003D764`). No seeded field represents that, and the replay's line ends wherever its
own lead-in started it. In `battle_jou_party_vahn_chain_late`, retail's frames take nine vsyncs
each for `66` vsyncs past the gate.

The driver reads the line's place from the state's RAM (`recording_xa_left`). The stop watch keeps
the arm it is in at `gp+0x928`, the head's last sector at `gp+0x970` and the clip's end sector at
`gp+0x974`. The sectors between the two say when the `Pause` can go out, to within the drive's wait
for a read's second sector. Inside that window the recording's own frames say where the polls end:
the first frame whose ring entry falls under the clamp `0x2BC` opens unloaded, and where the
unloaded frames clamp too, the last frame that outran its step was the last loaded one. The engine
sets the line to that length at the gate (`LEGAIA_SEAT_XA_LEFT`, `World::seat_battle_xa_left`). It
applies to every film that opens inside a line. A state whose stop watch is idle is left alone.

### Drive ahead of an injected turn

An item or a Spirit turn is written into the recording at state `0x0A`, after the seek-ahead
selector `FUN_8004DA00` has parked the drive for the action the state held. An Attack's file and a
Spirit's are the member's own bank, `(char - 1) * 2` (`0x8004DAFC`). The driver reads the held
action and the member off the state (`injected_voice_head`), and the film's child stands the drive
there as the cast begins (`LEGAIA_SEAT_VOICE_HEAD`, `World::stand_voice_seek_head_on_clip`). A turn
chosen in the menu parks the drive for its own action, so a played battle does not use this.

<a id="the-backdrop-angle-at-the-cast-begin"></a>

## Backdrop angle

A stage that keeps backdrop object 1 (`0x8007B64B`) turns it by `step >> 1` every battle pass, and
the angle `0x800891D2` runs on from boot (`World::tick_battle_backdrop_spin`). The film's child
holds the state's angle (`LEGAIA_BATTLE_BACKDROP_YAW`) until the cast begins and lets it turn from
there. This is retail's angle only if the recording opens at the moment of the save, so the driver
corrects the angle in the cases below.

### Monster-pick recordings

A `--monster-pick` recording plays rounds before its pick. Zenoir's Fire Claw from
`battle_garmel_zenoir_strike` begins `1628` vsyncs on, at `942` where the state held `403`, and
`garmel`'s cave mist (the object's textured band with CLUT `0x77C1`) would be an eighth of a turn
off. A pick run therefore keeps its RAM at the cast begin (the driver sets `LEGAIA_RAM_AT=0`, so
`retail/ram_<cast>.bin` is written beside the frames), and the driver gives the child that image's
angle (`recording_cast_backdrop_yaw`).

A still takes off the two passes by which a display lags the RAM. A film does not, because it
pairs its sides on their game clocks, which already include the lag. Retail's ribbon packets show
the difference: `2` units on a step-`3` film and `4` on a step-`4` one.

### Recordings that open on the first row of a pass

Such a film replays that pass and the engine turns the angle for it, so the angle must be the one
before the pass (`opening_pass_wind`). Whether the state's RAM already includes the pass's turn
depends on when the state was saved:

- **Before the pass began** (its frame counter `gp+0x480` is one short of the row's). The RAM's
  angle is advanced to the row, and the pass is then taken back off. Such a state can also show
  the new counter on the recording's first row and hold it for `step + 1` rows, because that row
  is the vsync the state was taken in. If the state's seed word `0x80009010` is still the first
  row's, the state is also before the pass's first random draw and has not turned the angle,
  however many rows hold the counter. `uru2_nurga_glare` is an example (step `4`, frame `145` in
  the RAM, `146` on three rows): with the pass left on, its horizon mist was two units off
  (`exact` `.9666`), and with it taken off the film reads `.9986`.
- **Inside the pass.** The RAM includes the turn only after the frame driver's first `rand()` draw
  of the pass, which the turn follows. The work of a heavy pass runs past its first vsync
  (`_w75-s3/nova_scythe`'s RAM images read the counter changed at vsync `93` and the angle at
  `95`), so a state saved there, with its seed word `0x80009010` not yet the row's, has not turned
  the angle.

### Recordings without a RAM image

The angle is advanced from the state's own RAM (`wound_state_backdrop_yaw`): `step >> 1` for every
battle pass that the main loop's frame counter `gp+0x480` (`0x8007B798`, the recording's `frame`
column) counts between the save and the cast begin. Passes before the recording's first row use
that row's step. A spell film injects `87` vsyncs past its state and begins `6` later. For
example, `gaza2_card_pre_neo_star_slash` holds `563` at frame `507` and its inject row reads frame
`536`; advanced to the cast begin that is `594`. A retail RAM image `1146` vsyncs on reads `883`,
which is the `594` plus the `289` that its passes add.

<a id="the-enemy-set-on-the-plain-seat-and-what-holds-it"></a>

## Plain runs of the enemy set

In a plain run the engine uses its own steps and random stream, with the cast-begin seat on the
spell films. The set then scores about three hundredths below `--retail-steps --rand-track`. The
gap comes from the frame's cost ([the frame
step](../../subsystems/battle-stage-camera/frame-step.md)), mostly in three places:

- **The opening step.** A full party's opening states cost the engine's table `595` to `608`
  hblanks, step `3`, where the recordings of the cheaper fights open on step `2`
  (`rugi_rogue_pre_element_change`, `garmel_zeto_pre_poisonous_bubbles`,
  `ropeway_orb_pre_jewel_beam`, `retona_viguro_v2_pre_thunder_break`). The module then starts on
  another random word: retail's `0x6E` runs eight two-vsync passes and the engine's five, and
  Element Change's roll (`rand() % 3`, arm 0) gives another element, so the ray fan plays in
  another colour through the whole of arm 1.
- **A turn of half a circle.** On retail's step, Poisonous Bubbles' `0x29` shot is exactly `0x800`
  from the camera (`yaw_end = 1203 + ctx[+0x6DA]`, the counter at `2050`), which the tween
  builder's strict `> 0x800` test turns upward. The engine's counter reads `2052` on step `3`, so
  the gap is `0x802` and the camera turns the other way round.
- **The Done band**, the largest shared loss. Retail leaves most capture bodies with the ring
  already clear and pans `0x51` on step `3` or `2`. In about thirty films the engine's `0x51` pans
  on `4`, because its ring still holds the band's last entries or the module's line still loads
  the frame through a held `0xFF` arm.

The differences that remain on retail's steps are in the cast code: Water Crystals' sea disc
([Water
Crystals](../../subsystems/cast-module/notes-enemy-casts.md#prot-0943-0945-0949-and-0956-a-director-the-arm-tables-and-a-stager))
and Final Crisis's caster rate ([the capture-band
cameras](../../subsystems/cast-module/camera-capture-band.md)).

Two films have a cause of their own:

- `jou_gizam_v3_water_hazard` opens on the edge of arm 1, and its replay runs arm 0's turn again.
  Retail's arm 0 turns Gizam onto the party's centroid (`FUN_801DCEAC` at `0x801F73A0`, the
  bearing at `0x801F73D4`), the recording's facing `2364`. The director is given the centroid
  (`World::feed_seru_cam` for PROT 0956), because the victim seat's pair gives `2533`.

- Fatal Decision runs the wheel's hold on step `1` for `986` of its `1202` vsyncs in retail. The
  replay's own roll gives another outcome, so arm 11 and the settle run where the recording skips
  them. On `--retail-steps --rand-track` the wheel, the prompt and the Done band read `.92` to
  `.997` ([the
  body](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)).

<a id="a-rate-audit-over-a-film-set"></a>

## Rate audit

Both recorders write `rates.csv`. A script can compare every seat's animation rate `+0x21D` with
retail's at each pair's shown vsync (`shown_vsync` and `engine_tick` in `report.json`) and list
the seats that differ for eight pairs or more. A module's store or a clip commit sets the rate, so
each line is a fault in the port or a difference in the harness's starting phase. The frame steps
do not cause one.

Both `seats.csv` files also give each seat's clip `+0x1D9` and staged byte `+0x1DA` (the engine's
adds the reaction channel's entry), and `meta.csv` gives the HP columns. The audit therefore also
lists a seat on another clip than retail's, a different cursor on the same non-idle clip, a
different live pair for the acting seat, and the arm in which each seat's HP first changes. Over
the enemy set the HP arms agree on every film, so Water Hazard's missing numerals were a popup
that the sweep never raised ([the popup
push](../../subsystems/cast-module/routine-catalogue.md#tick-bodies)).

The audit led to these rules in the port:

- **End of the band.** Retail's recordings leave with the caster mid-clip, parked or frozen, and
  do not wait for the caster's clip to end.
- **Parked clips.** Koru's Ultra Charge clip wraps through its arm, Medusa stays on the keyframe
  that Glare's cut hid her on, and Earthquake, Hyper Crush and Rolling Flare release the clip on
  the pass that stages the idle ([cast
  module](../../subsystems/cast-module/damage-draws.md#a-staged-caster-clip-between-its-stage-and-its-idle)).
- **Split bodies.** Divide's and Clone's halves are on one side of the old seat ([the
  split](../../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)).
- **Rogue strikes.** The stand-in creature is [open](../../reference/open-rev-eng-threads.md).

Two kinds of line can be ignored: a dead monster's clip `4` against the engine's `0`, and seat 7
reading live on retail's side outside a strike, because the empty seat keeps its last creature's
bytes.

A recording made before the probe wrote headings in `ground=` puts its party on the replay's own
headings, which can put a body pair on the wrong side of a range poll. In Xain's strike `0x5C`,
retail's first poll reads out of range on the victim's body pair, `19` units behind its live pair
on heading `839`, so the walk takes one step.

The audit still lists these in a plain run:

| Line | Cause |
|---|---|
| Jette's Clone, the acting seat `1021` off in arm 3 | the split's side is the parity of the arm's passes, which follows the frame steps; correct on `--retail-steps` |
| Scythe Wind's victim at rate `4` for retail's `1` | the replay's idle stands `72` cursor units on, so it wraps and commits inside the arm |
| Final Crisis, a party seat down where retail's gets up | the replay's own damage roll: on `--retail-steps` the three seats end on the recording's HP |
| Berserker's Spore Gas close-up | the same idle phase as Scythe Wind's victim |
