# Cast-sequence oracle: the game clock and waits

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the game clock, CD-seek waits and the waits the engine does not run.

## The game clock

Retail's frames do not all last their step. The frame driver `FUN_80016B6C` sets the step from the
slowest of the last sixteen frames, capped at `4`
([the frame step](../../subsystems/battle-stage-camera/camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)),
and paces the loop with `VSync(step)`. A frame that costs more than `4` vsyncs, or more than the
step the ring has not caught up to yet, takes longer. Its timers still count down by one step,
so a retail arm takes longer in vsyncs but not in game time. Which frames overrun depends on the emulator's GPU and CPU cost model, and not on
any game state that the engine has.

The probe records the frame counter on every vsync. A pass's state stands on the
rows between two of the flip routine's wait ends ([the flip on a wait
end](pairing.md#the-flip-on-a-wait-end)), and it drains by the step byte the
counter run before it ends on. The game clock adds that step per pass, spread
evenly over the pass's rows, so an overrunning frame advances it by its step,
not by its length. The pairing measures retail's offset into a segment on that
clock, and the engine's on its own ticks less the ones its frames overran. The
engine overruns a frame the XA stream loads by one vsync, or every frame by
retail's `VSync` law under the opt-in ([frame span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)), and
the recorder marks each such tick in `meta.csv`'s `over` column
(`Side::live_clock`). Counted as game time, those ticks would put a voiced
cast's magic band a pass behind retail's for every four it ran. A capture
without the `frame` column pairs on wall vsyncs, and the report says which clock
it used.

A film that opens on a state's own instant opens inside a pass on both sides, and the two clocks
have to end that pass at the same point. On retail's side the recording's first counter run is cut by its start,
so its wait end is guessed a step ahead of the next bump; a guessed end whose next row has the
same `rand()` word starts no pass (every battle pass draws at its head), and the clock's lead then
covers the rows up to the next run's draw instead (`battle_korb2_aluru_cannon_mid_cast` opens on
four rows of one word, which counted as a wait end would give the film a phantom pass). On the
engine's side the ticks ahead of its first pass count whatever their `over` reads, as retail's rows
ahead of its first wait end count on the lead (`battle_kor_gaza_166_astral_wave_mid_cast`'s gate
tick stands inside an overrun frame).

The segment table shows both: `retail vsyncs` (wall), `retail game` (the clock), and `slow frames`,
the frames that ran past their step and the vsyncs they ran over by. The overrun sits in the heavy
effect arms, almost all of it in frames at step `4` that take `5` to `12` vsyncs, plus a few frames
at step `1` that take `3` to `8` on the pass a heavy arm starts, before the ring has caught up.

### Example lengths

The engine's lengths match the game clock. Gilium's summon band (`0x35` / `0x36`) is 2423
wall vsyncs and 2240 on the game clock; the engine runs it in 2244 ticks. Guilty Cross's capture run
(`0x70`, phases `1..5` at `128 / 128 / 128 / 256 / 195`) is 982 wall vsyncs and 835 on the clock; the
engine's Cort casts it in 835 ticks. A summon or boss cast that a soak trace reports as "long" is
usually at its own length.

A short arm can still put a later segment out of phase. Vera's arm 3 polls the creature
stream (`FUN_8003F2B8(1)`) for four vsyncs where the engine's resident stream passes it in two, and
PROT 0905's white rise (spawned in arm 2, `0x20` vsyncs) runs on through both, so a phase-4 pair
holds retail's rise older than the engine's. The `vera_summon_mid_cast` still, gated on the rise's
own age, matches it.

## CD-seek waits

A summon module (PROT 0903..0934) seeks the drive to its voice clip on one arm and polls the seek on
a later one (`module_drive_arms` reads the pair off the image): the seek arm's `CdlSetloc` blocks
the game loop while the drive finishes the battle selector's seek before it, and the poll arm
returns busy until the module's own seek completes, with the rest of the frame running
([the seek before a summon's voice](../../subsystems/audio/pcm-drive.md#the-drive-holds-a-summons-voice)).
The length of both waits is the drive's seek time, which varies between drives and between
emulators. The engine
keeps one model (`battle_cd_drive`, fitted to mednafen: `0.3` s plus a full-disc traverse a second,
plus two vsyncs), which holds the seek arm `23..36` frames whole and the poll arm up to `29` ticks;
the PCSX-Redux films this oracle pairs against seek in `1..4` vsyncs.

The oracle therefore accepts any wait inside a window. The engine recorder writes the module's
two arms and the drive's remaining vsyncs on every tick (`drive_seek_arm`, `drive_poll_arm`,
`drive_busy`), and the pairing computes:

- **The engine's wait**: the seek-arm ticks its display-frame clock stood still on (the blocking
  seek) plus the poll-arm ticks the drive was busy. This is what the model predicts.
- **Retail's wait**: the vsyncs its two arms ran past the engine's own passes there (wall vsyncs),
  and the same on the game clock, where a blocked frame counts only its step.
- **The window**: `0` (a seek the drive answers inside the arm's own pass) up to the engine's wait
  plus `max(8, wait / 2)` vsyncs (`cast_sequence::drive_window_margin`). A retail wait outside it is
  paired strictly.

Inside the window the wait is absorbed in three places:

1. The seek arm pairs on the engine's live ticks. A held frame does not advance the offset, as
   retail's blocked frame advances its game clock by one step only.
2. The wait arms' extra retail frames. Where retail's drive held longer than the
   engine's, its frames past the engine's live frames in that arm are counted
   separately (`drive hold`) and left out of the mean.
3. The arms after the wait. The poll's difference (engine poll hold less retail's game-clock wait, the
   report's `live shift`) is how far whatever ran through the wait (a fade or a rise spawned before
   it) stands ahead in the engine afterwards, while what the next arms spawn runs on their own clock.
   Each module segment past the wait is paired on the one of two clocks that its scene pairs score
   higher on, by the share of exact pixels: the arm clock (shift `0`) or the wait-through clock
   (shift `-live shift`). The tolerant share is not used for this choice, because in a white or
   evenly coloured passage it scores a pass too early or too late as high as the right one. No
   other shift is tried, because a free search would also fit one-tick offsets that have nothing to
   do with the wait.

A poll that waits inside its arm's own longer countdown (Gilium's family, `0x91..=0x95`) ends on the
countdown on both sides: the measure reads retail's wait as the engine's and absorbs nothing.
Pairs outside drive waits are not affected. `--strict-drive` turns the window off. The report states
the wait, the window, whether it was absorbed, the live shift, the drive-hold count and the strict
mean, and the segment table gives each segment's shift; the driver prints the same line.

### The drive seek seat

The window absorbs the wait itself, but not an effect that ran through it. A fade or a rise spawned before the poll arm
runs on through the engine's poll hold, so it stands as many ticks ahead when the arm lets go, while
what the next arm spawns runs on the arm's own clock (Nova's arm 3, `0x8B`, opens on a white fall
and a creature rising out of the ring, and no single shift pairs both). The driver therefore seats
the recording drive's seek time on the engine child (`LEGAIA_SEAT_DRIVE_SEEK=2`,
`CdDrive::seek_seat`): every seek of the cast drive, the selector's and the module's own, takes two
vsyncs, so the seek arm does not block and the poll holds one pass, as PCSX-Redux's `1..4`-vsync
seeks do. A harness seat, which no play path sets; `--engine-env LEGAIA_SEAT_DRIVE_SEEK=` with
another value overrides it. A recording whose drive took longer carries its own seat, read off the
recording's poll ([the pass counts](seru-set.md#the-bands-pass-count)).

### The capture read seat

The capture band has its own poll before its arms. State `0x6E` waits on the read the cast
begin queued (`FUN_8003DE7C(1)`), and the engine holds it `14` vsyncs
(`World::arm_capture_read_wait`). The enemy recordings hold it `14` to `18`, and one module's casts
differ (Rogue Flame `15`, Rogue Wind `16`, Rogue Thunder `17`), so it depends on the drive and not
on the module's size. On a step-`2` fight a vsync or two more is a pass more, and a pass is one
frame-driver `rand()`. Without the seat, the module enters one word behind retail's, and every arm that takes
its look from the stream looks different (Gigaton Press's rocks, Ultra Charge's rays, Element
Change's colour roll). The driver seats the recording's own count of passes that open on `0x6E`
(`LEGAIA_SEAT_CAPTURE_READ`, `CastFxState::capture_read_seat`) where the film enters the band through
`0x28`. A harness seat, which no play path sets. Big Wave (Slippery) reads lower with it, because its
fight opens on step `3` in the engine where the recording runs `2`, so seven passes of `0x6E` stand
twenty-one vsyncs there
([the opening step](enemy-set.md#the-enemy-set-on-the-plain-seat-and-what-holds-it)).

The summon band's `0x32` has the same seat. The engine holds it on the module's length
(`battle_action::summon_invoke_drive_vsyncs`), which gives the `14`, `15` and `16` vsyncs most
recordings read. In some recordings the drive answers one pass later: `18` vsyncs at step `3` where
the others hold `15`. The driver seats the recording's own span (`LEGAIA_SEAT_SUMMON_READ`,
`CastFxState::summon_read_seat`). A pass more moves every idling body one pass on, and
`FUN_80051078` can then push a caster off a neighbour by another amount. A harness seat, which no
play path sets.

A monster cast reached through the state's pad drive stages the clip the drive's replay picked, and
the picker stores its clip bytes under draws the replay does not share. The seed therefore carries
the capture's queue for a monster cast (`q` on `LEGAIA_BATTLE_DRIVE`), and the drive holds `+0x1E0`
and the Spirit band's `+0x1E7` on it until the clip stages
(`battle_balden_orb_v2_hyper_heal_mid_cast`'s Orb plays clip `9` as retail's does). A harness seat.

## Waits the engine does not run

The engine holds the capture band's two CD polls
([CD reads in the capture band](#the-capture-bands-reads)). Three waits in a summon band are CD reads,
and the engine already has the data in memory and continues at once, so their segments differ
in length without any engine error. The pairing keys each segment on its own, so they do not shift the rest of the cast's
pairs; they do move the band's flash against the module's arms. Measured on the
`party_basic_attack_vs_gobu_gobu` casts (Horn, Jedo, Freed), each a frame-step-`2` run:

| Wait | What it waits for | Retail | Engine |
|---|---|---|---|
| `0x32` | `FUN_8003DE7C(1)`: with `0x8007B8C2` set, the pending-read word `gp+0x988` and the CD sync `FUN_8003F2B8(1)` (`0x8003DF70..0x8003DFFC`), the read the cast trigger started in `0x29` | `16` vsyncs, ending about `38` after `0x29` begins | one pass |
| the side-band arm | `ctx[+0x276]`: the applier `FUN_801F12D0` requests and consumes one `0x10800`-byte slot per stage pair, from the `1` state `0x32` stores | `28` to `30` vsyncs a request, `1` or `2` a consume; four slots for Horn and Jedo (the stage drops at `8`), three for Freed (at `6`) | the byte is up for a modelled read time ([the side-band read's seek](#the-side-band-reads-seek)) |
| a stream-poll arm | `FUN_8003F2B8(1)`, the creature's own read | a few vsyncs | one pass, except a summon module's drive poll, which the engine holds ([CD-seek waits](#cd-seek-waits)) |

The read-span words themselves (`xaspan`, `cdbusy`, `cdmode`, `cdread`) hold still through the whole
band in these casts, so the `0x32` wait is the pending read, not a voice clip's span.

Every summon module `0903..=0934` polls `ctx[+0x276]` once, on one arm
([cast module](../../subsystems/cast-module/notes-summon-holds.md#the-side-band-poll-arm)), so in
retail that arm holds while the applier runs on past the band head. Horn's arm 2 ends on the pass the
byte drops.

### The side-band read's seek

How long the byte stays up depends on the drive. The engine holds it `30` vsyncs a slot
(`SIDEBAND_SLOT_READ_VSYNCS`) plus seven for the seek into the first `summon.dat` slot, fitted on
mednafen's drive against where the stage drops in the module's arm 1
(`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`). PCSX-Redux's drive has no such seek: on every film of the
lone-caster Seru set the stage drops `90` vsyncs after `0x32`'s store for a three-slot base and `120`
for a four-slot one. The driver therefore seats the recording drive's seek on the engine child
(`LEGAIA_SEAT_SIDEBAND_SEEK=0`, `CastFxState::sideband_first_seek_seat`), a harness seat that no play
path sets. It matters where the byte outlasts the band head, the four-slot bases `0x9A..=0xA0` (Ozma's
arm 2 lets go late by the modelled seek, and the band's fall to black stands that much further on
through arm 3).

The slots themselves do not take the same time in every recording. In fights other than the
lone-caster set, four of them take `119` to `133` vsyncs, and the arm that polls the byte runs a pass
more or less to match (Mule's arm 1 is `19` to `22` passes long). The driver measures the stage from
the row that raises it to the row it falls on and seats that (`LEGAIA_SEAT_SIDEBAND_STAGE`,
`CastFxState::sideband_stage_seat`), also a harness seat only.

<a id="a-fight-that-opens-on-an-ambush"></a>

### Ambushes

`LEGAIA_BATTLE_MONSTER_CAST`'s `p` stands each listed slot on its ground at the first prompt. A fight
that opens on an ambush reaches the cast in that round's own order, ahead of any prompt, so the turn
arming stands the slots there as well (`World::stand_on_forced_ground`).

<a id="the-capture-bands-reads"></a>

### CD reads in the capture band

State `0x6E` polls `FUN_8003DE7C(1)` (`0x801E4F08`) for the read `0x28` queued, then
`FUN_8003EAE4(0, clip)` (`0x801E4F40`, `CdlSetloc` + `CdlSeekL`) parks the drive on the acting
monster's voice file, `clip` the byte `0x800787AF[DAT_8007BD09[seat]]` (`0x801E4F18..0x801E4F3C`), and
`0x6F` polls that seek through `FUN_8003F2B8(1)`. The PCSX-Redux recordings of the harvest-state casts
hold the two states `14..=17` and `4..=6` vsyncs, whichever module or fight: that drive answers a seek
of any length in a few vsyncs. Both polls change state while they wait: each `0x6E` pass walks the case-6 framing and each
`0x6F` pass pulls `ctx[+0x6D0]` in by `step * 16`, so an arm-0 tween opened two ticks in stands on
another pose for its whole length and every shot built on `ctx[+0x6D0]` lands at another depth. The
engine holds `0x6E` `14` ticks (`World::arm_capture_read_wait`; a film seats its recording's own
passes, `LEGAIA_SEAT_CAPTURE_READ`), and the walk then matches retail to the unit through it.

`0x6F` takes the modelled drive's seek from the module's head to the voice file
([`battle_cd_drive::capture_seek_vsyncs`](../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)),
the law the summon band's seeks take: `33` vsyncs for Glare's `XA23`, `32` for Evil Seru Magic's
`XA22`. A capture child (a film, the retail comparison's image child, the real-PCM cast channel's)
keeps PCSX-Redux's `4` (`CastFxState::capture_seek_recorded`), the length that the films' recordings measure
and that the corpus's seeds use.
