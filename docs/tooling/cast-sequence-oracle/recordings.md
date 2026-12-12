# Cast-sequence oracle: what each side records

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the retail probe's and the engine recorder's files, columns and the ghost trace.

## Retail

The probe loads a library PCSX-Redux battle state, taps CROSS past
any prompt, and on the caster seat's action state `0x0A` writes
`actor[+0x1DE] = 2`, `+0x1DF = spell`, `+0x1DD = target` (the injection
[`autorun_w3a_cast_oracle.lua`](../../../scripts/pcsx-redux/autorun_w3a_cast_oracle.lua)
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
[the pairing rule](pairing.md)). A second file, `body.csv`, holds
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

## Engine

The driver runs `retail-compare --images --filter <state>` with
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
([battle HUD](../../subsystems/battle-hud.md#a-figure-field)). A still's replay of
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
`battle_korb2_ghost_knight_neo_windhash_mid_cast` reads `.893` to `.967`. Harness seats. Seated, its two streams agreed draw for draw through module phase 3, and the hit pass drew five `rand()` in retail and four in the engine: the engine lacked Neo Windhash's Curse roll ahead of the damage call ([cast module](../../subsystems/cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)). With it the hit lands retail's `771` (not `807`) and the film reads `.971`.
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
cost](../../subsystems/battle-stage-camera/frame-step.md)): both films read cue `1.000`, Lip King's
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
[battle-stage-camera](../../subsystems/battle-stage-camera.md)) is kept, since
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

## The ground carries the facing

An earlier actor of retail's round leaves its seat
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

On `battle_korb2_kemaro_strike`'s walk back the two files part on one word: at the
same ghost position retail's morph weight is a pass behind the engine's (cursor `80`,
weight `0`, where the engine's slot held `1024`), and the engine's front slot stood a
pass behind its body's drawn position. The node tick shifts the ring after the pass's
root motion, and the engine had pushed it before, so every ghost stood a pass further
back than its pose ([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)).
The next-entry rule never reaches the ghosts here: of the three films' ghosts only two
sit on a clip's last keyframe with a fraction, so the live actor's words it reads are
not what parts them.
