# Gate replay

The gate replay plays button presses recorded on the engine in the original game. A
recording cannot simply be played from start to end: the two sides reach a door or
close a dialogue page a few vsyncs apart, and every later press then arrives at the
wrong moment. The gate replay therefore works in *beats* and synchronises the two
sides again at each *gate* (a change of state such as a new scene). A difference stays
in the beat that caused it and can be measured there.

```bash
LEGAIA_FGL_ONLY=tetsu_spar LEGAIA_FGL_TRACE=1 LEGAIA_FGL_PIN_RETAIL=1 \
LEGAIA_FGL_RNG_SEED=0x1a1193df LEGAIA_DIAG_TICK_DIGEST=/path/digest.txt \
XMODIFIERS=@im=none cargo test -p legaia-engine-shell --profile release-test \
  --test integration full_game_ladder::part_b_ -- --nocapture --test-threads 1

scripts/ci/gate-replay.py s3_rimelm_freeroam --digest /path/digest.txt --until 3700
```

| Side | Piece | Reads or writes |
|---|---|---|
| Engine | `LEGAIA_DIAG_TICK_DIGEST` ([`host_trace.rs`](../../crates/engine-session/src/host_trace.rs)) | One line a session tick; the gates come from its `eng=`, `sc=`, `pl=`, `pg=`, `flow=` and `st=` words and the mode. The last session in the file is the pad pass |
| Retail | [`autorun_gate_replay.lua`](../../scripts/pcsx-redux/autorun_gate_replay.lua) under PCSX-Redux | Reads `plan.txt`, writes `gate_beats.csv`, `gate_replay.csv` and `gate_events.csv` |
| Report | [`gate-replay.py`](../../scripts/ci/gate-replay.py) | Cuts the beats, runs the probe, prints the table |

Output goes under `captures/gate-replay/`: it contains data from retail RAM and is not
committed. The replay is report-only, like the [walk film](walk-film.md).

Start the engine with the same random numbers as the state, or the RNG column cannot be
compared: read the state's `0x80009010` and pass it as `LEGAIA_FGL_RNG_SEED`.

Run the ladder as `full_game_ladder::part_b_` so that the digest contains only the two passes
of that segment, first the one that starts from set-up state and then the pad pass. The
unfiltered `full_game_ladder::` name also runs part C and writes gigabytes of other sessions
first. The last session is that pad pass;
check its line count against the log's `[pad] N frames`.

On a walk through encounter regions the two runs separate at the first fight that happens on
only one side, because the two `rand()` streams differ. To measure the field between the
fights, take the digest with `LEGAIA_FGL_NO_ENCOUNTERS=1` (the pad tier stays off the
random roll, like the seated tier) and pass `--no-encounters`, which keeps retail's setting
byte `0x8007B5F8` at `0`, the value at which `FUN_801DA51C` skips the roll.

## Beats and gates

A beat runs from one gate to the next. The engine's session is cut wherever one of
these changes between two ticks:

| Gate | Engine | Retail |
|---|---|---|
| `engaged=0/1` | `World::script_context_engages_player` | bit `0x80000` of `player+0x10`, player at `0x8007C364` |
| `battle=0/1` | `World::mode` is `Battle` | mode byte `0x8007B83C` is `0x15` (the context `0x8007BD24` stays set after the fight, so it is not used) |
| `scene=NAME` | `active_scene_label` | the name at `0x8007050C` |
| `warp` | player moved over 300 units (Manhattan) in one tick | the same, between two vsyncs |
| `page=N` | the open box's window reaching state `0x19` (the digest's `pg=`) | `_DAT_801F2734` reaching `0x19`; the Nth since the last gate that was neither a page nor a waypoint |
| `pos=X/Z` | a walk's turn: a d-pad change to another held direction, settled for 8 ticks, at least 96 units from the last turn | the player within 24 units of the spot (status `gate`), or past it (`passed`), or engaged first (`cut`) |
| `flow=XX:N`, `act=XX:N` | the Nth entry into a command surface (`World::battle.flow`: `0x1E`, `0x28`, `0x32`, `0x3C`, `0x46`, `0x50`, `0x5A`, `0x64`, `0x6E`, `0x78`) or the action start `0x0A` (`battle_ctx.action_state`) | the same bytes, `ctx[+0x06]` and `ctx[+0x07]`. Closes `cut` if the battle ends first |

The engaged, scene, warp, page and waypoint gates are not cut inside a battle, because the
field player record is not used there, and an engaged run shorter than three ticks
(`--min-dwell`) is a script pulse that does not pair with retail's pass grid.

For gates that have a current value, the probe checks that value and not the moment of change.
If the two sides reach two gates in a different order, the result is a beat of zero length and
the run does not stall. A warp is
latched and lapses after 30 vsyncs. Pages, prompts and action starts are counted, so a page
that only one side reaches affects one beat and not the rest of the run.

At a door, retail keeps the engaged bit set from the trigger to the arrival, and the engine's
word stays clear. If a retail engaged interval contains a warp, it is such a door and does not
count for an `engaged=1` gate; it ends when the bit is next cleared.

The engine's flow byte changes in the row of the press that caused it, so a flow gate
whose row carries a new press ends one tick later, so that the beat includes that press and
can repeat it if retail misses it.

Why waypoints: a retail walk and an engine walk differ by one step of movement at the start,
and doors and ledges depend on where the player is, so timing alone does not keep a walk on the
engine's path. Each turn is therefore a gate on position, and the next part of the walk starts
when retail is there.

## Replaying a beat

Each beat's pad rows are relative to its opening gate. A press is held at least two ticks
(`--min-press`) and at least one released tick follows it, so that repeated presses stay
separate. The engine's presses alternate one tick on and one tick off, which leaves no room for
this: every second press is dropped, and the result is two ticks on, two off. At the closing gate:

- **Retail reaches it first.** The beat ends and its remaining rows are dropped; the
  `drop` column counts the Cross presses among them.
- **Retail is late.** The rows have run out, so the beat waits. For a walking player only the
  beat's last d-pad direction stays pressed; when engaged or in a battle nothing is pressed.
- **A walk closed by a door or a talk comes up short.** Those gates depend on the position, so
  the walk ends by steering to where the engine's player was at the gate
  (`SEEK` in the plan, d-pad masks read off the engine's own walking). This is
  input the engine's log did not supply: each is a `synthetic_seek` row in
  `gate_events.csv` and counted in the `synth` column. On the spot with the gate still
  out, the beat keeps pressing its last direction, since a door or object fires on the
  step into it and the two walks finish that step a pass apart (`synthetic_push`, same
  count).
- **Retail is still waiting** after `--synth-after` vsyncs (90 by default, 30 when a
  page is already shown waiting) on an engaged beat, or on a battle byte that waits for
  input. An unclosed page or a prompt the replay's presses did not reach is the usual
  cause, so the probe presses Cross for two vsyncs every 30 vsyncs until the gate comes. Each is
  a `synthetic_cross` row and counted in `synth`. It marks a difference to investigate.
  Nothing is pressed while the action SM is running (`ctx[+0x06] = 0xFF`) or on the flow's other
  bytes, where no menu reads the pad.
- **A battle press had no effect.** A beat closing on a `flow` or `act` gate, whose rows
  have run out while the command flow sits on a byte that waits for input (`0x1E`, `0x28`,
  `0x32`, `0x3C`, `0x46`, `0x50`, `0x5A`, `0x64`, `0x6E`, `0x78`), repeats its last logged
  press until the byte moves: a two-vsync pulse every 8 vsyncs, none within 18 vsyncs of the
  byte's last move (a surface ignores the pad for that long after it opens). The arts entry
  `0x50` takes a run of presses, so there the beat's timed rows are skipped and the pulses
  replay its logged presses in order (a run of one press counting once), then keep the last. Each pulse is one `synthetic_repulse` row, with the press and
  the byte it found, and one count in `synth`. A beat adds at most `--repulse-max` pulses
  (16 by default, 0 for none); once they are spent the synthetic Cross above applies, then
  the timeout below.
- **The gate never comes.** After `--max-wait` vsyncs (1800 by default) the run stops with
  status `timeout`, and nothing after it is measured.

## Reading the table

| Column | Meaning |
|---|---|
| `E`, `R`, `gap` | The beat's length in engine ticks, in retail vsyncs, and `R - E` |
| `wait`, `drop`, `synth` | Vsyncs that retail waited after the pad rows ended, Cross presses dropped, synthetic inputs |
| `pos diff` | Retail minus engine player `x,z` at the closing gate; `-` in a battle |
| `E rng`, `R rng` | Draws of the `rand()` LCG over the beat; a `+Nj` suffix counts values the LCG cannot reach, which means that the seed was set again or overwritten |

A beat with a small gap and a matching position means that the two sides agree in that beat,
even if earlier beats differed. A gap comes from its own beat.

A second table, `page waits`, has one row per page gate: the tick the engine's `pg=` reached
`0x19`, the vsync retail's pager state `_DAT_801F2734` did, their difference (`delta`, which
carries the drift of the beats before it) and the part this page added (`step`, the beat's
own `gap`).

<a id="what-the-town01-run-shows"></a>

## The town01 run

- At a door, retail keeps the player's engaged bit set from the trigger to the arrival
  (`s3_rimelm_freeroam`, the door at vsync 169 onwards).
- During the talk to Tetsu, retail's engaged bit stays set from the first page to the last.
- At the start of a battle, retail's command flow goes through `0xFD -> 0x00 -> 0x0A -> 0x0B ->
  0x14 -> 0x1E` before the first round prompt.
- The action SM passes through state `0x5A` after every action on retail, between two
  actors of one round as well as at a round's end, so the replay gates the prompt on
  the command flow's `0x1E` rather than on `0x5A`.
- A press held for one vsync can fall between two of retail's game passes and be lost,
  so the replay holds every press at least two ticks by default
  (`--min-press`; `1` replays the log as written). With one-tick presses two of the
  talk's page turns wait for a synthetic Cross, and the first round prompt misses all six
  logged Cross presses until a synthetic one comes. With two-tick presses, those pages close on
  the logged presses and the prompt continues on a logged Cross after 20 vsyncs.

- Up in the ring opens the item window on retail as on the engine: in `0x28` Up stores
  `0x3C` (`0x801D1364`), and only Left or confirm reach the attack-mode prompt `0x78`
  (`0x801D152C..0x801D1608`). From `0x78`, cancel goes back to `0x28`, Right to the arts
  entry `0x50`, and Left or confirm to the target cursor `0x5A`.
- Both sides ignore the ring for about 16 ticks after entering it. If repeated presses are
  merged into one long press, retail sees a single press, which comes before `0x28` and is lost.
  For this reason a released tick follows each press.

With a gate on every menu of the battle, the fight replays to its end. On both sides, every
battle menu ignores the pad while it slides in ([the stepper's return](../subsystems/battle-hud/round-glides.md#the-steppers-return-holds-the-pad)):
the engine acts on input on the eighteenth tick after the flow byte changes. Retail runs one
pass every two vsyncs and acts about two vsyncs later.

| Surface entered | Engine ticks to the next surface | Retail vsyncs to the next surface |
|---|---|---|
| `0x1E` round prompt, `0x28` ring | 17, 18 | 20, 20 |
| `0x78`, `0x5A`, `0x6E` | 18, 18, 18 | 20, 20, 20 |
| `0x3C` window, `0x64` target confirm | 18, 18 | 20 to 22, 20 |
| `0x50` arts entry | 18 | 20 |
| `0xFE` armed, to the action start | 18 | 20 |

The arts entry accepts the arrows after that delay, and the replay spaces them by the repeat
rule. With the engine's timing retail missed some of the arrows, so the replay uses its own.

A round's actions run the same states on both sides for the same time, except at the end of
each: `0x51` takes 62 ticks on the engine and 76 vsyncs on retail, and retail then goes to
`0x5A` where the engine goes to `0x00`. The states for items (`0x3E..0x40`) and for Spirit
(`0x47..0x48`) are shorter on the engine, and a strike's `0x20` varies with
the swing, which comes from different draws: the two `rand()` streams differ from the first
round on, and so do the HP changes.

Retail's first-round box waits for a press and closes after a time without one, as does the
last box of the fight. With no Cross, retail spends 364 vsyncs in `0x14` and 427 in `0xC8`
before the fight ends (360 for the last box and 67 for the teardown). A press skips the 360 on
both sides. The end of the fight stores `0xC8` over the round start, and the engine's flow
stays on `Idle` there, with no prompt. The replay's last prompt gate therefore closes as `cut`,
which is correct and not a stall.

The damage calculation matches on both sides: the thirteen melee hits read off
`FUN_801EC3E4` in this fight, fed through `physical_rolls` with retail's stats and the
same `rand()` draws, give retail's `raw` and `guard` on every hit
(`physical_rolls_match_retail_hits_with_retail_rolls`). The two sides' damage differs only
where the rolls and the swing counts differ, and those depend on the random numbers.

See also [`full-game-ladder.md`](full-game-ladder.md), [`walk-film.md`](walk-film.md),
[`pcsx-redux-automation.md`](pcsx-redux-automation.md).
