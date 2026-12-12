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
| sound channel | [`cast_sequence_sound.rs`](../../crates/parity/src/cast_sequence_sound.rs) | the two sides' sound cues matched on id and on the same clock ([below](#the-sound-channel)) |
| driver | [`scripts/ci/cast-sequence.py`](../../scripts/ci/cast-sequence.py) | Runs the three stages with caching |
| pairing test | [`cast_sequence_pairing.rs`](../../crates/parity/tests/cast_sequence_pairing.rs) | Disc-free: synthetic recordings pin the pairing rule |

## Running it

```bash
# first run: retail capture (an emulator run, a few minutes), engine seed, engine run, score
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu

# after an engine change: rebuild, re-run only the engine side and the score (seconds)
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu --engine-only

# re-score cached recordings with another lag rule
scripts/ci/cast-sequence.py --spell 0x86 --state party_basic_attack_vs_gobu_gobu --score-only --retail-lag 4
```

Several casts go through
[`cast-sequence-batch.py`](../../scripts/ci/cast-sequence-batch.py): a file of
`<name> <arguments>` lines, the retail recordings side by side (`--jobs`), then the
engine runs one at a time. A retail recording is a
[headless](pcsx-redux-automation.md#headless-runs) emulator at 1x (`--window` opens
one) and holds no display lock. Two recordings of one cast are not byte-identical,
in a window or not ([why, and what does hold](pcsx-redux-automation.md#a-recording-is-not-byte-repeatable-at-any-speed)),
so a residual smaller than two retail runs differ from each other is noise. On a
`--monster-pick` run the approach is not pinned either: a one-vsync slip moves where
the blind CROSS taps land in the rounds before the pick, so the inject can come a
round later (a window and a headless run of one state inject hundreds of vsyncs
apart). The cast from its begin keeps its action path and cues, and the engine side
takes its ground from the recording.

Each stage is reused until something it depends on changes. The retail
recording stays until `--recapture`; the seed's child command until `--reseed`;
the engine recording while `engine-key.txt` matches a hash of the binary, the
child's `LEGAIA_*` environment and arguments, the files those name and the
disc, so an `--engine-only` with nothing changed goes straight to the score
(`--rerecord` forces it). The score reads and scores its pairs on several
threads, and the report does not depend on how many.

The engine stage reads the recording state's RAM through `pcsxr-state` (the frame-cost
ring, the guard stance, the push of the frame the state was saved inside) and refuses to
run when that binary is not built, which `--no-build` does not do for it. Without those
seeds the child prices its opening pass on the lead-in's table and runs its first sixteen
frames a step slow, and the enemy films read `.03` to `.10` under the image table.

The output defaults to `captures/cast-sequence/<state>_<spell>/` (gitignored).
It holds `retail/` (the probe's frames and `meta.csv`), `rc/` (the
retail-compare child command the engine run is built from), `engine/` (the
recorder's frames and `meta.csv`), `engine-cmd.txt` (the engine child's
environment and arguments, to re-run by hand), and the products: `report.md`,
`report.json` and `strip.png`. **Every one of them carries retail pixels or
RAM**: keep the directory out of the repo.

The engine child drops the state's own capture seeds as well as its gate and
drive, its re-seat among them: a strike state's re-seat left in stood the
caster `3500` units from the ground retail recorded. It drops the still's pin
to the default step too (`LEGAIA_BATTLE_PARTY_STEP=0`, for a replay whose gate
counts passes): a film plays the cast through on the party's step, which
`chitei2_cort_pre_mystic_circle`'s recording runs from its first frame, and on the
pin Mystic Circle read `.717` against `.852` without it. Over the strike and enemy
cast films the drop lifts most (`ropeway_curry_devil` `.63` to `.90`,
`geremi_ogre_strike` `.72` to `.93`); the two Death Game films and
`jou_cort_181_strike` read lower off the pin, which had held them on the step their
bodies were tuned to ([the frame step](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-capture-band-against-the-films)).

The drop has one fallback. A `--physical` film replays the round the seed found, and
the seed found it on the pin: on the party's step the walk up to the gate draws other
`rand()` words, and the round can part from the capture's before the gate.
`battle_taiku_topaz_strike`'s Topaz then picks seat `0` where the drive waits for a
swing at seat `2`, the gate never opens and the film runs to its deadline with no
frame. A physical film that records nothing off the pin is recorded again on it
(`engine-pin.txt` in the film directory remembers, so a re-run starts there). The pin
is not kept for every pinned strike film, because it costs the ones that reach their
gate without it: over the thirteen of them the strike set's image mean reads `.978`
off the pin and `.917` on it.

The scroller rects
(`LEGAIA_SEAT_VRAM_RECTS`) are the exception: the child holds them only until the
cast's first action pass (`LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION`), then lets them
roll. A scrolled page's phase is time since its scroller started, which a pre-cast
state carries and the engine's fresh battle does not: the Cort states whose shield
was raised a turn earlier start the sphere's bands where retail's stand, and
`cort_guilty_cross` reads `.801` against `.611` without the seed. The hold lasts through
the fresh fight's intro timer `0x0A` / `0x0B` (the plates and the banner), which the
engine runs ahead of the cast where the state stood past it: released on `0x0B`, the
shield's page rolled through the whole intro and stood `72` rows on at the cast's
`0x28` (a `LEGAIA_DIAG_CAST_VRAM_AT` image against the seed), and the sphere drew
another band's colour through every arm. Released on `0x0C` it stands `3` rows on,
and `chitei2_cort_pre_mystic_circle` reads `.676` to `.893`,
`chitei2_cort_pre_guilty_cross` `.686` to `.826`. A harness seat.

The seed is the state's own instant, though, and retail rolls the page on every pass from
it: the recording opens in the inject state `0x0A` and runs it and `0x0C` before the
cast's `0x28`, one roll each. Written over those two passes, the seed left the engine's
page two rolls (`6` rows at step `3`) behind, and the bands in Evil Seru Magic's arms 1
and 2, where the camera stands inside the sphere, sat a few lines off retail's. The child
now names the recording's first row's action state
(`LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE`), and the seed lands once on the engine's first pass
in that state, ahead of its rolls (`AmbientFxState::vram_rect_seed_until_state`):
`chitei2_cort_pre_mystic_circle__B7` `.908` to `.981`, `chitei2_cort_pre_guilty_cross__37`
`.904` to `.945`, Evil Seru Magic `.955` to `.974` (arms 1 and 2 `.79` to `.99`). A harness
seat.

The seed's texels go back one frame from the state's VRAM, not two. A state's VRAM already
holds the roll of the pass its CPU is building: drawn by
[`ot-soft`](pixel-reasons.md#drawing-a-states-own-table), the table the GPU has just filled
reproduces the frame it is displayed as only over the dome page taken back one fire (`4` rows
at step `4` on a Mystic Circle state at vsync `488`), and the displayed frame, the older
buffer, is two back. A still compares that displayed frame, so its seed takes back two
(`retail_scroll_rects`); a film's child lands the seed on its first pass and rolls it there,
so its seed is the drawn table's (`LEGAIA_RC_SCROLL_LAG=1`, which the driver hands the
retail-compare run it seeds from, `retail_scroll_rects_lagged`). Taken back two, Cort's dome
page stood one step-`3` roll (`3` rows) behind retail's through all three chitei2 films, and
the dome drew another band's colour wherever Mystic Circle, Evil Seru Magic and Guilty Cross
frame Cort inside it: `chitei2_cort_pre_mystic_circle__B7` reads `.893` to `.996`,
`chitei2_cort_pre_guilty_cross__37` `.914` to `.996`, Evil Seru Magic `.936` to `.957`, and
Doomsday's flame-streak backdrop (`cort_evolved_card_pre_doomsday__B6`) `.941` to `.952`;
no other film moves. A harness seat.

A scroller the state's fight has retired leaves its rows rolled, and no live part carries
them. Rogue's element change (PROT 0964) seats one over the 4-bit page `(504, 112, 8, 128)`
(op `0x1E`, period `0`, `dy 4`), and the Rogue Wind and Rogue Thunder states hold that page four
rows on from what the disc loads, under the full-screen layer both casts draw from it: drawn
by `ot-soft`, retail's own packets give retail's frame with the state's VRAM and the engine's
with the engine's. The part's node is back on the pool's free stack (`0x8007C348`, top index
`+0x00`, slots from `+0x28`) and still holds its rect at `+0xD0`, so the seed takes every free
slot's part-tick rect off the display buffers (`x >= 320`, at least `8 x 8`, no live part's)
with the texels the state holds there (`retail_retired_scroll_rects`,
`LEGAIA_RC_RETIRED_SCROLLS=1`): Rogue Wind reads `.896` to `.993`, Rogue Thunder `.888` to
`.951`, Genocidal Cannon `.9736` to `.9734` with no frame changed from identical, and the forty
other films whose states carry a seeded rect do not move. A harness seat.

A gate film (`--physical`) opens on the capture's gate, not on the first pass in the state, and
a state saved partway into its action state reaches that gate many passes later. Genocidal
Cannon's (`battle_noaru_songi_genocidal_cannon_mid_cast`) is saved `40` vsyncs into `0x70`,
and its sphere (node `0x80081F1C`, word `0xE9000000`, mode `0x300`) samples the scroller
`(512, 0, 128, 256)` (`dy 1`). The sphere's own packets are retail's: against the state's
record-0 table (`ot-soft`, `848` `GT3`s on page `0xA8`, CLUT `0x7A00`) the census of the
engine's first frame gives every corner, `UV` and depth-cued colour (the record's colours are
one level step older). Landed on the engine's first pass in `0x70`, the page rolled `23` rows
before the gate and stood `20` rows on from retail's through arm 3 (each frame's texel phase
read off its stars: `180` against `200` at vsync `305`, the gap the same from `201` to `541`).
So a gate film's child holds the seed to the gate and lands it there
(`LEGAIA_SEAT_VRAM_RECTS_ON_OPENING`, `World::land_vram_rect_seed_at_opening`), taken back by
nothing (`LEGAIA_RC_SCROLL_LAG=0`): the gate frame shows the state's own instant, and a phase
sweep of the landed page peaks there (`17`, `20`, `23` rows of take-back read `.9734`,
`.9839`, `.9733`). A retired rect that overlaps a live scroller's is that page's older rect,
and the seed leaves it out: written after the live rect, Genocidal Cannon's
`(512, 0, 64, 255)` stood the sphere's left half on the state's untaken-back texels, three
rows on from its right. The film reads `.9735` to `.9839` (frame `305` `.9397` to `.9792`);
no other film of the seru and enemy sets moves, the Cort, Rogue and Evil Seru Magic films
among them (none is a gate film, and no other state holds an overlapping retired rect). A
harness seat.

The driver builds `legaia-engine` with `engine-shell`'s `oracles` feature:
`cast-sequence-score` and the recorder's frame shots exist only in that build,
and a binary built without it writes `meta.csv` but no `e_<tick>.png`.

Flags worth knowing:

| Flag | Effect |
|---|---|
| `--caster <seat>` | Seat whose queued action is rewritten (default `0`; `255` = whichever party seat acts first). A seat `>= 3` is a monster: the engine side then seeds `LEGAIA_BATTLE_MONSTER_CAST` |
| `--target <seat>` | Target seat (default `3`); `8` is the whole party, `9` every monster |
| `--item <id>` / `--spirit` | Film a party member's battle item or Spirit turn instead of a spell: the probe writes category `1` or `4` and the commit clip `+0x1E7`, and the engine seeds the same action ([item films](#item-and-spirit-films)) |
| `--every <n>` | Retail vsyncs between frames (default `2`; the engine records every tick) |
| `--battle-end <vsyncs>` | Both sides: film through the battle's end and this many vsyncs of the field after it ([the battle-end films](#the-battle-end-films)). Retail records on the breakpoint core, and `--tail` is the cap (`3000` by default here) |
| `--end-presses <spec>` | With `--battle-end`, both sides: `<anchor>+<vsyncs>:<BUTTON>[:<hold>]` presses, comma separated, each counted from `s` (the end signal), `r` (the results frame), `x` (the battle's exit) or `f` (the field's first vsync) |
| `--run-away` | With `--physical --battle-end`, from a state on the round prompt: both sides pick Run until the roll is granted, and the film starts on the run band's wait `0x65` |
| `--party-hp <hp>` / `--level-up <chars>` | Both sides, RAM pokes on retail's: every standing member's HP from the cast begin (`1` lets one strike wipe a lone member); roster slots (`0` Vahn, `1` Noa, `2` Gala) whose experience stands one short of the next level, so the win levels them on the results frame |
| `--no-end-rand` | With `--battle-end`, engine: keep the replay's own `rand()` stream at the end signal instead of standing retail's word on it |
| `--recapture` / `--reseed` / `--rerecord` | Re-run the retail capture / the retail-compare seed / the engine recording instead of using the cache |
| `--retail-from DIR` | Use a finished recording (relative to the repo root) as `retail/`, symlinked; a film set line names its recording this way, and `--recapture` is ignored beside it |
| `--formation <bytes>` | Retail only: overwrite the formation row `FUN_801DA600` returns. The engine has no seam to seat the same monsters, so a forced formation compares different fights |
| `--engine-env K=V` | Extra environment for the engine child |
| `--sound-tolerance <n>` | Sound channel: ticks a cue still matches at (default `6`) |
| `--no-sound` | Engine: keep the child's `--no-audio`, so no audio director and no `sfx.csv` |
| `--watch <addr,..>` | Retail: each store into these bytes with its pc, `ra` and registers to `retail/watch.csv` (breakpoint core): who wrote a seat's rate. `sN+0xOFF` names pool slot `N`'s actor plus `OFF` (`s1+0x34`, a seat's live x), armed on the first frame the slot holds an actor |
| `--hit-trace` | Retail: each melee hit's `rand()` seed word to `retail/hits.csv` (breakpoint core), read at the head of `FUN_801EC3E4`'s hit body (`0x801EC5A8`); `--strike-deal` deals these words in place of the spark-burst reading ([below](#a-monsters-physical-attack)) |
| `--hit-trace` block columns | The same recording's `hits.csv` also carries each hit's block-roll inputs (both sides' SPD `+0x164` and ATK `+0x158`, `ctx[+0x6D2]` / `+0x6D4`, the defender's category, clip, block entry and juggle window), and `blocks.csv` the two rolled sides and the verdict at `0x801EC878`; `LEGAIA_DIAG_BLOCKS=1` (through `--engine-env`) prints the engine's |
| `--hit-trace` damage columns | `damage.csv`: each landed hit's roll, its inputs at the attacker draw's delay slot (`0x801ECE7C`: folded ATK `s0`, defence half `s1`, scalar index `sp+0x18`, juggle `ctx[+0x0A]`, approach terms, attacker HP and clip) and the two rolled sides `s0` / `s1` at the guard ladder's head (`0x801ED5CC`), whose difference is the numeral; `LEGAIA_DIAG_DAMAGE=1` prints the engine's ([a party strike's damage](#a-party-strikes-damage)) |
| `--ribbon-trace` | Retail: each streak-ribbon call `FUN_801E1D98` to `retail/ribbons.csv` (breakpoint core), read at `0x801E1E4C` past its billboard projection: the seed word, the caller, the anchor trio, the four projected corners and the GTE view (`R`, `TR`, `OFX`, `OFY`, `H`), the inputs a ribbon's segment count and so its `rand()` draws read |
| `--popup-trace` | Retail: each damage numeral `FUN_801DF6B8` projects to `retail/popups.csv` (breakpoint core), read at `0x801DF820`: the ring timer, the projected corners, the ordering-table depth and the GTE view |
| `--ghost-trace` | Retail: each after-image ghost the draw tick's walk `FUN_80049348` draws to `retail/ghosts.csv` (breakpoint core), a row per `jal 0x80048A08` at `0x8004950C` with the frame counter, the ring depth, the seat, the ghost's ring pose and the live ring slot 0 ([below](#the-ghost-trace)) |
| `--range-trace` | Retail: each call of the range law `FUN_8004E2F0` to `retail/range.csv` (breakpoint core): its caller, the attacker's live pair and the target's live pair, body pair, heading, node cursor and clip, the inputs a walk-in's reach poll reads |
| `--wrapper-trace` | Retail: each capture-class damage roll to `retail/wrappers.csv` (breakpoint core): at the entry of `FUN_801DD4B0` / `FUN_801DD6B4` the power, slots, seed word and the stat words the rolls read, then the two roll words `sp+0x18` / `sp+0x1C` before and after the finisher ([a roll against retail's](#a-capture-class-roll-against-retails)) |
| `--gte-at <va,..>` | Retail: the GTE control registers each time one of these routines is entered, to `retail/gte.csv` (breakpoint core): the matrix a routine projects through when it loads none of its own |
| `--rand-callers` | Retail: a breakpoint on the `rand()` thunk `FUN_80056798`, each draw's `ra` and the seed word it steps from to `retail/randcall.csv` (breakpoint core); engine: each draw's call site to `engine-randcall.csv` (`LEGAIA_DIAG_RAND_CALLERS`). Matched by seed word, they name the consumer that took each word ([below](#rand-callers)) |
| `--sfx-callers` | Retail: breakpoints on the cue producers `FUN_80035B50` / `FUN_80035BD0`, the battle router `FUN_8004FE5C` and the dispatcher `FUN_8004FCC8`, each call's `a0` / `a1` / `ra` to `retail/sfxcall.csv` (breakpoint core): who fired a cue |
| `--gpu-cost` | Retail: `gpu.csv`, per vsync the frame-cost words `gp+0x3A8` / `gp+0x3AC`, the ring's newest entry, the GPU draw-time model of the table the GPU was handed last (`lib/probe/gpu_cost.lua`, draw and DMA in hblanks, polygons) and the PC and `ra` at the vsync; [`frame-cost-agreement.py`](../../scripts/ci/frame-cost-agreement.py) scores it ([a real console's frame cost](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)) |
| `--cd-trace` | Retail: `cd.csv` (breakpoint core), each libcd command call (`FUN_8005CF80` / `FUN_8005D0B8` / `FUN_8005CCB4`, the command, its first parameter byte, `ra`), CdSync's entry and return, the response dispatcher `FUN_8005DAB0`'s entry, interrupt causes, callbacks and exit, every exception at `0x80000080`, and the frame's `VSync(n)` return and CPU-done marks, each with the CPU cycle; `LEGAIA_CD_MARKS=hex,...` adds a `mark` row at each listed instruction, to split a frame between routines. [`cd-poll-steps.py`](../../scripts/ci/cd-poll-steps.py) prices each frame's CD interrupt time ([the CD stop watch](../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)) |
| `--console-cd` | Engine: price a voice clip's CD stop watch at a console's response time (`LEGAIA_BATTLE_CD_TIMING=console`, the players' timing). Without it the film runs the engine's default PCSX-Redux timing, the machine the recordings ran on ([the CD stop watch](../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)) |
| `--gpu-cost-step` | Engine: a battle pass's ring entry is `max(cpu, gpu)`, the GPU half priced over the frame the window drew last (`LEGAIA_BATTLE_GPU_COST=1`, `WorldToggles::battle_gpu_cost_step`, opt-in). Not a harness seat: it changes the engine's own clock ([the engine's GPU source](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-engines-gpu-frame-step-source)) |
| `--retail-parts` | Retail: `parts.csv`, every live move-VM part per vsync (`+0x10`, colour word, level, draw kind, `+0x5A`, `+0x9E`, packed colours, `+0xB4..+0xBA`, the position halfwords `+0x14..+0x18`, scale, `+0x52`, `+0x9C`, UV / tpage / CLUT, H / S / V adds, view depth `+0x34`, `+0x7A`, `+0x6D`, `+0x42`, the rotation banks `+0x24..+0x28`, the draw-kind-4 phase `+0xC8` and its rate `+0xCA`): the retail half of `LEGAIA_DIAG_CAST_PARTS`. Beside it `fxpool.csv`, every live child of the effect pool `_DAT_8007BD30` (slot, frame count, cursor, position `>> 8`): where the 2D sprites, a burning body's puffs among them, sit; and `tint.csv`, each pool slot's tint words (`+0x04`, `+0x0C`, `+0x21C`, `+0x21F`) and the Arts banner's `ctx[+0x28B]` / `+0x28C` |
| `--fx-spawns` | Retail: `fxspawn.csv` (breakpoint core), every call into the effect pool's entry `FUN_801DFDF0`, its spawn API `FUN_801DFDF8` and the prototype seat `FUN_80050ED4`, in call order, with `a0..a3`, `ra` and the `rand()` seed word: which caller seated which effect, and in what order the pool took them |
| `--pose-objects` | Retail: `pose.csv` (breakpoint core), at each burning-body emit (`0x8004A61C`) on the summon creature, its cursor, live pair, facing and decoded object table; `LEGAIA_DIAG_CAST_PARTS` writes the engine's `pose.csv` from `stream_pose` |
| `--body-decode` | Retail: `decode.csv` (breakpoint core), each seat's body-pair store in the draw's decode `FUN_8004998C` (`0x8004A5FC`, after the `+0x3C` / `+0x40` stores): clip, node cursor, the pose centroid the store rotated, facing, live and body pairs. The pose a range law or separation pass reads next pass. `body.csv` carries the target's facing `+0x46` as `tfacing` on both sides |
| `--prim-calls` | Retail: `primcall.csv` (breakpoint core), each prim dispatcher entry with its word, level, caller and first group words, and each cued leaf: whether a part reached the dispatcher at all, and by which leaf |
| `--learned <level>` | Both sides: the spell sits on the caster's list at this level. Off the list `FUN_801DD864` reads list slot `0x20`, and level `0` wraps into a capped hit ([the summon roll](../subsystems/battle-formulas.md#a-spell-the-caster-has-not-learned)), so a damage measurement wants this |
| `--monster-hp <hp>` | Both sides: every living monster's HP from the cast begin, so a cast's whole damage shows in the HP columns. HP feeds the defender roll (`hp >> 8`) and a monster's own swing, so keep it modest and it goes in after the monster's turn |
| `--guard <seats>` | Engine: party seats in the Spirit stance when the cast starts (`LEGAIA_BATTLE_GUARD`; `-` = none). Defaults to the probe's `guard=` (the seats at `+0x1DE == 4` on cast begin), and for a recording without that field to the state's own stance unless the run is `--monster-pick` |
| `--monster-pick` | Retail: with `--caster 3..7`, the cast is written where the monster AI's pick returns (a breakpoint on `0x801DAF50`, see [below](#a-monster-cast-from-any-battle-state)), so any battle state that reaches the monster's turn records any spell the monster owns a clip for. Runs on the breakpoint core, several times slower |
| `--cast-queue <hex,..>` | Retail, with `--monster-pick`: the bytes behind the spell at `+0x1E0` (clip, shot, `ff`). A pick that was not a cast leaves no terminator there and `0x2A` parks on it; read the bytes off a capture of the same cast (`battle_korb2_aluru_cannon_mid_cast` holds `3F 09 0E FF`) |
| `LEGAIA_BATTLE_MONSTER_CAST=seat,spell,p,t<target>` (engine child) | The driver passes `--target` as `t<seat>`, so a single-target cast lands on retail's victim; a group target (`t8` the party, `t9` the enemy row) is carried as the group code (`BattleState::forced_monster_group`) |
| `LEGAIA_LEADIN_TABLE_COST=1` (engine child, beside `LEGAIA_BATTLE_POLY_COST=1`) | Engine: price the replay's lead-in on the action-state table, with the command surfaces' frames unpriced, and raise the polygon census and the surfaces' pricing where the film starts (the capture's gate, or the cast begin), so a census-priced film reaches its gate on the round a table-priced one does. A harness seat ([the film's lead-in](../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `LEGAIA_FILM_COST_RING=e0,..,e15;cursor` (engine child) | The recording state's frame-cost ring, which the driver reads off the state for a film no `LEGAIA_BATTLE_COST_RING` seeds; under `LEGAIA_LEADIN_TABLE_COST` the film's opening pass is priced again on the census from it. A `--physical` film whose save stands on a frame boundary takes it with the cursor a push back ([below](#a-save-on-a-frame-boundary)). A harness seat ([the film's lead-in](../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `LEGAIA_FILM_COIN=coin@vsync,..` (engine child) | The attack camera's track coin `ctx[+0x26D]` through the recording, dealt from the gate on a film no `--strike-deal` carries; the driver sets it whenever the recording has the `coin` column ([the track coin](#the-track-coin-on-a-film)). A harness seat |
| `LEGAIA_FILM_YAW=<counter>` (engine child) | A `--physical` film's action yaw counter `ctx[+0x6DA]`, read off the state and stood on the camera at the gate (`--no-state-yaw` leaves the replay's own) ([the yaw counter](#the-yaw-counter-on-a-physical-film)). A harness seat |
| `LEGAIA_DIAG_FILM_APPROACH=<attack>,<guard>` (engine child) | A `--physical` film's block-roll approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]`, read off the state and stood on the battle at the gate (`--no-state-approach` leaves the replay's own) ([the approach terms](#the-approach-terms-on-a-physical-film)). A harness seat |
| `LEGAIA_DIAG_FILM_TARGET_RING=<four slots>` (engine child) | A `--physical` film's recent-target ring `0x8007BDBC`, read off the state and stood on the battle at the gate: the monster picker redraws a target the ring holds, so state `0x50`'s draws follow it. A harness seat |
| `LEGAIA_BATTLE_COST_RING=e0,..,e15;cursor` (engine child, from the still) | The state's ring, which the gate seats after its own pass has pushed; the driver adds the push of the frame the state was saved inside, read off the recording (its first frame-counter bump past the state's, `0x8007B798`, and that row's `cost`), since the seat overwrote the engine's gate push and every entry aged out a pass after retail's: Ironhead's step fell `3` to `2` a pass late and its clip cursors ran `8` short to the Super commit (`.884` to `.909`). A harness seat |
| `LEGAIA_LEADIN_SPAN_LAW=1` (engine child) | Engine: run the replay's lead-in on the default one-vsync overrun and raise the span law where the film starts, the same hold for the law's longer frames: under the law in the lead-in `battle_korb2_warhalf_strike`'s replay won its fight in round 3 and never met its gate, as Gilium, Slippery and Topaz did. A harness seat ([the film's lead-in](../subsystems/battle-stage-camera/frame-cost-census.md#the-census)) |
| `--rand-track` | Engine: seat every module-band pass on the `rand()` word retail's frame before it ended on (`LEGAIA_CAST_RAND_TRACK`, [below](#the-rand-stream)). A harness seat |
| `--rand-force` | Engine: open every pass of the film on the `rand()` word retail's pass opened on ([the rand ledger](#the-rand-ledger)). A harness seat |
| `--retail-steps` | Engine: run on the recording's own frame steps (`LEGAIA_CAST_STEP_TRACK`, `RetailStepTrack`), frame by frame under each key. A harness seat: what remains in the film is the law's, with the frame's cost taken out ([below](#the-camera-against-the-step)). Each pass is still priced and the push undone (`BattleState::shadow_cost`), so the engine's `meta.csv` holds both pricings of each pass beside the recording's steps: `pushes`, `p_leaf`, `p_derived`, the derived terms in cycles (`d_units`, `d_parts`, `d_walker`, `d_extra`, `d_irqs`) and `p_pushed` |
| `--rand-at <st7>:<phase>` | Engine: hold the world `rand()` stream on retail's seed word under this cast key (`LEGAIA_CAST_RAND_SEED`, [below](#the-rand-stream)). `--rand-at 0x70:3` on Gigaton Press gives arm 3's pass retail's sixteen rock picks |
| `--no-body-seat` | Engine: a spell film leaves the other bodies' clip cursors on the replay's own at the cast begin instead of retail's begin row ([what each side records](#what-each-side-records)) |
| `--no-cast-rand` | Engine: a spell film enters the cast on the replay's own `rand()` stream instead of the default seat on retail's word under the cast's begin key ([below](#the-cast-begin-seat)) |
| `--allow-patched` | Measure a state whose manifest entry carries `resident_patch` (refused by default: retail states only) |
| `--save-inject` | Retail: keep the whole emulator state one vsync past the inject (`retail/state_inject.rawsstate`), a pre-cast state that replays the cast on the fast core with a plain `--caster` |
| `LEGAIA_SEAT_DRIVE_SEEK=<vsyncs>` (engine child) | Every seek of the cast drive takes this many vsyncs in place of the modelled law; the driver passes `2` ([the drive seek seat](#the-drive-seek-seat)) |
| `LEGAIA_SEAT_CREATURE_RESTAGE=1` (engine child) | The state's bare creature seat holds a stage bump an earlier cast of its battle left (`+0x1DC` bit 0 of seat 7), which the next creature's first tick commits on ([the golem's rate](../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)). The driver reads the byte off the recording's state and sets it; the replay's fresh fight has played no such cast |
| `LEGAIA_SEAT_VRAM_RECTS_LEAD=<vsyncs>` (engine child) | The vsyncs from the state's instant to the recording's first row, where the seeded VRAM rects land: each seeded rect a live every-pass stage scroller animates is rolled on by them ([Doomsday's backdrop](#a-low-part-shared-by-many-films-is-the-steps)) |
| `LEGAIA_SEAT_BODY_PAIRS=slot:x:z[:y],..` (engine child) | A `--physical` film's body pairs `+0x3C` / `+0x40` as the state's RAM holds them, with the display height `+0x3E`, on engine slots, seated on the gate: the pass the gate opens reads them before the draw decodes the seated poses ([the Ogre's shot](#a-capture-modules-arm-frames-on-the-states-body-pair)) |
| `LEGAIA_SEAT_STAGE_CYCLERS=x:y:w:h:H:S:V:rH:rS:rV:gate:pc:wait:l88:l8a:c8c:c8e:lead[:texels][,..]` (engine child) | The mode-3 HSV cyclers the state holds armed, read off the nine move-VM lists at `0x8007C34C`: rect, adds, rates, gate, the program's place, the vsyncs to the cast begin and the inline capture ([Doomsday's backdrop](#a-low-part-shared-by-many-films-is-the-steps)) |
| `LEGAIA_SEAT_SEED_MP_UNPAID=1` (engine child) | The seeded cast has not paid its MP: the seed credits no price back, and the `0x28` debit wraps on the state's MP as retail's does ([below](#the-casters-mp)). The driver sets it on every non-physical film |
| `LEGAIA_SEAT_SIDEBAND_SEEK=<vsyncs>` (engine child) | The recording drive's seek into the first `summon.dat` slot; the driver passes `0` ([the side-band read](#the-side-band-reads-seek)), `--engine-env` overrides it |
| `LEGAIA_CAST_SEQ_EXE=<path>` (environment) | Score another `legaia-engine` build (a before / after pair) without rebuilding the tree's |
| `LEGAIA_PRESS_UNTIL=<vsync>` (environment) | Retail: tap CROSS through the party's command input until this vsync (default `600`). A three-member party or a long opening needs more before the monster's turn comes round |
| `LEGAIA_PARK=<vsyncs>` (environment) | Retail: how long the action state and the module phase may stand still before the probe calls the cast parked and quits (default `900`). Fatal Decision's arm 6 holds its wheel for `1202` vsyncs with no button, so its recording needs `1500`. A `--physical` film defaults to `2400`: a Miracle Art stands past `900` |
| `LEGAIA_FILM_LIBRARY=<dir>` (environment) | Both sides: a save library other than `saves/library`, for a state not yet registered there. It must hold every state the batch names |
| `LEGAIA_POKE32=addr=value,...` (environment) | Retail only: words the probe writes at the inject. A capture-class module that forks its choreography off RAM rather than the action id needs it: PROT 0946's arm 0 takes Big Wave's branch only while the caster's latch `0x801C8FE0 + (seat + 1) * 4` is set, so a seat-0 cast of `0x56` needs `0x801C8FE4=1` and otherwise records Call Wave |

A `--retail-steps` track counts from the cast's begin: a Seru recording opens on the round
before it, whose Done band shares the keys `0x50` / `0x51`. A pass that outlasts its step under a
side-band read is marked `late=n`, and the read's clock takes the vsyncs
(`RetailStepTrack::late_vsyncs`). In the Seru set that is one pass of `0x9C` and one of `0x85`'s
Done band. A frame the track marks `over=n` (the Mednafen tracks timed off `VSync`'s return,
[`vsync-step-track.py`](../../scripts/mednafen/vsync-step-track.py)) runs its step and those
vsyncs (`RetailStepTrack::last_over`).

<a id="a-traced-recording-is-not-a-scoring-recording"></a>
**A traced recording is not a scoring recording.** A breakpoint-core flag stops the
emulator on every hit of their breakpoints, and that moves retail's own frames. A Mule
(`0x9B`) recording with `--retail-parts --fx-spawns` enters arm 15 five vsyncs later than a
plain one and draws none of its words, so the same engine film scores `.896` against it
(arms 15 and 16 `.817` / `.564`) and `.988` against a plain recording (`.983` / `.996`).
Read a traced recording's CSVs; score against a recording made without breakpoints.

The engine recorder also writes `rates.csv` (no header), per tick and per retail seat the
animation rate `+0x21D` and the node cursor `+0x68`, the engine half of the probe's file,
and a `guard` column in `meta.csv`, the party seats in the Spirit stance. A reaction's pace
reads off the first: on Water Crystals both sides now walk Vahn's knockdown through the same
cursors (`0, 8, .. 32, 44, 54, 62, 68, 72, 74`), the engine one step-`4` pass ahead, which
is the pairing rule's offset.

`LEGAIA_DIAG_CAST_PARTS=1` beside the engine recorder (`--engine-env`) adds
`parts.csv`: every live part of the cast's scene graph each tick - record
`model_sel`, halted, colour word `+0x74`, level `+0x78`, `+0x9E`, the packed
colours `+0xA0` / `+0xA4`, the radius and height channels `+0xB4..+0xBA`, the
position, then the draw kind `+0x56`, scale `+0x72`, `+0x52`, the count
`+0x9C`, the UV words `+0xA8` / `+0xAC`, tpage `+0xB0`, CLUT `+0xB2`, the
default-arm mesh's vertex count, the spawn record's address, the flag word
`+0x10`, the angle trio `+0x24..+0x28`, `+0x7A`, a mode-3 cycler's H / S / V adds
`+0x90..+0x94`, its gate `+0x9C`, the in-plane scales `+0xBC` / `+0xBE`, the draw-kind-4 phase `+0xC8` and rate `+0xCA`, and the sprite
arm's `V` words `+0xAA` / `+0xAE` - the engine half of a
part-by-part comparison. It writes `fxpool.csv` beside it, the effect pool's live
children (tick, slot, frame count, cursor, position, anim id), and
`creature_tint.csv`, the summon creature's colour word `+0x04`, render flag
`+0x21C`, the tint pass's `+0x74` / `+0x78`, whether the draw takes that cue,
and its view depth: the engine half of a RAM image's node words. It is how Neo
Star Slash's arm-6 excess was traced to one cylinder's back faces
([renderer](../subsystems/renderer.md#the-field-pass-culls-back-faces)).

`LEGAIA_DIAG_CAST_BODIES=1` (also through `--engine-env`) adds `bodies.csv`, a row a
body a tick with no header: tick, actor slot, monster flag, drawn flag, triangles (a
monster's mesh, the objects a party seat draws), the raw position trio, the render
radius and HP. With `cam.csv`'s pose it is what a frame-cost term can read of a shot
([the step agreement table](#the-step-agreement-table)).

`LEGAIA_DIAG_HUD=1` (also through `--engine-env`) adds `hud.csv`, a row a tick: the
action state, whether the roster panels are up, the readout bar's seat (`-1` none), the
multi readout's rows, and the glyphs of the move name, the acting and target plaques, the
message bar and the banner (`-1` none): the surfaces the battle template's tick links, which
the leaves price ([the HUD a frame shows](../subsystems/battle-stage-camera/frame-cost-hud.md#the-hud-a-frame-shows)).

`LEGAIA_DIAG_CAST_HIDE=<va>,..` (also through `--engine-env`) leaves the cast
scene's parts seated from those record addresses out of the draw lists while
their programs run on: a film whose frame shows something no retail frame
holds is re-recorded with candidate records hidden until the shape goes, or
stays. Aluru's arm-11 dark triangle stayed with every arm-11 record hidden,
which put it on the creature rather than the cast. The record addresses come
off `parts.csv` and read with `asset move-disasm slot-b`
([move VM](../subsystems/move-vm.md#reading-a-program-asset-move-disasm)).
Retail `parts.csv` recordings older than the probe's `s16` position columns
hold `s32(+0x14)`, `s32(+0x18)`, `s32(+0x1C)` under `x`, `y`, `z`: their `y`
is `+0x18`.

Set against a retail recording made with `--retail-parts`, the file reads a mechanism
off directly: Spoon's fans stood at scale `0x400` beside retail's `0x666`, Barra's cone
at `z = 0` beside `456`, the Rogue's ray emitter on the floor beside retail's
`(28, -388, 1007)`, the caster's display trio. The position columns are the halfwords
`+0x14 / +0x16 / +0x18` on both sides. Each retail part appears once per list walk of its vsync, so
compare by value, not by count. The same goes for `cam.csv` against the pairs of
`report.json` (`shown_vsync`, `engine_tick`): a constant difference through an arm names
a store or a drift, one that grows names a rate.

`LEGAIA_DIAG_CAST_VRAM_AT=<tick>[,<tick>..]` writes the battle VRAM at those ticks as
`engine/vram_<tick>.bin`, to hold against a retail recording's
`LEGAIA_RAM_AT` state through `sstate_vram.py`. A byte comparison of the side-band pages
and CLUT rows is how a palette or texture reading is settled before a frame's colours are
argued over: Iota's cycler rows match the kernel entry for entry.

The same pair settles how a recorded pixel was built.
[`ot_layers.py`](../../scripts/pcsx-redux/ot_layers.py) walks the ordering table the
recording's frame handed the GPU, out of `ram_<vsync>.bin`, and prints every polygon
covering a pixel in draw order (its colour there, its blend mode, the texel it samples
from the state's VRAM) beside the pixel the VRAM holds. An untextured prim's blend mode
is the one the GPU's texpage register carries to it, from the last `E1` or textured
polygon ([renderer](../subsystems/renderer-port.md#the-gpu-carries-its-draw-mode)), and
the line names which set it. `LEGAIA_RAM_AT` counts vsyncs
past the cast's begin. Viguro's arm-12 green floor was read this way
([cast module](../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)).

### A capture-class roll against retail's

A `--wrapper-trace` recording reads a cast's damage off its inputs rather than off the HP columns. V-Windhash from `battle_kor_ghost_knight_v_windhash_mid_cast` enters `FUN_801DD4B0` with power `0x7B`, the Ghost Knight's INT `+0x168 = 302` and Vahn guarding (`+0x1DE = 4`), leaves the roll at `750` against `500` and the finisher at `625`, so `125` lands. The engine on the same draws reads the same three pairs. A film whose child command was seeded before the seat pin (`LEGAIA_BATTLE_SEATS`) seats the fight in the formation's order, so the cast came from the other monster (INT `140`) and landed `63`: re-seed (`--reseed`) a recording copied from an older run before reading its numbers.

## What each side records

**Retail.** The probe loads a library PCSX-Redux battle state, taps CROSS past
any prompt, and on the caster seat's action state `0x0A` writes
`actor[+0x1DE] = 2`, `+0x1DF = spell`, `+0x1DD = target` (the injection
[`autorun_w3a_cast_oracle.lua`](../../scripts/pcsx-redux/autorun_w3a_cast_oracle.lua)
proved out: past the command-flow validator, before `0x0C` reads the
category). Retail pages the module in and runs it on retail bytes. From the
caster's cast begin (`0x28`) it grabs `PCSX.GPU.takeScreenShot()` every
`--every` vsyncs. From the inject it writes one `meta.csv` row per vsync:
`ctx[+0x07]`, `ctx[+0x279]`, the acting seat, the frame step `*(0x1F800393)`,
the `ctx[+0x6D8]` / `+0x6DA` / `+0x87C` words, PROT 0903's countdown, every
seat's HP, the main loop's frame counter `gp+0x480` (`frame`, read at
`0x8007B798`), the side-band applier stage `ctx[+0x276]` (`c276`, the
token a module's stream-wait arm polls) and the words the stream poll
`FUN_8003DE7C(1)` reads (`xaspan` `gp+0x91C`, the countdown only the
development path steps, `cdbusy` `0x8007BA70`, that path's cell,
`cdmode` `0x8007B83C`, `cdread` `0x8007B8C2`), the BIOS `rand()` seed word
`0x80009010` (`rand`), the frame-cost ring's newest entry (`cost`: `0x80084098`
at the cursor `gp+0x440` less one, the hblanks the last finished frame cost) and which ordering table links a screen fade's quad
(`fade_back`: `2` the current record, `1` only the other, `0` none; see
[the pairing rule](#the-pairing-rule)). A second file, `body.csv`, holds
per vsync the acting seat's clip `+0x1D9`, node cursor `+0x68`, live pair,
body pair `+0x3C` / `+0x40` and the camera focus with its tween endpoints,
then the heading `+0x46` and the live and body pairs of the seat's target
`+0x1DD`: the series a summon close-up's framing and a strike's walk are read off. A third, `cam.csv`, holds
per vsync the live pitch, yaw and TR trio with the yaw and TR z records of the
tween table `ctx[+0x118C]` (increment, endpoint): the walk of a module's shot.
At cast begin it also logs each pool slot's ground pair
`+0x34` / `+0x38` and facing `+0x46` (`done.txt`, `x:z:facing`). With `LEGAIA_PRE_TRACE=1` the probe also
writes `pre.csv`, one row per in-battle vsync **before** the inject: the
action state, the acting seat, the frame step, the yaw counter `ctx[+0x6DA]`,
the strike cursor `ctx[+0x15]`, and for seats `0..3` the committed and staged
clip, the rate `+0x21D`, the node cursor, the live pair and the per-action
total `+0x00` (seat 3's live HP), then the battle camera: the live pitch, yaw,
TR trio and focus trio, the depth word `ctx[+0x6D0]` and the tween table's nine
`step:end` records. `LEGAIA_PRE_SHOTS=1` adds a frame (`pre_NNNNN.raw`, named in
the row) on each vsync of a strike, return or Done state (`0x1E..0x20`,
`0x50..0x5A`). `LEGAIA_PRE_SHOTS=2` also shoots the action seed and the walk-in
(`0x0C..0x1D`), before the inject and, ahead of the cast, after it: the frame an
earlier seat's seed recentre lands on and its approach run, every vsync
(`r_NNNNN.raw`). A monster-pick run from a `*_first_menu`
state therefore records every party turn on the way to the cast - the retail
timeline of a combo the capture only holds the end of, and the camera through
its Done tail (`koru_strip_forced` with `--monster-pick --retail-only` films
Gala's Lightning Storm into the Done arm the `koru_pre_*` states hold). The run uses the recompiler (`--fast`) unless a
formation is forced, and `run_probe.sh` stages the disc in a private directory,
so no `.ppf` beside the image reaches it.

**Engine.** The driver runs `retail-compare --images --filter <state>` with
`LEGAIA_RC_CHILD_LOG=1` once to get the image child's command: the card-load
resume, `--battle <row>`, the stage, the HUD bars and the RNG seed. It then
re-runs that command with the state's own drive and gate removed, the cast
seeded, and the recorder on:

| Variable | Value |
|---|---|
| `LEGAIA_BATTLE_INFLIGHT` | `caster,spell,target;ground` - dispatched at the first prompt, every combatant seated on retail's ground pair at cast begin; the ground list is re-keyed from pool slots to engine slots (monster `m` at `party_count + m`) |
| `LEGAIA_BATTLE_MONSTER_CAST` | `seat,spell,p;ground` instead, for a monster caster |
| `LEGAIA_DIAG_CAST_SEQ` | the recording directory |
| `LEGAIA_DIAG_CAST_SEQ_SEAT` | only a cast by this seat (retail numbering) starts the recording |
| `LEGAIA_DIAG_CAST_SEQ_EVERY` / `_TAIL` / `_MAX` | frame cadence in ticks (`1`), ticks past the Done band before exit (`60`), frame cap (`2000`; the driver passes `4000`, past the retail side's span) |

Each seat's HP travels from the recording's cast begin (`retail_cast_hp`), over the state's HUD bars. A `--monster-pick` recording plays the party's turns to the pick, so the caster and its victims stand at other HP when the cast begins, and the capture-class wrappers fold the attacker's `hp >> 8` into the roll (`0x801DD728`). Bloody Horns from `battle_tunnelc_xain_strike` lands `595` on Gala in retail; on the state's bars (Xain at `9511` where retail's turns left `7145`) the same draws read `605`, and seated it lands `595` on `--rand-track`.

<a id="the-casters-mp"></a>

The caster's MP is the state's. The probe injects at the command state `0x0A`, ahead
of the Magic band's debit at `0x28`, and that debit is a halfword `subu` with no floor
(`0x801E4584..0x801E4594`): Vahn's `27` MP in `party_basic_attack_vs_gobu_gobu` pays a
`45`-MP Seru as `65518`, and a film whose readout box opens on the caster (Spoon,
Horn and the other ally-target casts) shows `65518` over the MP field's `/`
([battle HUD](../subsystems/battle-hud.md#a-figure-field)). A still's replay of
a mid-cast state credits the price back, because its capture has paid; a film's
must not, so the driver sets `LEGAIA_SEAT_SEED_MP_UNPAID` and the engine's own debit,
which wraps as retail's does, lands on the state's figure. A harness seat for the
credit; the wrap is the port's.

A recording that opens past the debit is the exception: a `*_mid_cast` state
already holds the paid figure, so the driver credits it back as a still does
(`retail_cast_already_paid`: the recording's first action state above `0x28`).
`battle_nilboa_rock_lizard_earthquake_mid_cast` opens at `0x70` with Rock Lizard
at `0` of `150` MP; left unpaid, the engine's monster could not afford Earthquake,
struck instead, and the recorder logged no cast frame.

A monster those turns killed is seated dead and faded out (`0` HP, `d0`) where the state stands it alive: `battle_garmel_zenoir_strike`'s harvest rounds left seat 3 at `0`, the state at `279`. Neither that film's frames nor its roll moved, so the dead seat is not the film's residue: the roll is the frame step's (on `--retail-steps` the burst lands retail's `91` on retail's pass, plain `33` frames run step `3` where retail runs `2`). A harness seat.

A `--physical` film keeps the state's drive, which commits Spirit for the whole party while a monster casts (`BattleDrive::Action`), so on its own its victims stand guarded whatever retail's party held.
The film therefore stands the party in the recording's stance exactly on its gate tick (`LEGAIA_FILM_GUARD`: the recording's `guard=`, else the state's own `+0x1DE`), a member out of the stance included, and sets the world `rand()` stream to the state's own seed word `0x80009010` there (`LEGAIA_FILM_RAND`; `--no-state-rand` leaves it, `--rand-at` replaces it, `--rand-track` keeps it for the key the track leaves out, and a `--strike-deal` film, which seats every hit on its own word, does without it: on top of the deal it moved `battle_map02_mad_ogre_strike`'s landed hit onto the other swing).
The gate is the state's instant, so both are the state's, and the replay's draws and commits before it stop mattering.
`battle_chitei2_gilium_thunder_storm_mid_cast` had landed `147` / `157` / `130` on a guarded party against retail's unguarded `583` / `745` / `544`; seated it lands `583` / `745` / `544`, and its film reads `.893` to `.963`. `battle_tunnelc_xain_terio_punch_mid_cast` lands retail's `366` / `362` / `347` and reads `.857` to `.958`.
`battle_korb2_ghost_knight_neo_windhash_mid_cast` reads `.893` to `.967`. Harness seats. Seated, its two streams agreed draw for draw through module phase 3, and the hit pass drew five `rand()` in retail and four in the engine: the engine lacked Neo Windhash's Curse roll ahead of the damage call ([cast module](../subsystems/cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)). With it the hit lands retail's `771` (not `807`) and the film reads `.971`.
Seated, the stream also names an arm's pass count. `battle_retona_lip_king_kiss_of_death_mid_cast`'s
two streams agree draw for draw until its hit roll, and the roll is arm 4's coin: arm 3 arms the
countdown `scalar << 7`, arm 4 drains `scalar * step` a pass (`0x801F8C6C..0x801F8CA4`), and the
pass that runs it out draws `rand() & 1` (`0x801F8CBC`). Retail's last seven passes run at step `3`
(`27 x 4 + 7 x 3 = 129`, `34` passes): the line's read stops loading the frame at vsync `448`, `444`
after its start, and the arm's own frames cost step `3`. The Lippian recording drops at vsync `445`,
after `28` passes at `4`. Run every pass at `4` the engine's arm took `32` passes, rolled two draws
early and missed where retail's hit (cues `3 / 3` and `5 / 5` to `0`). Held on a step track, `26`,
`27` or `28` passes at `4` roll retail's hit on both films and `25` or `29` up the miss, so the arm
table carries the drop at `27` passes (`CAPTURE_ARM_READ_TAILS`, [the arm's
cost](../subsystems/battle-stage-camera/frame-step.md)): both films read cue `1.000`, Lip King's
image `.945` to `.982`.

A monster's AI counter `0x801C8FE4` travels with the state
(`LEGAIA_SEAT_AI_COUNTER`): PROT 0964's strike forks on it, and a replay that starts
from a cleared word plays another element's arms.

The child's mode-3 cycler and mode-4 scroller seats (`LEGAIA_SEAT_CLUT_FX`,
`LEGAIA_SEAT_VRAM_RECTS`) are dropped with the drive: each holds one capture
instant, and a whole run under them leaves the evolved-Cort arena's flesh on
one palette and one scroll where retail's keeps cycling. Their phase is then
the engine's own: nothing aligns the hue clock with retail's across the
fight's history.

The backdrop's slot-1 angle (`LEGAIA_BATTLE_BACKDROP_YAW`,
[battle-stage-camera](../subsystems/battle-stage-camera.md)) is kept, since
its phase is the capture's, but a gate film lets go of it on the gate's frame:
retail's frame driver winds it half a frame step a frame from there on, and
held through the film it stood the horizon mist or cloud band still behind
every strike on a stage that keeps object 1. A film from a pre-cast state lets go on
the cast's begin `0x28`, the recorder's first frame: held to the end,
`rikuroa_caruban_pre_fire_breath`'s Fire Breath stood `rikuroa`'s horizon mist arc
still while retail's swept across the HP-bar settle `0x51`, and the film read `.868`
where it reads `.955` let go (`0x51` `.689` to `.943`). Every pre-cast film on a stage that keeps object 1 gains with it: over the enemy set's pre-cast films the mean reads `.912`
let go, `.882` held (`rikuroa_pump_bat_pre_windcutter` `.989` against `.918`, `balden_orb_v2_pre_jewel_beam` `.934` against `.860`).

The child is a `--screenshot` run, so it is tick-locked, and the recording is
deterministic. The recorder starts on cast begin `0x28` and writes the frame
already cropped and box-filtered to the compared `320 x 224`
(`Frame::from_engine_capture`, the corpus's alignment). Its `meta.csv` uses
retail seat numbers: the engine packs the party ahead of the monsters, and the
recorder maps them back. Beside it, `cam.csv` holds the live camera pose per
tick (pitch, yaw, TR trio), the engine half of the retail side's file, and
`body.csv` the acting seat's clip `+0x1D9`, staged byte `+0x1DA`, whether the
clip loops, its cursor in sixteenths of a keyframe, the live pair, then the
body pair, heading and the target's two pairs: the engine half of the retail
`body.csv`, which a clip that ends early or late, or a struck body that does
not slide where retail's does, is read off.

The child drops the capture's drive and runs no earlier actor, so nothing in it left
the camera where retail's stood. On cast begin it takes retail's pose from the
recording's first row of that state (`LEGAIA_DIAG_CAST_SEQ_SEAT_POSE`, `retail_opening_pose`
in the driver): `cam.csv`'s pitch, yaw and eye with `body.csv`'s focus. This is a
seat of the harness and moves no game state. Without it `0x28` and `0x29` score
wherever the child's camera happened to stand; with it their framing tracks retail's to
a couple of units, and the opening's error is the frame's own. A `--physical` film opens
on the state's own instant, mid-glide wherever the state sat, so it seats on the gate's tick
the camera the state's own RAM holds, as the retail-compare seed read it (`rc/report.json`'s
camera detail, `state_camera_pose`): its drive plays the round through the cast's own `0x28`
first, which would take the seat there. The recording's first row is not that instant: the
probe writes it once the first vsync has run, and on a capture-band state that vsync can
hold a module's pass. `battle_map02_lip_kid_kiss_of_death_mid_cast` sits in `0x70` ahead of
PROT 0955's arm 0 at TR z `4729`; the first row stands at `3943`, one step-`3` pass into arm
0's twelve-frame shot (increment `262`). Seated on that row, the engine's arm 0 built its
shot again from `3943`, on an increment of `197`. Seated on the state, it builds retail's
`262`. The state seat lifts the `battle_map01_lippian_kiss_of_death_mid_cast` film from
`.885` to `.905` (arm 1's pull-in `.689` to `.762`) and the Lip Kid film's arm 0 from `.677`
to `.716`; a recording older than the report falls back on the first row.

A state saved past a module arm's shot carries two more seats on the gate. The replay's arm
built its shot from wherever its own camera stood, and the pose seat moves the live words but
not the table: `battle_map01_lippian_kiss_of_death_mid_cast`'s arm-0 shot walked TR z by `265`
a vsync and never moved the yaw (the replay's caster had faced elsewhere when arm 0 ran),
where retail's table walks `301` and `14`. The still's child names retail's endpoints and the
vsyncs its table has left (`LEGAIA_SEAT_MODULE_SHOT`, `RetailBattle::module_shot_seat`), and the
film re-arms the shot onto them from the seated pose; the film's camera then tracks retail's to
a unit or two through arm 2. An arm that drifts the camera words itself every pass past a
one-frame cut has no shot walking (`RetailBattle::cam_drift_owned`): the cut's increment is its
whole gap, so the drift's gap read one frame left, and re-armed onto the cut's pose
`noaru_songi_genocidal_cannon` opened five drifts behind retail and stayed there to arm 3's cut
(camera `150` px). It takes no seat. The caster's clip cursor is the other: a module that gates on its
countdown leaves the clip free-running, and the replay reached the gate `128` cursor units
ahead of retail's, so the lips stood shut where retail's frame has them open. A `--physical`
film seats the state's own RAM cursor on the gate (`state_opening_cursor`), falling back on the
recording's first row (`retail_opening_cursor`'s `first_row`) when the state cannot be read. The
first row is a pass late: the probe writes it after the first vsync has run, so seated on it the
caster stands a pass ahead. Over the films both seats were measured on, the RAM's cursor reads
higher or equal on every one: Kiss of Death `.915` against `.907` (arm 2 `.901` against `.857`),
Lip King `.981` / `.959`, White Shield `.967` / `.960`, Bull Charge `.968` / `.950`,
`battle_geremi_ogre_strike` `.985` / `.973`. Both seats are harness seats.

**The ground carries the facing.** An earlier actor of retail's round leaves its seat
turned, and the range law measures a target by its body pair, the pose centroid turned by
that facing. The engine child stands each slot on the recorded facing beside its pair
(`BattleState::forced_ground_facing`, read from the `x:z:facing` tokens of
`LEGAIA_BATTLE_MONSTER_CAST` / `LEGAIA_BATTLE_INFLIGHT`). Recorded from
`battle_tunnelc_xain_strike`, Gala had struck Xain earlier in the round and faced `839`;
her body pair stood `425` from Xain against a reach of `416`, so Bloody Horns' arm 0 walks
one pass in. Unturned she stood `398` off, the engine skipped the walk and Xain cast from
`67` units further back: the film read `.799` that way and `.873` seated. A recording made
before the probe wrote the facing carries bare `x:z` pairs and replays the unturned stand,
so re-record it (`--recapture`) rather than read a skipped walk as a port defect: re-recorded,
`--range-trace` reads arm 0's poll (`ra = 0x801F7280`) on Gala's body `(85, 374)`, the
engine's on `(84, 376)`, and both walk Xain one step to `(388, 575)`.

Both sides also write `creature.csv`, the summon creature's clip, staged byte,
cursor and stand per row (slot 7's `+0x1D9`, `+0x1DA`, node `+0x68`, `+0x34..+0x38`), so a
walk or a clip the engine does not carry reads directly: Jedo's creature stood at
`z = -0x800` where retail's advanced to `-0x400`. The Done band includes a flute's flee
state `0x65`, so the Spikefish cast ends cleanly. A cast's arm can run longer in retail
than its countdown says: the frame step stops at 4 while a heavy arm's real frame runs
past 4 vsyncs, so the module's word drains slower per vsync. Ozma's arm 6 runs 462
vsyncs to the engine's 191. The pairing keys on arms, so those frames pair by arm.

### The ghost trace

`--ghost-trace` stops at the after-image walk's draw call (`jal 0x80048A08` at
`0x8004950C`), where the node `s1` already holds the ghost's ring slot: its
position `+0x14..+0x18` (`gx`, `gy`, `gz`), cursor `+0x68` (`gcur`, sixteenths of a
keyframe) and clip record `+0x4C` (`grec`). Beside them stand the actor `s4`'s
live ring slot 0 (`lx`, `ly`, `lz`, `lcur`, `lrec`), its rate `+0x21D`, the ghost
entry's part and frame counts (`parts`, `frames`, the `+0x88` header) and loop window
(`loop_to` `+0x85`, `loop_end` `+0x86`), the live actor's `+0x21B`, `+0x1DA`, `+0x14C`
and `+0x1DC` (the words `FUN_8004998C`'s next-entry rule reads off the live actor
whatever entry it decodes), and each clip-morph slot's keys (`m1`, `m2`, bytes 1..4 of
the slot `+0x04` / `+0x08` points at, `-` empty). The engine writes the same rows with
`--engine-env LEGAIA_DIAG_CAST_GHOSTS=1` (`engine/ghosts.csv`, no header: `tick`,
`depth`, `seat`, the ghost's position and whole-keyframe cursor, the history's front
slot's, then the ghost's morph lanes as `lane:weight`), the walk's plan off the pose
history.

On `battle_korb2_kemaro_strike`'s walk back the two files part on one word: at the
same ghost position retail's morph weight is a pass behind the engine's (cursor `80`,
weight `0`, where the engine's slot held `1024`), and the engine's front slot stood a
pass behind its body's drawn position. The node tick shifts the ring after the pass's
root motion, and the engine had pushed it before, so every ghost stood a pass further
back than its pose ([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)).
The next-entry rule never reaches the ghosts here: of the three films' ghosts only two
sit on a clip's last keyframe with a fraction, so the live actor's words it reads are
not what parts them.

## The camera against the step

`cam.csv` on both sides read at the score's own pairs (`shown_vsync` on retail's
side, `engine_tick` on the engine's) is the camera's error frame by frame. Set
`--retail-steps` beside the plain run and the two together split it: what the seated
run closes is the frame step's, what it leaves is the framing law's or the seat's. On
`balden_swordie_v2_pre_vacuum_slicer` the seated run leaves `.3` px of the plain run's
`4`, and the whole of that gap is the step ([the frame step](../subsystems/battle-stage-camera/frame-step.md)).

The party Tactical Arts chains in `jou` are the same shape. Retail's frame cost (`cost`,
the ring's newest entry) climbs over the strike loop from `551` to `699` hblanks and
reaches the clamp a frame ahead of the arts shout's commit, so the commit pass already
runs at step `4`; the engine's costs sit at `630..656` and reach the clamp on the pass
after the cue. Mid-stream, retail has one frame at `652` (step `3`) between clamped ones.
A frame within a few hblanks of the `0x2D0` boundary is the emulator's cost, not a game
rule, so the port does not fit it. Seated on the recording's steps (`--retail-steps`),
`battle_jou_party_vahn_chain_open` reads `.915` against `.890` on the engine's own, and
`battle_jou_party_gala_chain_open` `.935` against `.860`.

The track starts where the recording does: on the cast's begin, or on the capture's gate
for a film that opens on a state's own action (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). The
engine runs the whole fight up to that pass, the rounds a drive replays and a mid-cast
state's opening passes among them, and those run on the fight's own steps and spend none
of the recording's frames; the pass the film opens on is the key's first frame
(`RetailStepTrack::arm`). Counted from the fight's first pass instead, a monster cast's
replay ran its earlier rounds' Done bands on the cast's own frames and skipped the arm
table, and `rugi_rogue_pre_element_change` read `.804` against its plain `.954` (`.970`
started on the cast). The seat still does not fit every capture-band film: on
`battle_dohaty_dohati_chaos_breath_mid_cast` retail's arm 1 runs `65` frames at step `4`
over `390` vsyncs, the engine on the track runs the same frames in `259` ticks, and the arm
reads `.47` against the plain run's `.93`. Read a film the track takes down as the seat's
miss, not as the law's.

The pass that arms the track has opened its frame already, on the engine's step: on a
pre-cast film that is the inject pass that leaves the SM in `0x28`, priced on the lead-in's
table (`595`, step `3`) where the recording's frame runs on the prompt's ring (step `2` on
seventeen of the enemy set's fifty-three pre-cast films). Arming re-times that frame from the
tick it opened on to the step of the recording's frame just ahead of the key's first
(`RetailStepTrack::entry_step`, `BattleFrameClock::retime_open_frame`). The lead-in's census
reprice (`World::reprice_opening_pass_on_census`) stands down under an armed track: it had put
the engine's census price for the cast begin back over the step the track had just handed the
next pass, so the first `0x29` frame ran the engine's step. With both, `ropeway_orb_pre_jewel_beam__2D`
reads `.988` against `.948` on the recording's steps and no other pre-cast film moves more than
`.003` (Megaton Press `.978` to `.981`). The plain film is untouched: its pairs follow the game
clock, so the cast begin's frame length alone moves no pair, and its own price is close to
retail's. Over the fifty-three, the port's census price for the `0x28` frame sits a median `2`
hblanks under the recording's (`-32` to `+22`), and only Orb's Jewel Beam crosses the `0x1FF`
rung on it (`516` against `503`).

A film that opens on the capture's gate has no arming pass of its own to re-time: the
gate tick stands inside retail's frame at the state's instant, which the engine opens on
the seated cost ring's step. That need not be the step byte the state's frame was paced
on, and the frame-phase seat (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`, the vsyncs to the
recording's next pass) only lands on the recording's own step. On a track the gate's
frame takes the recording's step first (`World::seat_retail_gate_step`).
`battle_bylon_gimard_v2_tail_fire_mid_cast` opens on step `2` with a ring whose law
reads `3`: its first pass ran a tick late on a step-`3` frame, and every later pass of
`0x2B` sat a step behind retail's on the film's clock.

<a id="a-frames-step-belongs-to-its-own-pass"></a>

**A frame's step belongs to its own pass.** A track line is one value of the frame
counter (`gp+0x480`, bumped at the head of `FUN_80016B6C` at `0x80016BA8`), keyed on
the state on the frame's first row and carrying the step on its last. The pass's logic
runs after the counter's first row: across the recordings no change of state or phase
lands on a frame's first row, so that row holds the state the pass opens on, the state the
pass before it left. The step column is the pass's own drain. Water Crystals' arm
countdowns (`capture_countdown::WATER_CRYSTALS`, re-armed by `Add`, so a residue carries)
end every arm on the frame the recording shows when each pass drains by its own frame's
step, and a frame late when it drains by the frame before's: arm 1 opens behind a
step-`3` frame and its eight step-`4` frames drain `256` exactly. A retail pass also
spans its own step: the next pass's logic lands that many vsyncs later. So the track
hands a pass's step on as the pending step the next frame claims
(`World::take_pending_frame_step`), the way an arm table's goes in, and the next pass
both drains by it and spans it; the arming pass hands on the recording's first. Keyed on
a frame's last row with its own step and re-timed onto the frame the pass had just
opened, every frame spanned retail's length while the pass after it drained by the
frame before's: Water Crystals' first arm-1 pass drained `24` where retail's drained
`32`, and the one step-`3` frame of arm 3 fell outside it, so arm 3 ran `128` game frames.
A recording that opens on a state's own instant can open on a frame whose pass ran before
the first row; no `rand()` draw lands in it (every battle pass makes the frame driver's
discarded draw), and the track leaves it out. Handed on, its step ran Lip King's first
arm-1 pass on the leftover step `3`, and Kiss of Death read `.899` where it reads `.993`.
The rows cannot see a draw ahead of the first row, though: a first frame whose logic ran
before the recording shows one word throughout. The state's seed word (`0x80009010`)
can. Where the first frame's word differs from the state's, that frame's pass drew
between the state and the recording, the engine runs it from the gate (its first pass
draws onto the first row's word), and the track keeps it, however many rows it holds.
That pass opened on the state's instant, so the track keys it on the state's own key
(`ctx[+0x07]`, and `ctx[+0x279]` inside the bands), not the first row's, which already
holds the state the pass left: a strike state's opening pass leaves `0x1E` for `0x1F`, a
capture band's leaves phase `0` for `1`, and keyed on the row, the kept step went to the
pass after it (`tunnelb_mush_mush_strike` `.960` to `.905`, Lip King's Kiss of Death `.994`
to `.895`, Chaos Breath `.984` to `.719`). Dropped where the key holds, `0x2B` of
`battle_jou_zenoir_v3_grand_claw_mid_cast` handed out its first step `4` a pass early
(`.967`, kept `.999`), and so did King Frog's strike (`.958`, kept `.982`) and Neo Grude's
(`.975`, kept `.994`). Left out, every later pass of
`battle_garmel_zenoir_fire_claw_mid_cast`'s film ran the step of the frame after
retail's: the projectile flew a step-`3` pass where retail's flew a step-`2` one, and the
trail it drops stood `29` units along the flight. On `--retail-steps`, `0x2B` reads
`.883` to `.973` and the film `.933` to `.970`; Moldy Breath `.977` to `.997`, Thunder
Burst `.986` to `.990`; Kiss of Death, Twin Tomb's strike, Kemaro's `0x90` and Plasma
Strike read the same. A harness seat.

On a strike state the kept frame is the walk's: `battle_retona_king_frog_strike`'s state
holds the walk's cursor `168`, its first row `192`, and the engine walks `168` to `192` on
its first pass. Left out, the frame handed each later pass the step of the frame after
retail's: the walk's step-`4` passes landed a pass early, its cursor stepped `32` where
retail's stepped `24`, and the camera stood a pass ahead. Kept, the camera stands on
retail's every row, and Nova Lv3's strike reads `.984` to `.989`. Keyed on the first row's
phase instead of the state's, a capture band kept its frame on the wrong key: Kiss of Death
`.894`, Thunder Storm `.996` to `.927`, White Shield `.995` to `.851`. A harness seat.

`body.csv` and `seats.csv` are read at another point in the vsync than `rates.csv`, so on a
commit vsync the clip column can still name the outgoing clip while the cursor is already
`0` and the rate the new clip's. `battle_jou_party_vahn_chain_open` shows clip `0x10` at
cursor `0` on the vsync before `0x11` appears. This is the commit of `0x11` read early,
not a re-commit of `0x10`.

A `--physical` film has three traps of its own, each closed in the driver or the
recorder. It keeps the capture's re-seat (`PHYSICAL_KEEP_ENV`), which stands the round
on the capture's ground; it lets go of the drive at its gate
(`ScreenshotConfig::battle_drive_released`), because the drive's steer pins the yaw
counter for as long as the state lasts and leaves the camera short by what the state
would have drifted, and the release also answers the two capture-band polls the drive
held (`prev_action_cleared` on `0x6F`, `sound_bank_ready` on `0x6E`), which nothing
else answers once the drive stops: a state saved inside `0x6F`
(`battle_map01_gomboo_steal_mid_cast`) otherwise parks the band there for the whole
run, and the release also stands every seat on the capture's ground, its live pair
and heading (`LEGAIA_BATTLE_GROUND_SNAP`, `ground_snap::snap_battle_ground` with no
body pair), because the action framing's yaw is the counter less the framed seat's
heading and the replay's rounds need not have turned or walked a seat where retail's
did (`battle_nilboa_amethyst_heal_mid_cast`'s two monsters stood at `0x800`, the film
`.795` to `.866`); and the score keeps the recording's first action only
(`Side::first_action_only`), because a recording's tail can hold the next actors'
whole turns, and the alignment prefers a later actor's complete run of states to a
capture that starts inside the strike loop. The first action is the one the first
frame shows: an inject ahead of an earlier actor's turn
(`party_basic_attack_vs_gobu_gobu`, where Gobu Gobu acts before Vahn's cast) logs
that turn's Done band before any frame, and the cut does not count it. A strike's
second clip and every melee roll are
a draw, so a strike film wants `--strike-deal`, or it scores another hand: Thermo's
strike lands clip `7` twice on the engine's stream where retail's second is `8`.

A party art's film can also open on another target. The replay plays the capture's
earlier rounds on plain Attacks, and a harvest's opening rounds sat out on Spirit, so
the replay's swings can kill the monster the capture holds standing, and the acting
seat's art lands on the next one: `jou_gala_heavens_drop_strike_h6`'s Gala struck slot
`4` where retail's strikes slot `3`, the camera stood some `950` units of yaw off, and the
film read `.764`. The driver reads the two sides' first body rows, and when the target's
live pair parts by more than a body's width on a party film it records the engine side
again with the other members on Spirit (the drive's `spare`); `engine-spare.txt` in the
film directory remembers it. Re-recorded, the film reads `.946` and its camera is retail's
through the strike states. A harness seat.

Two more seats stand the gate on the state's own instant rather than on the
still's. The capture's clip seeds (`LEGAIA_SEAT_BATTLE_CLIPS`) put each body on
the displayed frame, two passes older than the RAM, which is right for the still
and wrong for a film that runs on from the gate: the driver seats the acting body's
clip and node cursor read off the state (`state_opening_cursor`,
`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`, taken on the gate's tick). The seat lands a
one-shot clip too (`World::seat_acting_clip_cursor`), where a still's clip seed
re-poses only a loop: the cast clip the gate stands in was committed on the replay's
clock. Refused, Caruban's Fire Breath clip `9` opened its films a step-`2` pass ahead
of retail's (cursor `48` against `40`), case `0xA`'s yaw, which reads the cursor, ran
`15` units ahead, and the full-party films read `.930` / `.927` where they read
`.964` / `.959` seated. It moves a one-shot only within a pass of the replay's
cursor (`16` units): a state saved mid draw tick can hold an after-image's older
cursor in the node word, and `cave01_theeder_thunderbolt`'s `8` stood its
Thunderbolt `32` units behind the body retail's recording shows. The other bodies stand on the state's RAM too
(`state_body_cursors`, `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS`, loops only): the still's
clip seeds land on a capture frame a film never reaches, so the party idled on the
replay's phases (`132`, `72`, `108` where the `_2_` state holds `96`, `112`, `48`),
and seated the two films read `.967` / `.963`.
A spell film seats them on the cast begin with the caster's cursor, from retail's
own begin row (`retail_begin_body_cursors`: the first `rates.csv` / `seats.csv` row
under `0x28` / `0x3C`, on engine slots): its replay idles the bodies through a fresh
fight, and `teien_berserker_pre_spore_gas`'s party reached the begin on `72`, `36`,
`72` where retail's stands on `0`, `0`, `96`. Seated, that film reads `.983` for
`.925` (arm 1 `.808` to `.98`) and `rugi_berserker_2_pre_spore_gas` `.973` for
`.965`. `--no-body-seat` leaves them on the replay's. A harness seat.
A cursor inside a loop's last keyframe span seats where it stands (`MonsterAnimPlayer::seek_sixteenths` clamps on the last sixteenth, not the last keyframe's start): the natural-end test reads whole keyframes, so retail's `132` on a nine-keyframe idle wraps on the next step-`3` pass. Seated on `128`, `chitei2_gilium_strike`'s Vahn wrapped a pass late, stood one idle keyframe behind when Gilium's hit turned him, and took heading `108`, where the bearing off retail's pose that pass is `110`; his backstep's `x` then floored a unit short of retail's `-3` each pass and Gilium's strike yaw ran `+9`. Seated, the film's camera is retail's to the unit.
And a monster
striker's committed queue `+0x1DF..` goes on the drive (`state_strike_queue`, the
`q` field) unless the still already steered it: the picker drew those clips before
the state was saved, and a replay that reached the gate on another pick swings
another clip. `battle_geremi_ogre_strike`'s Ogre walked from cursor `72` where
retail's stood on `96`, then swung `09` where retail's queue holds `07 07`; seated
on both, every segment runs retail's length and the film reads `.983` for `.920`.
Neither is a deal: both are bytes the state holds, and `--strike-deal` still owns
the later draws. A still gated on the first swing's clip and cursor (the drive's `k`
/ `u`) has steered it already, and the driver adds no `q` there: steered again on
top of that gate, `battle_rugi_barra_strike` and `battle_taiku_topaz_strike` never
met it and recorded no frame (now `.995` and `.987`), and
`battle_dohaty_nova_v2_strike` reads `.993` for `.976`. A harness seat.

A capture director's saved seat pairs are RAM the gate stands on as well. Scythe
Wind's arm 2 saves the caster's live pair (`0x801F89DC`) and arms 3 and 4 write it
back on every pass, as arms 0 to 4 do the victim's (`0x801F89D4`), so on a gate inside
those arms each saved word equals the live pair the state holds. The replay saved its
own on the passes before the gate: `battle_dohaty_nova_v2_scythe_wind_mid_cast`'s
replay was still walking in when its arm 2 ran, so the saved pair stood `72` units
nearer the victim than the state's, the gate's first pass carried Nova there, and the
Done band framed her off retail's seat (case 6's yaw `66` units off, `.726`). The gate
re-takes the pairs off the seated ground (`World::reseat_capture_pins_on_gate`,
`scythe_wind_reseat_pins`): the film reads `.953` for `.919`, its camera `1.66` px
for `3.76`. A harness seat.

A cast whose hits are the melee kernel's takes the deal too. PROT 0952's Astral
Slash stages Gaza's four-beat clip, each beat a block roll: retail's first roll
lands and the three behind it cannot block a victim mid-reaction, while the
replay's own stream blocked the first and so all four. The capture's drive
holds no strike hand there, so `--strike-deal` deals the hit words alone
(`strike_deal::deal_hit_words`), from a recording made with `--hit-trace`.

<a id="the-headings-stand-with-their-pairs"></a>

The headings stand with their pairs. A strike's attacker re-faces every pass onto its
target's body pair, which the target's heading turns about its live pair, so a heading
seated on the replay's pair moved the attacker's bearing off retail's: in
`battle_dolk_drake_ghost_strike` the drake stood `15` units off its captured pair, and
Vahn's captured heading `145` swung the framing's yaw a further `30` units round
(`.876` with no heading seated, `.814` with headings alone, `.964` with pairs and
headings). `battle_balden_devil_pump_strike` (`.898`, `.842`, `.920`) had its whole row
up to `168` units off. `battle_vell_nighto_49_strike` (`.741`, `.697`, `.688`) is the
case where the heading was right and the frame step was not: its films read low until
the frame's draw load drove the step
([the frame step](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-frames-draw-load)).

<a id="the-frames-after-the-gate-run-on-the-captures-ring"></a>

The frames after the gate run on the capture's frame-cost ring. A replay whose
history left the party's step inside its sixteen passes, or one that replays a cast,
keeps the default step up to its gate (`LEGAIA_BATTLE_PARTY_STEP=0`,
`RetailBattle::replay_keeps_default_step`), which is what the stills measure best on.
Held for the whole film, the pin would run a full party's strike at `2` against retail's `3` from its first frame and drift the yaw two units a pass, so the seed also hands
the child the capture's ring `0x80084098` and cursor (`LEGAIA_BATTLE_COST_RING`,
`frame_cost_ring`). At the gate release the child stands the engine's `FrameCostRing`
there and lifts the pin (`World::seed_frame_cost_ring`), so the frames after it take
the ring's step and then the measured costs
([the frame step](../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds)). It is a
harness seat: the walk up to the gate is unchanged and no play path reads it. Over the 81 strike films step agreement with retail reads `.90` with it, `.80` without, and the mean `within` `.842`
against `.838`; Cort 181's strike reads `.860` against `.763` (yaw error `5` against `86`). Only a capture in the strike loop `0x1E..=0x20` takes the ring; a cast keeps its
pin past the gate: its module arms run on their own step tables, and the Death Game films lost `.05` of `image` off the pin while
their yaw closed.

An injected cast seats the caster's clip and cursor on its begin
(`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`) beside the pose: a heal's `0x3D` waits out the idle
the caster stands on.

## The camera channel

`legaia-engine cast-sequence-score` writes `camera.csv` beside the report: **every**
retail vsync row paired with its engine tick, RAM against RAM, on the segment
alignment and the game clock the image pairs use, so no display lag. Each row holds
the pass step, pitch, yaw, the TR trio and the focus pair on both sides. A summon module's
seek arm holds the engine's whole frame, so its still ticks are left out of the pairing's
offset, as the image pairs leave them: paired one for one they read as a pan the engine
stopped. `--camera-only`
writes the file and reads no frame, so a recording whose frames have been deleted
(or one made with `LEGAIA_DIAG_CAST_SEQ_EVERY` raised to skip them) still scores.
The driver forwards the flag.

[`cast-camera-rank.py`](../../scripts/ci/cast-camera-rank.py) reads a directory of films
and ranks them by the camera error instead of the image score: per film the first
row past `--px` pixels, the error held for `--sustain` rows per channel, and two pixel
columns, the mean displacement of six world probes around retail's focus projected
through each side's pose. `raw px` is the pair's own error. `law px` takes the best
engine tick within one frame step of the pair, so a pass boundary that fell a vsync
apart reads as pacing, not as a framing error. A shot that dollies through the eye (TR z
below `800` on a module's fly-by) counts zero rather than an unbounded number. Two
directories compare, by film name.

Read the top of the list against the mechanisms it has held: a capture body with no
camera director holds the pose `0x6F` left (a `law px` in the tens across whole arms);
a finishing arm that stores the wrong yaw counter leaves a Done-band yaw error that
grows along the ease; a film that opens inside a module arm or in `0x71` carries the
state's seated pose, not the arm's tween, and its first segment is the harness's, not
the game's. An engine seat at another `acting` seat than the retail recording is a
pairing artefact as well. These are read off the film, not the score.

A tween whose engine column reads retail's previous row on every pass, from the arm's
first row to its last, is a shot armed a pass late: the body-paced Seru directors made
an arm's pass shot on the next arm's first tick until the host called them again behind
the body ([cast module](../subsystems/cast-module/notes-directors.md#body-paced-directors)), and the
`0x88`, `0x8A` and `0x8B` films read `.04` higher with it.

## The pairing rule

Frames pair on the action-SM clock, never on wall time:

1. **Segments.** Each side's rows fold into runs of one key. The key is the
   action state, except inside the slot-B module (`0x35` / `0x36`) and the
   capture module (`0x70`), where it is the module phase `ctx[+0x279]`. The
   module paces its own arms ([cast-module.md](../subsystems/cast-module.md)),
   and which of the two band states an arm runs in is a separate observable:
   the report counts pairs whose states differ under one phase key.
2. **Alignment.** The two segment lists align by longest common subsequence
   on their keys. A state one side visits and the other skips leaves the rest
   aligned and shows up as a one-sided segment row.
3. **Display lag.** A retail grab shows the image two passes old
   ([Replayed casts](retail-compare/battle-casts.md#replayed-casts)), counted in the
   flip routine's wait ends rather than in vsyncs or counter bumps
   ([below](#the-flip-on-a-wait-end)): the image up between two wait ends is
   the one built by the pass whose state stood up to the wait end before
   them. On an on-time step-`1` or step-`2` frame this is the row `2 * step`
   vsyncs earlier; a slow frame keeps its image up for every vsync it
   overran, and the grab on a late frame's bump still shows the image
   before. `horn_summon` enters module phase 9 on a seven-vsync step-`4`
   frame, and its close-up reaches the screen fourteen vsyncs later, not
   eight: the vsync rule scored the phase-8 shots still on screen against
   the engine's phase-9 close-up. A
   capture without the frame counter falls back to `2 * step` read off the
   grab's own row; with it, a grab of the pass ahead of the first row has no pair.
   A first row read inside a pass, between two of its draws, opens none: the word
   moves on the second row while the camera stands on that pass's pose already
   (`Side::opens_inside_a_pass`, and `_one_pass` for the step track).
   `garmel_vera_v2_heal` paired a pass late without it (`.964`, `.998` with). `--retail-lag <n>` fixes it instead. The engine renders the tick it
   just ran and takes no lag. On a cast whose close-up the engine already
   matches, `auto` scores those segments higher than a fixed lag of `0`, `2`,
   `6` or `10`; a re-score with `--score-only --retail-lag` repeats that check.
   A screen fade reads its own table
   ([retail-compare](retail-compare/battle-effects.md#the-double-buffers-phase-is-a-draw-tick-phase)): where
   the grab's `fade_back` is `1` and the paired engine frame shows a fade
   (the recorder's `fade_level` above `0`), the pair is keyed one game frame
   back instead of two (`FADE_FRAMES_BACK`, the report's `fade_pairs`). A
   recording without the column keeps the two-pass law. A run of `fade_back`
   `1` rows that ends with no fade is the fade's end, not a younger one: the
   table being built no longer links the quad, and the pair stays on the
   scene's own pass (`fade_spent_at`). On the
   `battle_kor_spoon_strike` Zenoir film the summon's white rise scored `.44`
   under the law and `.80` at a fixed lag of `0`, which read like a display
   rule; the state's RAM says otherwise. Every vsync of the rise links the
   fade in the current table (`fade_back` `2`), and the flash-in's block on
   the first `0x34` row already holds delay `17` of its `20`: the actor ticks
   on its spawn pass, and the engine's fade stood one pass behind retail's
   until it did too (`spawn_screen_fade`).
4. **Offset.** A retail frame `k` vsyncs into its segment, measured on the
   [game clock](#the-game-clock), pairs with the engine frame `k` ticks into
   the aligned segment, clamped to that segment's last tick. An engine arm
   that ends early is compared at its last frame for the rest of retail's
   arm, which is what a viewer would see. The offset runs from the key's first
   row, inside the frame whose pass moved the key, so on a step-`4` arm the pair
   reads a retail image up to one step older than the engine tick it scores:
   Ozma's arm 6 shows a constant `2` in pitch and a flipped shake bit. Counting
   from that frame's last row zeroes those camera words and drops `within` on
   the same casts (Iota `.508` to `.477`, Ozma arm 18 `.567` to `.347`), because a
   part or fade spawned by the pass already took that frame's whole step in
   retail and one tick in the engine. The rule stays; read a small camera residual
   on a slow arm against it.
5. **CD-seek waits.** A summon module's seek and poll arms are paired inside a
   tolerance window instead of strictly ([CD-seek waits](#cd-seek-waits)).
   Everywhere else the rule above holds as written.

Each pair is scored with the corpus metric (`within`, the fraction of `8 x 8`
blocks within `24` per channel; [The image channel](retail-compare.md#the-image-channel)).
A pair whose retail frame has mean luma above `230` (a white flash) or below
`8` (a fade) goes into its own count and stays out of the mean. The cast's
number is the **mean `within` over the remaining scene pairs**.

<a id="the-flip-on-a-slow-step"></a>

### The flip on a wait end

The flip routine `FUN_80016B6C` runs once a frame's pass has built its
ordering table. It bumps the frame counter (`0x80016BA8`), waits `VSync` on
the step that pass drained by (`0x800171C0`), flips, and draws the table. The
next pass starts when the wait ends. Three things follow, and the pairing
reads all three off the `frame` and `step` columns (`Side::wait_ends`):

- **A wait ends** on the bump's own row when the pass ran past its step, and
  otherwise that step after the wait end before it. The `rand` column says
  which: the battle frame driver draws at the head of the pass the wait lets
  go, so the first row past a bump whose seed word moved is the vsync after
  the wait end. The counter alone cannot tell a step-`2` frame that keeps
  its step from one that runs a little past one vsync, and the second is the
  common case: a step of `2` is what a frame costing over a vsync sets. A
  recording without the column falls back on the counter.
- **The recording's first run** is cut by its start: its bump fell before the
  first row, so its wait is counted back a step from the next bump, and a wait
  that falls before the first row is not in the recording. On the on-time
  step-`3` frames of `battle_jouind_gilium_lv3_strike` the head draw sits on
  the row after every bump, so each wait ends on its bump's row. Counted
  forward from the first row as if it were a bump, the pass ahead of the first
  wait end took a whole step in a row or two, and every pair of a `--physical`
  film's opening segment, which starts on the state's own first vsync, sat a
  pass late: that film read `.875` against `.975`, and Tri-Somersault's cues
  `.607` against `1.000`. A cast film starts at its inject, ahead of every
  segment it scores, and reads the same.
- **A pass's state** stands on the rows from the vsync after the wait before
  it to its own wait end. A pass that takes longer than a vsync therefore
  shows its state a row or more ahead of its bump, and a row's counter does
  not say which pass its RAM belongs to.
- **The image up** between wait ends `k` and `k + 1` is the table of the pass
  whose state stands up to wait end `k - 1`.

A RAM image on every vsync of PROT 0904's arm 4 (`LEGAIA_RAM_AT`) shows all
three. The arm's held rise is a ten-frame fade whose block (the actor parked
at `ctx[+0x102C]`, block at `+0x7C`) steps by the frame step, and the frames
go from one vsync to three as the rise lands:

| vsync | counter | step byte | block, tenths | grab shows |
|---|---|---|---|---|
| 554 | 1596 | 1 | 1 | |
| 555 | 1597 | 1 | 2 | |
| 556 | 1598 | 1 | 3 | |
| 557 | 1598 | 1 | 4 | 2 |
| 558 | 1599 | 2 | 4 | |
| 559 | 1599 | 2 | 6 | 3 |
| 561 | 1600 | 3 | 6 | 3 |
| 562 | 1600 | 3 | 9 | |
| 563 | 1600 | 3 | 9 | 4 |
| 565 | 1601 | 3 | 9 | 6 |

The grabs on 567 and 569 still show `6` and the one on 571 shows `9`; a
grab's tenths are its mean luma read against the engine's frame at each
tenth.

The block reads `4` on vsync 557 while the counter still reads `1598`: the
pass has run and its bump has not. Counted in counter runs, the grab on 559
keyed on the row two bumps back (555, the block at `2`) where the screen
holds `3`, and the game clock gave the two rows of counter `1598` one pass
between them where they hold two. Arm 4 scored `.054` that way against an
engine whose block matches retail's row for row from the spawn pass; on wait
ends it scores `.907`. Aluru's arm 4, on the same ramp of frame cost, scores `.775` on wait ends against `.277`, and Theeder's arm-11 flash, a step
ahead otherwise, `.899` against `.850`. The band's `0x33` state, step-`2` frames a little over a vsync long, reads `.997` on
every film of the set, against `.880`.

The pair's engine tick is the last one of the pass, as the keyed row is the
last of retail's. Where the engine's two ticks of one pass draw different
frames the score says so: on the lone-caster Vera recording the monster near
the camera drew as a ghost on the first tick of the `0x28` pass and solid on
the second, where retail holds one look a pass, and `0x28` read `.910`. The
engine ran the near-camera ghost pass `FUN_8004DC68` every tick; it is the
controller node's, once a pass (`World::tick_battle_camera_ghost`), and run so
`0x28` reads `.999`. Palma's arm 5 is the other arm the count of counter
runs had flattered: its five-vsync step-`4` frames read `.789` pass for
pass, and `.899` against the engine tick four earlier. The camera channel
named the cause: the arm-4 exit's pan sets out from TR x `-0x2000` and TR z
`0x2000`, which the module stores straight, and the engine's stored-value drift
was repeated for the rest of a pass that handed over on its first tick
(`ArmDirection::rest_drift`); with the arm's first pass on retail's step `2`
the arm reads `.943`.

On frames that keep one length the two counts agree, which is why the
earlier measurements hold. On the lone-caster Odd Dimension recording
(`0x93`), of the `596` pairs of grabs two vsyncs apart on step-`4` rows,
`579` change exactly when a bump lies between the rows before them: a frame
there runs past its step, its wait ends on its bump's row, and the flip
shows on the next vsync. A RAM image taken on the last row of a step-`4`
frame `F`, its current ordering table rasterised with `ot-raster.py`,
matches the grabs one and three vsyncs past frame `F + 2`'s bump and not the
grab on it.

## The rand stream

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
[frame span](../subsystems/battle-stage-camera/frame-step.md#a-frames-span)'s.

Seeded at the cast's begin (`--rand-at 0x28:0`), the stream is also a probe of
the engine's frame pacing: the battle frame driver draws once a pass
(`FUN_80046A20`), so the first word the engine reaches early or late names the
pass where its frames part from retail's. On the lone-caster
`party_basic_attack_vs_gobu_gobu` films that is how the summon close-up's
step drop and the ring's one-pass lag were found
([the frame step](../subsystems/battle-stage-camera/frame-cost-lead-in.md#what-the-ring-holds));
with both in, the draws hold word for word through `0x34` and part at the
module's CD-seek hold.

### An arts film's sparks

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

### The cast-begin seat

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
([state `0x32`](../subsystems/battle-action.md#state-0x32---summon---invoke)), which the port reads off the module image. The lone-caster films also part at the module's CD-seek hold unless the band's opening arms are priced on their own (`s85`'s arm 3 draws `117` in retail, `101` priced off the ordinary frame)
([the band's pass count](#the-bands-pass-count)).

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
([effect VM](../subsystems/effect-vm.md)): arms 16 and 18 read `5724` and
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
opening on its second pass ([the frame step](../subsystems/battle-stage-camera/frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left))
the volleys fall on frames `24`, `32`, `40`, `48`, `56` and `64` of arm 5 on both
sides, and the per-frame draw counts agree for its first seventy frames.

A cast whose outcome is a roll parts on the deal the same way, and the sound
channel shows it first. `battle_korb2_mage_void_accessories_mid_cast` scores a
cue score of `0.000` on the engine's own stream: retail's arm 3 rolled "Nothing
happened.", the engine's stripped the accessory and played the victim's knockdown
and its three cues. With `--rand-at 0x70:3` both sides miss, the cues score
`1.000` and the frames `.773` against `.756`.

Aluru's `0x8E` film in [`seru.txt`](../../scripts/ci/film-sets/seru.txt) needs a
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
scatter ([Thunder Storm](../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm)). With
those three ported the seeds agree call for call, and `--retail-steps --rand-track`
deals retail's damage on both recordings. On `--retail-steps` alone the stream enters
the cast on the engine's own words, so the numbers there are a deal, not a defect.

It does not help every film. A draw that replays the words on another input parts with
the words right: the streak ribbons drew other bolts on retail's seeds while the hosts
re-ran each call on the drawn camera, until they drew the packets the dealing call built
([PROT 0909](../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro)). The words are retail's frame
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
([keyed on the state a pass opens on](#a-frames-step-belongs-to-its-own-pass)) the engine
runs the step-`3` pass where retail's does, arm 3 runs `131` game frames, and with
`--rand-track` the hit reads `113`. Grade `disassembly` + `capture`.

### The Seru set on three seats

Run three ways, plain, `--retail-steps` and `--retail-steps --rand-track`, the 29 Seru
films of [`film-sets/seru.txt`](../../scripts/ci/film-sets/seru.txt) split their residue.
An arm the step track lifts is the frame's cost; one the rand track lifts is the
deal (Gizam's bubbles, Aluru's and Iota's ray fans, Ozma's arm 21); an arm that reads
low on all three seats is the model's or the draw's. Ranked by the pairs it loses on
its best seat, the held arms are the place to read the disassembly, and the camera
classes found there are each a few lines of the director:

- a shot that frames the victim's or the creature's display pair `+0x3C` / `+0x40`
  where a read of the seat frames another point ([cast module](../subsystems/cast-module/notes-summon-creatures.md#the-victims-display-pair)):
  Barra's arm `0xF` `.630` to `.941`, Gizam's arm-9 cut `.845` to `.997`;
- Kemaro's victim under the tint pass's cursor-dim arm, and its shots on the arm-9
  part's height (arm `0x12` `.638` to `.820`).
- an arm step that is a fixed amount a **pass**, not a frame product: Nova's arm-16
  victim turn and camera yaw ([cast module](../subsystems/cast-module/notes-directors.md#body-paced-directors)),
  which on retail's steps add turn for turn with the recording (arm 16 `.690` to
  `.724`, film `.865` to `.881`);
- the ground shadow's pitch / roll gate, which reads the battle body's `+0x44` /
  `+0x48` ([renderer](../subsystems/renderer.md#the-ground-shadow)): Kemaro's frozen
  victim casts none (arm `0x12` `.820` to `.825`).

The step track has a seat's own trap: a pass that applies the recording's step after
the SM step that runs the module has the module pass and the director read, on every
step change, the step the last frame ran. The track hands each step on as the
step the next frame claims ([a frame's step belongs to its own pass](#a-frames-step-belongs-to-its-own-pass)),
so the module reads the frame's own step (`World::module_frame_step`). Without it Nova's arm 16 drifts a tick a change and misses one of its 83
passes. Over the 29 films the step seat's mean reads `.909` with the hand-on against `.901` (`0x99`
`.857` to `.912`, Gola Gola's `0x8C` `.872` to `.909`). `0x9F` reads `.863` for `.895` on
arms 9..11 with it, and the lookahead is not the cause there: it moves arm 8's handing-over
tick one tick earlier, onto a pass that has two laws of its own. The rest of the pass's
camera drift is not re-applied after the passing arm's cut,
which retail builds from the drifted globals ([cast module](../subsystems/cast-module/camera.md#the-rest-of-a-handing-over-pass)),
and Terra's whirl parts and its row's orbit step once a pass, not a vsync at a time.
With both carried, the arm-7 whirl heights match a
`--retail-parts` recording part for part, the victim's live pair matches the
recording's `body.csv` through arms `0xA` and `0xB`, and `0x9F` reads `.960` on
retail's steps.

The Mushura film's arm 12 is held by its victim's stand, not by the chase or the
reaction clip: arm 6's pass steps the victim back a sixth of its body radius, and
arm 7's pre-hit turns it down the lane before the reaction slides it, and with both
the victim stands where a retail RAM image holds it, frame for frame. Over the set:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9065` | `.9079` | `0x8D` `.907` to `.922`, `0x9E` `.906` to `.926` |
| `--retail-steps` | `.9091` | `.9133` | `0x9F` `.863` to `.960`, `0x9E` `.918` to `.937` |
| `--retail-steps --rand-track` | `.9314` | `.9356` | `0x9F` `.863` to `.960`, `0x9E` `.920` to `.940` |

Mushura's arms 8..11 lift on every seat (arm 10 `.890` to `.987`). Its arm 12 chase
reads `.792` / `.750` / `.736` on the three seats, against `.789` / `.796` / `.778`:
it starts from retail's stand, and what it does from there (the targets it
trades, the hits that knock the row about) is the chase's own to read. Gilium's `0x95` loses `.002` plain, a few hundredths on arms `0xD`,
`0x10` and `0x11` whose camera stands nearer the recording's.

Kemaro's arms `0x12` and `0x13` are held by the draw: the spear that arm 9 seats and arms
13..17 walk by handle has to move with them, and arm 17's two discs, seated on retail's trio,
lie under the band wash that covers them in retail
([cast module](../subsystems/cast-module/notes-summon-creatures.md)). With both, arm
`0x12` reads `.982` and arm `0x13` `.973` on every seat, against `.825` and `.741` without, and no
other film of the set moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9079` | `.9084` | `0x90` `.935` to `.950` |
| `--retail-steps` | `.9133` | `.9138` | `0x90` `.936` to `.950` |
| `--retail-steps --rand-track` | `.9356` | `.9361` | `0x90` `.936` to `.950` |

Barra's arms 6..0xB and Gizam's arm 5 are the module's own stores. Barra's sky is a
scanline wash whose sample origin two module words slide every pass, and its arm 6
takes the ground away only from the arc's second half
([cast module](../subsystems/cast-module/notes-summon-creatures.md#barras-sky)); Gizam's arm 4 hides its
creature by its colour word as well as its flag, so it does not stand at the caster
through the phase-5 hole ([cast module](../subsystems/cast-module/notes-seru.md#prot-0906-gizam));
and Theeder prints its own captions. No other film of the set moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9080` | `.9100` | `0x8F` `.884` to `.921`, `0x84` `.874` to `.893`, `0x82` `.954` to `.957` |
| `--retail-steps` | `.9183` | `.9207` | `0x8F` `.924` to `.973`, `0x84` `.880` to `.899`, `0x82` `.962` to `.964` |

Barra's arm 7 reads `.995` on retail's steps and `.75` on the engine's own: its white
pulses are a four-record cloud cycle stepped once a pass, so where they fall is the
frame cadence, not the module.

The camera's TR y shakes are another class, each a module word the tick body steps
once a battle frame: Kemaro's arm-4 parity halfword, Puera's arms-14 / 15 alternation
word and Juggernaut's epilogue shake word, none of them stepped on every vsync of the
pass ([cast module](../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames)).
Kemaro's arm 4 drifts the pitch, not the yaw. With the three in,
`camera.csv` holds retail's pitch and TR y pass for pass through those arms. Aluru's
film takes its kill verdict on retail's word ([the rand stream](#the-rand-stream)), a
harness seat:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9108` | `.9132` | `0x90` `.950` to `.976`, `0x8E` `.835` to `.864` (seat), `0x94` `.930` to `.937`, `0x99` `.894` to `.899` |
| `--retail-steps` | `.9216` | `.9239` | `0x90` `.951` to `.977`, `0x8E` `.819` to `.849` (seat), `0x94` `.955` to `.963`, `0x99` `.913` to `.919` |

What holds on every seat after those is read against the recordings' seed words. The words a
pass draws are the LCG steps from the word the rand track seats to the frame's last one,
on either side, so an arm that draws other words parts from one that draws the same words
in another place; a `--watch 0x80009010` recording names each draw's caller (`ra`).

- **Horn's arm 4** draws retail's words, a pass apart: the sparkle loop (stager arm 0,
  every third frame at step `4`) falls a pass later against the wisp loop than retail's.
  The wisp emitter is seated by arm 3, the drive poll, which the recording holds two
  passes and the seek seat one (`retail_live_wait` `6`). With
  `LEGAIA_SEAT_DRIVE_SEEK=5` on this film arm 4 reads `.983` against `.694`; the seek
  is the recording drive's, so the film set carries it for this cast. A harness seat.
- **Horn's arm `0xB`** shows the roster panel its heal raises
  ([battle HUD](../subsystems/battle-hud.md#the-party-status-readout---and-it-has-no-gauge)).
- **Viguro's arms 10..14** keep the target plaque when the module writes the every-enemy
  code back: retail's record keeps the lone survivor's name. Its arm 12 parts by two words a
  pass where the effect walker's mirror draws are made ahead of the
  pass ([effect VM](../subsystems/effect-vm.md#engine-port)), as in Ozma's arms 18..25.
  With both, every pass of those arms draws retail's words in retail's order, and what
  is left in arm 12 is the bolts' and the floor's brightness.
- **Nova's arm 16** draws `32` words a pass for the whirlwind rings' jitter
  ([cast module](../subsystems/cast-module/notes-directors.md#body-paced-directors)).
- **Spoon's arm 8** spawns effect `0x14` every sixth pass, `24` children with two leg
  words each (`0x801DFF6C` / `0x801DFFD4`), and the walker draws one mirror word a child
  as it seeds them (`0x801E01D4`), `6, 3, 3, 6, 3, 3` over the six passes. The spawn is the calling part's stager call; run behind the walker, it walks the master a pass late and draws the same `78` words a cycle as `3, 6, 3, 3, 6, 3`. The engine takes the walker's sweeps
  ([effect VM](../subsystems/effect-vm.md#engine-port)), and on
  `--retail-steps --rand-track` every arm-8 pass ends on retail's word (`105` of `105`). The arm's image reads `.586`, as it does run behind the walker: no spawn is missing. What holds it is the heal's turn: a `--retail-parts` recording holds every
  arm-7 fan and column, and every part they spawn, `68` yaw units short of the engine's
  through the whole arm, twice the creature's facing. Arm 7 turns them to
  `0x800 - facing`, where Orb's arm 9 adds the facing
  ([cast module](../subsystems/cast-module/notes-summon-creatures.md)); turned
  retail's way, arm 8 reads `.980` against `.737`.
- **Ozma's arm 21** draws retail's words with the walker's sweeps and its image does not move: its
  residue is the step's fall partway through the arm
  ([open threads](../reference/open-rev-eng-threads.md#battle--rendering)).

Over the ten films of the Gobu Gobu set that read lowest (without the above, with it, and
with the film set's Horn seat as well):

| Seat | Without | With | With Horn's seat too | Moved |
|---|---|---|---|---|
| plain | `.8868` | `.8888` | `.8886` | `0x9C` `.854` to `.866`, `0x87` `.898` to `.907` |
| `--retail-steps` | `.8948` | `.8967` | `.8963` | `0x9C` `.856` to `.867`, `0x87` `.898` to `.907` |
| `--retail-steps --rand-track` | `.9415` | `.9447` | `.9507` | `0x9C` `.901` to `.972`, `0x87` `.916` to `.930`, `0x8B` `.929` to `.937` |

The sound channel holds `1.000` on all ten, on every seat.

Three more arms that hold on every seat are points and turns read off the wrong
word, each found by holding a `--retail-parts` recording against `LEGAIA_DIAG_CAST_PARTS`
on the rand track, where the parts' own `rand()` words already match: Spoon's heal turns
against the creature's facing (arm 8), Zenoir's rays stand on the creature's display trio
(arm 7, and Gizam's stager spawns with them), and Horn re-seats the party for its cast
(arm `0xB`) ([cast module](../subsystems/cast-module/notes-summon-creatures.md)). Over
the 29 films, no sound cue moving:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9243` | `.9269` | `0x91` `.888` to `.954`, `0x9C` `.864` to `.875`, `0x84` `.893` to `.895` |
| `--retail-steps` | `.9366` | `.9396` | `0x91` `.893` to `.967`, `0x9C` `.864` to `.875` |
| `--retail-steps --rand-track` | `.9592` | `.9631` | `0x91` `.893` to `.967`, `0x86` `.936` to `.960`, `0x9C` `.972` to `.983` |

Gilium's and Juggernaut's stager calls seat their records inside the calling part's step,
not a battle frame later on the module's next tick
([cast module](../subsystems/cast-module/notes-summon-creatures.md)). Seated on the
caller's frame, no cue moving:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9269` | `.9279` | `0x95` `.942` to `.960`, `0x99` `.927` to `.938` |
| `--retail-steps` | `.9396` | `.9407` | `0x95` `.967` to `.985`, `0x99` `.925` to `.937` |
| `--retail-steps --rand-track` | `.9631` | `.9642` | `0x95` `.967` to `.986`, `0x99` `.979` to `.991` |

Juggernaut's arm 26 reads `.44` against one retail recording and `.80` against another of
the same cast, so its ring phase is the recording's, and Terra's vortex parts on phase
rather than shape. The rest is listed in the
[open threads](../reference/open-rev-eng-threads.md#battle--rendering).

<a id="the-bands-pass-count"></a>

**The band's pass count.** Each recording's `frame` column counts retail's battle frames
arm by arm, and the engine's `rand` column changes once a pass (the frame driver's draw),
so the two sides' passes compare without a seat. They part at four kinds of place:

- the invoke state `0x32` waits on the read of the cast's module: a fixed hold runs `8` passes on
  every cast, where the nine short modules' recordings run `7`
  ([state `0x32`](../subsystems/battle-action.md#state-0x32---summon---invoke));
- the band's opening arms, which no table row prices, run sixteen passes at step `2` unpriced,
  where every recording runs step `1` (Gimard's arm 2 `49` passes for `64`, Theeder's
  `103` for `119`);
- an arm whose frames change cost partway runs one modal step on a one-row table (Gimard's arm 6 `150` passes
  for `99`, Ozma's arm 21 `64` for `78`, Nova's arm 16 `65` for `84`, Meta's arm 15 `80`
  for `102`, Terra's arm 3 `64` for `73`);
- a frame that overruns its step (`+N` under `slow frames`) is the
  [frame span](../subsystems/battle-stage-camera/frame-step.md#a-frames-span)'s and moves no count.

The first three are carried: the hold reads the module's length, the opening arms cost
the band's own frame, and the arm table holds a row wherever a recording's frames change
rung ([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)).
A pass count is a draw count, so with them the plain film's stream stays on retail's
words for as long as the counts hold. Gimard's holds through the whole cast: every state
and arm of the `0x81` film ends on the recording's seed word, on no seat but the cast
begin's, and its late arms read `.982` / `.984` /
`.975` (`.869` / `.770` / `.946` without, on every seat). Ozma's holds through arm 15: its arms 5..7 read
`.969` / `.897` / `.894`, what they read on the recording's own steps, and arms 11..15
`.885` / `.900` / `.733` / `.957` / `.969`, what the rand track gives them. One draw
count there was a call, not a pass: arm 9 makes its eight ribbon calls and two rumble
words behind its countdown gate (`bgtz` at `0x801F772C`), so the pass that spends the
word draws neither, and a host that holds a pass on its first tick and passes it on
its last deals a thirteenth ring there unless it keeps the gate (`187` words on the first arm-10 row for
retail's `1`).

| Seat | Without | Engine | With the seek seats | Moved most |
|---|---|---|---|---|
| plain | `.9304` | `.9504` | `.9531` | `0x9C` `.873` to `.987`, `0x8C` `.936` to `.994`, `0x8F` `.921` to `.975`, `0x81` `.939` to `.985`, `0xA0` `.843` to `.891`, `0x85` `.943` to `.978`, `0x8A` `.903` to `.945` |
| `--retail-steps` | `.9572` | `.9564` | `.9587` | `0x81` `.946` to `.985`, `0x85` `.968` to `.992`, `0x84` `.973` to `.899`, `0x83` `.952` to `.934` |

The cue score holds `1.000` on all 29 films on both seats. The plain seat reads within `.006` of the step seat: what parts them is the pass count.

The step seat's falls are the invoke hold's. Those four recordings (`0x83`, `0x84`,
`0x87`, `0x89`) are short modules, and an extra invoke pass stands their
stream one word on, which a pass run short later in the band takes back:
Gizam's arm 5 at `65` passes for retail's `66` on the recording's own steps, Vera's
poll arm at `1` for `2`. With the invoke right the stream enters the band on retail's word
and parts at that arm instead (both are settled below).

The same holds at the module's drive poll, where the recording's drive takes `4` vsyncs
on most casts and the film's seek seat gives `2` ([the drive seek seat](#the-drive-seek-seat)):
one pass, one word. Twelve film lines name their recording's own poll
(`LEGAIA_SEAT_DRIVE_SEEK`, `4` on ten, `5` and `8` on Terra's and Palma's), as Horn's
does. With it `0x88` holds retail's words through arm 6 and `0x89` through arm 9
where both part at arm 2 without, and the films read `.9911` for `.9385` (`0x99`), `.9809` for
`.9500` (`0x9A`), `.9449` for `.9361` (`0x8A`); `0x88`, `0x89` and `0x8B` read `.004` to
`.008` lower on a longer stretch of retail's words. Harness seats.

The driver reads that seat off the recording instead of a film line
(`settle_drive_seek`): it films on the default `2`, reads the poll's live shift from the
score, re-films once on `2 - shift` and keeps the seat only if the shift moved, cached
beside the film under the recording's id (`drive-seek.txt`). It settles the same seats
the lines name (`4` on `0x87`..`0x8D`, `0x90` and `0x99`, `8` on `0x9A`), and `4` on
Vera's `0x83` once its seek leaves on the arm's exit
([the module's voice](../subsystems/cast-module/notes-seru.md#prot-0905-vera)). Harness.

Three more places part the stream, each a pass or a deal a frame off:

- Gizam's hole (arm 5) is not a 256-vsync clock: the module's own record
  drains its waits by the pass's step, and the clock reads `65` passes for retail's `66`. Run off the record's
  calls the arm runs retail's count ([PROT 0906](../subsystems/cast-module/notes-seru.md#prot-0906-gizam)).
- Vera's poll arm runs `2` passes on retail and `1` where the seek is not issued at the seek arm's way out, which is where its call sits.
- Ozma's arm 15 seats its ring of `32` jittered columns on its passing pass and retail
  draws their `96` words on that same frame (callers `0x800289FC`, `0x80028A80`,
  `0x80028AAC` on a `--watch` recording); dealt before the part tick, a frame's draw words would leave parts seated by the tick drawing a frame late, so the summon parts' words are dealt behind the part tick
  (`deal_summon_draw_rands`; a part that halts on a pass draws none on it), and the plain
  stream holds retail's words through arm 22.

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9531` | `.9570` | `0x84` `.899` to `.965`, `0xA0` `.891` to `.917`, `0x83` `.934` to `.953` |
| `--retail-steps` | `.9587` | `.9625` | the same three films, by the same amounts |

No film falls on either seat and the cue score holds `1.000`. Ozma's arm 21 reads `.765`
for `.474`, what `--rand-track` reads: its deal is retail's.

Iota's film shows the arm table's first-row trap: `.860` plain against `.984` on retail's steps, its arms 5..8 near
`.75`. The plain stream holds retail's words through arm 3 and its state change and arm
end land a pass late: the arm runs `43` passes for retail's `42`, one more at step `1`
at its head. The arm's first frame overruns its vsync, so the cost rows can read it on the
frame before's entry ([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is));
read on its own, the arm opens on step `2` as retail's does. Barra's arm 3 opens on the
same kind of frame. Over the set, the plain seat:

| Film | Before | After |
|---|---|---|
| `0x93` Iota | `.8595` | `.9837` (arms 5..8 `.74`..`.79` to `.99`) |
| `0x8F` Barra | `.9743` | `.9751` |
| the 29 films | `.9567` | `.9610` |

No other lone film moves and the cue score holds `1.000`. Of the full-party films, the
Barra pair moves less than `.001` and the tower Iota `.8043` to `.8038`: its arm 3 runs
`65` step-`1` frames in that fight, which no lone row reads.

The Done band of every Seru film whose cast levels its spell carries the
magic-level banner. Its record glides down from
above the top edge over sixteen frames as every spawner element does
([battle HUD](../subsystems/battle-hud.md#the-full-width-message-banner)); with the glide
the 22 films that raise it read `.0004` to `.0021` higher plain and on retail's steps
than with the banner drawn landed (`.9617` against `.9610` over the set), and the seven Ra-Seru films, which raise none, do not
move.

The full-party Gimard film's numeral reads `170` where retail's reads `181`. On
`--rand-track` it reads `181`: the roll draws retail's words once each pass is seated on
them, so the numeral follows the pass count ahead of it, not the roll.

What holds the band's last states (`0x37`, `0x38`, `0x50`, `.72` to `.90` over two to five
pairs a film) besides the banner is the summon return's camera. On Aluru's recording the
pitch opens at `108` on `0x37`'s first frame and eases to `0` (`81`, `54`, `39`, `27`, ..)
while TR z holds `4915` three more frames; the port's pitch stays `0` and its TR z eases
from the first. Mushura's and Viguro's part on yaw (`256` against `3008`, `3670` against
`18`). The pose `0x37` arms from is the done arm's: Aluru, Theeder and Viguro end on an
arm that frames the caster through case 8 and returns done on the same pass, and retail's
walker steps that tween before `0x37`'s case 6 rebuilds from it on the next pass
([summon-band camera](../subsystems/cast-module/camera.md#summon-band-camera)). Dropping
the module's shot on the state change before stepping it loses that step. The band's exit is also easy to frame a
state early twice over: `0x37` stores the exit depth `0x800` behind its own case-6 call, so
that pass still frames on the route depth (Aluru's TR z endpoint holds `4915` through `0x38`),
and `0x38` calls no framing case at all. The walk law itself is retail's: case 6, 7 and 8
re-arm the builder every pass and the walker adds `ceil(gap / 12) * step`
(`Glide::chase`), which the recordings' step tables read. What is left of a slower ease is
the frame step, `3` where retail's runs `4` on Theeder's `0x37` pass, the cost model's. With
the exit timing in, Viguro's camera reads retail's to a unit or two from `0x37` to the end of
`0x51`, and the Seru set reads `.9622` plain and `.9635` on retail's
steps against `.9618` and `.9631` without, no film more than `.0003` lower; the full-party Gimard, Gizam and Iota films gain
about `.0016`. Mushura's
yaw is its arm-13 shot's, framed on where its chase left the creature.

<a id="where-a-plain-film-leaves-retails-words"></a>

**Where a plain film leaves retail's words.** The engine's `meta.csv` carries the
stream's word each tick, the recording's each vsync, so the first pass whose word is not
retail's is a place to look, and the LCG distance of each side's next words from the last
shared one says how many draws the two frames made. A `--watch 0x80009010` recording of
the same cast names each draw's `ra`. Read that way, the plain films part at pool
spawns a tick body makes, at a selector stored behind the
installer, and at draws due on a pass the film makes them late or not at all
([the draws a recording names](../subsystems/cast-module/damage-draws.md#the-draws-a-recording-names)).
With them, the plain seat over the 29 films:

| Film | Without | With | Stream holds to (without) |
|---|---|---|---|
| `0x86` Zenoir | `.9242` | `.9638` | arm 11 (arm 5) |
| `0x89` Orb | `.9483` | `.9530` | arm 9 (arm 3) |
| `0x9D` Jedo | `.9522` | `.9560` | - |
| `0x90` Kemaro | `.9780` | `.9787` | the end (arm 9) |
| `0x83` Vera | `.9556` | `.9556` | the end (arm 10) |
| `0x82` Theeder | `.9682` | `.9680` | arm 6 (arm 5) |
| `0x8D` Mushura | `.9330` | `.9313` | arm 6 (arm 1) |
| the 29 films | `.9622` | `.9638` | |

No cue moves. Mushura's stream holds through the creature's seat, and its arm-12 chase reads the same either way: the chase's residue is not the stream's. Iota's stager caller lives to late in arm 9, as retail's does (`0x93` `.995`, `.986` without), and the
arm cost rows read a stale first row at any step, not only at step `1`
([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)):
Gilium's `0x95` reads `.9864` for `.9639`, and the 29 films `.9649` for `.9641`. Open:
Viguro's first sparks land a frame after retail's (the creature takes its selector on the stager call's frame, as retail's does, but the engine's frame grid around the
call sits a vsync off the recording's); Orb's arm-9 pool effects fall on the arm's own pass and Juggernaut's row sweeps on the stager call's frame (`0x89` and `0x99` hold
retail's words to the end of the cast, `.9529` to `.9531` and `.9930` flat); and a pool
effect retail first walks on
the frame after its spawn the port walks on the spawn's own frame (Ozma's arm 11 draws
its `30` stager words and the effect's `64` seeding words on one tick where retail draws
them a frame apart; Meta's arm-7 mirror words land a frame early).

Six more places part from retail on a pass, each read off a film's frames and settled
in the module's disassembly ([cast module](../subsystems/cast-module/notes-seru.md#prot-0905-vera)):
director fades that take a step on their spawn pass (Vera's rise and cut flashes, Gizam's
and Juggernaut's stager flashes), a director's camera nudge in the rest
of a handing-over pass, Vera's arm-10 rise, Swordie's and Theeder's readout flag kept down
past the fold ([battle HUD](../subsystems/battle-hud.md#action-phase-records)), and Zenoir's
caption cleared on the slam. No cue moves:

| Film | Before | After |
|---|---|---|
| `0x83` Vera | `.9556` | `.9871` (arm 5 `.853` to `1.000`, arm 10 `.877` to `.955`) |
| `0x84` Gizam | `.9655` | `.9770` |
| `0x86` Zenoir | `.9627` | `.9654` |
| `0x82` Theeder | `.9680` | `.9695` |
| `0x88` Swordie | `.9654` | `.9663` |
| the 29 films | `.9742` | `.9759` |

The row readouts open two passes after the flag: the readout pass answers
the flag at the next pass's head and its records glide from the pass after
([battle HUD](../subsystems/battle-hud.md#action-phase-records)). Two camera arms frame
a point that is easy to misread: Juggernaut's exit band leaves the body's yaw ladder, and Mushura's arm
`0xD` re-arms on the camera's own focus, not on the creature
([cast module](../subsystems/cast-module/notes-summon-creatures.md)). Over the 29 films, no cue
moving, the image mean reads `.9762` for `.9759` (`0x8D` `.978` to `.984`, `0x86` `.965`
to `.967`) and the camera channel's sustained error `2.44` px for `4.77` (`0x99` `46.8`
to `0.1`, `0x8D` `21.0` to `0`).

Swordie's arm-10 blades are not late: a `--retail-parts` recording beside
`LEGAIA_DIAG_CAST_PARTS` seats every blade at retail's point on the pass retail does,
relative to each hit, with the same level walk. Open: Gimard's arm-12 case-8 ease takes
five sixths of its TR z gap on its first pass where retail takes a third (`13.4` px),
Kemaro's arm 4 drifts a part pass past retail's last (`7.3` px), and Theeder's first
sweep fan.

The summon band's exit camera (`0x37` arms case 6, `0x38` walks it, `0x50` re-arms) reads
retail's to the unit wherever the two sides run the same frame step through it (the
`0x8D`, `0x90` and `0x83` films, pitch, yaw, TR and focus on every row). Where it parts,
it parts on the step, not the law: on Jedo's `0x9D`, Gilium's `0x95` and `0x9F` retail's
pass that leaves `0x36` overruns its step-`1` frame to two vsyncs (`frame` counter `2527`
over vsyncs `3789..3790` on `0x9D`), so `0x37` runs one step-`2` pass and walks case 6's
fresh tween two vsyncs at once, where the port runs that pass at step `1` and walks one.
The `1.4x` first `0x38` pass is the second pass's re-arm off the walked pose. The
overrun is the handing pass's cost, which the band's tail keeps on its measured table
([`push_frame_cost`](../subsystems/battle-stage-camera/frame-step.md#a-frames-span)); on `0x86` and
`0x9A` the same pass does not overrun.

Read arm by arm on retail's steps against a `--retail-parts` or a `--watch` recording,
the arms that stay low are each a store or a seat on the wrong word:
Theeder's creature colour, ring and packet view
([cast module](../subsystems/cast-module/notes-seru.md#prot-0904-theeder)), the bank on Mushura's
trail discs, the depth and the handle copies of Barra's dive parts, the display trio
under Viguro's charge ball and the tint arm Nova's landing clears. No film of the set
falls on either seat, and no arm's `rand()` agreement moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9883` | `.9897` | `0x8F` `.930` to `.943`, `0x8D` `.987` to `.998`, `0x82` `.983` to `.994`, `0x87` `.990` to `.995` |
| `--retail-steps` | `.9950` | `.9966` | `0x8F` `.987` to `.999`, `0x82` `.986` to `.998`, `0x8D` `.987` to `.998`, `0x87` `.990` to `.995`, `0x8B` `.994` to `.995` |

A part-for-part read is the quick one for this class: `parts.csv` on both sides names
the record whose position, angle trio or level differs before any disassembly is open,
and the arm's spawn call or handle block then says which word retail reads.

### Evil Seru Magic

Cort's Evil Seru Magic (`0xAD`, PROT 0966) records from `chitei2_cort_pre_mystic_circle`
with the queued action rewritten (`--spell 0xAD --caster 3 --target 8`); the cast runs
`4713` vsyncs, so the recorder's frame cap goes up with it (`LEGAIA_MAX_SHOTS=2600`).
The recording's HP columns drop on three frames (vsyncs `865`, `1437` and `4218`: arm
11's last frame, arm 14's first and arm 26's pass) and its `rates.csv` walks the party's
knockdown through arm 27 at rate `2`. The engine landed one sweep, seated none of the
stager's records and held the struck party frozen through arm 27
([cast module](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). With the stager's
calls run off its seated records and arm 27's rate store read off the disassembly, the
film reads `.672` to `.788` plain and `.705` to `.824` on `--retail-steps`, and the cue
score `.528` to `1.000` (`14` of retail's `33` cues to all `33`: the second sweep's hit
and knockdown cues, and arm 27's, which had played `250` ticks late in arm 28). What is
left is mostly the seats the port does not move: arms 0, 27 and 28 re-seat the party in
a row of half-size models, and arm 10 seats the creature.

The cast had no row in the capture band's step table, so its arms ran on the ordinary
cost: `97` passes of the gather arm 24 for retail's `117`, `43` a sweep arm for `32`.
Its recording clamps every arm to the sweeps' end but arm 24, whose cost changes class
three times as its parts gather, and arm 28 draws the party alone
(`CAPTURE_ARM_STEPS`, `CAPTURE_ARM_COST_TAILS`). With the row every arm of the band runs
retail's pass count and the plain seat reads the step seat's score (`.784` to `.818`;
arm 24 `.61` to `.74`, arms 25 and 26 `.36` to `.63`, arm 28 `.83` to `.998`). The
stager's sweep calls run inside the calling part's frame, as retail's `jal` does.

What parts the words after that is one word, and a `--watch 0x80009010` recording of the
cast names it. Each sweep's hit draws the damage path's rolls a target (`0x801DD508`,
`0x801DD510`, `0x801DD594`) and the evade roll at `0x801DD640` only for a target whose
defence term passes its test, then the effect pool's child spawns (`0x801E01D4`, one word a
child). In the arm behind a sweep (13, 15, 28) the recording draws three such children,
two on one frame and one nine frames on; the engine drew a fourth four passes later. It
is the left member's get-up (`+0x1F2`, clip `5`): `28` keyframes, effect records gated on
frames `25` and `29`. Retail's node cursor reads `400`, `416` and then `0` on the next
clip, all three members' get-ups ending a pass ahead of their natural end (`368` then `0`
over `25` keyframes, `216` then `0` over `15`), so the walk never reads the frame the
second record waits for. The anim tick is not the cause: its natural end is exact, and the
second sweep's get-ups end on it (`398`, `446`, `239`). Arms 12..15 cut the get-ups: each
opens on a walk that stages idle with the `+0x1DC` bump on a seat whose cursor has reached
`frames - 2`, and the same pass's anim tick advances once more and cuts
([PROT 0966](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). A watch on the
seats' `+0x1DA` / `+0x1DC` names the stores (`0x801F765C`, `0x801F7674`) and the cut
(`0x80047A40`) on one pass. With the release the engine's get-ups end on retail's
cursors in both of sweep 1's passes. The film's image falls `.819` to `.803` (arms 15,
16 and 26): the members stand up where the battle seated them, near the lens, where
retail's stand small at arm 0's row. With arm 0's row, the arms 12..15 slide and arm 21's
caster seat in ([PROT 0966](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)) the
film reads `.8035` to `.8191` plain and `.8059` to `.8215` on retail's steps. Without the
release every word after arm 13 followed from the fourth child: the next sweep's evade
roll fell on another target, and arms 22, 23 and 27 (`.51`, `.76`, `.52`) stood on the
parted stream; the words behind arm 13 are not yet re-read against the watch recording.
A row's
`rand` column is sampled per vsync, so a burst inside a frame eight vsyncs long can read
as two rows (`82` and `3` for one frame's `85`); the recording's frames and the engine's
passes draw the same bursts.

From arm 10 the recording's frames hold Juggernaut, seat 7, and the arms from 11 on frame the creature. Seated and
driven through its clip, rate and walk stores, with the arms 12..15 slide and arm 19's
walk paced by the frame delta and the caster on arm 21's `z = 0x400`
([PROT 0966](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)), the film reads
`.819` to `.864` plain. A recording with `LEGAIA_RAM_AT` dumps on arms 10, 12, 14, 19, 22
and 26 then read the seats the frames could not: the row stands at a sixth of the
formation column, not a third; arm 18 moves it to `z = -1024` in front of Juggernaut; its
radius is the halved `320` the separation pass reads; and arm 27 frames the caster after
it is put back, so arm 28's shot centres `z = 944`. Arm 26's pass spawns three fades, not
one: a white flash, a held blue grade parked in the part pool until arm 27's flush, and
the delayed white-in; the engine had the last alone, so arm 27 opened on the burst where
retail's opens white. With those the film reads `.899`: arms 11 to 21 `.94..1.00`, arm 23
`.86` to `.96`, arm 26 `.65` to `.80`, arm 27 `.50` to `.81`, arm 28 `.997`.

Arm 22's sphere is not the cast's. The state holds Cort's
[Mystic Shield](../subsystems/cast-module/camera.md#the-mystic-shield-effect) from an earlier turn,
and the actor pass copies the seat's render scale onto it every frame; arm 21 halves the
caster, so retail's sphere stands at half size through arm 27, where the port's kept
`0x1000` and arm 22's dolly passed through it some forty ticks early (`.58`). With the
seat's scale arm 22 reads `.92..98`. A `--retail-parts` recording names it: the only
part whose words move across arms 21 and 22 is the sphere, kind `4` from arm 22's first
pass at scale `0x800`.

The film's cast-begin seat had not fired either. Retail's `ctx[+0x279]` still reads the
previous cast's phase on the cast begin (`0x28` under phase `5` here), where the replay
reads `0`, so the stream entered the band on the replay's own word. With the phase keyed
only inside the module bands (`0x35`, `0x36`, `0x70`) the stream holds retail's word for
word from arm 15 to the end; one pass of `0x6E`'s poll short, it runs a draw behind
until arm 14's evade roll, and the film reads `.917` before the shield's scale and
`.940` with it.

Arm 3 opened on arm 2's red flash a frame early: the tick body's fades went up unstepped, so
the engine drew the template's first level where retail's first frame already holds the
spawning frame's step ([a fade takes its spawning frame's step](../subsystems/cast-module/port.md#a-fade-takes-its-spawning-frames-step)).
Stepped, arm 3 reads `.960` for `.857`; the rest is two pairs on a retail frame that ran past
its step. The shield page's scroller does not hold the page's last rows: its period is `2`
(`+0xC4`) and the step `3` or `4`, so it fires every pass whatever its countdown `+0xC6`
holds, and seating the state's countdown on the replay's scroller moves no pair.

### The enemy set's recordings

The enemy set's lines name no recording, so a run seats each film on whatever its
films directory holds. The set's plain recordings are cached under
`captures/w48-A2/rec/enemy/<film>/retail` and `captures/w48-A2/rec/enemy2/<film>/retail`
(every film of the set, each manifest naming the library state the set's line does);
a films directory links each film's `retail/` there and the batch driver reuses it.
`captures/film-retail/_w72-enemy/` holds the part-for-part recordings
(`--retail-parts`) of Evil Seru Magic, Final Crisis, Doomsday, Chaos Breath and Neo
Star Slash, and three recordings with RAM images (`LEGAIA_RAM_AT`, the `_ram`
directories) for `battle-prim-diff.py`: Evil Seru Magic's arm 27, Doomsday's arm `0x0A`
and Chaos Breath's arm 3.

### The enemy set on the rand-track seat

The same reading runs over [`film-sets/enemy.txt`](../../scripts/ci/film-sets/enemy.txt). A
film whose recording holds no module band (the plain-path casts: Multi Cutter, Windcutter,
Jagged Earth, the breaths) has no word for `--rand-track` to seat, and the driver refuses it
there; those films read on `--retail-steps` alone. On that mixed seat the films whose seed
words agree are the place to read a cast's parts, and a per-pass count of the words each side
draws finds what a frame cannot show. For each module-band key, the LCG steps from the word
the track seats to the word the engine's pass ends on, set against the steps between retail's
frame-end words, name an arm that draws a constant number short or a pass late:

- **Rogue Thunder's arm `0x69`** drew two words a pass short (`57` against `59`, `27` against
  `29`) on every pass: its spray loop runs two rounds, the port ran one
  ([cast module](../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame)).
- **Glare's arm 2** drew one word where retail draws two on the pass that counts it out: the
  Stone roll had moved to the next pass's head, on another word, and missed the landing
  retail's recording holds ([cast module](../subsystems/cast-module.md#the-cast-voice-cd-xa)).
- **Chaos Flare's arms 5..8** drew retail's words and still read `.60`: the recording's
  `body.csv` holds Songi's charge clip cycling the loop window arms 2 and 6 move, and the
  engine's ran the clip through to idle
  ([cast module](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0951-chaos-flare)).

Over 107 of the set's films (all but the two Genocidal Cannon films), the three move
and no other film does, no cue is lost:

| Seat | Without | With | Moved |
|---|---|---|---|
| `--retail-steps --rand-track` (`--retail-steps` where no band) | `.9481` | `.9496` | `0x36` `.838` to `.984`, Glare `.890` to `.903` (cue `0` to `1`), `0xB1` `.907` to `.914` |

On the plain and `--retail-steps` seats Chaos Flare reads `.842` to `.988` and `.843` to
`.990`; Rogue Thunder falls `.004` on both, where its stream is the engine's own and two more
draws a pass re-deal the bolts. What the scan still lists is the burning body of the Rogue
Flame arms (open), Hyper Crush's ribbon arm 6, whose counts follow the projection and step up
a pass apart from retail's, Hyper Lightning's arm 7 and Rolling Flare's arm 4.

The films that read low on `--retail-steps` alone are mostly the stream, not the law. On
`--retail-steps --rand-track` Megaton Press reads `.839` to `.957`, Ultra Charge `.874` to
`.990`, Gigaton Press `.859` to `.928` and Rogue Thunder `.853` to `.917`: their rocks, rays
and bolts are dealt off `rand()`, and a replay whose stream is its own deals them elsewhere
(Gigaton Press's first hit lands `403` against retail's `402`, and a rock stands in front of
the camera where retail's does not). Hyper Crush (`.908` to `.912`) hardly moves: its residual is the law's. The cue channel's two plain-seat losses are the
same kind. Final Crisis (`cort_evolved_card_pre_doomsday__B4`) rolls Noa's hit `3090` or more
on the plain seat, where retail's roll leaves her `203`, so her dead branch's reaction `7`
sounds `0x10` in arm 6; Fatal Decision's plain-seat outcome takes arm 11's reaction and its three cues
where retail's goes from arm 10 straight to arm 12. On
`--retail-steps` both films hold retail's rolls, its HP and its cues exactly.

The lowest film is not the cast's code. `garmel_zeto_pre_call_wave_all` (`.448`,
arm 2 `.40`) injects `--target 8`, which no retail pick writes: Zeto's AI arm queues Call Wave
on its own seat (`+0x1DD = s7 + 3` at `0x801EB9AC`) and only Big Wave on the party
(`+0x1DD = 8` at `0x801EBD24`), and the engine seam lands a party code only where the spell's
own class is a group, so retail frames a party-wide cast with the panels up against the
engine's self-cast. The film on the cast's own seat reads `.991`.

### The track coin on a film

A film's state stands a few instructions ahead of a commit as often as not, and
`FUN_8004E13C` draws `ctx[+0x26D] = rand() % 2` at every commit of a clip whose `+0x87`
byte is set (`0x8004E2BC..0x8004E2DC`). The replay reaches that commit on its own
stream, so the coin is a coin flip against retail's. Case 8's dead-target arm builds its
yaw from it (`-target[+0x46] - ((coin << 9) - 0x100)`, `0x801D6A20..0x801D6A98`), so a
monster cast that fells a party member frames its Done band from one side of the corpse
or the other, half a turn apart. A `--watch 0x80009010` recording of
`battle_jou_puera_v3_death_game_mid_cast` makes the draw at the state's own instant
(`ra` `0x8004E2C4`, vsync `0`, `1`), and the replay drew `0`: Death Game's `0x51` turned
the other way round and stood `517` yaw units off for the whole band (camera `42` px).

The driver now deals the recording's `coin` column on every film that carries it, not only
under `--strike-deal` (`LEGAIA_FILM_COIN`): the change points go to the same lookahead the
strike deal uses, and the coin of the first row is seated at the gate. Death Game's film
names a recording with the column (`captures/film-retail/jou_puera_v3_death_game`), and on
it the Done band reads `.675` to `.997`, the film `.941` to `.952` and its camera `42.0` to
`1.9` px; the eight other enemy films whose recordings carry the column do not move. A
harness seat: the commit and its draw are the engine's own.

### The yaw counter on a physical film

Case 6 and the Done band frame from `ctx[+0x6DA] - heading`, and the counter drifts
`4 * step / 3` a pass (`0x801E29E4..0x801E2A24`) from whichever rung last stored it, so
a replay that reached a mid-cast gate on other passes carries another word into the
cast. The drive's `y` steer seats it only while the counter is the gate's clock: a
walk-in body past arm 0 holds its own rung (`yaw_counter_reseeded_by`), and the steer
is left off. `battle_dohaty_nova_v2_scythe_wind`'s replay entered arm 4 on `579` where
the state holds `647`, and the Done band stood `66` yaw units off retail's;
`battle_kor_ghost_knight_v_windhash`'s steer landed a pass before its gate and the
counter ran `42` past the state's.

The driver reads the counter off the state's RAM and the engine stands it on the camera
when the gate opens (`LEGAIA_FILM_YAW`), beside the state's `rand()` word. Scythe Wind
reads `.953` to `.982` and V-Windhash `.933` to `.961`; of the set's other `--physical`
films none falls by more than `.001` and none rises by more than `.004`. A harness seat.

### The victim's heading through a monster's band

A capture module seats its effects on the victim's rotation, not only its position:
Scythe Wind's arm 3 seats the wind's record with `FUN_80021B04(victim + 0x34, victim +
0x44, 0x801F8348, 0x1000)` (`0x801F7CEC..0x801F7D00`), and every ring the record's
emitter seats after turns off the victim's heading `+0x46`. The replay reaches the band
on the headless seed's ground, where an earlier round can leave a party seat a few units
of heading off the capture's, and the gate's ground snap stands it right only after the
rings are seated. `dohaty_nova_v2_scythe_wind`'s replay held Vahn at `110` where the RAM
holds `115`, and every ring ran `5` units of yaw off retail's (`parts.csv` on both sides),
a sub-pixel turn that moved a third of the wind's corners a pixel.

So while a monster's cast drive runs its cast begin (`0x28` / `0x29`) or its capture band
(`0x70`), the party stands on the capture's headings (`ground_snap::hold_cast_victims`):
the headings only, positions stay the replay's and the band pins its victim itself.
Nothing in the band ahead of the captured pass turns a party seat (Scythe Wind turns its
victim on arm 4's exit). The film reads `.9301` to `.9979` strict `exact`; no other film
of the Seru and enemy gate sets moves, and of the battle stills only
`battle_tunnelb_nova_scythe_wind_mid_cast` does (`.7395` to `.7379`, sub-pixel ring noise
in a still whose wind already differs). A harness seat.

### The approach terms on a physical film

The first hit's block roll (`FUN_801EC3E4`, `0x801EC5E4..0x801EC64C`) reads the two
approach terms the action SM wrote on the way in: state `0x14` stores `ctx[+0x6D2]` from
the attacker's and target's facings, and every walking pass of state `0x19` adds its
step to `ctx[+0x6D4]`. A replay that walked in on other passes carries other words.
`battle_map01_gobu_gobu_strike` holds `120` / `42` where the replay reached the gate on
`100` / `44`; on the same seed and stat words retail's roll blocks (`173` against
`208`) and the replay's landed. The landed hit spent Vahn's single HP, the second hit
skipped its block pair (the roll's `damage < HP` gate at `0x801EC5D0`), and the stream
ran a draw ahead from there: Vahn's shout drew take `0x10E` for retail's `0x10F` (the
anim cue's coin flip), an `81`-vsync clip for a `150` one, and the results hold ran on
lighter frames. The driver reads both words off the state's RAM and the engine stands
them on the battle when the gate opens (`LEGAIA_DIAG_FILM_APPROACH`). `map01_gobu_wipe`
reads `1.000` (from `.982`) with all twelve cues and both `rand()` streams agreeing from
the end gate on; no film of the gate set falls. A harness seat.

### The body pairs and the voice line at a physical film's gate

A strike's attacker re-faces every pass onto its target's body pair `+0x3C` / `+0x40`
([battle action](../subsystems/battle-action.md#the-strike-band-re-faces-the-attacker-every-pass)),
and the gate seats every other body's clip and cursor off the state's RAM. The pairs were
left on the poses the replay had struck, so the first pass re-faced the attacker onto a
keyframe retail's bodies never held. `battle_ropeway_party_gala_flying_knee_mid`'s Killer
Bee stood its pair at `(-3, -32)` in the replay where retail's reads `(5, -25)`, and Gala's
heading, the Bee's after the hit and so case 7's yaw parted by `7` to `19` units for the rest
of the action. On a gate in the strike band (`0x14..=0x20`) the engine decodes the pairs again off the seated poses (`World::refresh_battle_body_pairs_now`): the film reads `.982`, `.889` without. A cast module's gate keeps them, its bodies standing on the module's own seats (Death
Game's film falls `.952` to `.903` re-decoded).

A state saved inside a voice line's read holds the clip player's stop watch polling the
drive (`FUN_8003D764`), which no field the seeds carry stands in for, and the replay's line
ends wherever its own lead-in cued it. `battle_jou_party_vahn_chain_late`'s retail frames
run nine vsyncs for `66` vsyncs past the gate, the replay's for `28`. The driver reads the
span off the recording (`recording_xa_left`: a first frame past its step, then frames of six
vsyncs or more, to the first that is not) and the engine stands the line there at the gate
(`LEGAIA_SEAT_XA_LEFT`, `World::seat_battle_xa_left`). Of the arts and strike sets it seats
Vahn's Chain late and Gala's Flying Knee late; a recording whose line is cued after the state
(Tornado Flame's second frame is its cue pass) is left alone. Both are harness seats.

### The backdrop angle at the cast begin

A stage that keeps backdrop object 1 (`0x8007B64B`) turns it by `step >> 1` every
battle pass, the angle `0x800891D2` running on from boot (`World::tick_battle_backdrop_spin`).
The film's child holds the state's angle (`LEGAIA_BATTLE_BACKDROP_YAW`) until the cast
begins and lets it wind from there, which is retail's angle only when the recording
opens on the state's instant. A `--monster-pick` recording plays rounds to its pick:
Zenoir's Fire Claw from `battle_garmel_zenoir_strike` begins `1628` vsyncs on, at
`942` where the state held `403`, and `garmel`'s cave mist, the object's textured
band (CLUT `0x77C1`), stood an eighth of a turn off retail's behind the whole cast.

A pick run therefore keeps its RAM at the cast begin (the driver sets
`LEGAIA_RAM_AT=0`, so `retail/ram_<cast>.bin` sits beside the frames), and the driver
hands the child that image's angle (`recording_cast_backdrop_yaw`). The two passes a
display lags the RAM by are not taken off, as they are for a still: the film pairs its
sides on their game clocks, which holds them already. Retail's ribbon packets read the
difference, `2` units on a step-`3` film and `4` on a step-`4` one. The Fire Claw film reads `.909` (`.802` before),
`0x28` `.946` (`.832`), and `.973` on `--retail-steps` (`.855`), cues unchanged. A
harness seat.

A film that opens on the first row of a pass replays that pass, and the engine winds
the angle for it: the seat is the angle ahead of the pass. Whether the state's RAM
already holds the pass's wind is the state's own timing. Saved before the pass began
(its frame counter `gp+0x480` one short of the row's), the RAM is wound on to the row
and the pass taken back off. Saved inside the pass, it holds the wind only past the
frame driver's head-of-pass `rand()` draw, which the wind follows: a heavy pass's work
runs past its first vsync (`_w75-s3/nova_scythe`'s RAM images read the counter turned at vsync
`93` and the angle at `95`), and a state saved there, its seed word `0x80009010` not yet
the row's, has not wound. Taken off there too, seventeen step-`3` and step-`4` enemy films
stood their horizon mist a pass round: `korb2_aluru_cannon` read `.9523` where it reads
`.9958`, `map02_high_gomboo_power_up` `.9727` where it reads `.9968`
(`opening_pass_wind`). A harness seat.

A state saved before the pass can also show the turned counter on the recording's first
row and hold it `step + 1` rows: that row is the vsync the state was taken in, ahead of
the pass's own `step`. Its RAM still holds the frame before (`gp+0x480` one short of the
row's), so the angle is wound on for the pass and the pass taken back off, as above. Five
enemy films open this way, and each stood its mist a pass round: `kor_gaza_166_astral_wave`
`.9482` to `.9841`, `kor_ghost_knight_v_windhash` `.9625` to `.9943`,
`nilboa_aluru_v2_aluru_cannon` `.9539` to `.985`, `balden_orb_v2_hyper_heal` `.97` to
`.9985`, `bubu2_spoon_heal` `.9881` to `.9983`.

A recording with no RAM image at the cast begin has the angle wound on from the
state's own RAM (`wound_state_backdrop_yaw`): `step >> 1` for every battle pass the
main loop's frame counter `gp+0x480` (`0x8007B798`, the recording's `frame` column)
counts between the state's instant and the cast begin, the passes ahead of the
recording's first row on that row's step. A spell film injects `87` vsyncs past its
state and begins `6` later, so the state's angle stood some thirty units of the turn
behind retail's through the whole cast. `gaza2_card_pre_neo_star_slash` holds `563` at
frame `507` and its inject row reads frame `536`; wound to the cast begin that is
`594`, and a retail RAM image `1146` vsyncs on reads `883`, the `594` plus the `289`
its passes add. On `--retail-steps` Neo Star Slash reads `.9887` (`.9666` on the
state's angle, its pre-cast states `.92` with the arena's mist ribbon off retail's)
and Megaton Press `.9956` (`.9856`). A harness seat.

### The enemy set on the plain seat, and what holds it

On the plain seat (the engine's own steps and stream, the cast-begin seat on the spell
films) the 107 recorded films read `.9286` with the cue channel at `.9991`; on
`--retail-steps --rand-track` (`--retail-steps` where a film has no module band) `.9574`
and `.9996`. The `.029` between the two seats is the frame's cost, and three places carry
most of it:

- **The opening step.** A full party's opening states cost the engine's table `595` to
  `608` hblanks, step `3`, where the recordings of the cheaper fights open on step `2`
  (`rugi_rogue_pre_element_change`, `garmel_zeto_pre_poisonous_bubbles`,
  `ropeway_orb_pre_jewel_beam`, `retona_viguro_v2_pre_thunder_break`). The stream then
  enters the module on another word: retail's `0x6E` runs eight two-vsync passes and the
  engine's five, and Element Change's roll (`rand() % 3`, arm 0) lands on another element,
  so the ray fan plays in another colour through the whole of arm 1 (`.954` on
  `--no-cast-rand`, `.807` on the default seat, `.972` on the steps).
- **A cut on a half turn.** Poisonous Bubbles' `0x29` shot stands exactly `0x800` from the
  camera on retail's step (`yaw_end = 1203 + ctx[+0x6DA]`, the counter at `2050`), which
  the tween builder's strict `> 0x800` test turns upward; the engine's counter reads `2052`
  on step `3`, the gap is `0x802` and the camera turns the other way round (`0x29` `.39`).
- **The Done band.** Retail leaves most capture bodies with the ring already clear and
  pans `0x51` on step `3` or `2`; the engine's ring still holds the band's last entries,
  or the module's line still loads the frame through a held `0xFF` arm, and `0x51` pans on
  `4` in some thirty films. `0x51` is the largest shared loss on the plain seat (`.902`
  over `2760` pairs).

None of the three is a cast's code ([the frame step](../subsystems/battle-stage-camera/frame-step.md)).
What the steps seat still lists is, and two films move on both seats when their defects
are fixed: Water Crystals `.767` to `.964` plain (`.782` to `.981` on the steps, the sea
disc's seat) and Final Crisis `.738` to `.791` (`.894` to `.957`, the caster's rate),
with the set at `.9310` and no cue moved
([Water Crystals](../subsystems/cast-module/notes-enemy-casts.md#prot-0943-0945-0949-and-0956-a-director-the-arm-tables-and-a-stager),
[the capture-band cameras](../subsystems/cast-module/camera-capture-band.md)).

<a id="a-rate-audit-over-a-film-set"></a>

**A rate audit over a film set.** Both recorders write `rates.csv`, so a script can hold
every seat's animation rate `+0x21D` against retail's at each pair's shown vsync
(`shown_vsync` and `engine_tick` in `report.json`) and list the seats that differ for
eight pairs or more. A rate is a store a module makes or a commit decays, so each line
names a port defect or a harness phase, never a cadence: over the enemy set it listed
Final Crisis's caster (`3` in retail, `8` in the engine, arms 2 and 3), Neo Star Slash's
frozen caster (`0` against `4`, arms 5 and 6), the party seats that idled at `2` after a
reaction where retail reads `4` (Stone Circle, the Rogue strikes, Final Crisis), and the
Rogue strikes' stand-in creature ([open](../reference/open-rev-eng-threads.md)). Two
lines were the harness: Scythe Wind's victim wraps its idle a cycle early because the
replay's idle stands `72` cursor units on from the recording's, and Berserker's Spore Gas
close-up reads low on the same idle phase.

The same pass reads more than the rate. Both `seats.csv` files carry each seat's clip
`+0x1D9` and staged byte `+0x1DA` (the engine's adds the reaction channel's entry), and
`meta.csv` the HP columns, so the audit also lists a seat on another clip than retail's,
a cursor apart on the same non-idle clip, the acting seat's live pair apart, and the arm
in which each seat's HP first moves. Over the enemy set the HP arms agree on every film,
which is how Water Hazard's missing numerals read as a popup the sweep never raised
rather than a hit landing late ([the popup push](../subsystems/cast-module/routine-catalogue.md#tick-bodies)).
The clip column found the band's close: six films ran their last arm `15` to `45` ticks
past retail's while the engine waited for the caster's clip to end, where retail's
recordings leave with the caster mid-clip, parked or frozen; without the wait their Done band reads `.95` to `.99`, with it `.77` to `.89`. The clip column then listed each body's own
park, and each was a store the port did not make: Koru's Ultra Charge clip wraps
through its arm, Medusa stands on the keyframe Glare's cut hid her on, and Earthquake,
Hyper Crush and Rolling Flare release their park on the pass that stages the idle
([cast module](../subsystems/cast-module/damage-draws.md#a-staged-caster-clip-between-its-stage-and-its-idle)).
The position column found Divide's and Clone's halves on one side of the old seat
([the split](../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)). A dead
monster's clip `4` against the engine's `0` is bookkeeping, and so is seat 7 reading
live on retail's side outside a strike: the bare seat keeps its last creature's bytes.

One position line was the recording's. Xain's strike `0x5C` stood the caster `56` units
off from arm 3: retail's first range poll reads out of range on the victim's body pair,
`19` units behind its live pair on heading `839`, and the walk steps once, while the
film's older recording seeded the victim with no heading, so the replay's body pair
stood `19` ahead and the poll read in range. Against a recording whose `ground=` carries
the heading the film reads `.981` from `.868`. A harness seat: a film recorded before
the probe wrote headings seats its party on the replay's own.

What the audit still lists on the plain seat, by cause:

| Line | Cause |
|---|---|
| Jette's Clone, the acting seat `1021` off in arm 3 | the split's side is the parity of the arm's passes, which follows the frame steps; `--retail-steps` lands it |
| Scythe Wind's victim at rate `4` for retail's `1` | the replay's idle stands `72` cursor units on, so it wraps and commits inside the arm |
| Final Crisis, a party seat down where retail's gets up | the replay's own damage roll: on `--retail-steps` the three seats end on the recording's HP and arm 6 reads `1.000` |

`garmel_zeto_pre_call_wave_all` forces the party-wide target onto Call Wave, a
self-buff, and retail then draws the roster panels and frames the cast from the group
code's depth: `FUN_801F0348`'s outer gate skips both size lookups for a target byte of
`8` or more, so the seed stores the bare `0x0C00` (TR z endpoint `4915`, arm 0's cut
`9523`) where the self-target film's Zeto frames on his own size (`6553`, `12800`). The
engine's seed carries the group code onto `+0x1DD` (`t8` on `LEGAIA_BATTLE_MONSTER_CAST`),
and the film reads `.967` (camera `2.1` px). Seeded on the cast's own class, its replay
filmed the self-target cast at `.444` (`36.5` px).
`jou_gizam_v3_water_hazard` opens on the edge of arm 1, and its replay runs arm 0's turn
again; that turn was the engine's. Retail's arm 0 turns Gizam onto the party's centroid
(`FUN_801DCEAC` at `0x801F73A0`, the bearing at `0x801F73D4`), the recording's facing
`2364`; the director was never handed the centroid and turned it onto the victim seat's
pair, `2533`, and every arm's shot framed that heading `169` units off. Fed the centroid
(`World::feed_seru_cam` for PROT 0956), the film reads `.878` to `.991`.

Fatal Decision's film reads low on the plain seat for another reason again: retail runs
the wheel's hold on step `1` for `986` of its `1202` vsyncs, and the replay's own roll
lands another outcome, so arm 11 and the settle run where the recording skips them.
On `--retail-steps --rand-track` the wheel, the prompt and the Done band read `.92`
to `.997` ([the body](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)).

### A recording that opens inside an arm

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

### Who drew each word: `--rand-callers`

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

**A save on a frame boundary.** The opening pass's push presumes the save stands inside its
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

## The game clock

Retail's frames do not all last their step. The frame driver `FUN_80016B6C`
sets the step from the slowest of the last sixteen frames, capped at `4`
([the frame step](../subsystems/battle-stage-camera/camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)),
and paces the loop with `VSync(step)`. A frame that costs more than `4`
vsyncs, or more than the step the ring has not caught up to yet, takes longer:
its timers still drain one step, so on wall vsyncs retail's arm runs long
while its game time does not. The emulator's GPU and CPU cost model decides
which frames overrun; nothing in the game state the engine carries does, so
the engine does not reproduce it.

The probe records the frame counter on every vsync. A pass's state stands on
the rows between two of the flip routine's wait ends
([the flip on a wait end](#the-flip-on-a-wait-end)), and it drains by the step
byte the counter run before it ends on. The **game clock** adds that step per
pass, spread evenly over the pass's rows, so an overrunning frame advances it
by its step, not by its length. The pairing
measures retail's offset into a segment on that clock, and the engine's on its
own ticks less the ones its frames overran. The engine overruns a frame the XA stream
loads by one vsync, or every frame by retail's `VSync` law under the opt-in
([a frame's span](../subsystems/battle-stage-camera/frame-step.md#a-frames-span)), and the recorder marks each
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
([the drive holds a summon's voice](../subsystems/audio/pcm-drive.md#the-drive-holds-a-summons-voice)).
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
[`film-sets/seru.txt`](../../scripts/ci/film-sets/seru.txt):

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
([the Seru set](#the-seru-set-on-three-seats)). A per-film seat, read off the recording's poll.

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
([the opening step](#the-enemy-set-on-the-plain-seat-and-what-holds-it)).

A monster cast reached through the state's pad drive stages the clip the drive's
replay picked, and the picker stores its clip bytes under draws the replay does not
share. The seed therefore carries the capture's queue for a monster cast (`q` on
`LEGAIA_BATTLE_DRIVE`), and the drive holds `+0x1E0` and the Spirit band's `+0x1E7` on
it until the clip stages: `battle_balden_orb_v2_hyper_heal_mid_cast`'s Orb plays clip
`9` as retail's does, where the walk's last tag-`0x23` entry `0x0A` held the Spirit band
twice as long (`.818` to `.943`). A harness seat.

## A monster's physical attack

`--physical` records the strike a harvested state already holds instead of
injecting a cast (`battle_*_strike`: a monster eight vsyncs into its strike loop
`0x1E`). Neither side is steered onto an action:

```bash
scripts/ci/cast-sequence.py --physical --state battle_korb2_warhalf_strike --every 8
```

- **Retail.** `LEGAIA_PHYSICAL=1`: the probe loads the state and records from
  its first vsync to past the Done band.
- **Engine.** The child keeps the state's own pad drive, so its strike is the
  round `BattleDrive::reached` accepts, and starts recording on that gate
  (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`). `LEGAIA_DIAG_CAPTURE_TICK` pushes the
  child's frame past the recording. A first `0x1E` is not that round: the drive
  may replay rounds until its target and clip match, and a recording started on
  an earlier one reads as a strike that "lands nothing". A retail recording whose
  first row has already left the state (`cam.csv` differs from the seated pose) is a
  pass ahead of the gate tick, so the score drops the engine's leading rows on that
  pose (`--engine-skip`, counted by the driver). A strike's camera sweeps fastest in
  that opening: one step of skew costs its `0x1E` segment about `.08` of `within`.
- **Frame phase.** A recording whose first row still holds the pose sits somewhere
  inside the state's frame: its next pass shows that many vsyncs on, where the
  engine's gate tick has just opened a frame and shows its next pass a whole step
  later. The driver counts the vsyncs to the recording's first change of pose
  (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`), and the child opens its next frame that many
  ticks after the gate (`World::seat_battle_frame_phase`), keeping the frame's id
  and step. Before the seat Thunder Punch's next pass showed on retail's third vsync
  and the engine's fourth tick, and every pass after it stood a vsync behind; over
  the arts films the camera's error in the first twenty game-clock units (yaw plus
  TR z over eight) falls from `23.0` to `2.5`, over the strike films from `14.4` to
  `1.5`, with the image means flat. A harness seat: it moves no rule.
- **Effect pool.** The child stands the pool on the RAM's children
  (`LEGAIA_SEAT_EFFECT_CHILDREN_RAM`, which the still's command carries where the two
  part), not on the displayed frame's the still seats
  ([retail-compare](retail-compare/battle-effects.md#the-effect-pools-billboards-are-stream-history)),
  and on the RAM's live masters (`LEGAIA_SEAT_EFFECT_MASTERS_RAM`). The driver hands
  both on as `LEGAIA_SEAT_EFFECT_CHILDREN` / `LEGAIA_SEAT_EFFECT_MASTERS` (an empty
  masters' list when none is live), and the child seats them where it lets go of the
  drive at the gate, beside the ground and the cost ring: a gate film never meets the
  still's capture phase, so a seat taken there would never land. The displayed frame's
  list takes each child back the display lag's sweeps and drops every child born inside
  the lag, so it is short of the pool the film's next passes walk:
  `battle_jou_cort_181_strike` holds `128` live children and the displayed frame's list `104`.
  A master the state caught mid-release spawned before it, and the walker `FUN_801E0080`
  seeds the children it still owes with no call of the spawn API `FUN_801DFDF0`, so no
  replay from the state brings them. Its slot (`+0x1010 + 0x1C` a slot) names its effect
  by the record pointer `+0x18` (`pack1[id] + 4 + 14 * cursor`, `0x801DFF3C..0x801DFF48`,
  `0x801E041C..0x801E0438`), and a `flags & 1` id carries the planar legs the spawn
  scribbled into its records. `battle_noaru_songi_strike`'s replay held no master at its
  gate and drew `22` children falling; seated, its passes draw `31`, `35`, `39`, `38`, `37`,
  `36`, `32`, retail's own count frame for frame. The seated master's children draw their
  mirror bits from `rand()` as retail's walker does, so such a film runs on another stream
  after its gate.
- **Hit effects and numerals.** A state saved inside a hit holds its ray burst, its
  sparks and its numeral on their own ages, and the replay landed the hit on another
  pass from another point. The child takes the RAM's effect-script parts with their
  program words (`LEGAIA_FILM_ACTION_FX_PARTS`, `World::seat_film_action_fx_parts`) and
  the numeral ring's timers (`LEGAIA_FILM_POPUPS`, `BattleHud::seat_popup_ring`) at the
  gate. A state with none retires the replay's, and the gate's own pass steps neither
  again: the RAM's have had that pass. `jou_vahn_chain_late` reads `.991` to `.998` on
  `--retail-steps`, `garmel_vahn_hyper_elbow_mid` `.996` to `.999`. A harness seat.
- **The stage cue and the near-camera ghosts.** The still's seats for both wait for the
  captured tick, which a film never takes. The gate stands the backdrop pair on the RAM's
  own weight (`LEGAIA_FILM_BACKDROP_CUE`; `uru2_nurga_heal`'s sky opened half again as
  bright and dimmed over four passes, `.971` to `.998`), and the ghost bits of `+0x08` on
  the RAM's (`LEGAIA_FILM_GHOSTS`): the gate pass's test reads the replay's camera, so a
  body beside the seated pose drew solid for a pass (`ropeway_noa_sonic_javelin_open`'s
  first grab `.812` to `1.000`). Harness seats.
- **Ground.** The child stands each seat on the RAM's pairs
  (`LEGAIA_BATTLE_GROUND_SNAP_RAM`, which the still's command carries where the
  two part), not on the displayed frame's ground the still stands a walker on.
  The film runs on from the gate on the RAM's clip cursors, so a walker seated on
  its ring slot two passes back starts that far back along its walk. A walker in
  the strike loop stands at the edge of its reach: each in-range pass the
  back-off steps it `12` units back (`0x80047C3C..0x80047D1C`), and the pass that
  carries it out of reach lets the walk's root motion (`+0x0C`) step it forward
  again, `60` units on Mad Ogre's and Warman's walks (speed `20` at step `3`, less
  that pass's back-off). Seated another pass along, a walk takes that forward step on another pass than retail's,
  commits its strike clip from
  another pair, and its hits push the target along another heading, which every
  later re-face and the case-7 yaw inherit. `battle_nilboa_gi_delilas_strike`
  seated `384` against the RAM's `204` and ended its film `42` yaw units off
  retail's; on the RAM's pair it tracks retail's walk pass for pass. A harness
  seat. Over the strike set (with the four lowest strike stills added) the mean `within` reads `.969` against `.966`: Gi Delilas `.962` against `.874`, Mad Mantis `.981` against `.919`, Warhalf
`.969` against `.937`, Twin Tomb `.965` against `.943`.
  The acting body's clip and cursor come off the state's own RAM too (its anim
  node's `+0x68`); a recording whose state the driver cannot read falls back to
  the recording's first row, a pass later. `battle_tunnelb_warman_strike` seated
  so stood on `192` against the RAM's `168`, reached its walk's natural end a
  pass early and struck from `(130, 335)` where retail's strikes from
  `(136, 325)` (`.955`); on `168` it walks retail's passes and reads `.994`.
- **Burning puffs.** A burning body sheds one effect-pool puff per `0x10` of the
  frame driver's accumulator `ctx[+0x328]`, which gains `step << 3` a frame and keeps
  its low nibble (`FUN_8004998C`, `0x8004A5FC..0x8004A8D8`), so a step-`3` pass sheds
  one or two by the nibble's phase. That phase is time the replay's fight does not
  keep: Zenoir's Fire Claw victim shed two where retail shed one on the landing pass,
  and every later child and `rand()` draw of the burst parted. The child seats the
  state's word once, where the film begins (`LEGAIA_BATTLE_BURN_ACCUM`, which the
  driver reads off the state for every `--physical` film); held through the replay
  before the gate, the puffs the replayed rounds shed moved the stream the replay
  meets its gate on, and `balden_orb_v2_strike` read `.927` for `.986`. On `--retail-steps` Fire Claw's
  `0x2C` / `0x2D` read `.795` / `.834` to `.945` / `.960` (the film `.970` to `.990`);
  plain, the film `.9169` to `.9210`. Over the enemy set's other physical films only
  Hyper Lightning moves (`-.0007`). A spell film opens on the cast's begin, not on the
  state, so the driver winds the state's word on by `step << 3` for every pass the
  recording runs up to the begin, a pass being a move of the `rand` column (the frame
  driver's discarded draw at its head), and seats that (`retail_cast_burn_accum`).
  Left on the replay's passes, `retona_viguro_v2_pre_thunder_break` entered the cast on
  the other half of the step-`3` pair, its burning body shed one puff a pass where
  retail's shed two, and the walker's spawns and the next frame driver's draw took the
  neighbouring words: `.957` to `.994` on `--retail-steps`, `.950` to `.967` plain,
  Orb's Jewel Beam `.969` to `.993` on the recording's steps. A harness seat.
- **Walk cursors.** The acting body's effect-script record cursor `+0x1F5` and its
  cue-track cursor `+0x1F6` ride with its clip cursor
  (`LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR=clip,cursor,effect,cue`,
  `World::seat_battle_walk_cursors`). A replay that reached the gate past the state's
  clip cursor has walked records the state's walk has not, and seated back on the clip
  cursor alone they never fire again: Gimard's Tail Fire state stands on record `3` at
  cursor `40`, the replay's on `4`, so the tail flame's puff at keyframe `4` (effect
  `0xB`, `FUN_801DEA50` to `FUN_801DFDF0`) spawned two passes after retail's and its
  walker's mirror draw was missing from the first pass. A harness seat.
- **Framing counters.** The pitch ramp `ctx[+0x26E]`, its latch `+0x26F`, the death
  ramp `+0x270` and the close-up accumulator `+0x87C` as the state holds them
  (`LEGAIA_SEAT_ATTACK_CAM`, `BattleCamera::seat_attack_counters`). Tail Fire's dolly
  frames off the accumulator, which the replay carried at `72` where the state holds
  `64`: its first pass moved TR z `38` where retail's moved `25`. Seated with the walk
  cursors, Tail Fire reads `.960` to `.989` on `--retail-steps` and `.948` to `.974`
  plain. A harness seat.
- **Target bytes.** The release at the gate also aims every seat but the acting
  one at the target its RAM holds (`+0x1DD`, `LEGAIA_BATTLE_SEAT_TARGETS`, a
  physical film only: an injected cast acts from another seat). The replay
  reaches the gate on the acting seat's round alone, and a bystander's target
  is the far end of its root-motion range poll (`jal 0x8004E2F0` at
  `0x80047D50`): a positive clip speed steps the live pair only while the poll
  reads out of reach. A struck monster keeps the target its own last action
  aimed at, which the commit that strikes it never rewrites.
  `battle_garmel_party_vahn_tornado_flame_open`'s Zenoir is aimed at Gala, across
  the stage, so its speed-`1` reaction carries it after Vahn through the whole
  art; aimed at the replay's Vahn, in reach, it stood still and landed
  `(35, 68)` off retail's ground. A harness seat: that film `.846` to `.863`
  (its Done band `.854` to `.939`), no other arts or strike film moves.
- **Walk phase.** A monster saved in the strike loop still on its walk
  (`battle_map02_mad_ogre_strike`, `+0x1DC = 3` with its swing staged) holds the
  swing until the walk's natural end: the arrival stages idle under bit 0
  (`0x801E35BC..0x801E35C8`), the loop its swing under bit 1 (`0x801E3758`),
  and a walk entry carrying the `+0x76` lock refuses both cuts
  (`0x80047940..0x80047948`), so whatever is staged at the natural end
  commits there (`0x80047B54`). Which byte that is follows where the walk's
  cycle stood at the arrival. The replay walks from its own commit, and placed
  on distance alone its Ogre arrived on its walk's last pass: idle committed
  with the arrival, the swing a pass later, before the gate, where retail's
  walked ten more passes with the swing staged and the cursor seat found no
  walk to land on (`.817`). The approach seat stands the walk's cursor too, at the first walk step, where it reaches the RAM's cursor on the pass
  the counter reaches the capture's (`CaptureApproach::walk_phase`,
  `World::seat_capture_walk_phase`; a cycle is whole passes, since the
  re-commit zeroes the cursor at `0x8004B068`). The Ogre arrives with
  `+0x1DC = 3`, walks retail's ten passes and reads `.992`. A harness seat.

A heal's state stands in the Spirit / Item flow (`0x3C..=0x40`, the harvester saves it at
`0x3E`), which the probe also takes as the recording's start: before it did, a
`*_heal_mid_cast` recording waited for the next actor's strike and filmed that.

On the retail side the same switch starts on a state held on `0x2B` or `0x70`, with
`--retail-only`: `LEGAIA_RAM_AT` then films a monster cast from the state on the
fast core, where the `--monster-pick` run is an interpreter's.

Once the capture's own instant is passed, nothing holds the two rounds together:
the block roll, the monster's next queue byte and any later pick draw on each
side's own stream. So the channel's number mixes rule differences with deals.
`scripts/asset-investigation/cue_by_clip.py <dir>` takes the deal out: it files each
cue under the seat and clip it landed in, with its offset from the clip's commit,
on both sides, so a clip both sides played can be read cue for cue.

`--strike-deal` takes the deal out of the score as well. When the capture's gate opens, the engine child stands on the hand retail held, a monster's strike or a party member's:

- a monster striker's queue `+0x1DF..` off the state (a party striker's is its own command input, which the drive already replays). A monster's swings were rolled at its pick, so the
  drive's gate holds only the bytes up to the cursor. A byte the replay's loop has staged and not
  yet committed is re-staged from the queue too (`restage_dealt_byte`): a walking monster opens the
  loop with its first byte over the idle, and `battle_rugi_caruban_3_strike`'s replay had staged its
  own `07` where retail held `08`, so it played Bite alone and skipped Flap (`.690` to `.772`);
- the approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]` off the state. They feed the first hit's block roll,
  and the replay walked in from elsewhere to a target facing elsewhere: `battle_rugi_barra_strike`
  holds `393` / `64`, the replay `86` / `116`;
- the striker's working ATK `+0x158` off the state: `battle_map02_mad_ogre_strike` stands on a Power
  Charge's `257` where the replay, which never cast it, holds `206`;
- the party seats in the Spirit stance at the strike's start (`+0x1DE == 4`, the probe's `guard=`,
  passed as `LEGAIA_BATTLE_GUARD`). The block roll scales the defender's side by `3 / 2` for the
  stance (`0x801EC6C0..0x801EC6D4`), and the drive commits Spirit only on a round the whole party
  sat out on it, so a round that mixed the two replayed an unguarded member.
  `battle_korb2_warhalf_strike` holds Vahn and Gala on Spirit and Noa on Attack: Warhalf's second
  swing rolls `683` against Vahn's `978` in retail (his `435` times `3 / 2` for the stance and again
  for his ability bit `0x100000`, `0x801EC80C..0x801EC828`) and blocks, where the replay's unguarded
  Vahn stood on `652` and took the hit;
- the seed word `0x80009010` going into each hit. A `--hit-trace` recording logs it at the head of the
  strike kernel's hit body (`0x801EC5A8`, past the head guards and ahead of the block roll's two draws),
  for every hit the kernel resolves, blocked, missed or landed, as `retail/hits.csv`; the deal hands those
  words out in order, the n-th to the engine's n-th hit, with no vsync ([a party strike's damage](#a-party-strikes-damage)). Without the trace the words are read off the recording's `rand` column. A hit's spark burst
  makes its frame draw tens of times where any other frame draws once, so the frames read straight
  off the generator's distance between two rows. The frame driver's discard at `0x80046D2C` runs ahead of the
  hit, so the word steps on once. A blocked or missed swing draws no burst and leaves no word,
  so each word goes out as `word@vsync` and the engine hands it to the hit within twelve display
  frames of that vsync (`World::dealt_hit_word`); a hit with none in reach draws on its own stream.
  Handed out in order, `battle_rugi_caruban_3_strike`'s two words (Bite's hit and the last swing's)
  fell on Flap's two events, whose first retail blocks and whose second draws no spark.

- the attack camera's track coin `ctx[+0x26D]`, which `FUN_8004E13C` draws `rand() % 2` at
  every commit of a clip whose `+0x87` byte is set and which picks the per-art camera's
  column. The probe logs it per vsync (`meta.csv`'s `coin`), the driver hands its change
  points over as `LEGAIA_STRIKE_DEAL_COIN` (`coin@vsync`), and each engine draw at such a
  commit takes the value retail stood on eight display frames on (`World::dealt_track_coin`).
  `battle_jou_party_vahn_tri_somersault_super_open` holds `1` throughout; the replay's own
  stream drew `0` at the Super Art's `0x1A` commit and filmed the other shot: `.728`
  without the deal, `.798` with it, camera `67` px to `27`. A recording made before the
  column deals no coin. A change point is timed on the recording's game clock (each frame
  counts its step, not the vsyncs it ran over), since the engine's display clock runs no slow
  vsyncs: on its vsync, `battle_jou_party_gala_super_ironhead_super_open`'s draw of `1`
  (vsync `320`, game clock `267`) stood behind the engine's `+0x87` commit, which read the
  `0` before it and filmed the finale on the other column (`0x1F` reads `.496`; on the game
  clock `.79`, the film `.793` to `.862`). A harness seat.

- the swing camera's side. The same routine's value-`2` arm (`0x8004E254..0x8004E2B4`) re-seeds the
  yaw counter `ctx[+0x6DA] = (rand() % 2) * 0x800 + 0x280` at a party attacker's commit of a clip
  whose `+0x87` byte is `2`, a Super Art finisher's first, and the finisher is framed from that
  side until the return shot. The replay follows retail's stream between dealt hits, but one frame
  step apart by the commit it draws the coin on another word: all three Super Art films drew the
  other side (`2688` for retail's `640` on Super Ironhead and Dragon Fangs, `640` for `2688` on
  Tri-Somersault) and filmed the finisher mirrored. The driver reads the re-seeds off the
  recording's `c6da` column (a row within a pass of `0x280` or `0xA80` that the row before did
  not lead up to) and hands the coins over in order as `LEGAIA_STRIKE_DEAL_YAW`
  (`World::battle.capture_yaw_coin`): Tri-Somersault `.778` to `.810`, Super Ironhead `.880` to
  `.908`, Dragon Fangs `.844` to `.869`, the arts set `.9199` to `.9242`. A harness seat.

```bash
scripts/ci/cast-sequence.py --physical --state battle_rugi_barra_strike --engine-only --strike-deal
scripts/ci/cast-sequence.py --physical --state battle_jou_nova_v3_strike --strike-deal --hit-trace
```

A strike film scored without the deal is also a statement about every round the engine played up to
the gate: a change to battle timing moves how many passes those rounds take, each pass draws, and the
strike is dealt another hand. Moving the cast tick behind the node ticks
([the order inside the pass](../subsystems/battle-stage-camera/frame-step.md)) took six caster fights'
strike films down on the engine's own stream (`battle_jou_orb_v3_strike` `.896` to `.830`, cues `1.000`
to `.333`: its swings blocked where retail's landed). Dealt, the same six read alike on either order,
within `.008`, and every cue pairs on both. Compare an engine change across strike films with
`--strike-deal` on both sides.

Most strike recordings dealt this way match retail cue for cue: block verdict, damage rolls, the flinch's
impact pick and the times. The burst reading is not complete: a blocked swing leaves no word, and an
emitter's draw can fall between the frame's first word and the hit. `battle_jou_nova_v3_strike`'s burst words
named the frame before the hit for its third, fourth and fifth swings (`0xEC2A0320` where the roll drew from
`0x68CC220A`), so its fourth swing blocked on the engine and landed on retail. On the traced words the engine's
block verdicts are retail's on all five swings (land, block, block, land, land: the third and fourth with the
defender still in its block clip, `+0x1D9 == +0x1F3`, and `+0x1F7` down, so the roll's verdict stands), and the
film's cues match `15` of `15` (`.867` before). `battle_ropeway_party_vahn_slash_kick_mid` is a party strike, which
the deal did not seat before: Vahn's `0x0E` swing on the Ropeway monster is blocked on retail (`s0 213`,
`s1 283`, cue `0x0C`) and landed on the engine's own stream (cue `0x07`); dealt, it blocks, and its Slash Kick hit
lands on both sides (`10` of `10` cues, film `.611` to `.804`). A walk-clip capture's gate
can also open past the first swing (`battle_retona_king_frog_strike`), and a defender's own stats stay the
replay's. Read a residual by hand, as `battle_map02_mad_ogre_strike`'s Power Charge was read.

**A recording that opens past `0x1E` is the state's own action.** The probe starts a
`--physical` film on `0x1E`, `0x1F` or `0x20`. A recording made before it took the last two
waited through the state's action for the next seat's strike and filmed that one:
`battle_doman_killer_wolf_strike` then paired a Freed striking Vahn with the engine's Killer
Wolf striking Gala (`.367`), and a state whose fight held no later strike kept no frame at
all. Recorded from the state's first vsync, the same film reads `.947`. A strike film whose
retail side shows another attacker than the engine's is re-recorded (`--recapture`) before
it is read.

**A walk's phase at arrival is the frame steps it ran on.** A monster whose walk entry is
locked plays the walk on into the strike loop, and the first byte commits on the walk's
natural end. `battle_map02_mad_ogre_strike` stands there: clip `1` at cursor `96` with `7`
staged, the walk ending thirty vsyncs on with two `0x12` step cues. The engine's replay
arrives on the pass its own walk ends (cursor `312` to `336`), so the arrival's idle commits
and no step sounds: cue score `.571`. The law is the same on both sides. The cursor at
arrival is the walk's passes times `8 * step`, and retail's yaw counter at the capture reads
`638`, off the `512 + 4k` lattice a walk at step `3` keeps, so retail ran some of that walk at
step `2` where the replay ran it at `3` throughout (the table's `0x19` row). Read such a film
as the frame cost's, not as a missing walk.
`--engine-env LEGAIA_DIAG_CAST_SEQ_PRE=1` prints the acting seat's attack band up to the
gate into `engine.log`, a line a tick (state, clip, staged byte, `+0x1DC`, cursor, live
pair, heading, the target's pair, the yaw counter, the step, the strike cursor): the engine
half of the probe's `pre.csv`, and how the arrival above was read.

What thirteen strike states show (`warhalf`, `warman`, `frog`, `spoon`,
`gilium_lv2`, `hells_rat`, `gizam`, `wolf`, `guardian`, `freed`, `barra`,
`chitei2_gilium`, `mad_ogre`): every clip both sides played carries the same ids
within two vsyncs. Vahn's flinch `0x54` and block `0x51` + `0x0C`, Noa's block
`0x249`, Gala's block `0x58` + `0x0C`, and each monster's swing (`0x2D0` Frog,
`0x2E4` / `0x311` Warhalf, `0x2E3` Mad Ogre, `0x19` Gilium, `0x308` Freed) agree.
`gizam` and `warhalf` play the same ids throughout, and every other difference is
a block roll or queue byte the two streams dealt apart, not a wrong cue. A cue on
a walk clip (`warhalf`'s `0x311`) sits on that seat's walk cycle, which the
capture's instant does not fix. A hit
that lands keeps its hit count: `frog`'s retail swings land, block, land and fold
one HP drop; the engine's land, land, knock down and fold one.

### A party strike's damage

A party strike's numerals are the melee kernel's (`FUN_801EC3E4`), and on retail's words the engine rolls
retail's numbers. The `--hit-trace` recording's `damage.csv` holds each landed hit's inputs and its two
rolled sides; `LEGAIA_DIAG_DAMAGE=1` prints the engine's. On `battle_ropeway_party_gala_flying_knee_mid`
and `battle_jou_party_vahn_chain_open` every input pairs (folded ATK, the defence half, the scalar, the
juggle, the approach terms, attacker HP, the clip) and so does every roll: Flying Knee `239 - 179 = 60`
and `334 - 162 = 172`, Vahn's chain `346`, `464`, Charging Scorch `1237 - 279 = 958` and `459`.

Two deals put other numbers on the screen:

- **The spark-burst reading.** A recording without `hits.csv` reads each hit's word off the frame's
  first word stepped once, and an emitter's draws can fall ahead of the hit inside that frame. Flying
  Knee's first swing then rolls `52` where retail's traced word rolls `60`, and Charging Scorch `971`.
  Record with `--hit-trace` before reading a damage residual.
- **A timed word.** The recording's vsyncs count retail's slow frames, and the engine's display clock
  does not run them on its default frame law. `battle_jou_party_vahn_chain_open` runs state `0x1E`
  over ten slow frames (`+40` vsyncs); the engine reached Charging Scorch `34` frames ahead of its
  word's vsync, past the twelve-frame slack, and rolled `906` on its own stream. So a traced deal
  carries no vsyncs: `hits.csv` holds every hit the kernel resolved, and the words go out in order.

A traced deal also needs the frame step, through the juggle counter. The counter reads the
defender's `+0x1F7` window, which the anim tick derives from the flinch's cursor, and the cursor gains
`(step * speed * rate) >> 1` a pass ([the juggle window](../subsystems/battle-formulas.md#the-juggle-window---what-makes-a-monster-juggleable)).
`battle_jou_party_vahn_tri_somersault_super_open` leaves the Super Art's slow motion on a step-`4` pass,
whose cost the slow motion's two ghosts carry over `0x2D0`
([a party member's ghosts](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-party-members-ghosts)). Costed at a
flat `36` a ghost the engine ran that pass at `3`, so Theeder's flinch read cursor `252` (frame `15`,
window still up) on the seventh hit where retail's reads `256`: juggle `3` for `1`, and the last four
hits rolled `425` / `401` / `444` / `435` for retail's `409` / `376` / `419` / `409`. With the ghosts
costed by the drawn objects every one of the ten hits reads retail's juggle and rolls retail's
numeral on the engine's own steps (`LEGAIA_DIAG_DAMAGE=1`), as it did on `--retail-steps` only.

The weapon fold reads the input cursor the hit was admitted on. The kernel's head refuses a cursor
`+0x1F4` of `4` or more (`sltiu v0,v1,0x4` at `0x801EC480`) and bumps the cursor only in its epilogue
(`0x801EECDC..0x801EECE8`), after the body. The port bumped it ahead of the body, so a clip's fourth hit
read cursor `4` and took no fold: `battle_jou_party_noa_dragon_fangs_super_open`'s ninth hit rolled ATK
`477` for retail's `618`, `266` for `420`. Bumped after the body, every one of the nine hits reads
retail's folded ATK and rolls retail's numeral on `--retail-steps`.

The damage.csv `in` row is read at the attacker draw's delay slot, not at the `jal`: the LDF arm loads
`s1` in the `jal`'s load-delay slot (`lhu s1,0x160(v0)` at `0x801ECE74`), and a breakpoint on
`0x801ECE78` reads the register before the load lands.

## The sound channel

Both sides also write `sfx.csv`, one row per sound cue played:

- **Retail.** The probe samples the cue ring every vsync: the ids
  `DAT_8007B6D8[4]` (`i16`) and their countdowns `DAT_8007C338[4]` (`u32`).
  The drainer `FUN_80016B6C` plays a slot whose countdown is zero and whose
  id is not negative (`0x80016BF8..0x80016C20`), and the next frame's ager
  `FUN_8001698C` clears it, so each edge into that condition is one cue
  ([the ring](../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
  The row's `drain` column is the drainer's own gate
  (`0x8007BABC == 0x8007BAA0`, `0x80016BC0..0x80016BD4`); a cue that came due
  behind a closed gate was not played and is not scored. The ring carries
  every battle cue the router `FUN_8004FE5C` enqueues and every script cue.
  `FUN_800250D4` releases voices, it keys none, and `FUN_80065034`'s only callers
  outside the drainer are the emitter arm and four minigame overlays, so no battle
  voice is keyed around the ring. A CD-XA voice clip (`FUN_8003D53C`) is not a ring
  cue and is scored apart: a `--sfx-callers` recording's dispatcher rows at `id >= 0x100`
  and its clip starter rows (`clip`: `FUN_8003D53C` called from anywhere but the
  dispatcher) against the engine's `xa.csv`, under **CD-XA clips** in the report. The
  starter's rows are what carry an art's shout: its selector `FUN_8004C140` starts the
  clip itself (from `0x8004C464`), past the dispatcher. A recording older than the
  `clip` rows counts the dispatcher's clips alone, and an engine shout reads as an
  extra against it.
- **Engine.** The recorder reads the audio director's command record each
  tick: the cues that came due (`SfxDue` off the delay scheduler, `RingDue`
  off the retail ring, `SfxNow`). The driver drops the child's `--no-audio`
  and sets `LEGAIA_AUDIO_DETACHED=1`, which opens the director over an
  output with no device. Beside it, `silent.csv` lists each ring cue that came
  due and keyed no voice (no bank staged for its category, no descriptor, no
  resident program, no free voice; `AudioDirector::silent_ring`). It is not
  scored: a cue the port pushes on retail's tick and does not sound reads as
  matched in `sfx.csv`, and only this file shows it. Over the four film sets two
  cues key nothing, and both are silent on retail too: Garnet's Heal `0x25E` and
  Topaz's Hyper Heal `0x25F` (`bse.dat` rows `2B 03 3F 01` / `2B 04 40 01`) name
  tones `3` and `4` of program `0x2B` in the caster's `monster.snd` bank, and every
  bank carrying that program (`109` to `111`) holds three tones; the tone records
  past them are zero, volume `0` and VAG `0`.

Both ids are descriptor indices (the ring value is the index the drainer
reads the table with). A retail cue is placed into engine time the way a
frame is: its segment, its offset on the game clock, the same offset into
the aligned engine segment. It matches the nearest unmatched engine cue of
the same id within the tolerance. A second pass pairs what is left within
`120` ticks and lists those as **timing** misses with their offset; the rest
are **missing** (retail only) or **extra** (engine only).
Only the span both sides recorded is compared: cues past the last aligned segment on either side are
dropped, so a capped retail recording (Fatal Decision's wheel) does not read as engine extras. A
`--physical` recording's window opens on the state's first vsync and closes at the end of its first
`0x51` band: a state standing past `0x1E` has its first frame rows on a later seat's action, whose
states read the same, and the engine stops after the state's own. The channel's
number is `2 * matched / (retail cues + engine cues)`, once each id's pairs are put back
in time order (repeats play in order, and the nearest-free pick can cross them); `id score` is the same
over the id multisets alone, whatever the time.

**A cue's offset on the plain seat is the frame step.** A matched cue may sit up to the tolerance
off retail's tick, and on the engine's own clock many do: the arts films' finisher swing and hit
(`0x19`, `0x4C`, `0x2CC`) four to six ticks late, the enemy films' hit and reaction cues (`0x15` to
`0x17`) up to eight. Run on `--retail-steps`, every cue of the arts set pairs at `dt 0`, and so does
every cue of the enemy films with the widest offsets but one; the engine keys each one on
retail's pass, and what moved it was the pass's step. Theeder's Thunder Blast
(`jou_theeder_v3_thunder_blast`, state `0x2B`) is one of them: plain, the second cue of three
same-frame pairs (`0x4A`, `0x62`, `0x15`) keys four ticks early, and on retail's steps
all fifteen cues pair at `dt 0`. Neo Star Slash's offsets are its dealt kill (a `0x10` retail plays
where its roll knocks a seat out).

**A cast whose only sound is a CD-XA clip scores nothing here.** These films of the four sets
carry no ring cue on either side (Mystic Shield, Lapis Wave, Paralyzing Wave, Clone, Spoon's Hyper
Heal and White Shield, Call Wave, Curse All, Divide, Power Charge, Ultra Charge, Power Up, Element
Change, Terror Scream, Void Accessories, Bull Charge, and the Frost Breath and Tornado Flame arts
openers); each plays one clip, which the engine's `xa.csv` lists, and their cue score of `1.000` is
`0` of `0`. Only a `--sfx-callers` recording scores the clip (**CD-XA clips**).

`--calc-clock` (retail only) writes `calc.csv`: every entry of the libsnd calc `FUN_80062F98` and every
KON write `FUN_8006B854(1, mask)` with the CPU cycle, the action state and the module phase, so a calc
skipped or doubled across a cast's blocking arms reads as a cycle gap of `0` or `2` vsyncs. Every row
also carries the calc's lock word `0x801CD2B4` and the flush's history index `_DAT_801CE204` as they
stand, and the cue key-on `FUN_80065034`'s lock and free stores (`0x800650A4`, `0x80065288` /
`0x80065388`) are rows `lock` and `free`: a calc entered with `lock` at `1` returns at once and runs no
flush ([the calc's lock](../subsystems/audio/sequencer.md#seq-internals)).

`rates.csv` (retail only) holds each seat's rate `+0x21D` and node cursor `+0x68`
per vsync: a same-id timing miss on a reaction is usually the rate, read straight off it.

**An edge sampler misses a same-id re-push.** The ring is sampled, not watched, so a cue
pushed into the slot that held the same id one frame earlier reads as one cue: the ager clears
the slot and the frame body refills it between two samples, and no sample sees the gap. Neither
the frame counter nor the countdown separates the two, because samples land both inside a
frame's body and in its vsync wait. `battle_chitei2_kemaro_lv2_lava_breath_mid_cast` is the
case: three homing landings ring `0x49` (three `FUN_8004FCC8` calls from `0x801E185C` on a
`--sfx-callers` recording, the third in the frame after the first two), the sampler counts two,
and the engine's third reads as an extra. A lone extra whose id sat in a slot the frame before
is checked against `sfxcall.csv` before it is read as an engine defect.

A missing cue is traced back with `--sfx-callers`, which also write-watches
the ring's id half (a `store` row is any store into `0x8007B6D8..DF`, `a0`
its pc; the ager `FUN_8001698C`'s clears at `0x80016AF4` are among them),
and with `seats.csv`, which both sides write: every seat's clip `+0x1D9`,
staged byte `+0x1DA` and cue cursor `+0x1F6` per vsync / tick (the engine
adds its reaction-channel entry). What the recordings on
`party_basic_attack_vs_gobu_gobu` and the monster-cast states found:

- **The defeat cue.** Static `0x0D`, late in every summon that kills, is
  stored by the clip commit `FUN_8004AD80` itself (`li v1,0xd` / `sh` at
  `0x8004B27C`, called from the natural-end commit `0x80047B54`): its
  monster-death arm writes the cue into ring slot `ctx[+0x09]` with its own
  cursor, once (behind `+0x1DC` bit 3, which the arm raises). The engine's
  death arm now does the same (`World::finish_battle_reaction`).
- **A reacting seat read as idle.** A slot-B module reads `+0x1D9` to skip a
  seat already reacting; the engine's mirror read the action channel, where
  a hit reaction never shows, so PROT 0904's sweep (Theeder) struck the same
  seat every pass and its reaction cue sounded on each.
- **Zenoir's opener.** Retail's arm 8 hit (`0x801F76CC`) takes the victim down
  by a quarter of the roll, clamped to `HP - 1`, and stages its reaction, whose
  clip cue `0x80` (ring `0x21C`, the router from `FUN_800508DC`) sounds on arm
  10's first pass. The engine lands it on the same pass
  (`World::apply_summon_pre_hits`).
- **Zenoir's splash on a seat out of reach.** The kill phase's three extras on
  `battle_kor_spoon_strike` and `battle_tower_swordie_strike` were the second
  monster's reaction: the port read the module's victim off the caster's
  `+0x1DD`, which arm 8 turns to `9`, where retail reads the word arm 0 latched
  ([PROT 0908](../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir)). The film's HP
  columns showed it first: retail's seat `4` holds its HP through arm 12.
- **Theeder's reaction.** The module's sweep stages the victim's reaction when
  the ray reaches the seat, about 33 ticks into arm 12 (`0x801F7D38`). The fold
  lands on that tick's hit, so the reaction and its cues start there.
- **A projectile's impact cue.** Aluru Cannon's landing rings `0x49`: the
  caller log reads `FUN_8004FCC8` from `0x801E185C`, the hit arm's
  `record[+0x0D]` ([move-power](../formats/move-power.md)). The engine's homing
  step now rings it per landed slot.
- **A victim's reaction holding `0x2E`.** The census's `+0x249` counts
  `+0x1D9`, where a hit reaction commits, so the victim's knockdown and get-up
  hold the magic band's exit. The engine counted the action channel and left
  `0x2E` on its second pass, moving the band's closing cues `43` ticks early.
- **A looping walk's second step.** `0x253` on a Nova's Scythe Wind walk rings once
  while `+0x1F6` steps twice: it is a sustained row, so the funnel drops the repeat
  ([the repeat rule](../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
- **A reaction on the wrong clock.** Earthquake, the three Rogue strikes and Stone
  Circle part by a factor of two to six on every party reaction cue with the ids all
  right: each arm slows the seats it strikes
  ([writers](../subsystems/battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).
- **A deal is not a cue defect.** Void Accessories' three engine-only cues are its
  strip landing where retail's roll said "Nothing happened": `--rand-at 0x70:3` scores
  it `1.000`.
- **A block is a roll as well.** A cast whose hits run the melee kernel rolls the victim's
  block per hit, and the block clip and the flinch ring different cues: on Lu's Plasma
  Strike (`nivora_duel_pre_plasma_strike`) retail's Noa blocks all seven beats (`0x0C` and
  `0x249` each) where the engine's stream flinched on three (`0x60` / `0x61` and `0x4A`);
  on Gaza's Astral Slash (`battle_kor_gaza_165_astral_slash_mid_cast`) the reverse, Vahn
  flinching in retail (`0x54`, `0x27F`) and blocking in the engine (`0x51`, `0x0C`). The
  draw counts per frame match retail's up to the first roll, and `--rand-track` scores both
  `1.000`.
- **A flinch with its cues skipped.** Palma's three engine-only cues were its pre-hit's
  flinch: arm `0xF`'s pass stores `8` into each row's `+0x1F6` (`0x801F8360`), one past the
  track, and `seats.csv` reads the jump with no cue behind it.
- **A re-commit outside the juggle window.** Swordie's second slash re-staged its flinch at
  frame `8` of a clip whose window closes at `8`, so the cursor restarted and `0x21C` sounded
  twice: the engine's slash arm had left its pass early and the later slashes ran a pass late.
- **The flee's silent walk.** Both flee sites zero the walk record's cue track
  ([the staging](../subsystems/battle-action-helpers.md#the-escape-roll-fun_801e791c)), so a
  Spikefish flee sounds no steps.
- **A mid-cast state's first segment.** A `battle_*_mid_cast` recording opens part-way into its first
  state, and the projection counts from there, so every cue in that segment reads late by the state's
  age: Windhash's `+7..+11` is the state standing about nine vsyncs in. The arm's spacing agrees, and the
  head cue the engine plays before the state's instant reads as an extra.
- **The voice waiting on an idle loop.** A heal's `0x20C` fires on the commit state `0x3D` waits for, which
  the seat's idle clip holds off until its natural end. The recording injects on retail's idle cursor (`256`
  on `deene_garnet_pre_heal`) and the engine's child on its own (`16`), so the same clip of the same length
  reads `+6..+49` late. It is the seat's idle phase, not a late line.
- **A capped recording's last segment.** Fatal Decision's retail run stops inside arm 6 and the engine's
  segment runs on, so its wheel clicks read as extras past the cut. Both sides click every sixteen vsyncs.
- **A roll on the wrong side.** Nighto's kill roll takes arm 14 in the engine and goes round it in
  the retail recording (`13` to `15`, HP unchanged), and its three extras are that hit.
- **A shout on a busy drive.** Neo Star Slash's KO of Noa (`gaza2_card_pre_neo_star_slash`,
  `--rand-track`, which deals retail's `92` / `0` / `330` HP) plays her death clip's shout as the
  ring fallback `0x62` in the engine and as nothing on retail's ring: the shout takes the CD-XA
  leg while the drive word `0x8007BC20` is clear and the ring cue `0x62` only while it is up
  ([the shout band](../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)). The cast's own
  line clears the word on the wall clock, and retail's capture arms ran `583` vsyncs for `192` of
  game time where the engine's run their step, so the engine's drive is still busy when the clip
  commits. Unseeded, the same film deals other damage, Noa lives, and the clip's `0x10` reads
  missing. The frame cost's, not a cue rule: with the frames priced from what they link
  ([a frame's work](../subsystems/battle-stage-camera/frame-step.md#a-frames-work-is-what-it-links)) the
  capture arms run retail's long frames, the word clears in time and the clip plays.
- **A projectile state on a light step.** Tail Flare's `0x15` / `0x17` and `0x62` / `0x5C`
  pairs land on one retail frame and three ticks apart in the engine
  (`battle_jou_gimard_v3_tail_flare_mid_cast`): retail runs all of `0x2B` at step `4` (the
  ring's newest entry on the clamp from the first frame), the engine at `3` on a cost of `537`
  to `718` (the table's `534` and the flight's parts), so two homing slots that reach their
  targets in one retail frame land in consecutive engine frames. Priced from what the flight
  links, the state reads `4` from its first frame and both pairs land together.
- **The hit reactions' cues sit on the clip, not on the hit.** The party's reaction cues
  (`0x11`, `0x15..0x17`) come off the reaction clip's cue track
  ([`FUN_800508DC`](../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)):
  `seats.csv` and `rates.csv` read the seat's cue index `+0x1F6` and node cursor `+0x68` on both sides,
  and over the enemy set the cue fires at the same cursor in 340 of 468 reactions (`80`, `96`,
  `192`, `112`, `128`, `272` on Rogue Wind, Stone Circle and Terio Punch, whose cues all pair `+5`
  to `+7`), with the reaction clip starting one frame after the HP drop on both. The rest fire a
  frame's advance past the same threshold, where the two sides' frame steps differ. So a film's
  constant cue offset is its frames' pace between the hit and the cue (`rugi_rogue_pre_rogue_wind`:
  `20` frames on both sides, `12` vsyncs each at step `4` in retail, `9` ticks each in the engine),
  which is the battle frame cost's to close, not a cue path.
- **The drainer's gate never closed** (`0x8007BABC != 0x8007BAA0`): no
  retail recording has a cue behind it.

## The cue ratchet

A film's image score moves a little with every engine change, so the films stay
report-only. The cue channel does not: a cast plays the cue retail plays on the same
clock or it does not, and a cue that stops playing is a defect even when the picture
holds. [`film-cues.py`](../../scripts/ci/film-cues.py) holds that channel of the
committed film sets to [`film-cue-baseline.json`](../../scripts/ci/film-cue-baseline.json):

```bash
scripts/ci/cast-sequence-batch.py scripts/ci/film-sets/seru.txt --out captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru captures/films/enemy --propose /tmp/cues.json
```

The sets are batch files under [`film-sets/`](../../scripts/ci/film-sets/): the Seru
casts from the Gobu Gobu opener, the enemy casts, the dealt monster strikes and the
party arts (each party art state's own action, Hyper and Super Arts among them,
dealt its traced hit words). A film's
`retail/` may be a symlink to an existing recording, which the batch driver reuses; a line
that carries `--retail-from` makes that symlink itself, so the set names the recording. A
baselined film fails when its cue score falls or it matches fewer cues; one whose
retail side holds another number of cues was re-recorded and is listed, not scored; one
with no report is counted as a skip, not a pass. `--propose` writes a candidate
baseline, each film at the better of baseline and measurement. A film whose recording
was made with `--sfx-callers` also carries its CD-XA clips (the report's **CD-XA clips**,
`voice` / `voice_matched` / `retail_voices` in the baseline), held the same way once
baselined: the voice clip is the only sound a cast plays outside the ring, and a cue
score of `1.000` on a clip-only cast is `0` of `0`. The film sets are recorded on the
recompiler, which `--sfx-callers` gives up for the breakpoint core, and the breakpoint
core moves the cast's clock: recorded again without the flag, `s81` and `s88` reproduce
their cached recordings' cue logs byte for byte (Done band at `1350` and `1442`), while
with it the late cues and the Done band run `1` vsync later on `s81` and `8` to `9`
later on `s88`, whose frame counter falls six frames behind by then. A `--sfx-callers`
recording is therefore another measurement of the cast, not the film's recording with a
log added, so no set carries the flag and no film has a voice row. A lower value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry, which
[`check-baseline-loosening.py`](ratchet-integrity.md) enforces on the file alone.

### The gate set

Filming all four sets takes most of an hour, so the
[full gate](build-and-test-speed.md#the-full-gate) films one small fixed set,
[`film-sets/gate.txt`](../../scripts/ci/film-sets/gate.txt): a dozen short films drawn
from the four sets, each line naming its recording with `--retail-from` under
`captures/film-retail/<film>/retail`, so the gate never starts the emulator. The set
films in about three minutes, one engine window at a time.

```bash
scripts/ci/film-cues.py --gate scripts/ci/film-sets/gate.txt --out target/film-gate
```

`--gate` films the set (engine side only) and checks it under `--set`, which turns the
set's films from "checked if measured" into "owed": a film of the set with no report,
no baseline row or another recording than the baseline's fails, as a fallen cue does. It
skips when none of the set's recordings is on the machine and fails when only some
are, or when `pcsxr-state` is unbuilt (a film then seats off its recording's first row
and scores as another film). A film enters the gate set by being short, by holding its
cue score over repeated runs, and by its recording being copied under
`captures/film-retail/`; a film that leaves one of the four sets leaves the gate set
with it.

Each strike and enemy film is pinned to the battle stream it was baselined on
(`--pin-seed`, retail-compare's `LEGAIA_RC_PIN_SEED`): the seed tries that stream
ahead of the search list, and a change to the draws before the phase does not hand the film whichever stream reaches first. A pin that stops reaching falls through
to the list, and `cast-sequence.py` says which stream it dealt. Re-pin from the
`stream` detail of the film's `rc/report.json`. A set is checked in one pass by
holding each film's `--pin-seed` against that detail after a run: the film scores the
same on the stream it was dealt whether the pin names it or the list finds it, so a
re-pin moves no number and only stops the next change to the earlier draws from
re-dealing the film.

The search passes over a stream whose replay lost a member the capture holds standing
(`RetailBattle::party_fell`), as it passes over one that seated a monster too many: no
seat stands a fallen member up again. `korb2_ghost_knight_strike`'s Noa knelt through
the film where retail draws her ghosted beside the camera (`.939`, `1.000` on a stream
that keeps her).

Two cue drops show why. A summon kill's fade stand-in once faded the body before its
knockdown committed, so the death arm and its defeat cue `0x0D` never ran: five Seru
films read `.889` with the image near unchanged. Chaos Flare's victim lost its
per-pass rate store when reactions began to commit in the seat's own node tick: the
strike's `2` met the commit's decay to `4`, and both of the knockdown's `0x17` cues
rang 48 and 68 ticks early. Four of the five Seru films' images moved by `.001` and Chaos
Flare's by `.003`: only the cue channel said anything was wrong.

## The image table

The image channel is not a ratchet, and it is still the number film work is measured
in. [`film-image-table.tsv`](../../scripts/ci/film-image-table.tsv) holds the last
blessed per-film table of the four sets, and
[`film-images.py`](../../scripts/ci/film-images.py) says what a fresh run moved against
it:

```bash
scripts/ci/cast-sequence-batch.py scripts/ci/film-sets/strike.txt --out captures/films/strike
scripts/ci/film-images.py --report captures/films/strike
scripts/ci/film-images.py --report --tsv lane-table.tsv        # a summary table instead of film directories
scripts/ci/film-images.py --write captures/films/strike        # take the measurement as the table
```

| Column | Holds |
|---|---|
| `set`, `film` | The batch file under `film-sets/` that names the film, and its name there. |
| `image` | The film's mean block score over its valid pairs (`mean_within`). |
| `min`, `pairs` | The lowest pair and the pair count. |
| `low_part`, `low_image`, `low_pairs` | The lowest-scoring part of four pairs or more: one action state or module arm. |

`--report` prints each set's mean over the films both sides hold, every film that
moved by `--min-move` or more (falls first), and the films only one side holds. It
exits 0 whatever it finds. `--write` replaces the measured films' rows and keeps the
rest, so one set is re-blessed without filming the other three; a film no set names
any more is dropped. `--tsv` reads a table with `film` and `image` columns in place of
film directories (a column the source does not carry reads `-`), which is how a set
filmed elsewhere is fed in.

The table is blessed with the cue baseline, from one run of each set on one build. A
row is a measurement on that build with that film's recording and seats: a film
re-recorded or re-seated since reads as a move with no engine change behind it, which
is what the cue channel's recording digest is for.

### A plain film's low arm can be the recording's

A plain Seru film runs its arms on the arm cost rows
([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)), which
are read off one recording, and two recordings of one cast do not hold the same rows. Read
with `cast-arm-cost-rows.py`, two recordings of the Gobu Gobu set made minutes apart part on
every arm whose frames sit on a rung's edge:

| Cast | Arm | One recording | The other |
|---|---|---|---|
| `0xA0` Ozma | 21 | `4x24 3x54` | `4x23 3x55` |
| `0x8F` Barra | 7 | `3x7 4x5 3x1 4x1 3x1 4x1 3x3 4x1 ..` | `3x7 4x5 3x3 4x1 3x3 4x1 3x1 4x1 ..` |
| `0x8F` Barra | 6 | `4x2 3x2 4x3 3x45 2x40` | `4x2 3x1 4x4 3x2 4x1 3x42 2x39` |
| `0x8C` Gola Gola | 11 | `3x65 4x4 3x1 4x1 3x1 4x6` | `3x61 4x3 3x2 4x10 3x1` |
| `0x9B` Mule | 12 | `4x38 3x1 4x3 3x1 4x9` | `4x37 3x1 4x1 3x1 4x12` |

One frame's rung is one pass, and a pass is a `rand()` word and a step of every per-pass
phase, so an arm that reads low on the plain seat and whole on `--retail-steps` is the
recording's pacing and not the port's: Ozma's arm 21 (`.690` plain, `.995` on retail's
steps), Barra's arm 7 (`.517`, `.997`), Gola Gola's arms 12 and 13 (`.740` / `.827`, `1.000`),
Palma's arms 3, 14 and 15 (`.885` / `.818` / `.739`, `.999` or better) and Nighto's arm 7
(`.847`, `1.000`). The rows are not refitted to a new recording: the next one parts somewhere else.
The seat that reads the port is `--retail-steps`, and its own keying has one exception, a
pass whose frame tail moves the module's phase (Viguro's rendezvous), which the track
re-keys under the arm it left (`RetailStepTrack::rekey_last`; the `0x87` film read `.9355`
on retail's steps without it and `.9897` with). Grade `capture`.

On one recording of each of the 29 films, with the arms that held on both seats read in
their modules ([Mule](../subsystems/move-vm.md#a-part-seated-during-the-walk),
[Kemaro](../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames),
[Slippery](../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery),
[Theeder](../subsystems/cast-module/notes-seru.md#prot-0904-theeder),
[Barra](../subsystems/cast-module/notes-summon-creatures.md#barras-sky)), no film falling on either seat and the
cue score `1.000` throughout:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9874` | `.9883` | `0x92` `.986` to `.996`, `0x90` `.989` to `.995`, `0x9B` `.991` to `.996`, `0x8F` `.929` to `.930`, `0x82` `.982` to `.983` |
| `--retail-steps` | `.9922` | `.9950` | the same five, `0x8F` `.983` to `.987`, and `0x87` on the track's re-key |

### A low part shared by many films is the step's

The table's worst enemy films share their low part more often than their casts would
suggest: `State=0x2B` (the sustained cast clip), `State=0x51` (the Done band's fade-down)
and, on the arts, `State=0x20` (the return). The states draw nothing of their own that
would explain it. `0x2B`'s arm (`0x801E4800..0x801E4868`) calls the cast-effect driver
`FUN_801DC0A0` on the shot byte every pass and leaves when the clip latch `+0x1FA` reads
clear; `0x51` frames from the yaw counter `ctx[+0x6DA]`, which drifts `max(1, 4 * step / 3)`
a pass, so its whole-band offset is the steps' rounding. The camera rows show the parting:
Zeto's Poisonous Bubbles runs retail's step `2` for eight vsyncs where the engine stays on
`3`, after which every shot cut and the orbit land one pass off. Filmed on the recording's
own steps (`--retail-steps`) the shared parts close:

| Film | Part | Plain | `--retail-steps` |
|---|---|---|---|
| `garmel_zeto_pre_poisonous_bubbles__28` | `0x2B` | `.844` | `.994` |
| `garmel_zenoir_fire_claw` | `0x2B` | `.862` | `.990` |
| `jou_nighto_v3_eye_beam` | `0x2B` | `.870` | `.972` |
| `jou_viguro_v3_thunder_burst` | `0x2D` | `.790` | `.964` |
| `retona_king_frog_strike` | `0x51` | `.893` | `.984` |
| `rikuroa_caruban_pre_fire_breath__25` | `0x51` | `.848` | `.972` |
| `ropeway_curry_devil_pre_cross_beam__58` | `0x51` | `.787` | `.998` |
| `vozz_gizam_water_column` | `0x51` | `.773` | `.949` |
| `jou_noa_dragon_fangs_super_open` | `0x20` | `.788` | `.928` |

Dragon Fangs' part is the step-`4` edge the frame cost meets there: retail runs one more
pass of the dash clip `14` before clip `17` commits, so Noa faces `3851` where the engine's
`3836`, and the dragon's knockback carries the Theeder `120` units further on the engine's
side. On the recording's steps the return's effect parts are retail's part for part: a
`--retail-parts` recording lists the same hit flashes (`0x801F54B4`) and the column pair
(`0x801F59C8`, `0x801F5B28`) on the same passes, at the same points, levels and program
timers, and a `--prim-calls` recording of the film shows the flash dispatched at
`3072` and `3840` and never at the `4608` it halts on, which is where the port drops it. A
flash `--retail-parts` still lists for two walks past its halt (flag `0x8`, then
`0x2000000`) is not drawn on either. What stays low on `0x20` (`.57` to `.75` over its
pairs `65..113`) is the spark rays the hits throw off the `rand()` stream, whose draws
`--rand-track` does not seat outside a module band. What stays low on the recording's steps is the film's own content: Orb's Heal and
Jewel Beam (the Done band's turn and the opening frames' step), Devil Pump's `0x2E`
(`.892` to `.895`: the far shot at `TR.z 13715`, where retail's dark green shell panel covers
the top of the frame and the engine's stops at a diagonal), Doomsday's `0x51` (`.608` to
`.638`: Cort walks `+5` / `+5` a pass back to `(-117, 698)` after the capture band, the engine's
stands) and the rand stream's sparks (Thunder Punch, Tornado Flame). Two shared content
causes were found this way: the Spirit / Item band's exit framing
([battle-stage-camera](../subsystems/battle-stage-camera/camera-action-shots.md#the-done-band-0x500x52)) and the
`DAMAGE` cluster's open two battle frames after a cast's hit
([battle-hud](../subsystems/battle-hud.md)).

Doomsday's arena backdrop is seated on retail's clock. The evolved Cort's stage hue-walks
its flame streaks through a mode-3 cycler on CLUT row `479` (`x = 32`, a `16 x 1` rect
whose op-`0x2C` capture sits inline at `+0xAC`), whose program flips the H and V rates
between `4` and `260` on a loop. `LEGAIA_SEAT_STAGE_CYCLERS` carries, per cycler, the adds,
rates and gate the state holds (`20`, `-32`, gate `762`), the program's place in its loop
(PC `25`, wait `24`, the `0x18` loop saved at `11` with its counter), the inline capture,
and the recording's vsyncs from the state to the cast begin (`93`). The seat lands on the
replay's first armed pass, at the fresh fight's start, and that pass does not integrate the
seated adds again; the part's own program runs on from there, its state is kept once it has
run the `93` vsyncs (the nearer end of the pass that spans them), and the cast begin puts
it back (`StageCyclerTrack`). Without the program's place the replay's program flipped the
rates on its own clock, the adds ran off the triangle and the row stayed `0x8000`: every
Doomsday frame drew the arena black.

Seated so, the walk stands on retail's through the film: the hue the parts probe reads off
retail's part on entering each capture phase (`68`, `68`, `196`, `64`, `224`, `224`, `40`,
`52`, `52`, `36`, `36`, `252` for phases `1` to `12`) and the engine's (`56`, `92`, `188`,
`88`, `192`, `192`, `40`, `36`, `36`, `44`, `44`, `232`) part by about a pass, both holding
still through phase `5` and from phase `8`. The state's row recoloured at its own adds
reproduces the state's VRAM halfword for halfword, so the capture and the kernel are
retail's.

The lead does not land on retail's cast begin, though. The seated cycler runs its `93`
vsyncs on the fresh fight's opening passes, `4` vsyncs each where retail's were `3`, and the
program's rate flips land on pass boundaries: at the cast begin retail's part reads H `176`
(gate `793`) and the engine's `152` (gate `786`). A recording that keeps its RAM at the cast
begin (`LEGAIA_RAM_AT=0`, `ram_<cast>.bin`) carries the cycler as retail's own passes left
it, and the driver seats from that image with no lead (`state_stage_cyclers`); the pass that
puts a lead-free seed back does not integrate it again, since retail's cast-begin rows hold
`176` at vsyncs `93` and `95` and `164` from the next state's first pass. On such a
recording the engine's row stands on retail's from the cast begin (`176`, `164`, `152`).
The seed is kept as seated and goes back after the cast begin's part tick: kept a pass
later, the seat pass's own tick had already drained the program's wait by `56`, and every
rate flip after it fell two passes early, so from about vsync `1400` the walk stood a pass
or two off retail's. Kept so, the row's adds, gate, PC and wait match retail's states at
vsyncs `200` to `1552` pass for pass, and Doomsday reads `.9522` (the lead seat) to `.9845`
on that recording, with `82` to `113` frames identical, none lost. A recording without the
image keeps the lead seat, frame for frame.

The streaks' shape is the arena's scroller's. A mode-4 stage part rolls the streak texture
`(832, 0, 63, 191)` up a row a vsync (`+0xCE = 1` on a period `+0xC4` of `1`, which the
countdown underflows on every pass), and the seeded VRAM rects are the state's instant
while they land on the recording's first row. The probe injects the cast `87` vsyncs into
the state, so retail's texture stood `87` rows on from the rects the engine landed, and its
streaks crossed the frame elsewhere: wider and brighter where the engine's texture rows fell
on the streak bodies. The landing now rolls each seeded rect a live every-pass scroller
animates by the vsyncs from the state to the first row (`LEGAIA_SEAT_VRAM_RECTS_LEAD`,
`vram_scroll::rolled_over`). With both seats Doomsday B6 reads `.990` on retail's steps
(`.961` with the cycler alone, `.965` on the old black arena), `.966` plain (baseline
`.9485`), and B4 `.973` plain (baseline `.9719`).

<a id="a-capture-modules-arm-frames-on-the-states-body-pair"></a>

A capture module's arm frames its shot on the caster's body pair as the state holds it.
`battle_map02_ogre_power_charge_mid_cast` stands in Power Charge's arm 0, and the arm that
opens phase 1 builds its shot's focus on the Ogre's pair `+0x3C` / `+0x40`: `(-801, -681)`
in the state's RAM, stored by the draw callback's pose decode a pass behind the pose. The
replay's decode of its own pose had put the pair on `(-821, -703)`, so the film's focus
walked there where retail's walks to `(-801, -681)`, and the Ogre stood higher and smaller
in the frame through the arm. A `--physical` film now seats every body's pair off the
state's RAM on the gate (`LEGAIA_SEAT_BODY_PAIRS`, `state_body_pairs`); the focus walks
`(-783, -567)`, `(-795, -619)`, `(-801, -671)`, `(-801, -681)` on both sides and the film
reads `.989` on retail's steps where it read `.953`. The two pairs left low are the film's
first, the state's displayed frame against the gate's.

The seat carries the display height `+0x3E` too, which the same decode stores
(`0x8004A430..0x8004A458`). A body a module hid before the state was taken is not drawn, so
it holds the whole trio it last drew with: `battle_vozz_gizam_water_column_mid_cast` stands
after arm 0 hid Noa, her trio frozen on `(988, -200, 443)` while her idle runs on, and arm 2's
cut frames TR y `1200` (`-6 * -200`). The engine holds a skipped body's height with its pair
(`BattleActor::seat_height`); off the live pose the cut read `1224`, and held on the replay's own
hide it read `1170`. Seated, arms 2 to 4 hold retail's TR y to the unit.

The three kind-`5` parts retail spawns on the party at phase `12` (`0x801F5484`, at
`(6, -359, 177)`, `(-291, -324, 50)`, `(296, -402, 195)`) are not missing: the engine spawns
them in its action-FX scenes on the same pass with the same level ramp. The cast-scene part
dump (`parts.csv`) does not list those scenes; `fxparts.csv` does.

## The strict film score

`within` ranks what a player would notice in a still, and a film's mean of it hides
anything short. Kemaro's spear was missing for two passes: those pairs read `.977` and
`.988`, the film `.9997`. The strict score asks the two harder questions of the same
pairs, and leaves `within` and its baselines alone.

**Pixels.** Each pair carries `exact` (pixels identical to retail's as 15-bit words) and
`step` (every channel within one 5-bit step), the
[stills' pixel scores](retail-compare/image.md#the-pixel-scores), and `moved`: the pixels past
one step whose retail colour stands on a neighbouring engine pixel, an edge or a texel
out of place. Loss then splits three ways: `step - exact` is colour arithmetic, `moved`
is placement, and the rest is a colour the engine does not draw there.

**Moments.** Consecutive passes under one state or arm with `step` below `.98` (two steps
off on more than `1433` pixels) group into one entry: the vsyncs and ticks it spans, its
weakest pass and that pass's scores. Its `rank` is `(1 - worst step) * sqrt(vsyncs)`.
Depth counts in full and length with diminishing return, so a short hole in the picture
is not buried under a long faint run, and a fault held four times as long ranks twice as
high. `moments.png` holds the weakest pass of each.

**Blank frames.** White and dark pairs stay out of the means, as they do for `within`: two
blank frames agree and say nothing. They do enter the moments, where a flash only one side
shows is a fault, so a blank pair can add an entry and never hide one. Frames of a CD-seek
wait the engine's drive answered sooner (`DriveHold`) enter neither. A pair inside a screen
fade is a scene pair.

### Is it the same pass?

A pair one pass off looks like an engine fault, so each pair is checked two ways.

- The battle frame driver draws `rand()` at the head of every pass, so two passes that
  closed on one seed word are the same pass of the same fight (`same_word`). On a free run
  that is proof; on a forced one the opening words agree by construction and only the
  pass's own draws are tested.
- The engine's two passes either side are scored too (`near`). Where one beats the pair by
  `.02` of `exact`, the pair is marked `shift`: a clock offset, not a wrong drawing.

### The rand ledger

The generator is an LCG, so the steps between two words are the draws made between them.
The ledger aligns the two sides' passes as the frames are aligned and names each **split**:
a pass that opened on one word and closed on two, with both draw counts, or a key the sides
ran for different pass counts. Retail's word for a pass is the one on the row its `VSync`
wait ended on. The last row of a frame-counter value is not it: a pass longer than a vsync
has drawn by then. On a free run the first split is the one that matters, since every later
pass stands on another word. Each split is a fault to rank beside the moments, whatever the
picture looks like.

`--rand-force` opens every pass of a film on retail's word, in every state and not the
module bands alone (`--rand-track`). What is left in the picture is drawing and timing; free
less forced is what the stream costs. It does not replace the free run: forcing hides a
wrong draw count from every later pass.

A `--physical` film starts between two passes, and its recording's first row can already
read the phase that pass moves to. The state's own word therefore stands on an `opening`
line, which the first pass takes under any key. A sound track leaves a film whose free
stream already agrees exactly where it was: a forced score under the free one is a fault
of the track, not of the engine.

### The one configuration

The score holds only where both sides drew under these settings. The recorder writes what
the child really runs with (`engine/config.txt`, off the live renderer, options and world,
not its arguments), the recording's own logs name the emulator, and `StrictConfig` compares
them. Any other score is printed as `NOT STRICT` with the reason, and `film-strict.py`
leaves the film out.

| Setting | Required |
|---|---|
| Recording | PCSX-Redux, its software renderer, an unpatched disc; the CPU core is reported, not required |
| Session | `--retail`, every option at its retail pin, no enhancement on, no world toggle off retail |
| Raster | PSX mode on the native `320x240` target, the PCSX-Redux rule (`PsxTexelRule::PcsxRedux`) |
| CD timing | PCSX-Redux's |
| Environment | no `LEGAIA_*` variable inherited from the shell, no `--engine-env` |

The caller's environment reaches the child unfiltered, which is why it is listed. The
recordings do not name the emulator's build, and the child draws on whichever GPU adapter
the host offers (`adapter`); neither is pinned.

### Ranking a set

```bash
scripts/ci/film-strict.py captures/films/enemy --forced captures/films/enemy-forced --out moments.tsv
scripts/ci/film-strict.py captures/films/enemy-forced --check baseline.json
```

The tool prints each set's scores, one list of the worst moments over every film, and the
splits. `--check` holds films to a baseline `--bless` wrote: a film may lose `.002` of
`exact` or `step`, its worst moment may not rank `.05` higher, and it may not hold fewer
frames identical to retail's than it did. One binary scores a film
the same to the last digit on every run, so the margin buys no noise; it lets a change that
moves one polygon's rounding through. A film run on other words or steps than its baseline's
fails rather than compares.

`film-strict.py --gate --out DIR` is the full gate's step. It films the Seru and enemy sets
forced, on retail's steps, from the recordings on the machine, and holds them to
`scripts/ci/film-strict-baseline.json`, whose falls need a
[ledger entry](ratchet-integrity.md#a-baseline-may-not-loosen-silently) as any baseline's do.
It keeps each film's report and `moments.png` and deletes its frames. `--propose JSON` writes
the run as a candidate baseline. `--only FILM,..` films some of the gate's films the same way
and holds them to their own rows; `--engine-env K=V` films them with a setting, the correction
run a [film claim](pixel-reasons.md#adding-a-reason) is measured on, held to no baseline.

## The step agreement table

The image and cue channels say what a film looks and sounds like; neither says which
frame step each side ran. [`film-step-agreement.py`](../../scripts/ci/film-step-agreement.py)
does, for every film of a run:

```bash
scripts/ci/film-step-agreement.py captures/films/arts captures/films/strike captures/films/seru captures/films/enemy
scripts/ci/film-step-agreement.py captures/films/enemy --films     # the bands that part, largest loss first
scripts/ci/film-step-agreement.py captures/films/strike --costs /tmp/costs.tsv
```

Both sides are read on the game clock (a retail frame counts its step however many
vsyncs it ran, an engine tick past its frame's step counts nothing), over the span
both recorded. A band is an action state or a group of them: the strike states, the
cast states, the capture band `0x70`, the Done band. Per film and band the two sides'
game time is spread over the steps, the agreement is the overlap of the two spreads,
and a set's figure weights each band by retail's game time in it. `--costs` writes
every unloaded retail frame's ring entry with the fight's living party and monsters,
the rows a cost term is fitted on. Report-only.

| Set | Films | All bands | Done band | Retail / engine mean step, Done band |
|---|---|---|---|---|
| arts | 20 | `.837` | `.937` | `2.89` / `2.96` |
| strike | 64 | `.955` | `.975` | `2.93` / `2.95` |
| seru | 29 | `.993` | `.977` | `2.21` / `2.19` |
| enemy | 109 | `.835` | `.783` | `2.82` / `3.02` |
| all four | 222 | `.908` | `.878` | `2.78` / `2.89` |

The bands that part furthest are the enemy set's: state `0x71` (`.485`, the engine on
`3.12` where retail runs `2.42`), the cast states `0x2B` to `0x2E` (`.55` to `.73`,
the engine under retail) and the capture band `0x70` (`.869`, the engine over). On
the party's side it is the arts' strike state `0x20` (`.786`, the engine over).

Three things the table and the recordings behind it say about the frame-cost model
(grade `capture`):

- **A voice line that has ended does not load the Done band.** The port's frames
  under a line run their step where retail's run six to nine vsyncs, so a line timed
  on vsyncs alone outlasts the cast and loads the HP-bar settle: left that way, the
  enemy set's Done band agrees on `.624` of its game time, the engine on a mean step
  of `3.24` against retail's `2.82`. Retail's settle is not loaded: `17` of the
  recordings' `2144` full-party `0x51` frames read the clamp, in a handful of films
  whose line starts late in the action. The port counts the line a second time on
  retail's frames and loads the Done band only with what that count has left, which
  is the table's `.783`
  ([the frame step](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).
- **A frame's cost follows the polygons it links, shot by shot.** Against the
  polygons the engine's window links on the paired tick (`LEGAIA_DIAG_GPU_COST`),
  retail's unloaded frames on the arts and strike films read `35 + .181` a polygon
  with rms `39` hblanks and the step right on `.93` of frames, held out by film; the
  action-state table reads rms `84` and `.76`. The Done band is the plainest case:
  eleven enemy films' settles cost `300` to `688` on a full party and track the linked
  count (`1481` to `3424`) at `.19` a polygon, where the table says `595` for all of
  them, and four in ten full-party settles cost under `0x1FF` (step `2`). The cue
  channel has its own case, `jou_gimard_v3_tail_flare`: retail runs every `0x2B` frame
  of the cast on step `4`, the table prices the band's first `54` ticks `570` to `708`
  (step `3`), and cue `0x17` lands seven ticks late against a six-tick window. Priced
  from the linked polygons (`LEGAIA_BATTLE_POLY_COST=1`) the band's agreement goes from
  `.17` to `.94`, the cue lands and the film reads `.986` against `.972`. No table row
  can stand for both stages: `bylon_gimard_v2_tail_fire`, the same cast with the same
  party on another stage, costs `440` to `464` on the frames the table prices `605`.
- **No proxy stands in for the linked count; a census of world state does.**
  `LEGAIA_DIAG_CAST_BODIES=1` writes `bodies.csv` beside the engine recording
  (every body a tick: drawn, triangles, position), and three world-side terms
  fitted to the window's linked count (the drawn bodies' triangles, those
  weighted by how much of each body the camera holds, the ground grid's drawn
  cells) explain half of it in-sample and none of it held out by film. The
  stage is the part they miss (its meshes link `900` to `2600` polygons from
  shot to shot in the window's count). What holds is counting the primitives
  themselves from world state through the dispatcher's rules, which
  `legaia_engine_scene_host::battle_link_census` does on every host
  ([the census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census)); with
  `LEGAIA_DIAG_GPU_COST=<path>` the window logs it by class beside its own count.

**How much of the image gap is the step.** Filming the enemy set with
`--retail-steps` (each engine frame on the recording's own step, a harness seat)
reads an image mean of `.977` against `.962`, and the bottom rows close almost entirely: Zeto's Poisonous Bubbles `.989`
against `.883`, Ironman's Jagged Earth `.981` against `.893`, Orb's Jewel Beam `.963` against `.927`, Kemaro's strike `.970`
against `.897`. Each
loses on one slipped frame. Retail runs a `0x2B` (or `0x20`) frame one vsync longer
than the engine (Ironman's `730` and `766`-hblank frames take four vsyncs where the
engine prices `722` and `720`; Zeto's takes three at `535` where the engine's reads
`508`), and every later frame boundary then sits a vsync off retail's. On a
close-up shot that one vsync is the whole loss: the camera, the bodies and the
module's parts agree on the game clock, and the pairs that score `.45` are the
ones where the engine has flipped and retail has not. The rows that stay low under
the seat are where to look for drawn content (grade `capture`).

### The cost model on retail's trajectory

The table above reads two runs that part on their first differing step, so it cannot say
whether a part is the cost model's or the trajectory's. [`film-step-model.py`](../../scripts/ci/film-step-model.py)
reads `--retail-steps` films instead: the engine runs every pass on the recording's step and
still prices each pass under both pricings (`p_leaf`, `p_derived`, the raw push `p_raw` and
what priced it, `p_kind`), so the step law can be replayed over the engine's prices on the one
trajectory both sides ran. Only census-priced passes take the engine's price; a pass a clip's
polls load, an arm table or a state table prices, and a frame retail's ring clamped keep
retail's own entry. Only an entry of exactly `0x2BC` is the clamp's: one of `701..0x2CF` is a raw
frame cost and is scored, and those are the frames on the `0x2D1` rung. The same row holds the leaves' opt-in terms of that census whether or
not their toggles are up (`p_hud`, the HUD's packets; `p_builds`, the effect nodes' ring
builds in hblanks; `p_trail`, a weapon trail's sweep over its fitted unit), so one set of
`--retail-steps` films prices every combination of them. The
[grounded table](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)'s price of the
census rides beside them whichever pricing the push takes: `p_grounded` in hblanks,
`g_terms` its fifteen terms in cycles (`grounded_cost::GroundedTerms::columns`) and
`g_world` the world's counts behind them (the seated actors, party seats, live parts, HUD
packets and walker branches), with the census's own (`g_census`: the leaves' path cycles,
the groups, the draws' and decodes' cycles) in `units.csv`. Paired with the retail
interpreter's parts of the same frame (`retail-exec battle-cost --mode parts` on the
film's library state, or on a state `LEGAIA_RAM_AT` writes inside it), each term is held
against retail's own routine.

```bash
scripts/ci/film-step-model.py captures/films-rs/arts captures/films-rs/strike captures/films-rs/enemy
scripts/ci/film-step-model.py captures/films-rs/enemy --edges   # each pass off retail's step, by its knife edge
scripts/ci/film-step-model.py captures/films/enemy --plain      # a plain run, frame by frame
```

Three pairing facts the tool holds to. A push row (where `pushes` changes) is the push of the
pass that opened on the push row before it: the scene host closes a pass at the head of the next
tick ([the census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census)). The step on the push row
(`cam.csv`) is already the next pass's, the one the push decided, so a pass's own step is the one
on the row it opened on. And a pass pairs with the retail frame that ran its step and left its
state (a frame's last row): engine pass `arm + i` runs the track's frame `i`, `arm` the offset
where both keys meet. Matched on the step alone, a run of equal steps left the offset free and it
settled a pass off, so each frame's cost stood against the price of the pass before (the camera
pose the pair drew agreed on `.44` of pairs, against `.80` on both keys). That read the strike
set's Done band as a body the engine draws one pass too long: on `chitei2_gilium_strike` the pass
whose camera stands at TR z `4300` links five bodies on both sides (retail `635`, the engine
`647`) and the next, at `3838`, four on both (`497` and `504`), where the pairing a pass off set
retail's `497` against the engine's `647`. The same law replayed over retail's own entries
(`retail_ring`) reads retail's step on `.999` of the arts, strike and enemy passes: the ceiling
the pairing allows.

Scored with the raw entries over `0x2BC` in, the strike and arts sets (`87` films, `6135` passes)
read retail's step on `.988` of passes on the census line, `.989` on the derived pricing and
`.992` on the [grounded table](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)
(`p_grounded`): the line misses `40` strike and `27` arts passes, the grounded table `29` and
`13`, most of its misses frames retail ran over `0x2D0` that it prices a few hblanks under.
Scored with those entries left out, as the tool once did, the sets below read
higher. On those sets (`27756` passes) the census line reads retail's step on `.995` of passes and the
derived pricing on `.996`, the Seru set's census-priced passes `.995` on both. Of the line's
`116` passes off retail's step, retail's own deciding entry stands within `10` hblanks of the
edge on `60` and within `20` on `75`; of the derived pricing's `88`, on `41` and `52`. Two
PCSX-Redux recordings of the same arts films agree on `.9993` of steps and their frame costs on
`1.3` hblanks rms, so a frame within a few hblanks of an edge is the cost model's to read, but
only to the interpreter's precision (`4.6` hblanks rms with the interrupts,
[the derived pricing](../subsystems/battle-stage-camera/frame-cost-census.md#the-derived-pricing)). What the rest
miss by is larger. Zenoir's Fire Claw prices its first nineteen `0x2B` frames `15` to `22` over
retail's `495..510`, a level offset through the opening shot, and the step-`2` frames among them
read `3`; Caruban's Fire Breath carries the same offset over its `0x28..0x2B` opening (`+13` to
`+26`) and runs `15` to `58` under through the flame. Doomsday's Done band holds nine `0x51`
frames at `531..538` where the engine prices `484..493`, then both settle near `495`.

A plain run pairs by key instead, the `n`-th engine pass under an action state and arm with
retail's `n`-th frame under it, and the key is the state each side's **own pass left**. A
recording's row is sampled at the vblank, so a frame's first row holds the state from before its
SM ran: a `--cd-trace` recording places the SM's state store some `15` hblanks after the frame's
`VSync` return (`garmel_zeto_pre_call_wave__55`'s `0x0C` to `0x28`), behind the row. A frame is
therefore keyed on its last row. Keyed on its first, every engine pass paired with the retail frame
after it, so every step change read as a pass of disagreement and a clip's first loaded frame read
one pass late: on eight capture-band casts with `--cd-trace` recordings (Call Wave, Lapis Wave, Death
Game, Thunder Needle, Rogue Wind, Spore Gas, Neo Star Slash, Megaton Press) the module's
`CdlReadS` goes out `22` to `43` hblanks into the frame that runs the cueing arm, which the polls
load (`300` to `926` `GetlocL` / `GetStat` pairs), and the engine loads the same pass, the one its
cue is raised on.

Keyed that way, the first pass off retail's step on each of the enemy casts is an arm table's on
`41` films, a loaded frame's price on `27`, the census's on `19`, and `21` never part. The arm
tables' misses are of two kinds. A line-clamped arm runs `4` a few passes past retail's drop
(White Shield's arm 2 `54` passes against `50`, Mystic Shield's arm 5 `35` against `34`): the
engine's window holds the line's vsyncs (`500` against Call Wave's `497` from `CdlReadS` to
`Pause`) but its loaded frames run shorter than retail's, so more passes fit inside it (Megaton
Press `304` against `254`). And an arm that sits on the `0x2D1` edge splits by fight: Big Wave's
arm 8 costs `670..693` on Zeto's recording, step `3`, and the clamp on Slippery's, step `4` for
`39` frames; the census prices it near `900` on both, so neither a table step nor the census reads
it. No arm the recordings run off its table runs one step on every fight
that casts it: Scythe Wind's arm 5 runs `3` on Dohaty's and Tunnel B's Nova (`25` of `28`, `29`
of `32`) and `4` on Jou's (`20` of `34`), Cross Beam's arm 5 mostly `2` on Curry Devil's, `3` on
Verial's and `3` / `4` on Lucifer's, and the single-fight arms (Element Change's arm 1, Megaton
Press's arm 15, Void Accessories' arm 4) change step inside the arm. So no table entry moves. The battle frames do not carry the score's note-on bursts the field's do: on a
`--calc-clock` recording of Caruban's Fire Breath, `38` of `379` vsyncs key notes, and the `10`
frames whose work spans a vblank keying two to eight cost `-5` to `+20` hblanks against their
neighbours, `+1` on the mean, where the field term would add `5` to `18`.

So the census pricing is not where a plain film's step parts from retail's: a plain film reads
retail's step frame by frame on `.971` of the arts frames, `.991` of the strikes', `.942` of the
enemy casts' and `.983` of the Seru films', and those losses sit in what the census does not price (an arts shout's polled
frames, the capture band's and the summons' arm tables) and in the passes after one differing
step, which the sixteen-entry ring carries for sixteen frames and the trajectory carries after.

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

```bash
scripts/ci/cast-sequence.py --item 0x7A --target 8 --party-hp 900 --caster 1 \
    --state battle_jou_party_vahn_power_punch_open
scripts/ci/cast-sequence.py --spirit --state party_basic_attack_vs_gobu_gobu --caster 0 --target 0
```

The set is [`film-sets/item.txt`](../../scripts/ci/film-sets/item.txt). An item runs the band
`0x3C..0x40`, a Spirit turn `0x46..0x48`, and a flute (`0x98`, `0x99`) the summon band with
its own module. Three traps:

- **The target must be seated.** `--target` is retail's numbering; an item aimed
  at an empty party seat films the band with nobody in it. A Phoenix wants a fallen one:
  `battle_jou_puera_v3_strike` holds Noa and Gala down.
- **A healing item needs a wound.** `--party-hp` cuts the party so the readout has
  something to count up.
- **A flute's sparks are drawn from `rand()`.** The Spikefish's anger marks and rays can land
  elsewhere on each side: on the jou state arm 8 reads `.589` with camera, creature and
  cues all matching, and `.987` under `--rand-track`.

The harness seats two words the replay cannot know, both in `LEGAIA_DIAG_INFLIGHT_CATEGORY`:
the party's live AGL `+0x154` from the state (a Spirit turn the round before leaves `288` over a
base of `280`, and the AP bar is sized on it) and the camera variant the action seed rolled,
read off the recording's settled caster shot.

## A monster cast from any battle state

A monster's turn runs its AI pick `FUN_801E9FD4` inside `FUN_801DABA4`
(`jal 0x801E9FD4` at `0x801DAF48`, `a0 = ctx[+0x274] - 3`) and calls
`FUN_801DB124` straight after (`0x801DAF50`), in the same pass as the
category read, so no vsync hook can get between the pick and its use. With
`--monster-pick` the probe arms a breakpoint on `0x801DAF50`: the seat is
`ctx[+0x274]`, and the queue the pick has just written is final and unread
there. It writes `+0x1DE = 2`, `+0x1DF = spell`, `+0x1DD = target` - the same
two stores the AI's own cast arms make (`0x801EB7C0..0x801EB81C`), plus the
target - and tops the seat's MP up. The rest of the turn is retail's.

`--save-inject` then keeps the state one vsync later, the cast queued and
nothing else changed, for the save library. The states saved this way are
labelled `<fight>_pre_<spell>` in `scripts/scenarios.toml` and replay on
the fast core with a plain `--caster`:

| State | Cast |
|---|---|
| `koru_pre_blade_breath` / `koru_pre_thunder_needle` / `koru_pre_gigaton_press` | Koru's `0xA2` / `0xA3` / `0xA4` (PROT 0962), on `koru_strip_forced`'s synthetic formation |
| `gaza2_card_pre_neo_star_slash` | the Sim-Seru Gaza's `0xA6` (PROT 0960), party-wide target |
| `cort_evolved_card_pre_doomsday` | the evolved Cort's `0xB6` (PROT 0965), party-wide target |
| `gaza2_pre_neo_star_slash` / `cort_evolved_pre_doomsday` | the same two casts; **patched resident executable** |

The action in each is the probe's, not the AI's: a capture is a statement
about the cast, not about when the monster would have chosen it. A
`<scene>_<monster>_pre_<spell>` state from the
[harvest route](capture-coverage.md#filling-the-worklist) is the opposite: saved
at the action's `0x0A`, ahead of a pick the AI makes itself. Pass the seat the
fight gave the caster (the formation row's order, which `--filter`'s report names as
`seat=`). The probe writes the target the cast began on to `done.txt`
(`cast_target`), and the engine child lands a single-target cast there
(`,t<slot>` on `LEGAIA_BATTLE_MONSTER_CAST`): the victim's voice cue and every
victim shot follow it. The slot is the engine's, so a monster target (a self-cast:
Koru's Ultra Charge, whose pick stores `+0x1DD = 3`) is re-keyed as the caster is,
`party_count + seat - 3`. Left on the retail number it named no engine actor in
a one-member party, the cast fell back to the spell's own class, and the near-camera
ghost pass and the HUD read a party target: Vahn drew solid in front of Koru, with
his plate up, where retail ghosts him and shows Koru's alone.

A party cast's inject lands at the same `0x0A`, ahead of the turn picker, so a
`--target` naming a monster that died before the turn is redirected on both sides:
the picker calls `FUN_801DB124` at `0x801DAF14`, whose Magic arm re-rolls a living
seat (`rand() % monster_count + 3` until one lives), and the engine's film seed runs
the same kernel (`World::dispatch_inflight_seed`, gated on `seed_mp_unpaid` so a
mid-cast still's seed keeps its byte). Barra on `battle_tower_swordie_strike`
(`--target 3`, seat 3 dead from the strike) shows it: retail's `cast_target` is `4`,
and the cues are seat 4's death clip (`0x2DB`, three `0x14`, `0x0D` over arms `0xE`
and `0xF`). Left on the corpse, the engine's creature dropped nobody and the film read
cue `.286` and image `.789`; redirected, cue `1.000` and image `.860`. The full party in
frame has nothing to do with it: the same cast on `battle_kor_spoon_strike`, whose
target lives, always read `1.000`.

A cast with a pad-driven hold needs `LEGAIA_PARK` past it: Fatal Decision's arm 6
holds about `1200` vsyncs on an undecided party victim, which the default bound
reads as a park.

A saved state keeps the executable its source state held. The first Gaza 2
and evolved-Cort states were made on patched discs (`battle_gaza2_prompt`,
`cort_evolved_battle_first_menu`), so the two casts saved from them carry
the same `resident_patch`; the driver refuses a `resident_patch` state
unless given `--allow-patched`. The `*_card_*` states are their retail
replacements: a cold boot of a staged image, a memory-card CONTINUE
(`playthrough-ladder-pro00-14` block 11 for Sol Tower, `playthrough-endgame-7saves`
block 6 for Bio Castle), the player set beside each fight's walk-on band
and walked onto it, and the fight's own scripted entry (`korb3` P2[2]'s
`3E FF 0F`, `jouine`'s arrival record). `gaza2_card_first_menu` and
`cort_evolved_card_first_menu` stand at the first command input; the
evolved Cort's arrival holds the flow on `0x0C` for about 3200 vsyncs
([battle-command-flow.md](../subsystems/battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton)),
so a probe run from the fight's opening needs `LEGAIA_PRESS_UNTIL` past it.

### What a harvested state needs passed

A `<scene>_<monster>_pre_<spell>` state replays the AI's pick, but the probe's
`--target` store into `+0x1DD` is the one the cast begins on (`cast_target` in
`done.txt` follows it, whatever seat the pick chose). So:

- Pass the seat the corpus's `*_mid_cast` state of the same cast holds, and for a
  group spell `--target 8`: the [spell table](../formats/spell-table.md#target-shape-2)
  reads `0x64` for all opponents, `0x44` for one. A `--target 0` on Multi Cutter
  records retail hitting Vahn alone against the engine's sweep and reads `.533` for
  `.813`; a `--target 8` on Astral Wave (`0x44`) records retail sweeping the party
  against the engine's single hit.
- The harvester plays Spirit, so a state saved in those rounds holds every party seat
  at `+0x1DE == 4`. Both per-move wrappers double the defender roll on it and the
  finisher halves the hit, so an engine child standing the party out of the stance
  takes about twice retail's damage: the Rogue casts read `1591` against `751` on Vahn.
  The driver stands the probe's `guard=` seats (the state's stance for an older
  recording, read with `pcsxr-state`, which the driver's build step builds; it warns when
  the state cannot be read rather than standing no seat); `--guard` overrides it. A `--monster-pick` run several rounds on from a
  `*_strike` state has tapped Attack since: its `guard=` reads the stance at the cast,
  and a recording without the field stands no seat.
- A monster-pick run from a `*_strike` state wants `LEGAIA_PRESS_UNTIL=7000` and
  `--frames 12000`: the default window ends at the next round's command input. Some
  still inject nothing in that span (`inject=-1`). `--physical --retail-only` from the
  corpus's `*_mid_cast` state then records the cast from its instant, and
  `--spell .. --engine-only` runs the engine side, which pairs by arm.

A `--physical` recording runs on past the cast into the next action, and its `done.txt`
names that action's caster and target, which the engine half then reads. Patch the
recording's `caster=` and `cast_target=` to the state's own seat and cut its `sfx.csv` and
`meta.csv` at the cast's Done band before scoring, or the engine dispatches another cast.

### The target has to be the engine's

The engine half dispatches the monster's cast with the target class its
spell table gives (`World::pick_monster_action`): a party-wide spell aims
at `+0x1DD = 8`. The battle HUD keys on that byte: a party-wide action
keeps the three party panels up through the cast
([battle-hud.md](../subsystems/battle-hud.md)), a single target shows one
plate. A capture injected with `--target 0` for a party-wide spell records
retail's one-plate HUD against the engine's three panels in every frame:
Neo Star Slash scores `0.566` that way and `0.789` with `--target 8`,
Doomsday `0.567` and `0.770`, with the same engine. Inject the target the
monster's own pick would write.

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
([cast-module.md](../subsystems/cast-module/notes-summon-holds.md#the-side-band-poll-arm)), so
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
([`battle_cd_drive::capture_seek_vsyncs`](../subsystems/audio/pcm-drive.md#the-capture-bands-seek)),
the law the summon band's seeks take: `33` vsyncs for Glare's `XA23`, `32` for Evil Seru
Magic's `XA22`. A capture child (a film, the retail comparison's image child, the real-PCM cast channel's) keeps
PCSX-Redux's `4` (`CastFxState::capture_seek_recorded`), the hold the films' recordings measure and
the corpus's seeds stand on.

## The Seru-absorb puff

The anim node tick's absorb arm (`FUN_80047430` `0x80047B5C..0x80047BC0`)
needs a kill that stages a Seru, and no library strike state holds one: every
party there already knows its targets' Seru. A harvest run made one
(`autorun_battle_harvest.lua` from `rikuroa_field_card_walk`, a synthetic
formation of monster `26` over row 0 through `LEGAIA_WANT_FORCE`, monster HP
cut to `1`, Vahn's `343` chain, `LEGAIA_PARTY_KEY_BATTLE` so each fight keeps
its own strike state, and `LEGAIA_ABSORB_LOG`, which logs the arm's effect
spawn and cue). Vahn knows spells `0x81` and `0x83` only and monster `26`
carries Seru `2`, so a roll can land; the third fight's does. Retail puffs on the fallen monster twice, as its death entry ends on
idle in state `0x20` and again sixty vsyncs later in the Done band, and sounds
`0x1B` (ring id `0x01A`) once.

A `--physical` film from that fight's strike state put the port's cue sixty ticks early: the port
tested the action channel, which a dead monster's reaction leaves on `0`, so
it puffed when the knockdown ended. Reading the reaction channel's entry first,
as `+0x1D9` holds it, moves the cue onto retail's tick (cue score `.857` to
`.952`, image `.829` to `.830`). The one cue left was a `0x007` the engine
sounded on Vahn's third strike against the dead monster, which retail leaves
silent: that strike's power byte limb-misses the monster's class, and retail's
kernel tests the miss on the seat `+0x1DD` names whether it lives or not, so the
skip strobe steps the cue cursor over the impact cue. The port found no living
target and returned before the miss ([the limb miss](../subsystems/battle-formulas.md#the-limb-vs-height-miss));
with the miss tested on the fallen seat the film reads cue `1.000` and image
`.997`. The state is `battle_rikuroa_party_vahn_seru_absorb_strike`, its film
`rikuroa_vahn_seru_absorb` in the arts set, its recording under
`captures/film-retail/`.

Run on past the end of the action (`--tail 700`), the same film showed the
fallen monster's body gone and the close-up begun sixty vsyncs early. The
death arm restages the get-up on a monster whose Seru is staged, and the
defeat fade's lane gate (`FUN_80050120` arm 2) holds while `+0x1D9` reads it,
neither idle nor the knockdown: retail's monster rises lit, glows through the
get-up, and fades once the get-up ends on idle, so the Done band's case-8
framing holds the wide shot through `0x51` and its close-up runs in `0x52`.
The port fed the gate the action channel's `0` and faded the body under the
get-up. With the reaction channel's entry fed in, and the rand stream seated
on retail's at `0x5A` (`--rand-at 0x5A:0`; the win pose is a `rand()` pick),
the film reads `.814` to `.916`: state `0x51` `.461` to `.980`, `0x52` `.791`
to `.994`, `0x5A` `.797` to `.825`. The lit body also ticks a second natural
end in the Done band, as retail's log has it.

## The battle-end films

A film stops `--tail` vsyncs past its Done band, and the results sequencer
`FUN_8004E568` takes the frame from there for five to twelve seconds: the load
hold, the win pose under the result windows, the exit fade, the way back to the
field. `--battle-end <vsyncs>` runs both recorders through all of it and that
many vsyncs of the field.

From the end signal `DAT_8007BD71 = 0xFE` the action state is stale, so both
sides write a battle-end state in the `st7` column instead, and each becomes a
segment of the report with its own length on either side and its own image mean:

| `st7` | Name | Retail | Engine |
|---|---|---|---|
| `0xE0` | stream hold | the request `ctx[+0x26B]` up | `VictorySequence::side_band_request_up` |
| `0xE1` | load hold | `ctx[+0x6CE] == 0`, request down | the rest of `VictoryPhase::Loading` |
| `0xE2` | results hold | `ctx[+0x6CE] == 1` | `VictoryPhase::Results` |
| `0xE3` | exit fade | `ctx[+0x6CE] >= 2` | `VictoryPhase::Exit` |
| `0xE4` | escape exit | the signal up in state `0x67` | an `Escaped` sequence |
| `0xE8` | return load | game mode neither `0x15` nor `3` | out of the battle, the field init hold running (a party wipe's: the hold to the title) |
| `0xE9` | field | game mode `3` | `SceneMode::Field` / `WorldMap` with the hold spent |
| `0xEA` | title | game mode `0x17` with the title tick's wash draining or its menu live (`0x801F0204`, `_DAT_8007BAB4`) | the front end's title up |

A `--cd-trace` end film keeps its `cd.csv` through the return's loads: the
read commands and each sector's data-ready interrupt name every read of the
field init, which is what the return's hold is built from
([the return's reads](../subsystems/cutscene.md)). The breakpoints leave its
mode lengths where a plain recording has them.

`end.csv` on each side holds a row a vsync from the Done band: the state, the
game mode, the cause word `_DAT_8007BD2C`, the phase halfword, the results hold
`gp+0xA54`, the pose `gp+0xA4C`, the pose seat's HP and status, the round
counter `ctx[+0x28A]`, the teardown bytes `ctx[+0xB]` / `ctx[+0xC]`, the frame
step, the `rand()` word and the BGM id. The acting-seat column holds the seat
of the signal's vsync, since the win arm re-points `ctx[+0x13]` at the pose seat.

Two harness seats keep the pose comparable. The win pose's tier ages by the
round counter (`0x8004E7EC..0x8004E824`), and a replay reaches its gate in its
own first round whatever round the state was saved in: the child stands the
recording's counter on the fight at the Done band
(`LEGAIA_DIAG_CAST_SEQ_END_ROUND`). The pose is two draws of the `rand()`
stream, so the child also stands retail's word of the signal's vsync on the
stream on the tick after its own signal (`LEGAIA_DIAG_CAST_SEQ_END_RAND`;
`--no-end-rand` leaves the replay's). Without the first,
`battle_garmel_party_vahn_tornado_flame_open`'s kill (round `3`, tier `1`) posed
`0x12` on retail and `0x14` on a round-`0` replay, and its results hold read
`.676` for `.924`.

[`battle-end-films.py`](../../scripts/ci/battle-end-films.py) runs the committed
set, [`film-sets/battle-end.txt`](../../scripts/ci/film-sets/battle-end.txt),
and prints one table: a row a film and a battle-end state with both lengths, the
image mean, the mean yaw and `TR` distance between the paired cameras, whether
the two `rand()` words agree where the state opens, and on the results row the
pose each side staged and every cue rung from the signal on as its vsyncs past
the results frame (`80 +0/+0` is the level-up jingle on the results frame on
both sides). The set:

| Film | What it ends on |
|---|---|
| `gimard_solo` | Vahn alone, a strike's real kill in a scripted fight |
| `rikuroa_absorb` | Vahn alone, the kill that absorbs a Seru |
| `gobu_s81_kill` | Vahn alone, a kill by a summon |
| `garmel_vahn_tornado_flame_kill`, `garmel_levelup_vahn` | three members, Vahn finishing; the second levels him on the results frame |
| `jou_gala_ironhead_kill`, `ropeway_noa_javelin_kill` | three members, Gala and Noa finishing |
| `gaza2_s81_kill` | the Gaza 2 fight, a summon's kill and the cutscene behind it |
| `map01_gobu_wipe` | Vahn alone, downed by a monster's strike: the loss window and the game over |
| `rugi_flee` | three members, a granted flee |
| `gimard_solo_mash`, `gimard_solo_held` | `gimard_solo` with Cross tapped every twenty vsyncs, and held |

No PCSX-Redux battle state in the library holds a party of two, so that case
is not filmed.

What the set reads (PCSX-Redux, lengths in vsyncs):

| State | Retail | Engine | Image |
|---|---|---|---|
| stream hold | `28` at two vsyncs a pass, `30` at three | the same | `.83` to `1.000` |
| load hold | `52` to `54`, `54` and `57` at three | the same, film for film | `.83` to `1.000` |
| results hold | `255` to `257` (`267` on the wipe) | the same on every win (`268` on the wipe) | `.917` to `1.000` |
| exit fade | `65` / `66` | `66` | `.860` to `1.000` |
| escape exit | `195` | `195` | `.919` |
| return load | `281` to `429` (`442` to the wipe's title) | within `3` on every scene, `0` or `1` on all but `gaza2` (`2`) and `rugi` (`3`) | black |
| title | - | - | `1.000` |
| field | - | - | `.905` to `.999`, lower where the child's scene is not the state's |

The film's lengths are the instrument's finding on three laws
([round loop](../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)):
the pose pick's pass, a flee's wait on the teardown read, and the results
windows taking no input. The mash and held films read `gimard_solo`'s lengths
state for state on both sides.

Limits. The results hold runs on the frame cost ring: the pass that commits the win pose
decodes its `"ME"` stream past the step-`4` edge, and the port prices it at the reader's own cycles
and the sequencer's work on that pass ([the commit pass](../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)).
The return load's decode follows the scene's main entry, and each pack's settle follows its
walk: the pack walk `FUN_8002541C` dispatches the pack's chunks after its read for `1.3` vsyncs
on `town0b`'s texture list, `5.0` on `rikuroa`'s eight-chunk bundle and `7.2` on `ropeway`'s
mesh pack, and the next read goes out half a vsync behind the walk. The port prices the walk
off the pack's chunks: a body copied byte by byte at `14` cycles a byte (`FUN_8001A8B0`'s
six-instruction loop), a TIM's upload at `2`, fitted on `town0b`
(`mode_entry_init::battle_return_pack_walk_cycles`). The load hold's three waits follow the drive and the clip read; on
PCSX-Redux the engine prices the clip's read off its sector count
([the load is the drive's](../subsystems/battle-round-loop.md)), which is what
puts every film's load hold on retail's length. The field rows compare
the engine child's scene with the state's: the child loads the scene fresh, so
a scene variant a story flag picks (`rugi`'s floor), the player's facing and a
cutscene's camera can be the child's own. The wipe film's first strike is
blocked on retail (`blocks.csv` of a `--hit-trace` recording: `173` against
`208`), and the replay blocks it too once the gate stands the state's
[approach terms](#the-approach-terms-on-a-physical-film). The wipe's results
hold reads a vsync over retail's: the shout clip's stop watch ends its heavy
frames a vsync early. A film
that starts on a granted flee (`--run-away`) has no strike to pair its cues on,
and its cue score is not meaningful.

### The battle-end ratchet

The set is held to
[`battle-end-baseline.json`](../../scripts/ci/battle-end-baseline.json), and the
[full gate](build-and-test-speed.md#the-full-gate) runs it as `battle-end-films`:

```bash
scripts/ci/battle-end-films.py --gate --out target/battle-end   # engine side against the cached recordings, then the check
scripts/ci/battle-end-films.py --out <dir> --check              # a filmed directory against the baseline
scripts/ci/battle-end-films.py --out <dir> --propose /tmp/be.json
scripts/ci/battle-end-films.py --self-test
```

`--gate` names each film's recording under
`captures/film-retail/_w69-battle-end/<film>/retail` (`--cache` names another
directory), films the engine side only and checks the result; it prints
`[skip]` when none of the recordings is on the machine and fails when only some
are. A film's row is its cue score, matched cues and image mean; a battle-end
state's row is whether the engine reached it, the gap `|engine ticks - retail
vsyncs|`, whether the two `rand()` words agree where it opens, and its image
mean. A state a film enters twice (the wipe's end gate on either side of the
loss window) keeps a row an entry, the second keyed `_2`. A state counts from
the Done band, where both sides' `end.csv` starts: a state keeps as many rows
as the longer of the two logs enters it, counted back from the film's end.
`gobu_s81_kill`'s capture commits a strike, so its recording plays that round
out (`0x51`, the `0x5A` round-end gate, `0x0A`) before the summon's `0x28`,
which the engine side opens on; that gate is not a battle end. The lengths, the
reach and the `rand()` word are the same from run to run and move only when a
law does, so a fall fails outright; the image means are also the same from run
to run but move a little with any engine change, so they fail only past a
`0.002` fall.

The check owes every film of the set. A film with no report, a baselined state
it never reaches, or a report scored against another recording than the
baseline's (a digest of the retail `end.csv`) fails rather than passing on an
empty measurement. `--propose` writes a candidate, each row at the better of
baseline and measurement, and `--bless` writes the same into the committed
file; a lower value needs a
[`baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml) entry
([ratchet integrity](ratchet-integrity.md)). A granted flee's film
(`--run-away`) holds no cue row: no cue rings between the grant and the field
on either side, so its log holds only retail's round ahead of the grant and
each side's own field steps (`rugi_flee` read `0/13`), and `--propose` drops
the row.

## Puera's yellow ease

The `s94` film (Puera's Dream Illusion from `party_basic_attack_vs_gobu_gobu`)
reads `.972` with cues `1.000`. Its worst arm is `12`, the white flash Puera
sinks into, at `.721`; with the arm-11 pass's yellow tint taken out the arm
reads `.712`, so the ease is retail's, and the creature's mean colour tracks
retail's through arms 11 and 12 within a few levels.

## See also

- [Retail comparison corpus](retail-compare.md) - the per-state breadth sibling and its image metric
- [cast-module.md](../subsystems/cast-module.md) - the slot-B module phase machine the key follows
- [PCSX-Redux automation](pcsx-redux-automation.md) - the probe runner and its traps
