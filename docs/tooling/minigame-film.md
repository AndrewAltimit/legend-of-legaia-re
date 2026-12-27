# Minigame film

The minigame film compares a minigame between the original game and the port. Both
start from the same save state and get the same button presses, and a named set of the
minigame's values is compared on every game frame. This shows timing, which a single
frame cannot: when the beat clock starts against the music, which game frame judges a
press, and how the camera moves.

```bash
scripts/ci/minigame-film.py minigame_dance_retail_ready --set dance --frames 3300
scripts/ci/minigame-film.py minigame_dance_retail_ready --set dance --frames 2000 --shift 3 \
    --pad 130-133:SQUARE,144-147:CIRCLE,407-410:TRIANGLE
scripts/ci/minigame-film.py minigame_dance_retail_ready --set dance --no-retail   # engine side only
```

| Side | Piece | Writes |
|---|---|---|
| Retail | [`autorun_minigame_film.lua`](../../scripts/pcsx-redux/autorun_minigame_film.lua) under PCSX-Redux | `minigame_film.csv`, one row per vsync with the words named in `LEGAIA_FILM_WORDS` (`name=ADDR:KIND`, or `name=*PTR+OFF:KIND` through a pointer) |
| Engine | `LEGAIA_RC_MINIGAME_FILM_OUT` on `legaia-engine retail-compare` ([`minigame_film.rs`](../../crates/parity/src/retail_compare/minigame_film.rs)) | `engine.csv`, the same names from the session, one row per tick |

Output goes under `captures/`: it reads retail RAM and stays out of the repository.
The driver writes `film-score.tsv` beside the two films: each column's agreement and
its first diverging frame.

## The cue column

Both films end on a `cues` column, so a film scores a minigame's sound beside its
rules. Retail's is the cue ring's four ids (`0x8007B6D8`, `-1` empty): a cue is an id
that newly fills a slot. The engine's is the ids its tick stored, read off the three
doors a minigame's cues leave the world by and both play hosts drain every frame:
the ring's ops (the slot machine, the dance's play loop, the pond's direct stores),
the minigame cue queue (`World::drain_minigame_sfx_cues`) and the duel's own
(`BakaFight::take_cues`). The driver aligns the two id sequences in order, prints
the stores only one side made and the vsync offset of each matched pair, and writes
`film-cues.tsv`.

The ring has one id per slot. Two stores of one id into one slot in one frame therefore count
as one cue on retail: the count the frame's drainer keys. A voice a minigame
keys directly never enters the ring and is outside the column.

## The voices column

`--voices` compares those. It records the overlay's calls of the explicit voice key-on
`FUN_80065034` and the release `FUN_800653C8` (the slot machine's reel motor, the
dance's good-step sting, the fishing reel's whirr), written as
`k<voice>:<vab>:<program>:<tone>:<note>` and `s<voice>`. Retail's side is two
breakpoints that keep the calls returning into an overlay (the cue drainer in
`SCUS_942.54` keys every ring cue through the same routine), so the recording
runs on PCSX-Redux's slower core; the engine's reads the direct key and release queues that
both play hosts use. The driver aligns the two call sequences
as it does the cues and writes `film-voices.tsv`.

Over the slot machine's spin train the motor's keys and releases agree call for
call on retail's vsyncs. Over a pressed dance song, with the world's `rand()`
stream seated on the capture's (the `rng` column agrees on every game frame),
each good step's sting keys the two voices on retail's variant, the `rand() % 3`
pick included. The fishing reel's whirr keys on the first pull and releases on
every frame the reel is let go, on both sides.

The engine side enters the minigame as set up for that state
([minigame states](retail-compare.md#minigame-states)) and starts writing on the tick when the
session reaches the state of the capture (the
dance: the READY counter at the state's own value, with no display lag, since the
film pairs RAM words). It runs the dance's venue step after every tick, as both
play hosts do, so the camera track moves.

## The clips column

`--voices` also logs every CD-XA clip start, the announcers' lines: retail's side is a breakpoint
on the clip starter `FUN_8003D53C`, written as `<slot>:<channel>:<dur>`, and the engine's the
requests the hosts' audio director received. For that the engine side runs behind the director
(`LEGAIA_RC_MINIGAME_FILM_AUDIO`), with the steps both play hosts take each frame, and writes two
columns of its own: `keyed`, the cue ids that started a voice, and `silent`, how many ring
cues were due but started none. The pairing is written to `film-clips.tsv`, and the counts of every channel to
`film-sound.json`.

Both sides end on the music: `word` (the track word), `play` (whether the field source's sequence
plays), `vol` (the volume) and `mv` (the score's voices with a note keyed, at any volume), paired as
edges in `film-music.tsv`. A minigame's own track sits on another source, so neither side counts it as
`play`. The pairing is a report only: retail's `vol` is the field source's, the engine's the sounding
sequence's. It shows how a minigame is left ([music after a
minigame](../subsystems/audio/bgm-scene-entry.md#music-after-a-minigame)).

The `track` channel is the part of it the sound set holds: the vsyncs on which a track starts
(`on:<id>`) and on which the one playing stops (`off`), a store of the park word excepted. Its offsets
are read against the cues' own, because a film with one such pair has nothing else to spread about.

## Reading it

Both sides are divided into game frames and paired by a key that depends on the minigame: for the
dance, the READY counter through state 3, the `GO!` accumulator through states 4 and
5, the lead-in count through states 6 and 7, then the song's game frames by their
ordinal from the first. A delay of a vsync at the start on either side therefore does not
count as a difference; the driver prints the vsync offset of every pair instead,
and a constant offset comes from the vsync at which the state was saved.

A save state's RAM is the vsync before the film's first row, so the engine's row 1 is a few
vsyncs ahead of retail's. A hands-off run prints that offset. Pass it as `--shift` on a run
with presses, so that the engine gets each press on the matching vsync.

<a id="what-the-dance-film-pins"></a>

## The dance film

Hands off, from `minigame_dance_retail_ready` to the results: the count-in states,
the beat phase and song timer, both rivals' scores, gauges, triangle stock, chain
cursors and banked combo slots, and the camera key, segment timer, angles and eye, on every
game frame of the song. With a press schedule, the human's score, gauge, stock, chain, latch
and miss counter agree too. Some columns differ after their phase, because the engine does not
keep those values (the READY counter after state 3, the song timer past its limit).

With a press train through the song the cue column agrees store for store at one
constant offset: the run-start `0x201`, each miss's `0x210`, the combo tier's `0x202`
and the countdown's `0x209` / `0x208` / `0x207` / `0x206`.

The lamp beams ride along as `beam1` / `beam2`, the clip cursors `+0x68` of the hall's plain
actors on clips 1 and 2 (`0x80082FFC`, `0x80081E44`, seated by the floor pass) against
`HallProps`. Hands off from the READY state they agree on every game frame, wrapping `456 -> 0`
on the same frame. They first read a pass behind: through the count-in the port stepped the
marker tiles and the props on their own vsync count instead of on the hall frame the count-in
runs, so the film paired retail's cursor `120` with the engine's `96` from the first frame on.

A film that re-enters a state (a second round's banner states, the next spin's
state `2`) keys each visit apart, so a pair is the same frame of the same visit.

## The slot machine film

`--set slots` from `minigame_slot_machine_retail_reels` with a press train, e.g.
Square, Circle, Cross in turn every `20` vsyncs, `--shift 2`: the probe's press
reaches retail's pad words two vsyncs after it is raised. The machine runs a frame a
vsync and draws both its generators on every one, so the rows pair by vsync, and
three harness seats stand the engine's machine on the capture: the LCG word
`0x801D3C80`, the animation counter `0x801D3C9C` whose low bit paces the tally, and
the BIOS `rand()` word; the entry fade the capture is long past is run out. Over
`1600` vsyncs of spins, stops and paid lines the state word, balance, net take,
feature words, reel positions, payout, winning line and both generators agree on
every vsync, and every reel-stop and tally cue lands on retail's vsync. The film
runs the retail-faithful machine: a press reads nothing in the payout state
([slot machine](../subsystems/minigame-slot-machine.md#engine-port)).

### Comparing pictures

`--shots 9-1593/16` (a list, or `A-B/N`) scores the film's picture on those vsyncs.
The retail probe keeps the displayed frame (`shot_<vsync>.raw`); the engine's is a
`play-window` child a shot, run as the film's session was: the door warp, the
machine seated at the aligned tick (`LEGAIA_DIAG_SLOT_SEAT`: the two generators and
the animation counter, the entry fade run out) and the pad train on the same ticks.
The displayed frame stands two ticks behind the words it shows, so the child's frame
is taken there; a tick either side reads `.89` on a spinning reel, which turns `0.4`
of a row a frame. Each pair is scored as a state's frame is, two 640-wide displays
compared pixel for pixel, into `film-images.tsv` and a `retail | engine | diff`
PNG a shot.

A hundred frames across the train read a mean `.988`, every one between `.977` and
`.996`: the reels turn, land and pay on retail's rows. What is left is the
[640-wide mode's edges](retail-compare.md#minigame-states), the at-rest frame's own
`.997`.

To compare every frame of any of the five minigames, use the
[picture films](walk-film.md#picture-films). One play window runs the whole film, and its
passes are paired by the same words as on this page.

Fishing is paired by the frame counter. The port's pond uses retail's recorded frames, pad
word, `rand()` word and pad-repeat count (`LEGAIA_SEAT_POND_FRAMES`), so its game frames start
at the same time as the recording's. A retail pass drawn while `gframe` is `n` shows the pond
after frame `n - 1`. Baka Fighter's films do the same with the pad's held and edge words
(`LEGAIA_SEAT_BAKA_FRAMES`).
The pacer still prices each of those frames, and the engine film's `dt` and `cost` columns hold the step and the cost its law gives, to set beside retail's `dt` and ring.

When a contest returns to its field scene, the film gives the field the recorded pad schedule
(`LEGAIA_SEAT_MINIGAME_FIELD_PAD`) on the same tick, as a walk film does. The field models how
retail builds its pad words. With the minigame's row (the next tick's), a press on a game
frame's first vsync would be read a frame early.

While a contest runs, the actors of the hall are stored in VRAM, and afterwards their
animation continues from where it was at the counter. A state of a settled contest holds that parked pool,
and the film stands the hall's lamps, wanderers and clips on it. In the picture films the hall also runs
on the recording's own frames (`LEGAIA_SEAT_MINIGAME_FIELD_STEPS=<passes.csv>@<vsyncs>`), so a picture is
judged apart from the pacing. The recording's passes start with the hall's second frame. The number after
the `@` is the length of the first in vsyncs, the `first` of `film-sets/motion.txt`, read from retail's
frame-time ring.

<a id="what-the-hub-film-pins"></a>

## The hub film

`--set hub` from `minigame_muscle_dome_retail_welcome`, hands off: the contest hub's state
byte `0x801D1A78` and its counter family (`0x801D1A70`, `0x801D1A7C..0x801D1A8C`)
agree on every game frame from the Welcome hold through the ROUND card's fade-out,
and the hub hands the leg over on the same vsync. The engine's own scene mode rides
along as an engine-only `emode` column: retail spends some vsyncs in game mode `0x14` before
the fight's `0x15`, and the engine's `emode` changes to the battle at once and waits for the
load there
([the leg's load](../subsystems/minigame-muscle-dome.md#the-legs-load)).

## The Muscle Dome fight

Each fight of the contest is a battle, so it is filmed with the
[cast-sequence oracle](cast-sequence-oracle.md):
`cast-sequence.py --physical --state minigame_muscle_dome_retail_red_piura_vahn_strike --hit-trace --strike-deal --sfx-callers`
films Vahn's string from the mid-swing state through the Tornado Flame finisher and
the downed Red Piura, frame by frame with the picture, the cue ring and the `rand()`
word. The pictures have a mean score of `.998`, the `rand()` word agrees on every pair, and
every ring cue is within the tolerance. The lowest scores are at the end, where retail still
draws the downed monster's name plate.

The seed starts the leg's fight as a formation, not through the arena session, so
it stamps the capture's special-battle word `0x8007BAC0` on the battle
(`LEGAIA_DIAG_BATTLE_SPECIAL_WORD` for the image child): with `--tail` past the
kill the film then ends on the bare scene, as retail's does, where a seed without
the word drew the result window and its experience line. Filmed `400` vsyncs past
the kill the film reads a mean `.970`: the target plate's closing glide, the win pose
the stream hold's draws lead to and the camera's walk to the close-up are retail's
([round loop](../subsystems/battle-round-loop.md)).

## The fishing replay

`--set fishing --replay` records a catch from `minigame_fishing_retail_shore` with
Cross driven closed-loop on the fishing globals (`LEGAIA_FILM_POLICY=fishing_catch`:
tap on the shore, stop the meter at `0xF00`, pump in rhythm, then hold the button while the
tension stays below its limit), and the engine side ticks the pond once per retail game frame on
that frame's step and pad words instead of running its own clock
(`LEGAIA_RC_MINIGAME_FILM_REPLAY`), then runs the venue's actor frame on the same
step (`tick_fishing_venue_on_host`), whose re-target roll and catch trail draw from
the pond's `rand()` stream. A game frame starts when the frame driver's counter
`_DAT_8007B798` changes. Its pad words are read at the change, its step a vsync later, and its
results at the next change. Two harness seats stand
the pond on the capture: its `rand()` stream on the state's BIOS seed and the pad
pump's free-running auto-repeat clock `_DAT_8007B940` on the capture's phase. The
replay compares rules, not pace: the pace question is the [venue's game
tick](../subsystems/minigame-fishing.md#the-venues-game-tick). Over a catch the
`rand()` word and the point total agree on every game frame through the close-up
and the plate; the state column keeps `0x1E` past the close-up, since the port
holds the showcase states `0x20..0x22` in the venue camera, not the session.

`--policy` runs the same closed loop on both sides, each on its own words, with
the engine on its own clock (`LEGAIA_RC_MINIGAME_FILM_POLICY`): the cue column's
film of a cast and a catch. The two fights differ once the rhythm of the presses does, so it
compares which cues a catch plays and in what order, and not the fight.
`--policy fishing_snap` holds Cross from the hook on instead: the line's break, its
banner (state `0x28`, `203` vsyncs on retail and `202` on the port) and the shore's
fade-in behind it (states `10` and `0xB`).

Without `--replay` the engine runs the pond on its own clock, and the pace is
the comparison: the engine side writes `edt` (the step the next game frame runs
on), `ran` (the step this vsync's frame ran on, `0` between frames) and `cost`
(what the last frame stored in the pond pacer's ring), beside retail's `dt` and
frame counter `gframe`. The names are the engine's own, so the rules table
leaves them out. Add the ring (`0x80084098`, sixteen `s16`) and its cursor
(`0x8007B758`) to the retail words to read retail's cost per frame.

## The Baka Fighter film

`--set baka` from `minigame_baka_fighter_retail_attract`, START at vsync `30` and
Cross every `20` vsyncs: the cabinet's state, its clocks, both fighters' HP, wins,
chosen attacks and combo counters, and the `rand()` word (the cabinet's stream
seated on the capture's, harness). Map each side's `rand()` words to their index
in the BIOS stream to read which exchange took which draw; the two sides then
agree exchange for exchange through both rounds. The cue column reads one hit
`0x09` an exchange on both sides, a drawn exchange included. The cabinet's opponent install
(state `0x1E`) blocks on its CD load for `26` vsyncs in the film (`30` on a later rung); the port's
retail-faithful mode, which the film runs, holds it as long, and the default
loads at once.

The retail words carry the frame driver's cost ring (`0x80084098`, its cursor
`0x8007B758`) and the drive word `0x8007BC20`, so each retail frame's price and
whether the announcer's polls loaded it read off the film.
The engine side also writes `dt`, the step the next game frame runs on, which
the driver pairs with retail's step byte, and `cost`, what the last frame stored
in the cabinet's frame ring ([frame pacing](../subsystems/minigame-baka-fighter.md#frame-pacing)).
Two PCSX-Redux recordings of the same state and press train can differ by one
Cross of the train (`20` vsyncs) at an exchange whose press lands in a frame
paced at step `3`: the press-to-commit edge there is marginal on retail's side,
so a residual of one press cycle at such an exchange is not by itself a port
defect.

A film that names `koin1` runs past the cabinet into the casino. It enters the
minigame by the warp and not from the stool, so two seats stand the casino where
the stool's own script leaves it (`minigame_run::park_casino_seats`): the
cabinet's record waits behind its door warp, and the player faces the cabinet.
Both are read from the disc's script. Without them the record is still at its
head, and the player sits down and enters the cabinet again. The route a player
takes, from the stool and back, is `casino_seat_round_trip.rs`.

A Muscle Dome state saved as the contest settles (hub arm `0x32`) is seated from
the contest's own words: the ladder cursor, the tally and the party-standing bit.
The sign-up is seated as its record leaves it, the player facing the clerk under
the record's wash, and the latch `0x509` goes up once the floor is gone. The hub
draws nothing on that arm, so such a state is filmed and never scored as a still.
The route a player takes is `dome_return_scene.rs`.

<a id="the-sound-set"></a>

## The sound set

[`film-sets/minigame-sound.txt`](../../scripts/ci/film-sets/minigame-sound.txt) names one or more
films a minigame, each recorded with `--voices`, and
[`minigame-sound-films.py`](../../scripts/ci/minigame-sound-films.py) runs them:

```bash
scripts/ci/minigame-sound-films.py --iso <scratch disc> --out captures/films/minigame-sound
scripts/ci/minigame-sound-films.py --check --out target/minigame-sound    # engine side, then the baseline
scripts/ci/minigame-sound-films.py --propose /tmp/ms.json
```

The retail side is cached under `captures/film-retail/minigame-sound/`. The engine side takes about
a second a film and opens no window. A row holds, for the cue ring, the direct voices and the
clips, the calls retail made, how many the engine matched in order, how much the offsets of
the pairs vary, and the calls that only the engine makes; and the `silent` count. `--check`
holds them to `minigame-sound-baseline.json`, and every film of the set is owed.

| Film | What it holds |
|---|---|
| `baka` | the title, two rounds and the ladder: 44 cues, and all 9 announcer lines, within `6` vsyncs |
| `slots`, `slots_picker` | the motor's starts and releases, the reel stops, the tally, the menu: every call at the same offset |
| `dance`, `dance_idle` | the count-in, a song with presses and its stings, a song with no press: every call at the same offset |
| `hub` | the Muscle Dome's Welcome line |
| `fishing_reel`, `fishing_break` | the pond with retail's recorded frames: each creak, start and release of the reel within a vsync |
| `fishing_catch` | the hook, the lift and the plate, the engine on its own clock |
| `fishing_menu` | the pond's menu and the prize list |
| `fishing_leave` | the pond's menu left for `map02`: the load, and the overworld's track within `2` vsyncs |
| `slots_quit` | the slot machine left: the casino's track plays across the load |
| `dance_leave` | a dance with no press, then the hall's judging, its track within `3` vsyncs |

The two fishing replays stop ahead of the frame the pond's `rand()` stream parts on: from vsync
`1249` of the recorded catch retail draws a fourth word on seven frames in a row where the port
draws three. In `fishing_catch` the fight runs on the port's own pace, so only some of its
reel calls can be matched, and the port plays two more rod creaks
(`0x201`) than retail.

## Adding a minigame

Add the words to `SETS` in the driver (address, kind, a key per pre-play phase and
the columns that mark a play frame) and the same names to `columns` / `values` in
`minigame_film.rs`. If the minigame uses `rand()` while it is played, the test must also copy
the random state at the aligned tick. Otherwise the film cannot be paired after the first roll.
