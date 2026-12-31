# Sequencer and cue differentials

Part of [audio](../audio.md): two tools that run retail's own sound routines beside the port and
compare what each writes to the voices, one for music and one for sound effects.

<a id="the-keying-differential"></a>

## Sequencer differential

`legaia-engine seq-differential`
([`legaia_parity::seq_differential`](../../../crates/parity/src/seq_differential.rs)) runs a whole
score through retail's sequencer and the port's side by side. Retail's `FUN_80062F98` runs off a
library state's RAM in [`crates/retail-exec`](../../tooling/retail-kernel-differential.md), beside
the port's `Sequencer`, and every sounding voice's registers are compared at every vsync. The
other instruments are narrower: the PCM channels score a window of a state's own music against an
emulator's output, and the key-on census counts key-ons and does not see a voice number.

### How the two sides are aligned

libspu reaches the chip through one base pointer, `DAT_8007AF40`, so the harness points it at a
block of RAM and reads the registers there. The port's `Spu` is the hardware model on both sides,
with the samples where the port's bank put them (the bank's program table maps a retail VAG
address onto the port's). Retail's writes are applied to one copy, and that copy's envelopes go
back as `ENVX`, the input of the allocation scan. Both sides start the score from the top on an
idle voice file.

- **Key-on lead.** The port's KON is always one vsync ahead, because retail flushes at
  the top of the next calc. The lag is measured off the first key-on.
- **Sample clock.** The port's sample clock starts that vsync ahead as well, so each of its steps
  renders the samples of the retail vsync it pairs with. On a clock started level with retail's, a
  vsync whose share of the `44100 / 59.94` samples rounds differently on the two sides ends a
  release tail one vsync apart (level `1` against `0`), and the next note takes the next free
  voice up.
- **Silent history.** Both sides run their flushes from the state's own silent-history index
  `_DAT_801CE204` ([silent history](sequencer-voices.md#the-silent-historys-phase)): the harness
  leaves retail's where the RAM holds it and sets the port's to match
  (`Sequencer::set_silent_ring_phase`).

### Channels and options

| Channel | Counts vsyncs where |
|---|---|
| `key` | the keyed notes differ, voice numbers aside: sample, pitch, both volumes, ADSR, reverb bit |
| `voice` | the notes agree and the voice numbers do not |
| `release` | a different number of voices went into release |
| `sound` | the held voices differ, voice numbers and levels aside |
| `level` | only the envelope levels differ: a few samples of KON lag |

`--cues` keys a seeded run of cues beside the score on both sides, through `FUN_800653C8` and
`FUN_80065034` on retail's and `play_tone_pair` on the port's, on the drainer's voices. This
produces contention for voices that a state cannot show on demand. Other flags:

| Flag | Effect |
|---|---|
| `--filter`, `--vsyncs`, `--all-states` | which states and how long |
| `--dump-at` | retail's voice records and both sides' voices at one vsync |
| `--track`, `--host` | [any track of the bank](#tracks-without-a-state) |
| `--duck START:FROM:TO` | a sequence-volume ramp on both sides, a vsync a step, set only when it moves: `SsSeqSetVol` `FUN_80064890` against `Sequencer::set_master_vol` |

Disc-gated test: `parity/tests/seq_differential_disc.rs`.

### Results

Over every track the library holds, four minutes each, the differential reads zero in `key`,
`voice`, `release` and `sound`. With `--cues` it reads zero in the first three, and `sound` on a
dozen single vsyncs over six tracks, each a cue's tail retail still holds for one vsync.

### Tracks without a state

`--track` runs any listed `music_01` track (or `all`) that no save state was made under. The track
is loaded into one state's RAM (`--host`, `mei_house_inside` by default) through retail's own
code: its VAB header is opened on the slot's bank by `SsVabOpenHeadSticky` (`FUN_80068D34`) and
its score by `_SsSeqInit`, with the samples in both SPUs where the port's bank put them. The open
leaves the bank at `2` in its in-use byte (`0x801CE368 + vab`), header only. The program reads
behind a key-on (`FUN_80068B98`) refuse anything but `1`, the value `SsVabTransBody` stores once
the bodies are sent, so the harness stores `1`.

A track a state holds reads the same loaded this way as in the state. The seventy-seven tracks
with a score of their own read zero in `key`, `voice`, `release` and `sound` over four minutes
each, except for two single-vsync `sound` rows of `2071`.

Two rules are confirmed only by these tracks:

- **NRPN loop count.** `2057`, `2072` and `2073` count their loop with the NRPN LSB, and retail
  loops them ([`formats/seq.md`](../../formats/seq.md#loop-markers)). A score that ignores the
  count runs to its end and stops (`1165` key-ons against `505` on `2057`).
- **Notes below the pitch table.** A key more than five octaves under its tone's centre reads
  `DAT_8007A940` at a negative index, into the globals below it. The disc's scores reach two such
  indices: `-25` (`2030`), a word every library state holds at zero, and `-23` (`2072`, `36`
  key-ons over four minutes), the high half of libsnd's tick-function pointer at `0x8007A910`,
  which holds `FUN_80062F98` in every state, so that note sounds at `0x8006 >> 5 = 0x400` in
  retail. A cue keyed as far under its tone reaches the rest: `--cues` on `2006` keys one at index
  `-14`, the low half of timer 0's address `0x1F801100`, which sounds at `0x88`. Every index a key
  can reach (`-176..=-1`) is a libsnd or libapi word that holds one value in every PCSX-Redux
  library state, and the port reads that value (`vab_bind::table_front_word`).

Open: `2071`'s two single-vsync rows of a voice sounding on one side alone, and the dozen under
`--cues`. In each a one-shot sample ends on a vsync boundary, a sample or two apart.

<a id="the-cue-differential"></a>

## Cue differential

`legaia-engine cue-differential`
([`legaia_parity::cue_differential`](../../../crates/parity/src/cue_differential.rs)) plays every
static cue and every runtime row both ways in one library state, one state per scene. A row that
differs is a cue that sounds different, because another bank is open or another tone or level is
used. Retail's side runs `FUN_80016B6C` off the state's RAM with one ring slot armed, up to its
first call past the ring walk, and reads what it staged from libsnd's shadow registers. The engine
is seeded into the same state through the corpus's seed and plays the ring id through its audio
director.

Every static cue of every ordinary scene reads alike, the bank residency included. Two retail
rules are confirmed this way:

- **Level.** `FUN_80067550`'s head has no cap, so a bank master above `127` carries a cue past
  `0x3FFF` (`0x4B63` on the rows that reach it).
- **Voices.** A one-shot pass stops its voice before programming it, which cancels a key-on the
  same cue staged there a pass earlier
  ([sfx-table](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
  so a field row with more voices than the limit's two keeps only its last two passes. The port
  keeps the same last two, so `jouina`..`jouind`, `jiji`, `rugi`, `uru` and `kor5` read alike.

- **Pan.** A pan byte is read unsigned and never clamped. Each of `FUN_80067550`'s three stages
  tests `sltiu v0,v1,0x40` (`0x800676A8`, `0x80067720`, `0x80067790`), so a byte above `0x7F`
  takes the left arm with a negative factor (`li v0,0x7f` / `subu`), the product keeps its low
  32 bits and the divide by `63` is unsigned. The left side wraps and the shadow register takes
  its low half (`sh` at `0x800678B4`). Three side-band banks carry such a tone (extraction
  `1116`, `1117` and `1119`: program `1`, tone `3`, volume `110`, pan `0xD5`), and the rows
  `0x206`, `0x216` and `0x21F` of `urudre1` and `urudre3` key it at `(0x0570, 0x2BA5)`, where a
  clamped pan would silence the left. No other VAB on the disc holds a pan above `0x7F`. The
  port carries the sides as retail does (`vab_bind::pan_stage`). Neither scene's MAN holds an
  op `0x36` push of those three ids, so no producer of the row is known.

A state saved in Monaural folds each cue voice to its larger side in retail's key-on chain and at
the port's mix, so the probe folds the port's registers to compare.

A keyed voice is compared on its levels, pitch and ADSR, on its reverb bit (the staged `EON`
mask at `0x801CDB4C` / `0x801CDB4E` against the port's reverb send) and on the sample it plays:
a digest of the SPU-ADPCM blocks from the voice's start address to the first end flag, read from
the state's own sound RAM on retail's side and from the port's SPU on the other. The SPU core
renders retail's samples exactly ([SPU core
comparison](pcm-residuals.md#the-spu-core-is-mednafens-to-the-sample)), so equal registers over
equal blocks are equal sound, for every cue a scene, a menu or a fight can raise, without a
recording of each.

`scripts/ci/cue-differential.py` runs three passes: the scenes, `--battle`, and the [sequencer
differential](#the-keying-differential) over every track (`--track all`). It holds each state's
count of differing rows, and each track's differing vsyncs on `key`, `voice`, `release` and
`sound`, to `scripts/ci/cue-differential-baseline.json`: `--check` fails where a count rises or a
baselined state is no longer measured, and `--propose` writes a candidate. `--jobs` spreads the
states and tracks over threads and does not change the output. The [full
gate](../../tooling/build-and-test-speed.md#the-full-gate) runs it as `cue-differential`.

`--staged` prints, under each differing row, the descriptor row retail read and the key-on
chain's staged inputs as its last voice left them (`0x801CE340..0x801CE360`: the tone table's
address, the velocity, the program and its tone page, the masters and the three pan bytes).

### Accepted differences

The rows that still differ come from the state or from data past a table's end:

- **A row past the end of a scene's runtime bank.** Retail reads whatever follows the table, and
  the port stops at its own bound, so the last row of a scene's run disagrees. Such a row often
  carries a voice count near `0x1F` (`balden`'s `0x214` reads `01 00 E0 FF`). Its empty tone slots
  (`vag 0`) key nothing on either side, but where the count runs a sustained cue past tone `15`
  retail reads a tone beyond the program's sixteen slots and keys it (voice `23`, pitch `0xB000`,
  a non-zero start address), where the port's program holds sixteen slots and stops. No producer
  is known to push one of these rows.
- **`conc3_field_inn_night`**, saved after the inn's night sequence. Its side-band request is
  `2070` (`_DAT_8007BABC` and the acknowledge `_DAT_8007BAA0` both), which `conc3`'s P2[9] stores
  (`36 01 80 16 08`); the entry script's own request is `2116` (P1[0], `36 01 80 44 08`). The seed
  enters `conc3` on its entry script alone, so its category-`3` rows play from `2116`'s bank where
  retail's play from `2070`'s.
- **`doman_arrival_from_korb2`**, whose runtime bank is still `korb2`'s on the frame the state was
  saved.
- **The credits vignettes** seeded without their chain (`arrival` in the manifest). The slots the
  ending theme overwrote hold stale tone data in retail's RAM.

### Menus and minigames

Menu and minigame states take the sweep's seeds ([menus and minigames in the
sweep](state-sweep.md#the-sweep-on-menus-and-minigames)); the front end runs no field and is left
out. They confirm two more rules:

- **A menu screen uses the field's two voices.** The drainer's one-shot limit is `1` in game modes
  `3` and `0x17` (`0x80016B70..0x80016BBC`), and the pause menu runs in `0x17`, so a cue with more
  voices than two keeps its last two passes there (`0x1F` and `0x4D` are two such cues). The port
  counts `SceneMode::Menu` in the field family, and every pause-menu, card-grid and shop state
  reads alike.
- **The fishing venue's runtime bank is its own.** The init's scene loader `FUN_8001F7C0(.., 0x4AB, 0)`
  (`0x801CF1D4..0x801CF1E0`) reads the `other1` venue's sidecars, so its rows (`0x201` the rod's creak,
  `0x204` the lure's landing) resolve in `other1`'s event-scripts container, and `0x201` keys one voice.
  The port resolves them there (`MinigameState::fishing_sfx_bundle`).

In the minigames every static row on category `6` (and, in the Muscle Dome's hub, category `2`)
plays on retail and not on the port. In those modes retail's slot `6` is the stale header over the
minigame's slot-2 samples ([the
residency](sfx.md#retail-capture-of-the-slot-2--slot-6-residency)), and none of those cues is one
the minigames are known to raise.

### Battles

`--battle` takes one battle state per formation, with the class-2 bank, the formation's two
`monster.snd` banks and the state's own `bse.dat` rows, whose `+4` categories retail has already
written. These read alike, with two exceptions: a state in the battle loader (slot `2` not open
yet, as `v0_1_battle_loading_tetsu` shows beside `v0_1_battle_start_tetsu`), and the reward cue
`0x50`, whose bank the port loads on demand.

A state at a fight's end holds the pose's victory voice in slot `7`, streamed over the formation's
bank ([victory voices](loading.md#victory-voices)). The probe names the bank each open slot holds
by its VAB header and keys that one, so the voice row `0x23D` is compared as any other
(`battle_jou_gala_finisher_hold_retail`: Gala's bank `0xBD`, alike).

A sample can run into the reverb work area. Monster `0x86`'s bank is slot `8`'s in three library
states, and its fourth sample (row `0x236`) reaches `0x79020` with `0x2E0` bytes to go, where the
network's bytes take over ([settled](../../reference/re-settled-threads/audio.md#a-slot-8-monster-bank-that-runs-into-the-reverb-work-area)).
The digest closes on a mark where a sample enters the area, on both sides, since the bytes past
it differ from one instant to the next; the row reads alike.

A state holds only the categories its own fight has written, and the rows of every cue nobody has
raised yet keep their authored `0`, the system bank. Before the run each such row whose program an
open slot-`7` / `8` bank carries takes that slot, the byte the router would write for that
monster, so every row a seated monster can raise is compared in its own bank. All `257` rows of
`bse.dat` are run; a scene's bank is run to its record's end, and to `64` rows where it is shorter.

The engine side takes the rows as retail's RAM holds them, so the run checks the port's `+4`
writes separately: it prints each seat's category byte at node `+0x80` against
`monster_sound_category`, the rule behind `World::battle_sound_category`
([settled](../../reference/re-settled-threads/audio.md#where-a-monsters-4-category-comes-from)).
