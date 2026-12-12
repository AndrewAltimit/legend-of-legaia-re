# Cast-sequence oracle: the rand stream

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the cast-begin seat, an arts film's sparks, a recording that opens inside an arm and `--rand-callers`.

Retail draws every `rand()` (BIOS `A(2Fh)`, `jal 0x80056798`) from one seed
word, `0x80009010`: `seed = seed * 0x41C64E6D + 0x3039`, the draw
`(seed >> 16) & 0x7FFF`. The engine's world stream is the same generator,
but it reaches a cast's arms after another number of draws, so an arm whose
look is its draws plays another pattern. PROT 0962 `0xA4` arm 3 picks each
of its sixteen falling rocks by `rand() % 4`: on the engine's own stream
Gigaton Press scores its arm-4 segment below the run without rocks.

The probe logs the seed word on every vsync. `--rand-at <st7>:<phase>` takes
the word retail held on its last vsync under that key and has the engine
child set its world stream to it before every tick it opens under the same
key (`engine-capture::cast_rand`), so the pass that leaves the key draws as
retail's did. Every pass under the key starts from that word, so on a key that holds
several passes (a magic band's `0x2B`) only the last draws as retail's: a
hit on an earlier pass rolls off a word retail reached after it. In a `koru_strip_forced` capture the word on arm 3's last vsync
makes one draw and then the sixteen picks a RAM read of the rocks holds; the
engine, seeded there, makes the same draws. Measured on that capture, the
arm-4 segment scores `.770` with the option and `.649` without.

The rest of that film is the same stream. `koru_pre_gigaton_press` reads `.853`,
`.914` on `--rand-track` (phase 4 `.777` to `.889`), and `.913` seated only on the
word retail's phase 3 ended on (`--rand-at 0x70:3`): from there phase 4's `51`-draw
burst comes in retail's order draw for draw, retail spreading it over more passes, and
the light column reaches the floor's red ring on retail's pass. Seeded at the cast's
begin it parts again (`.847`): the engine's `0x6E` runs one pass fewer and so one
frame-driver draw short (`7` against `8`), which is the
[frame span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)'s.

Seeded at the cast's begin (`--rand-at 0x28:0`), the stream is also a probe of
the engine's frame pacing: the battle frame driver draws once a pass
(`FUN_80046A20`), so the first word the engine reaches early or late names the
pass where its frames part from retail's. On the lone-caster
`party_basic_attack_vs_gobu_gobu` films that is how the summon close-up's
step drop and the ring's one-pass lag were found
([the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds));
with both in, the draws hold word for word through `0x34` and part at the
module's CD-seek hold.

## An arts film's sparks

The party arts films deal their hit words (`--strike-deal`) over the state's own word at
the gate, and an art's effect-pool children take their spawn points from `rand()`. Thunder Punch
(`garmel_gala_thunder_punch_open`) spawns `241` children in state `0x20` on both sides,
on the same frames and with the same lifetimes, and their spawn points spread the same way
(retail x `-60 ± 207`, y `-260 ± 146`, z `61 ± 377`; the port `-52 ± 199`, `-250 ± 148`,
`48 ± 372`), but no one child stands where retail's does. The lightning its worst frames
part on is that stream, not a placement rule: a harness seat (`--rand-track` reads only a
module band's words). Grade `capture`.

The gate's word does not reach them. Seated at the gate on top of the hit words, the arts
and strike sets move by at most `.0001` but on two films (Thunder Punch `.9162` to `.9130`,
Tornado Flame `.9455` to `.9471`), every cue score unchanged: each hit re-seats the stream,
the strings draw little between the gate and the first hit, and the children past the last
hit draw on the words the engine's own frames reach. Seating those needs the per-frame track
through the strike band (`0x1E..=0x20`), which `RetailRandTrack` keys only inside the module
bands.

## The cast-begin seat

A spell film (`--spell`, not `--physical`) seats the stream by default: the driver
takes the key of retail's row on the cast's begin (`done.txt`'s `cast` vsync, the key
the engine recording opens on) and passes retail's word there as `--rand-at` would
(`LEGAIA_CAST_RAND_SEED`). The replay reaches the cast through rounds of its own, so
without it the stream enters the cast on another word and a module that draws its
look, Earthquake's rocks or a ray fan, plays another pattern every time.
`--no-cast-rand` leaves the replay's stream, and `--rand-at` / `--rand-track`
replace the seat. A `--physical` film takes the state's own word at its gate
(`LEGAIA_FILM_RAND`), a dealt strike too, whose hit words then re-seat the stream on
each hit, and a `--rand-track` film too: the track leaves out the key the recording
opens on, and the gate's own pass draws there. Death Game deals its four cards on that
pass (arm 0, `DeathGame::deal`); dealt off the replay's stream, the dead card stood
second where retail's stands fourth and the module ran out to another verdict
(`--retail-steps` `.926`, `.996` seated). A harness seat.

The key counts the module phase only inside the module bands (`0x35`, `0x36`,
`0x70`), as the step and rand tracks key a frame. Retail's `ctx[+0x279]` keeps the
last module's phase through the next action's begin (`255`, or the arm a prior cast
left it on: Guilty Cross's `0x28` reads `7`), where a replay seated from the state
reads `0`, so a key matched on the phase never fired on those films and they ran the
replay's own stream from the cast's begin (`engine-capture::cast_rand`).

On the enemy cast set, of the films measured both ways none falls: Rock Lizard's
Earthquake `.786` to `.950` (its rocks now fall on retail's draws), Jewel Beam
`.933` to `.941`, Vacuum Slicer `.980` to `.986`; over the Seru set from `.9279` to `.9303` plain and
`.9407` to `.9572` on `--retail-steps`, every cue score unchanged at `1.000`
(Odd Dimension `.860` to `.984`, Iota `.875` to `.987`, Ozma `.773` to `.881` on
the steps; `sA0` `.771` to `.843` plain).

The films that fell did so by a draw or two, and the seat was not their cause. Counted
from the seated word, `s85`'s draws matched retail's through `0x32` and stood one
ahead from `0x33` on: retail's summon invoke ran `7` passes there and the engine's
`8`. That state waits on the read of the cast's own module, and its length follows the
module's: `14` vsyncs for the nine modules of four sectors or fewer, `16` for the rest
([state `0x32`](../../subsystems/battle-action.md#state-0x32---summon---invoke)), which the port reads off the module image. The lone-caster films also part at the module's CD-seek hold unless the band's opening arms are priced on their own (`s85`'s arm 3 draws `117` in retail, `101` priced off the ordinary frame)
([the band's pass count](seru-set.md#the-bands-pass-count)).

`--rand-track` seats the summon flash `0x34` too, on phase `0`. The pass that leaves
the flash opens in it and runs the module's arm 0 in the same pass, and a verdict
module draws its roll there: Aluru's `rand() % (0x11 - level) < 8` (PROT 0916, two
draws on retail's frame, the frame driver's discard and the roll). A track that began
at `0x35` left that one draw on the engine's own stream, so `s8E` took the damage path
(arms `0x12` to `0x14`, the defeat cue and two knockdown cues) where retail's roll took
the kill path (`0x11`, `0x13`, `0xFF`): cue `.286`. The flash runs its sixty passes on
both sides, so its ordinals pair, and seated `s8E` reads cue `1.000` and image `.835`
to `.942`. A harness seat.

Unseeded, the logged words still count draws: the LCG steps between one vsync's
word and the next are the draws made in between, on either side. Counted per key
on the lone-caster films, Odd Dimension (`0x93`, PROT 0921) and Ozma (`0xA0`, PROT
0934) part in two ways once the module's CD-seek hold is past:

| Cast | Key | Retail draws / vsyncs | Engine draws / ticks |
|---|---|---|---|
| `0x93` | arm 1 (the seek) | `1` / `1` | `6` / `31` |
| `0x93` | arms 5..8 | `724` / `773` | `724` / `724` |
| `0x93` | arm 9 | `81` / `166` | `36` / `132` |
| `0xA0` | arm 16 | `5820` / `240` | `60` / `240` |
| `0xA0` | arm 18 | `14095` / `508` | `1918` / `512` |

Odd Dimension's arm 9 runs about one pass every two vsyncs in retail and one
every four in the engine (its frame-step row). The two Ozma rows are the
jittered rings' draw words, which the engine deals
([effect VM](../../subsystems/effect-vm.md)): arms 16 and 18 read `5724` and
`14095` on the engine's side.

Counted per frame instead of per arm, the same subtraction reads one pass's
draws, which is how Ozma's arms 5..9 were closed: a retail frame there reads
`111`, `123`, `167` then `187` words as the camera pulls in, the frame driver's
one, the eight streak ribbons' and the rumble's two, with a volley's `16..64`
on top every eighth frame. The engine's frames read the same numbers once the
ribbon draws on the world stream, and under `--rand-track` its bolts are
retail's bolt for bolt. So are its volleys: the part that calls the stager
(`0x801F9F10`, a `0x5F` wait then one call every `0x1F`) drains its wait by
`8 * step` a frame and re-enters its program below zero
(`0x80021E40..0x80021E4C`, `0x80022B9C`). Retail's seat frame runs step `2` (the
part's `+0xB6` channel gains `40` there and `80` a frame after), the ring's
step before arm 5's clamped frames, and the engine ran it on the arm's `4`, so
every volley landed a frame early, on another frame's words. With an arm's step
opening on its second pass ([the frame step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left))
the volleys fall on frames `24`, `32`, `40`, `48`, `56` and `64` of arm 5 on both
sides, and the per-frame draw counts agree for its first seventy frames.

A cast whose outcome is a roll parts on the deal the same way, and the sound
channel shows it first. `battle_korb2_mage_void_accessories_mid_cast` scores a
cue score of `0.000` on the engine's own stream: retail's arm 3 rolled "Nothing
happened.", the engine's stripped the accessory and played the victim's knockdown
and its three cues. With `--rand-at 0x70:3` both sides miss, the cues score
`1.000` and the frames `.773` against `.756`.

Aluru's `0x8E` film in [`seru.txt`](../../../scripts/ci/film-sets/seru.txt) needs a
seat of the same kind. Its kill verdict is the second draw of the pass that leaves `0x34`, after the
frame driver's (two LCG steps between retail's last `0x34` word and its first `0x35`
one, two on the engine's side too), and retail's `21457 % 15` killed where the engine's
own stream rolled the damage path, whose four hit cues retail never played: cues `.286`.
Seated with `--rand-at 0x34:0` (or `--rand-track`, which seats from `0x34` and is what
the film set carries) both sides kill, the cues score `1.000` and the film
`.835` to `.864` plain (`.819` to `.849` on retail's steps), the Done band `.489` to
`.935` and arm 11's ray fans `.531` to `.597`. A harness seat.

A `--rand-at` word deals one pass. An arm that draws on every pass outruns it: PROT
0935's Earthquake bursts a rock pair a frame off `rand()`, and retail's other passes
draw tens of times a frame where the engine draws a few, so from the second pair on the
rocks fall on the engine's own stream. `--rand-track` holds every pass instead. The driver
writes `retail-rand.txt`, one `state phase word` line per retail frame inside a module
band, the word the frame's last row holds, keyed as the step track keys a frame. The
engine child (`RetailRandTrack`) seats the word for the pass that opens under the same
key, ahead of the frame driver's discarded draw, counting each key's passes from the
band's entry. The key the recording opens on is left out, because the capture's instant
falls inside it. Measured with it:

| Film | Own stream | `--rand-track` |
|---|---|---|
| `battle_jagaroom_van_saryu_earthquake_mid_cast` | `.808` | `.943` |
| `battle_map03_scale_lizard_earthquake_mid_cast` | `.748` | `.910` |
| `battle_taiku_puera_death_game_mid_cast` | `.806` (cues `.800`) | `.839` (cues `.970`) |
| `battle_korb2_mage_void_accessories_mid_cast` | `.823` (cues `0`) | `.841` (cues `1.000`) |
| `battle_retockin_evil_shadow_fatal_decision_mid_cast` | `.841` | `.830` |

Death Game deals its four cards in arm 0 (`0x801FA288`), after the library's states
were saved, so neither `--rand-at` nor the track reaches the deal: both states' tables
still read zero. `LEGAIA_SEAT_DEATH_GAME_DEAL=a,b,c,d` (through `--engine-env`) lands the
engine's deal on a table read off a retail RAM image (`LEGAIA_RAM_AT` in arm 2); the
retail-compare seed derives the same seat for a state past arm 0. A harness seat.

A draw whose count is a projection couples the camera to the stream. The streak ribbon
`FUN_801E1D98` draws seven words for its bottom segment and four for each segment it
chains up the screen, so its count is where its anchor projects under the GTE view the
pass inherits. A `--ribbon-trace` recording of `battle_jouind_gilium_lv3_thunder_storm_mid_cast`
held each call's seed, anchor and corners against the engine's: the anchors stood three
ring words short, the heights were another modulus's, and the hit rolled ahead of the
scatter ([Thunder Storm](../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm)). With
those three ported the seeds agree call for call, and `--retail-steps --rand-track`
deals retail's damage on both recordings. On `--retail-steps` alone the stream enters
the cast on the engine's own words, so the numbers there are a deal, not a defect.

It does not help every film. A draw that replays the words on another input parts with
the words right: the streak ribbons drew other bolts on retail's seeds while the hosts
re-ran each call on the drawn camera, until they drew the packets the dealing call built
([PROT 0909](../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)). The words are retail's frame
ends, so an engine pass that draws in another order than retail's inside the frame still parts: Fatal Decision gains
five extra cues. Read it as a harness seat that takes the stream out, not as a score.

Nor does it seat a roll on a pass the engine does not run. Water Crystals' hit
(`FUN_801DD4B0(0xC0)` at `0x801F7318`) on `battle_jou_freed_v3_water_crystals_mid_cast`
lands on the pass arm 3's `scalar << 7` countdown opens. On its own steps the engine's
wait runs a pass short of retail's: one of retail's frames there runs on step `3` (`131`
game frames against `128`), so retail's hit takes that pass's discarded draw first and the
wrapper's four draws after it, and the bonus draw `rand() % 49` that sets a
Spirit-guarded victim's damage reads `35` (`113`) where the engine, a pass earlier, reads
the frame's first four (`103` on its own stream). The wrapper's draws and arithmetic
reproduce retail's `113` from the recorded word. Seated on the recording's steps
([keyed on the state a pass opens on](camera.md#a-frames-step-belongs-to-its-own-pass)) the engine
runs the step-`3` pass where retail's does, arm 3 runs `131` game frames, and with
`--rand-track` the hit reads `113`. Grade `disassembly` + `capture`.

## A recording that opens inside an arm

A harvested `*_mid_cast` state is saved inside the frame whose module tick leaves the arm
before the one the recording opens on: its RAM still reads that phase (`ctx[+0x279] = 0` on
the Lapis Wave, Glare, Paralyzing Wave and Dark Typhoon states) and holds none of the opening
arm's parts, while the recording's first row already reads arm 1 and its emitter. So the
recording's first row is not where the arm began on the game clock, and pairing the opening
segment from its first row stood every frame of it one frame off. Counted in frames from the
emitter's seat, Lapis Wave's rings are born on the same frame on both sides (the eighth) and
both reach arm 2 fifty-six frames after the first ring, yet the pairing held the engine's rings
`8` units of radius ahead through the whole arm, and the thin rings read `.71`. A recording that
opens inside a capture-band arm now pairs that segment back from its end, which both sides reach
on the same frame (`opens_in_band` in `cast_sequence::compare_with`). A harness seat: over the
107 enemy films the mean moves `.9503` to `.9568`, no film falls and no cue moves; Chaos Breath
`.712` to `.935`, Ogre's Power Charge `.893` to `.978`, Scythe Wind `.876` to `.955`, Paralyzing
Wave `.917` to `.992`, Lapis Wave `.923` to `.997` (arm 1 `.714` to `.998`), Glare `.903` to
`.958`.

The rule stops at the capture band. Seventeen plain-path films open in the magic band's state
`0x2B`; pairing that segment from its end lifts Aluru Cannon `.845` to `.954` but lowers Grand
Claw `.964` to `.953` and Thunder Burst `.984` to `.970`, so whether a `0x2B` opening is cut
short needs a reading of its own before the pairing takes it.

A frame's HP readout is not a damage reading: the bar counts down, and Rogue Thunder's films
showed Noa a few points apart from retail mid-count. A `--wrapper-trace` recording of
`rugi_rogue_pre_rogue_thunder` lands `818`, `833` and `723` on the three guarding seats
(`pre` minus `def`, halved by the guard), and the engine on the rand track ends on the same
`855`, `727` and `1079`. The older recording the film set pointed at ends Noa `20` lower: two
recordings of one cast deal apart, and the fresh one is the measurement. The film set names
it (`--retail-from`), and the film reads `.845` against it with every cue matched, where the
older recording read `.853`.

<a id="rand-callers"></a>

## Who drew each word: `--rand-callers`

A rand track holds a pass on retail's word; it does not say which consumer took it. A
`--rand-callers` film records both sides' draws: retail's breakpoint on the `rand()`
thunk `FUN_80056798` writes each draw's `ra` and the seed word `0x80009010` it steps
from (`retail/randcall.csv`), and the engine writes each `World::next_rng` draw's call
site (`#[track_caller]`) and each batch dealer's run (`engine-randcall.csv`,
`LEGAIA_DIAG_RAND_CALLERS`). Matched by seed word, two streams that agree word for word
can still hand the words to other consumers, which a per-pass count cannot see: on
Thunder Break the two streams held every word alike while the engine's frame driver
took the word retail's ribbon took, a pass's burning puffs one short in the engine. The
test is the frame driver's draw (`ra` `0x80046D34`, `frame_clock.rs` in the engine):
where the two sides' frame-driver words agree, every pass opens on retail's word.
Tail Fire, Thunder Break, Hyper Heal, Rolling Flare and Hells Rat's Steal agree on every
frame-driver word on `--retail-steps` with the seats above; what is left in their films
is not the stream.

<a id="a-save-on-a-frame-boundary"></a>

### A save on a frame boundary

The opening pass's push presumes the save stands inside its
frame: the pass has run, the frame end has not, and the engine's gate pass is that frame. A
recording whose camera holds its first row's pose a whole step (`left >= step` in
`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`) says otherwise: the pose was computed behind the save, so the
save's frame had not run its pass and the engine's gate pass is the frame before it, whose push
the state's ring already holds as its newest entry. `battle_garmel_zenoir_fire_claw_mid_cast`
prices its gate pass `420` beside the ring's newest `422`, its next `457` beside the recording's
first frame's `458`, and every pass after it within `3` of the frame one on. Pushed on top, the
gate pass sat in the ring twice and every seeded entry aged out a pass ahead of retail's: Fire
Claw's step fell `3` to `2` after seven passes where retail's ran eight, and each step-`2` pass
from there drew the frame retail drew a pass later. The driver hands such a film the ring with
its cursor a push back (`ring_without_gate_pass`), so the engine's push lands on the entry it
repeats. Thunder Burst reads `.991` against `.944` and Thunder Blast `.973` against `.966` on the
default pricing; no film of the enemy sample falls. The plain run's step agreement
(`film-step-model.py --plain`) reads `cam.csv`'s step on the push row, which trails a step change
by a row: a pass it lists as off retail's step at a `2`-to-`3` change ran retail's length, and the
film's own pass lengths (the push rows' tick deltas) are what to hold against the recording.
Grade `capture`.
