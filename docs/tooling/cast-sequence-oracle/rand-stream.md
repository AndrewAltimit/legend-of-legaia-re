# Cast-sequence oracle: the rand stream

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the cast-begin seat, an arts film's sparks, a recording that opens inside an arm and `--rand-callers`.

Retail draws every `rand()` (BIOS `A(2Fh)`, `jal 0x80056798`) from one seed word, `0x80009010`:
`seed = seed * 0x41C64E6D + 0x3039`, the draw `(seed >> 16) & 0x7FFF`. The engine's world stream is
the same generator, but it reaches a cast's arms after another number of draws, so an arm whose
look is its draws plays another pattern (PROT 0962 `0xA4` arm 3 picks each of its sixteen falling
rocks by `rand() % 4`).

The probe logs the seed word on every vsync. `--rand-at <st7>:<phase>` takes the word retail held on
its last vsync under that key and has the engine child set its world stream to it before every tick
it opens under the same key (`engine-capture::cast_rand`), so the pass that leaves the key draws as
retail's did. Every pass under the key starts from that word, so on a key that holds several passes
(a magic band's `0x2B`) only the last draws as retail's. On `koru_pre_gigaton_press`, seated on the
word retail's phase 3 ended on (`--rand-at 0x70:3`), phase 4's `51`-draw burst comes in retail's
order draw for draw and the light column reaches the floor's red ring on retail's pass.

Seeded at the cast's begin (`--rand-at 0x28:0`), the stream is also a probe of the engine's frame
pacing: the battle frame driver draws once a pass (`FUN_80046A20`), so the first word the engine
reaches early or late names the pass where its frames part from retail's (the summon close-up's step
drop and the ring's one-pass lag read this way,
[the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds)).

## An arts film's sparks

The party arts films deal their hit words (`--strike-deal`) over the state's own word at the gate,
and an art's effect-pool children take their spawn points from `rand()`. Thunder Punch
(`garmel_gala_thunder_punch_open`) spawns `241` children in state `0x20` on both sides, on the same
frames and with the same lifetimes, and their spawn points spread the same way (retail x
`-60 ± 207`, y `-260 ± 146`, z `61 ± 377`; the port `-52 ± 199`, `-250 ± 148`, `48 ± 372`), but no one
child stands where retail's does. The lightning its worst frames part on is that stream, not a
placement rule. Grade `capture`.

The gate's word does not reach them: each hit re-seats the stream, the strings draw little between
the gate and the first hit, and the children past the last hit draw on the words the engine's own
frames reach. Seating those needs the per-frame track through the strike band (`0x1E..=0x20`), which
`RetailRandTrack` keys only inside the module bands.

## The cast-begin seat

A spell film (`--spell`, not `--physical`) seats the stream by default: the driver takes the key of
retail's row on the cast's begin (`done.txt`'s `cast` vsync, the key the engine recording opens on)
and passes retail's word there as `--rand-at` would (`LEGAIA_CAST_RAND_SEED`). The replay reaches the
cast through rounds of its own, so without it the stream enters the cast on another word and a module
that draws its look, Earthquake's rocks or a ray fan, plays another pattern every time.
`--no-cast-rand` leaves the replay's stream, and `--rand-at` / `--rand-track` replace the seat.

A `--physical` film takes the state's own word at its gate (`LEGAIA_FILM_RAND`), a dealt strike too,
whose hit words then re-seat the stream on each hit, and a `--rand-track` film too: the track leaves
out the key the recording opens on, and the gate's own pass draws there. Death Game deals its four
cards on that pass (arm 0, `DeathGame::deal`). A harness seat.

The key counts the module phase only inside the module bands (`0x35`, `0x36`, `0x70`), as the step
and rand tracks key a frame. Retail's `ctx[+0x279]` keeps the last module's phase through the next
action's begin (`255`, or the arm a prior cast left it on: Guilty Cross's `0x28` reads `7`), where a
replay seated from the state reads `0`, so a key matched on the phase outside the bands would never
fire.

Two pass counts decide where a seated stream parts again. The summon invoke `0x32` waits on the read
of the cast's own module, and its length follows the module's: `14` vsyncs for the nine modules of
four sectors or fewer, `16` for the rest
([state `0x32`](../../subsystems/battle-action/states-attack-magic.md#state-0x32---summon---invoke)), which the port reads
off the module image. And the band's opening arms must be priced on their own (`s85`'s arm 3 draws
`117` in retail, `101` priced off the ordinary frame,
[the band's pass count](seru-set.md#the-bands-pass-count)).

`--rand-track` seats the summon flash `0x34` too, on phase `0`. The pass that leaves the flash opens
in it and runs the module's arm 0 in the same pass, and a verdict module draws its roll there:
Aluru's `rand() % (0x11 - level) < 8` (PROT 0916, two draws on retail's frame, the frame driver's
discard and the roll). The flash runs its sixty passes on both sides, so its ordinals pair. Aluru's
`0x8E` film in [`seru.txt`](../../../scripts/ci/film-sets/seru.txt) carries `--rand-track` for this:
retail's `21457 % 15` kills where the engine's own stream rolls the damage path, whose hit cues
retail never plays. A harness seat.

Unseeded, the logged words still count draws: the LCG steps between one vsync's word and the next
are the draws made in between, on either side. Counted per frame, the subtraction reads one pass's
draws. Ozma's arms 5..9 read `111`, `123`, `167` then `187` words a retail frame as the camera pulls
in (the frame driver's one, the eight streak ribbons' and the rumble's two), with a volley's
`16..64` on top every eighth frame. The part that calls the stager (`0x801F9F10`, a `0x5F` wait then
one call every `0x1F`) drains its wait by `8 * step` a frame and re-enters its program below zero
(`0x80021E40..0x80021E4C`, `0x80022B9C`); retail's seat frame runs step `2` (the part's `+0xB6`
channel gains `40` there and `80` a frame after), the ring's step before arm 5's clamped frames. With
an arm's step opening on its second pass
([the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left))
the volleys fall on frames `24`, `32`, `40`, `48`, `56` and `64` of arm 5 on both sides. Arms 16 and
18's draw words (`5820` and `14095` in retail) are the jittered rings', which the engine deals
([effect VM](../../subsystems/effect-vm.md)).

A cast whose outcome is a roll parts on the deal, and the sound channel shows it first:
`battle_korb2_mage_void_accessories_mid_cast`'s arm 3 rolls "Nothing happened." in retail, where the
engine's own stream strips the accessory and plays the victim's knockdown; with `--rand-at 0x70:3`
both sides miss.

A `--rand-at` word deals one pass. An arm that draws on every pass outruns it (PROT 0935's
Earthquake bursts a rock pair a frame off `rand()`). `--rand-track` holds every pass instead: the
driver writes `retail-rand.txt`, one `state phase word` line per retail frame inside a module band,
the word the frame's last row holds, keyed as the step track keys a frame. The engine child
(`RetailRandTrack`) seats the word for the pass that opens under the same key, ahead of the frame
driver's discarded draw, counting each key's passes from the band's entry. The key the recording
opens on is left out, because the capture's instant falls inside it.

Death Game deals its four cards in arm 0 (`0x801FA288`), after the library's states were saved, so
neither `--rand-at` nor the track reaches the deal: both states' tables still read zero.
`LEGAIA_SEAT_DEATH_GAME_DEAL=a,b,c,d` (through `--engine-env`) lands the engine's deal on a table read
off a retail RAM image (`LEGAIA_RAM_AT` in arm 2); the retail-compare seed derives the same seat for a
state past arm 0. A harness seat.

A draw whose count is a projection couples the camera to the stream. The streak ribbon `FUN_801E1D98`
draws seven words for its bottom segment and four for each segment it chains up the screen, so its
count is where its anchor projects under the GTE view the pass inherits. A `--ribbon-trace` recording
of `battle_jouind_gilium_lv3_thunder_storm_mid_cast` holds each call's seed, anchor and corners
against the engine's ([Thunder Storm](../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm));
the seeds agree call for call, and `--retail-steps --rand-track` deals retail's damage on both
recordings. On `--retail-steps` alone the stream enters the cast on the engine's own words, so the
numbers there are a deal, not a defect.

The track does not help every film. A draw that replays the words on another input parts with the
words right (the streak ribbons draw the packets the dealing call built,
[PROT 0909](../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)). The words are retail's
frame ends, so an engine pass that draws in another order inside the frame still parts (Fatal
Decision gains extra cues). Read it as a harness seat that takes the stream out, not as a score.

Nor does it seat a roll on a pass the engine does not run. Water Crystals' hit
(`FUN_801DD4B0(0xC0)` at `0x801F7318`) on `battle_jou_freed_v3_water_crystals_mid_cast` lands on the
pass arm 3's `scalar << 7` countdown opens. One of retail's frames there runs on step `3` (`131` game
frames against `128`), so retail's hit takes that pass's discarded draw first and the wrapper's four
draws after it, and the bonus draw `rand() % 49` that sets a Spirit-guarded victim's damage reads `35`
(`113`). The wrapper's draws and arithmetic reproduce retail's `113` from the recorded word. Seated on
the recording's steps
([keyed on the state a pass opens on](camera.md#a-frames-step-belongs-to-its-own-pass)) the engine runs
the step-`3` pass where retail's does, and with `--rand-track` the hit reads `113`. Grade
`disassembly` + `capture`.

<a id="a-recording-that-opens-inside-an-arm"></a>

## Recordings that start inside an arm

A harvested `*_mid_cast` state is saved inside the frame whose module tick leaves the arm before the
one the recording opens on: its RAM still reads that phase (`ctx[+0x279] = 0` on the Lapis Wave,
Glare, Paralyzing Wave and Dark Typhoon states) and holds none of the opening arm's parts, while the
recording's first row already reads arm 1 and its emitter. So the recording's first row is not where
the arm began on the game clock: counted in frames from the emitter's seat, Lapis Wave's rings are
born on the same frame on both sides (the eighth) and both reach arm 2 fifty-six frames after the
first ring. A recording that opens inside a capture-band arm pairs that segment back from its end,
which both sides reach on the same frame (`opens_in_band` in `cast_sequence::compare_with`). A harness
seat.

The rule stops at the capture band. For the plain-path films that open in the magic band's state
`0x2B`, pairing from the end lifts some films and lowers others (Aluru Cannon against Grand Claw and
Thunder Burst), so whether a `0x2B` opening is cut short needs a reading of its own.

A frame's HP readout is not a damage reading: the bar counts down mid-frame. A `--wrapper-trace`
recording of `rugi_rogue_pre_rogue_thunder` lands `818`, `833` and `723` on the three guarding seats
(`pre` minus `def`, halved by the guard), and the engine on the rand track ends on the same HP. Two
recordings of one cast deal apart, so the film set names the fresh one (`--retail-from`).

<a id="rand-callers"></a>

<a id="who-drew-each-word---rand-callers"></a>

## Callers of `rand()`: `--rand-callers`

A rand track holds a pass on retail's word; it does not say which consumer took it. A
`--rand-callers` film records both sides' draws: retail's breakpoint on the `rand()` thunk
`FUN_80056798` writes each draw's `ra` and the seed word `0x80009010` it steps from
(`retail/randcall.csv`), and the engine writes each `World::next_rng` draw's call site
(`#[track_caller]`) and each batch dealer's run (`engine-randcall.csv`, `LEGAIA_DIAG_RAND_CALLERS`).
Matched by seed word, two streams that agree word for word can still hand the words to other
consumers, which a per-pass count cannot see (on Thunder Break the engine's frame driver could take
the word retail's ribbon took, a pass's burning puffs one short). The test is the frame driver's draw
(`ra` `0x80046D34`, `frame_clock.rs` in the engine): where the two sides' frame-driver words agree,
every pass opens on retail's word.

<a id="a-save-on-a-frame-boundary"></a>

### A save on a frame boundary

The opening pass's push presumes the save stands inside its frame: the pass has run, the frame end
has not, and the engine's gate pass is that frame. A recording whose camera holds its first row's pose
a whole step (`left >= step` in `LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`) says otherwise: the pose was
computed behind the save, so the save's frame had not run its pass and the engine's gate pass is the
frame before it, whose push the state's ring already holds as its newest entry
(`battle_garmel_zenoir_fire_claw_mid_cast` prices its gate pass `420` beside the ring's newest `422`).
Pushed on top, the gate pass would sit in the ring twice and every seeded entry age out a pass ahead of
retail's. The driver hands such a film the ring with its cursor a push back
(`ring_without_gate_pass`), so the engine's push lands on the entry it repeats.

The plain run's step agreement (`film-step-model.py --plain`) reads `cam.csv`'s step on the push row,
which trails a step change by a row: a pass it lists as off retail's step at a `2`-to-`3` change ran
retail's length, and the film's own pass lengths (the push rows' tick deltas) are what to hold against
the recording. Grade `capture`.
