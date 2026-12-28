# Real retail PCM: the CD drive and cue timing

Part of [audio](../audio.md): how a CD seek delays a cast's voice, on which vsync a ring cue
sounds, and how retail's frame times are carried into the comparison. Terms are defined on [the
PCM overview](pcm.md).

<a id="the-round-cards-line-waits-for-the-sled"></a>

## ROUND card line

The Muscle Dome's ROUND card line sounds only after the drive has finished two seeks. The hub
raises the line (`FUN_8003D53C(0x1F, round, 0x54)` at `0x801CFF6C`) as the battle's pre-stage
ends, and the pre-stage's last act moves the head to `XA1`. Frame-stepped, `minigame_muscle_dome`
seeks `XA1` from the pre-stage's reads on vsync `97`, raises the line on `101`, seeks `XA32` on
`121` once the first seek is done, and is heard on `164`. Started on the figure for a head already
in the file, the line would sound `0.80` s early against the theme behind it. The port runs the
two seeks on the drive model (`battle_cd_drive::dome_round_line_cycles`,
`AudioDirector::set_xa_start_lead`). Grade `capture` for the order, the model for the lengths.

<a id="the-drive-holds-a-summons-voice"></a>

## Seek before a summon's voice

A summon's voice waits for the drive. The summon module seeks to its clip file on one arm
(`FUN_8003EAE4`, Orb's `(0, 0xC)` at `0x801F6B98`) and polls it on a later one (`FUN_8003F2B8(1)`,
`CdSync(1)`, at `0x801F6BB8`), returning busy until the seek is done, and only then calls the head
cue. The battle's seek-ahead selector (`FUN_8004DA00`) has just sent the drive to the caster's
fanfare file, and the module's `CdlSetloc` blocks the game loop until that seek ends.

`scripts/mednafen/drive-timeline.py` steps a state frame by frame and logs the module phase beside
mednafen's drive. On `orb_summon_mid_cast` the seek arm holds `27` vsyncs behind the selector's
`XA27` seek, with the audio level frozen at `211` and almost nothing else in RAM moving; then the
`XA13` seek runs `29` vsyncs under the poll arm while the frame loop runs. Every seek of the five
summon states fits one formula: `0.3` s plus a full-disc traverse a second, plus two vsyncs of
logical seek ([`battle_cd_drive`](../../../crates/engine-battle-vm/src/battle_cd_drive.rs)).

### Port of the summon seek

- The selector's seek runs once the side-band stage drops ([selector seek
  order](pcm-drive-late.md#the-selector-seeks-when-the-side-band-drops)), and the module's own on
  its seek arm. Both arms hold while the drive is busy, and the head cue is not called on a busy
  pass.
- The whole frame holds while the seek arm blocks (`World::cast_drive_blocks_frame`).
  `World::tick` steps only the drive; the audio frame (the duck, the cue ring), the camera, the
  actors and the display-frame clock they count on stop. Advancing that clock alone would give the
  camera the held vsyncs as a catch-up on the first pass after.
- The seek and poll arms are read off each image (`module_drive_arms`). PROT 0903..0934 carry the
  pair, and no capture module does.

The wait also sets Orb's and Swordie's voice level. A level change under a sounding clip raises it
to the full CD volume ([playback level](voice-shouts.md#the-cd-input-volume)), and Orb's duck is
still ramping when its voice starts only because the blocked frames held the ramp.

<a id="the-capture-bands-seek"></a>

<a id="the-capture-band-seeks-its-voice-file-too"></a>

## Seek before a capture cast's voice

A monster's special or a boss cast waits for the drive too, one state earlier. Both are
capture-class modules. State `0x6E` calls `FUN_8003EAE4(0, clip)` (`0x801E4F40`) with `clip` the
acting monster's voice file, the byte `0x800787AF[DAT_8007BD09[seat]]` (`0x801E4F18..0x801E4F3C`),
and `0x6F` polls that seek (`FUN_8003F2B8(1)`) before the module's first arm runs.

Frame-stepped, `zora_glare_petrify_pre` and `cort_evil_seru_magic_mid_cast` are both in `0x6F`
with mednafen's `CdlSeekL` in flight to `XA23` and `XA22`'s first sectors, the files Glare's and
Evil Seru Magic's head cues then play from. `0x70` follows `20` and `31` vsyncs on, as the
physical seek's cycles left (`9.64M`, `15.58M`) and the logical seek predict.

`0x6E` itself waits for the module's read. The head stands on the monster's voice file, where the
pre-action wait left it, so the read pays the seek from there. Three specials recorded on Mednafen
from a monster whose file is `XA9` (Earthquake, Big Wave, Scythe Wind) show the same course: a
seek from sector `69273` to the module at `47713..=47769`, a few sectors and a pause, `28` vsyncs in
all, then the seek back to `69273` under `0x6F`, `24` vsyncs.

PCSX-Redux answers any seek at once and holds the two states for `14` and `4` vsyncs. The port uses
the drive model for both:

- **`0x6E`:** `World::capture_module_read_vsyncs`, the read law `seeking_read_vsyncs_milli` from the
  voice file. With the load pauses skipped, which is the play default, it keeps the `14`.
- **`0x6F`:** `battle_cd_drive::capture_seek_vsyncs` from the module's head (`CAPTURE_MODULE_LBA`),
  `33` vsyncs to `XA23` and `32` to `XA22`.

The file is the table's byte, or the one the module's head cue plays from where no executable is
loaded (`voice_cue_clip`). A capture child (film, retail comparison, this channel) keeps
PCSX-Redux's holds up to its gate, which its seeds depend on ([capture band's
reads](../../tooling/cast-sequence-oracle/clock-and-waits.md#the-capture-bands-reads)). On another
drive's battle timing it takes that drive's from the gate on.

### A line in another file

`0x6E` parks the head on the monster's own voice file, but `20` of the `43` pairs of a monster and
a capture-class special play the special's line from another one: Earthquake (`0x4A`) queued on a
Gobu Gobu goes from `XA9` to `XA20`, and Gizam, Nova, Medusa and Cort have such a special of their
own. The module has no seek arm, so the drive travels once the head cue plays, and the line sounds
behind that seek. The Mednafen recording of the Earthquake sends the seek on vsync `64` and reads
on `92`.

The port times it with the arts shout's law (`World::time_capture_line`: the logical seek from the
parked file, then the first sector), which gives `27.5` vsyncs there. On PCSX-Redux's timing the
line starts at once. Grade `disassembly` for the parked file, `capture` for the travel. Pinned by
`cast_voice_head_cue_disc::a_special_in_another_file_waits_for_the_seek`.

A special queued on a monster that does not own it is a usable recording only while the game runs.
Megaton Press (`0x7A`) on a Gobu Gobu stops the game at vsync `336` and `0x2D` stops it at `576`:
the frame counter and the sequencer stand still, and the CD plays the voice file on by itself.

### Seating a seek in flight

A state saved inside such a seek gives the child what the seek has left. With an idle drive the
engine's band would run `18` and `27` vsyncs ahead of the recording, and every sound of the cast
with it. The cast channel reads the rest of the seek off the state's own CD controller
(`PSRCounter` while `DriveStatus` is `2`, plus the logical seek; `LEGAIA_SEAT_CAPTURE_SEEK_LEFT`,
harness-only), and the rows read `0.948` and `0.996`. The summon rows that read as whole-cast
shifts have another cause ([gates behind the
poll](pcm-drive-late.md#a-head-cue-behind-a-gate-the-detector-missed)).

<a id="a-seated-seek-reaches-a-step-and-a-vsync"></a>

### Offset reach of a seated state

A state seated inside a seek gets a wider offset search: the frame step plus one vsync. The seat
rounds what the seek has left up to a whole vsync, and the poll leaves on the first pass after the
seek ends, which on a step-`n` fight can be `n` vsyncs past it. The wider reach
(`pcm-retail --cast-reach-extra 1`, passed by `audio-pcm.py` beside
`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`) is kept like the others only where it scores better. Blazing
Slash and Megaton Press need it, while Glare, Evil Seru Magic and Plasma Strike hold without it.

`gi_delilas_blazing_slash_mid_cast` (step `2`, `14.7` vsyncs of seek left, seated `17` with the
logical seek) fits its cast `2.46` vsyncs before the gate. Held inside the step's reach, the fit
is `0.71` vsyncs off, and the whole-recording lag follows the loud cast and leaves the score
`1.74` vsyncs off it (seconds `10` and `14` read `0.31` and `0.45`). `cast_core` does not show
this, since a resumed SPU is quiet enough for that lag to follow the cast alone. Harness-only.

<a id="the-pre-action-wait-polls-the-selectors-seek"></a>

## Seek before an action starts

Every battle action waits for the acting character's voice file. State `0x0A` makes the same poll,
`FUN_8003F2B8(1)`, and the command it waits on is the battle seek-ahead selector's. `FUN_8004DA00`
seeks the acting seat's voice file once per action behind its latch `0x8007BDB0`:

| Actor and action | File |
|---|---|
| party Attack and Spirit | `(slot - 1) * 2` (`0x8004DAFC`) |
| Item | `slot + 0x19` |
| Magic | `slot + 0x19` or `7` |
| monster | its `0x800787AF` byte |

`evil_medallion_rage_battle` is in `0x0A` with mednafen's `CdlSeekL` in flight (`2.87M` cycles
left) and leaves for `0x0C` nine vsyncs on. An idle drive would leave on its third and play every
sound of Rage's five-strike string six vsyncs early. The cast channel seats the seek there too
(`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`, harness-only).

<a id="a-ring-cue-keys-on-the-vsync-its-drain-ran-in"></a>

## Ring cue timing

A ring cue sounds on the first vertical blank after its frame's work, and not at the end of the
frame's step. `FUN_80016B6C` drains the ring at its head (`0x80016BF8`). Only after the frame's
remaining work does it read the frame's time (`jal 0x800173BC` at `0x8001703C`), which it stores
to the ring `DAT_80084098` (`sh s0,0x0(v1)` at `0x800170B8`) before it waits out the step. The
drain stages the cue and does not key it: the cue key-on `FUN_80065034` sets the voice's bit in
the key-on accumulator `0x801CDB48`, and the next vertical blank's sound tick writes it to the SPU
at its head (`FUN_80062F98` → `FUN_80065BAC`, `SpuSetKey(1, ..)` at `0x80065F74`; [the steal's
key-ons](../battle-stage-camera/frame-cost-console.md#a-real-consoles-frame-cost)). On the steal's
step-`2` frames that work runs `1.3..1.6` vsyncs and on its step-`3` frames `1.5..2.7`
(`drive-timeline.py`'s `frame_cost` column, the pacer's newest sample).

The cast channels' step tracks carry each frame's time as a fourth column (`RetailStepTrack`,
`BattleState::retail_frame_cost`). A held ring batch keys `cost / 263` whole vsyncs into the frame
and at least one (`LEGAIA_DIAG_CAST_RING_AT_FRAME_COST`), rounded up as retail's flush does under
`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`; a track line without a time keeps the step. On the tracks
recorded with times the `cast_steps` / `cast_core_steps` rows read as follows. The steal's, whose
step-`2` and step-`3` frames differ most between the two holds, reads `0.986` / `0.931` held to
the drain's vsync.

| State | Held a step | Held to the drain's vsync |
|---|---|---|
| `evil_medallion_rage_battle` | `0.730` / `0.972` | `0.747` / `0.977` |
| `gi_delilas_blazing_slash_mid_cast` | `0.866` / `0.998` | `0.890` / `0.998` |

On the engine's own clock the hold uses the price of the pass that pushed the batch. The census
closes a pass at the head of the next tick (`World::close_pass_after_census`), so the director
leaves the batch a tick for that price and holds it from the tick it was pushed on
(`AudioDirector::route_world_sfx`). Read on the pushing tick, the price would be the pass
before's, and a cue pushed by an expensive pass behind a cheap one would key a vsync early: the
steal's first swing after each art commit, `81` and `192` against retail's `82` and `193`.

Zenoir, Theeder and Guilty Cross read the same either way, to `0.001`. Rounding the time to the
nearest vsync instead reads the steal `0.823` / `0.740`. Rage's step-`4` frames store the clamp
`0x2BC`, which names no time past it; its overrunning frames are [timed off `VSync`'s
return](#a-frames-length-is-timed-off-vsyncs-return). Harness-only, as the hold is.

<a id="a-frames-length-is-timed-off-vsyncs-return"></a>

## Frame length

A game frame's length is read from the count `VSync` returns on. `VSync(n)` (`FUN_8005FB84`)
stores it to `0x800797D4` (`0x8005FCA0`), so in a per-vsync RAM image a frame opens on the vsync
that word changes to and lasts to the next change. The frame counter `gp+0x480` is less exact: it
increments at the head of `FUN_80016B6C`, after the frame's logic, so its rows straddle two real
frames.

The first frame of a more expensive run overruns its step. The pacer passes `VSync` the step the
frame before stored (`lbu a0,0x7e(a0)` at `0x800171B0`, `0x1F800392`) and only then copies the new
step over it (`0x800171D8`), so a frame whose work runs past that step's last blank runs on to the
first blank after it.

### Step tracks

`scripts/mednafen/vsync-step-track.py` writes a step track off such a recording's images, with the
frame's raw time as its cost and each overrun as `over=n` (`drive-timeline.py --steps-out` writes
the same word off its own rows). A frame the track names runs its step and those vsyncs
(`RetailStepTrack::last_over`). On the engine's own clock the frame-span rule prices such a frame
(`frame_clock::frame_span` on the step the frame before stored).

Two limits apply:

- Theeder's summon-load frames run `19` and `21` vsyncs past their step, blocked inside the
  module's CD reads, which the engine's drive model already times. Counted as overruns as well,
  its `cast_steps` falls to `0.4634`, so its track, and the other summons', carry none.
- A re-recorded track opens on another frame than the WAV beside it (the emulator runs while it is
  paused), so the word is carried onto the WAV's own track by matching the two sequences and not
  by re-recording it.

Harness-only. Grade `disassembly` + `capture`.

### A track and its WAV from one session

A whole re-recorded track does not replace the installed one on most states, even with its WAV
recorded in the same stepping session (`drive-timeline.py --wav-out`). The WAVs are not the
reason: Guilty Cross's, Zenoir's, the steal's, Swordie's and Blazing Slash's come out sample-equal
or within `0.99` second by second of the installed ones, and Theeder's differs after fifteen
seconds (Mednafen's CD timing). Scored on the new WAV and track, `cast_steps` reads close to each
installed track's score:

| State | `cast_steps` | Note |
|---|---|---|
| Zenoir | `0.998` | level `+0.08` |
| Guilty Cross | `0.9798` | |
| Blazing Slash | `0.9931` | |
| Swordie | `0.9898` | its two CD-load overruns (`19` and `21` vsyncs) dropped |
| Theeder | `0.9656` | every `over=` dropped; `0.9675` with only the CD-load ones dropped (`cast_core_steps` `0.9924`), `0.436` spanned whole |
| the steal | `0.509` | the installed track reads `0.837` |

The steal's difference is the frame its track opens on. The re-recorded track, cut either way
(`--steps-out` or `--vsync-steps-out`), carries `37` step-`2` frames ahead of its overrun where
the installed one carries `36`. Dropping every `over=` leaves `cast_steps` at `0.424`, and
dropping that one frame gives back `0.837` exactly.

On the Rage track the `cast_steps` run keys every cue on the vsync Mednafen's key-on accumulator
`0x801CDB48` names in the frame-stepped recording (`_w76-s4b`'s images, the `28` cue-voice key-ons
to vsync `431`), through all three overrunning frames. Grade `capture`.

<a id="the-other-arm-word-casts-hold-the-stills-step"></a>

### Casts without a step track

Mystic Circle, Big Wave, Mystic Shield, Ultra Charge and Final Crisis replay with one seeded step
(`LEGAIA_BATTLE_FRAME_STEP`, `4,112` on Mystic Circle, `2,112` from arm `5` on Big Wave). It holds
every `0x70` pass after the gate, so no capture arm table affects their `cast` rows. Their
one-session Mednafen recordings (`captures/film-retail/_w78-s3/rec`) run Big Wave's arm `6` at `3`
then `4` (vsyncs `66`, `167`) where the held child runs `2` throughout, and Mystic Circle's arm
`3` at `3`. Released on the recording's first tick, the children's bands follow those steps to a
few vsyncs. The rows hold (Big Wave `0.9863`, Mystic Shield `0.995`, the rest within `0.0001`)
except Mystic Circle's, which falls to `0.9594` from `0.962`.

Mystic Circle's four hit cues (`0x16` / `0x15`, retail's keys at `312`, `320`, `328`, `336`) key a
vsync early, and its other six on retail's vsync. Retail's frames there run under the voice's
polls: `766` hblanks on the frame of the `272` pair, `820`, `859`, `863` and `861` on the hit
frames, `781` on the `399` pair's (the track's frame times), so the drain's vsync, the time over
`263` rounded down, reads `2`, `3`, `3`, `3`, `3`, `2`. The held child's passes carry the arm
table's rung as their CPU price (`600` at step `3`, `721` at `4`), which reads `2` on every one.
Its table work under Mednafen's poll share reads `770`, `788`, `815`, `854`, `864` and `791`:
three of the four hits on retail's vsync, the first half a hblank under the rung and the `399`
pair two over it, so that price is not used. Grade `capture`.

Mystic Circle's arm `2` opens by vsync `12` on Mednafen as on the child (a run paused at once,
`--settle 0`, shows it on its first image). A longer settle leaves the first image at `18`, and
the gap's frames are filled in at the state's step, so a track's opening frames are reliable only
from the first image on. Grade `capture`.

<a id="rages-string-sounds-retails-cues"></a>
<a id="rages-string-sounds-retails-cues-what-its-rows-keep-is-time"></a>

## Rage's string

On retail's target (seat `5`) the five-strike string of `evil_medallion_rage_battle` plays
retail's cues at retail's pitch and level, and differs in timing. The rows read `cast` `0.796` and
`cast_core` `0.992`, because one lag per cast cannot fit a string whose strikes drift apart.
Frame-stepped (`scripts/mednafen/drive-timeline.py`, the cue ring's ids per vsync), retail's ring
takes `0x11` three times, then `0x19` / `0x4C` / `0x2CC` per strike, and the engine pushes each on
retail's vsync within one through the first three strikes. From the fourth strike on, retail's
frames run at `4` and `5` vsyncs; [Rage's frame
cost](pcm-drive-late.md#rages-frame-cost-parts-art-by-art) describes where the engine's differ.

The child opens a step track on the acting seat's cast begin (`0x28` / `0x3C`) unless the state
names a band instant, and a party strike enters neither. The channel therefore opens the track on
the capture's gate (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`), where the recording opens. On it each cue
keys within one or two vsyncs of retail's push plus its frame step. Harness-only.

<a id="rages-strike-cues-key-on-time-or-early-on-retail-steps"></a>
<a id="rages-strike-cues-key-on-retails-vsync-or-early-on-its-steps-never-late"></a>

### Cue times on retail's steps

On retail's steps Rage's strike cues key on retail's vsync or up to `3.3` vsyncs early. The
frame-stepped Mednafen recording of the string (`captures/film-retail/_w76-s4b/rage_medfilm`, a
RAM image per vsync) shows each SFX key-on in the accumulator `0x801CDB48` (voices `20..23`) on
the vsync whose blank flushes it, and the cue ring `DAT_8007B6D8` it drained from. The
`cast_steps` run's own key-ons (`<label>.steps.cast.keys`) have the same origin: the three opening
`0x11` cues key on vsyncs `29`, `41` and `53` on both sides.

| Cues | Retail / engine vsync |
|---|---|
| the `0x1E` strikes' `0x19`, within a vsync | `77` / `77.1`, `107` / `106.2`, `179` / `178.4`, `282` / `281.6`, `352` / `350.7` |
| the landing pairs `0x4C` / `0x2CC`, `0.5` to `3.3` vsyncs early | `85` / `83.2`, `294` / `291.6`, `360` / `356.7` |

Three overrunning frames explain the earliest pairs. Each overruns by one vsync and is the first
of a step-`4` run whose work (`gp+0x3AC` `842`, `824`, `820` hblanks) ran past three vsyncs on
step `3`: at vsyncs `78`, `283` and `353` from the state. They precede the first, fourth and fifth
strikes' landing pairs, the three that key earliest (`1.8`, `2.4`, `3.3`, the running gain `1`,
`2`, `3`). With the overruns in the [step track](#step-tracks), `cast_steps` reads `0.9918` and
`cast_core_steps` `0.9974`; the steal's track carries one overrun. On the engine's own clock what
separates the strings is the step each art's census reads. Harness-only.

<a id="what-the-drain-does-to-the-cast-rows"></a>

<a id="what-the-engines-own-drain-does-to-the-cast-rows"></a>

## Effect of the cue drain on the rows

With each batch keyed where its pass's priced work ends (`World::battle_ring_drain_vsyncs`,
Mednafen's timing), the tail cues match the recording:

- **Viguro**: the `cast_core` level reads `+0.02` dB.
- **Mystic Circle**: quarter-second by quarter-second its hit cues fit `2.5` vsyncs early, its
  tail `1.5`. Its tenth percentile reads `0.23`, because the windows are scored at the cast's one
  offset, where a cue two vsyncs off correlates by its phase and not by its distance.
- **`player_steal_skeleton_pre`**: reads `cast_core` `0.990` and `cast` `0.991` ([the
  steal](#the-steals-frames-stand-on-a-rung)).
- **`battle_melee_hit_spark`**: its `cast` level reads `-0.08` dB for another reason. Its voice is
  seated on the state's drive head and so on the state's instant, and its held cues key a vsync
  later against it, and one offset cannot fit both. The cues alone read `0.998` at `0.00` dB.

<a id="the-steals-frames-stand-on-a-rung"></a>

## The steal

Two kinds of frame in `player_steal_skeleton_pre`'s string are within a few hblanks of the next
frame step, so their price decides the string's timing.

The first are the frames under the string's two afterimages, which wait on the GPU in retail. The
pacer's entries read `516` and `520` hblanks where step `3` begins at `0x1FF` (`511`). Those two
hold the string on step `3` through `0x1F`, and the census's linked packets price them there ([the
GPU wait on the census's
packets](../battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)).

The second is each `0x11` commit's pass, which runs under the shout before it. Retail's costs
`541` and `543` hblanks and runs three vsyncs at step `2`. The retail interpreter on those frames
of a Mednafen film (`captures/film-retail/_w73-s3/steal-ram`,
`retail-exec battle-cost --frame-image --console-clock`) reads `411` of work where the pass before
reads `337`: the `"ME"` decode's `61` and `8` of the commit's own
(`frame_clock::ART_COMMIT_OWN_HBLANKS`, the member tick `FUN_8002519C`'s cycles `39755` / `38781`
against `22066` / `26327`, the seek selector's `10466` against `8236`). With the decode alone the
port's pass would read `515`, five under the three-vsync edge, and every frame behind it would
open a vsync ahead of retail's. With the commit's own work it reads `525` and `529`.

On the engine's own clock the steal's `25` ring cues past the gate key on retail's vsyncs, each on
the sample its `cast_steps` run keys it, and `cast` reads `0.991` as `cast_steps` does.
`cast_core` reads `0.990` on a recording that keeps retail's frames ([a shout on Mednafen's
drive](pcm-residuals.md#a-shout-sounds-where-the-drive-reads-it)). Grade `capture` +
`disassembly`.

<a id="final-crisis-ends-on-a-frozen-party"></a>
