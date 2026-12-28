# Cast-sequence oracle: the sound channel and the cue ratchet

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how the two sides' sound cues are
logged and matched, how to trace a missing or extra cue, and the gate on the cue score.

<a id="the-sound-channel"></a>

## Cue logs

Both sides also write `sfx.csv`, one row per sound cue played:

### Retail

The probe samples the cue ring every vsync: the ids `DAT_8007B6D8[4]` (`i16`) and their countdowns
`DAT_8007C338[4]` (`u32`). The drainer `FUN_80016B6C` plays a slot whose countdown is zero and
whose id is not negative (`0x80016BF8..0x80016C20`), and the next frame's ager `FUN_8001698C`
clears it, so each edge into that condition is one cue ([the
ring](../../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
The row's `drain` column is the drainer's own gate (`0x8007BABC == 0x8007BAA0`,
`0x80016BC0..0x80016BD4`). A cue that came due while the gate was closed was not played and is not
scored (no retail recording has one).

The ring carries every battle cue that the router `FUN_8004FE5C` enqueues and every script cue. No
battle voice starts outside the ring: `FUN_800250D4` only releases voices, and `FUN_80065034`'s
only callers outside the drainer are the emitter arm and four minigame overlays.

A CD-XA voice clip (`FUN_8003D53C`) is not a ring cue and is scored apart, under CD-XA clips in
the report. A `--sfx-callers` recording's dispatcher rows at `id >= 0x100` and its clip starter
rows (`clip`: `FUN_8003D53C` called from anywhere but the dispatcher) are compared with the
engine's `xa.csv`. The starter's rows carry an art's shout, whose selector `FUN_8004C140` starts
the clip itself (from `0x8004C464`) and bypasses the dispatcher. A recording older than the `clip`
rows counts only the dispatcher's clips, and an engine shout is then counted as extra.

### Engine

The recorder reads the audio director's command record each tick: the cues that came due (`SfxDue`
off the delay scheduler, `RingDue` off the retail ring, `SfxNow`). The driver drops the child's
`--no-audio` and sets `LEGAIA_AUDIO_DETACHED=1`, which opens the director over an output with no
device.

`silent.csv` lists each ring cue that came due and started no voice (no bank staged for its
category, no descriptor, no resident program, no free voice; `AudioDirector::silent_ring`). It is
not scored. A cue that the port pushes on retail's tick and does not sound still reads as matched
in `sfx.csv`, and only this file shows it. Two cues start no voice on retail either: Garnet's Heal
`0x25E` and Topaz's Hyper Heal `0x25F` (`bse.dat` rows `2B 03 3F 01` / `2B 04 40 01`) name tones
`3` and `4` of program `0x2B` in the caster's `monster.snd` bank. Every bank that carries the
program (`109` to `111`) holds three tones, and the tone records past them are zero, volume `0`
and VAG `0`.

## Matching

Both ids are descriptor indices (the ring value is the index with which the drainer reads the
table). A retail cue is placed in engine time as a frame is: its segment, its offset on the game
clock, and the same offset into the aligned engine segment. It matches the nearest unmatched
engine cue of the same id within the tolerance. A second pass pairs what is left within `120`
ticks and lists those as timing misses with their offset. The rest are **missing** (retail only)
or **extra** (engine only).

Only the span that both sides recorded is compared. Cues past the last aligned segment on either
side are dropped, so a retail recording cut at its length limit (Fatal Decision's wheel) does not
produce engine extras. A `--physical` recording's window opens on the state's first vsync and
closes at the end of its first `0x51` band.

The score is `2 * matched / (retail cues + engine cues)`, once each id's pairs are put back in
time order, because repeats play in order and the nearest-free pick can cross them. `id
score` is the same over the ids alone and ignores their times.

<a id="a-cues-offset-on-the-plain-seat-is-the-frame-step"></a>

### Cue offset in a plain run

A matched cue may be up to the tolerance off retail's tick, and in a plain run many are. The arts
films' finisher swing and hit (`0x19`, `0x4C`, `0x2CC`) are four to six ticks late, and the enemy
films' hit and reaction cues (`0x15` to `0x17`) up to eight. On `--retail-steps` every cue of the
arts set pairs at `dt 0`, and so does nearly every cue of the enemy set, so the engine plays each
one on retail's pass and the offset comes from the frame step. Neo Star Slash's offsets come from
its random kill (a `0x10` that retail plays where its roll knocks a seat out).

<a id="a-cast-whose-only-sound-is-a-cd-xa-clip-scores-nothing-here"></a>

### Casts with only a CD-XA clip

Some films have no ring cue on either side: Mystic Shield, Lapis Wave, Paralyzing Wave, Clone,
Spoon's Hyper Heal and White Shield, Call Wave, Curse All, Divide, Power Charge, Ultra Charge,
Power Up, Element Change, Terror Scream, Void Accessories, Bull Charge, and the Frost Breath and
Tornado Flame arts openers. Each plays one clip, which the engine's `xa.csv` lists, and their cue
score of `1.000` is `0` of `0`. Only a `--sfx-callers` recording scores the clip.

[`film-sets/voice.txt`](../../../scripts/ci/film-sets/voice.txt) films those casts from
`--sfx-callers` recordings, and one more of Divide (`map03`'s Acid Slime). Each report's `voice`
row pairs the dispatcher's call (`0x100 + slot * 8 + channel`) with the engine's `xa.csv` row
inside the tolerance, on all but one film. Grade `capture`.

A mid-cast state can stand on the frame that dispatches its clip. The caller log's clock opens a
vsync ahead of the frame rows, so that call is on vsync `0`, and a `--physical` film's window
opens on its first frame row. The scorer places such a call on the first frame, where the
engine's replay issues it (Lapis Wave `0x1C3`, Paralyzing Wave `0x15B`, Clone `0x1A9`, White
Shield `0x196`, Curse All `0x142`, Power Charge `0x194`, Bull Charge `0x159`, Divide `0x141`).

`map01_green_slime_divide` stands a frame past its dispatch (its caller log opens on vsync `2`),
so the recording holds no call and its `voice` row reads `0` of `0` against the engine's `0x141`.
The Acid Slime's film of the same spell pairs `0x141`. Scoring the Green Slime's own film needs a
state of that fight saved a frame earlier, ahead of the `0x70` band's first pass.

<a id="the-arts-voices"></a>

### The arts' voices

[`film-sets/arts-voice.txt`](../../../scripts/ci/film-sets/arts-voice.txt) films every party art of
the arts set again from `--sfx-callers` recordings, so the report also pairs the art's shout, the
Super and Miracle fanfares and the lines a clip's own cue track starts. The recordings are under
`captures/film-retail/arts-voice/`.

The clip is paired by its id, which holds the channel, so a shout matches only where the port picked
retail's take. The pick is a draw from the shared `rand()` stream. Where a pair fails on the right
vsync with another channel, compare the two sides' `rand` words (`meta.csv`) around it: with the same
word ahead of the draw the selector is at fault, and with another word the film's frames before it
ran on another step. The five films that still miss a take (Biron Rage, Guillotine, Rushing Crush,
Swan Driver and Power Slash) are of the second kind: the words ahead of the shout are not retail's,
because a battle frame draws a word and the port ran another number of frames up to there.
On the default frame prices the port runs some passes a vsync shorter than retail's. All five
pick retail's take with `LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`, which prices those passes as retail
does, and their baseline rows hold that score.

<a id="voices-of-items-and-seru"></a>

### Voices of items, Seru and battle ends

Three more sets film the other battle voices the same way: `item-voice.txt` (every battle item and
Spirit), `seru-voice.txt` (every player Seru, for the caster's call) and `battle-end-voice.txt` (the
killing action's shout and the wipe's line). Every clip of the three pairs with retail's by id within
the tolerance.

<a id="voices-of-enemy-attacks"></a>

### Voices of enemy attacks

[`film-sets/enemy-voice.txt`](../../../scripts/ci/film-sets/enemy-voice.txt) films monster strikes and
special attacks from `--sfx-callers` recordings (`captures/film-retail/enemy-voice/` and
`strike-voice/`). Most monsters call no CD-XA line, and those films check that the port adds none.
The attacks that do call one pair with retail's by id within the tolerance. Films already in
`voice.txt` are not repeated here.

A monster's cry on a plain strike is a cue of its own sound bank and goes through the ring, so the
`cue` score covers it.

<a id="voices"></a>

### SPU key-ons

The cue channel says which cue rang and when. `--voice-log` records what sounded. On retail it
breaks on the KON write `FUN_8006B854(1, mask)` and writes one row a voice to `retail/keyon.csv`:
libsnd's note record (`0x801CDB50 + v * 0x36`: owner, bank, program, tone, note) and the shadow
registers the flush had just written (`0x801CE080 + v * 16`: both levels, pitch, start address,
the two ADSR words), with the reverb send. `retail/seq.csv` has a row at each change of the track
word, the duck, the cue cursors and every open sequence's volume and tempo.

The driver gives the engine child `LEGAIA_DIAG_CAST_SEQ_VOICES` whenever the recording has these
files, and the child writes the same two off its own SPU. It pulls one run of the score's pump a
tick, and on the film's first tick it is seated on the recording's score position, one-shot voice
cursor and battle cue ring cursor. The scorer
([`cast_sequence_voices.rs`](../../../crates/parity/src/cast_sequence_voices.rs)) writes
`voices.json`:

- A key-on is named by its owner (note owner `0x21` is a cue, any other the score), its pitch and
  its ADSR words. The two levels and the reverb send of a pair are compared outright, so a wrong
  volume or pan is a difference and not a missing key.
- Cues pair on the cue channel's clock. The score keeps its own time through a cast, so its keys
  pair on one offset for the whole film, over the span both films cover.
- A pair whose levels differ while the applied audio level stands at another step on the two sides
  counts as `faded`, not as a level fault. The score keeps its own clock while the cast waits on
  its drive, so one note can fall earlier in a fade on one side. The fades themselves are compared
  by the level each one ends on (`fades`).
- `other_track` marks a film whose sides play different music. A state poked to another formation
  keeps the track of the fight it was saved in, and the engine plays the formation's own, so its
  score keys measure nothing.
- Pairs on another hardware voice are counted and are no fault: the allocator reads each voice's
  live envelope, and on PCSX-Redux the voice a note takes varies from run to run of one state
  ([reading a capture beside a census](../../subsystems/audio/trace-oracle.md#key-on-census)).

A film's engine opens with a silent SPU, and the recording opens on whatever its state was
playing. Two differences at a film's start come from that and not from the port:

- **A key on the first vsync.** The engine's film holds no partner for it. The scorer pairs keys on
  their own vsync before it reaches for a neighbour, so such a key does not take a later repeat of
  its note (Orb's Hyper Heal opens on three, three vsyncs apart, each at another pan).
- **A chord with too few silent voices.** The allocator takes the first silent voice, then the one of
  lowest priority, and a voice it has just handed out still reads as silent. In
  `garmel_zenoir_fire_claw` the score keys thirteen notes on vsync `12` and ten voices are free: the
  last three notes take voices `2`, `3` and `4` back from the first three, and the key-on write holds
  ten. The engine has room for all thirteen, so it reads as three extra notes.

The recordings in `captures/film-retail/battle-voices` cover the battle sets this way: strikes, arts,
Seru spells, enemy specials, deaths and battle ends. On retail's steps and random words every cue
key-on in them pairs on its vsync, at retail's levels, pitch, envelope and reverb send. Two kinds of
row do not measure the port:

- A `--run-away` film opens part-way into its recording, and the scorer pairs from the recording's
  start.
- A film that runs to the end of its battle shows level differences, missing and extra notes at the
  music's fade. A retail pass that lasts longer than its frame step gets no extra ticks in a film on
  retail's steps, so the port's battle ends earlier on the score's clock. From action state `0x5A`
  the two sides agree within two vsyncs: `jou_gala_ironhead_kill` reaches state `0xE8` after `407`
  vsyncs in retail and `405` in the port, starts the fade `138` vsyncs later on both sides and the
  field's track `268` and `270` vsyncs later.

A `--camera-only` run scores the voices and the cues too (`sound.json`), so a recording with few
frames (`LEGAIA_DIAG_CAST_SEQ_EVERY`) is enough for the sound.

### Other sound logs

Both are retail only.

- `calc.csv` (`--calc-clock`) has every entry of the libsnd calc `FUN_80062F98` and every KON
  write `FUN_8006B854(1, mask)` with the CPU cycle, the action state and the module phase. A calc
  that is skipped or doubled across a cast's blocking arms reads as a cycle gap of `0` or `2`
  vsyncs. Every row also carries the calc's lock word `0x801CD2B4` and the flush's history index
  `_DAT_801CE204`, and the cue key-on `FUN_80065034`'s lock and free stores (`0x800650A4`,
  `0x80065288` / `0x80065388`) are rows `lock` and `free`. A calc entered with `lock` at `1`
  returns at once and runs no flush ([the calc's
  lock](../../subsystems/audio/sequencer.md#seq-internals)).
- `rates.csv` has each seat's rate `+0x21D` and node cursor `+0x68` per vsync. A timing miss on a
  reaction cue usually comes from the rate.

<a id="an-edge-sampler-misses-a-same-id-re-push"></a>

### Repeated cues with the same id

The ring is sampled once a vsync. A cue pushed into a slot that held the same id one frame earlier
is counted as one cue, because the ager clears the slot and the frame body refills it between two
samples. Neither the frame counter nor the countdown separates the two, because samples fall both
inside a frame's body and in its vsync wait. Check a lone extra whose id was in a slot the frame
before against `sfxcall.csv` before treating it as an engine fault.

Example: in `battle_chitei2_kemaro_lv2_lava_breath_mid_cast` three homing landings play `0x49`
(three `FUN_8004FCC8` calls from `0x801E185C` on a `--sfx-callers` recording, the third in the
frame after the first two). The sampler counts two, and the engine's third reads as an extra.

<a id="reading-a-missing-or-extra-cue"></a>

## Tracing a missing or extra cue

Two logs help:

- A `--sfx-callers` recording also write-watches the ring's ids. A `store` row is any store into
  `0x8007B6D8..DF`, with `a0` its pc, and includes the clears of the ager `FUN_8001698C` at
  `0x80016AF4`.
- `seats.csv`, which both sides write, has every seat's clip `+0x1D9`, staged byte `+0x1DA` and
  cue cursor `+0x1F6` per vsync / tick (the engine adds its reaction-channel entry).

### Causes outside the engine

Rule these out first:

| Cause | How it appears | Example |
|---|---|---|
| A random outcome | cues of another outcome; scores `1.000` with retail's word | Void Accessories' strip lands where retail's roll said "Nothing happened" (`--rand-at 0x70:3`). Nighto's kill roll takes arm 14 in the engine and skips it in the recording (`13` to `15`, HP unchanged), which gives three extras |
| A block roll | the block clip and the flinch play different cues; `--rand-track` scores `1.000` | Lu's Plasma Strike (`nivora_duel_pre_plasma_strike`): `0x0C` and `0x249` against `0x60` / `0x61` and `0x4A`. Gaza's Astral Slash: `0x54`, `0x27F` against `0x51`, `0x0C` |
| A state saved mid-cast (`battle_*_mid_cast`) | every cue of the first segment is late by the state's age, and a cue played before the save reads as an extra | Windhash, `+7..+11` |
| A recording cut at its length limit | extras past the cut | Fatal Decision's retail run stops inside arm 6. Both sides click every sixteen vsyncs |
| The frame step | a constant offset, or two cues on consecutive frames instead of one | see [below](#cues-that-follow-the-frame-step) |

### Rules for single cues

- **The defeat cue.** Static `0x0D`, late in every summon that kills, is stored by the clip commit
  `FUN_8004AD80` itself (`li v1,0xd` / `sh` at `0x8004B27C`, called from the natural-end commit
  `0x80047B54`): its monster-death arm writes the cue to ring slot `ctx[+0x09]` with its own
  cursor, once (behind `+0x1DC` bit 3, which the arm raises). The engine's death arm does the same
  (`World::finish_battle_reaction`).
- **Cort's get-up.** The break of his Mystic Shield writes the reaction bytes `+0x1EF..+0x1F2`
  (`0x8004D5E0..0x8004D658`), and a summon's hit stages his knockdown off them. The port plays the
  knockdown on its reaction channel. Staged on the action channel as well, a second commit dropped
  the get-up behind it, and with it the cue his get-up sounds `90` vsyncs in
  (`World::fold_spell_outcome`).
- **A second action.** A film that runs past its first action holds the row that begins the next one
  (state `0x5A` on retail's side). The recorder writes that row for the port too. Without it the
  scorer has no point to pair the second action's cues on, which was the whole of the misses on the
  monster-death films.
- **A reacting seat.** A slot-B module reads `+0x1D9` to skip a seat already reacting; a hit
  reaction never shows on the action channel, so a port that reads that channel strikes the same
  seat every pass (PROT 0904's sweep).
- **Zenoir's opener.** Retail's arm 8 hit (`0x801F76CC`) takes the victim down by a quarter of the
  roll, clamped to `HP - 1`, and stages its reaction, whose clip cue `0x80` (ring `0x21C`, the
  router from `FUN_800508DC`) sounds on arm 10's first pass (`World::apply_summon_pre_hits`). The
  module's victim is the word arm 0 latched, not the caster's `+0x1DD`, which arm 8 turns to `9`
  ([PROT 0908](../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir)).
- **Theeder's reaction.** The module's sweep stages the victim's reaction when the ray reaches the
  seat, about 33 ticks into arm 12 (`0x801F7D38`).
- **A projectile's impact cue.** Aluru Cannon's landing rings `0x49`: the caller log shows
  `FUN_8004FCC8` from `0x801E185C`, the hit arm's `record[+0x0D]`
  ([move-power](../../formats/move-power.md)); the engine's homing step rings it per landed slot.
- **The end of the magic band.** The census's `+0x249` counts `+0x1D9`, where a hit reaction
  commits, so the victim's knockdown and get-up (clip cue `0x2E`) delay the band's exit.
- **A looping walk's second step.** `0x253` on a Nova's Scythe Wind walk plays once while `+0x1F6`
  steps twice. It is a sustained cue, so the router drops the repeat ([the repeat
  rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
- **The victims' animation rate.** Earthquake, the three Rogue strikes and Stone Circle slow the
  seats they strike. A missing rate store shows as a factor of two to six on the time of every
  party reaction cue, with the ids all right
  ([writers](../../subsystems/battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).
- **A flinch with its cues skipped.** Palma's arm `0xF` pass stores `8` into each row's `+0x1F6`
  (`0x801F8360`), one past the track, so its pre-hit's flinch plays no cue.
- **A clip committed again outside the juggle window.** A flinch staged again at frame `8` of a
  clip whose window closes at `8` restarts the cursor and plays `0x21C` twice (Swordie's slash arm
  leaving its pass early).
- **The flee's silent walk.** Both flee sites zero the walk record's cue track
  ([the staging](../../subsystems/battle-action-helpers.md#the-escape-roll-fun_801e791c)), so a
  Spikefish flee sounds no steps.
- **A voice that waits on an idle loop.** A heal's `0x20C` plays on the commit that state `0x3D`
  waits for, which the seat's idle clip delays until its natural end. A difference in the idle's
  phase (`256` on `deene_garnet_pre_heal` against the child's `16`) therefore reads as a late
  line.
- **A shout while the drive is busy.** A death clip's shout plays from CD-XA while the drive word
  `0x8007BC20` is clear, and as the ring cue `0x62` while it is set ([the shout
  band](../../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)).
  The cast's own line clears the word on the wall clock, so the choice depends on the frame cost.
  Neo Star Slash's KO of Noa (`gaza2_card_pre_neo_star_slash`) plays the clip only when the
  capture arms run retail's long frames ([a frame's
  work](../../subsystems/battle-stage-camera/frame-step.md#a-frames-work-is-what-it-links)).

### Cues that follow the frame step

Two projectiles that reach their targets in one retail frame reach them in consecutive engine
frames when the state runs a smaller step (Tail Flare's `0x15` / `0x17` and `0x62` / `0x5C` pairs,
`battle_jou_gimard_v3_tail_flare_mid_cast`, where retail runs all of `0x2B` at step `4`).

The party's reaction cues (`0x11`, `0x15..0x17`) come from the reaction clip's cue track
([`FUN_800508DC`](../../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)),
not from the hit. Over the enemy set the cue plays at the same node cursor on both sides in most
reactions, with the reaction clip starting one frame after the HP drop on both. The rest play one
frame's advance past the same threshold. A film's constant cue offset is therefore the length of
its frames between the hit and the cue, which is a matter for the battle frame cost and not for
the cue path. In `rugi_rogue_pre_rogue_wind` that is `20` frames on both sides, `12` vsyncs each
at step `4` in retail and `9` ticks each in the engine.

<a id="the-cue-ratchet"></a>

## Gate on the cue score

A film's image score moves a little with every engine change, so it does not fail a commit. The
cue score can: a cast plays retail's cue at retail's time or it does not, and a missing cue is a
fault even when the picture matches. A death arm that never runs or a lost rate store changes the
image by a thousandth and the cue score by a tenth.
[`film-cues.py`](../../../scripts/ci/film-cues.py) checks the cue scores of the committed film
sets against [`film-cue-baseline.json`](../../../scripts/ci/film-cue-baseline.json):

```bash
scripts/ci/cast-sequence-batch.py scripts/ci/film-sets/seru.txt --out captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru captures/films/enemy --propose /tmp/cues.json
```

The sets are batch files under [`film-sets/`](../../../scripts/ci/film-sets/): the Seru casts from
the Gobu Gobu opener, the enemy casts, the monster strikes with retail's hit words, and the party
arts (each party art state's own action, Hyper and Super Arts among them, with its traced hit
words). A film's `retail/` may be a symlink to an existing recording, which the batch driver
reuses. A line with `--retail-from` names the recording and makes that symlink itself.

A baselined film fails when its cue score falls or it matches fewer cues. A film whose retail side
has another number of cues was recorded again, and is listed but not scored. One with no report is
counted as a skip. `--propose` writes a candidate baseline, each film at the better of baseline
and measurement. A lower value needs a
[`baseline-loosenings.toml`](../../../scripts/ci/baseline-loosenings.toml) entry, which
[`check-baseline-loosening.py`](../ratchet-integrity.md) enforces on the file alone.

The baseline holds each set in its own configuration: the engine's frame steps and its own
`rand()` stream. A run under `--retail-steps` or `--rand-force`, the strict film gate's among
them, is another measurement and can score the same film higher or lower, so it is neither checked
against this file nor proposed into it.

The sets do not score CD-XA clips. A `--sfx-callers` recording would add them (`voice` /
`voice_matched` / `retail_voices` in the baseline), but that flag needs the breakpoint core, where
the sets are recorded on the recompiler, and the breakpoint core changes the cast's clock (late
cues and the Done band run `1` to `9` vsyncs later). Such a recording measures the cast
separately, so no set carries the flag and no film has a voice row.

### The gate set

Filming all four sets takes most of an hour, so the [full
gate](../build-and-test-speed.md#the-full-gate) films one small fixed set,
[`film-sets/gate.txt`](../../../scripts/ci/film-sets/gate.txt). It holds short films from the four
sets, and each line names its recording with `--retail-from` under
`captures/film-retail/<film>/retail`, so the gate never starts the emulator. It films one engine
window at a time.

```bash
scripts/ci/film-cues.py --gate scripts/ci/film-sets/gate.txt --out target/film-gate
```

`--gate` films the set (engine side only) and checks it under `--set`, which makes every film of
the set required. A film with no report, no baseline row or another recording than the baseline's
fails, as a lower cue score does. The gate skips when none of the set's recordings is on the
machine. It fails when only some are, or when `pcsxr-state` is not built, because a film would
then be seeded off its recording's first row and score as another film.

A film can join the gate set if it is short, its cue score is the same over repeated runs, and its
recording is copied under `captures/film-retail/`. A film that leaves one of the four sets leaves
the gate set with it.

### Pinned random seeds

Each strike and enemy film is pinned to the random stream it was baselined on (`--pin-seed`,
retail-compare's `LEGAIA_RC_PIN_SEED`). The seed search tries that stream first, so a change to
the draws before the phase does not give the film whichever stream reaches its gate first. If the
pinned stream no longer reaches the gate, the search continues with its list, and
`cast-sequence.py` says which stream it used. Take the new pin from the `stream` detail of the
film's `rc/report.json`. A new pin changes no score.

The search skips a stream whose replay lost a member that the capture holds standing
(`RetailBattle::party_fell`), as it skips one that placed a monster too many, because nothing
stands a fallen member up again (`korb2_ghost_knight_strike`'s Noa must stand ghosted beside the
camera).
