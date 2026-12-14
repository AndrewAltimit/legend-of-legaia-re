# Real retail PCM: gates, seek windows and the side-band

Part of [audio](../audio.md): frozen parties, overrunning arms, seek windows, recording offsets and the side-band hold.

## Final Crisis ends on a frozen party

The state stands its party at `1` HP, so the hit fells all three. Retail commits each fallen member's clip `7` and never reaches its cue frames (the thud `0x12` and a cry, `0x56` / `0x62` / `0x5C`, at `+17.3` s and `+18.8..19.5` s), because PROT 0961's arm 5 freezes the fallen and ends the fight on its last pass ([the wipe freezes the fallen](../cast-module/routine-catalogue-bodies.md#the-fourteen-phase-chain-bodies)).
The port freezes and ends the same way; `cast` reads `0.997` at `+0.01` dB and `cast_core` `0.999` at `0.00` dB. Grade `disassembly` + `capture`.

Viguro's level is no missing voice either. Second by second its `cast_core` reads `0.00` dB until the band's last arm, where retail's ring takes the three monsters' `0x18`, `0x18` and `0x27A` at `+1186`, `+1222` and `+1264` vsyncs and the engine pushes them at `+1188`, `+1224` and `+1266`.
Nor is it the voices. Cue `0x18` keys two voices (tones `4` and `5`), so three of them in one drain make six passes of the one-shot cursor over battle's four voices `23..=20`: the two voices the cursor visits twice keep their last pass ([one-shots descend from 23](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)), and two copies of each tone sound whatever the cursor's start. The port keys the same four (`SfxBank::play_entry`).
Fitted at a free lag, the stacked onsets read `0.92`, `0.98` and `0.71` at the recording's level, all at about `1.9` vsyncs: the offset is the tail's time against the alignment the rest of the cast sets, not how the voices sum. Grade `capture` + `disassembly`.

<a id="rages-frame-cost-parts-art-by-art"></a>
<a id="rages-frame-cost-now-runs-with-mednafens"></a>

## Rage's frame cost runs with Mednafen's

Retail commits the string's arts `0x22`, `0x26` and `0x25` at `+66`, `+131` and `+244` vsyncs from the state, and the engine at `+66`, `+130` and `+245`; both seat every art on dynamic slot `0x11`, so both draw the ghosts.
Each frame's priced cost on the engine's own clock against the frame time `gp+0x3AC` of the frame-stepped Mednafen recording (`captures/film-retail/_w76-s4b/rage_medfilm`, `frame-cost-film.py`) reads within about ten hblanks across the whole of `0x1E`. That includes `0x25`'s last fifteen frames, which both price over `0x2D0` (retail `824..861`, the engine `831..860`), so both go to step `4` at vsync `286`.
Retail's census there, read in the interpreter on the recording's own images (`retail-exec battle-cost --frame-image --console-clock --mode fates`), adds a `416`-polygon body draw at the frame of vsync `282`: the party member the string had left off its draw list since `+85`, which the engine's census restores at `392` polygons on the same frame.
What parts the own clock from retail's is `0x1F`'s two frames with one ghost up: the engine prices them `726` where Mednafen's run `708` and `709`, over the step-`4` edge by six hblanks, so the engine goes to `4` at `348` where retail's stays on `3` to `356`.
Those two frames step the strike's clip `24` units where retail's step `18`, so the port's hit lands on the pass at `353` and retail's on `357`: the victim's reaction clip restarts there (seat `5`'s cue cursor `+0x1F6` back to `0`), and its own cue `0x2CC` rings a pass later, at `364` behind the hit's `0x4C` at `360` in retail and beside it at `360` in the port. From there every cue keys four vsyncs early (`384` at `380`, `423` at `419`), six by the banner.

The string's middle sits on the same rung from the other side: retail's `0x1E` frames from vsync `88` cost `740`, `721`, `722`, `714`, `722`, `717`, `719`, `724`, `743`, three of them under `0x2D0` and run at step `3`, where the port prices `723..749` and runs every one at `4`. Its cues from `117` to `352` key one vsync early.
Neither price can hold those frames. The retail interpreter on the recording's own images (`retail-exec battle-cost --frame-image --console-clock --mode irq`) reads Mednafen's CPU word `14.6` under on seventeen of eighteen of the string's frames (sd `1.0`; the eighteenth takes a `42`-hblank interrupt in the interpreter), and ten of retail's frames from `90` to `127` and four from `196` to `211` stand within six hblanks of `0x2D0`: the interpreter's own error decides a step there, and so does the score's interrupt (the frame at `192` costs `731` on an interrupt of `28` hblanks where its neighbours take `20`).
The console twin holds the level (`740`, `721`, `722`, `715`, `724`, `715`, `716` against retail's `740`, `721`, `722`, `714`, `722`, `717`, `719` from `86` on, and `705` on both one-ghost frames) and parts on the frames its units price flat: the pass a clip's effect script spawns a part on (`112`, the member tick `25.5` hblanks against `19.9`, `715` for `724`), the hit's spawner pass (`115`, the part ticks `20.7` against `7.6`, `727` for `743`) and the pose decodes' phase (`3` hblanks). Each such frame is one more pass at step `3`, and the string's waits count passes: its keys read `-3` from the second strike on, `sum |error|` `111` vsyncs over the `34` keys where the fitted line reads `68`. Grade `capture`.

An art commit's own work ([the steal's frames](pcm-drive.md#the-steals-frames-stand-on-a-rung)) and the drain on the pushing pass's price move the string's cues nearer on every strike (`88` on its vsync, the fifth strike's pair on `360`, the tail one vsync nearer; the half-second windows' mean shift `1.40` vsyncs on `cast` and `.90` on `cast_core`, whose cue windows at the row's offset read `.80`), and the one-offset `cast` row reads less of it: `0.7964`, where the recording's steps read `0.9918`. Grade `capture`.

The port runs the selector on every battle frame (`World::tick_voice_seek_selector`, over `legaia_engine_battle_vm::battle_voice`) and its `0x0A` waits on the seek ([the pre-action wait](pcm-drive.md#the-pre-action-wait-polls-the-selectors-seek)). The seek leaves from where the head stands: `summon.dat` after each initiative pick's side-band read, since the selector declines while that stage is up, or the file of the last battle CD-XA clip.
Which drive times it is `WorldToggles::battle_cd_timing`: a console's and Mednafen's take the drive law; on PCSX-Redux each retail `0x0A` of `battle_item_target_gaza2_retail`'s round leaves on its first pass, so its seek holds nothing (`PCSX_REDUX_SEEK_VSYNCS`); a film's drive seat replaces either.
Play runs a console's, so a player's actions wait as a console's do; every PCSX-Redux film and comparison child keeps PCSX-Redux's. A party seat's category is the one its commit stamps (the round flow's pending command, a Rage seat's Attack); the last monster seat, `7`, reads its formation cell at `0x8007BD10`, the party order's first byte, as retail does.

<a id="ultra-charges-gate-is-inside-a-long-arm"></a>

## Ultra Charge's arm runs on overrunning frames

`cort_evolved_ultra_charge_mid_cast` stands in `0x70` arm `1` with the voice (`XA25` channel `0`) `344` vsyncs into its clip: mednafen's head is `865` sectors past the read's start, `150` a second.
Arm 1 is a countdown: arm 0 seeds `0x801F89AC` with `scale * 3 << 7` (`0x801F6B44..0x801F6B60`, the game-speed byte `0x1F80037D`, `8`), and each pass subtracts `0x1F80037D * 0x1F800393` (`0x801F6C70..0x801F6CB4`), so the arm lasts `384` vsyncs on frames that run their step.
The state's word reads `584`, and the engine's child opens its recording `311` vsyncs into its `387`-vsync arm, with `3072 - 311 * 8 = 584` left: the gate stands on the state's countdown.
Retail's frames do not run their step there: frame-stepped, arm 1's frames take `5` vsyncs (one `6`) under step byte `4`, so the `584` drain in `95` vsyncs where the engine's take `76`, and the voice the countdown started stands `38` vsyncs further into its clip at the state. That gap is a frame cost past the step's top rung, not a sound or a gate defect; the [next section](#a-voice-under-the-gate-stands-on-the-states-drive-head) seats the voice where the state's stands.

## A voice under the gate stands on the state's drive head

The gate keeps the game's clock, and a voice keyed before it keeps the wall clock, which overrunning frames move without moving the game's. A state saved while a battle clip plays holds the drive reading it (`DriveStatus` `5`, the drive word `0x8007BC20` set), its head `CurSector` past the `CdlSetloc` target `SeekTarget` the clip started from, filtering channel `FilterChan`.
Placed against the decoded channel, each recording's voice stands `FilterChan + 2.6` sectors behind that head at `150` sectors a second, within a sector over six states (Ultra Charge's `865` against `862.0`, Guilty Cross's `174` on channel `5` against `166.2`, the melee spark's `154` on channel `9` against `142.4`).
`audio-pcm.py` reads that position off the state and the recorder stands the engine's sounding clip there at its gate (`LEGAIA_SEAT_GATE_XA_SECONDS`, `StreamResampler::seat_xa_seconds`) when the two stand further apart than the frame step: inside a step the gap is the gate's own placement off the state's instant, which the cast offset fit takes with the cues.
Ultra Charge's voice moves `0.63` s (`cast` `0.994`, `cast_core` `0.9995`) and Final Crisis's `0.039` s. Call Wave, Guilty Cross, Mystic Shield, Mystic Circle and the melee spark stand within their step and are not seated. Harness-only: the gap is the engine's frame-overrun model against mednafen's.

## Plasma Strike's voice starts inside its file

The Delilas trio's finishers all play from `XA20.XA`, clip `0x13`: Blazing Slash on channel `0`, Megaton Press on `1`, Plasma Strike on `2`. The clip starter moves that last request alone: it converts the slot's position to a sector, and when the clip is `0x13` and the channel `2` it adds `0x10` and converts back before the `CdlSetloc` (`li v0,0x13` / `bne s3,v0` / `bne s4,s1` / `addiu a0,a0,0x10` at `0x8003D670..0x8003D690`), then takes the stop point from the moved start.
Frame-stepped from `lu_delilas_plasma_strike_mid_cast`, the arm's `CdlSetloc` targets `104521` with the file at `104505`. In an eight-channel interleave the first sixteen sectors hold two of channel `2`'s, `0.107` s of the voice, which retail never plays.
The port takes the moved start (`xa_clip_bank::read_start_sectors`, which both lazy readers and the clip cut take); the module's phases agree within two vsyncs, and the rows read `cast` `0.996` and `cast_core` `0.995`.

## The cast channel's seek window

The drive's seek time is not one number: it varies across drives and across emulators (PCSX-Redux answers these seeks in `1..4` vsyncs, mednafen in the times on [the drive page](pcm-drive.md#the-drive-holds-a-summons-voice)), and the port keeps one model of it. The cast channel therefore accepts any wait inside a window rather than the model's to the vsync.
The child writes, beside the WAV, whether the module's arm waited on the drive on each recorded tick (`<wav>.drive`, `World::cast_drive_waiting`). Where it did, the recording before the wait's end mixes on the cast's own offset, and the part after it (the voice) is fitted on its own over the first three seconds, at any shift from the engine's whole wait earlier (a drive that answered at once) to `max(8, wait / 2)` vsyncs later (`pcm_retail::fit_cast_offset_after_wait`, the margin shared with the [cast-sequence oracle](../../tooling/cast-sequence-oracle.md#cd-seek-waits)).
The search runs on loudness first (256-sample blocks) and on the waveform only inside one block of that: a voice's waveform correlation repeats at its pitch period, and a grid over it can move a voice a period (Gilium's, on a cue tail `29` dB under it).
`audio-pcm.py` prints each state's wait, the voice's shift against the cast's offset and the window searched, so the tolerance is never silent. The seek arm's passes held on the side-band stage are not part of the wait: they wait on the applier, not the drive.
The shifts are against mednafen, the emulator the seek law is fitted to, so they are a residual of the port's drive and of the band ahead of the module that the window covers, not emulator variance.

<a id="the-drive-takes-a-vsync-a-tick"></a>

## The drive takes one vsync a tick

`World::tick_cast_drive` steps the drive on every vsync of a cast, and a pass of the module's code steps it no further; stepped by each of a tick's passes as well, a step-`2` summon's seek would run half again as fast as the console's.
From the side-band stage's drop to the voice, frame-stepped, Orb takes `65` vsyncs and Swordie `48`; the port takes `68` and `47`. With the seek seated where the state's drive stands ([the next section](#a-summons-seek-is-seated-at-the-gate)), Vera's voice fits `0.0` vsyncs from the cast's offset, and Gola Gola's, Palma's and Horn's `0.0`, `-1.1` and `-1.9`.

## A summon's seek is seated at the gate

A state inside the sustain `0x35` with the side-band stage down and a seek in flight holds what is left of that seek in mednafen's CD controller, as the [capture band's](pcm-drive.md#the-capture-bands-seek) does, and the child takes it at its gate (`LEGAIA_DIAG_GATE_SEEK_LEFT`, harness-only).
Unseated, `nova_summon_mid_cast` would stand on its seek's last vsync with `22` to run in the replay, past the voice window's reach, and the whole-recording lag would follow the loud voice and leave the score `1.3` vsyncs off it. Ahead of the module's own seek the one in flight is the battle selector's, seated the same way (Gola Gola, `17` of `25` vsyncs left).
A replay still behind its stage drops it and takes the selector's seek at that point. Opened on the state's own pass, the replay's drive needs little of this: Nova's, Barra's, Mushura's and Vera's seeks stand within a vsync of what the state's controller has left, and their voices fit within `0.6` vsyncs of the cast's offset.

<a id="where-a-voices-lateness-sits"></a>

## A recording opens on the state, not on its still

The still's gate is the *displayed* frame's, two passes before the memory a recording plays on from, and a state is saved some vsyncs into its own pass. A recording opened on the gate would run that much early, with every sound past the close-up `7` to `10` vsyncs late against retail. The child opens on the state's own instant instead:

- **The pass.** Inside the summon sustain `0x35` the band word `ctx[+0x6D8]` names it (`LEGAIA_DIAG_AUDIO_WAV_ARM`, the step track's `band_instant`). Inside the close-up (`0x33`, `0x34`) the accumulator `ctx[+0x87C]` does: it takes eight a vsync, and its distance from the gate's own is the vsyncs between the two (`LEGAIA_DIAG_AUDIO_WAV_LAG`). The step track opens there too.
- **The vsync in the pass.** libetc's `VSync` stores the vblank count as the pacer's wait returns (`0x800797D4`), so the counter `0x8007A894` less it is how far into the pass the state stands (`LEGAIA_DIAG_AUDIO_WAV_PHASE`, as a [walk film](../../tooling/walk-film.md#the-game-frames-phase) reads it). `nova_summon_mid_cast` stands on the last vsync of a step-`3` pass.
- **The frame times behind it.** A held seek's clamped entry keeps the band on step `3` for the sixteen passes it stays in the pacer's ring, so the state's ring is seated (`LEGAIA_DIAG_GATE_COST_RING`). It decides more than a vsync on `zenoir_summon_mid_cast`: arm 3 waits for the word to read exactly `0`, and from `97` eleven step-`3` passes and thirty-two step-`2` ones get there. With sixteen of the first the word steps over `0`, `0x35` leaves in arm 3, and arm 6 opens `20` vsyncs late.

Frame-stepped from each state's first vsync (`drive-timeline.py --settle 0.15`) against the engine's tick log of the same child, both clocks agree arm by arm:

| State | Arm 1, retail / engine | Voice, retail / engine |
|---|---|---|
| Orb | `+23` / `+23` | `+90` / `+89` |
| Theeder | `+86` / `+84` | `+229` / `+228` |
| Nighto | `+38` / `+38` | `+180` / `+183` |
| Swordie | `+41` / `+41` | `+94` / `+92` |
| Gizam | `+56` / `+57` | `+200` / `+202` |

Times count from the state's instant. Zenoir's arms 5 to 11 open within `2` vsyncs of retail's. Harness-only.

`CdControl` accepts the next command at the end of the physical seek, ahead of the logical seek's tail, so the seek arm's blocking `CdlSetloc` leaves the seek hold then, and the new `CdlSeekL` starts at once without the old seek's tail on it (`CdDrive::seek_when_ready`). Retail's arm 1 leaves `35` vsyncs after Orb's selector seek issues, `24` on Theeder and `23` on Swordie, each the modelled seek less the `2`.
The poll arm's `CdSync(1)` does wait the tail, so the second seek runs `30` vsyncs on Orb. The ring's cues do not depend on the seek.

## A head cue behind a gate the detector missed

Mule's, Iota's, Puera's and Slippery's cue arms each return busy on a gate of their own as well as the drive poll, so their CD-XA voices key only once both let the pass through; `head_cue_waits_arm_gate` reads each shape off the image.
Mule's PROT 0929 arm 2 tests its band word after the poll (`lh v0,0x6d8(s3)` / `bne v0,zero` at `0x801F6E24..0x801F6E2C`) before `0x170`. Iota's 0921 drains a countdown and leaves on a `j` to the busy return, with a `blez` over it to the poll. Puera's 0922 and Slippery's 0920 leave one word ahead of the busy return, on a copy of the poll branch's delay slot.
Retail keys `mule_summon_mid_cast`'s voice `171` vsyncs from the state, on the pass `0x35` hands to `0x36`, and the port at `+178`; read without the gate, it would key at `+103`, `1.1` s early.
A `j` counts only with the branch over it to the poll, so a previous arm's closing jump to the shared busy return is not read as a gate (Theeder, Zenoir and Aluru test their band word on the arm ahead of the poll's).

## The side-band hold ends at the gate

A replay whose state stands on a side-band wait arm holds that arm busy until the band's other clocks reach the frame (`PhaseGate::steer`). The hold ends on the gated frame (`PhaseGate::release`): held for as long as the engine stands on the arm, a child that plays on past its gate would never run the arm on the engine's own stage, and `jedo_summon_mid_cast`'s arm 2 would hold until `0x35` ended, `76` vsyncs past retail's exit, keying the voice `1.3` s late. Harness-only.

## When the word does not place a state

Two band states open by their drive ([the rest open on the word](#where-a-voices-lateness-sits)). A state saved while its arm's `CdlSetloc` blocks the loop (Gilium, Gola Gola, Palma, Horn) opens on the replay's own wait on that arm: retail's pass drained the word before it blocked, where the replay holds ahead of the drain.
A state with the module's seek ahead and nothing in its CD controller to seat opens at the gate, and the seek window fits the voice. A recording that opens inside the Done band stops past the band's exit, so `zora_glare_petrify_post` (`0x51`) records the cast's tail. Harness-only.

## A call behind its arm's own gate

Gilium's PROT 0923 arm 2 drains a countdown (`0x801FA4F8`, `bgtz a1,0x801F8B5C` at `0x801F6CAC`) before it polls the drive and calls `0x16E`. A cue raised as soon as the drive is idle, while the countdown still holds the arm, would start `0.59` s early under a duck still ramping, where the level step lifts it to full CD volume; retail's plays at the cue level.
`head_cue_waits_arm_gate` reads this shape off the image (a branch to the poll's busy return ahead of the poll, within the arm); of the band only PROT 0923 has it, and its cue lands on the pass the arm's hold lets through. The gates that follow the poll are [the detector's other shapes](#a-head-cue-behind-a-gate-the-detector-missed).

## The selector seeks when the side-band drops

Frame-stepped, every summon state shows the same order: the module's seek arm (Gilium's arm 1, `0x801F6BEC`) first returns busy on the side-band stage `ctx[+0x276]` while the cast's last `summon.dat` slot is still being consumed; on the vsync the stage reads `0`, the selector seeks the drive to the caster's clip file (Orb's state shows the latch `0x8007BDB0` at the selector's `0x1A` with the `XA27` seek just issued), and the arm's own `CdlSetloc` then holds the loop behind that seek.
The stage drops `8` vsyncs into Theeder's arm 1, about `7` into Gilium's, `4` into Swordie's and at Orb's entry. Gilium's arm drains its countdown on those passes: `gilium_summon_mid_cast` stands on arm 1 with the word at `456`, the stage `0`, the drive finishing the selector's seek.
The port steps the drive every vsync (`World::tick_cast_drive`), holds the selector's seek for the stage (`CastFxState::selector_seek`), has the seek arm poll the stage before its seek (PROT 0923 included, `sideband_wait_arm`), and carries the first slot's seek in from the clip band on the stage's stand-in (`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`, a mednafen measurement).

Theeder's and Nighto's voices are not held by the drive: their selector seeks and their own seeks both land on `XA8`, so the module's seek is a few vsyncs.
Frame-stepped, `theeder_summon_mid_cast` reaches arm 1 `86` vsyncs after the state, behind the side-band read (`cmd 6` reads in the `summon.dat` region, `41347..41446` in three chunks, `30` vsyncs a slot after a first of `46`), holds the arm `8` vsyncs on the stage, then `23` on the selector's `XA8` seek.
The module writes the latch `0x8007BDB0` itself: arm 1 (`0x801F6C38`) polls the stage, seeks `FUN_8003EAE4(0, 7)` and stores `7` there, zeroing `0x8007BC20`; arm 2 waits on `ctx[+0x6D8]` alone; arm 3 polls `CdSync(1)` and calls `0x136`. Gilium's arm 1 stores its own clip `0xD` the same way, after the selector's `7`.

## A fold on a hidden seat held Theeder's cast

The port lands Theeder's damage through the band's fold on the tick the ray first strikes a seat, while the module's ray hits stay presentation. In `theeder_summon_mid_cast` the first strike is another seat, so the fold strikes the victim while the summon band still hides it; a hidden body does not tick (`0x800474D4`), so without its presentation its knockdown never ends, the ray skips a reacting seat, and arm 14's row poll holds the cast past the recording with the score still ducked.
PROT 0904's one damage site stores the hit's presentation beside the HP write (`+0x04 = 0x3FF00000`, render flag `0`, `+0x21F = 2`, `0x801F7D9C` / `0x801F7DB4`); the fold carries those stores to every monster it sets reacting (`World::show_theeder_fold_targets`), and the cast ends on retail's second, with retail's score coming back up `17` s in.
The row's window is the cast's own seconds and the cast ends inside it, so the correlation counts the score's return; the per-second readings over the first `14` s are unaffected by the stores.

Per octave band the level difference is under `0.1` dB wherever no retail cue is in the window. Mix level, panning, pitch, envelope and reverb topology are not where the two sides differ.
