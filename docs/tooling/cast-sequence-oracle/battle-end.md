# Cast-sequence oracle: the battle-end films

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): films that continue past the end
of a fight, the gate that checks them, and two case notes (the Seru-absorb puff and Puera's yellow
ease).

<a id="the-battle-end-films"></a>

## Filming the end of a battle

An ordinary film stops `--tail` vsyncs past its Done band. The results sequencer `FUN_8004E568`
then runs for five to twelve seconds: the load hold, the win pose under the result windows, the
exit fade and the return to the field. `--battle-end <vsyncs>` runs both recorders through all of
it and that many vsyncs of the field.

### Battle-end states

From the end signal `DAT_8007BD71 = 0xFE` the action state is stale, so both sides write a
battle-end state in the `st7` column instead. Each becomes a segment of the report with its own
length on either side and its own image mean:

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

### Files

A `--cd-trace` film keeps its `cd.csv` through the return's loads. The read commands and each
sector's data-ready interrupt name every read of the field init, from which the return's hold is
built ([the return's reads](../../subsystems/cutscene.md)). The breakpoints do not change the mode
lengths of a plain recording.

`end.csv` on each side has one row a vsync from the Done band: the state, the game mode, the cause
word `_DAT_8007BD2C`, the phase halfword, the results hold `gp+0xA54`, the pose `gp+0xA4C`, the
pose seat's HP and status, the round counter `ctx[+0x28A]`, the teardown bytes `ctx[+0xB]` /
`ctx[+0xC]`, the frame step, the `rand()` word and the BGM id. The acting-seat column holds the
seat of the signal's vsync, because the win arm points `ctx[+0x13]` at the pose seat.

### Win pose

The win pose depends on two things that the replay does not share with the state, so the harness
sets both:

- **The round counter.** The pose's tier ages by it (`0x8004E7EC..0x8004E824`), and a replay
  reaches its gate in its own first round. The child sets the recording's counter on the fight at
  the Done band (`LEGAIA_DIAG_CAST_SEQ_END_ROUND`). Without it,
  `battle_garmel_party_vahn_tornado_flame_open`'s kill (round `3`, tier `1`) poses `0x14` on a
  round-`0` replay where retail poses `0x12`.
- **The random stream.** The pose is two draws, so the child sets retail's word of the signal's
  vsync on the tick after its own signal (`LEGAIA_DIAG_CAST_SEQ_END_RAND`; `--no-end-rand` leaves
  the replay's).

## The film set

[`battle-end-films.py`](../../../scripts/ci/battle-end-films.py) runs the committed set,
[`film-sets/battle-end.txt`](../../../scripts/ci/film-sets/battle-end.txt), and prints one table
with a row for each film and battle-end state:

- both lengths, the image mean, and the mean yaw and `TR` distance between the paired cameras;
- whether the two `rand()` words agree where the state opens;
- on the results row, the pose each side staged and every cue played since the signal, as its
  vsyncs past the results frame (`80 +0/+0` is the level-up jingle on the results frame on both
  sides).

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

No PCSX-Redux battle state in the library has a party of two, so that case is not filmed.

### Results

Measured on PCSX-Redux, lengths in vsyncs:

| State | Retail | Engine | Image |
|---|---|---|---|
| end gate | `2`, `3` at three vsyncs a pass (`5` on the wipe) | the same | `.965` to `1.000` |
| stream hold | `28` at two vsyncs a pass, `30` at three | the same | `.968` to `1.000` |
| load hold | `52` to `54`, `54` and `57` at three | the same, film for film | `.966` to `1.000` |
| results hold | `255` to `257` (`267` on the wipe) | the same but on `gaza2` (`255` for `256`) and the wipe (`268`) | `.974` to `1.000` |
| exit fade | `65` / `66` | `66` | `.986` to `1.000` |
| escape exit | `195` | `194` | `.984` |
| return load | `281` to `429` (`442` to the wipe's title) | within `3` on every scene, `0` or `1` on all but `gaza2` (`2`) and `rugi` (`3`) | black |
| title | - | - | `1.000` |
| field | - | - | `.993` to `.999` |

These lengths led to three rules in the port ([round
loop](../../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)): the
pose pick's pass, a flee's wait on the teardown read, and the results windows taking no input. The
mash and held films have `gimard_solo`'s lengths state for state on both sides.

These are the lengths of a plain run, and `battle-end-baseline.json` holds plain runs only. A run on
retail's own frame steps (`--retail-steps`, as `film-strict.py` films the set) loses or gains the
steps' overrun frames, up to twelve vsyncs on `map01_gobu_wipe`, so checking one against that
baseline reports differences that are not faults.

### How the port gets each length

- **Results hold.** It runs on the frame-cost ring. The pass that commits the win pose decodes its
  `"ME"` stream past the step-`4` edge, and the port prices it at the reader's own cycles and the
  sequencer's work on that pass ([the commit
  pass](../../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)).
- **Load hold.** Its three waits follow the drive and the clip read. On PCSX-Redux the engine
  prices the clip's read off its sector count ([the load is the
  drive's](../../subsystems/battle-round-loop.md)), which gives every film retail's length.
- **Return load.** The decode follows the scene's main entry, and each pack's settle follows its
  walk. The pack walk `FUN_8002541C` dispatches the pack's chunks after its read for `1.3` vsyncs
  on `town0b`'s texture list, `5.0` on `rikuroa`'s eight-chunk bundle and `7.2` on `ropeway`'s
  mesh pack, and the next read starts half a vsync after the walk. The port prices the walk off
  the pack's chunks: a body copied byte by byte at `14` cycles a byte (`FUN_8001A8B0`'s
  six-instruction loop), a TIM's upload at `2`, fitted on `town0b`
  (`mode_entry_init::battle_return_pack_walk_cycles`).

### The first field frames

- **Frame step.** The first field frame runs on the battle's last step. The step byte `0x1F800393`
  has one writer, the pacer `FUN_80016B6C`, and the field init `FUN_801D6704` stores only the floor
  (`0x801D6990`). A `--retail-steps` film also paces the field frames after it on the recording's
  steps (`RetailStepTrack::field_vsync`), so the entry fade climbs as retail's does where its first
  frames run long: `stone` runs `4, 3, 4` before it settles at `3`.
- **Parked field.** The ambient parts stand on the words that the battle parked in VRAM: program,
  angles, sheet cells and pose blocks
  ([field ambient effects](../../subsystems/field-ambient-fx.md#rogues-tower-one-texture-two-looks)).
  The visible-tile window is the battle state's own scratchpad word
  (`LEGAIA_DIAG_RETURN_VIEW_WINDOW`), since the replay enters by the scene's door and passes none of
  the region records that set it.
- **Walk-region box.** `LEGAIA_DIAG_RETURN_REGION_BOX` holds the box `0x1F800384..87` the field
  had latched, for the same reason.
- **Title row.** After a party wipe the title opens on the row counter `0x8007B820` the session was
  started from, which nothing resets (`LEGAIA_DIAG_RETURN_TITLE_ROW`).
- **Party stats.** `LEGAIA_SEAT_PARTY_STATS` seats the stats of a member whose base ATK or INT an
  earlier spell or item of the fight changed.
- **Random stream.** The return tops up an encounter step counter below 487 with two draws
  ([the counter](../../subsystems/script-vm-menuctrl.md#encounter-step-counter-reroll-fun_801ddf48)).
  The harvested states hold `1`, which the script that forced their fights wrote, so the film seats
  the state's own word (`LEGAIA_DIAG_RETURN_STEP_COUNTER`). Without it every mist puff on
  `ropeway` stood a frame young.
- **Readout.** The HP readout comes up on the game frame that drains the pad hold
  ([load hold](../../subsystems/world-map/panel-actors.md)).

### Limits

- **Field rows** compare the engine child's scene with the state's. The child loads the scene
  fresh, so a scene variant that a story flag picks (`rugi`'s floor) and a cutscene's camera can
  differ. What retail's parked actor pool keeps is seated on the first field frame after the
  return, beside the ambient parts and streams: the placed objects' and placements' clip words,
  the armed morph lanes (`jou`'s sea), and the player's heading and clip
  (`retail_stashed_field`, `LEGAIA_DIAG_RETURN_FIELD_*`). A placement the replay's scene stands on
  another clip is bound to the parked one first and takes its cursor once the host has the bind:
  `korb3`'s sword (placement `0x22`) holds clip `43` from the cutscene ahead of the fight
  (`P2[2]`'s `A2 22 2B`), where a fresh scene leaves it on `42`, a hand's breadth off.
- **Camera columns past the battle.** Both sides write the same globals (pitch / yaw
  `0x8007B790/92`, the eye trio `0x800840B8..C0`), which hold the field camera once the battle is
  left; the engine's `cam.csv` takes them off the session's camera there. A field row's gap is
  the two field cameras': `0 / 0` on every film but `gaza2` (`1 / 42`, the cutscene's shot) and
  `rikuroa` (`0 / 1`). A return-load row is not held: the screen is black while retail's field
  init walks the globals through its reset values.
- **The wipe film.** Its first strike is blocked on retail (`blocks.csv` of a `--hit-trace`
  recording: `173` against `208`), so the gate must set the state's [approach
  terms](enemy-set.md#the-approach-terms-on-a-physical-film). Its results hold is one vsync longer
  than retail's, because the shout clip's stop watch ends its heavy frames a vsync early.
- **A film that starts on a granted flee** (`--run-away`) has no strike to pair its cues on, and
  its cue score has no meaning. Its replay plays the refused rolls before the grant on its own
  `rand()` stream, so the monsters' strikes there are the replay's. The child sets the party's
  bars to retail's at the grant (`bar_seeds::reseat_party_bars`), and the flee carries them to the
  field's HUD as retail's does (`rugi_flee`: `1380` / `1372` / `852` on both).
- **The runners of a granted flee** stand where the round before the grant left them: the flee
  staging halves and quarters each member's live seat and re-centres the group. In `rugi_flee`'s
  recording two monsters strike first and shove their targets (Vahn to `(742, -1068)`, Noa to
  `(2031, -672)`, Gala to `(-762, 36)`), and the replay's monsters strike on its own stream, so
  its runners start up to a pass of their walk off retail's and pass the lens on other frames
  (the run band read `.908`, its worst pair `.325`). A recording made with `LEGAIA_PAIRS_TRACE`
  holds every seat's live pair, and the child stands the party on its first run-band row at the
  grant (`LEGAIA_SEAT_FLEE_SEATS`). The monsters are seated the same way, body pair included,
  because the separation pass still pushes the runners round them after they leave the stage. A
  recording without `pairs.csv` seats nothing.
- **A granted flee on retail's words.** A `--run-away` line also takes `--retail-steps` and
  `--rand-force`; the tracks open at the recording's `cast` vsync, on the run band's first pass.
  Without them the runners' flee clips open on the replay's own `rand()` words, up to a clip
  phase off retail's. With them `rugi_flee`'s run and exit fade draw retail's pixels.
- **The field after a flee** runs the battle state's own ambient programs. The child puts the
  field parts that the battle parked in VRAM on the first field frame after the return ([Rogue's
  Tower](../../subsystems/field-ambient-fx.md#rogues-tower-one-texture-two-looks)), so
  `rugi_flee`'s field draws the rock hold that retail was saved in.

<a id="the-battle-end-ratchet"></a>

## Gate

The set is checked against
[`battle-end-baseline.json`](../../../scripts/ci/battle-end-baseline.json), and the [full
gate](../build-and-test-speed.md#the-full-gate) runs it as `battle-end-films`:

```bash
scripts/ci/battle-end-films.py --gate --out target/battle-end   # engine side against the cached recordings, then the check
scripts/ci/battle-end-films.py --out <dir> --check              # a filmed directory against the baseline
scripts/ci/battle-end-films.py --out <dir> --propose /tmp/be.json
scripts/ci/battle-end-films.py --self-test
```

`--gate` takes each film's recording from `captures/film-retail/_w69-battle-end/<film>/retail`
(`--cache` names another directory), films the engine side only and checks the result. It prints
`[skip]` when none of the recordings is on the machine and fails when only some are.

| Row | What it stores | Fails when |
|---|---|---|
| film | cue score, matched cues, image mean | a cue value falls, or the image mean falls by more than `0.002` |
| battle-end state | whether the engine reached it, the gap `\|engine ticks - retail vsyncs\|`, whether the two `rand()` words agree where it opens, image mean, the paired cameras' mean yaw and `TR` distance | the reach, length, word or a camera distance the baseline holds gets worse at all, or the image mean falls by more than `0.002` |

All values are the same from run to run, but the image means move a little with any engine change,
hence their margin.

A state that a film enters twice (the wipe's end gate on either side of the loss window) has one
row per entry, the second keyed `_2`. A state counts from the Done band, where both sides'
`end.csv` starts: it keeps as many rows as the longer of the two logs enters it, counted back from
the film's end. `gobu_s81_kill`'s capture commits a strike, so its recording plays that round out
(`0x51`, the `0x5A` round-end gate, `0x0A`) before the summon's `0x28`, on which the engine side
opens. That gate is not a battle end.

The check requires every film of the set. It fails on a film with no report, a baselined state
that the film never reaches, or a report scored against another recording than the baseline's (a
digest of the retail `end.csv`). `--propose` writes a candidate, each row at the better of
baseline and measurement, and `--bless` writes the same into the committed file. A lower value
needs a [`baseline-loosenings.toml`](../../../scripts/ci/baseline-loosenings.toml) entry ([ratchet
integrity](../ratchet-integrity.md)).

A granted flee's film (`--run-away`) has no cue row, and `--propose` drops it. No cue plays
between the grant and the field on either side, so its log holds only retail's round before the
grant and each side's own field steps (`rugi_flee` read `0/13`).

## Case notes

<a id="the-seru-absorb-puff"></a>

### Seru-absorb puff

The anim node tick's absorb arm (`FUN_80047430` `0x80047B5C..0x80047BC0`) needs a kill that stages
a Seru. In every strike state in the library the party already knows its targets' Seru, so a
harvest run made one: `battle_rikuroa_party_vahn_seru_absorb_strike`. Its film is
`rikuroa_vahn_seru_absorb` in the arts set, and its recording is under `captures/film-retail/`.

The run used `autorun_battle_harvest.lua` from `rikuroa_field_card_walk`, with a synthetic
formation of monster `26` over row 0 (`LEGAIA_WANT_FORCE`), monster HP cut to `1`, Vahn's `343`
chain, `LEGAIA_PARTY_KEY_BATTLE` so that each fight keeps its own strike state, and
`LEGAIA_ABSORB_LOG`, which logs the arm's effect spawn and cue. Vahn knows only spells `0x81` and
`0x83` and monster `26` carries Seru `2`, so a roll can succeed; the third fight's does.

- **Puff.** Retail puffs on the fallen monster twice: as its death entry ends on idle in state
  `0x20`, and again sixty vsyncs later in the Done band. It sounds `0x1B` (ring id `0x01A`) once.
- **Channel.** The absorb test reads the reaction channel's entry first, as `+0x1D9` holds it. A
  dead monster's reaction leaves the action channel on `0`, which would puff when the knockdown
  ends, sixty ticks early.
- **Silent third strike.** Vahn's third strike, against the dead monster, makes no sound in
  retail. Its power byte limb-misses the monster's class, and retail's kernel tests the miss on
  the seat that `+0x1DD` names, living or not, so the skip strobe steps the cue cursor over the
  impact cue `0x007` ([the limb
  miss](../../subsystems/battle-formulas.md#the-limb-vs-height-miss)).
- **Get-up and fade.** Run past the end of the action (`--tail 700`), the film shows the death arm
  staging the get-up again on a monster whose Seru is staged. The defeat fade's lane gate
  (`FUN_80050120` arm 2) waits while `+0x1D9` reads the get-up, which is neither idle nor the
  knockdown. Retail's monster rises lit, glows through the get-up, and fades once it ends on idle.
  The Done band's case-8 framing therefore holds the wide shot through `0x51`, and its close-up
  runs in `0x52`. The gate reads the reaction channel's entry, not the action channel's `0`. The
  lit body also ticks a second natural end in the Done band, as in retail's log.
- **Win pose.** It is a `rand()` pick, so the film sets retail's word at `0x5A`
  (`--rand-at 0x5A:0`).

### Puera's yellow ease

The `s94` film (Puera's Dream Illusion from `party_basic_attack_vs_gobu_gobu`) scores lowest in
arm `12`, the white flash that Puera sinks into. The yellow ease in the arm-11 pass is retail's:
without its tint the arm scores lower, and the creature's mean colour follows retail's within a
few levels through arms 11 and 12.
