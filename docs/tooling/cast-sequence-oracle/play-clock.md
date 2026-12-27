# Cast-sequence oracle: the player's timing

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how the battle pacing a player gets
is measured, and what it reads.

The other films pair PCSX-Redux recordings with the port on PCSX-Redux's timing. A play session
runs on [a console's](../../subsystems/battle-stage-camera/frame-cost-console.md#what-a-play-session-prices-on),
so those films do not test it. `scripts/ci/play-clock-films.py` holds the port to Mednafen, the
nearest machine that can be recorded.

## Running it

```bash
scripts/mednafen/frame-cost-film.py zora_glare_petrify_pre --frames 560 --out DIR/zora_glare_petrify_pre.csv
scripts/ci/play-clock-films.py --retail DIR --out WORK                    # console timing, the default
scripts/ci/play-clock-films.py --retail DIR --out WORK --timing mednafen
scripts/ci/play-clock-films.py --retail DIR --out WORK --on-steps         # the port on the recording's steps
scripts/ci/play-clock-films.py --retail DIR --arm-costs                   # a summon arm's cost on a console
scripts/ci/play-clock-films.py --retail DIR --arm-rows                    # the arms as cost-tail rows
```

The recorder steps a library state a vsync at a time and logs the frame step, the frame-cost words,
the camera, the cue ring and the `rand()` word. `--past-done N` stops it `N` rows into the Done band,
and `--no-gpu-model` leaves out the modelled draw-time columns, which take most of a row; `--ram-out` also keeps each frame's RAM, which
[the retail interpreter](../retail-frame-cost.md#a-mednafen-frame-in-the-interpreter) can price. The
engine side is `audio-pcm.py`'s cast child with the still's frame-step pins taken off, its score
seated on the state's bar. It is a report and not a gate, and it skips with no recordings.

## Reading it

Both sides are put on the vsync the state leaves the one it opens on, and paired by action state
(a module's band by its arms).

The replay reaches the state on its own lead-in, so the gate stands three things on the state's:

- The frame step of the frame it stands in (`LEGAIA_DIAG_GATE_FRAME_STEP`). A gate frame a vsync too
  long puts one pass fewer ahead of the action's seed pass. The `rand()` stream is then a draw
  behind where the action shot is rolled, and the fight plays under another camera.
- The live camera, for a state that waits in `0x0A`.
- The summon close-up, once. A still holds its gate's accumulator for as long as the gate is met,
  which is the whole of `0x33`, so the close-up stood still there and the flash opened about a dozen
  passes behind the recording's.

A pass costs what its view links, so under the wrong view a price cannot be held to the recording's.

- `--timing console` is what a player gets. Mednafen's polls take `.21` of a voiced frame where a
  console's take about `.11`, and Mednafen waits on its GPU, which the play hosts do not price. A gap
  on a voiced frame is therefore not an error by itself.
- `--timing mednafen` puts both of those on Mednafen's side, so it tests the prices themselves.
- `--on-steps` takes the pacing out: each pass holds retail's pose, and its price stands against the
  recording's. On it the party and string films read `.93` to `1.000` of steps with the camera within
  `3` of retail's at the median, so what is left on the other two is the price of a frame.

## Scores

Share of vsyncs on the recording's step on console timing, on the default price and on the
[console table alone](../../subsystems/battle-stage-camera/frame-cost-console.md#pricing-on-the-console-table-alone),
then the default on Mednafen timing, the cues' median offset and the camera's median yaw error
(4096ths) on console timing. Grade `capture`, on an emulator and not on hardware. The two `overworld_*` films
run on the randomizer disc their menu state was saved on, whose arts table is shuffled.

| Film | Class | Console | Table alone | Mednafen | Cues | Yaw |
|---|---|---:|---:|---:|---:|---:|
| `party_battle_noa_string_pre` | party strike | `.760` | `.825` | `.771` | `+1` | `5` |
| `party_battle_vahn_string_pre` | party strike, battle end | `.875` | `.875` | `.811` | `0` | `3` |
| `party_battle_vahn_hyper_elbow_pre` | art, voiced | `.636` | `.614` | `.818` | `+4` | `265` |
| `evil_medallion_rage_battle` | five-strike string | `.927` | `.942` | `.927` | `-1` | `11` |
| `player_steal_skeleton_pre` | string, voiced | `.719` | `.719` | `1.000` | `0` | `5` |
| `party_battle_vahn_healing_leaf_pre` | item, voiced | `.058` | `.368` | `.987` | - | `40` |
| `zora_glare_petrify_pre` | enemy cast, voiced | `.991` | `.978` | `.991` | `-1` | `0` |
| `theeder_summon_mid_cast` | Seru summon | `.915` | `.915` | `.915` | `0` | `0` |
| `nighto_summon_mid_cast` | Seru summon | `.927` | `.927` | `.931` | - | `0` |
| `party_battle_gobu_gobu_strike_pre` | enemy strike, full party | `1.000` | `1.000` | `.810` | `0` | `21` |
| `tetsu_spar_tetsu_attack_pre` | enemy strike, lone member | `.990` | `.990` | `.990` | `+2` | `0` |
| `tetsu_spar_vahn_string_pre` | string, then Tetsu's | `.993` | `.993` | `.993` | `+1` | `0` |
| `overworld_vahn_string_pre` | string, lone member | `1.000` | `1.000` | `1.000` | `0` | `0` |
| `party_battle_gala_string_pre` | party strike | `.729` | `.729` | `.463` | `0` | `1` |
| `overworld_gobu_gobu_strike_pre` | enemy strike, then Vahn's | `.969` | `.969` | `.969` | `+8` | `0` |
| `noa_levelup_fight_pre` | battle end with a level-up | `.751` | `.480` | `.751` | `+2.5` | `7` |
| `party_battle_noa_spirit_pre` | Spirit, voiced | `.308` | `.337` | `.935` | - | `4` |
| `battle_gimard_tail_fire_a` | enemy cast | `.974` | `.974` | `.974` | - | `0` |
| `gizam_summon_mid_cast` | Seru summon | `.962` | `.962` | `.962` | - | `0` |
| `orb_summon_mid_cast` | Seru summon | `.964` | `.964` | `.964` | - | `0` |
| `swordie_summon_mid_cast` | Seru summon | `.619` | `.619` | `.693` | - | `0` |
| `vera_summon_mid_cast` | Seru summon | `.968` | `.905` | `.971` | - | `0` |
| `viguro_summon_mid_cast` | Seru summon | `.956` | `.956` | `.499` | - | `0` |
| `zenoir_summon_mid_cast` | Seru summon | `.902` | `.898` | `.966` | - | `0` |

`noa_levelup_fight_pre` opens inside a Done band on another `rand()` word than the recording, so its
hits are its own and its score moves with any change of a pass count. Gala's string rolls retail's
hits; it loses its steps in the return `0x20`, which runs step `3` on retail (`527` hblanks a pass)
and falls to `2` on the port (`478`).

The battle's opening (`v0_1_battle_start_tetsu`) and running away have no action state to pair on, so
the tool does not score them.

### Casts on their arms' cost rows

The share of vsyncs on the recording's step for each cast whose arms take [cost
rows](#rows-of-an-arms-cost), with one step an arm and with the rows. The rows are read off the same
recordings, so the table shows how well they reproduce a recording. It says nothing of another fight
or party, and no second recording of a cast holds it to that.

| Film | Console, one step | Console, rows | Mednafen, one step | Mednafen, rows |
|---|---:|---:|---:|---:|
| `aluru_summon_mid_cast` | `.664` | `.849` | `.664` | `.889` |
| `barra_summon_mid_cast` | `.671` | `.937` | `.671` | `.921` |
| `cort_guilty_cross_mid_cast` | `.714` | `.831` | `.945` | `.906` |
| `cort_mystic_circle_mid_cast` | `.833` | `.363` | `.846` | `.895` |
| `cort_mystic_shield_mid_cast` | `.858` | `.481` | `.858` | `.930` |
| `freed_summon_mid_cast` | `.663` | `.853` | `.663` | `.890` |
| `gilium_summon_mid_cast` | `.710` | `.863` | `.710` | `.858` |
| `gizam_summon_mid_cast` | `.965` | `.962` | `.965` | `.962` |
| `gola_gola_summon_mid_cast` | `.418` | `.687` | `.418` | `.644` |
| `horn_summon_mid_cast` | `.465` | `.977` | `.465` | `.982` |
| `iota_summon_mid_cast` | `.732` | `.946` | `.732` | `.908` |
| `jedo_summon_mid_cast` | `.753` | `.834` | `.753` | `.908` |
| `juggernaut_summon_mid_cast` | `.774` | `.895` | `.774` | `.962` |
| `mule_summon_mid_cast` | `.576` | `.688` | `.576` | `.834` |
| `mushura_summon_mid_cast` | `.651` | `.621` | `.651` | `.905` |
| `nova_summon_mid_cast` | `.618` | `.892` | `.618` | `.970` |
| `orb_summon_mid_cast` | `.952` | `.964` | `.952` | `.964` |
| `palma_summon_mid_cast` | `.628` | `.826` | `.628` | `.755` |
| `puera_summon_mid_cast` | `.648` | `.774` | `.648` | `.746` |
| `slippery_summon_mid_cast` | `.852` | `.862` | `.852` | `.908` |
| `swordie_summon_mid_cast` | `.599` | `.619` | `.695` | `.471` |
| `vera_summon_mid_cast` | `.922` | `.905` | `.922` | `.905` |
| `zenoir_summon_mid_cast` | `.856` | `.898` | `.875` | `.868` |
| `zeto_big_wave_mid_cast` | `.749` | `.610` | `.749` | `.975` |
| `zeto_call_wave_mid_cast` | `.788` | `.840` | `.788` | `.854` |
| Mean | `.722` | `.799` | `.737` | `.872` |

The recordings hold Mednafen's steps, so the console columns also carry the difference between the
two machines. Mystic Circle's arm `4`, Big Wave's arms `7` and `8` and Mushura's arms `4` and `5`
stand on a threshold. A console's smaller poll share puts many of their passes under it, and their
console score falls while their Mednafen score holds or rises. No recording from hardware settles which step a console runs.

On Mednafen timing a summon no longer takes these rows by default. Its band runs on [its own frames'
cost](../../subsystems/battle-stage-camera/arm-step-table.md#a-summon-on-its-own-cost), which holds the
polls once and gives a frame's length and its step from one price. The rows had counted them twice:
they were read off frames that already held the polls, and an arm's own work, stretched by the polls,
stood under them as a floor. The table above keeps the rows' scores as they were with that floor.

| Mednafen timing | Rows | Own frames' cost |
|---|---:|---:|
| Mean over the `23` summons | `.878` | `.893` |
| Mean over all `45` recordings | `.886` | `.894` |
| Gola Gola, length on the port for `1369` | `1363` | `1368` |
| Zenoir | `.830` | `.966` |
| Palma | `.791` | `.904` |
| Puera | `.794` | `.810` |
| Swordie | `.786` | `.693` |

The console column keeps the rows ([why](../../subsystems/battle-stage-camera/arm-step-table.md#a-summon-on-its-own-cost)).

Most of the console column's low scores are the two machines and not the port. Healing Leaf reads
`.987` on Mednafen timing and `.058` on a console's, Spirit `.935` and `.308`, Big Wave `.975` and
`.372`, Mystic Circle `.895` and `.462`. The same frames run through both columns, and only the share
of the CPU the CD polls take differs.

The two "one step" columns were measured before the present frame prices, and
`player_steal_skeleton_pre` in the table above has not been measured since.

### Length of the wait ahead of an action

State `0x0A` waits on the CD drive, and its passes draw from `rand()`. A wait one pass out therefore
changes the hits that follow. Gala's string rolled `20` damage where retail rolled `37`, so its target
flinched where retail's was knocked down, and the return `0x20` ran `48` vsyncs against `138`.

- **A state saved inside `0x0A`** hands the port what is left of its seek. The replay's gate opens a
  fresh frame, so the seat holds the passes retail waits and not the vsyncs (`pre_action_wait` in
  `audio-pcm.py`).
- **A later action's wait** is the port's own seek, whose start and length follow the
  recordings ([seek ahead of the
  string](../../subsystems/audio/pcm-drive-late.md#seek-ahead-of-the-string)).

### What sets a string's pace

One pass decides a full party's string: the one that seeds it. Its entry stands in the ring for
sixteen passes, and it holds the queue builder, the plaques and, past `508` hblanks, a second
vertical blank.

- Vahn's costs Mednafen `535`. Priced `500`, without the seed arm's own work, his string ran six
  vsyncs early to its end. Priced with it, `530`.
- Noa's costs Mednafen `507`, a hblank short of the second blank. The fitted price reads `546`,
  because it stands `17` hblanks high on her approach, and holds step `3` for the sixteen passes. The
  console table reads `508`.

### Reading a recording's passes

The frame counter and the step byte change ahead of the frame end's wait and not behind it, so a
recorded pass appears to open up to a vsync early. A pass on step `2` behind one on step `3` then
reads three vsyncs and its neighbour two. The wait itself is the step's
([frame step](../../subsystems/battle-stage-camera/frame-step.md)). On the recording's own steps the
two strings therefore score `.983` and `.976` and not `1.000`.

### Cost of a summon's arms

`--arm-costs` prints what each arm of a recorded summon costs on a console: the pass's CPU word less
its blanks, with Mednafen's polls taken off and a console's put on, or the GPU's wait where the
recording's entry stands on it.

### Rows of an arm's cost

`--arm-rows` prints a recorded cast's arms as `(module, arm, pass, step)` rows for the [cost
tails](../../subsystems/battle-stage-camera/arm-step-table.md#cost-tails-on-a-console), wherever they
part from the arm's one step. The ring holds an entry for sixteen frames, so a cheap frame behind an
expensive one cannot be seen in the step: such a stretch takes the step the ring shows. The recorder
pauses the emulator a moment after the state loads and misses the frames before that. The arm it
resumes in has no first pass to count from, so it gets a row only where one step holds it throughout,
and the score leaves it out.

### Hyper Elbow's strike shot

Hyper Elbow's camera error is one `rand()` draw. Both sides enter `0x1E` on the recording's draw `29`;
the port then runs `22` passes there where Mednafen runs `21`, because its ring reaches step `3` a pass
late, and the strike shot at `0x1F` is rolled off the next word. The approach before it stands on the
recording's pitch and yaw.

Most of a film's score is the gate, not the price. With the gate seated as above, the prices this
clock had before its [quiet-blank, pacer and sink
corrections](../../subsystems/battle-stage-camera/frame-cost-console.md#level-of-a-quiet-blank) score
within `.01` of the corrected ones on every film but two: Zora's Glare (`.345` and `.412` on its arm
table) and Noa's string on console timing (`.903`).

The strings' own-clock sound follows the pacing. `audio-pcm.py` reads Vahn's string at `.470` (cast)
and `.223` (core), whose cues key about six vsyncs early, and the Rage string at `.796` and `.986`. Those rows price the notes on [the
state's own bar](../../subsystems/battle-stage-camera/frame-cost-case-notes.md#the-scores-notes-on-the-rage-string),
and a few frames near a rung decide them. A still pinned to its capture's step
(`LEGAIA_BATTLE_PARTY_STEP=0`, Noa's string among them) runs that step in those rows whatever its
frames cost; `--own-step` drops the pin, and Noa's string then reads `.827` and `.867`.

Zora's Glare runs on [its own frames'
cost](../../subsystems/battle-stage-camera/frame-cost-console.md#capture-casts-on-their-own-frames). Its
arm table, read off PCSX-Redux, held arm 1 at step `2` where Mednafen runs `3`.
