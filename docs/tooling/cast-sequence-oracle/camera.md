# Cast-sequence oracle: the camera

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the camera against the frame step and the camera channel of the report.

## The camera against the step

`cam.csv` on both sides read at the score's own pairs (`shown_vsync` on retail's
side, `engine_tick` on the engine's) is the camera's error frame by frame. Set
`--retail-steps` beside the plain run and the two together split it: what the seated
run closes is the frame step's, what it leaves is the framing law's or the seat's. On
`balden_swordie_v2_pre_vacuum_slicer` the seated run leaves `.3` px of the plain run's
`4`, and the whole of that gap is the step ([the frame step](../../subsystems/battle-stage-camera/frame-step.md)).

The party Tactical Arts chains in `jou` are the same shape. Retail's frame cost (`cost`,
the ring's newest entry) climbs over the strike loop from `551` to `699` hblanks and
reaches the clamp a frame ahead of the arts shout's commit, so the commit pass already
runs at step `4`; the engine's costs sit at `630..656` and reach the clamp on the pass
after the cue. Mid-stream, retail has one frame at `652` (step `3`) between clamped ones.
A frame within a few hblanks of the `0x2D0` boundary is the emulator's cost, not a game
rule, so the port does not fit it. Seated on the recording's steps (`--retail-steps`),
`battle_jou_party_vahn_chain_open` reads `.915` against `.890` on the engine's own, and
`battle_jou_party_gala_chain_open` `.935` against `.860`.

The track starts where the recording does: on the cast's begin, or on the capture's gate
for a film that opens on a state's own action (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). The
engine runs the whole fight up to that pass, the rounds a drive replays and a mid-cast
state's opening passes among them, and those run on the fight's own steps and spend none
of the recording's frames; the pass the film opens on is the key's first frame
(`RetailStepTrack::arm`). Counted from the fight's first pass instead, a monster cast's
replay ran its earlier rounds' Done bands on the cast's own frames and skipped the arm
table, and `rugi_rogue_pre_element_change` read `.804` against its plain `.954` (`.970`
started on the cast). The seat still does not fit every capture-band film: on
`battle_dohaty_dohati_chaos_breath_mid_cast` retail's arm 1 runs `65` frames at step `4`
over `390` vsyncs, the engine on the track runs the same frames in `259` ticks, and the arm
reads `.47` against the plain run's `.93`. Read a film the track takes down as the seat's
miss, not as the law's.

The pass that arms the track has opened its frame already, on the engine's step: on a
pre-cast film that is the inject pass that leaves the SM in `0x28`, priced on the lead-in's
table (`595`, step `3`) where the recording's frame runs on the prompt's ring (step `2` on
seventeen of the enemy set's fifty-three pre-cast films). Arming re-times that frame from the
tick it opened on to the step of the recording's frame just ahead of the key's first
(`RetailStepTrack::entry_step`, `BattleFrameClock::retime_open_frame`). The lead-in's census
reprice (`World::reprice_opening_pass_on_census`) stands down under an armed track: it had put
the engine's census price for the cast begin back over the step the track had just handed the
next pass, so the first `0x29` frame ran the engine's step. With both, `ropeway_orb_pre_jewel_beam__2D`
reads `.988` against `.948` on the recording's steps and no other pre-cast film moves more than
`.003` (Megaton Press `.978` to `.981`). The plain film is untouched: its pairs follow the game
clock, so the cast begin's frame length alone moves no pair, and its own price is close to
retail's. Over the fifty-three, the port's census price for the `0x28` frame sits a median `2`
hblanks under the recording's (`-32` to `+22`), and only Orb's Jewel Beam crosses the `0x1FF`
rung on it (`516` against `503`).

A film that opens on the capture's gate has no arming pass of its own to re-time: the
gate tick stands inside retail's frame at the state's instant, which the engine opens on
the seated cost ring's step. That need not be the step byte the state's frame was paced
on, and the frame-phase seat (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`, the vsyncs to the
recording's next pass) only lands on the recording's own step. On a track the gate's
frame takes the recording's step first (`World::seat_retail_gate_step`).
`battle_bylon_gimard_v2_tail_fire_mid_cast` opens on step `2` with a ring whose law
reads `3`: its first pass ran a tick late on a step-`3` frame, and every later pass of
`0x2B` sat a step behind retail's on the film's clock.

<a id="a-frames-step-belongs-to-its-own-pass"></a>

### A frame's step belongs to its own pass

A track line is one value of the frame
counter (`gp+0x480`, bumped at the head of `FUN_80016B6C` at `0x80016BA8`), keyed on
the state on the frame's first row and carrying the step on its last. The pass's logic
runs after the counter's first row: across the recordings no change of state or phase
lands on a frame's first row, so that row holds the state the pass opens on, the state the
pass before it left. The step column is the pass's own drain. Water Crystals' arm
countdowns (`capture_countdown::WATER_CRYSTALS`, re-armed by `Add`, so a residue carries)
end every arm on the frame the recording shows when each pass drains by its own frame's
step, and a frame late when it drains by the frame before's: arm 1 opens behind a
step-`3` frame and its eight step-`4` frames drain `256` exactly. A retail pass also
spans its own step: the next pass's logic lands that many vsyncs later. So the track
hands a pass's step on as the pending step the next frame claims
(`World::take_pending_frame_step`), the way an arm table's goes in, and the next pass
both drains by it and spans it; the arming pass hands on the recording's first. Keyed on
a frame's last row with its own step and re-timed onto the frame the pass had just
opened, every frame spanned retail's length while the pass after it drained by the
frame before's: Water Crystals' first arm-1 pass drained `24` where retail's drained
`32`, and the one step-`3` frame of arm 3 fell outside it, so arm 3 ran `128` game frames.
A recording that opens on a state's own instant can open on a frame whose pass ran before
the first row; no `rand()` draw lands in it (every battle pass makes the frame driver's
discarded draw), and the track leaves it out. Handed on, its step ran Lip King's first
arm-1 pass on the leftover step `3`, and Kiss of Death read `.899` where it reads `.993`.
The rows cannot see a draw ahead of the first row, though: a first frame whose logic ran
before the recording shows one word throughout. The state's seed word (`0x80009010`)
can. Where the first frame's word differs from the state's, that frame's pass drew
between the state and the recording, the engine runs it from the gate (its first pass
draws onto the first row's word), and the track keeps it, however many rows it holds.
That pass opened on the state's instant, so the track keys it on the state's own key
(`ctx[+0x07]`, and `ctx[+0x279]` inside the bands), not the first row's, which already
holds the state the pass left: a strike state's opening pass leaves `0x1E` for `0x1F`, a
capture band's leaves phase `0` for `1`, and keyed on the row, the kept step went to the
pass after it (`tunnelb_mush_mush_strike` `.960` to `.905`, Lip King's Kiss of Death `.994`
to `.895`, Chaos Breath `.984` to `.719`). Dropped where the key holds, `0x2B` of
`battle_jou_zenoir_v3_grand_claw_mid_cast` handed out its first step `4` a pass early
(`.967`, kept `.999`), and so did King Frog's strike (`.958`, kept `.982`) and Neo Grude's
(`.975`, kept `.994`). Left out, every later pass of
`battle_garmel_zenoir_fire_claw_mid_cast`'s film ran the step of the frame after
retail's: the projectile flew a step-`3` pass where retail's flew a step-`2` one, and the
trail it drops stood `29` units along the flight. On `--retail-steps`, `0x2B` reads
`.883` to `.973` and the film `.933` to `.970`; Moldy Breath `.977` to `.997`, Thunder
Burst `.986` to `.990`; Kiss of Death, Twin Tomb's strike, Kemaro's `0x90` and Plasma
Strike read the same. A harness seat.

On a strike state the kept frame is the walk's: `battle_retona_king_frog_strike`'s state
holds the walk's cursor `168`, its first row `192`, and the engine walks `168` to `192` on
its first pass. Left out, the frame handed each later pass the step of the frame after
retail's: the walk's step-`4` passes landed a pass early, its cursor stepped `32` where
retail's stepped `24`, and the camera stood a pass ahead. Kept, the camera stands on
retail's every row, and Nova Lv3's strike reads `.984` to `.989`. Keyed on the first row's
phase instead of the state's, a capture band kept its frame on the wrong key: Kiss of Death
`.894`, Thunder Storm `.996` to `.927`, White Shield `.995` to `.851`. A harness seat.

`body.csv` and `seats.csv` are read at another point in the vsync than `rates.csv`, so on a
commit vsync the clip column can still name the outgoing clip while the cursor is already
`0` and the rate the new clip's. `battle_jou_party_vahn_chain_open` shows clip `0x10` at
cursor `0` on the vsync before `0x11` appears. This is the commit of `0x11` read early,
not a re-commit of `0x10`.

A `--physical` film has three traps of its own, each closed in the driver or the
recorder. It keeps the capture's re-seat (`PHYSICAL_KEEP_ENV`), which stands the round
on the capture's ground; it lets go of the drive at its gate
(`ScreenshotConfig::battle_drive_released`), because the drive's steer pins the yaw
counter for as long as the state lasts and leaves the camera short by what the state
would have drifted, and the release also answers the two capture-band polls the drive
held (`prev_action_cleared` on `0x6F`, `sound_bank_ready` on `0x6E`), which nothing
else answers once the drive stops: a state saved inside `0x6F`
(`battle_map01_gomboo_steal_mid_cast`) otherwise parks the band there for the whole
run, and the release also stands every seat on the capture's ground, its live pair
and heading (`LEGAIA_BATTLE_GROUND_SNAP`, `ground_snap::snap_battle_ground` with no
body pair), because the action framing's yaw is the counter less the framed seat's
heading and the replay's rounds need not have turned or walked a seat where retail's
did (`battle_nilboa_amethyst_heal_mid_cast`'s two monsters stood at `0x800`, the film
`.795` to `.866`); and the score keeps the recording's first action only
(`Side::first_action_only`), because a recording's tail can hold the next actors'
whole turns, and the alignment prefers a later actor's complete run of states to a
capture that starts inside the strike loop. The first action is the one the first
frame shows: an inject ahead of an earlier actor's turn
(`party_basic_attack_vs_gobu_gobu`, where Gobu Gobu acts before Vahn's cast) logs
that turn's Done band before any frame, and the cut does not count it. A strike's
second clip and every melee roll are
a draw, so a strike film wants `--strike-deal`, or it scores another hand: Thermo's
strike lands clip `7` twice on the engine's stream where retail's second is `8`.

A party art's film can also open on another target. The replay plays the capture's
earlier rounds on plain Attacks, and a harvest's opening rounds sat out on Spirit, so
the replay's swings can kill the monster the capture holds standing, and the acting
seat's art lands on the next one: `jou_gala_heavens_drop_strike_h6`'s Gala struck slot
`4` where retail's strikes slot `3`, the camera stood some `950` units of yaw off, and the
film read `.764`. The driver reads the two sides' first body rows, and when the target's
live pair parts by more than a body's width on a party film it records the engine side
again with the other members on Spirit (the drive's `spare`); `engine-spare.txt` in the
film directory remembers it. Re-recorded, the film reads `.946` and its camera is retail's
through the strike states. A harness seat.

Two more seats stand the gate on the state's own instant rather than on the
still's. The capture's clip seeds (`LEGAIA_SEAT_BATTLE_CLIPS`) put each body on
the displayed frame, two passes older than the RAM, which is right for the still
and wrong for a film that runs on from the gate: the driver seats the acting body's
clip and node cursor read off the state (`state_opening_cursor`,
`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`, taken on the gate's tick). The seat lands a
one-shot clip too (`World::seat_acting_clip_cursor`), where a still's clip seed
re-poses only a loop: the cast clip the gate stands in was committed on the replay's
clock. Refused, Caruban's Fire Breath clip `9` opened its films a step-`2` pass ahead
of retail's (cursor `48` against `40`), case `0xA`'s yaw, which reads the cursor, ran
`15` units ahead, and the full-party films read `.930` / `.927` where they read
`.964` / `.959` seated. It moves a one-shot only within a pass of the replay's
cursor (`16` units): a state saved mid draw tick can hold an after-image's older
cursor in the node word, and `cave01_theeder_thunderbolt`'s `8` stood its
Thunderbolt `32` units behind the body retail's recording shows. The other bodies stand on the state's RAM too
(`state_body_cursors`, `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS`, loops only): the still's
clip seeds land on a capture frame a film never reaches, so the party idled on the
replay's phases (`132`, `72`, `108` where the `_2_` state holds `96`, `112`, `48`),
and seated the two films read `.967` / `.963`.
A spell film seats them on the cast begin with the caster's cursor, from retail's
own begin row (`retail_begin_body_cursors`: the first `rates.csv` / `seats.csv` row
under `0x28` / `0x3C`, on engine slots): its replay idles the bodies through a fresh
fight, and `teien_berserker_pre_spore_gas`'s party reached the begin on `72`, `36`,
`72` where retail's stands on `0`, `0`, `96`. Seated, that film reads `.983` for
`.925` (arm 1 `.808` to `.98`) and `rugi_berserker_2_pre_spore_gas` `.973` for
`.965`. `--no-body-seat` leaves them on the replay's. A harness seat.
A cursor inside a loop's last keyframe span seats where it stands (`MonsterAnimPlayer::seek_sixteenths` clamps on the last sixteenth, not the last keyframe's start): the natural-end test reads whole keyframes, so retail's `132` on a nine-keyframe idle wraps on the next step-`3` pass. Seated on `128`, `chitei2_gilium_strike`'s Vahn wrapped a pass late, stood one idle keyframe behind when Gilium's hit turned him, and took heading `108`, where the bearing off retail's pose that pass is `110`; his backstep's `x` then floored a unit short of retail's `-3` each pass and Gilium's strike yaw ran `+9`. Seated, the film's camera is retail's to the unit.
And a monster
striker's committed queue `+0x1DF..` goes on the drive (`state_strike_queue`, the
`q` field) unless the still already steered it: the picker drew those clips before
the state was saved, and a replay that reached the gate on another pick swings
another clip. `battle_geremi_ogre_strike`'s Ogre walked from cursor `72` where
retail's stood on `96`, then swung `09` where retail's queue holds `07 07`; seated
on both, every segment runs retail's length and the film reads `.983` for `.920`.
Neither is a deal: both are bytes the state holds, and `--strike-deal` still owns
the later draws. A still gated on the first swing's clip and cursor (the drive's `k`
/ `u`) has steered it already, and the driver adds no `q` there: steered again on
top of that gate, `battle_rugi_barra_strike` and `battle_taiku_topaz_strike` never
met it and recorded no frame (now `.995` and `.987`), and
`battle_dohaty_nova_v2_strike` reads `.993` for `.976`. A harness seat.

A capture director's saved seat pairs are RAM the gate stands on as well. Scythe
Wind's arm 2 saves the caster's live pair (`0x801F89DC`) and arms 3 and 4 write it
back on every pass, as arms 0 to 4 do the victim's (`0x801F89D4`), so on a gate inside
those arms each saved word equals the live pair the state holds. The replay saved its
own on the passes before the gate: `battle_dohaty_nova_v2_scythe_wind_mid_cast`'s
replay was still walking in when its arm 2 ran, so the saved pair stood `72` units
nearer the victim than the state's, the gate's first pass carried Nova there, and the
Done band framed her off retail's seat (case 6's yaw `66` units off, `.726`). The gate
re-takes the pairs off the seated ground (`World::reseat_capture_pins_on_gate`,
`scythe_wind_reseat_pins`): the film reads `.953` for `.919`, its camera `1.66` px
for `3.76`. A harness seat.

A cast whose hits are the melee kernel's takes the deal too. PROT 0952's Astral
Slash stages Gaza's four-beat clip, each beat a block roll: retail's first roll
lands and the three behind it cannot block a victim mid-reaction, while the
replay's own stream blocked the first and so all four. The capture's drive
holds no strike hand there, so `--strike-deal` deals the hit words alone
(`strike_deal::deal_hit_words`), from a recording made with `--hit-trace`.

<a id="the-headings-stand-with-their-pairs"></a>

The headings stand with their pairs. A strike's attacker re-faces every pass onto its
target's body pair, which the target's heading turns about its live pair, so a heading
seated on the replay's pair moved the attacker's bearing off retail's: in
`battle_dolk_drake_ghost_strike` the drake stood `15` units off its captured pair, and
Vahn's captured heading `145` swung the framing's yaw a further `30` units round
(`.876` with no heading seated, `.814` with headings alone, `.964` with pairs and
headings). `battle_balden_devil_pump_strike` (`.898`, `.842`, `.920`) had its whole row
up to `168` units off. `battle_vell_nighto_49_strike` (`.741`, `.697`, `.688`) is the
case where the heading was right and the frame step was not: its films read low until
the frame's draw load drove the step
([the frame step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-frames-draw-load)).

<a id="the-frames-after-the-gate-run-on-the-captures-ring"></a>

The frames after the gate run on the capture's frame-cost ring. A replay whose
history left the party's step inside its sixteen passes, or one that replays a cast,
keeps the default step up to its gate (`LEGAIA_BATTLE_PARTY_STEP=0`,
`RetailBattle::replay_keeps_default_step`), which is what the stills measure best on.
Held for the whole film, the pin would run a full party's strike at `2` against retail's `3` from its first frame and drift the yaw two units a pass, so the seed also hands
the child the capture's ring `0x80084098` and cursor (`LEGAIA_BATTLE_COST_RING`,
`frame_cost_ring`). At the gate release the child stands the engine's `FrameCostRing`
there and lifts the pin (`World::seed_frame_cost_ring`), so the frames after it take
the ring's step and then the measured costs
([the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds)). It is a
harness seat: the walk up to the gate is unchanged and no play path reads it. Over the 81 strike films step agreement with retail reads `.90` with it, `.80` without, and the mean `within` `.842`
against `.838`; Cort 181's strike reads `.860` against `.763` (yaw error `5` against `86`). Only a capture in the strike loop `0x1E..=0x20` takes the ring; a cast keeps its
pin past the gate: its module arms run on their own step tables, and the Death Game films lost `.05` of `image` off the pin while
their yaw closed.

An injected cast seats the caster's clip and cursor on its begin
(`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`) beside the pose: a heal's `0x3D` waits out the idle
the caster stands on.

## The camera channel

`legaia-engine cast-sequence-score` writes `camera.csv` beside the report: **every**
retail vsync row paired with its engine tick, RAM against RAM, on the segment
alignment and the game clock the image pairs use, so no display lag. Each row holds
the pass step, pitch, yaw, the TR trio and the focus pair on both sides. A summon module's
seek arm holds the engine's whole frame, so its still ticks are left out of the pairing's
offset, as the image pairs leave them: paired one for one they read as a pan the engine
stopped. `--camera-only`
writes the file and reads no frame, so a recording whose frames have been deleted
(or one made with `LEGAIA_DIAG_CAST_SEQ_EVERY` raised to skip them) still scores.
The driver forwards the flag.

[`cast-camera-rank.py`](../../../scripts/ci/cast-camera-rank.py) reads a directory of films
and ranks them by the camera error instead of the image score: per film the first
row past `--px` pixels, the error held for `--sustain` rows per channel, and two pixel
columns, the mean displacement of six world probes around retail's focus projected
through each side's pose. `raw px` is the pair's own error. `law px` takes the best
engine tick within one frame step of the pair, so a pass boundary that fell a vsync
apart reads as pacing, not as a framing error. A shot that dollies through the eye (TR z
below `800` on a module's fly-by) counts zero rather than an unbounded number. Two
directories compare, by film name.

Read the top of the list against the mechanisms it has held: a capture body with no
camera director holds the pose `0x6F` left (a `law px` in the tens across whole arms);
a finishing arm that stores the wrong yaw counter leaves a Done-band yaw error that
grows along the ease; a film that opens inside a module arm or in `0x71` carries the
state's seated pose, not the arm's tween, and its first segment is the harness's, not
the game's. An engine seat at another `acting` seat than the retail recording is a
pairing artefact as well. These are read off the film, not the score.

A tween whose engine column reads retail's previous row on every pass, from the arm's
first row to its last, is a shot armed a pass late: the body-paced Seru directors made
an arm's pass shot on the next arm's first tick until the host called them again behind
the body ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)), and the
`0x88`, `0x8A` and `0x8B` films read `.04` higher with it.
