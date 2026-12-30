# Cast-sequence oracle: what each side records

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the retail probe's and the engine recorder's files, columns and the ghost trace.

## Retail

The probe loads a PCSX-Redux battle state from the library and taps CROSS past any prompt.
On the caster seat's action state `0x0A` it injects the cast by writing
`actor[+0x1DE] = 2`, `+0x1DF = spell` and `+0x1DD = target`, as
[`autorun_w3a_cast_oracle.lua`](../../../scripts/pcsx-redux/autorun_w3a_cast_oracle.lua)
does. This is past the command-flow validator and before `0x0C` reads the category. Retail
then loads the module and runs it as usual.

From the caster's cast begin (`0x28`) the probe grabs `PCSX.GPU.takeScreenShot()` every
`--every` vsyncs. From the inject it writes one `meta.csv` row per vsync:

| Column | Source |
|---|---|
| action state, module phase, acting seat | `ctx[+0x07]`, `ctx[+0x279]`, the seat |
| frame step | `*(0x1F800393)` |
| context words | `ctx[+0x6D8]` / `+0x6DA` / `+0x87C`, PROT 0903's countdown |
| HP | every seat's |
| `frame` | the main loop's frame counter `gp+0x480`, read at `0x8007B798` |
| `c276` | the side-band applier stage `ctx[+0x276]`, which a module's stream-wait arm polls |
| `xaspan`, `cdbusy`, `cdmode`, `cdread` | the words the stream poll `FUN_8003DE7C(1)` reads: `gp+0x91C` (the countdown that only the development path steps), `0x8007BA70` (that path's cell), `0x8007B83C`, `0x8007B8C2` |
| `rand` | the BIOS `rand()` seed word `0x80009010` |
| `cost` | the frame-cost ring's newest entry: `0x80084098` at the cursor `gp+0x440` less one, the hblanks that the last finished frame cost |
| `fade_back` | which ordering table links a screen fade's quad: `2` the current record, `1` only the other, `0` none ([the pairing rule](pairing.md)) |

A second
file, `body.csv`, holds per vsync the acting seat's clip `+0x1D9`, node cursor
`+0x68`, live pair, body pair `+0x3C` / `+0x40` and the camera focus with its
tween endpoints, then the heading `+0x46` and the live and body pairs of the
seat's target `+0x1DD`: the series a summon close-up's framing and a strike's
walk are read off. A third, `cam.csv`, holds per vsync the live pitch, yaw and
TR trio with the yaw and TR z records of the tween table `ctx[+0x118C]`
(increment, endpoint): the walk of a module's shot. At cast begin it also logs
each pool slot's ground pair `+0x34` / `+0x38` and facing `+0x46` (`done.txt`,
`x:z:facing`). With `LEGAIA_PRE_TRACE=1` the probe also writes `pre.csv`, one
row per in-battle vsync before the inject: the action state, the acting seat,
the frame step, the yaw counter `ctx[+0x6DA]`, the strike cursor `ctx[+0x15]`,
and for seats `0..3` the committed and staged clip, the rate `+0x21D`, the node
cursor, the live pair and the per-action total `+0x00` (seat 3's live HP), then
the battle camera: the live pitch, yaw, TR trio and focus trio, the depth word
`ctx[+0x6D0]` and the tween table's nine `step:end` records.
`LEGAIA_PRE_SHOTS=1` adds a frame (`pre_NNNNN.raw`, named in the row) on each
vsync of a strike, return or Done state (`0x1E..0x20`, `0x50..0x5A`).
`LEGAIA_PRE_SHOTS=2` also shoots the action seed and the walk-in (`0x0C..0x1D`),
before the inject and, ahead of the cast, after it: the frame an earlier seat's
seed recentre lands on and its approach run, every vsync (`r_NNNNN.raw`). A
monster-pick run from a `*_first_menu` state therefore records every party turn
before the cast, including the camera through a combo's Done tail (`koru_strip_forced` with
`--monster-pick --retail-only` films Gala's Lightning Storm into the Done arm
the `koru_pre_*` states hold). The run uses the recompiler (`--fast`) unless a
formation is forced, and `run_probe.sh` stages the disc in a private directory,
so no `.ppf` beside the image reaches it.

## Engine

The driver runs `retail-compare --images --filter <state>` with
`LEGAIA_RC_CHILD_LOG=1` once to get the image child's command: the card-load
resume, `--battle <row>`, the stage, the HUD bars and the RNG seed. The still itself is not used, so
`LEGAIA_DIAG_RC_SEED_ONLY=1` skips the second run that would take it. A child that gets no GPU device is
started again, and the driver refuses a command from one that never got a device, because that command
is incomplete. It then
runs that command without the state's own drive and gate, with the cast seeded and
the recorder on:

| Variable | Value |
|---|---|
| `LEGAIA_BATTLE_INFLIGHT` | `caster,spell,target;ground` - dispatched at the first prompt, every combatant seated on retail's ground pair at cast begin; the ground list is re-keyed from pool slots to engine slots (monster `m` at `party_count + m`) |
| `LEGAIA_BATTLE_MONSTER_CAST` | `seat,spell,p;ground` instead, for a monster caster |
| `LEGAIA_DIAG_CAST_SEQ` | the recording directory |
| `LEGAIA_DIAG_CAST_SEQ_SEAT` | only a cast by this seat (retail numbering) starts the recording |
| `LEGAIA_DIAG_CAST_SEQ_EVERY` / `_TAIL` / `_MAX` | frame cadence in ticks (`1`; `0` writes the rows and draws nothing), ticks past the Done band before exit (`60`), frame cap (`2000`; the driver passes `4000`, past the retail side's span) |
| `LEGAIA_DIAG_CAST_SEQ_SETTLED` | `1` draws each frame until two readbacks agree. By default a frame is drawn once, and drawn again only if a texel came back transparent |
| `LEGAIA_DIAG_PIPELINE_THREADS` | `0`: the child builds a pipeline when it first draws with it, and does not warm up the ones it never uses |

The engine child starts from a replay of the state, so several values have to be copied from
the recording or the state. They are harness seats: no play path sets them.

### HP

Each seat's HP comes from the recording's cast begin (`retail_cast_hp`) and replaces the
state's HUD bars. A `--monster-pick` recording plays the party's turns up to the pick, so the
caster and its victims have other HP when the cast begins, and the capture-class wrappers add
the attacker's `hp >> 8` to the roll (`0x801DD728`). Bloody Horns from
`battle_tunnelc_xain_strike` hits Gala for `595` in retail. On the state's bars (Xain at
`9511` where retail's turns left `7145`) the same draws give `605`.

A monster that those turns killed is seeded dead and faded out (`0` HP, `d0`) where the state
has it alive (`battle_garmel_zenoir_strike`'s harvest rounds leave seat 3 at `0`, the state at
`279`). The difference in that film's roll comes from the frame step and not from the dead
seat.

<a id="the-casters-mp"></a>

### The caster's MP

The caster keeps the state's MP. The probe injects at the command state `0x0A`, before the
Magic band's debit at `0x28`. That debit is a halfword `subu` with no floor
(`0x801E4584..0x801E4594`): Vahn's `27` MP in `party_basic_attack_vs_gobu_gobu` pays a `45`-MP
Seru as `65518`, and a film whose readout box opens on the caster (Spoon, Horn and the other
ally-target casts) shows `65518` over the MP field's `/` ([battle
HUD](../../subsystems/battle-hud/chrome.md#a-figure-field)). A still's replay of a mid-cast
state adds the price back, because its capture has paid. A film must not, so the driver sets
`LEGAIA_SEAT_SEED_MP_UNPAID` and the engine's own debit, which wraps as retail's does, applies
to the state's figure.

Only the readout `+0x174` has that figure. The probe raises the live word `+0x150` to `999`
so that the cast passes the queue builder's MP check, and the debit applies to both: RAM
images of Ozma's film read `744` live beside a readout of `65308`. The engine's inject sets the
two the same way (`World::dispatch_inflight_seed`).

A recording that opens after the debit already holds the paid figure, so the driver adds it
back as a still does (`retail_cast_already_paid`: the recording's first action state above
`0x28`). `battle_nilboa_rock_lizard_earthquake_mid_cast` opens at `0x70` with Rock Lizard at
`0` of `150` MP. Without the credit, the engine's monster could not afford Earthquake, struck
instead, and the recorder logged no cast frame.

### Stance and random stream

A `--physical` film keeps the state's drive, which commits Spirit for the whole party while a
monster casts (`BattleDrive::Action`). On its own, its victims would always be guarded. At the
gate tick the film therefore sets two values from the state:

- The party's stance (`LEGAIA_FILM_GUARD`: the recording's `guard=`, else the state's own
  `+0x1DE`), including a member who is out of the stance.
- The world `rand()` stream, to the state's seed word `0x80009010` (`LEGAIA_FILM_RAND`).
  `--no-state-rand` leaves it, `--rand-at` replaces it, and `--rand-track` keeps it for the key
  that the track leaves out. A `--strike-deal` film does without it, because it sets every hit
  to its own word. Both together moved `battle_map02_mad_ogre_strike`'s landed hit onto the
  other swing.

The gate is the state's instant, so the replay's draws and commits before it no longer matter.
With both set, the damage is retail's:

| Film | Retail's damage |
|---|---|
| `battle_chitei2_gilium_thunder_storm_mid_cast` | `583` / `745` / `544`, unguarded |
| `battle_tunnelc_xain_terio_punch_mid_cast` | `366` / `362` / `347` |
| `battle_korb2_ghost_knight_neo_windhash_mid_cast` | `771`. The streams agree draw for draw, with Neo Windhash's Curse roll before the damage call ([cast module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)) |

With the stream set, an arm's number of passes also shows in the random numbers.
`battle_retona_lip_king_kiss_of_death_mid_cast`'s two streams agree draw for draw until its hit
roll, which is arm 4's coin. Arm 3 arms the countdown `scalar << 7`, arm 4 drains
`scalar * step` a pass (`0x801F8C6C..0x801F8CA4`), and the pass that runs it out draws
`rand() & 1` (`0x801F8CBC`). Retail's last seven passes run at step `3`
(`27 x 4 + 7 x 3 = 129`, `34` passes), because the voice line's read stops loading the frame at
vsync `448`, `444` after its start, and the arm's own frames cost step `3`. The Lippian
recording drops at vsync `445`, after `28` passes at `4`. On a step track, `26`, `27` or `28`
passes at `4` roll retail's hit on both films, and `25` or `29` roll the miss, so the arm table
has the drop at `27` passes (`CAPTURE_ARM_READ_TAILS`, [the arm's
cost](../../subsystems/battle-stage-camera/frame-step.md)).

### Other state

A monster's AI counter `0x801C8FE4` travels with the state
(`LEGAIA_SEAT_AI_COUNTER`): PROT 0964's strike forks on it, and a replay that starts
from a cleared word plays another element's arms.

The child's mode-3 cycler and mode-4 scroller seats (`LEGAIA_SEAT_CLUT_FX`,
`LEGAIA_SEAT_VRAM_RECTS`) are dropped with the drive. Each holds one capture
instant, so a whole run under them would keep the evolved-Cort arena's flesh on
one palette and one scroll where retail's keeps cycling. Their phase is then
the engine's own, and nothing aligns the hue clock with retail's.

The backdrop's slot-1 angle (`LEGAIA_BATTLE_BACKDROP_YAW`,
[battle-stage-camera](../../subsystems/battle-stage-camera.md)) is kept, since
its phase is the capture's, but a gate film releases it on the gate's frame,
and a film from a pre-cast state on the cast's begin `0x28`, the recorder's first frame. From
there the angle advances half a frame step a frame, as in retail. If it were held to the end,
`rikuroa_caruban_pre_fire_breath`'s horizon mist arc would not move while retail's sweeps across
the HP-bar settle `0x51`.

### The recorder's files

The child is a `--screenshot` run, so it is tick-locked, and the recording is
deterministic. The recorder starts on cast begin `0x28` and writes the frame
already cropped and box-filtered to the compared `320 x 224`
(`Frame::from_engine_capture`, the corpus's alignment). Its `meta.csv` uses
retail seat numbers: the engine packs the party ahead of the monsters, and the
recorder maps them back. Beside it, `cam.csv` holds the live camera pose per
tick (pitch, yaw, TR trio), the engine half of the retail side's file, and
`body.csv` the acting seat's clip `+0x1D9`, staged byte `+0x1DA`, whether the
clip loops, its cursor in sixteenths of a keyframe, the live pair, then the
body pair, heading and the target's two pairs, as the retail `body.csv` does. It shows
a clip that ends early or late, or a struck body that does not slide where
retail's does.

### Camera at the start

The child drops the capture's drive and runs no earlier actor, so its camera is not where
retail's was. On cast begin it takes retail's pose from the recording's first row of that
state (`LEGAIA_DIAG_CAST_SEQ_SEAT_POSE`, `retail_opening_pose` in the driver): `cam.csv`'s
pitch, yaw and eye with `body.csv`'s focus. This changes no game state. With it, the framing
of `0x28` and `0x29` follows retail's to a couple of units.

A `--physical` film opens on the state's own instant, which can be in the middle of a glide. It
takes the camera from the state's RAM on the gate's tick, as the retail-compare seed read it
(`rc/report.json`'s camera detail, `state_camera_pose`), and not on `0x28`, because its drive
plays the round through the cast's `0x28` first. The recording's first row is not that instant:
the probe writes it after the first vsync has run, and on a capture-band state that vsync can
hold a module's pass (`battle_map02_lip_kid_kiss_of_death_mid_cast` is in `0x70` ahead of PROT
0955's arm 0 at TR z `4729`; its first row has `3943`, one step-`3` pass into arm 0's shot with
increment `262`). A recording older than the report falls back on the first row.

A state saved after a module arm's shot needs two more values at the gate:

- **The shot.** The replay's arm built its shot from its own camera position, and setting the
  pose changes the live words but not the tween table
  (`battle_map01_lippian_kiss_of_death_mid_cast`'s retail table walks TR z by `301` and the yaw
  by `14` a vsync). The still's child has retail's endpoints and the vsyncs left
  (`LEGAIA_SEAT_MODULE_SHOT`, `RetailBattle::module_shot_seat`), and the film re-arms the shot
  onto them from the seeded pose. An arm that drifts the camera words itself every pass after a
  one-frame cut has no shot (`RetailBattle::cam_drift_owned`) and takes no seat, because the
  cut's increment is its whole gap.
- **The caster's clip cursor.** A module that gates on its countdown leaves the clip
  free-running, so a replay can reach the gate with the lips shut where retail's frame has them
  open. A `--physical` film takes the cursor from the state's RAM (`state_opening_cursor`), and
  from the recording's first row (`retail_opening_cursor`'s `first_row`) when the state cannot
  be read. The first row is a pass late.

## The ground carries the facing

An earlier action in the round can leave a seat turned. The range law measures a target by its
body pair, the pose centroid rotated by that facing, so the facing changes the distance. The
engine child sets each slot's recorded facing together with its position
(`BattleState::forced_ground_facing`, read from the `x:z:facing` tokens of
`LEGAIA_BATTLE_MONSTER_CAST` / `LEGAIA_BATTLE_INFLIGHT`).

In the recording from `battle_tunnelc_xain_strike`, Gala had struck Xain earlier in the round
and faced `839`. Her body pair is `425` from Xain against a reach of `416`, so Bloody Horns' arm
0 walks one pass in. `--range-trace` reads arm 0's poll (`ra = 0x801F7280`) on Gala's body
`(85, 374)`, and both sides walk Xain one step to `(388, 575)`. A recording made before the
probe wrote the facing has bare `x:z` pairs and misses the walk. Record it again with
`--recapture`.

## Creature and long arms

Both sides also write `creature.csv`, the summon creature's clip, staged byte,
cursor, stand and facing per row (slot 7's `+0x1D9`, `+0x1DA`, node `+0x68`, `+0x34..+0x38`, `+0x46`), then its shatter word `+0x1BA`, colour word `+0x04` and state byte `+0x21C` (the retail side adds the HP word `+0x14C`; the engine's row holds its root speed, target and rate between), so a
walk or a clip that the engine lacks shows as a difference in the columns. Jedo's creature, for
example, stayed at `z = -0x800` where retail's advanced to `-0x400`. The Done band includes a flute's flee
state `0x65`, so the Spikefish cast ends cleanly. 

A cast's arm can run longer in retail
than its countdown gives. The frame step stops at 4 while a heavy arm's real frame runs
past 4 vsyncs, so the module's word drains slower per vsync. Ozma's arm 6 runs 462
vsyncs to the engine's 191. The pairing keys on arms, so those frames pair by arm.

## The ghost trace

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

## The position trace

`LEGAIA_PAIRS_TRACE=1` in the recorder's environment writes `pairs.csv`, one row per in-battle
vsync before and after the inject: the action state, the acting seat and the frame step, then
per pool seat `0..7` the live pair `+0x34` / `+0x38`, the body pair `+0x3C` / `+0x40`, whether
the colour word `+0x04` is raised, the clip `+0x1D9`, the node cursor, the facing `+0x46` and the
status word `+0x16E`. These are the inputs of the separation pass `FUN_80051078`. The engine writes the same columns with
`--engine-env LEGAIA_DIAG_CAST_PAIRS=1` (`engine/pairs.csv`, no header, engine ticks). Comparing
the two files showed two film defects: a bystander pushed by a separation pass retail does not
run, and a Numb member whose idle retail holds on one cursor
([engine seeds](engine-seeds.md#the-inject-and-the-gate-stand-on-the-captures-bodies)).

### Notes on the ghost ring

The node tick shifts the ring after the pass's root motion, so a ghost has the pose of its own
pass. The morph weight of `battle_korb2_kemaro_strike`'s walk back shows this
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)).
The next-entry rule does not affect these films: only two of the ghosts in the three films are on
a clip's last keyframe with a fraction, so the live actor's words it reads are not the cause of
their difference.
