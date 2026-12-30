# Cast-sequence oracle

The cast-sequence oracle records one spell, summon or monster attack in the original
game and in the port, from the start of the cast until after it finishes, and scores
the port frame by frame. The [retail comparison corpus](retail-compare.md) scores only
one frame per save state, while a cast runs for hundreds of vsyncs. On most summons the
saved frame is the white flash, which hides everything under it.

Frames are paired on the game's own clock and not on wall time: first by the battle's
action state, then by the phase of the cast's code module. The driver runs the two
recordings and the score with one command ([running
it](cast-sequence-oracle/running.md)).

| Piece | Lives in | Role |
|---|---|---|
| retail recorder | [`autorun_cast_sequence.lua`](../../scripts/pcsx-redux/autorun_cast_sequence.lua) | PCSX-Redux probe: inject the cast, dump the displayed frame and per-vsync metadata |
| engine recorder | `LEGAIA_DIAG_CAST_SEQ` in [`redraw_present.rs`](../../crates/engine-shell/src/window/event_handler/redraw_present.rs) | `play-window` writes the same metadata and the cropped frame per tick |
| pairing + score | [`cast_sequence.rs`](../../crates/parity/src/cast_sequence.rs) | `legaia-engine cast-sequence-score`: pair, score, report, strip |
| sound channel | [`cast_sequence_sound.rs`](../../crates/parity/src/cast_sequence_sound.rs) | the two sides' sound cues matched on id and on the same clock ([sound channel](cast-sequence-oracle/sound.md)) |
| voice channel | [`cast_sequence_voices.rs`](../../crates/parity/src/cast_sequence_voices.rs) | every SPU key-on of a film, register for register ([SPU key-ons](cast-sequence-oracle/sound.md#voices)) |
| driver | [`scripts/ci/cast-sequence.py`](../../scripts/ci/cast-sequence.py) | Runs the three stages with caching |
| pairing test | [`cast_sequence_pairing.rs`](../../crates/parity/tests/cast_sequence_pairing.rs) | Disc-free: synthetic recordings pin the pairing rule |

The topic pages under `docs/tooling/cast-sequence-oracle/`:

<a id="running-it"></a>
<a id="what-each-side-records"></a>
<a id="the-camera-against-the-step"></a>
<a id="the-camera-channel"></a>
<a id="the-pairing-rule"></a>
<a id="the-rand-stream"></a>
<a id="the-game-clock"></a>
<a id="cd-seek-waits"></a>
<a id="a-monsters-physical-attack"></a>
<a id="the-sound-channel"></a>
<a id="the-cue-ratchet"></a>
<a id="the-image-table"></a>
<a id="the-strict-film-score"></a>
<a id="the-step-agreement-table"></a>
<a id="item-and-spirit-films"></a>
<a id="a-monster-cast-from-any-battle-state"></a>
<a id="waits-the-engine-does-not-run"></a>
<a id="the-seru-absorb-puff"></a>
<a id="the-battle-end-films"></a>
<a id="pueras-yellow-ease"></a>

| Page | Covers |
|---|---|
| [Running it](cast-sequence-oracle/running.md) | The driver's commands and caching, the output directory and every flag. |
| [The engine child's seeds](cast-sequence-oracle/engine-seeds.md) | The values the engine child copies from the saved state, and the ones it leaves out. |
| [Traces and diagnostic files](cast-sequence-oracle/diagnostics.md) | Why a traced recording does not score, the engine's diagnostic CSVs and the capture-class roll. |
| [What each side records](cast-sequence-oracle/recordings.md) | The retail probe's and the engine recorder's files, columns and the ghost trace. |
| [The player's timing](cast-sequence-oracle/play-clock.md) | The port on a play session's console timing against Mednafen recordings. |
| [Films on the port's own pace](cast-sequence-oracle/own-pace.md) | The battle films ranked by how far the port's own frame prices drift from retail. |
| [The camera](cast-sequence-oracle/camera.md) | The camera against the frame step and the camera channel of the report. |
| [The pairing rule](cast-sequence-oracle/pairing.md) | How engine ticks pair with retail frames, and the flip on a wait end. |
| [The random stream](cast-sequence-oracle/rand-stream.md) | How the engine is put on retail's random words, and how the logged words compare the two sides. |
| [The Seru set](cast-sequence-oracle/seru-set.md) | Reading the Seru films in three runs, the differences found, pass counts and Evil Seru Magic. |
| [The enemy set](cast-sequence-oracle/enemy-set.md) | The enemy set's recordings, the values set at a physical film's gate, and the remaining differences. |
| [The game clock and waits](cast-sequence-oracle/clock-and-waits.md) | The game clock, CD-seek waits and the waits the engine does not run. |
| [A monster's physical attack](cast-sequence-oracle/physical-attack.md) | The `--physical` film and a party strike's damage. |
| [The sound channel and the cue ratchet](cast-sequence-oracle/sound.md) | How cues are logged and matched, how to trace a missing cue, and the gate on the cue score. |
| [The image table](cast-sequence-oracle/image-table.md) | The per-film image table and how a low part is read. |
| [The strict score and the step agreement table](cast-sequence-oracle/strict-score.md) | The strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory. |
| [Films of the browser page](cast-sequence-oracle/page-film.md) | The play page filmed over the window's games, and its frames against the window's and retail's. |
| [Item, Spirit and harvested-state films](cast-sequence-oracle/other-films.md) | Films of items and Spirit turns, and a monster's cast from any battle state. |
| [The battle-end films](cast-sequence-oracle/battle-end.md) | Films that continue past the end of a fight, and the gate that checks them. |

## Reading the report

`report.md` starts with the mean score, the minimum and the number of excluded frames.
The sections after that are:

- **Segments.** One row per key (an action state or module phase), with retail's length
  in vsyncs, the engine's in ticks, the number of pairs and their mean. If the lengths
  differ, the port's timing is wrong there. If a segment is one tick long in the engine and
  much longer on retail, the engine is running that arm without its countdown.
- **Worst pairs.** The lowest-scoring scene pairs.
- **Strip.** The rows of `strip.png`, each `retail | engine | |diff|`: the worst pair of
  each of the worst segments, plus evenly spaced pairs, in time order.
- **Sound.** The cue score, the timing misses, and the cues that only one side has, with
  their segment key.
- **Strict score.** The pixel scores, the worst moments and the points where the `rand()`
  streams differ ([the strict film
  score](cast-sequence-oracle/strict-score.md#the-strict-film-score)).

The image mean does not show a difference in length. Pairs are taken on the game clock,
so a frame that runs a vsync long on one side does not change them. For a set's
wall-clock pace, sum `|retail vsyncs - engine ticks|` over the segments (`retail_len` /
`engine_len` in `report.json`).

`report.json` has every pair (retail vsync, shown vsync, engine tick, key,
offset, both states, class, `within`, `mae`, the pixel scores and pairing checks,
both lumas) for scripts.

## Limits

### The fight

The engine's fight is the one that `retail-compare` seeds for the state. A
state that it cannot image (a retail frame that is a fade) has no engine side. A forced
formation is retail-only ([the flag table](cast-sequence-oracle/running.md)).

### Before the module starts

The cast is dispatched from the first prompt, and not in
retail's turn order. Ground positions are carried over. Facing, status, HP already lost,
and the camera left by an earlier action are not, so the frames before the module takes
the camera (`0x28..=0x34`) can differ on framing alone.

### Timing

One tick is one vsync on the engine side. The engine's battle state machine is
not on retail's frame step, so a segment's length is compared in vsyncs of game time.
Retail's arms that count in passes (not in drained steps) run `step` times longer than the
pass count.

### Damage and random numbers

Damage and random numbers are not aligned unless `--rand-at` holds the stream on one
key ([the rand stream](cast-sequence-oracle/rand-stream.md)). Popups and HP readouts can
differ.

### Monster casts

A monster cast needs `--monster-pick`, unless the state already holds
the queued cast (`nivora_duel_pre_megaton_press`, the `*_pre_*` states that the pick probe
saved). Without it the probe writes the monster's queue on the first `0x0A`, and the
monster's own AI pick overwrites it in the pass that reads it ([a monster cast from any
battle state](cast-sequence-oracle/other-films.md#a-monster-cast-from-any-battle-state)).

The engine half (`LEGAIA_BATTLE_MONSTER_CAST=seat,spell,p;ground`) gives the monster the
round's first turn from the first prompt, so no pad input is needed. It places each slot
on the ground that retail's earlier actions left, and a walk-in body walks from there. The
turn spends the seat's initiative key, as a real pick does
(`World::dispatch_forced_monster_turn`). If the key stayed unspent, the Done band's re-pick
at `0x50` (`FUN_801DABA4`) would choose the same seat, its AI would store Attack into the
`+0x1DE` that the band's framing reads, and the `0x51` camera would leave the caster for
case `8` on its target.

### The target

The target has to suit the spell. A heal aimed at a monster seat parks the module (Orb
on seat `3` stays in its phase `9`), so pass `--target 0` for an ally spell. A party
caster's group codes are the player picker's (`0x801D1CF8`, `0x801D1D68`): `--target 9`
for every enemy (spell byte `0x64`), `--target 8` for the whole party (`0x24` / `0x26`). A
group offensive spell injected with `8` frames the band as a party-wide cast and scores
low on the framing alone. The probe quits on a park (`LEGAIA_PARK`, state and module phase
unchanged for `900` vsyncs) and the driver reports it.

### Special casts

An unlearned spell rolls a capped hit
([battle-formulas](../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned)).
The engine does the same, so popups match but read `9999`.

A cast that wipes the party has no Done band. Koru's Dead End Crisis (`0xA1`) with one member
standing runs its module phases `0..6` and leaves for the game-over flow. The probe reports a
park, and the engine's film, which stops on the Done band, runs until its time limit.
`--engine-frames N` stops it after `N` frames, past the last arm, and the arms pair as any
other cast's do.

A long cast is cut at `LEGAIA_MAX_SHOTS`, `4000` grabs in a run of `cast-sequence.py` and `1500` in
the probe on its own. At `--every 2` a film of 1500 is 3000 vsyncs, which ends inside the casts of
Juggernaut and most Ra-Seru. The rows of `summon-whole.txt` film those casts to the end, and the
report of [`capture-coverage.py`](capture-coverage.md#filmed-one-way) lists the films that stop early.

### Without a retail recording

`--engine-only` runs the engine half alone. The corpus's
`*_summon_mid_cast` states are mednafen captures that PCSX-Redux cannot load, but their
child commands seed the cast. This shows the engine's own segment lengths for the cast in
the fight that the corpus scores.

## See also

- [Retail comparison corpus](retail-compare.md) - one frame per save state, and the image metric
- [cast-module.md](../subsystems/cast-module.md) - the cast module's phases, which the pairing key follows
- [PCSX-Redux automation](pcsx-redux-automation.md) - the probe runner
