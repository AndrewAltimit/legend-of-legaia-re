# Cast-sequence oracle: the enemy set's rand seats

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the enemy set's recordings, its seats and the physical film's coin, yaw, approach and backdrop terms.

## The enemy set's recordings

The enemy set's lines name no recording, so a run seats each film on whatever its films
directory holds. The set's plain recordings are cached under
`captures/w48-A2/rec/enemy/<film>/retail` and `captures/w48-A2/rec/enemy2/<film>/retail` (each
manifest naming the library state the set's line does); a films directory links each film's
`retail/` there and the batch driver reuses it. `captures/film-retail/_w72-enemy/` holds the
part-for-part recordings (`--retail-parts`) of Evil Seru Magic, Final Crisis, Doomsday, Chaos
Breath and Neo Star Slash, and three recordings with RAM images (`LEGAIA_RAM_AT`, the `_ram`
directories) for `battle-prim-diff.py`: Evil Seru Magic's arm 27, Doomsday's arm `0x0A` and
Chaos Breath's arm 3.

## The enemy set on the rand-track seat

The same reading runs over [`film-sets/enemy.txt`](../../../scripts/ci/film-sets/enemy.txt). A
film whose recording holds no module band (the plain-path casts: Multi Cutter, Windcutter,
Jagged Earth, the breaths) has no word for `--rand-track` to seat, and the driver refuses it
there; those films read on `--retail-steps` alone. On that mixed seat a per-pass count of the
words each side draws finds what a frame cannot show: for each module-band key, the LCG steps
from the word the track seats to the word the engine's pass ends on, set against the steps
between retail's frame-end words, name an arm that draws a constant number short or a pass
late. Read that way:

- **Rogue Thunder's arm `0x69`** runs its spray loop two rounds a pass
  ([cast module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)).
- **Glare's arm 2** draws two words on the pass that counts it out: the Stone roll belongs to
  that pass, not the next pass's head ([cast module](../../subsystems/cast-module.md#the-cast-voice-cd-xa)).
- **Chaos Flare's arms 5..8** draw retail's words: the recording's `body.csv` holds Songi's
  charge clip cycling the loop window arms 2 and 6 move, not running through to idle
  ([cast module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0951-chaos-flare)).

What the scan still lists is the burning body of the Rogue Flame arms (open), Hyper Crush's
ribbon arm 6, whose counts follow the projection and step up a pass apart from retail's, Hyper
Lightning's arm 7 and Rolling Flare's arm 4.

The films that read low on `--retail-steps` alone are mostly the stream, not the law: Megaton
Press, Ultra Charge, Gigaton Press and Rogue Thunder deal their rocks, rays and bolts off
`rand()`, and a replay whose stream is its own deals them elsewhere (Gigaton Press's first hit
lands `403` against retail's `402`, and a rock stands in front of the camera where retail's does
not). Hyper Crush's residual is the law's. The cue channel's plain-seat losses are the same
kind: Final Crisis (`cort_evolved_card_pre_doomsday__B4`) rolls Noa's hit `3090` or more on the
plain seat, where retail's roll leaves her `203`, so her dead branch's reaction `7` sounds `0x10`
in arm 6; Fatal Decision's plain-seat outcome takes arm 11's reaction and its three cues where
retail's goes from arm 10 straight to arm 12. On `--retail-steps` both films hold retail's rolls,
HP and cues exactly.

`garmel_zeto_pre_call_wave_all` injects `--target 8`, which no retail pick writes for this
spell: Zeto's AI arm queues Call Wave on its own seat (`+0x1DD = s7 + 3` at `0x801EB9AC`) and
only Big Wave on the party (`+0x1DD = 8` at `0x801EBD24`). Retail then draws the roster panels
and frames the cast from the group code's depth: `FUN_801F0348`'s outer gate skips both size
lookups for a target byte of `8` or more, so the seed stores the bare `0x0C00` (TR z endpoint
`4915`, arm 0's cut `9523`) where the self-target film's Zeto frames on his own size (`6553`,
`12800`). The engine's seed carries the group code onto `+0x1DD` (`t8` on
`LEGAIA_BATTLE_MONSTER_CAST`).

## The track coin on a film

A film's state stands a few instructions ahead of a commit as often as not, and
`FUN_8004E13C` draws `ctx[+0x26D] = rand() % 2` at every commit of a clip whose `+0x87` byte
is set (`0x8004E2BC..0x8004E2DC`). The replay reaches that commit on its own stream, so the
coin is a coin flip against retail's. Case 8's dead-target arm builds its yaw from it
(`-target[+0x46] - ((coin << 9) - 0x100)`, `0x801D6A20..0x801D6A98`), so a monster cast that
fells a party member frames its Done band from one side of the corpse or the other, half a turn
apart. A `--watch 0x80009010` recording of `battle_jou_puera_v3_death_game_mid_cast` makes the
draw at the state's own instant (`ra` `0x8004E2C4`, vsync `0`, `1`).

The driver deals the recording's `coin` column on every film that carries it, not only under
`--strike-deal` (`LEGAIA_FILM_COIN`): the change points go to the same lookahead the strike deal
uses, and the coin of the first row is seated at the gate. Death Game's film names a recording
with the column (`captures/film-retail/jou_puera_v3_death_game`). A harness seat: the commit and
its draw are the engine's own.

## The yaw counter on a physical film

Case 6 and the Done band frame from `ctx[+0x6DA] - heading`, and the counter drifts
`4 * step / 3` a pass (`0x801E29E4..0x801E2A24`) from whichever rung last stored it, so a
replay that reached a mid-cast gate on other passes carries another word into the cast. The
drive's `y` steer seats it only while the counter is the gate's clock: a walk-in body past arm 0
holds its own rung (`yaw_counter_reseeded_by`), and the steer is left off. The driver reads the
counter off the state's RAM and the engine stands it on the camera when the gate opens
(`LEGAIA_FILM_YAW`), beside the state's `rand()` word. A harness seat.

## The victim's heading through a monster's band

A capture module seats its effects on the victim's rotation, not only its position: Scythe
Wind's arm 3 seats the wind's record with `FUN_80021B04(victim + 0x34, victim + 0x44,
0x801F8348, 0x1000)` (`0x801F7CEC..0x801F7D00`), and every ring the record's emitter seats
after turns off the victim's heading `+0x46`. The replay reaches the band on the headless seed's
ground, where an earlier round can leave a party seat a few units of heading off the capture's,
and the gate's ground snap stands it right only after the rings are seated (five units of yaw on
every ring moves a third of the wind's corners a pixel).

So while a monster's cast drive runs its cast begin (`0x28` / `0x29`) or its capture band
(`0x70`), the party stands on the capture's headings (`ground_snap::hold_cast_victims`): the
headings only, positions stay the replay's and the band pins its victim itself. Nothing in the
band ahead of the captured pass turns a party seat (Scythe Wind turns its victim on arm 4's
exit). A harness seat.

## The approach terms on a physical film

The first hit's block roll (`FUN_801EC3E4`, `0x801EC5E4..0x801EC64C`) reads the two approach
terms the action SM wrote on the way in: state `0x14` stores `ctx[+0x6D2]` from the attacker's
and target's facings, and every walking pass of state `0x19` adds its step to `ctx[+0x6D4]`. A
replay that walked in on other passes carries other words: `battle_map01_gobu_gobu_strike` holds
`120` / `42` where the replay reaches the gate on `100` / `44`, and on the same seed and stat
words retail's roll blocks (`173` against `208`) where the replay's lands. A landed hit there
spends Vahn's single HP, skips the second hit's block pair (the roll's `damage < HP` gate at
`0x801EC5D0`) and runs the stream a draw ahead. The driver reads both words off the state's RAM
and the engine stands them on the battle when the gate opens (`LEGAIA_DIAG_FILM_APPROACH`). A
harness seat.

<a id="the-body-pairs-and-the-voice-line-at-a-physical-films-gate"></a>

## Body pairs and voice line at the gate

A strike's attacker re-faces every pass onto its target's body pair `+0x3C` / `+0x40`
([battle action](../../subsystems/battle-action/melee-sound.md#the-strike-band-re-faces-the-attacker-every-pass)),
and the gate seats every other body's clip and cursor off the state's RAM. Pairs left on the
poses the replay struck re-face the attacker onto a keyframe retail's bodies never held
(`battle_ropeway_party_gala_flying_knee_mid`'s Killer Bee at `(-3, -32)` for retail's
`(5, -25)`). On a gate in the strike band (`0x14..=0x20`) the engine decodes the pairs again off
the seated poses (`World::refresh_battle_body_pairs_now`). A cast module's gate keeps them, its
bodies standing on the module's own seats.

A state saved inside a voice line's read holds the clip player's stop watch polling the drive
(`FUN_8003D764`), which no field the seeds carry stands in for, and the replay's line ends
wherever its own lead-in cued it (`battle_jou_party_vahn_chain_late`'s retail frames run nine
vsyncs for `66` vsyncs past the gate). The driver reads the span off the recording
(`recording_xa_left`: a first frame past its step whose ring entry reads the clamp `0x2BC`, then
frames of six vsyncs or more, to the first that is not) and the engine stands the line there at the gate (`LEGAIA_SEAT_XA_LEFT`,
`World::seat_battle_xa_left`). Of the arts and strike sets it seats Vahn's Chain late and Gala's
Flying Knee late; a recording whose line is cued after the state (Tornado Flame's second frame is
its cue pass) is left alone. The ring entry is what tells the two apart where the state's own
frame runs a vsync long: Fire Blow's and Explosive Fist's open states stand a frame ahead of the
shout's cue, their first frames cost `570` and `578`, and seated mid-line they priced the pass
before the commit under polls that had not started. Both are harness seats.

## The backdrop angle at the cast begin

A stage that keeps backdrop object 1 (`0x8007B64B`) turns it by `step >> 1` every battle pass,
the angle `0x800891D2` running on from boot (`World::tick_battle_backdrop_spin`). The film's
child holds the state's angle (`LEGAIA_BATTLE_BACKDROP_YAW`) until the cast begins and lets it
wind from there, which is retail's angle only when the recording opens on the state's instant.

A `--monster-pick` recording plays rounds to its pick (Zenoir's Fire Claw from
`battle_garmel_zenoir_strike` begins `1628` vsyncs on, at `942` where the state held `403`, and
`garmel`'s cave mist, the object's textured band with CLUT `0x77C1`, would stand an eighth of a
turn off). A pick run therefore keeps its RAM at the cast begin (the driver sets
`LEGAIA_RAM_AT=0`, so `retail/ram_<cast>.bin` sits beside the frames), and the driver hands the
child that image's angle (`recording_cast_backdrop_yaw`). The two passes a display lags the RAM
by are not taken off, as they are for a still: the film pairs its sides on their game clocks,
which holds them already. Retail's ribbon packets read the difference, `2` units on a step-`3`
film and `4` on a step-`4` one. A harness seat.

A film that opens on the first row of a pass replays that pass, and the engine winds the angle
for it: the seat is the angle ahead of the pass (`opening_pass_wind`). Whether the state's RAM
already holds the pass's wind is the state's own timing:

- saved before the pass began (its frame counter `gp+0x480` one short of the row's), the RAM is
  wound on to the row and the pass taken back off. Such a state can also show the turned counter
  on the recording's first row and hold it `step + 1` rows: that row is the vsync the state was
  taken in, ahead of the pass's own `step`. A state whose seed word `0x80009010` is still the
  first row's stands ahead of the pass's head draw as well, and has not wound the pass however
  many rows hold the counter: `uru2_nurga_glare` (step `4`, frame `145` in the RAM, `146` on
  three rows) stood its horizon mist two units round with the pass left on (`exact` `.9666`)
  and reads `.9986` with it off;
- saved inside the pass, the RAM holds the wind only past the frame driver's head-of-pass
  `rand()` draw, which the wind follows. A heavy pass's work runs past its first vsync
  (`_w75-s3/nova_scythe`'s RAM images read the counter turned at vsync `93` and the angle at
  `95`), and a state saved there, its seed word `0x80009010` not yet the row's, has not wound.

A recording with no RAM image at the cast begin has the angle wound on from the state's own RAM
(`wound_state_backdrop_yaw`): `step >> 1` for every battle pass the main loop's frame counter
`gp+0x480` (`0x8007B798`, the recording's `frame` column) counts between the state's instant and
the cast begin, the passes ahead of the recording's first row on that row's step. A spell film
injects `87` vsyncs past its state and begins `6` later. `gaza2_card_pre_neo_star_slash` holds
`563` at frame `507` and its inject row reads frame `536`; wound to the cast begin that is `594`,
and a retail RAM image `1146` vsyncs on reads `883`, the `594` plus the `289` its passes add. A
harness seat.

<a id="the-enemy-set-on-the-plain-seat-and-what-holds-it"></a>

## Enemy set on the plain seat

On the plain seat (the engine's own steps and stream, the cast-begin seat on the spell films)
the set reads about three hundredths under `--retail-steps --rand-track`; that gap is the frame's
cost, and three places carry most of it:

- **The opening step.** A full party's opening states cost the engine's table `595` to `608`
  hblanks, step `3`, where the recordings of the cheaper fights open on step `2`
  (`rugi_rogue_pre_element_change`, `garmel_zeto_pre_poisonous_bubbles`,
  `ropeway_orb_pre_jewel_beam`, `retona_viguro_v2_pre_thunder_break`). The stream then enters the
  module on another word: retail's `0x6E` runs eight two-vsync passes and the engine's five, and
  Element Change's roll (`rand() % 3`, arm 0) lands on another element, so the ray fan plays in
  another colour through the whole of arm 1.
- A cut on a half turn. Poisonous Bubbles' `0x29` shot stands exactly `0x800`
  from the camera on retail's step (`yaw_end = 1203 + ctx[+0x6DA]`, the counter
  at `2050`), which the tween builder's strict `> 0x800` test turns upward; the
  engine's counter reads `2052` on step `3`, the gap is `0x802` and the camera
  turns the other way round.
- **The Done band.** Retail leaves most capture bodies with the ring already clear and pans `0x51`
  on step `3` or `2`; the engine's ring still holds the band's last entries, or the module's line
  still loads the frame through a held `0xFF` arm, and `0x51` pans on `4` in some thirty films.
  `0x51` is the largest shared loss on the plain seat.

None of the three is a cast's code ([the frame step](../../subsystems/battle-stage-camera/frame-step.md)).
Defects the step seats expose are cast code: Water Crystals' sea disc seat
([Water Crystals](../../subsystems/cast-module/notes-enemy-casts.md#prot-0943-0945-0949-and-0956-a-director-the-arm-tables-and-a-stager))
and Final Crisis's caster rate
([the capture-band cameras](../../subsystems/cast-module/camera-capture-band.md)).

`jou_gizam_v3_water_hazard` opens on the edge of arm 1, and its replay runs arm 0's turn again.
Retail's arm 0 turns Gizam onto the party's centroid (`FUN_801DCEAC` at `0x801F73A0`, the bearing
at `0x801F73D4`), the recording's facing `2364`; the director is fed the centroid
(`World::feed_seru_cam` for PROT 0956), not the victim seat's pair (which gives `2533`).

Fatal Decision's film reads low on the plain seat for another reason: retail runs the wheel's
hold on step `1` for `986` of its `1202` vsyncs, and the replay's own roll lands another
outcome, so arm 11 and the settle run where the recording skips them. On
`--retail-steps --rand-track` the wheel, the prompt and the Done band read `.92` to `.997`
([the body](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)).

<a id="a-rate-audit-over-a-film-set"></a>

### A rate audit over a film set

Both recorders write `rates.csv`, so a script can hold every seat's animation rate `+0x21D`
against retail's at each pair's shown vsync (`shown_vsync` and `engine_tick` in `report.json`)
and list the seats that differ for eight pairs or more. A rate is a store a module makes or a
commit decays, so each line names a port defect or a harness phase, never a cadence.

The same pass reads more than the rate. Both `seats.csv` files carry each seat's clip `+0x1D9`
and staged byte `+0x1DA` (the engine's adds the reaction channel's entry), and `meta.csv` the HP
columns, so the audit also lists a seat on another clip than retail's, a cursor apart on the same
non-idle clip, the acting seat's live pair apart, and the arm in which each seat's HP first
moves. Over the enemy set the HP arms agree on every film (so Water Hazard's missing numerals
read as a popup the sweep never raised,
[the popup push](../../subsystems/cast-module/routine-catalogue.md#tick-bodies)). Lines the audit
has resolved into port rules:

- the band's close: retail's recordings leave with the caster mid-clip, parked or frozen, rather
  than waiting for the caster's clip to end;
- each body's own park: Koru's Ultra Charge clip wraps through its arm, Medusa stands on the
  keyframe Glare's cut hid her on, and Earthquake, Hyper Crush and Rolling Flare release their
  park on the pass that stages the idle
  ([cast module](../../subsystems/cast-module/damage-draws.md#a-staged-caster-clip-between-its-stage-and-its-idle));
- Divide's and Clone's halves on one side of the old seat
  ([the split](../../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies));
- the Rogue strikes' stand-in creature ([open](../../reference/open-rev-eng-threads.md)).

A dead monster's clip `4` against the engine's `0` is bookkeeping, and so is seat 7 reading live
on retail's side outside a strike: the bare seat keeps its last creature's bytes.

A recording made before the probe wrote headings in `ground=` seats its party on the replay's own
heading, which can put a body pair on the wrong side of a range poll: Xain's strike `0x5C`
retail's first poll reads out of range on the victim's body pair, `19` units behind its live
pair on heading `839`, so the walk steps once. A harness seat.

What the audit still lists on the plain seat, by cause:

| Line | Cause |
|---|---|
| Jette's Clone, the acting seat `1021` off in arm 3 | the split's side is the parity of the arm's passes, which follows the frame steps; `--retail-steps` lands it |
| Scythe Wind's victim at rate `4` for retail's `1` | the replay's idle stands `72` cursor units on, so it wraps and commits inside the arm |
| Final Crisis, a party seat down where retail's gets up | the replay's own damage roll: on `--retail-steps` the three seats end on the recording's HP |
| Berserker's Spore Gas close-up | the same idle phase as Scythe Wind's victim |
