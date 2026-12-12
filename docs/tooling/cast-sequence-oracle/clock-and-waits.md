# Cast-sequence oracle: the game clock and waits

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the game clock, CD-seek waits and the waits the engine does not run.

## The game clock

Retail's frames do not all last their step. The frame driver `FUN_80016B6C`
sets the step from the slowest of the last sixteen frames, capped at `4`
([the frame step](../../subsystems/battle-stage-camera/camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)),
and paces the loop with `VSync(step)`. A frame that costs more than `4`
vsyncs, or more than the step the ring has not caught up to yet, takes longer:
its timers still drain one step, so on wall vsyncs retail's arm runs long
while its game time does not. The emulator's GPU and CPU cost model decides
which frames overrun; nothing in the game state the engine carries does, so
the engine does not reproduce it.

The probe records the frame counter on every vsync. A pass's state stands on
the rows between two of the flip routine's wait ends
([the flip on a wait end](pairing.md#the-flip-on-a-wait-end)), and it drains by the step
byte the counter run before it ends on. The **game clock** adds that step per
pass, spread evenly over the pass's rows, so an overrunning frame advances it
by its step, not by its length. The pairing
measures retail's offset into a segment on that clock, and the engine's on its
own ticks less the ones its frames overran. The engine overruns a frame the XA stream
loads by one vsync, or every frame by retail's `VSync` law under the opt-in
([a frame's span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)), and the recorder marks each
such tick in `meta.csv`'s `over` column (`Side::live_clock`). Counted as game
time, those ticks left a voiced cast's magic band a pass behind retail's for
every four it ran: Gaza's Astral Wave read its `0x2B` burst some `45` ticks
late, `.809` with cues `.500`, and on the clock `.887` with cues `.750`. A capture without the `frame` column
pairs on wall vsyncs, and the report says which clock it used.

A film that opens on a state's own instant opens inside a pass on both sides, and the two
clocks have to agree where it ends. On retail's side the recording's first counter run is
cut by its start, so its wait end is guessed a step ahead of the next bump; a guessed end
whose next row carries the same `rand()` word let no pass go (every battle pass draws at
its head), and the clock's lead then covers the rows up to the next run's draw instead.
`battle_korb2_aluru_cannon_mid_cast` opens on four rows of one word: counted as a wait
end, row `0` gave the film a phantom pass, every later pass of `0x2B` sat a game vsync
past the engine's, and each grab of a pass's last row paired with the engine's next pass
(`--retail-steps` `.859`, `.973` without it). On the engine's side the ticks ahead of its
first pass count whatever their `over` reads, as retail's rows ahead of its first wait end
count on the lead: `battle_kor_gaza_166_astral_wave_mid_cast`'s gate tick stands inside an
overrun frame, its first pass sat on the clock of the tick before it, and the film read
`.900` on `--retail-steps` (`.985` counted).

The segment table shows both: `retail vsyncs` (wall), `retail game` (the
clock), and `slow frames`, the frames that ran past their step and the vsyncs
they ran over by. The overrun sits in the heavy effect arms, almost all of it
in frames at step `4` that take `5` to `12` vsyncs, plus a few frames at
step `1` that take `3` to `8` on the pass a heavy arm starts, before the ring
has caught up. Measured on the `party_basic_attack_vs_gobu_gobu` captures
(target seat `0` for `0x83` and `0x89`), each run paced on the step the run
before it reads:

| Cast | Overrun in all | Module phases that carry most of it |
|---|---:|---|
| `0x81` Gimard | 143 | 12 (+78), 4 (+37) |
| `0x82` Theeder | 42 | 5 (+16), 14 (+11) |
| `0x83` Vera | 161 | 5 (+89), 8 (+45) |
| `0x84` Gizam | 208 | 13 (+148), 5 (+55) |
| `0x85` Nighto | 18 | 5 (+6) |
| `0x86` Zenoir | 238 | 12 (+122), 5 (+104) |
| `0x87` Viguro | 111 | 12 (+77), 14 (+26) |
| `0x88` Swordie | 168 | 7 (+91), 9 (+71) |
| `0x89` Orb | 73 | 10 (+66) |
| `0x8A` Freed | 350 | 13 (+108), 8 (+64), 9 (+60) |
| `0x8B` Nova | 495 | 4 (+131), 16 (+105), 7 (+60), 15 (+57) |
| `0x90` | 190 | 8 (+116), 12 (+32) |
| `0x94` | 298 | 19 (+64), 18 (+37), 20 (+37) |
| `0x95` Gilium | 211 | 5 (+71), 21 (+48), 6 (+36) |
| `0x99` | 568 | 24 (+191), 25 (+90), 19 (+74), 23 (+61) |
| `0x37` Guilty Cross (party seat) | 147 | capture phase 4 (+145) |

The game clock is what the engine's lengths match. Gilium's summon band
(`0x35` / `0x36`) is 2423 wall vsyncs and 2240 on the game clock; the engine
runs it in 2244 ticks. Guilty Cross's capture run (`0x70`, phases `1..5` at
`128 / 128 / 128 / 256 / 195`) is 982 wall vsyncs and 835 on the clock; the
engine's Cort casts it in 835 ticks. A soak trace that reads a summon or a
boss cast as "long" is reading the cast's own length.

A short arm can still part the clocks a later segment pairs on. Vera's arm 3
polls the creature stream (`FUN_8003F2B8(1)`) for four vsyncs where the
engine's resident stream passes it in two, and PROT 0905's white rise
(spawned in arm 2, `0x20` vsyncs) runs on through both: a phase-4 pair `into`
frames past the arm's entry holds retail's rise older than the engine's
(`64`, eight vsyncs in, at retail's arm-4 entry in one capture), and
the whole arm-4 segment scores low on the brighter retail frame. The
`vera_summon_mid_cast` still, gated on the rise's own age, matches it.

## CD-seek waits

A summon module (PROT 0903..0934) seeks the drive to its voice clip on one
arm and polls the seek on a later one (`module_drive_arms` reads the pair off
the image): the seek arm's `CdlSetloc` blocks the game loop while the drive
finishes the battle selector's seek before it, and the poll arm returns busy
until the module's own seek completes, with the rest of the frame running
([the drive holds a summon's voice](../../subsystems/audio/pcm-drive.md#the-drive-holds-a-summons-voice)).
How long either takes is the drive's seek time, and that is not one number:
it varies across drives, and across emulators. The engine keeps one model
(`battle_cd_drive`, fitted to mednafen: `0.3` s plus a full-disc traverse a
second, plus two vsyncs), which holds the seek arm `23..36` frames whole and
the poll arm up to `29` ticks; the PCSX-Redux films this oracle pairs against
seek in `1..4` vsyncs. Paired strictly, the difference is scored as engine
error: on Gimard (`0x81`) the held frames put the rest of arm 2 twenty-three
ticks out of step (`.033` over the arm), and on Viguro (`0x87`) the content
that ran on through the poll leaves arm 3 sixteen ticks ahead (`.233`).

The oracle accepts any wait inside a window instead. The engine recorder
writes the module's two arms and the drive's remaining vsyncs on every tick
(`drive_seek_arm`, `drive_poll_arm`, `drive_busy`), and the pairing reads:

- **The engine's wait**: the seek-arm ticks its display-frame clock stood
  still on (the blocking seek) plus the poll-arm ticks the drive was busy.
  This is the model's prediction, realised.
- **Retail's wait**: the vsyncs its two arms ran past the engine's own passes
  there (wall vsyncs), and the same on the game clock, where a blocked frame
  counts only its step.
- **The window**: `0` (a seek the drive answers inside the arm's own pass) up
  to the engine's wait plus `max(8, wait / 2)` vsyncs
  (`cast_sequence::drive_window_margin`). A retail wait outside it is paired
  strictly.

Inside the window the wait is absorbed in three places:

1. **The seek arm** pairs on the engine's live ticks: a held frame does not
   advance the offset, as retail's blocked frame advances its game clock by
   one step only.
2. **The wait arms' extra retail frames.** Where retail's drive held longer
   than the engine's, its frames past the engine's live frames in that arm are
   counted apart (`drive hold`) and left out of the mean, not scored against
   the engine's next arm.
3. **The arms after it.** The poll's difference (engine poll hold less
   retail's game-clock wait, the report's `live shift`) is how far whatever
   ran through the wait (a fade or a rise spawned before it) stands ahead in
   the engine afterwards, while what the next arms spawn runs on their own
   clock. Each module segment past the wait is paired on whichever of the two
   clocks its scene pairs score higher on: the arm clock (shift `0`) or the
   wait-through clock (shift `-live shift`). Nothing between: a free search
   over the span fits one-tick offsets the wait has nothing to do with.

A poll that waits inside its arm's own longer countdown (Gilium's family,
`0x91..=0x95`) ends on the countdown on both sides: the measure reads retail's
wait as the engine's and absorbs nothing. Outside drive waits nothing changes,
and `--strict-drive` turns the window off. The report states the wait, the
window, whether it was absorbed, the live shift, the drive-hold count and the
strict mean, and the segment table gives each segment's shift; the driver
prints the same line. Measured on the `party_basic_attack_vs_gobu_gobu` and
harvested-strike Seru films (44 with drive arms), the mean reads `.808` against `.792` strict, Gimard `.897` against `.847`, Viguro `.786` against `.757`;
the five monster casts in the same run, with no drive arms, are unchanged.

<a id="the-drive-seek-seat"></a>

The window absorbs the wait, not what ran through it. A fade or a rise spawned
before the poll arm runs on through the engine's poll hold, so it stands as many
ticks ahead when the arm lets go, while what the next arm spawns runs on the arm's
own clock: Nova's arm 3 (`0x8B`) opens on a white fall the engine had run `18`
ticks further, and with the creature rising out of the ring on the arm clock no
single shift pairs both (`.362` on `--retail-steps --rand-track`). The driver
therefore seats the recording drive's seek time on the engine child
(`LEGAIA_SEAT_DRIVE_SEEK=2`, `CdDrive::seek_seat`): every seek of the cast drive,
the selector's and the module's own, takes two vsyncs, so the seek arm does not
block and the poll holds one pass, as PCSX-Redux's `1..4`-vsync seeks do. A
harness seat, which no play path sets; `--engine-env LEGAIA_SEAT_DRIVE_SEEK=` with
another value overrides it. Over the ten lowest Seru films of
[`film-sets/seru.txt`](../../../scripts/ci/film-sets/seru.txt):

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.874` | `.885` | `0x8B` `.875` to `.919`, `0x99` `.899` to `.927`, `0x87` `.883` to `.898` |
| `--retail-steps` | `.880` | `.890` | `0x8B` `.889` to `.929`, `0x87` `.868` to `.898`, `0x8A` `.919` to `.937` |
| `--retail-steps --rand-track` | `.926` | `.937` | `0x8B` `.889` to `.929`, `0x87` `.885` to `.916`, `0x8A` `.928` to `.946` |

On the rand seat Nova's arm 3 reads `.975`, Freed's `.995` and Viguro's `1.000`,
each the white fall now leaving on the pass retail's does; the sound channel holds
`1.000` on all ten. A recording whose drive took longer carries its own seat in the film
set: Horn's (`0x9C`) held its poll two passes, so its line passes
`LEGAIA_SEAT_DRIVE_SEEK=5`, and the wisp loop arm 3 seats then runs on retail's passes
([the Seru set](seru-set.md#the-seru-set-on-three-seats)). A per-film seat, read off the recording's poll.

<a id="the-capture-read-seat"></a>

The capture band has a poll of its own ahead of its arms. State `0x6E` waits on the
read the cast begin queued (`FUN_8003DE7C(1)`), and the engine holds it `14` vsyncs
(`World::arm_capture_read_wait`). The enemy recordings hold it `14` to `18`: one module's
casts part (Rogue Flame `15`, Rogue Wind `16`, Rogue Thunder `17`), so it is the drive's
time, not the module's size. On a step-`2` fight a vsync or two more is a pass more, and a
pass is one frame-driver `rand()`: unseated, the module enters one word behind retail's, and every arm that deals its look off the stream deals another one (Gigaton Press's rocks, Ultra Charge's rays, Element Change's colour roll). The driver seats the recording's own
count of passes that open on `0x6E` (`LEGAIA_SEAT_CAPTURE_READ`,
`CastFxState::capture_read_seat`) where the film enters the band through `0x28`. A
harness seat, which no play path sets. Over the enemy set:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9411` | `.9446` | Ultra Charge `.869` to `.994`, Element Change `.807` to `.941`, Gigaton Press `.859` to `.926`, Blade Breath `.945` to `.974`, Evil Seru Magic `.940` to `.950`; Big Wave (Slippery) `.956` to `.943` |

The cue channel holds, and the camera mean falls from `5.35` to `5.28` pixels (V-Windhash
`12.5` to `9.3`, Evil Seru Magic `3.9` to `0.9`). Big Wave falls because its fight opens on
step `3` in the engine where the recording runs `2`: seven passes of `0x6E` are
twenty-one vsyncs there, and the film's frames stand that much later
([the opening step](enemy-set.md#the-enemy-set-on-the-plain-seat-and-what-holds-it)).

A monster cast reached through the state's pad drive stages the clip the drive's
replay picked, and the picker stores its clip bytes under draws the replay does not
share. The seed therefore carries the capture's queue for a monster cast (`q` on
`LEGAIA_BATTLE_DRIVE`), and the drive holds `+0x1E0` and the Spirit band's `+0x1E7` on
it until the clip stages: `battle_balden_orb_v2_hyper_heal_mid_cast`'s Orb plays clip
`9` as retail's does, where the walk's last tag-`0x23` entry `0x0A` held the Spirit band
twice as long (`.818` to `.943`). A harness seat.

## Waits the engine does not run

The capture band's two CD polls are the exception: the engine holds them
([below](#the-capture-bands-reads)). Three waits in a summon band are CD reads, which the engine's resident
streams answer at once, so their segments part on length without any engine
error. The pairing keys each segment on its own, so they do not shift the
rest of the cast's pairs; they do move the band's flash against the module's
arms. Measured on the `party_basic_attack_vs_gobu_gobu` casts (Horn, Jedo,
Freed), each a frame-step-`2` run:

| Wait | What it polls | Retail | Engine |
|---|---|---|---|
| `0x32` | `FUN_8003DE7C(1)`: with `0x8007B8C2` set, the pending-read word `gp+0x988` and the CD sync `FUN_8003F2B8(1)` (`0x8003DF70..0x8003DFFC`), the read the cast trigger started in `0x29` | `16` vsyncs, ending about `38` after `0x29` begins | one pass |
| the side-band arm (below) | `ctx[+0x276]`: the applier `FUN_801F12D0` requests and consumes one `0x10800`-byte slot per stage pair, from the `1` state `0x32` stores | `28` to `30` vsyncs a request, `1` or `2` a consume; four slots for Horn and Jedo (the stage drops at `8`), three for Freed (at `6`) | the byte is up for a modelled read time ([below](#the-side-band-reads-seek)) |
| a stream-poll arm | `FUN_8003F2B8(1)`, the creature's own read | a few vsyncs | one pass, except a summon module's drive poll, which the engine holds ([CD-seek waits](#cd-seek-waits)) |

The read-span words themselves (`xaspan`, `cdbusy`, `cdmode`, `cdread`) hold
still through the whole band in these casts, so the `0x32` wait is the
pending read, not a voice clip's span.

Every summon module `0903..=0934` polls `ctx[+0x276]` once, on one arm
([cast-module.md](../../subsystems/cast-module/notes-summon-holds.md#the-side-band-poll-arm)), so
in retail that arm holds while the applier runs on past the band head.
Horn's arm 2 ends on the pass the byte drops. Jedo's band flash-out reads
about `25` vsyncs younger in the engine at the same arm, which is most of
that cast's low score in arms 2 to 4.

<a id="the-side-band-reads-seek"></a>

The byte's length is the drive's. The engine holds it `30` vsyncs a slot
(`SIDEBAND_SLOT_READ_VSYNCS`) plus seven for the seek into the first
`summon.dat` slot, fitted on mednafen's drive against where the stage drops
in the module's arm 1 (`SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`). PCSX-Redux's drive reads no such seek:
on every film of the lone-caster Seru set the stage drops `90` vsyncs after
`0x32`'s store for a three-slot base and `120` for a four-slot one. The
driver therefore seats the recording drive's seek on the engine child
(`LEGAIA_SEAT_SIDEBAND_SEEK=0`, `CastFxState::sideband_first_seek_seat`), a
harness seat that no play path sets. It matters where the byte outlasts the
band head, the four-slot bases `0x9A..=0xA0`: Ozma's arm 2 let go late by
the modelled seek, so the band's fall to black stood that much further on through
arm 3, which reads `.969` without the seat and `.999` with it.

### A fight that opens on an ambush

`LEGAIA_BATTLE_MONSTER_CAST`'s `p` stands each listed slot on its ground at the first prompt.
A fight that opens on an ambush reaches the cast in that round's own order, ahead of any
prompt, so the turn arming stands the slots there as well (`World::stand_on_forced_ground`).
Without it Lapis Wave's rings and columns stand on seats the fight never held.

### The capture band's reads

State `0x6E` polls `FUN_8003DE7C(1)` (`0x801E4F08`) for the read `0x28` queued, then
`FUN_8003EAE4(0, clip)` (`0x801E4F40`, `CdlSetloc` + `CdlSeekL`) parks the drive on the acting
monster's voice file, `clip` the byte `0x800787AF[DAT_8007BD09[seat]]`
(`0x801E4F18..0x801E4F3C`), and `0x6F` polls that seek through `FUN_8003F2B8(1)`. The
PCSX-Redux recordings of the harvest-state casts hold the two states `14..=17` and `4..=6`
vsyncs, whichever module or fight: that drive answers a seek of any length in a few vsyncs.
Neither poll idles: each `0x6E` pass walks the case-6 framing and each `0x6F` pass pulls
`ctx[+0x6D0]` in by `step * 16`, so an arm-0 tween opened two ticks in stands on another pose
for its whole length (Spore Gas read yaw `1991` where retail held `1121`) and every shot built
on `ctx[+0x6D0]` lands at another depth. The engine holds `0x6E` `14` ticks
(`World::arm_capture_read_wait`; a film seats its recording's own passes, `LEGAIA_SEAT_CAPTURE_READ`),
and the walk then matches retail to the unit through it.

`0x6F` takes the modelled drive's seek from the module's head to the voice file
([`battle_cd_drive::capture_seek_vsyncs`](../../subsystems/audio/pcm-drive.md#the-capture-bands-seek)),
the law the summon band's seeks take: `33` vsyncs for Glare's `XA23`, `32` for Evil Seru
Magic's `XA22`. A capture child (a film, the retail comparison's image child, the real-PCM cast channel's) keeps
PCSX-Redux's `4` (`CastFxState::capture_seek_recorded`), the hold the films' recordings measure and
the corpus's seeds stand on.
