# Cast-sequence oracle

A per-cast frame-sequence oracle: one spell, summon or monster cast recorded
on both sides from cast begin to past its Done band, and scored against retail
frame by frame. It is the time-axis sibling of the
[retail comparison corpus](retail-compare.md). The corpus scores one frame per
save state. A save state holds one instant of a cast that runs for hundreds of
vsyncs, and on most summons that instant is the white flash, which the frame
metric cannot see under.

| Piece | Lives in | Role |
|---|---|---|
| retail recorder | [`autorun_cast_sequence.lua`](../../scripts/pcsx-redux/autorun_cast_sequence.lua) | PCSX-Redux probe: inject the cast, dump the displayed frame and per-vsync metadata |
| engine recorder | `LEGAIA_DIAG_CAST_SEQ` in [`redraw_present.rs`](../../crates/engine-shell/src/window/event_handler/redraw_present.rs) | `play-window` writes the same metadata and the cropped frame per tick |
| pairing + score | [`cast_sequence.rs`](../../crates/parity/src/cast_sequence.rs) | `legaia-engine cast-sequence-score`: pair, score, report, strip |
| sound channel | [`cast_sequence_sound.rs`](../../crates/parity/src/cast_sequence_sound.rs) | the two sides' sound cues matched on id and on the same clock ([sound channel](cast-sequence-oracle/sound.md)) |
| driver | [`scripts/ci/cast-sequence.py`](../../scripts/ci/cast-sequence.py) | Runs the three stages with caching |
| pairing test | [`cast_sequence_pairing.rs`](../../crates/parity/tests/cast_sequence_pairing.rs) | Disc-free: synthetic recordings pin the pairing rule |

The topic pages under `docs/tooling/cast-sequence-oracle/`:

| Page | Covers |
|---|---|
| [Running it](cast-sequence-oracle/running.md) | The driver's commands and caching, the output directory and every flag. |
| [The engine child's seeds](cast-sequence-oracle/engine-seeds.md) | What the engine child drops from the still, the step pin's fallback and the scroller seeds. |
| [Traces and diagnostic files](cast-sequence-oracle/diagnostics.md) | Why a traced recording does not score, the engine's diagnostic CSVs and the capture-class roll. |
| [What each side records](cast-sequence-oracle/recordings.md) | The retail probe's and the engine recorder's files, columns and the ghost trace. |
| [The camera](cast-sequence-oracle/camera.md) | The camera against the frame step and the camera channel of the report. |
| [The pairing rule](cast-sequence-oracle/pairing.md) | How engine ticks pair with retail frames, and the flip on a wait end. |
| [The rand stream](cast-sequence-oracle/rand-stream.md) | The cast-begin seat, an arts film's sparks, a recording that opens inside an arm and `--rand-callers`. |
| [The Seru set's rand seats](cast-sequence-oracle/seru-set.md) | The Seru set on three seats and Evil Seru Magic. |
| [The enemy set's rand seats](cast-sequence-oracle/enemy-set.md) | The enemy set's recordings, its seats and the physical film's coin, yaw, approach and backdrop terms. |
| [The game clock and waits](cast-sequence-oracle/clock-and-waits.md) | The game clock, CD-seek waits and the waits the engine does not run. |
| [A monster's physical attack](cast-sequence-oracle/physical-attack.md) | The `--physical` film and a party strike's damage. |
| [The sound channel and the cue ratchet](cast-sequence-oracle/sound.md) | The two sides' sound cues, how they match and the cue ratchet's gate set. |
| [The image table](cast-sequence-oracle/image-table.md) | The per-film image table and how a low part is read. |
| [The strict score and the step agreement table](cast-sequence-oracle/strict-score.md) | The strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory. |
| [Item, Spirit and harvested-state films](cast-sequence-oracle/other-films.md) | Item and Spirit films and a monster cast from any battle state. |
| [The battle-end films](cast-sequence-oracle/battle-end.md) | The Seru-absorb puff, the battle-end films and their ratchet, Puera's yellow ease. |

## Running it

`scripts/ci/cast-sequence.py` runs the retail capture, the engine seed and run, and the score, caching each stage.

- [Cast-sequence oracle: running it](cast-sequence-oracle/running.md) - the driver's commands and caching, the output directory and every flag.
- [Cast-sequence oracle: the engine child's seeds](cast-sequence-oracle/engine-seeds.md) - what the engine child drops from the still, the step pin's fallback and the scroller seeds.
- [Cast-sequence oracle: traces and diagnostic files](cast-sequence-oracle/diagnostics.md) - why a traced recording does not score, the engine's diagnostic CSVs and the capture-class roll.

## What each side records

- [Cast-sequence oracle: what each side records](cast-sequence-oracle/recordings.md) - the retail probe's and the engine recorder's files, columns and the ghost trace.

## The camera against the step

- [Cast-sequence oracle: the camera](cast-sequence-oracle/camera.md) - the camera against the frame step and the camera channel of the report.

## The camera channel

- [Cast-sequence oracle: the camera](cast-sequence-oracle/camera.md) - the camera against the frame step and the camera channel of the report.

## The pairing rule

- [Cast-sequence oracle: the pairing rule](cast-sequence-oracle/pairing.md) - how engine ticks pair with retail frames, and the flip on a wait end.

## The rand stream

A film scores only where both sides draw the same `rand()` words; the seats that put the engine on retail's stream are per set.

- [Cast-sequence oracle: the rand stream](cast-sequence-oracle/rand-stream.md) - the cast-begin seat, an arts film's sparks, a recording that opens inside an arm and `--rand-callers`.
- [Cast-sequence oracle: the Seru set's rand seats](cast-sequence-oracle/seru-set.md) - the Seru set on three seats and Evil Seru Magic.
- [Cast-sequence oracle: the enemy set's rand seats](cast-sequence-oracle/enemy-set.md) - the enemy set's recordings, its seats and the physical film's coin, yaw, approach and backdrop terms.

## The game clock

- [Cast-sequence oracle: the game clock and waits](cast-sequence-oracle/clock-and-waits.md) - the game clock, CD-seek waits and the waits the engine does not run.

## CD-seek waits

- [Cast-sequence oracle: the game clock and waits](cast-sequence-oracle/clock-and-waits.md) - the game clock, CD-seek waits and the waits the engine does not run.

## A monster's physical attack

- [Cast-sequence oracle: a monster's physical attack](cast-sequence-oracle/physical-attack.md) - the `--physical` film and a party strike's damage.

## The sound channel

- [Cast-sequence oracle: the sound channel and the cue ratchet](cast-sequence-oracle/sound.md) - the two sides' sound cues, how they match and the cue ratchet's gate set.

## The cue ratchet

- [Cast-sequence oracle: the sound channel and the cue ratchet](cast-sequence-oracle/sound.md) - the two sides' sound cues, how they match and the cue ratchet's gate set.

## The image table

- [Cast-sequence oracle: the image table](cast-sequence-oracle/image-table.md) - the per-film image table and how a low part is read.

## The strict film score

- [Cast-sequence oracle: the strict score and the step agreement table](cast-sequence-oracle/strict-score.md) - the strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory.

## The step agreement table

- [Cast-sequence oracle: the strict score and the step agreement table](cast-sequence-oracle/strict-score.md) - the strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory.

## Reading the report

`report.md` opens with the mean, the minimum and the excluded counts. Then
come:

- **Segments.** Each key with retail's length in vsyncs, the engine's in
  ticks, its pair count and mean. Lengths that part are a pacing defect. A
  one-tick engine segment against a long retail one is an arm the engine runs
  through without its countdown.
  The image mean does not carry a length: pairs are taken on the game clock,
  so a frame that runs a vsync long on one side moves no pair. A set's
  wall-clock pace is the segments' own, `|retail vsyncs - engine ticks|`
  summed over them (`retail_len` / `engine_len` in `report.json`): the arts
  films' strike states read `52` vsyncs over `8938`.
- **Worst pairs.** The lowest-scoring scene pairs.
- **Strip.** The rows of `strip.png`, each `retail | engine | |diff|`: the
  worst pair of each of the worst segments, plus evenly spaced pairs, in time
  order.
- **Sound.** The cue score, then the timing misses and the lone cues with
  their segment key.

- **Strict score.** The pixel scores, the worst moments and the `rand()` splits
  ([the strict film score](#the-strict-film-score)).

`report.json` carries every pair (retail vsync, shown vsync, engine tick, key,
offset, both states, class, `within`, `mae`, the pixel scores and pairing checks,
both lumas) for scripts.

## Limits

- **The fight is the state's.** The engine fight is the one `retail-compare`
  seeds for the state, so a state it cannot image (a retail frame that is a
  fade) has no engine side.
- **The cast is dispatched from the first prompt, not from retail's turn
  order.** Ground pairs are carried over. Facing, status, HP already lost, and
  the camera history an earlier action left are not, so the frames before the
  module owns the camera (`0x28..=0x34`) can part on framing alone.
- **One tick is one vsync on the engine side.** The engine's battle state
  machine is not on retail's frame step, so a segment's length is compared in
  vsyncs of game time. Retail's arms that count in passes (not in drained
  steps) run `step` times longer than the pass count.
- **Damage and RNG are not aligned** unless `--rand-at` holds the stream
  on one key ([The rand stream](#the-rand-stream)). Popups and HP readouts
  can differ.
- **A forced formation is retail-only.** See the flag table.
- **A monster cast needs `--monster-pick` unless the state queued it.**
  Without it the probe writes the monster's queue on the first `0x0A`, which
  the monster's own AI pick overwrites in the pass that reads it (below). A
  state that already holds the queued cast (`nivora_duel_pre_megaton_press`,
  the `*_pre_*` states the pick probe saved) records it either way. The
  engine half (`LEGAIA_BATTLE_MONSTER_CAST=seat,spell,p;ground`) hands the
  monster the round's first turn from the first prompt, so no pad drive is
  needed, and stands each slot on the ground retail's earlier actions left: a
  walk-in body walks from there (Koru's walked 840 units from its authored
  seat against retail's 432 before the ground was carried). The handed turn
  spends the seat's initiative key, as the pick it stands for does
  (`World::dispatch_forced_monster_turn`). Left unspent, the Done band's
  re-pick at `0x50` (`FUN_801DABA4`) landed on the same seat, its AI stored
  Attack into the `+0x1DE` the band's framing fork was reading, and the
  `0x51` camera left the caster for case `8` on its target: Megaton Press,
  Scythe Wind, Fissure, Spore Gas and the others whose `0x51` segment read
  about `.5`.
- **The target has to suit the spell.** A heal aimed at a monster seat parks
  the module (Orb on seat `3` sits in its phase `9`); pass `--target 0` for an
  ally spell. A party caster's group codes are the player picker's
  (`0x801D1CF8`, `0x801D1D68`): `--target 9` for every enemy (spell byte `0x64`),
  `--target 8` for the whole party (`0x24` / `0x26`). A group offensive spell
  injected with `8` frames the band as a party-wide cast and scores low on the
  framing alone. The probe quits on a park (`LEGAIA_PARK`, state and module phase
  unchanged for `900` vsyncs) and the driver reports it.

`--engine-only` on a state with no retail recording runs the engine half
alone. The corpus's `*_summon_mid_cast` states are mednafen captures that
PCSX-Redux cannot load, but their child commands seed the cast. That is
enough to read the engine's own segment lengths for a cast in the fight the
corpus scores it in.
- **A cast that wipes the party has no Done band.** Koru's Dead End Crisis
  (`0xA1`) from `nilboa_koru_pre_dead_end_crisis`, whose party is Vahn alone,
  runs its module phases `0..6` and then leaves for `0x22` and the game-over
  flow `0x3C`, so the probe reports a park and there is nothing to pair. A film
  of it needs a state whose party outlives the cast.
- **A cast longer than `LEGAIA_MAX_SHOTS` (default `1500` grabs) is cut.** At
  `--every 2` that is 3000 vsyncs: the closing arms of Meta and Ozma carry no
  pairs. Set the variable higher to score them.
- **The caster need not know the spell.** An injected cast of an unlearned
  spell rolls a capped hit
  ([battle-formulas](../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned)),
  and the engine mirrors it, so popups match but read `9999`.

## Item and Spirit films

- [Cast-sequence oracle: item, Spirit and harvested-state films](cast-sequence-oracle/other-films.md) - item and Spirit films and a monster cast from any battle state.

## A monster cast from any battle state

- [Cast-sequence oracle: item, Spirit and harvested-state films](cast-sequence-oracle/other-films.md) - item and Spirit films and a monster cast from any battle state.

## Waits the engine does not run

- [Cast-sequence oracle: the game clock and waits](cast-sequence-oracle/clock-and-waits.md) - the game clock, CD-seek waits and the waits the engine does not run.

## The Seru-absorb puff

- [Cast-sequence oracle: the battle-end films](cast-sequence-oracle/battle-end.md) - the Seru-absorb puff, the battle-end films and their ratchet, Puera's yellow ease.

## The battle-end films

- [Cast-sequence oracle: the battle-end films](cast-sequence-oracle/battle-end.md) - the Seru-absorb puff, the battle-end films and their ratchet, Puera's yellow ease.

## Puera's yellow ease

- [Cast-sequence oracle: the battle-end films](cast-sequence-oracle/battle-end.md) - the Seru-absorb puff, the battle-end films and their ratchet, Puera's yellow ease.

## See also

- [Retail comparison corpus](retail-compare.md) - the per-state breadth sibling and its image metric
- [cast-module.md](../subsystems/cast-module.md) - the slot-B module phase machine the key follows
- [PCSX-Redux automation](pcsx-redux-automation.md) - the probe runner and its traps
