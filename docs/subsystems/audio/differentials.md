# The keying and cue differentials

Part of [audio](../audio.md): the key-on and cue differentials against retail.

## The keying differential

The PCM channels score a window of a state's own music against an emulator's output, and
the key-on census counts edges. Neither runs a whole score, and neither sees a voice number.
`legaia-engine seq-differential` ([`legaia_parity::seq_differential`](../../../crates/parity/src/seq_differential.rs))
runs retail's `FUN_80062F98` off a library state's RAM in
[`crates/retail-exec`](../../tooling/retail-kernel-differential.md), beside the port's `Sequencer`, and
compares every sounding voice's registers at every vsync.

libspu reaches the chip through one base pointer, `DAT_8007AF40`, so the harness points it at
a block of RAM and reads the registers there. The port's `Spu` is the hardware model on both
sides, with the samples where the port's bank put them (the bank's program table maps a retail
VAG address onto the port's). Retail's writes are applied to one copy, and that copy's envelopes
go back as `ENVX`, which is the input the allocation scan feeds on. Both sides start the score
from the top on an idle voice file. The port's KON falls one vsync ahead by construction
(retail flushes at the top of the next calc), and the lag is measured off the first key-on. The
port's sample clock starts that vsync on as well, so each of its steps renders the samples of the
retail vsync it pairs with: on a clock started level with retail's, every vsync whose share of
the `44100 / 59.94` samples rounds differently on the two sides ended a release tail one vsync
apart (level `1` against `0`), and the next note took the next free voice up.

| Channel | Counts vsyncs where |
|---|---|
| `key` | the keyed notes differ, voice numbers aside: sample, pitch, both volumes, ADSR, reverb bit |
| `voice` | the notes agree and the voice numbers do not |
| `release` | a different number of voices went into release |
| `sound` | the held voices differ, voice numbers and levels aside |
| `level` | only the envelope levels differ: a few samples of KON lag |

`--cues` keys a seeded run of cues beside the score on both sides, through `FUN_800653C8` and
`FUN_80065034` on retail's and `play_tone_pair` on the port's, on the drainer's voices: the
contention a state cannot show on demand. `--filter`, `--vsyncs`, `--all-states`, `--dump-at`
(retail's voice records and both sides' voices at one vsync), `--track` / `--host` (below),
`--duck START:FROM:TO` (a sequence-volume ramp on both sides, a vsync a step, set only when it
moves: `SsSeqSetVol` `FUN_80064890` against `Sequencer::set_master_vol`).
Disc-gated test: `parity/tests/seq_differential_disc.rs`.

Both sides run their flushes from the state's own silent-history index `_DAT_801CE204`
([below](sequencer-voices.md#the-silent-historys-phase)): the harness leaves retail's where the RAM holds it and
stands the port's beside it (`Sequencer::set_silent_ring_phase`).

Over every track the library holds, four minutes each, it reads zero in `key`, `voice`,
`release` and `sound`. With `--cues` it reads zero in the first three and `sound` on a dozen
single vsyncs over six tracks, each a cue's tail retail still holds for one vsync. Before the
sample clock was seated, the voice and sound rows the cues raised on `2006`, `2036` and `2068`
were that rounding: a tail ending a vsync apart sent the next note, and every cue after it, to
other voices.

`--track` takes the library out of the choice: each listed `music_01` track (or `all`) is
seated into one state's RAM (`--host`, `mei_house_inside` by default) through retail's own
code, its VAB header opened on the slot's bank by `SsVabOpenHeadSticky` (`FUN_80068D34`) and
its score by `_SsSeqInit`, with the samples in both SPUs where the port's bank put them. The
open leaves the bank at `2` in its in-use byte (`0x801CE368 + vab`), header only, and the
program reads behind a key-on (`FUN_80068B98`) refuse anything but `1`, the value
`SsVabTransBody` stores once the bodies are sent, so the harness stores `1`. Seated, a track a
state holds reads what the state reads, and the seventy-seven tracks with a score of their own
read zero in `key`, `voice`, `release` and `sound` over four minutes each, two single-vsync
`sound` rows of `2071` aside.

That run found two port defects, both on tracks no library state was saved under:

- `2057`, `2072` and `2073` count their loop with the NRPN LSB, which the port did not take
  as a count: the scores ran to their end and stopped, `1165` key-ons against `505` on
  `2057`, where retail loops them ([`formats/seq.md`](../../formats/seq.md#loop-markers)).
- A note past the table's front. A key more than five octaves under its tone's centre reads
  `DAT_8007A940` at a negative index, into the globals below it. The disc's scores reach two
  such indices: `-25` (`2030`), a word every library state holds at zero, and `-23` (`2072`,
  `36` key-ons over four minutes), the high half of libsnd's tick-function pointer at
  `0x8007A910`, which holds `FUN_80062F98` in every state. That note sounds at `0x8006 >> 5 =
  0x400` in retail; the port read zero for every such word and keyed it still. A cue keyed
  as far under its tone reaches the rest: `--cues` on `2006` keyed one at index `-14`, the low
  half of timer 0's address `0x1F801100`, which sounds at `0x88` where the port, reading zero
  for every word but `-23`, held it still. Every index a key can reach (`-176..=-1`) is a
  libsnd or libapi word that holds one value in all 498 PCSX-Redux library states, and the
  port reads that value (`vab_bind::table_front_word`).

What it leaves open:

- `2071`, two single-vsync rows of a voice sounding on one side alone, and the dozen under
  `--cues`: a one-shot sample ending on a vsync boundary, a sample or two apart.

## The cue differential

`legaia-engine cue-differential` ([`legaia_parity::cue_differential`](../../../crates/parity/src/cue_differential.rs))
keys every static cue and every runtime row both ways in one library state, one state per scene.
Retail's side runs `FUN_80016B6C` off the state's RAM with one ring slot armed, up to its first call past the
ring walk, and reads what it staged from libsnd's shadow registers. The engine is seeded into the
same state through the corpus's seed and keys the ring id through its audio director. A row that
differs is a cue that sounds different: another bank open, another tone, another level.

Every static cue of every ordinary scene reads alike, the bank residency included. What it found is one
level: `FUN_80067550`'s head has no cap, so a bank master above `127` carries a cue past `0x3FFF`
(`0x4B63` on the rows that reach it), where the port clamped. And one voice rule: a one-shot pass stops
its voice before programming it, which cancels a key-on the same cue staged there a pass earlier
([sfx-table](../../formats/sfx-table.md#voice-allocation-one-shots-descend-from-23-sustained-cues-ascend-from-7)),
so a field row with more voices than the limit's two keeps only its last two passes. The port keeps
the same last two, so `jouina`..`jouind`, `jiji`, `rugi`, `uru` and `kor5` read alike on both sides. A state saved
in Monaural folds each cue voice to its larger side in retail's key-on chain and at the port's mix, so
the probe folds the port's registers to compare. What remains is not a defect:

- A row past the end of a scene's runtime bank. Retail reads whatever follows the table, and the port
  stops at its own bound, so the last row of a scene's run disagrees. Such a row often carries a voice
  count near `0x1F` (`balden`'s `0x214` reads `01 00 E0 FF`): its empty tone slots (`vag 0`) key nothing
  on either side, but where the count runs a sustained cue past tone `15` retail reads a tone beyond the
  program's sixteen slots and keys it (voice `23`, pitch `0xB000`, a non-zero start address), where the
  port's program holds sixteen slots and stops. No producer is known to push one of these rows.
- `conc3_field_inn_night`, saved after the inn's night sequence. Its side-band request is `2070`
  (`_DAT_8007BABC` and the acknowledge `_DAT_8007BAA0` both), which `conc3`'s P2[9] stores
  (`36 01 80 16 08`); the entry script's own request is `2116` (P1[0], `36 01 80 44 08`). The seed
  enters `conc3` on its entry script alone, so its category-`3` rows key `2116`'s bank where retail's
  key `2070`'s: the state's history, not the cue path.
- `doman_arrival_from_korb2`, whose runtime bank is still `korb2`'s on the frame the state stands on.
- The credits vignettes seeded without their chain (`arrival` in the manifest). The slots the
  ending theme overwrote hold stale tone data in retail's RAM.

Menu and minigame states take the sweep's seeds ([above](state-sweep.md#the-sweep-on-menus-and-minigames)); the
front end runs no field and is left out. Two findings:

- **A menu screen keys on the field's two voices.** The drainer's one-shot limit is `1` in game modes
  `3` and `0x17` (`0x80016B70..0x80016BBC`), and the pause menu runs in `0x17`. The port took the field
  limit in the field and on the world map only, so under its pause menu (`SceneMode::Menu`) a cue with
  more voices than two kept all its passes: `0x1F` and `0x4D` keyed a third voice in every pause-menu
  state. `SceneMode::Menu` is in the field family now, and every pause-menu, card-grid and shop state
  reads alike.
- **The fishing venue's runtime bank is its own.** The init's scene loader `FUN_8001F7C0(.., 0x4AB, 0)`
  (`0x801CF1D4..0x801CF1E0`) reads the `other1` venue's sidecars, so its rows (`0x201` the rod's creak,
  `0x204` the lure's landing) resolve in `other1`'s event-scripts container. The port resolved them in
  the departure scene's, and `0x201` keyed three voices where retail keys one
  (`MinigameState::fishing_sfx_bundle`).

What the minigames leave: every static row on category `6` (and, in the Muscle Dome's hub, category
`2`) keys on retail and not on the port. In those modes retail's slot `6` is the stale header over the
minigame's slot-2 samples ([the residency](sfx.md#retail-capture-of-the-slot-2--slot-6-residency)), and none
of those cues is one the minigames are known to raise.

`--battle` takes one battle state per formation, with the class-2 bank, the formation's two
`monster.snd` banks and the state's own `bse.dat` rows, whose `+4` categories retail has already
written. These read alike but for a state in the battle loader (slot `2` not open yet, as
`v0_1_battle_loading_tetsu` shows beside `v0_1_battle_start_tetsu`), the reward cue `0x50`,
whose bank the port stages on demand.

The engine side takes the rows as retail's RAM holds them, so the run checks the port's `+4` writes
apart: it prints each seat's category byte at node `+0x80` against `monster_sound_category`, the rule
behind `World::battle_sound_category`
([settled](../../reference/re-settled-threads/audio.md#where-a-monsters-4-category-comes-from)).
