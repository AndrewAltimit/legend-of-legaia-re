# Real retail PCM: gates, seek windows and Rage's frame cost

Part of [audio](../audio.md): where a recording of a cast starts, how far a voice may move against
the CD drive's timing, the conditions that delay a head cue, and casts whose sound depends on
frame cost. Terms are defined on [the PCM overview](pcm.md).

<a id="where-a-voices-lateness-sits"></a>

<a id="a-recording-opens-on-the-state-not-on-its-still"></a>

## Start of a recording

A cast's recording opens on the state's own instant and not on the gate. The gate is the
*displayed* frame's, two passes before the memory a recording plays on from, and a state is saved
some vsyncs into its own pass. Opened on the gate, a recording would run that much early, with
every sound past the close-up `7` to `10` vsyncs late against retail. Three values place it:

- **The pass.** Inside the summon sustain `0x35` the band word `ctx[+0x6D8]` names it
  (`LEGAIA_DIAG_AUDIO_WAV_ARM`, the step track's `band_instant`). Inside the close-up (`0x33`,
  `0x34`) the accumulator `ctx[+0x87C]` does: it gains eight a vsync, and its distance from the
  gate's own gives the vsyncs between the two (`LEGAIA_DIAG_AUDIO_WAV_LAG`). The step track opens
  there too.
- **The vsync in the pass.** libetc's `VSync` stores the vblank count as the pacer's wait returns
  (`0x800797D4`), so the counter `0x8007A894` less it is how far into the pass the state is
  (`LEGAIA_DIAG_AUDIO_WAV_PHASE`, as a [walk
  film](../../tooling/walk-film.md#the-game-frames-phase) reads it). `nova_summon_mid_cast` is on
  the last vsync of a step-`3` pass.
- **The frame times behind it.** A held seek's clamped entry keeps the band on step `3` for the
  sixteen passes it stays in the pacer's ring, so the state's ring is seated
  (`LEGAIA_DIAG_GATE_COST_RING`). This matters most on `zenoir_summon_mid_cast`, whose arm 3 waits
  for the word to read exactly `0`: from `97`, eleven step-`3` passes and thirty-two step-`2` ones
  get there. With sixteen of the first the word steps over `0`, `0x35` leaves in arm 3, and arm 6
  opens `20` vsyncs late.

Frame-stepped from each state's first vsync (`drive-timeline.py --settle 0.15`) against the engine's tick log of the same child, both clocks agree arm by arm:

| State | Arm 1, retail / engine | Voice, retail / engine |
|---|---|---|
| Orb | `+23` / `+23` | `+90` / `+89` |
| Theeder | `+86` / `+84` | `+229` / `+228` |
| Nighto | `+38` / `+38` | `+180` / `+183` |
| Swordie | `+41` / `+41` | `+94` / `+92` |
| Gizam | `+56` / `+57` | `+200` / `+202` |

Times count from the state's instant. Zenoir's arms 5 to 11 open within `2` vsyncs of retail's.
Harness-only.

The seek arm's blocking `CdlSetloc` ends with the physical seek. `CdControl` accepts the next
command there, ahead of the logical seek's tail, so the new `CdlSeekL` starts at once without the
old seek's tail on it (`CdDrive::seek_when_ready`). Retail's arm 1 leaves `35` vsyncs after Orb's
selector seek issues, `24` on Theeder and `23` on Swordie, each the modelled seek less the `2`.
The poll arm's `CdSync(1)` does wait for the tail, so the second seek runs `30` vsyncs on Orb. The
ring's cues do not depend on the seek.

<a id="when-the-word-does-not-place-a-state"></a>

### States placed by the drive

Two kinds of band state open by their drive:

- A state saved while its arm's `CdlSetloc` blocks the loop (Gilium, Gola Gola, Palma, Horn) opens
  on the replay's own wait on that arm. Retail's pass drained the word before it blocked, where
  the replay holds ahead of the drain.
- A state with the module's seek ahead and nothing in its CD controller to seat opens at the gate,
  and the seek window fits the voice.

A recording that opens inside the Done band stops past the band's exit, so
`zora_glare_petrify_post` (`0x51`) records the cast's tail. Harness-only.

<a id="a-voice-under-the-gate-stands-on-the-states-drive-head"></a>

## Voices already playing at the gate

A voice keyed before the gate keeps wall-clock time, and the gate keeps the game's, so the two
separate when frames overrun. The recorder therefore sets the engine's sounding clip to the
position the state's CD drive has reached (`LEGAIA_SEAT_GATE_XA_SECONDS`,
`StreamResampler::seat_xa_seconds`) when the two differ by more than the frame step. Inside a step
the gap is the gate's own placement off the state's instant, which the cast offset fit takes with
the cues.

The state holds what is needed. Saved while a battle clip plays, it has the drive reading
(`DriveStatus` `5`, the drive word `0x8007BC20` set), its head `CurSector` past the `CdlSetloc`
target `SeekTarget` the clip started from, filtering channel `FilterChan`. Compared with the
decoded channel, each recording's voice is `FilterChan + 2.6` sectors behind that head at `150`
sectors a second, within a sector over six states (Ultra Charge's `865` against `862.0`, Guilty
Cross's `174` on channel `5` against `166.2`, the melee spark's `154` on channel `9` against
`142.4`). `audio-pcm.py` reads that position off the state.

Ultra Charge's voice moves `0.63` s (`cast` `0.994`, `cast_core` `0.9995`) and Final Crisis's
`0.039` s. Call Wave, Guilty Cross, Mystic Shield, Mystic Circle and the melee spark are within
their step and are not moved. Harness-only: the gap is the engine's frame-overrun model against
mednafen's.

<a id="the-cast-channels-seek-window"></a>

## Seek window

The comparison accepts any plausible seek time before a cast's voice, because seek times vary
across drives and emulators: PCSX-Redux answers these seeks in `1..4` vsyncs, mednafen in the
times on [the drive page](pcm-drive.md#the-drive-holds-a-summons-voice). The port keeps one model.

The child writes, beside the WAV, whether the module's arm waited on the drive on each recorded
tick (`<wav>.drive`, `World::cast_drive_waiting`). Where it did:

1. The recording before the wait's end mixes on the cast's own offset.
2. The part after it, the voice, is fitted on its own over the first three seconds. The search
   runs from the engine's whole wait earlier (a drive that answered at once) to `max(8, wait / 2)`
   vsyncs later (`pcm_retail::fit_cast_offset_after_wait`, the margin shared with the
   [cast-sequence oracle](../../tooling/cast-sequence-oracle.md#cd-seek-waits)).
3. It compares loudness first (256-sample blocks) and the waveform only inside one block of that.
   A voice's waveform correlation repeats at its pitch period, and a grid over it can move a voice
   a period (Gilium's, on a cue tail `29` dB under it).

`audio-pcm.py` prints each state's wait, the voice's shift against the cast's offset and the
window searched, so the tolerance is visible. The seek arm's passes held on the side-band stage
are not part of the wait, because they wait on the applier and not the drive. The shifts are
against mednafen, the emulator the seek model is fitted to, so they measure the port's drive and
the band ahead of the module, and do not measure variation between emulators.

<a id="the-drive-takes-a-vsync-a-tick"></a>

<a id="the-drive-takes-one-vsync-a-tick"></a>

## Drive stepping

`World::tick_cast_drive` steps the drive once on every vsync of a cast, however many passes of the
module's code run. Stepped by each of a tick's passes as well, a step-`2` summon's seek would run
half again as fast as the console's. From the side-band stage's drop to the voice, frame-stepped,
Orb takes `65` vsyncs and Swordie `48`; the port takes `68` and `47`. With the seek seated from
the state's drive ([the next section](#a-summons-seek-is-seated-at-the-gate)), Vera's voice fits
`0.0` vsyncs from the cast's offset, and Gola Gola's, Palma's and Horn's `0.0`, `-1.1` and `-1.9`.

<a id="a-summons-seek-is-seated-at-the-gate"></a>

### Seating a summon's seek

A state inside the sustain `0x35` with the side-band stage down and a seek in flight holds the
rest of that seek in mednafen's CD controller, as the [capture
band's](pcm-drive.md#the-capture-bands-seek) does, and the child takes it at its gate
(`LEGAIA_DIAG_GATE_SEEK_LEFT`, harness-only). Without this `nova_summon_mid_cast` would be on its
seek's last vsync with `22` to run in the replay, past the voice window's reach, and the
whole-recording lag would follow the loud voice and leave the score `1.3` vsyncs off it.

Ahead of the module's own seek the one in flight is the battle selector's, seated the same way
(Gola Gola, `17` of `25` vsyncs left). A replay still behind its stage drops it and takes the
selector's seek at that point. Opened on the state's own pass, the replay's drive needs little of
this: Nova's, Barra's, Mushura's and Vera's seeks are within a vsync of what the state's
controller has left, and their voices fit within `0.6` vsyncs of the cast's offset.

<a id="the-selector-seeks-when-the-side-band-drops"></a>

### Selector seek order

In every summon state the selector's seek comes before the module's:

1. The module's seek arm (Gilium's arm 1, `0x801F6BEC`) returns busy on the side-band stage
   `ctx[+0x276]` while the cast's last `summon.dat` slot is still being consumed.
2. On the vsync the stage reads `0`, the selector seeks the drive to the caster's clip file. Orb's
   state shows the latch `0x8007BDB0` at the selector's `0x1A` with the `XA27` seek just issued.
3. The arm's own `CdlSetloc` then holds the loop behind that seek.

The stage drops `8` vsyncs into Theeder's arm 1, about `7` into Gilium's, `4` into Swordie's and
at Orb's entry. Gilium's arm drains its countdown on those passes: `gilium_summon_mid_cast` is on
arm 1 with the word at `456`, the stage `0`, the drive finishing the selector's seek.

The port steps the drive every vsync (`World::tick_cast_drive`), holds the selector's seek for the
stage (`CastFxState::selector_seek`) and has the seek arm poll the stage before its seek (PROT
0923 included, `sideband_wait_arm`). It carries the first slot's seek in from the clip band on the
stage's stand-in (`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`, a mednafen measurement).

The drive does not hold Theeder's and Nighto's voices: their selector seeks and their own seeks
both go to `XA8`, so the module's seek takes a few vsyncs. Frame-stepped,
`theeder_summon_mid_cast` reaches arm 1 `86` vsyncs after the state, behind the side-band read
(`cmd 6` reads in the `summon.dat` region, `41347..41446` in three chunks, `30` vsyncs a slot
after a first of `46`), holds the arm `8` vsyncs on the stage, then `23` on the selector's `XA8`
seek.

The module writes the latch `0x8007BDB0` itself. Arm 1 (`0x801F6C38`) polls the stage, seeks
`FUN_8003EAE4(0, 7)` and stores `7` there, zeroing `0x8007BC20`; arm 2 waits on `ctx[+0x6D8]`
alone; arm 3 polls `CdSync(1)` and calls `0x136`. Gilium's arm 1 stores its own clip `0xD` the
same way, after the selector's `7`.

The seek arm is read off the module's own dispatch (`battle_cast_cue::module_drive_arms`), and it is
the arm that polls the stage in every module. Aluru's dispatch (PROT 0916) compares arm `1` against a
constant it stores on the stack in the prologue (`sw t3,0x3c(sp)`, `lw t3,0x3c(sp)` at
`0x801F6A7C` and `0x801F6ADC`), so the reader follows such constants. With her seek on arm `0` the
selector's seek held the cast there, the module's own held arm `1` as well, and her voice ran `.4` to
`.45` seconds late.

<a id="a-head-cue-behind-a-gate-the-detector-missed"></a>

## Gates on the head cue

Several modules test a second condition as well as the drive poll before they call their voice,
and `head_cue_waits_arm_gate` reads that condition off the image.

| Module | Second condition |
|---|---|
| Mule, PROT 0929 arm 2 | its band word, after the poll (`lh v0,0x6d8(s3)` / `bne v0,zero` at `0x801F6E24..0x801F6E2C`), before `0x170` |
| Iota, 0921 | a countdown, leaving on a `j` to the busy return, with a `blez` over it to the poll |
| Puera, 0922, and Slippery, 0920 | the pass leaves one word ahead of the busy return, on a copy of the poll branch's delay slot |
| Gilium, PROT 0923 arm 2 | a countdown ahead of the poll ([below](#a-call-behind-its-arms-own-gate)) |

Retail keys `mule_summon_mid_cast`'s voice `171` vsyncs from the state, on the pass `0x35` hands
to `0x36`, and the port at `+178`. Without the second condition it would key at `+103`, `1.1` s
early. A `j` counts only with the branch over it to the poll, so a previous arm's closing jump to
the shared busy return is not read as a gate (Theeder, Zenoir and Aluru test their band word on
the arm ahead of the poll's).

<a id="a-call-behind-its-arms-own-gate"></a>

### Countdown ahead of the poll

Gilium's PROT 0923 arm 2 drains a countdown (`0x801FA4F8`, `bgtz a1,0x801F8B5C` at `0x801F6CAC`)
before it polls the drive and calls `0x16E`. A cue raised as soon as the drive is idle, while the
countdown still holds the arm, would start `0.59` s early under a duck still ramping, where the
level step raises it to full CD volume; retail's plays at the cue level. The detector reads this
form as a branch to the poll's busy return ahead of the poll, within the arm. Of the band only
PROT 0923 has it, and its cue sounds on the pass the arm's hold lets through.

<a id="the-side-band-hold-ends-at-the-gate"></a>

### End of the side-band hold

The replay's hold on a side-band wait arm ends on the gated frame. A replay whose state is on such
an arm holds it busy until the band's other clocks reach the frame (`PhaseGate::steer`), and
`PhaseGate::release` ends that. Held for as long as the engine stays on the arm, a child that
plays on past its gate would never run the arm on the engine's own stage: `jedo_summon_mid_cast`'s
arm 2 would hold until `0x35` ended, `76` vsyncs past retail's exit, keying the voice `1.3` s
late. Harness-only.

## Casts with one cause each

<a id="plasma-strikes-voice-starts-inside-its-file"></a>

### Plasma Strike's start sector

Plasma Strike's voice starts `0.107` s into its clip. The Delilas trio's finishers all play from
`XA20.XA`, clip `0x13`: Blazing Slash on channel `0`, Megaton Press on `1`, Plasma Strike on `2`.
The clip starter converts the slot's position to a sector, and when the clip is `0x13` and the
channel `2` it adds `0x10` and converts back before the `CdlSetloc` (`li v0,0x13` / `bne s3,v0` /
`bne s4,s1` / `addiu a0,a0,0x10` at `0x8003D670..0x8003D690`), then takes the stop point from the
moved start. In an eight-channel interleave the first sixteen sectors hold two of channel `2`'s,
which retail never plays.

Frame-stepped from `lu_delilas_plasma_strike_mid_cast`, the arm's `CdlSetloc` targets `104521`
with the file at `104505`. The port uses the moved start (`xa_clip_bank::read_start_sectors`,
which both lazy readers and the clip cut take). The module's phases agree within two vsyncs, and
the rows read `cast` `0.996` and `cast_core` `0.995`.

<a id="final-crisis-ends-on-a-frozen-party"></a>

### Final Crisis

Final Crisis fells the whole party, and retail then never plays the members' falling sounds. The
state has its party at `1` HP, so the hit fells all three. Retail commits each fallen member's
clip `7` and never reaches its cue frames (the thud `0x12` and a cry, `0x56` / `0x62` / `0x5C`, at
`+17.3` s and `+18.8..19.5` s), because PROT 0961's arm 5 freezes the fallen and ends the fight on
its last pass ([the wipe freezes the
fallen](../cast-module/routine-catalogue-bodies.md#the-fourteen-phase-chain-bodies)). The port
freezes and ends the same way; `cast` reads `0.997` at `+0.01` dB and `cast_core` `0.999` at
`0.00` dB. Grade `disassembly` + `capture`.

### Viguro

Viguro's tail cues sound `2` vsyncs late in the port, and no voice is missing. Second by second
its `cast_core` reads `0.00` dB until the band's last arm, where retail's ring takes the three
monsters' `0x18`, `0x18` and `0x27A` at `+1186`, `+1222` and `+1264` vsyncs and the engine pushes
them at `+1188`, `+1224` and `+1266`.

The voices match. Cue `0x18` keys two voices (tones `4` and `5`), so three of them in one drain
make six passes of the one-shot cursor over battle's four voices `23..=20`. The two voices the
cursor visits twice keep their last pass ([one-shots descend from
23](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
and two copies of each tone sound whatever the cursor's start. The port keys the same four
(`SfxBank::play_entry`). Fitted at a free lag, the stacked onsets read `0.92`, `0.98` and `0.71`
at the recording's level, all at about `1.9` vsyncs, so the offset is the tail's time against the
alignment the rest of the cast sets. Grade `capture` + `disassembly`.

<a id="ultra-charges-gate-is-inside-a-long-arm"></a>
<a id="ultra-charges-arm-runs-on-overrunning-frames"></a>

### Ultra Charge

Ultra Charge's countdown arm runs on overrunning frames in retail, so its voice is `38` vsyncs
further into its clip at the state than in the engine. `cort_evolved_ultra_charge_mid_cast` is in
`0x70` arm `1` with the voice (`XA25` channel `0`) `344` vsyncs into its clip: mednafen's head is
`865` sectors past the read's start, `150` a second.

Arm 1 is a countdown. Arm 0 seeds `0x801F89AC` with `scale * 3 << 7` (`0x801F6B44..0x801F6B60`,
the game-speed byte `0x1F80037D`, `8`), and each pass subtracts `0x1F80037D * 0x1F800393`
(`0x801F6C70..0x801F6CB4`), so the arm lasts `384` vsyncs on frames that run their step. The
state's word reads `584`, and the engine's child opens its recording `311` vsyncs into its
`387`-vsync arm, with `3072 - 311 * 8 = 584` left, so the gate matches the state's countdown.
Frame-stepped, retail's arm 1 frames take `5` vsyncs (one `6`) under step byte `4`, so the `584`
drain in `95` vsyncs where the engine's take `76`. The gap is a frame cost past the step's top
rung, and the voice is [set to the state's
position](#a-voice-under-the-gate-stands-on-the-states-drive-head).

<a id="a-fold-on-a-hidden-seat-held-theeders-cast"></a>

### Theeder

Theeder's cast ends on retail's second only if the engine also shows the monsters its damage
strikes. The port applies Theeder's damage through the band's fold on the tick the ray first
strikes a seat, while the module's ray hits are presentation only. In `theeder_summon_mid_cast`
the first strike is another seat, so the fold strikes the victim while the summon band still hides
it. A hidden body does not tick (`0x800474D4`), so its knockdown would never end, the ray would
skip a reacting seat, and arm 14's row poll would hold the cast past the recording with the score
still ducked.

PROT 0904's one damage site stores the hit's presentation beside the HP write
(`+0x04 = 0x3FF00000`, render flag `0`, `+0x21F = 2`, `0x801F7D9C` / `0x801F7DB4`). The fold
carries those stores to every monster it sets reacting (`World::show_theeder_fold_targets`), and
retail's score comes back up `17` s in on both sides. The row's window is the cast's own seconds
and the cast ends inside it, so the correlation counts the score's return; the per-second readings
over the first `14` s are unaffected by the stores.

Per octave band the level difference is under `0.1` dB wherever no retail cue is in the window, so
mix level, panning, pitch, envelope and reverb topology are not where the two sides differ.

<a id="rages-frame-cost-parts-art-by-art"></a>
<a id="rages-frame-cost-now-runs-with-mednafens"></a>
<a id="rages-frame-cost-runs-with-mednafens"></a>

## Rage's frame cost

The timing of Rage's five-strike string depends on frames whose cost is within a few hblanks of
the next frame step, so a small pricing error moves every later cue. Retail commits the string's
arts `0x22`, `0x26` and `0x25` at `+66`, `+131` and `+244` vsyncs from the state, and the engine
at `+66`, `+130` and `+245`; both put every art on dynamic slot `0x11`, so both draw the ghosts.
Frame costs on the engine's own clock are compared with the frame time `gp+0x3AC` of the
frame-stepped Mednafen recording (`captures/film-retail/_w76-s4b/rage_medfilm`,
`frame-cost-film.py`).

### End of the string

Through the whole of `0x1E` the two costs agree within about ten hblanks. That includes `0x25`'s
last fifteen frames, which both price over `0x2D0` (retail `824..861`, the engine `831..860`), so
both go to step `4` at vsync `286`. Retail's census there, read in the interpreter on the
recording's own images (`retail-exec battle-cost --frame-image --console-clock --mode fates`),
adds a `416`-polygon body draw at the frame of vsync `282`: the party member the string had left
off its draw list since `+85`, which the engine's census restores at `392` polygons on the same
frame.

The two differ on `0x1F`'s two frames with one ghost up. The engine prices them `726` where
Mednafen's run `708` and `709`, over the step-`4` edge by six hblanks, so the engine goes to `4`
at `348` where retail's stays on `3` to `356`. Those two frames step the strike's clip `24` units
where retail's step `18`, so the port's hit falls on the pass at `353` and retail's on `357`. The
victim's reaction clip restarts there (seat `5`'s cue cursor `+0x1F6` back to `0`), and its own
cue `0x2CC` rings a pass later: at `364` behind the hit's `0x4C` at `360` in retail, and beside it
at `360` in the port. From there every cue keys four vsyncs early (`384` at `380`, `423` at
`419`), six by the banner.

### Middle of the string

The string's middle has the opposite error at the same step. Retail's `0x1E` frames from vsync
`88` cost `740`, `721`, `722`, `714`, `722`, `717`, `719`, `724`, `743`, three of them under
`0x2D0` and run at step `3`, where the port prices `723..749` and runs every one at `4`. Its cues
from `117` to `352` key one vsync early.

No price reproduces those frames exactly. The retail interpreter on the recording's own images
(`retail-exec battle-cost --frame-image --console-clock --mode irq`) reads Mednafen's CPU word
`14.6` under on seventeen of eighteen of the string's frames (sd `1.0`; the eighteenth takes a
`42`-hblank interrupt in the interpreter). Ten of retail's frames from `90` to `127` and four from
`196` to `211` are within six hblanks of `0x2D0`, so the interpreter's own error decides a step
there, and so does the score's interrupt (the frame at `192` costs `731` on an interrupt of `28`
hblanks where its neighbours take `20`).

The console twin holds the level (`740`, `721`, `722`, `715`, `724`, `715`, `716` against retail's
`740`, `721`, `722`, `714`, `722`, `717`, `719` from `86` on, and `705` on both one-ghost frames).
It differs on the frames its units price flat:

| Frame | Retail's interpreter value / the twin's, in hblanks |
|---|---|
| the pass a clip's effect script spawns a part on (`112`) | member tick `25.5` against `19.9`, `715` for `724` |
| the hit's spawner pass (`115`) | part ticks `20.7` against `7.6`, `727` for `743` |
| the pose decodes' phase | `3` |

Each such frame is one more pass at step `3`, and the string's waits count passes: its keys read
`-3` from the second strike on, `sum |error|` `111` vsyncs over the `34` keys where the fitted
line reads `68`. Grade `capture`.

### Commit work and drain price

An art commit's own work ([the steal](pcm-drive.md#the-steals-frames-stand-on-a-rung)) and the
drain on the pushing pass's price move the string's cues nearer on every strike: `88` on its
vsync, the fifth strike's pair on `360`, the tail one vsync nearer. The half-second windows' mean
shift is `1.40` vsyncs on `cast` and `.90` on `cast_core`, whose cue windows at the row's offset
read `.80`. The one-offset `cast` row reads less of it: `0.7964`, where the recording's steps read
`0.9918`. Grade `capture`.

### Seek ahead of the string

The port runs the seek-ahead selector on every battle frame (`World::tick_voice_seek_selector`,
over `legaia_engine_battle_vm::battle_voice`), and its `0x0A` waits on the seek ([the pre-action
wait](pcm-drive.md#the-pre-action-wait-polls-the-selectors-seek)). The seek leaves from where the
head is: the end of the last side-band slot the initiative pick read, since the selector declines
while that stage is up, or the file of the last battle CD-XA clip.

The wait ends on the first pass a vsync or so past the head's arrival. Counted from the first
vertical blank after the selector sends its command, four frame-stepped Mednafen seeks read:

| Recording | Seek, vsyncs | `0x0A` leaves |
|---|---:|---:|
| `battle_gimard_tail_fire_a`, `noa_levelup_fight_pre`, `overworld_gobu_gobu_strike_pre` | `20.67` | `+22` |
| `tetsu_spar_vahn_string_pre` | `22.48` | `+24` |

The port sends the seek in the pass whose side-band applier takes the stage down, as retail's
selector does, and `0x0A` waits for what is left of the seek's own length from that pass
(`World::selector_seek_vsyncs`). On the second turns of the played `map_fight`, `dome` and
`party_fight` recordings the state lasts `6` vsyncs in both, and `8` behind the longer seek of
`tetsu`. Grade `capture`.

Terra's turn has no such wait. The seed pass `0x0C` rolls the companion's action (`FUN_801EED1C`,
called at `0x801E2C7C`), and `0x0A` polls the drive before it (`0x801E2B78`). Her category reads `0`
until then, the selector seeks nothing, and `0x0A` leaves on its first pass. The state
`terra_party_battle_terra_string_pre` holds the latch at `-1` and category `0` in `0x0A`. Grade
`disassembly`.

A replay that starts past the command band parks the head on the acting seat's file
(`World::park_voice_seek_head`), where the recordings have it. On
`party_battle_vahn_hyper_elbow_pre` that raises `cast_core_steps` to `0.9835` from `0.9806` and lowers
`cast_core` to `0.9845` from `0.9907`.

`WorldToggles::battle_cd_timing` selects the drive that times it. A console's and Mednafen's take
the drive model. On PCSX-Redux each retail `0x0A` of `battle_item_target_gaza2_retail`'s round
leaves on its first pass, so its seek holds nothing (`PCSX_REDUX_SEEK_VSYNCS`). A film's drive
seat replaces either. Play runs a console's, so a player's actions wait as a console's do; every
PCSX-Redux film and comparison child keeps PCSX-Redux's.

A party seat's category is the one its commit stamps (the round flow's pending command, a Rage
seat's Attack). The last monster seat, `7`, reads its formation cell at `0x8007BD10`, the party
order's first byte, as retail does.
