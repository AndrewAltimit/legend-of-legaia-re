# Real retail PCM: the drive, seeks and ring cues

Part of [audio](../audio.md): the drive's voice holds and seeks, ring-cue timing, a frame's length and Rage's string.

## The ROUND card's line waits for the sled

The Muscle Dome hub raises the line
(`FUN_8003D53C(0x1F, round, 0x54)` at `0x801CFF6C`) as the battle's pre-stage ends, and the pre-stage's last act parks
the head on `XA1`. Frame-stepped, `minigame_muscle_dome` seeks `XA1` from the pre-stage's reads on vsync `97`,
raises the line on `101`, seeks `XA32` on `121` once the first seek is done, and is heard on `164`. Started on
the parked-head figure, the port's line sounded `0.80` s early against the theme behind it; the two seeks on
the drive's law put it on retail's (`battle_cd_drive::dome_round_line_cycles`,
`AudioDirector::set_xa_start_lead`). Grade `capture` for the order, the law for the lengths.

## The drive holds a summon's voice

Placed against its decoded channel on both sides, a summon's head
clip started up to a second early in the engine. A summon module seeks the drive to its clip file on one
arm (`FUN_8003EAE4`, Orb's `(0, 0xC)` at `0x801F6B98`) and polls it on a later one (`FUN_8003F2B8(1)`,
`CdSync(1)`, at `0x801F6BB8`), returning busy until the seek is done, and only then calls the head cue. The
battle's seek-ahead selector (`FUN_8004DA00`) has just sent the drive to the caster's fanfare file, and the
module's `CdlSetloc` blocks the game loop until that seek ends. `scripts/mednafen/drive-timeline.py` steps a
state frame by frame and logs the module phase beside mednafen's drive: on `orb_summon_mid_cast` the seek
arm holds `27` vsyncs behind the selector's `XA27` seek with the audio level frozen at `211` and almost
nothing else in RAM moving, then the `XA13` seek runs `29` vsyncs under the poll arm while the frame loop
runs. Every seek of the five summon states fits one law, `0.3` s plus a full-disc traverse a second, plus
two vsyncs of logical seek ([`battle_cd_drive`](../../../crates/engine-battle-vm/src/battle_cd_drive.rs)). The
port runs that drive: the selector's seek once the side-band stage drops
([below](pcm-drive-late.md#the-selector-seeks-when-the-side-band-drops)), the module's own on its seek arm, both arms
held while it is busy, the head cue not called on a busy pass, and the whole frame held while the seek arm
blocks (`World::cast_drive_blocks_frame`): `World::tick` steps only the drive, and the audio frame (the duck,
the cue ring), the camera, the actors and the display-frame clock they count on stand still. Advancing that
clock alone hands the camera the held vsyncs as a catch-up on the first pass after; holding the module while
the rest ran moved `zenoir_summon_mid_cast`'s camera off retail's (`1.000` to `0.980`), which the held
frame puts back. The seek and poll arms are read
off each image (`module_drive_arms`); PROT 0903..0934 carry the pair, no capture module does.

Orb's and Swordie's voices then play at retail's level too, which the drive's wait is what exposes: the
level change under a sounding clip lifts it to the full CD volume
([the CD input volume](voice-shouts.md#the-cd-input-volume)), and Orb's duck is still ramping when its voice starts only
because the blocked frames held the ramp.

<a id="the-capture-bands-seek"></a>

## The capture band seeks its voice file too

A monster's special or a boss cast is a capture-class
module, and the band ahead of it parks the drive the same way: state `0x6E` calls `FUN_8003EAE4(0, clip)`
(`0x801E4F40`) with `clip` the acting monster's voice file, the byte `0x800787AF[DAT_8007BD09[seat]]`
(`0x801E4F18..0x801E4F3C`), and `0x6F` polls that seek (`FUN_8003F2B8(1)`) before the module's first arm
runs. Frame-stepped, `zora_glare_petrify_pre` and `cort_evil_seru_magic_mid_cast` both stand in `0x6F`
with mednafen's `CdlSeekL` in flight to `XA23` and `XA22`'s first sectors, the files Glare's and Evil Seru
Magic's head cues then play from, and `0x70` follows `20` and `31` vsyncs on, as the physical seek's
cycles left (`9.64M`, `15.58M`) and the logical seek put it. The port does not hold `0x6F` for PCSX-Redux's `4`
vsyncs, a drive that answers any seek at once; it takes the drive law from the module's head
(`battle_cd_drive::capture_seek_vsyncs`, `CAPTURE_MODULE_LBA`), `33` vsyncs to `XA23` and `32` to `XA22`,
the file read off the module's head cue (`voice_cue_clip`). Every capture child (film, retail
comparison, this channel) keeps PCSX-Redux's hold, which its seeds stand on
([capture band's reads](../../tooling/cast-sequence-oracle.md#the-capture-bands-reads)); the seat below
places a state inside the seek.

Seeded with an idle drive, a state inside that seek would run the engine's band `18` and `27`
vsyncs ahead of the recording and every sound of the cast with it.
The cast channel seats what the seek has left off the state's own CD controller (`PSRCounter`
while `DriveStatus` is `2`, plus the logical seek; `LEGAIA_SEAT_CAPTURE_SEEK_LEFT`, a harness seat), and the
rows read `0.947` and `0.996`. The summon rows that read as whole-cast shifts were not seeks
([below](pcm-drive-late.md#a-head-cue-behind-a-gate-the-detector-missed)).

## A seated seek reaches a step and a vsync

The seat rounds what the seek has left up to a whole
vsync, and the poll leaves on the first pass after the seek ends, which on a step-`n` fight stands up
to `n` vsyncs past it, so the gate of a seated state can stand a step and a vsync off the state's
instant where an unseated one stands a step. The cast channel's offset fit reaches the frame step, and
`gi_delilas_blazing_slash_mid_cast` (step `2`, `14.7` vsyncs of seek left, seated `17` with the logical
seek) fits its cast `2.46` vsyncs before the gate. Inside the step's reach the fit held it `0.71`
vsyncs off, and the whole-recording lag then followed the loud cast and left the score `1.74` vsyncs
off it: the seconds the score carries (`10` and `14`) read `0.31` and `0.45`. The `cast_core` channel
never showed it, since a resumed SPU is quiet enough for that lag to follow the cast alone. A state the
child seats inside a seek takes one more reach, the step and a vsync (`pcm-retail
--cast-reach-extra 1`, passed by `audio-pcm.py` beside `LEGAIA_SEAT_CAPTURE_SEEK_LEFT`), kept like the
others only where it scores better: Blazing Slash reads `0.995` against `0.890` without it, Megaton Press
`0.999` against `0.962`, Rage `0.659` against `0.633`; Glare, Evil Seru Magic and Plasma
Strike hold. Harness-only.

## The pre-action wait polls the selector's seek

State `0x0A` makes the same poll,
`FUN_8003F2B8(1)`, and the command it waits on is the battle seek-ahead selector's: `FUN_8004DA00`
seeks the acting seat's voice file once per action behind its latch `0x8007BDB0` (party Attack and
Spirit `(slot - 1) * 2`, `0x8004DAFC`; an Item `slot + 0x19`; a Magic `slot + 0x19` or `7`; a monster its
`0x800787AF` byte). `evil_medallion_rage_battle` stands in `0x0A` with mednafen's `CdlSeekL` in
flight (`2.87M` cycles left) and leaves for `0x0C` nine vsyncs on, where the seed's idle drive left
on its third: every sound of Rage's five-strike string ran six vsyncs early. The cast channel
seats the seek there too (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`, harness-only).

<a id="rages-string-sounds-retails-cues"></a>

## Rage's string sounds retail's cues; what its rows keep is time

On retail's target (seat `5`)
the rows read `cast` `0.659` and `cast_core` `0.829`. Split into quarter-seconds and each fitted at
its own lag within `40` vsyncs, the `cast_core` windows read `0.89` to `1.00` with the level within
`0.5` dB, at lags that walk from `0` to `-6` vsyncs over the string: the cues, their pitch and their
level are retail's, and one lag per cast cannot hold a string whose strikes drift apart. Frame-stepped
(`scripts/mednafen/drive-timeline.py`, the cue ring's ids per vsync), retail's ring takes `0x11`
three times, then `0x19` / `0x4C` / `0x2CC` per strike, and the engine pushes each on retail's vsync
within one through the first three strikes. From the fourth strike on, where retail's frames run at
`4` and `5` vsyncs, the engine's land `3` to `7` vsyncs early, and its `0x1F` and `0x20` open `2` and
`5` vsyncs ahead of retail's: the [frame step](pcm-cast.md#the-casts-step-is-pcsx-reduxs), and the push-to-key
lead the port keeps ([a ring cue keys at its frame's end](pcm-cast.md#a-ring-cue-keys-at-its-frames-end)).

The `cast_steps` run had never taken the recording's steps here. The child opens a step track on the
acting seat's cast begin (`0x28` / `0x3C`) unless the state names a band instant, and a party strike
enters neither, so the track stayed unarmed and the run was the engine's own clock with the ring held.
The channel now opens such a track on the capture's gate (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`), where
the recording opens; on it each cue keys within one or two vsyncs of retail's push plus its frame
step, and Rage's `cast_core_steps` read `0.972` (`0.855` unarmed), `cast_steps` `0.730` (`0.701`), on the step hold.
`player_steal_skeleton_pre`, the other party strike with a step track, reads `0.690` and `0.656`
on it, from `0.721` and `0.703` unarmed: its cues key within a vsync of retail's push plus step, and
what moves the score is whether the onset sits a whole step or the frame's work after the push,
which no fixed hold fits on both strings ([below](#a-ring-cue-keys-on-the-vsync-its-drain-ran-in)).
Harness-only.

## A ring cue keys on the vsync its drain ran in

`FUN_80016B6C` drains the ring at its head
(`0x80016BF8`) and only after the frame's remaining work reads the frame's time (`jal 0x800173BC` at
`0x8001703C`), which it stores to the ring `DAT_80084098` (`sh s0,0x0(v1)` at `0x800170B8`) before it
waits out the step. The drain stages the cue and does not key it: the cue key-on `FUN_80065034` sets the voice's
bit in the key-on accumulator `0x801CDB48`, and the next vertical blank's sound tick writes it to the SPU at its
head (`FUN_80062F98` → `FUN_80065BAC`, `SpuSetKey(1, ..)` at `0x80065F74`). So a cue sounds on the first blank
after the frame's work, not at the step's end ([the steal's key-ons](../../reference/open-rev-eng-threads.md#a-real-consoles-frame-cost)): on the steal's
step-`2` frames that work runs `1.3..1.6` vsyncs and on its step-`3` frames `1.5..2.7`
(`drive-timeline.py`'s `frame_cost` column, the pacer's newest sample). The cast channels' step
tracks now carry each frame's time as a fourth column (`RetailStepTrack`, `BattleState::retail_frame_cost`),
and a held ring batch keys `cost / 263` whole vsyncs into the frame and at least one
(`LEGAIA_DIAG_CAST_RING_AT_FRAME_COST`), rounded up as retail's flush does under
`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`; a track line without a time keeps the step.
On the tracks recorded with times the `cast_steps` / `cast_core_steps` rows read:

| State | Held a step | Held to the drain's vsync |
|---|---|---|
| `player_steal_skeleton_pre` | `0.690` / `0.656` | `0.837` / `0.897` |
| `evil_medallion_rage_battle` | `0.730` / `0.972` | `0.747` / `0.977` |
| `gi_delilas_blazing_slash_mid_cast` | `0.866` / `0.998` | `0.890` / `0.998` |

Zenoir, Theeder and Guilty Cross read the same either way, to `0.001`. Rounding the time to the
nearest vsync instead reads the steal `0.823` / `0.740`. Rage's step-`4` frames store the clamp `0x2BC`,
which names no time past it. Harness-only, as the hold is.

<a id="rages-strike-cues-key-on-time-or-early-on-retail-steps"></a>

## Rage's strike cues key on retail's vsync or early on its steps, never late

The frame-stepped
Mednafen recording of the string (`captures/film-retail/_w76-s4b/rage_medfilm`, a RAM image per
vsync) shows each SFX key-on in the accumulator `0x801CDB48` (voices `20..23`) on the vsync whose
blank flushes it, and the cue ring `DAT_8007B6D8` it drained from. Against the `cast_steps` run's
own key-ons (`<label>.steps.cast.keys`, the same origin: the three opening `0x11` cues key on
vsyncs `29`, `41` and `53` on both sides), the `0x1E` strikes' `0x19` cues key within a vsync of
retail's (`77` / `77.1`, `107` / `106.2`, `179` / `178.4`, `282` / `281.6`, `352` / `350.7`), and the
landing pairs `0x4C` / `0x2CC` key `0.5` to `3.3` vsyncs early (`85` / `83.2`, `294` / `291.6`,
`360` / `356.7`). Read off the rows, a frame's length is uncertain by one either side (the frame
counter `gp+0x480` bumps at the head of `FUN_80016B6C`, after the frame's logic, so its rows
straddle two real frames). Harness-only, as the track is.

## A frame's length is timed off `VSync`'s return

`VSync(n)` (`FUN_8005FB84`) stores the vsync
count it returned on to `0x800797D4` (`0x8005FCA0`), so in a per-vsync RAM image a game frame opens
on the vsync that word changes to and lasts to the next change, with no row's straddle. The pacer
passes `VSync` the step the frame before stored (`lbu a0,0x7e(a0)` at `0x800171B0`, `0x1F800392`)
and only then copies the new step over it (`0x800171D8`), so a frame whose work runs past that
step's last blank runs on to the first blank after it: the first frame of a costlier run overruns.
On the Rage string three frames do, each by one vsync and each the first of a step-`4` run whose
work (`gp+0x3AC` `842`, `824`, `820` hblanks) ran past three vsyncs on step `3`: at vsyncs `78`,
`283` and `353` from the state. They sit ahead of the first, fourth and fifth strikes' landing
pairs, the three that key earliest (`1.8`, `2.4`, `3.3`, the running gain `1`, `2`, `3`).
`scripts/mednafen/vsync-step-track.py` writes a step track off such a recording's images, the frame's
raw time as its cost and each overrun as `over=n` (`drive-timeline.py --steps-out` writes the same
word off its own rows), and a frame the track names runs its step and those vsyncs
(`RetailStepTrack::last_over`). On the Rage track it writes, `cast_steps` reads `0.9918` (`0.7466`
on the counter-keyed track) and `cast_core_steps` `0.9911` (`0.9769`); the overruns alone, added to
the counter-keyed track, read `0.9111` and `0.9849`. The steal's track carries one (`cast_core_steps`
`0.9040` from `0.8967`). Theeder's summon-load frames run `19` and `21` vsyncs past their step, blocked
inside the module's CD reads, which the engine's drive model already times: spanned as well, its
`cast_steps` falls to `0.4634`, so its track, and the other summons', carry none. A re-recorded track
also opens on another frame than the WAV beside it (the emulator runs while it is paused), so the word
is carried onto the WAV's own track by matching the two sequences, not by re-recording it. On the engine's
own clock the frame-span law already prices such a frame (`frame_clock::frame_span` on the step the
frame before stored); what parts its strings from retail's is the step each art's census reads
([below](pcm-drive-late.md#rages-frame-cost-parts-art-by-art)). Harness-only, as the track is. Grade `disassembly` +
`capture`.

## A track and its WAV from one session

Recorded with its WAV in one stepping session
(`drive-timeline.py --wav-out`), a whole re-recorded track still does not stand in for the installed one
on most states, and the clock is not why. Guilty Cross's, Zenoir's, the steal's, Swordie's and Blazing
Slash's WAVs come out sample-equal or within `0.99` second by second of the installed ones; Theeder's
part after fifteen seconds (Mednafen's CD timing). Scored on the new WAV and track: Zenoir's `cast_steps`
reads `0.998` from `0.9977` (its level `+0.08` from `-0.03`), Guilty Cross's `0.9798` from `0.9813`,
Blazing Slash's `0.9931` from `0.9952`, Swordie's `0.9898` from `0.9901` with its two CD-load overruns
(`19` and `21` vsyncs) dropped, and the steal's `0.509` from `0.837`: its track carries one frame more
ahead of the overrun at line `38`, where the installed track's carried word stands on line `37`. Theeder's
reads `0.9656` from `0.9644` with every `over=` dropped and `0.9675` with only the CD-load ones dropped
(`cast_core_steps` `0.9924` from `0.9937`); spanned whole it falls to `0.436`, as above. On the Rage track
the `cast_steps` run keys every cue on the vsync Mednafen's key-on accumulator `0x801CDB48` names in
the frame-stepped recording (`_w76-s4b`'s images, the `28` cue-voice key-ons to vsync `431`), through all three
overrunning frames. On the engine's own clock the same string keys `+1`
to `-6` vsyncs off by its end, the census of [each art](pcm-drive-late.md#rages-frame-cost-parts-art-by-art). Grade `capture`.

## The other arm-word casts hold the still's step

Mystic Circle, Big Wave, Mystic Shield, Ultra Charge
and Final Crisis replay with the still's seeded step (`LEGAIA_BATTLE_FRAME_STEP`, `4,112` on Mystic
Circle, `2,112` from arm `5` on Big Wave), which holds every `0x70` pass after the gate, so no capture
arm table reaches their `cast` rows. Their one-session Mednafen recordings
(`captures/film-retail/_w78-s3/rec`) run Big Wave's arm `6` at `3` then `4` (vsyncs `66`, `167`) where
the held child runs `2` throughout, and Mystic Circle's arm `3` at `3`. Released on the recording's first
tick, the children's bands follow those steps to a few vsyncs, and the rows stay where they were
(Big Wave `0.9863`, Mystic Shield `0.995`, the rest within `0.0001`) but Mystic Circle's, which falls to
`0.9594` from `0.962`. Its arm `2` opens by vsync `12` on Mednafen as on the child (a run paused at once,
`--settle 0`, shows it on its first image): a longer settle leaves the first image at `18`, and the
gap's frames are filled in at the state's step, so a track's opening frames stand only as far as the
first image. The steal's
re-recorded track, cut either way (`--steps-out` or `--vsync-steps-out`), carries `37` step-`2` frames
ahead of its overrun where the installed one carries `36`. Dropping every `over=` leaves `cast_steps` at
`0.424`, and dropping that one frame gives back the installed track's `0.837` exactly, so where the track
opens is at issue, not the overrun. Grade `capture`.

<a id="what-the-drain-does-to-the-cast-rows"></a>

## What the engine's own drain does to the cast rows

With each batch keyed where its pass's priced work ends
(`World::battle_ring_drain_vsyncs`, Mednafen's timing), the tail cues close on the recording: Viguro's `cast_core`
level reads `+0.02` dB for `-0.10`, and quarter-second by quarter-second Mystic Circle's hit cues fit `2.5` vsyncs
early where they fitted `4.5`, its tail `1.5` where it fitted `2.5`. Its `cast_core` median falls with it, `0.967` from
`0.977`: the windows are scored at the cast's one offset, where a cue two vsyncs off correlates by its phase and not by
its distance. `player_steal_skeleton_pre` reads `cast_core` `0.927` from `0.653` and `cast` `0.724` from `0.800`
([below](#the-steals-frames-stand-on-a-rung)). `battle_melee_hit_spark` reads `cast` `0.997` from `0.9996` for another reason. Its voice is seated on
the state's drive head, so it stands on the state's instant, and its held cues now key a vsync later against it: one
offset cannot hold both. The cues alone read `0.998` at `0.00` dB, from `0.998` at `-0.05`.

## The steal's frames stand on a rung

Under the string's two afterimages retail's frames wait on the GPU, and the
pacer's entries read `516` and `520` hblanks where step `3` begins at `0x1FF` (`511`). Those two hold the string on
step `3` through `0x1F`. The engine prices the same tables at `488` to `503`: the packets agree (`455` hblanks of
polygons against `462`), and the rest is about a hundred small faces retail links and the engine leaves out. So its
string runs eight passes at step `2` there, and the last two seconds' cues key two vsyncs off. The cast alone is
retail's closer than it was; the full mix scores those seconds at one lag on a high tone, where two vsyncs read as noise.

<a id="final-crisis-ends-on-a-frozen-party"></a>
