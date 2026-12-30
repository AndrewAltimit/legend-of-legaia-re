# Cast-sequence oracle: the camera

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the camera against the frame step and the camera channel of the report.

## The camera against the step

Both sides write the camera pose to `cam.csv`. Read at the pairs of the score
(`shown_vsync` on retail's side, `engine_tick` on the engine's), it gives the camera's
error frame by frame. Record the cast twice, with and without `--retail-steps`, to find
the cause of an error. An error that disappears with `--retail-steps` comes from the frame
step. One that remains comes from the framing or from a seeded value ([the frame
step](../../subsystems/battle-stage-camera/frame-step.md)).

The party Tactical Arts chains in `jou` are an example of a frame-step error. Retail's
frame cost (`cost`, the ring's newest entry) climbs over the strike loop from `551` to
`699` hblanks and reaches the clamp a frame before the arts shout's commit, so the commit
pass already runs at step `4`. The engine's costs are `630..656` and reach the clamp on the
pass after the cue. Mid-stream, retail has one frame at `652` (step `3`) between clamped
ones. The emulator's cost decides a frame within a few hblanks of the `0x2D0` boundary, so
the port does not fit it.

### Start of the step track

The step track starts where the recording does: on the cast's begin, or on the capture's
gate for a film that opens on a state's own action
(`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). Up to that pass the engine runs the fight on its own
steps and uses none of the recording's frames. The pass the film opens on is the key's
first frame (`RetailStepTrack::arm`).

| Film opens on | First frame |
|---|---|
| The cast's begin | The inject pass leaves the state machine in `0x28`, and its frame is already open on the engine's step: priced on the lead-in's table (`595`, step `3`), where the recording's frame may run on the prompt's ring (step `2` on about a third of the enemy set's pre-cast films). Arming re-times that frame, from the tick it opened on, to the step of the recording's frame just before the key's first (`RetailStepTrack::entry_step`, `BattleFrameClock::retime_open_frame`). The census reprice of the lead-in (`World::reprice_opening_pass_on_census`) is off under an armed track, so the first `0x29` frame runs the recording's step |
| The capture's gate | There is no arming pass. The gate tick is inside retail's frame, which the engine opens on the step of the seeded cost ring. That step can differ from the one the state's frame was paced on, so the gate's frame takes the recording's step first (`World::seat_retail_gate_step`). `battle_bylon_gimard_v2_tail_fire_mid_cast` opens on step `2` with a ring that gives `3` |

The frame-phase seat (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`, the vsyncs to the recording's next
pass) is correct only on the recording's own step. A film without the track is not
affected: its pairs follow the game clock, so the length of the cast-begin frame does not
change them. The port's census price for the `0x28` frame is within a few dozen hblanks of
the recording's. Only Orb's Jewel Beam crosses the `0x1FF` boundary on it (`516` against
`503`).

The track does not fit every capture-band film. On
`battle_dohaty_dohati_chaos_breath_mid_cast` retail's arm 1 runs `65` frames at step `4`
over `390` vsyncs, and the engine on the track runs the same frames in `259` ticks. If a
film scores lower on the track, suspect the track and not the framing.

<a id="a-frames-step-belongs-to-its-own-pass"></a>

### Frame step of a track line

A track line is one value of the frame counter (`gp+0x480`, bumped at the head of
`FUN_80016B6C` at `0x80016BA8`), keyed on the state on the frame's first row and carrying the
step on its last. The pass's logic runs after the counter's first row. Across the recordings no change of
state or phase is on a frame's first row, so that row holds the state that the previous
pass left.

The step column is what the pass drains. Water Crystals' arm countdowns
(`capture_countdown::WATER_CRYSTALS`, re-armed by `Add`, so a residue carries) end every
arm on the frame the recording shows only when each pass drains by its own frame's step
(arm 1 opens behind a step-`3` frame and its eight step-`4` frames drain `256` exactly). A
retail pass also spans its own step: the next pass's logic runs that many vsyncs later. The
track therefore passes a step on as the pending step that the next frame takes
(`World::take_pending_frame_step`), as an arm table does. The next pass drains by it and
spans it. The arming pass hands on the recording's first step.

A recording that opens on a state's own instant can open on a frame whose pass ran before
the first row. The seed word decides whether the track keeps that frame, because every
battle pass makes the frame driver's discarded `rand()` draw:

- If the first frame's word equals the state's seed word (`0x80009010`), no pass ran
  between them, and the track leaves the frame out.
- If it differs, the frame's pass ran between the state and the recording. The engine runs
  it from the gate (its first pass draws onto the first row's word), and the track keeps
  the frame, however many rows it has. It is keyed on the state's own key (`ctx[+0x07]`,
  and `ctx[+0x279]` inside the bands). The first row already holds the state that the pass
  left: a strike state's opening pass leaves `0x1E` for `0x1F`, a capture band's leaves
  phase `0` for `1`.

If such a frame were left out, every later pass would run the step of the frame after
retail's. `battle_garmel_zenoir_fire_claw_mid_cast`'s projectile would fly a step-`3` pass
where retail's flies a step-`2` one. On a strike state the kept frame is the walk's:
`battle_retona_king_frog_strike`'s state holds the walk's cursor `168`, its first row
`192`, and the engine walks `168` to `192` on its first pass. The track is a harness seat:
a recorded value that only the harness supplies.

`body.csv` and `seats.csv` are read at another point in the vsync than `rates.csv`. On a
commit vsync the clip column can therefore still name the old clip while the cursor is already `0`
and the rate is the new clip's (`battle_jou_party_vahn_chain_open` shows clip `0x10` at cursor `0` on
the vsync before `0x11` appears). That is the commit of `0x11` read early, not a re-commit of
`0x10`.

<a id="what-a-physical-films-gate-stands-on"></a>

### Gate of a physical film

A `--physical` film starts in the middle of a battle, on the state's own instant (its
*gate*). The engine reaches that instant by replaying the fight, so values that depend on
the replay's history have to be set from the state when the gate opens. The driver and the
recorder set the ones below. All of them are harness seats.

| What | Set from | Why |
|---|---|---|
| The round's ground | the capture's re-seat, kept by `PHYSICAL_KEEP_ENV` | The round stands on the capture's ground |
| Every seat's live pair and heading | the capture (`LEGAIA_BATTLE_GROUND_SNAP`, `ground_snap::snap_battle_ground` with no body pair) | The action framing's yaw is the counter less the framed seat's heading, and the replay may not have turned or walked a seat where retail did |
| The drive | released at the gate (`ScreenshotConfig::battle_drive_released`) | The drive's steer would pin the yaw counter for as long as the state lasts |
| The acting body's clip and node cursor | the state (`state_opening_cursor`, `LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`, on the gate's tick) | The capture's clip seeds (`LEGAIA_SEAT_BATTLE_CLIPS`) are for the displayed frame, two passes older than the RAM |
| The other bodies' cursors | the state (`state_body_cursors`, `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS`, loops only) | as above |
| Every body pair `+0x3C` / `+0x40` at a cast's begin | the cast begin's kept RAM where the recording has it (`state_body_pairs`), else the seated poses (`World::refresh_battle_body_pairs_now`) | The separation `FUN_80051078` runs on the pairs in the next pass; pairs decoded from the replay's own keyframes can overlap where retail's do not |
| A monster striker's queue `+0x1DF..` | the state (`state_strike_queue`, the drive's `q` field) | The picker drew those clips before the state was saved |
| A capture director's saved pairs | the seeded ground (`World::reseat_capture_pins_on_gate`) | Some arms write a saved position back on every pass |
| The frame-cost ring | the capture (`LEGAIA_BATTLE_COST_RING`) | It sets the frame step after the gate |

#### Releasing the drive

The release also answers the two capture-band polls that the drive
held (`prev_action_cleared` on `0x6F`, `sound_bank_ready` on `0x6E`). Nothing else answers
them once the drive stops, and a state saved inside `0x6F`
(`battle_map01_gomboo_steal_mid_cast`) would otherwise stay there.

#### One action, or several

The score keeps the recording's first action by default
(`Side::first_action_only`); `--actions <n>` scores the first `n`. A recording's tail can hold the next actors' whole turns, and
the alignment would prefer a later actor's complete run of states to a capture that starts
inside the strike loop. The first action is the one that the first frame shows. An inject
before an earlier actor's turn (`party_basic_attack_vs_gobu_gobu`, where Gobu Gobu acts
before Vahn's cast) logs that turn's Done band before any frame, and it is not counted.

With `--actions`, a segment is paired only with a segment of the same action. Two turns of a round
run through the same states, and a state one side skipped would otherwise take the next turn's. The
later turns also read values the first one does not, so the driver seats them from the state
([the rest of the round](engine-seeds.md#the-rest-of-the-round)), and the hold that keeps the replay
on the state's ground is released when the film's own action ends.

#### Random choices

A strike's second clip and every melee roll use `rand()`, so record a
strike film with `--strike-deal`. Without it the engine plays other clips: Thermo's strike
lands clip `7` twice on the engine's stream where retail's second is `8`. A cast whose hits
come from the melee kernel needs the same option. PROT 0952's Astral Slash plays Gaza's
four-beat clip, each beat a block roll: retail's first roll lands and the three behind it
cannot block a victim mid-reaction. The capture's drive holds no strike hand there, so
`--strike-deal` deals the hit words alone (`strike_deal::deal_hit_words`), from a recording
made with `--hit-trace`.

#### The target

A party art's film can open on another target. The replay plays the
capture's earlier rounds on plain Attacks, and a harvest's opening rounds sat out on Spirit,
so its swings can kill the monster that the capture holds standing. The art then lands on
the next one (`jou_gala_heavens_drop_strike_h6`'s Gala strikes slot `4` where retail's
strikes slot `3`). The driver reads the two sides' first body rows. If the target's live
pairs differ by more than a body's width on a party film, it records the engine side again
with the other members on Spirit (the drive's `spare`), and notes it in `engine-spare.txt`
in the film directory.

#### Clip cursors

A still's clip seed re-poses only a loop. The gate also sets a one-shot
clip (`World::seat_acting_clip_cursor`), because the cast clip was committed on the replay's
clock and case `0xA`'s yaw reads the cursor. It moves a one-shot only within a pass of the
replay's cursor (`16` units), because a state saved mid draw tick can hold an after-image's
older cursor in the node word (`cave01_theeder_thunderbolt`'s `8`). A cursor inside a loop's
last keyframe span is kept as it is (`MonsterAnimPlayer::seek_sixteenths` clamps on the last
sixteenth, not the last keyframe's start). The natural-end test reads whole keyframes, so
retail's `132` on a nine-keyframe idle wraps on the next step-`3` pass. Set to `128`
instead, `chitei2_gilium_strike`'s Vahn would wrap a pass late, and every later bearing would
be off.

#### Other bodies

A spell film sets the other bodies on the cast begin with the caster's
cursor, from retail's own begin row (`retail_begin_body_cursors`: the first `rates.csv` /
`seats.csv` row under `0x28` / `0x3C`, on engine slots). Its replay idles the bodies through
a fresh fight: `teien_berserker_pre_spore_gas`'s party reaches the begin on `72`, `36`, `72`
where retail's is on `0`, `0`, `96`. `--no-body-seat` leaves them on the replay's cursors. A
gate film also sets each body's walk cursors (`+0x1F5` over the effect script, `+0x1F6` over
the cue track). With the clip cursor alone, the second Lizard of `map03_scale_lizard_strike`
would shed a puff on the film's first pass that the state's has already shed, three `rand()`
words that retail never draws.

#### The strike queue

A replay that reached the gate on another pick swings another clip
(`battle_geremi_ogre_strike`'s queue holds `07 07`). The later draws still come from
`--strike-deal`. A still gated on the first swing's clip and cursor (the drive's `k` / `u`)
has set the queue already, and the driver adds no `q` there. With it,
`battle_rugi_barra_strike` and `battle_taiku_topaz_strike` would never meet their gate.

#### Saved pairs

Scythe Wind's arm 2 saves the caster's live pair (`0x801F89DC`), and arms 3
and 4 write it back on every pass, as arms 0 to 4 do the victim's (`0x801F89D4`). On a gate
inside those arms each saved word equals the live pair in the state. A replay saves its own on
the passes before the gate, while the body is still walking in, so the gate takes the pairs
from the seeded ground again (`scythe_wind_reseat_pins`).

<a id="the-headings-stand-with-their-pairs"></a>

#### Headings

The gate sets pairs and headings together. A strike's attacker turns every pass
towards its target's body pair, and the target's heading rotates that pair about its live
pair, so a captured heading on the replay's pair would turn the attacker off retail's bearing.
In `battle_dolk_drake_ghost_strike` the drake stands `15` units off its captured pair, and
Vahn's captured heading `145` swings the framing's yaw a further `30` units round.
`battle_vell_nighto_49_strike` is a case where the heading is correct and the frame step is
not: its films depend on the frame's draw load ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-frames-draw-load)).

<a id="the-frames-after-the-gate-run-on-the-captures-ring"></a>

#### The frame-cost ring

A replay whose history left the party's step inside its sixteen
passes, or one that replays a cast, keeps the default step up to its gate
(`LEGAIA_BATTLE_PARTY_STEP=0`, `RetailBattle::replay_keeps_default_step`), because the stills
score best on it. For a whole film, a full party's strike would then run at `2` against
retail's `3` from its first frame, and the yaw would drift two units a pass. The seed
therefore also gives the child the capture's ring `0x80084098` and cursor
(`frame_cost_ring`). At the gate the child fills the engine's `FrameCostRing` from it and
lifts the pin (`World::seed_frame_cost_ring`), so the frames after it take the ring's step and
then the measured costs ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds)). The
walk up to the gate is unchanged. Only a capture in the strike loop `0x1E..=0x20` takes the
ring. A cast keeps its pin past the gate, because its module arms run on their own step
tables.

An injected cast also sets the caster's clip and cursor on its begin
(`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`), beside the pose, because a heal's `0x3D` waits for the
end of the caster's idle clip.

## The camera channel

`legaia-engine cast-sequence-score` writes `camera.csv` beside the report: every
retail vsync row paired with its engine tick, RAM against RAM, on the segment
alignment and the game clock the image pairs use, so there is no display lag. Each row
holds the pass step, pitch, yaw, the TR trio and the focus pair on both sides. A
summon module's seek arm holds the engine's whole frame, so its still ticks are
left out of the pairing's offset, as the image pairs leave them. `--camera-only`
writes the file and reads no frame, so a recording whose frames have been
deleted (or one made with `LEGAIA_DIAG_CAST_SEQ_EVERY` raised to skip them)
still scores; the driver forwards the flag. The same run scores the cues to
`sound.json` and, where both sides logged their key-ons, `voices.json`
([SPU key-ons](sound.md#voices)).

The driver still scores frames on a camera-only run until the recording's [drive seek
seat](seru-set.md#drive-seek-time) is settled, because the seat is read off the frame
report. Run on the default seat, a film whose recording settles on `4` can lose a pass
to the drive and with it the camera: `0x9C`'s arm 3 read `16.7` px on seat `2` and is
equal on `4`. A recording whose frames are gone keeps whatever seat `drive-seek.txt`
holds, and the driver says which.

[`cast-camera-rank.py`](../../../scripts/ci/cast-camera-rank.py) reads a directory of films and
ranks them by the camera error. It reports, per film, the first row past `--px`
pixels, the error held for `--sustain` rows per channel, and two pixel columns, the mean
displacement of six world probes around retail's focus projected through each side's pose.
`raw px` is the pair's own error. `law px` takes the best engine tick within one frame step of the
pair, so a pass boundary that is a vsync apart does not count as a framing error. A shot
that dollies through the eye (TR z below `800` on a module's fly-by) counts zero,
because the projection is unbounded there. Given two directories, the script compares them by film name.

Causes found for films at the top of the list:

- a capture body with no camera director holds the pose `0x6F` left (a `law px` in the tens across
  whole arms);
- a finishing arm that stores the wrong yaw counter leaves a Done-band yaw error that grows along
  the ease;
- a film that opens inside a module arm or in `0x71` carries the state's seated pose, not the
  arm's tween, so its first segment does not measure the engine;
- an engine seat at another `acting` seat than the retail recording is a pairing artefact;
- a tween whose engine column reads retail's previous row on every pass, from the arm's first row
  to its last, is a shot armed a pass late (the body-paced Seru directors make an arm's pass shot
  behind the body,
  [cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)).
