# Cast-sequence oracle: the sound channel and the cue ratchet

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the two sides' sound cues, how they match and the cue ratchet's gate set.

## The sound channel

Both sides also write `sfx.csv`, one row per sound cue played:

- **Retail.** The probe samples the cue ring every vsync: the ids
  `DAT_8007B6D8[4]` (`i16`) and their countdowns `DAT_8007C338[4]` (`u32`).
  The drainer `FUN_80016B6C` plays a slot whose countdown is zero and whose
  id is not negative (`0x80016BF8..0x80016C20`), and the next frame's ager
  `FUN_8001698C` clears it, so each edge into that condition is one cue
  ([the ring](../../formats/sfx-table.md#the-ring-is-two-arrays-aged-by-one-function-and-drained-by-another)).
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

### A cue's offset on the plain seat is the frame step

A matched cue may sit up to the tolerance
off retail's tick, and on the engine's own clock many do: the arts films' finisher swing and hit
(`0x19`, `0x4C`, `0x2CC`) four to six ticks late, the enemy films' hit and reaction cues (`0x15` to
`0x17`) up to eight. Run on `--retail-steps`, every cue of the arts set pairs at `dt 0`, and so does
every cue of the enemy films with the widest offsets but one; the engine keys each one on
retail's pass, and what moved it was the pass's step. Theeder's Thunder Blast
(`jou_theeder_v3_thunder_blast`, state `0x2B`) is one of them: plain, the second cue of three
same-frame pairs (`0x4A`, `0x62`, `0x15`) keys four ticks early, and on retail's steps
all fifteen cues pair at `dt 0`. Neo Star Slash's offsets are its dealt kill (a `0x10` retail plays
where its roll knocks a seat out).

### A cast whose only sound is a CD-XA clip scores nothing here

These films of the four sets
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
flush ([the calc's lock](../../subsystems/audio/sequencer.md#seq-internals)).

`rates.csv` (retail only) holds each seat's rate `+0x21D` and node cursor `+0x68`
per vsync: a same-id timing miss on a reaction is usually the rate, read straight off it.

### An edge sampler misses a same-id re-push

The ring is sampled, not watched, so a cue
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
  ([PROT 0908](../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir)). The film's HP
  columns showed it first: retail's seat `4` holds its HP through arm 12.
- **Theeder's reaction.** The module's sweep stages the victim's reaction when
  the ray reaches the seat, about 33 ticks into arm 12 (`0x801F7D38`). The fold
  lands on that tick's hit, so the reaction and its cues start there.
- **A projectile's impact cue.** Aluru Cannon's landing rings `0x49`: the
  caller log reads `FUN_8004FCC8` from `0x801E185C`, the hit arm's
  `record[+0x0D]` ([move-power](../../formats/move-power.md)). The engine's homing
  step now rings it per landed slot.
- **A victim's reaction holding `0x2E`.** The census's `+0x249` counts
  `+0x1D9`, where a hit reaction commits, so the victim's knockdown and get-up
  hold the magic band's exit. The engine counted the action channel and left
  `0x2E` on its second pass, moving the band's closing cues `43` ticks early.
- **A looping walk's second step.** `0x253` on a Nova's Scythe Wind walk rings once
  while `+0x1F6` steps twice: it is a sustained row, so the funnel drops the repeat
  ([the repeat rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
- **A reaction on the wrong clock.** Earthquake, the three Rogue strikes and Stone
  Circle part by a factor of two to six on every party reaction cue with the ids all
  right: each arm slows the seats it strikes
  ([writers](../../subsystems/battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).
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
  ([the staging](../../subsystems/battle-action-helpers.md#the-escape-roll-fun_801e791c)), so a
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
  ([the shout band](../../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)). The cast's own
  line clears the word on the wall clock, and retail's capture arms ran `583` vsyncs for `192` of
  game time where the engine's run their step, so the engine's drive is still busy when the clip
  commits. Unseeded, the same film deals other damage, Noa lives, and the clip's `0x10` reads
  missing. The frame cost's, not a cue rule: with the frames priced from what they link
  ([a frame's work](../../subsystems/battle-stage-camera/frame-step.md#a-frames-work-is-what-it-links)) the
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
  ([`FUN_800508DC`](../../subsystems/audio/voice-shouts.md#the-second-shout-trigger---the-animation-cue-track-fun_800508dc)):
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
holds. [`film-cues.py`](../../../scripts/ci/film-cues.py) holds that channel of the
committed film sets to [`film-cue-baseline.json`](../../../scripts/ci/film-cue-baseline.json):

```bash
scripts/ci/cast-sequence-batch.py scripts/ci/film-sets/seru.txt --out captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru
scripts/ci/film-cues.py --check captures/films/seru captures/films/enemy --propose /tmp/cues.json
```

The sets are batch files under [`film-sets/`](../../../scripts/ci/film-sets/): the Seru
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
[`baseline-loosenings.toml`](../../../scripts/ci/baseline-loosenings.toml) entry, which
[`check-baseline-loosening.py`](../ratchet-integrity.md) enforces on the file alone.

### The gate set

Filming all four sets takes most of an hour, so the
[full gate](../build-and-test-speed.md#the-full-gate) films one small fixed set,
[`film-sets/gate.txt`](../../../scripts/ci/film-sets/gate.txt): a dozen short films drawn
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
