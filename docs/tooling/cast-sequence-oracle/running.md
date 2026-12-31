# Cast-sequence oracle: running it

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the driver's commands and caching, the output directory and every flag.

```bash
# first run: retail capture (an emulator run, a few minutes), engine seed, engine run, score
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu

# after an engine change: rebuild, re-run only the engine side and the score (seconds)
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu --engine-only

# re-score cached recordings with another lag rule
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu --score-only --retail-lag 4
```

To record several casts, use
[`cast-sequence-batch.py`](../../../scripts/ci/cast-sequence-batch.py) with a file of
`<name> <arguments>` lines. It makes the retail recordings in parallel (`--jobs`), then
runs the engine one cast at a time, or `--engine-jobs` at once (`film-cues.py --gate --jobs` and
`battle-end-films.py --engine-jobs` pass it on). A retail recording runs in a
[headless](../pcsx-redux-automation.md#headless-runs) emulator at 1x (`--window` opens a
window) and holds no display lock.

Two recordings of one cast are not byte-identical, with or without a window ([why, and
what does
hold](../pcsx-redux-automation/setup.md#a-recording-is-not-byte-repeatable-at-any-speed)).
A difference smaller than the gap between two retail runs is noise. The approach of a
`--monster-pick` run also varies: a slip of one vsync moves the CROSS taps before the pick,
so the inject can come a round later. From its begin, the cast keeps its action path and
cues, and the engine side takes its ground from the recording.

## Caching

Each stage is reused until something it depends on changes:

- The retail recording is kept until `--recapture`, and the seed's child command until
  `--reseed`.
- The engine recording is kept while `engine-key.txt` matches a hash of the binary, the
  child's `LEGAIA_*` environment and arguments, the files those name, and the disc.
  `--engine-only` with nothing changed therefore only computes the score. `--rerecord`
  forces a new recording.

The score runs on several threads, and the report does not depend on how many.

## Output

The output defaults to `captures/cast-sequence/<state>_<spell>/` (gitignored).
It holds `retail/` (the probe's frames and `meta.csv`), `rc/` (the
retail-compare child command the engine run is built from), `engine/` (the
recorder's frames and `meta.csv`), `engine-cmd.txt` (the engine child's
environment and arguments, to re-run by hand), and the products: `report.md`,
`report.json` and `strip.png`. All of these contain retail pixels or RAM, so keep
the directory out of the repo.

The driver builds `legaia-engine` with `engine-shell`'s `oracles` feature:
`cast-sequence-score` and the recorder's frame shots exist only in that build,
and a binary built without it writes `meta.csv` but no `e_<tick>.png`.

## Flags

### Choosing what to film

Both sides unless the row says otherwise.

| Flag | Effect |
|---|---|
| `--caster <seat>` | Seat whose queued action is rewritten (default `0`; `255` = whichever party seat acts first). A seat `>= 3` is a monster: the engine side then seeds `LEGAIA_BATTLE_MONSTER_CAST` |
| `--target <seat>` | Target seat (default `3`); `8` is the whole party, `9` every monster |
| `--item <id>` / `--spirit` | Film a party member's battle item or Spirit turn instead of a spell: the probe writes category `1` or `4` and the commit clip `+0x1E7`, and the engine seeds the same action ([item films](other-films.md#item-and-spirit-films)) |
| `--run` | Film a run, a party member's or with `--monster-pick` a monster's ([Run films](other-films.md#run-films)). |
| `--every <n>` | Retail vsyncs between frames (default `2`; the engine records every tick) |
| `--battle-end <vsyncs>` | Both sides: film through the battle's end and this many vsyncs of the field after it ([the filming the end of a battle](battle-end.md#the-battle-end-films)). Retail records on the breakpoint core, and `--tail` is the cap (`3000` by default here) |
| `--end-presses <spec>` | With `--battle-end`, both sides: `<anchor>+<vsyncs>:<BUTTON>[:<hold>]` presses, comma separated, each counted from `s` (the end signal), `r` (the results frame), `x` (the battle's exit) or `f` (the field's first vsync) |
| `--run-away` | With `--physical --battle-end`, from a state on the round prompt: both sides pick Run until the roll is granted, and the film starts on the run band's wait `0x65` |
| `--party-hp <hp>` / `--level-up <chars>` | Both sides, RAM pokes on retail's: every standing member's HP from the cast begin (`1` lets one strike wipe a lone member); roster slots (`0` Vahn, `1` Noa, `2` Gala) whose experience stands one short of the next level, so the win levels them on the results frame |
| `--learned <level>` | Both sides: the spell sits on the caster's list at this level. Off the list `FUN_801DD864` reads list slot `0x20`, and level `0` wraps into a capped hit ([the summon roll](../../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned)), so use this for a damage measurement |
| `--monster-hp <hp>` | Both sides: every living monster's HP from the cast begin, so a cast's whole damage shows in the HP columns. HP feeds the defender roll (`hp >> 8`) and a monster's own swing, so keep the value low. It is written after the monster's turn |
| `--guard <seats>` | Engine: party seats in the Spirit stance when the cast starts (`LEGAIA_BATTLE_GUARD`; `-` = none). Defaults to the probe's `guard=` (the seats at `+0x1DE == 4` on cast begin), and for a recording without that field to the state's own stance unless the run is `--monster-pick` |
| `--monster-pick` | Retail: with `--caster 3..7`, the cast replaces the monster's action just after its AI has chosen one (a breakpoint on `0x801DAF50`, see [a monster cast from any battle state](other-films.md#a-monster-cast-from-any-battle-state)), so any battle state that reaches the monster's turn can record any spell for which the monster has an animation clip. Runs on the breakpoint core, several times slower |
| `--cast-queue <hex,..>` | Retail, with `--monster-pick`: the bytes behind the spell at `+0x1E0` (clip, shot, `ff`). A pick that was not a cast leaves no terminator there and `0x2A` parks on it; read the bytes off a capture of the same cast (`battle_korb2_aluru_cannon_mid_cast` holds `3F 09 0E FF`) |
| `--formation <bytes>` | Retail only: overwrite the formation row `FUN_801DA600` returns. The engine cannot place the same monsters, so a forced formation compares different fights |
| `--save-inject` | Retail: keep the whole emulator state one vsync past the inject (`retail/state_inject.rawsstate`), a pre-cast state that replays the cast on the fast core with a plain `--caster` |
| `--allow-patched` | Measure a state whose manifest entry carries `resident_patch` (refused by default: retail states only) |

### Stages and scoring

| Flag | Effect |
|---|---|
| `--recapture` / `--reseed` / `--rerecord` | Re-run the retail capture / the retail-compare seed / the engine recording instead of using the cache |
| `--retail-from DIR` | Use a finished recording (relative to the repo root) as `retail/`, symlinked; a film set line names its recording this way, and `--recapture` is ignored beside it |
| `--engine-env K=V` | Extra environment for the engine child |
| `--sound-tolerance <n>` | Sound channel: ticks a cue still matches at (default `6`) |
| `--actions <n>` | Score the round's first `n` actions instead of the film's own alone; `--tail` has to cover them ([one action, or several](camera.md#one-action-or-several)) |
| `--no-sound` | Engine: keep the child's `--no-audio`, so no audio director and no `sfx.csv` |
| `LEGAIA_CAST_SEQ_EXE=<path>` (environment) | Score another `legaia-engine` build without rebuilding the tree's |
| `LEGAIA_FILM_LIBRARY=<dir>` (environment) | Both sides: a save library other than `saves/library`, for a state not yet registered there. It must hold every state the batch names |

### Retail traces

Each of these adds a file under `retail/`. A flag marked *breakpoint core* runs on the emulator's slower core.

| Flag | Effect |
|---|---|
| `--watch <addr,..>` | Retail: each store into these bytes with its pc, `ra` and registers to `retail/watch.csv` (breakpoint core): use it to find the writer of a seat's rate, for example. `sN+0xOFF` names pool slot `N`'s actor plus `OFF` (`s1+0x34`, a seat's live x), armed on the first frame the slot holds an actor |
| `--hit-trace` | Retail: each melee hit's `rand()` seed word to `retail/hits.csv` (breakpoint core), read at the head of `FUN_801EC3E4`'s hit body (`0x801EC5A8`); `--strike-deal` deals these words in place of the spark-burst reading ([a monster's physical attack](physical-attack.md)) |
| `--hit-trace` block columns | The same recording's `hits.csv` also carries each hit's block-roll inputs (both sides' SPD `+0x164` and ATK `+0x158`, `ctx[+0x6D2]` / `+0x6D4`, the defender's category, clip, block entry and juggle window), and `blocks.csv` the two rolled sides and the verdict at `0x801EC878`; `LEGAIA_DIAG_BLOCKS=1` (through `--engine-env`) prints the engine's |
| `--hit-trace` damage columns | `damage.csv`: each landed hit's roll, its inputs at the attacker draw's delay slot (`0x801ECE7C`: folded ATK `s0`, defence half `s1`, scalar index `sp+0x18`, juggle `ctx[+0x0A]`, approach terms, attacker HP and clip) and the two rolled sides `s0` / `s1` at the guard ladder's head (`0x801ED5CC`), whose difference is the numeral; `LEGAIA_DIAG_DAMAGE=1` prints the engine's ([a party strike's damage](physical-attack.md#a-party-strikes-damage)) |
| `--ribbon-trace` | Retail: each streak-ribbon call `FUN_801E1D98` to `retail/ribbons.csv` (breakpoint core), read at `0x801E1E4C` past its billboard projection: the seed word, the caller, the anchor trio, the four projected corners and the GTE view (`R`, `TR`, `OFX`, `OFY`, `H`), the inputs a ribbon's segment count and so its `rand()` draws read |
| `--popup-trace` | Retail: each damage numeral `FUN_801DF6B8` projects to `retail/popups.csv` (breakpoint core), read at `0x801DF820`: the ring timer, the projected corners, the ordering-table depth and the GTE view |
| `--ghost-trace` | Retail: each after-image ghost the draw tick's walk `FUN_80049348` draws to `retail/ghosts.csv` (breakpoint core), a row per `jal 0x80048A08` at `0x8004950C` with the frame counter, the ring depth, the seat, the ghost's ring pose and the live ring slot 0 ([the ghost trace](recordings.md#the-ghost-trace)) |
| `--range-trace` | Retail: each call of the range law `FUN_8004E2F0` to `retail/range.csv` (breakpoint core): its caller, the attacker's live pair and the target's live pair, body pair, heading, node cursor and clip, the inputs a walk-in's reach poll reads |
| `--wrapper-trace` | Retail: each capture-class damage roll to `retail/wrappers.csv` (breakpoint core): at the entry of `FUN_801DD4B0` / `FUN_801DD6B4` the power, slots, seed word and the stat words the rolls read, then the two roll words `sp+0x18` / `sp+0x1C` before and after the finisher ([a roll against retail's](diagnostics.md#a-capture-class-roll-against-retails)) |
| `--gte-at <va,..>` | Retail: the GTE control registers each time one of these routines is entered, to `retail/gte.csv` (breakpoint core): useful for a routine that projects through a matrix it did not load |
| `--rand-callers` | Retail: a breakpoint on the `rand()` thunk `FUN_80056798`, each draw's `ra` and the seed word it steps from to `retail/randcall.csv` (breakpoint core); engine: each draw's call site to `engine-randcall.csv` (`LEGAIA_DIAG_RAND_CALLERS`). Matched by seed word, they show which routine took each word ([who drew each word](rand-stream.md#rand-callers)) |
| `--sfx-callers` | Retail: breakpoints on the cue producers `FUN_80035B50` / `FUN_80035BD0`, the battle router `FUN_8004FE5C` and the dispatcher `FUN_8004FCC8`, each call's `a0` / `a1` / `ra` to `retail/sfxcall.csv` (breakpoint core). Shows the caller of a cue |
| `--voice-log` | Retail: every SPU key-on with its registers to `retail/keyon.csv`, and the score's volume, tempo and duck to `retail/seq.csv` (breakpoint core); the engine child writes the same two ([SPU key-ons](sound.md#voices)) |
| `--gpu-cost` | Retail: `gpu.csv`, per vsync the frame-cost words `gp+0x3A8` / `gp+0x3AC`, the ring's newest entry, the GPU draw-time model of the table the GPU was handed last (`lib/probe/gpu_cost.lua`, draw and DMA in hblanks, polygons) and the PC and `ra` at the vsync; [`frame-cost-agreement.py`](../../../scripts/ci/frame-cost-agreement.py) scores it ([a real console's frame cost](../../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)) |
| `--cd-trace` | Retail: `cd.csv` (breakpoint core), each libcd command call (`FUN_8005CF80` / `FUN_8005D0B8` / `FUN_8005CCB4`, the command, its first parameter byte, `ra`), CdSync's entry and return, the response dispatcher `FUN_8005DAB0`'s entry, interrupt causes, callbacks and exit, every exception at `0x80000080`, and the frame's `VSync(n)` return and CPU-done marks, each with the CPU cycle; `LEGAIA_CD_MARKS=hex,...` adds a `mark` row at each listed instruction, to split a frame between routines. [`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py) prices each frame's CD interrupt time ([the CD stop watch](../../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)) |
| `--retail-parts` | Retail: `parts.csv`, every live move-VM part per vsync (`+0x10`, colour word, level, draw kind, `+0x5A`, `+0x9E`, packed colours, `+0xB4..+0xBA`, the position halfwords `+0x14..+0x18`, scale, `+0x52`, `+0x9C`, UV / tpage / CLUT, H / S / V adds, view depth `+0x34`, `+0x7A`, `+0x6D`, `+0x42`, the rotation banks `+0x24..+0x28`, the draw-kind-4 phase `+0xC8` and its rate `+0xCA`): the retail half of `LEGAIA_DIAG_CAST_PARTS`. Beside it `fxpool.csv`, every live child of the effect pool `_DAT_8007BD30` (slot, frame count, cursor, position `>> 8`): where the 2D sprites, a burning body's puffs among them, sit; and `tint.csv`, each pool slot's tint words (`+0x04`, `+0x0C`, `+0x21C`, `+0x21F`) and the Arts banner's `ctx[+0x28B]` / `+0x28C` |
| `--fx-spawns` | Retail: `fxspawn.csv` (breakpoint core), every call into the effect pool's entry `FUN_801DFDF0`, its spawn API `FUN_801DFDF8` and the prototype seat `FUN_80050ED4`, in call order, with `a0..a3`, `ra` and the `rand()` seed word: which caller placed which effect, and in which order; engine: each effect master's id, position and angle to `engine-fxspawn.csv` (`LEGAIA_DIAG_FX_SPAWNS`) |
| `--pose-objects` | Retail: `pose.csv` (breakpoint core), at each burning-body emit (`0x8004A61C`) on the summon creature, its cursor, live pair, facing and decoded object table; `LEGAIA_DIAG_CAST_PARTS` writes the engine's `pose.csv` from `stream_pose` |
| `--body-decode` | Retail: `decode.csv` (breakpoint core), each seat's body-pair store in the draw's decode `FUN_8004998C` (`0x8004A5FC`, after the `+0x3C` / `+0x40` stores): clip, node cursor, the pose centroid the store rotated, facing, live and body pairs. The pose a range law or separation pass reads next pass. `body.csv` carries the target's facing `+0x46` as `tfacing` on both sides |
| `--prim-calls` | Retail: `primcall.csv` (breakpoint core), each prim dispatcher entry with its word, level, caller and first group words, and each cued leaf. Shows whether a part reached the dispatcher, and by which leaf |

### Retail environment

| Flag | Effect |
|---|---|
| `LEGAIA_PRESS_UNTIL=<vsync>` (environment) | Retail: tap CROSS through the party's command input until this vsync (default `600`). A three-member party or a long opening needs more before the monster's turn comes round |
| `LEGAIA_PARK=<vsyncs>` (environment) | Retail: how long the action state and the module phase may stand still before the probe calls the cast parked and quits (default `900`). Fatal Decision (arm 6 holds `1202` vsyncs) needs `1500`. A `--physical` film defaults to `2400`, because a Miracle Art takes longer than `900` |
| `LEGAIA_POKE32=addr=value,...` (environment) | Retail only: words the probe writes at the inject. A capture-class module that forks its choreography off RAM rather than the action id needs it: PROT 0946's arm 0 takes Big Wave's branch only while the caster's latch `0x801C8FE0 + (seat + 1) * 4` is set, so a seat-0 cast of `0x56` needs `0x801C8FE4=1` and otherwise records Call Wave |

### Values the engine takes from the recording

These make the engine start from, or follow, a value of the recording, so that a difference in that value does not hide other differences (a *harness seat*). Nothing in the game uses them.

| Flag | Effect |
|---|---|
| `--rand-track` | Engine: set the `rand()` word at the start of every module-band pass to the word at the end of retail's previous frame (`LEGAIA_CAST_RAND_TRACK`, [the rand stream](rand-stream.md)). A harness seat |
| `--rand-force` | Engine: start every pass of the film on the same `rand()` word as retail's pass ([the rand ledger](strict-score.md#the-rand-ledger)). A harness seat |
| `--retail-steps` | Engine: run on the recording's own frame steps (`LEGAIA_CAST_STEP_TRACK`, `RetailStepTrack`), frame by frame under each key. A harness seat: the differences that remain do not come from the frame's cost ([the camera against the step](camera.md#the-camera-against-the-step)). Each pass is still priced and the push undone (`BattleState::shadow_cost`), so the engine's `meta.csv` holds both pricings of each pass beside the recording's steps: `pushes`, `p_leaf`, `p_derived`, the derived terms in cycles (`d_units`, `d_parts`, `d_walker`, `d_extra`, `d_irqs`) and `p_pushed` |
| `--rand-at <st7>:<phase>` | Engine: set the world `rand()` stream to retail's seed word under this cast key (`LEGAIA_CAST_RAND_SEED`, [the rand stream](rand-stream.md)). `--rand-at 0x70:3` on Gigaton Press gives arm 3's pass retail's sixteen rock picks |
| `--no-cast-rand` | Engine: a spell film starts the cast on the replay's own `rand()` stream. By default the stream is set to retail's word at the start of the cast ([the cast-begin seat](rand-stream.md#the-cast-begin-seat)) |
| `--no-body-seat` | Engine: a spell film leaves the other bodies' clip cursors on the replay's own at the cast begin instead of retail's begin row ([what each side records](recordings.md)) |
| `--no-end-rand` | With `--battle-end`, engine: keep the replay's own `rand()` stream at the end signal instead of standing retail's word on it |

### Engine clock options

These change how the engine prices its frames and are not harness seats.

| Flag | Effect |
|---|---|
| `--console-cd` | Engine: price a voice clip's CD stop watch at a console's response time (`LEGAIA_BATTLE_CD_TIMING=console`, the players' timing). Without it the film runs the engine's default PCSX-Redux timing, the machine the recordings ran on ([the CD stop watch](../../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)) |
| `--gpu-cost-step` | Engine: a battle pass's ring entry is `max(cpu, gpu)`, the GPU half priced over the frame the window drew last (`LEGAIA_BATTLE_GPU_COST=1`, `WorldToggles::battle_gpu_cost_step`, opt-in). Not a harness seat: it changes the engine's own clock ([the engine's GPU source](../../subsystems/battle-stage-camera/frame-cost-gpu.md#the-engines-gpu-frame-step-source)) |

### Engine child variables

The driver sets these for the engine child. They are listed for running the child by hand from `engine-cmd.txt`.

| Flag | Effect |
|---|---|
| `LEGAIA_BATTLE_MONSTER_CAST=seat,spell,p,t<target>` (engine child) | The driver passes `--target` as `t<seat>`, so a single-target cast lands on retail's victim; a group target (`t8` the party, `t9` the enemy row) is carried as the group code (`BattleState::forced_monster_group`) |
| `LEGAIA_LEADIN_TABLE_COST=1` (engine child, beside `LEGAIA_BATTLE_POLY_COST=1`) | Engine: price the replay's lead-in on the action-state table, with the command surfaces' frames unpriced, and raise the polygon census and the surfaces' pricing where the film starts (the capture's gate, or the cast begin), so a census-priced film reaches its gate on the round a table-priced one does. A harness seat ([the film's lead-in](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `LEGAIA_LEADIN_SPAN_LAW=1` (engine child) | Engine: run the replay's lead-in on the default one-vsync overrun and raise the span law where the film starts, the same hold for the law's longer frames: under the law in the lead-in, `battle_korb2_warhalf_strike`'s replay (and Gilium's, Slippery's and Topaz's) wins its fight before its gate. A harness seat ([the film's lead-in](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `LEGAIA_LEADIN_SEEK=1` (engine child, the driver's default) | Engine: wait out the battle voice's seek ahead of every action of the lead-in, where the drive otherwise finds it over ([the film's lead-in](../../subsystems/battle-stage-camera/frame-cost-lead-in.md#voice-seek-in-the-lead-in)). A harness seat |
| `LEGAIA_FILM_COST_RING=e0,..,e15;cursor` (engine child) | The recording state's frame-cost ring, which the driver reads off the state for a film no `LEGAIA_BATTLE_COST_RING` seeds; under `LEGAIA_LEADIN_TABLE_COST` the film's opening pass is priced again on the census from it. A summon filmed after a strike opens on the ring its recording shows, not the save's. A `--physical` film whose save stands on a frame boundary takes it with the cursor a push back ([a save on a frame boundary](rand-stream.md#a-save-on-a-frame-boundary)). A harness seat ([the film's lead-in](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `LEGAIA_FILM_COIN=coin@vsync,..` (engine child) | The attack camera's track coin `ctx[+0x26D]` through the recording, dealt from the gate (or, on a spell film, from the cast begin) where no `--strike-deal` carries it; the driver sets it whenever the recording has the `coin` column ([the track coin](enemy-set.md#the-track-coin-on-a-film)). A harness seat |
| `LEGAIA_FILM_YAW=<counter>` (engine child) | A `--physical` film's action yaw counter `ctx[+0x6DA]`, read off the state and stood on the camera at the gate (`--no-state-yaw` leaves the replay's own) ([the yaw counter](enemy-set.md#the-yaw-counter-on-a-physical-film)). A harness seat |
| `LEGAIA_DIAG_FILM_SCORE_STATE=<.sstate>` (engine child) | The recording's state, which the driver names so the child seats the score's calcs on the state's own position from the film's first tick: the grounded battle frame cost charges each vertical blank the notes the score keys in it ([score calc](../../subsystems/battle-stage-camera/frame-cost-grounded.md#a-blanks-score-calc)). `LEGAIA_DIAG_FILM_SCORE_SHIFT` moves the seat by whole vblanks, a probe. |
| `LEGAIA_DIAG_FILM_SCORE_SHIFT=<n>` (engine child) | Whole vblanks to move that seat by. A recording that plays its state on before the filmed action opens takes `1 - cast`, the `cast` of its `retail/done.txt`. |
| `LEGAIA_DIAG_FILM_APPROACH=<attack>,<guard>` (engine child) | A `--physical` film's block-roll approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]`, read off the state and stood on the battle at the gate (`--no-state-approach` leaves the replay's own) ([the approach terms](enemy-set.md#the-approach-terms-on-a-physical-film)). A harness seat |
| `LEGAIA_DIAG_FILM_TARGET_RING=<four slots>` (engine child) | A `--physical` film's recent-target ring `0x8007BDBC`, read off the state and stood on the battle at the gate: the monster picker redraws a target the ring holds, so state `0x50`'s draws follow it. A harness seat |
| `LEGAIA_DIAG_FILM_TURN_KEYS=<seven keys>` (engine child) | A `--physical` film's initiative keys `+0x16C`, read off the state and stood on the seats at the gate ([turn keys](engine-seeds.md#turn-keys-at-the-gate)). A spell film seats them on the cast begin where the recording kept that vsync's RAM. A harness seat |
| `LEGAIA_DIAG_FILM_TURNS=<round>;<7 agl>;<3 commands>;<3 ap>` (engine child) | With `--actions`, the rest of the round read off the state ([the rest of the round](engine-seeds.md#the-rest-of-the-round)) |
| `LEGAIA_DIAG_FILM_CUE_RING=<id>:<countdown>,..` (engine child) | The sound cue ring's four slots of a `--physical` film's state, stood on the host's ring at the gate ([the cue ring](engine-seeds.md#the-cue-ring-at-the-gate)). A harness seat |
| `LEGAIA_DIAG_FILM_MONSTERS=<element>:<stolen>:<took>,..` (engine child) | Per monster seat of a `--physical` film, the record copy's element and the stolen band's cells, read off the state and stood on the seats at the gate ([elements and loot](engine-seeds.md#elements-and-stolen-items-at-the-gate)). A harness seat |
| `LEGAIA_BATTLE_COST_RING=e0,..,e15;cursor` (engine child, from the still) | The state's ring, which the gate seats after its own pass has pushed; the driver adds the push of the frame the state was saved inside, read off the recording (its first frame-counter bump past the state's, `0x8007B798`, and that row's `cost`), since the seat overwrites the engine's gate push, and without it every entry ages out a pass after retail's (Ironhead's step falls `3` to `2` a pass late). A harness seat |
| `LEGAIA_SEAT_DRIVE_SEEK=<vsyncs>` (engine child) | Every seek of the cast drive takes this many vsyncs in place of the modelled law; the driver passes `2` ([the drive seek seat](clock-and-waits.md#the-drive-seek-seat)) |
| `LEGAIA_SEAT_CREATURE_RESTAGE=1` (engine child) | The state's bare creature seat holds a stage bump an earlier cast of its battle left (`+0x1DC` bit 0 of seat 7), which the next creature's first tick commits on ([the golem's rate](../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)). The driver reads the byte off the recording's state and sets it; the replay's fresh fight has played no such cast |
| `LEGAIA_SEAT_VRAM_RECTS_LEAD=<vsyncs>` (engine child) | The vsyncs from the state's instant to the recording's first row, where the seeded VRAM rects land: each seeded rect a live every-pass stage scroller animates is rolled on by them ([Doomsday's backdrop](image-table.md#a-low-part-shared-by-many-films-is-the-steps)) |
| `LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP=<vsyncs>` (engine child) | The shortest pass of that lead (default `2`): a scroller whose period is under it fires on every pass and is rolled on ([a state saved ahead of its cast](engine-seeds.md#a-state-saved-ahead-of-its-cast)) |
| `LEGAIA_SEAT_CAST_MONSTER_HP=<hp>` (engine child) | With `--monster-hp`: a monster the write lowers takes the HP on the recording's first pass, and stands on the state's HP till then |
| `LEGAIA_SEAT_VRAM_RESIDUE=<file>` (engine child) | The strips of the battle intro's field capture that the recording's state holds in the party's texture pages, stood ahead of the battle's uploads ([the capture](engine-seeds.md#the-capture-left-in-the-party-pages)). A harness seat |
| `LEGAIA_SEAT_BODY_PAIRS=slot:x:z[:y],..` (engine child) | A `--physical` film's body pairs `+0x3C` / `+0x40` as the state's RAM holds them, with the display height `+0x3E`, on engine slots, seated on the gate: the pass the gate opens reads them before the draw decodes the seated poses ([the Ogre's shot](image-table.md#a-capture-modules-arm-frames-on-the-states-body-pair)). Not on a state in `0x15..=0x20`, whose attacker re-faces on its own pose. A spell film takes them on the cast begin off that vsync's kept RAM ([a cast film needs that image](enemy-set.md#the-image-at-the-cast-begin)) |
| `LEGAIA_SEAT_STAGE_CYCLERS=x:y:w:h:H:S:V:rH:rS:rV:gate:pc:wait:l88:l8a:c8c:c8e:lead[:texels][,..]` (engine child) | The mode-3 HSV cyclers the state holds armed, read off the nine move-VM lists at `0x8007C34C`: rect, adds, rates, gate, the program's place, the vsyncs to the cast begin and the inline capture ([Doomsday's backdrop](image-table.md#a-low-part-shared-by-many-films-is-the-steps)) |
| `LEGAIA_SEAT_CYCLER_STEP=<vsyncs>` (engine child) | The recording's first frame step, which a seeded cycler's lead runs at when the recording kept no RAM image at the cast begin |
| `LEGAIA_SEAT_SEED_MP_UNPAID=1` (engine child) | The seeded cast has not paid its MP: the seed credits no price back, and the `0x28` debit wraps on the state's MP as retail's does ([the caster's MP](recordings.md#the-casters-mp)). The driver sets it on every non-physical film |
| `LEGAIA_SEAT_SIDEBAND_SEEK=<vsyncs>` (engine child) | The recording drive's seek into the first `summon.dat` slot; the driver passes `0` ([the side-band read](clock-and-waits.md#the-side-band-reads-seek)), `--engine-env` overrides it |
| `LEGAIA_SEAT_RECOMPILER=1` (engine child) | The recording was made on PCSX-Redux's recompiler, by its own log, whose clip polls take a smaller share of the time than the interpreter's ([the share](../../subsystems/battle-stage-camera/frame-cost-grounded.md#polls-share-of-the-time)) |

### Step tracks

A `--retail-steps` track counts from the cast's begin: a Seru recording opens on the round
before it, whose Done band shares the keys `0x50` / `0x51`. A pass that outlasts its step under a
side-band read is marked `late=n`, and the read's clock takes the vsyncs
(`RetailStepTrack::late_vsyncs`). A pass that outlasts its step by its own work is marked
`over=n`, and runs its step and those vsyncs (`RetailStepTrack::last_over`). The driver reads the
marks off the recording ([the
rule](../../subsystems/battle-stage-camera/frame-cost-summon-films.md#frames-that-outlast-their-step)).
A Mednafen track timed off `VSync`'s return
([`vsync-step-track.py`](../../../scripts/mednafen/vsync-step-track.py)) carries the same mark.

`wall=n` marks a frame that outlasted its step on the recording's wall clock. The film spends the
step alone on it, and the modelled drive takes the `n` vsyncs off the clip it is playing
(`RetailStepTrack::take_wall_vsyncs`). Vsyncs already marked `over=n` are left out of it. Neo Star Slash's capture arms run six to fifteen vsyncs a
step-`4` frame: without the word the cast's opening line still held the drive at Noa's KO, and her
shout fell back to the ring cue `0x62` where retail plays the clip. The clock of a summon's PCSX-Redux
drive adds the sum of these words (`RetailStepTrack::wall_vsyncs`), because the seek in flight
continues while the frame that sent it is blocked.
