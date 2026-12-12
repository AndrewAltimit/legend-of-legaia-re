# Cast-sequence oracle: the battle-end films

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the Seru-absorb puff, the battle-end films and their ratchet, Puera's yellow ease.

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
target and returned before the miss ([the limb miss](../../subsystems/battle-formulas.md#the-limb-vs-height-miss));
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
([the return's reads](../../subsystems/cutscene.md)). The breakpoints leave its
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

[`battle-end-films.py`](../../../scripts/ci/battle-end-films.py) runs the committed
set, [`film-sets/battle-end.txt`](../../../scripts/ci/film-sets/battle-end.txt),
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
([round loop](../../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)):
the pose pick's pass, a flee's wait on the teardown read, and the results
windows taking no input. The mash and held films read `gimard_solo`'s lengths
state for state on both sides.

Limits. The results hold runs on the frame cost ring: the pass that commits the win pose
decodes its `"ME"` stream past the step-`4` edge, and the port prices it at the reader's own cycles
and the sequencer's work on that pass ([the commit pass](../../subsystems/battle-round-loop.md#battle-end-retails-way---the-results-sequencer)).
The return load's decode follows the scene's main entry, and each pack's settle follows its
walk: the pack walk `FUN_8002541C` dispatches the pack's chunks after its read for `1.3` vsyncs
on `town0b`'s texture list, `5.0` on `rikuroa`'s eight-chunk bundle and `7.2` on `ropeway`'s
mesh pack, and the next read goes out half a vsync behind the walk. The port prices the walk
off the pack's chunks: a body copied byte by byte at `14` cycles a byte (`FUN_8001A8B0`'s
six-instruction loop), a TIM's upload at `2`, fitted on `town0b`
(`mode_entry_init::battle_return_pack_walk_cycles`). The load hold's three waits follow the drive and the clip read; on
PCSX-Redux the engine prices the clip's read off its sector count
([the load is the drive's](../../subsystems/battle-round-loop.md)), which is what
puts every film's load hold on retail's length. The field rows compare
the engine child's scene with the state's: the child loads the scene fresh, so
a scene variant a story flag picks (`rugi`'s floor), the player's facing and a
cutscene's camera can be the child's own. The wipe film's first strike is
blocked on retail (`blocks.csv` of a `--hit-trace` recording: `173` against
`208`), and the replay blocks it too once the gate stands the state's
[approach terms](enemy-set.md#the-approach-terms-on-a-physical-film). The wipe's results
hold reads a vsync over retail's: the shout clip's stop watch ends its heavy
frames a vsync early. A film
that starts on a granted flee (`--run-away`) has no strike to pair its cues on,
and its cue score is not meaningful.

### The battle-end ratchet

The set is held to
[`battle-end-baseline.json`](../../../scripts/ci/battle-end-baseline.json), and the
[full gate](../build-and-test-speed.md#the-full-gate) runs it as `battle-end-films`:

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
[`baseline-loosenings.toml`](../../../scripts/ci/baseline-loosenings.toml) entry
([ratchet integrity](../ratchet-integrity.md)). A granted flee's film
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
