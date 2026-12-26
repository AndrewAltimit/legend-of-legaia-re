# Cast-sequence oracle: the random stream

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how the driver puts the engine's
random stream on retail's words, and how to use the logged words to compare the two sides. The
seats on this page (words that the driver writes to the engine) belong to the harness; play never
sets one.

Retail draws every `rand()` (BIOS `A(2Fh)`, `jal 0x80056798`) from one seed word, `0x80009010`:
`seed = seed * 0x41C64E6D + 0x3039`, and the draw is `(seed >> 16) & 0x7FFF`. The engine's world
stream uses the same generator, but it reaches a cast after another number of draws. An arm
that uses random numbers for its picture then shows a different pattern (PROT 0962 `0xA4` arm 3 picks each of its
sixteen falling rocks by `rand() % 4`).

| Option | What it sets | When |
|---|---|---|
| (default on a spell film) | retail's word at the cast's begin | [once](#the-cast-begin-seat) |
| `--no-cast-rand` | nothing; the replay keeps its own stream | - |
| `--rand-at <st7>:<phase>` | retail's word under one key | [every pass under the key](#one-key-rand-at) |
| `--rand-track` | retail's word for each frame | [every pass inside a module band](#every-pass-rand-track) |
| `--rand-callers` | nothing; logs each draw's caller | [the whole film](#callers-of-rand---rand-callers) |

<a id="one-key-rand-at"></a>

## One key: `--rand-at`

The probe logs the seed word on every vsync. `--rand-at <st7>:<phase>` takes the word that retail
held on its last vsync under that key. The engine child sets its world stream to it before every
tick that it opens under the same key (`engine-capture::cast_rand`), so the pass that leaves the
key draws as retail's did. Every pass under the key starts from that word, so on a key with
several passes (a magic band's `0x2B`) only the last one draws as retail's.

Example: on `koru_pre_gigaton_press`, with the word that retail's phase 3 ended on
(`--rand-at 0x70:3`), phase 4's `51`-draw burst comes in retail's order draw for draw, and the
light column reaches the floor's red ring on retail's pass.

Use it for a cast whose outcome is a roll. The sound channel shows such a difference first:
`battle_korb2_mage_void_accessories_mid_cast`'s arm 3 rolls "Nothing happened." in retail, where
the engine's own stream strips the accessory and plays the victim's knockdown. With
`--rand-at 0x70:3` both sides miss.

## The cast-begin seat

A spell film (`--spell`, not `--physical`) sets the stream by default. The driver takes the key of
retail's row at the cast's begin (`done.txt`'s `cast` vsync, the key that the engine recording
opens on) and passes retail's word there as `--rand-at` would (`LEGAIA_CAST_RAND_SEED`). The
replay plays its own rounds before the cast. Without this, a module that uses random numbers
for its picture (Earthquake's rocks, a ray fan) would show a different pattern every time. `--no-cast-rand` keeps the
replay's stream, and `--rand-at` / `--rand-track` replace the seat.

A `--physical` film uses the state's own word at its gate (`LEGAIA_FILM_RAND`). So does a dealt
strike, whose hit words then set the stream again on each hit, and so does a `--rand-track` film,
because the track leaves out the key that the recording opens on and the gate's own pass draws
there. Death Game deals its four cards on that pass (arm 0, `DeathGame::deal`).

The key counts the module phase only inside the module bands (`0x35`, `0x36`, `0x70`), as the step
and rand tracks do. Retail's `ctx[+0x279]` keeps the last module's phase through the next action's
begin (`255`, or the arm that a prior cast left it on: Guilty Cross's `0x28` reads `7`), where a
replay reads `0`, so a key matched on the phase outside the bands would never apply.

### Frame pacing

With the stream set at the cast's begin (`--rand-at 0x28:0`), it also tests the engine's frame
pacing. The battle frame driver draws once a pass (`FUN_80046A20`), so the first word that the
engine reaches early or late names the pass where its frames differ from retail's. The summon
close-up's step drop and the ring's one-pass lag were found this way ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds)). Two pass
counts decide how long the streams stay together:

- **The invoke.** `0x32` waits on the read of the cast's own module: `14` vsyncs for the nine
  modules of four sectors or fewer, `16` for the rest ([state
  `0x32`](../../subsystems/battle-action/states-attack-magic.md#state-0x32---summon---invoke)).
  The port reads the length off the module image.
- **The band's opening arms** must be priced on their own. `s85`'s arm 3 draws `117` in retail,
  and `101` if priced off the ordinary frame ([the pass
  counts](seru-set.md#the-bands-pass-count)).

<a id="every-pass-rand-track"></a>

## Every pass: `--rand-track`

A `--rand-at` word covers one pass. An arm that draws on every pass needs `--rand-track` (PROT
0935's Earthquake bursts a rock pair a frame from `rand()`). The driver writes `retail-rand.txt`,
one `state phase word` line per retail frame inside a module band, with the word that the frame's
last row holds, keyed as the step track keys a frame. The engine child (`RetailRandTrack`) sets
the word for the pass that opens under the same key, before the frame driver's discarded draw,
counting each key's passes from the band's entry. The key that the recording opens on is left out,
because the save falls inside it.

The track also covers the summon flash `0x34`, on phase `0`. The pass that leaves the flash runs
the module's arm 0 in the same pass, and a verdict module draws its roll there: Aluru's
`rand() % (0x11 - level) < 8` (PROT 0916, two draws on retail's frame, the frame driver's discard
and the roll). The flash runs sixty passes on both sides, so its passes pair. Aluru's `0x8E` film
in [`seru.txt`](../../../scripts/ci/film-sets/seru.txt) carries `--rand-track` for this: retail's
`21457 % 15` kills, where the engine's own stream rolls the damage path, whose hit cues retail
never plays.

### What the track does not fix

Use the track to remove the stream as a cause, not as a score. Differences that remain with it:

- **Another input.** A draw that replays the words on another input differs with the words right.
  The streak ribbons draw the packets that the dealing call built ([PROT
  0909](../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)).
- **Another order.** The words are retail's frame ends, so an engine pass that draws in another
  order inside the frame still differs (Fatal Decision gains extra cues).
- **A pass that the engine does not run.** The track cannot set a roll there. Water Crystals' hit
  is the [example below](#water-crystals-hit).
- **Death Game's deal.** The four cards are dealt in arm 0 (`0x801FA288`), after the library's
  states were saved, so both states' tables still read zero and neither `--rand-at` nor the track
  reaches the deal. `LEGAIA_SEAT_DEATH_GAME_DEAL=a,b,c,d` (through `--engine-env`) sets the
  engine's deal from a table read off a retail RAM image (`LEGAIA_RAM_AT` in arm 2). The
  retail-compare seed derives the same seat for a state past arm 0.

### Water Crystals' hit

On `battle_jou_freed_v3_water_crystals_mid_cast` the hit (`FUN_801DD4B0(0xC0)` at `0x801F7318`)
falls on the pass that arm 3's `scalar << 7` countdown opens. One of retail's frames there runs on
step `3` (`131` game frames against `128`), so retail's hit takes that pass's discarded draw first
and the wrapper's four draws after it, and the bonus draw `rand() % 49` that sets a Spirit-guarded
victim's damage reads `35` (`113`). The wrapper's draws and arithmetic reproduce retail's `113`
from the recorded word. On the recording's steps ([keyed on the state a pass opens
on](camera.md#a-frames-step-belongs-to-its-own-pass)) the engine runs the step-`3` pass where
retail's does, and with `--rand-track` the hit reads `113`. Grade `disassembly` + `capture`.

## Counting draws

The logged words count draws even when nothing is set: the generator steps between one vsync's
word and the next are the draws made in between, on either side. Counted per frame, this gives one
pass's draws.

### Ozma's arms

Ozma's arms 5..9 read `111`, `123`, `167` then `187` words a retail frame as the camera pulls in:
the frame driver's one, the eight streak ribbons' and the rumble's two. A volley adds `16..64`
every eighth frame.

The part that calls the stager (`0x801F9F10`, a `0x5F` wait then one call every `0x1F`) reduces
its wait by `8 * step` a frame and re-enters its program below zero (`0x80021E40..0x80021E4C`,
`0x80022B9C`). Retail's frame of the spawn runs step `2` (the part's `+0xB6` channel gains `40`
there and `80` a frame after), which is the ring's step before arm 5's frames at the highest step.
With an arm's step starting on its second pass ([the frame
step](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left)),
the volleys fall on frames `24`, `32`, `40`, `48`, `56` and `64` of arm 5 on both sides. The words
of arms 16 and 18 (`5820` and `14095` in retail) are the jittered rings', which the engine draws
([effect VM](../../subsystems/effect-vm.md)).

### Streak ribbons

The number of words that a streak ribbon draws depends on the camera. `FUN_801E1D98` draws seven
words for its bottom segment and four for each segment it chains up the screen, so the count
follows where its anchor projects under the GTE view that the pass inherits. A `--ribbon-trace`
recording of `battle_jouind_gilium_lv3_thunder_storm_mid_cast` compares each call's seed, anchor
and corners with the engine's ([Thunder
Storm](../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm)). The seeds
agree call for call, and `--retail-steps --rand-track` gives retail's damage on both recordings.
On `--retail-steps` alone the cast starts on the engine's own words, so its numbers differ without
a fault in the port.

<a id="an-arts-films-sparks"></a>

### Sparks of an arts film

The party arts films set their hit words (`--strike-deal`) over the state's own word at the gate,
and an art's effect-pool children take their spawn points from `rand()`. Thunder Punch
(`garmel_gala_thunder_punch_open`) spawns `241` children in state `0x20` on both sides, on the
same frames and with the same lifetimes. Their spawn points spread the same way, but no single
child is where retail's is:

| | x | y | z |
|---|---|---|---|
| Retail | `-60 ± 207` | `-260 ± 146` | `61 ± 377` |
| Port | `-52 ± 199` | `-250 ± 148` | `48 ± 372` |

The lightning in its worst frames differs because of the stream, and the placement rule is right.
The gate's word does not control the sparks: each hit sets the stream again, the strings draw
little between the gate and the first hit, and the children after the last hit draw on whatever
words the engine's own frames reach. Setting those would need the per-frame track through the
strike band (`0x1E..=0x20`), which `RetailRandTrack` keys only inside the module bands. Grade
`capture`.

<a id="a-recording-that-opens-inside-an-arm"></a>

## Recordings that start inside an arm

A harvested `*_mid_cast` state is saved inside the frame whose module tick leaves the arm before
the one that the recording opens on. Its RAM still reads the earlier phase (`ctx[+0x279] = 0` on
the Lapis Wave, Glare, Paralyzing Wave and Dark Typhoon states) and holds none of the opening
arm's parts, while the recording's first row already reads arm 1 and its emitter. The recording's
first row is therefore not where the arm began on the game clock.

A recording that opens inside a capture-band arm pairs that segment back from its end, which both
sides reach on the same frame (`opens_in_band` in `cast_sequence::compare_with`). Counted in
frames from the emitter's spawn, Lapis Wave's rings appear on the same frame on both sides (the
eighth), and both reach arm 2 fifty-six frames after the first ring.

The rule applies only to the capture band. For the plain-path films that open in the magic band's
state `0x2B`, pairing from the end raises some films and lowers others (Aluru Cannon against Grand
Claw and Thunder Burst), so whether a `0x2B` opening is cut short is not settled.

## Damage numbers


Do not read damage from a frame's HP bar, which is still counting down mid-frame. A
`--wrapper-trace` recording gives the numbers: on `rugi_rogue_pre_rogue_thunder` it reads `818`,
`833` and `723` on the three guarding seats (`pre` minus `def`, halved by the guard), and the
engine on the rand track ends on the same HP. Two recordings of one cast have different rolls, so
the film set names the one to use (`--retail-from`).

<a id="rand-callers"></a>

<a id="who-drew-each-word---rand-callers"></a>

## Callers of `rand()`: `--rand-callers`

A rand track holds a pass on retail's word but does not show which routine took it. A
`--rand-callers` film records both sides' draws:

- **Retail**: a breakpoint on the `rand()` thunk `FUN_80056798` writes each draw's `ra` and the
  seed word `0x80009010` it steps from (`retail/randcall.csv`).
- **Engine**: each `World::next_rng` draw's call site (`#[track_caller]`) and each batch dealer's
  run (`engine-randcall.csv`, `LEGAIA_DIAG_RAND_CALLERS`).

The draws are matched by seed word. Two streams that agree word for word can still give the words
to different routines, which a per-pass count cannot show. On Thunder Break the engine's frame
driver could take the word that retail's ribbon took, which left a pass's burning puffs one short.
Check the frame driver's draw (`ra` `0x80046D34`, `frame_clock.rs` in the engine): where the two
sides' frame-driver words agree, every pass opens on retail's word.

<a id="a-save-on-a-frame-boundary"></a>

### A save on a frame boundary

The opening pass's push to the frame-cost ring assumes that the state was saved inside its frame,
after the pass has run and before the frame ends, and that the engine's gate pass is that frame.

If the recording's camera holds its first row's pose for a whole step (`left >= step` in
`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`), the assumption is wrong. The pose was computed before the save,
so the save's frame had not run its pass. The engine's gate pass is then the frame before it,
whose push is already the ring's newest entry (`battle_garmel_zenoir_fire_claw_mid_cast` prices
its gate pass `420` beside the ring's newest `422`). Pushed again, the gate pass would be in the
ring twice and every seeded entry would leave it one pass before retail's. The driver gives such a
film the ring with its cursor one push back (`ring_without_gate_pass`), so the engine's push
overwrites the entry it repeats.

The plain run's step agreement (`film-step-model.py --plain`) reads `cam.csv`'s step on the push
row, which is one row behind a step change. A pass that it lists as off retail's step at a
`2`-to-`3` change ran retail's length, so compare the recording with the film's own pass lengths
(the push rows' tick deltas). Grade `capture`.
