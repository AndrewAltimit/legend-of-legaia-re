# Battle states: effect parts and billboards

Part of the [retail comparison corpus](../retail-compare.md): effect parts, billboards and fades
whose state depends on the passes or random draws before the capture, and how the image child
copies them.

An effect *part* is a node ticked by `FUN_80021DF4` and described by a *record* in a module or in
the battle overlay. Each word copied from the RAM is taken back by [the display
lag](battle-casts.md#replayed-casts), because the displayed frame is two passes older.

<a id="parts-a-module-seats-on-every-pass"></a>

## Parts seated on every pass

Some module arms spawn a record on every pass they run
(`cast_module_camera::per_pass_spawn_records`: PROT 0962's rays, the every-pass spawns of 0915,
0931 and 0934). The number and ages of the live parts depend on how long retail's frames were, and
PROT 0962's arm 1 also rolls each ray `rand() % 0x1000` about Z. The replay reproduces neither.
`cort_evolved_ultra_charge_mid_cast` has 33 rays, `128` units of age apart (four vsyncs a
pass, longer than its step-`3` history). The engine's step-`2` passes give 47 rays at `64`,
each at another angle.

The image child therefore takes the state's live parts of those records
(`RetailBattle::cast_parts`: `FUN_80021DF4` nodes, kill bit `+0x10 & 8` clear, record `+0x48` one
of them) as `LEGAIA_SEAT_CAST_PARTS` and writes each over the replay's part of the same record on
the capture frame (`SummonScene::install_part_snapshot`): position, rotation banks, wait `+0x54`
and the `+0x9C..+0xCC` channel block. Surplus parts are removed, and missing ones are
cloned from a live one. No new record is made up. The frame scores `.809` with these parts
copied and `.580` without.

With the parts copied, the score does not measure the per-pass spawn pattern: how many rays
the engine keeps alive, how far apart in age, and at which angles. The `.580` measures the
engine's own pattern (47 rays, `64` apart, its own stream's angles). To measure the
pattern, use the [cast-sequence oracle](../cast-sequence-oracle.md) without the copy.

### Records in the snapshot

The age of a part that is spawned once usually follows a counter that the replay already
aligns, so the snapshot covers only these:

| Records | Why |
|---|---|
| per-pass spawns (above) | number and age depend on the passes |
| PROT 0930's sparkles: the stager spawns a volley on every op-`0x20` call of its looping record `0x801F857C`, each at a `rand()` spoke | the number of volleys is the side-band wait's length; `horn_summon_mid_cast` `1.000` |
| Ultra Charge's camera-locked discs (`0x801F87F4` / `0x801F884C` / `0x801F88A4`, `ULTRA_CHARGE_SHOT_DISCS`) | from the raw RAM they drew larger than retail's (`992` against the engine's `972` on their growth channel) and lowered the score to `.736`; taken back by the lag they match. The module's rings scored no better with the same treatment and stay the replay's |
| Void Accessories' records (`VOID_RECORDS`) | the star turns `+0x84 = -256` a step from arm 0, and the replay's passes do not fall on the capture's steps |
| parts that a capture-cell stager spawns with `rand()` rolls (`ROLLED_STAGER_RECORDS`): Call Wave's rays (`0x801F7970`: wait, lean rate `+0x84`, spread, length and roll each a draw), Final Crisis's shards (`0x801F7E80`), the Rogue strikes' rays (`0x801F9008`) | their random values; the lean rate is copied with the usual words. `zeto_call_wave_mid_cast` has two volleys of eight. With the copy the whole fan matches retail's rays, the lower half over the floor that both sides draw first ([battle-stage-camera](../../subsystems/battle-stage-camera/background.md#where-the-grid-sorts)) |
| the Rogue strikes' two glows, while a PROT 0964 id (`0xAF..=0xB2`) is acting | see [below](#glows-of-the-rogue-strikes) |
| Big Wave's waves | see [below](#waves-of-big-wave) |

### Taking a word back

The part tick integrates the render banks, the position (velocity and heading speed) and, in
render modes `2` / `6`, the channel block at the rate `>> 3` a vsync, and reduces the wait by `8`.
Each copied word is taken back by that much for the lag (`displayed_part_halfword`). With
the raw RAM values, the sparkles were too far in by the distance that a volley drifts
(`.967`), and
`cort_evolved_ultra_charge_mid_cast`'s rays read `.822` against `.886`.

- **Length of the lag.** The two passes' own steps are used (`pass_steps`), not twice the
  history's step. Ultra Charge's capture holds sixteen clamped `0x2BC` entries: the largest entry
  gives step `3`, but every pass whose entry is the clamp ran step `4` ([a drive's
  frame](displayed-frame.md)), and its consecutive rays are four vsyncs apart. Taken back six
  vsyncs the rays read `.894`, eight `.901`.

- **Saved after the flip.** A capture saved after the flip with the current table still empty, and
  the fade linked under the other record (`fade_passes_back` `Some(1)`), takes the parts back one
  pass, the RAM pass's own step (`cast_part_lag_vsyncs`), because the parts tick with the fade
  actor and the newest table drew them at the RAM's words. `horn_summon_mid_cast`'s newest table
  draws each sparkle at its RAM depth-cue level (the middle volley's `0x100` as `0xEFEFEF`, the
  youngest's `0xD00` as `0x2F2F2F`, `scripts/mednafen/ot-raster.py`). Taken back two step-`3`
  passes the frame read `.988`; one pass back it scores `1.000`.

- **Depth-cue level.** A part under a ramp (rate `+0x90`, `(+0x90 * 8) >> 6` a vsync) is copied
  with its level `+0x78`. Horn's sparkles open black (op `0x0C`, level `0x1000`) and fade in at
  `-0x100` a vsync; a volley born inside the lag is black on screen, where a clone of an older,
  lit part was drawn at full brightness. A level at the limit its rate runs toward (`0` fading in,
  `0x1000` fading out) does not show its age and stays the replay's: the post-VM clamp
  `0x80022BC0..0x80022C1C` zeroes a level that went below `0` and saturates one past `0x1000`.
- **A length channel below zero.** In a volley that the module has finished with, the
  length channel `+0xC8` is `0` and the rate is still set. A growing length that rewinds
  below zero is set to `0`,
  because it was restarted inside the lag.

### Rounding per pass

Retail updates these words once a pass and rounds down each time, so they are taken back
pass by pass
over the history's
newest whole passes (`rewound_passes`, as the tick's `level_block` does), with `delta` the pass's step times the
game-speed byte `8`:

- rotation banks `+0x24/+0x26/+0x28`: `(rate * delta) >> 6` (`0x800228B8..0x800228F8`);
- channel block `+0xB4..+0xBA` / `+0xC8`: the same (`0x80021E90..0x80021F98`);
- position `+0x14` / `+0x18`: `((trig * speed + (vel << 12)) * delta) >> 18`.

A bank rate that is not a multiple of eight therefore turns less than `rate / 8` a vsync. At
`rate >> 3` a vsync, Call Wave's rays at lean rates `68`, `-114` and `-21` were `4`, `6` and `2`
units off the displayed roll two step-`4` passes back, and a ray less than a pixel wide is
drawn as different dashes after even such a small turn: `exact` `.9916` (`600` pixels on
three rays), `.9998` per pass.
The Rogue strikes' rays (`0x801F9008`, `+0x84` between `-15` and `15`) turn the same way: a ray at
`+0x84 = 6` turns `3` in a step-`4` pass (`delta = 8 * step`). Rogue Flame scores `.9907` from `.9310`, Rogue Thunder `.8980`
from `.8008`, Rogue Wind `.9438` from `.8661`, and no other battle still changes. Taking
the channel block and position back per pass changes five battle stills by less than
`.0004` (Lizard Tail
up, `rim_elm_gimard_victory` down).

The roll angles confirm the rule: for all eight rays of the displayed volley, the roll less
its value at the spawn is exactly two step-`3` and two step-`4` passes of the ray's rate.
In the state's RAM the two volleys are
forty consecutive BIOS `rand()` words each, five a ray in the order in which
`call_wave_stager_spawns` draws them (`0x801F774C..0x801F7840`), the younger volley ending one
draw behind the state's seed word and the older thirty-five draws before it. The pool hands out
descending addresses, so the first ray spawned is at the highest. Grade `disassembly` + `capture`.

<a id="big-waves-waves"></a>
### Waves of Big Wave

PROT 0946's arm 1 spawns a wave (`0x801F7BF8`, `CALL_WAVE_WAVE_RECORD`) every five frames. Each
closes its radii `+0xB4` / `+0xB6` on the caster at `-16` a vsync and fades its level in at `-64`,
so radii and level give its age. The replay's waves ran on its own passes and drew rays into the
top corners where retail's frame has none; with the values from the RAM taken back by the
lag, the top `60` rows have a mean absolute error of `.13` (`.53` before).

A `--retail-parts` film of the cast from `noaru_slippery_v2_pre_big_wave` passes through the
moment of `battle_noaru_slippery_v2_big_wave_mid_cast` (frames identical to the state's screen).
Its screen is two passes behind the RAM: the youngest wave is not yet spawned, and the oldest is
still at radii `256 / 384`, past the screen's corners.

The rest of that still's difference, a cream body near the camera at `x >= 256` in rows
`112..140`, came from the camera's walk back. The cast's dolly shot moves only the eye, and
the walk back has to use its table ([a shot that moves the eye
alone](battle-drive-capture.md#a-shot-that-moves-the-eye-alone)): `.988`.

The remaining difference was the green star behind the caster, record `0x801F7D34` of arm
5's nine.
Its mode word `+0x9E` is `0x20`: shape `4` of the default draw-kind-4 builder `FUN_80028158`, 
a ring whose radius varies in each column by three `rand()` words (`0x800289F4`,
`0x80028A78`,
`0x80028AA4`), 32 columns here. The star is redrawn with new random words every pass, so
the replay drew other spikes than the frame on screen (`.9523`).

The stream word of the displayed pass's draw follows from the state's seed word `0x80009010`.
The state was run further in PCSX-Redux while counting the generator's callers. Every pass
draws one word in the frame driver's update (`FUN_80046A20`, `0x80046D2C`) and then the
star's `96`. The first word after the load is the driver's, so the state was saved after
its newest pass's draw.
The displayed pass, two back, started drawing its star `2 + 3 * 96` words before the seed
word. The generator can be stepped backwards, so the image child draws the capture frame's
rings from the word that many steps back (`ram_read::displayed_draw_rand`,
`LEGAIA_SEAT_DRAW_RAND`),
and the still scores `.9997`. Grade `disassembly` + `capture`. A module arm that draws from
the stream in its own tick adds words that the RAM does not count. This rule does not cover
that case.

Three paths of the resident executable draw from the stream on every pass of a battle frame:

| Path | Calls | When |
|---|---|---|
| frame driver `FUN_80046A20` | `0x80046D2C`, one word | every pass, in the update |
| default-arm builder `FUN_80028158` | `0x800289F4`, then `0x80028A78` / `0x80028AA4` or `0x80028B08` / `0x80028B34`: three a column | the render pass, for each shape `4` / `5` part |
| burning-body emitter, tail of `FUN_8004998C` | `0x8004A62C..0x8004A87C`, six sites | the per-actor draw, while a body burns |

The rule counts the first two. The results of the third are in the effect pool's children,
which the image child copies whole from the state ([effect pool
billboards](#effect-pool-billboards)).
A cast module's own arms draw in the tick: the stagers with random values, whose parts are
copied from the RAM's words ([parts seated on every pass](#parts-seated-on-every-pass)),
and the streak ribbons
of `FUN_801E1D98`. Big Wave's is the only jittered ring live in the corpus (a scan of every
state's part nodes for a live draw-kind-4 part on shape `4` / `5`), so the count is not
tested against a module arm that also draws.

### Module draws by cadence

A module-side draw is either *per-pass*, made on every pass its arm runs, so the words it takes
depend on how many passes the arm lasts, or *event-driven*, made once per event whatever the
passes do. Read off the disassembly of each site:

| Site | `rand()` calls | Words | Cadence |
|---|---|---|---|
| Call Wave's rays, PROT 0946 `FUN_801F76C4` arm 0 | `0x801F7764..0x801F7808`, five a ray | `40` a call (eight rays) | event: one call a landing of its emitter's wait |
| Final Crisis's shards, PROT 0961 `FUN_801F78A4` arm 2 | `0x801F7998..0x801F79DC`, five a shard | `20` a call (four shards) | event: one call an execution of the caller's op |
| Rogue strikes' rays, PROT 0964 `FUN_801F8BF8` arm 1 | `0x801F8CE4..0x801F8DC4`, six a ray | `24` a call (four rays) | event: one call a landing of its emitter's wait |
| Horn's sparkles, PROT 0930 `FUN_801F7EA4` first arm | `0x801F7EFC`, then `0x801F7F40` / `0x801F7F70` in a loop of four | `9` a call | event: one call a landing of the looping record's wait |
| Ultra Charge's ray, PROT 0962 `FUN_801F69D8` phase 1 | `0x801F6C34` | `1` a pass | per-pass, ahead of the countdown test `0x801F6CB0` |
| Streak ribbon `FUN_801E1D98` | seven for the bottom segment, four a chained one | `0`, or `7 + 4n`, `n >= 1` | by its caller, below |

The three stagers and Horn's are reached only through the move VM's call op (`jalr` at
`0x8002376C` in `FUN_80023070`). The part tick `FUN_80021DF4` takes the pass's step times the
rate byte off the part's wait `+0x54` (`0x80021E2C..0x80021E4C`) and enters the VM only once the
wait is below zero (`bgez` at `0x80022B9C`), and the wait op stores a fresh wait and ends the run,
discarding any overrun. A stager call therefore fires once a landing of its emitter's wait, not
once a pass. How many landings fit in a hold still follows the steps: a wait that spans `n`
vsyncs on step `1` spans more on a longer step, since each landing rounds up to a whole pass.

The ribbon draws nothing when its projected width fails the test at `0x801E1E5C`. Otherwise it
draws its bottom segment and chains upward while the top stays on screen (the loop closes at
`0x801E228C..0x801E2290`), so its count follows the anchor's projection and no roll changes it.
Its callers:

| Caller | Call site | Ribbons | Cadence |
|---|---|---|---|
| Move-FX driver `FUN_801E09F8`, slot phase 1 | `0x801E0CD4` | `4` a pass | per-pass while the slot's counter runs |
| Move-FX driver, phase 2 (flight bolts) | `0x801E12C0` | one a `0xFF` byte of the record's `+0x12` list | per-pass |
| Move-FX driver, phase 3 (bolts after landing) | `0x801E1814` | one a `0xFF` byte of the `+0x16` list | per-pass, the pass that drains the counter included |
| Clip-tag ribbon `FUN_8004CE2C` | `0x8004D240` | `1` a matching actor | per-pass while tag `0x67`'s cursor is in `0xB0..=0xF0` |
| Thunder Needle's ring, PROT 0962 `FUN_801F74A0` phase 4 | `0x801F7A18` | `16` a pass | per-pass while word `0x801F89B0` is at most `0x40` |
| Hyper Crush, PROT 0936 `FUN_801F69D8` phases 5 and 6 | `0x801F74E4`, `0x801F7834` | `16` a pass | per-pass, ahead of the gate |
| Thunder Storm, PROT 0957 `FUN_801F6A14` phase 5 | `0x801F748C` | `6` a pass | per-pass, ahead of the gate |
| Thunder Storm, phase 6 | `0x801F7798` | `6` a pass | per-pass while its ring word is at most `0xC0` |
| Ozma, PROT 0934 `FUN_801F6A40`, four arm heads | `0x801F6EE4`, `0x801F70D4`, `0x801F7354`, `0x801F7554` | `8` a pass | per-pass, ahead of the gate |
| Ozma, fifth arm | `0x801F7804` | `8` a pass | per-pass while the countdown is positive |
| Theeder's bolts, PROT 0904 `FUN_801F69D8` phases 4 and 5 | `0x801F70DC..0x801F7100` | `4` a pass | per-pass while the countdown holds, not on the landing pass |
| Viguro, PROT 0909 `FUN_801F69F4` phase `0xB` | `0x801F71EC` | `1` | event: the pass the countdown goes negative |
| Viguro, phase `0xC` | `0x801F7488` | `16` a pass | per-pass, ahead of the gate |

A call placed before its arm's gate also draws on the pass that leaves the arm, and one
placed after the wait test does not. Beside the ribbons, Ozma's
rings each draw two rumble words a pass and Thunder Storm's arms 4 to 6 eight scatter words a
pass, and the move-FX driver's phase 3 draws from the stream itself (`0x801E1630`, `0x801E1660`,
`0x801E16FC`, picked by the record's `+0xA`). Grade `disassembly`. The emitter records' own
programs, which set how often a stager's wait lands, are data and are not read here.

### Rates changed inside the lag

A channel is taken back with its current rate only if the lag is within the part's current
wait (`part_rate_history`). The program runs to a `WAIT_SET` (op `0x09`) and parks its PC
`+0x70`
past it, and the tick reduces the wait `+0x54` by `8` a vsync, so `(set - +0x54) / 8` is the
number of vsyncs for which the current rates have run. A longer lag reaches into the
previous wait, where the rates were those set by the ops before it (`0x1C` the length rate
`+0xCA`, `0x0D` / `0x2B` /
`0x37` the level rate `+0x90`, `0x14` the radius and height rates). The vsync on which a wait runs
out still integrates on the old rates, so a wait of `n` spans `n / 8 + 1` vsyncs.

Example: the Rogue strikes' rays widen at `+96` for one wait of `248`, then narrow at `-96` (the
ray's width is its length channel: the default arm's shape `1` fans its three pairs `C8 >> 3`
apart). Four of the twenty in `battle_rugi_rogue_rogue_thunder_mid_cast` are on the switch pass at
`384`. Taken back at `-96` they were drawn at `480`, two and a half times retail's beam,
while the displayed frame drew `288`. Taken back across the switch, the three Rogue strikes
read `1.000`.

Two kinds of program keep the single rate:

- one that the walk cannot follow (a loop, a variable-size op, a PC not past a wait);

- one that is looping on its wait. The extension VM's wait-until-flag idiom (`2F 13` / `2F
  14`
  with a delta back onto the `WAIT_SET` before the PC) keeps the part on that wait every pass, 
  so its PC and expired `+0x54` do not show how long it has been looping. `rugi` `P2[72]`'s
  fly-in tube
  grows its radius `2` a vsync for `72` vsyncs, zeroes its rates and loops on `2F 13 0B
  FFFA`. Taken back into the growth it was drawn at radius `128`, where the RAM and
  retail's frame have `144` (`rugi_p2_72_flyin_crossing` `1.000`).

### Glows of the Rogue strikes

Arm 0 spawns the white glow `0x801F9058` and the element's coloured one once
(`ELEMENT_STRIKE_FLUSH_SPARES`). Each grows its radius `+0xB6` by `+0xC2` a vsync during
one long wait, so the radius is `(set - +0x54) / 8` times the rate. The replay's step-`4`
passes never have the same wait value as retail: `battle_rugi_rogue_rogue_thunder_mid_cast`
has the blue glow at wait `880`,
radius `290`, and the replay drew its frame from wait `952`, one vsync short of the
displayed frame, which made the whole disc one step of blue dimmer. Both glows are copied
with the rays, taken back by the display lag. Thunder and Wind score higher; Flame and
Element Change are unchanged.

<a id="a-turning-effect-parts-banks-are-a-clock"></a>

## Rotation of turning effect parts

A part that is spawned once and turns also depends on when it was spawned. The effect-script
walk's table arm (`FUN_801DEA50`) spawns its prototypes from the resident battle overlay (records
below the slot-B image) with the caster's facing turned half a circle, and a prototype with a rate
in `+0x80..+0x84` turns by that rate times the frame step every pass. Retail spawns it on a whole
pass, and its first part tick already turns it a whole step, while the replay's per-vsync spawn
turns it one vsync. The ray fan of the summon invoke clip (record `0x801F5A04`, `-56` a vsync
about Y) shows it: with the flash aligned to the capture's age, the replay's fan was a vsync
further round than the displayed frame's (`freed_summon_mid_cast` `+0x26` `812` against retail's
`644` RAM, `868` displayed), every ray a few degrees off.

The image child takes those parts' rotation trio as the displayed frame held it
(`RetailBattle::action_fx_parts`: `FUN_80021DF4` nodes, kill bit clear, record in the battle
overlay below `0x801F69D8`, a non-zero bank rate) as `LEGAIA_SEAT_ACTION_FX_PARTS`, and writes
each over the replay's part of the same record (`World::install_action_fx_part_snapshot`; a
table-form part is tagged with its record's address). The wait, the PC and the level ramp stay the
replay's, because the program may have rewritten them inside the lag (Swordie's fan reloads its
wait for the fade-out on the captured pass).

| State | With the seat | Without |
|---|---|---|
| `freed_summon_mid_cast` | `.954` | `.906` |
| `swordie_summon_mid_cast` | `.992` | `.939` |
| `shiny_refactor_gimard_precast` (the same fan) | `.928` | `.902` |

### Halted and fading parts

- **A halted part** may be one pass nearer the screen. The actor-list walk `FUN_8002519C` ticks a
  node only while its halt bit `8` is clear (`0x800251E8`). The first walk to find it set raises
  the mark `0x0200_0000` instead (`0x80025298..0x800252A8`), and the next removes the node. A
  marked node was therefore halted inside its own tick a pass before the RAM's, and its walk back
  is one pass shorter (`ram_read::node_lag`). `meta_summon_mid_cast` and `mule_summon_mid_cast`
  hold the same fan in RAM, halted at level `0x132C` nine vsyncs into the flash-in's ramp. Meta's
  is unmarked and drew its rays at `0xCC8` on the screen; Mule's is marked and drew `0xFFA`,
  black. On the RAM's own pass Mule's rays were in the frame (`image` `.986`; `1.000` with the
  marked node's lag).

- **A fading fan** is copied with its level `+0x78` (`fan_level_ramping`). At the end of the
  invoke clip the fan fades out under a depth-cue ramp (`+0x90 = 0xCC8`, `0x199` a vsync toward
  its black far colour). A fan that its program killed on the RAM's pass (`+0x10 & 8`) is still
  copied while the displayed frame drew it short of black (`fan_fading_through_lag`); the kill
  test at `0x80022BB4..0x80022BB8` jumps past the post-VM clamp, so the level reads past `0x1000`.
  `meta_summon_mid_cast`'s newest table drew the rays black at `0xFFA` and the displayed frame at
  `0xCC8`, where the replay's own fan was at `0xFFA` and drew none (`image` `1.000`;
  `freed_summon_mid_cast`'s fan, mid-fade at `0x996`, `1.000`).

### Floor rings

A draw-kind-4 node on the default emitter (`+0x56 == 4`, `+0x9E & 0x6000 == 0`) in render mode `2`
or `6` grows its radii `+0xB4 / +0xB6`, heights `+0xB8 / +0xBA` and length `+0xC8` every pass, so
those words are copied with the banks, whether or not the node turns (`is_growing_default_arm`).
Tail Fire's floor ring (record `0x801F5EB0`, spawned by `FUN_80050ED4` on the struck body's pair
through `World::spawn_battle_record_posed`, which tags its parts like the table arm) holds radii
`224 / 320` at rates `224 / 320` on `battle_gimard_tail_fire_a`. The displayed frame drew it at
half that, almost wholly behind Vahn's boots, where the replay's ring was a white band around
them.

A footstep spawns the same ring where the walker is, so `0x801F5EB0` is also copied with
its position
`+0x14..+0x18` and level `+0x78` (`is_floor_ring`). `battle_jou_cort_181_strike`'s Cort leaves
three rings along his approach. A ring that is being removed (`+0x10` bit 3) is copied if
its level two passes back was not yet black (`ring_fading_through_lag`). Cort's first ring
has `0x1100` at `256` a vsync, so eight vsyncs earlier it was drawn at `0x900`, as the wide
faint ring around the others.

- **The last stomp** depends on the walk's phase at its arrival. Cort's walk is one cycle of his
  12-keyframe clip in retail: five stomps, with the last (gate `13`, read on the crossing's frame
  `12`) on the pass he arrives. The arrival's idle, staged under `+0x1DC` bit 0, takes over
  before the natural-end test, so the walk does not start again and the new cycle's gate
  `1` does not
  fire
  ([settled](../../reference/re-settled-threads/battle/actions.md#a-walk-that-arrives-on-its-crossing-stomps-once)).
  Placed by distance alone, the replay's walk cycle restarted one pass before the arrival
  and fired gates `13` and `1` together. A capture past its arrival therefore has the
  walk's cursor on
  the arrival pass, read off the history rings (`ram_read::arrival_walk_cursor`: Cort's
  `.., 176, 188`, then the idle at `0`, so `200`), and the replay's walk starts at the
  phase with which it restarts on its own arrival pass (`CaptureApproach::arrival_walk`,
  `World::seat_capture_arrival_phase`). Cort's replay then has the capture's two live
  rings.

- **Too many rings.** The snapshot writes the capture's rings over the replay's first ones and
  marks the rest finished, for a capture that holds a ring at all.

- **Missing rings** are spawned. The seed has the ring's scale `+0x72` with its ground
  point, and each ring past the replay's count is spawned through
  `World::spawn_battle_record_posed`, with the seed's words written over it. PROT 0962's charge
  bodies walk Koru in on his run clip, whose effect script stomps code `0x83` at frames `1`, `5`,
  `9` and `13`, but a `0x70` capture puts him on the walked ground, so the replay's walk takes no
  steps. The three `koru_*_mid_cast` states have three of those rings under him, the flat gold
  ellipse of nested bands (radii `224`, `448`, `672`, scale `3072`), and read `image` `1.000` with
  the seat. The engine's own walk stomps the same rings (a cast-sequence film of
  `koru_pre_gigaton_press` shows them from arm 2 on).

### Pillars of the HP-restore cue

`FUN_801E22C8` spawns prototypes `12` / `13` of `0x801F6324` (records `0x801F598C` / `0x801F59C8`)
on each healed seat: a counter-turning pair on library mesh `3`. Its program
(`asset move-disasm file`) turns it `+-1872` about Y, sets the colour word and two morph lanes,
ramps the level to `0` (`+0x90 = -2048`) and waits `472` before fading out.

**Copying the pair.** In a capture at the prompt after a heal, the pair is on that wait,
while the replay starts at the prompt and spawns none. The seed therefore contains all of
it: position, banks,
wait and channel block, with the program counter `+0x70`, scale, colour word `+0x74`, level, turn
and ramp rates and counters (`HEAL_CUE_RECORDS`, `HEAL_CUE_PROGRAM_OFFSETS`).
`battle_menu_rugi_barra_retail` has four (`pc 25`, wait `192`) on Vahn and Gala, while the
HUD's `1595` is still rolling to `1614`.

**Width.** The ring's width is the first morph lane `+0xA0`, which grows by its up rate `+0xB8`
(`91`) a vsync through the whole wait. A `--retail-parts` film of the cue
(`battle_rugi_barra_strike` played on to the round-end regen) steps it `0x111` a step-`3` pass, so
the RAM's `0xC71` is two passes ahead of the rings on screen. The lane is taken back by the lag
(`HEAL_CUE_LANE` through `displayed_morph_halfword`): the still scores `.978`, from `.954` at the
RAM's lane ([settled](../../reference/re-settled-threads/rendering-camera.md)).

**Yaw in the port.** The pair spawns on the cue actor's rotation blob `+0x44..+0x4A` with
`+0x46 += 0x800` (`0x801E2338..0x801E236C`, `FUN_80050ED4`'s `a1 = sp+0x18` at `0x801E245C`). A
`--retail-parts` film of Garnet's Heal (`deene_garnet_pre_heal`) reads `+0x26` `4292` / `2420` on
`0x40`'s first pass, the target's facing `1308` turned half a circle and one turn step either way,
with `+0x24` / `+0x28` at `0`. The port spawned the pair at yaw `0`, which misplaced every
ray (the ring is round, so it did not show there). With the cue actor's turned facing
(`BattleHostImpl::spawn_cue`) the heal
films read, on `--retail-steps`, `.999` (Garnet's Heal, from `.978`), `.997` (Topaz's Hyper Heal,
from `.972`) and `.998` (Orb's Heal, from `.986`).

### Children of a battle burst

The move VM's op `0x17` (`FUN_801F30C4`) spawns twelve children on one of two records
(`0x801F5DA4` wide, `0x801F5D0C` narrow), each with a heading, a spread `+0x3E` and a tail
`+0x98` drawn from `rand()`
([battle-action-helpers](../../subsystems/battle-action-helpers.md#fun_801f30c4---the-move-vms-battle-escape-op-0x17)).
Every such child is copied whole, even if it does not turn: position, banks, wait, the
channel block,
spread, scale `+0x72`, heading `+0x96` and tail (`is_burst_child`). For this the engine's
children are tagged with their record. `battle_melee_hit_spark`'s Somersault has twelve
rays of the narrow kind; the copy moves them only a few pixels, because the displayed frame
shows them a vsync after
their spawn.

<a id="the-effect-pools-billboards-are-stream-history"></a>

## Effect pool billboards

The children of the 2D effect pool (`_DAT_8007BD30`, [effect-vm](../../subsystems/effect-vm.md))
are placed by `rand()`. A master with the randomized-legs flag scatters its records, every child
rolls its UV mirror bits, and the burning-body emitter at the tail of `FUN_8004998C` picks a
random pose object and jitters it before it spawns a fire master
([battle-action-helpers](../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)).
The image child therefore puts the state's own children in its pool on the capture frame
(`RetailBattle::effect_children`, `LEGAIA_SEAT_EFFECT_CHILDREN`,
`World::install_effect_child_snapshot`). Each child's batch is its anim cursor `+0x1C` less
`2 + 6 * frame_cursor`, looked up in the pack0 pointer table at the pool head's `+0x08`.

| State | With the children | Without |
|---|---|---|
| `battle_gimard_tail_fire_a` | `.925` | `.822` |
| `battle_gimard_tail_fire_b` | `.897` | `.807` |
| `gimard_burning_attack` | `.817` | `.786` |
| `rim_elm_gimard_victory` | `.891` | `.888` |

The drawn quads match retail's packets: `LEGAIA_DIAG_FX_ALL` prints each quad's screen bounds, and
on `battle_gimard_tail_fire_a` the near puff spans `x 138..241, y 101..203` against the older
table's `138..240, 101..203`.

### Taking the children back

The pool is updated once a vsync (one sweep), and the children are taken back one sweep at
a time
(`rewind_effect_child`):

- a child whose wait still has its frame's whole delay entered that frame on this sweep, so
  it goes back to the previous frame at wait `0`; any other child gains `8`;
- each takes back one motion step;
- a child on its first frame within `8` of its first delay was seeded inside the window and is
  dropped.

The masters stay the replay's, because a frame draws only children (`effect_children.rs`).

The number of sweeps depends on where in the frame the state was saved. Retail keeps two records
at `0x8007BF30` (`0x74` bytes each, `FUN_8001DAF8`): a display environment, a draw environment and
the ordering table at `+0x70`. The frame-end flip (`0x800171E4..0x80017288` in `FUN_80016E4C`)
puts the current record (`gp+0x434`), flips the index and gives the GPU the table just built, and
the screen shows the buffer that the GPU drew the pass before.

| State saved | Newest table | The screen is |
|---|---|---|
| while the CPU still builds its pass | under the current record | two passes back |
| after the flip | under the other record | one pass back |

The newest table is the one that draws the live children on their current frames and not on those
of the pass before. The lag is the displayed passes' own steps (`pass_steps`), not
`display_lag_vsyncs`, whose `frame_step` reads the clamped history entry `0x2BC` as step `3` on a
battle state where the frame driver stepped `4`.

### Retired children

**After a flip.** `gimard_burning_attack` is an after-flip state with a clamped history. A
PCSX-Redux film of the same cast from `gimard_summon_visible` (`autorun_effect_pool_film.lua`,
`effect_pool_film_match.py`) reproduces the capture's pool exactly at vsync `325` and its
displayed frame to an MAE of `0.2` at `329`. The pool gets four sweeps a pass, and the
displayed
frame drew the previous pass's ten children. On the film's own pools the previous pass scores
`.873`, the RAM's `.805` and two passes back `.806`; the reader gets the previous pass (`.872`,
against `.838` with six sweeps of rewind).

Two of that pass's children (slots 8 and 9) retire before the RAM's pass. An after-flip state's
older table is already cleared, so no table says when a dead slot retired, but the batch's spawn
times do (`cadence_retired_children`). Running the child tick forward from the seed sweep
(frame 0, one decrement into its first wait) gives the age of every live puff: `19, 15, 11,
7, 3` sweeps, a
pair each, one four-sweep pass apart. The dead pair is the next pass older, `23`, which had
retired by the RAM's pass and was on frame 6 four sweeps back, at the far end of the cloud.
With it `image` rises by `.031`. The rule needs evenly stepped live ages (three at least),
no more dead slots on the batch
than the oldest live group, a dead age that has retired, and children that do not move. The rest
of the frame's difference is the creature and camera, which the image gate correctly places
two passes back ([below](#the-double-buffers-phase-is-a-draw-tick-phase)).

**Otherwise** the older ordering table still shows the retired child if it was drawn on
that table's pass. Retirement zeroes only the slot's frame count: the mirror, the position
and the batch stay in memory,
with the anim cursor run past the batch end (the frame loop keeps striding while the delay byte it
reaches is zero). A dead slot whose frame `k` quad (atlas rect, CLUT, page, brightness, mirror
order) is in that table, beyond what the live children account for, is assumed to be on
frame `k` on that pass, with the longest wait that still retires it within the newest pass,
and then taken back
to the displayed pass (`retired_children`). `battle_gimard_tail_fire_a`'s slot 6, a flame puff
that the older table draws at `x 148..238` with brightness `18` and the newer one not at all, is
the faint haze left of the flame on the displayed frame. The puff two sweeps older than it is
missing: its slot has been reseeded, as below.

**A reseeded slot** is not recovered. The burning-body emitter seeds a flame puff every two
sweeps (one a step-`2` pass), each at a pose object that is picked and offset with
`rand()`, into the first free slot. `battle_gimard_tail_fire_b` has ten live puffs of ages
`1, 3, .. 19` sweeps
in slots `0, 9, 5, 8, 4, 7, 3, 6, 2, 1`: the youngest took slot `0`, which was still taken when
the puff before it was seeded two sweeps earlier. The previous puff in slot `0` therefore
retired inside the pass before the RAM's, after that pass's seed. The older table, drawn at
the end of that pass, has the nine puffs of age `3` and up and no tenth. The displayed
frame, a pass further back, still drew the puff on its last frames: a red haze of one to
four 5-bit steps over `2415` pixels by Gimard's tail, to the left of every puff in either
table. Its position was overwritten with the slot and no table drew it, so the state does
not contain it.

**An empty pool** is copied too (`RetailBattle::effect_children` is `None` only when the state
has no pool), because a replay that is behind retail's timing at the capture still has
children that retail has retired. In `rim_elm_gimard_seru_capture_before` the replayed
Gimard is still on its approach clip, and that clip's eight dust puffs drew a glow at its feet,
while retail's pool had only the finished master.

<a id="the-double-buffers-phase-is-a-draw-tick-phase"></a>

## Double buffer phase

`retail_compare_battle::display_lag` (`display_phase`) reads the phase described above: the newest
ordering table, from the effect pool's live children or from the battle floor under the live
camera, compared with the record that the frame-end flip has moved to.

Only the effect children use it, because on an after-flip capture only the state written by
the draw tick is one pass from the screen. The render dispatcher runs the tick pass (the
actors' anim
ticks, the camera walker, the module ticks, the HUD glides) before the draw tick, and an
after-flip state is saved inside the next pass's draw: `gimard_burning_attack`'s current table
holds 242 packets of the next pass, while its pool still has the pass that the screen follows.
The logic words of such a capture already belong to the next pass, so they are two passes past the
displayed frame, as on a capture saved mid-pass.

With the phase used for every value, more images scored lower than higher, so this was not
adopted:
`gimard_burning_attack` by `.160` (its module walk yaw taken back one pass instead of two),
`battle_vahn_tri_somersault_super` by `.036`, `cort_evolved_final_crisis_mid_cast` by `.027`,
`cort_mystic_circle_mid_cast` by `.021`, `s5_tetsu_battle` by `.001`.
`cort_mystic_circle_mid_cast` changed only because of the step: reading a clamped history
entry as a step-`4` pass for every value lengthened a lag that was measured for the others
with the history's largest step, `3`. The two-pass rule and `frame_step` apply to every
logic value.

### Screen fades

Screen fades have their own lag. The fade actor links its `POLY_F4` (`0x2B`, OT bucket `1`) 
into the table of the pass it steps for, so the table with that quad gives the age of the
fade (`fade_passes_back`). `palma_summon_mid_cast` and `horn_summon_mid_cast` were saved
with the current table still empty and the flash-out in the other one at the RAM actor's
own value (`199`, `197`). Their screens are one 5-bit step brighter than that table's
raster
(`scripts/mednafen/ot-raster.py`), one pass of a fade that falls `2.125` a vsync, where the
two-pass rule made the replay's flash a pass too young. Moving the gate of those frames a pass
later moved their sparks off retail's (`horn` loses `.006`). The gate therefore keeps the rule,
and the image child advances only the fades, by `display_lag - display_fade_lag` vsyncs,
after the
gate's own flash alignment (`LEGAIA_SEAT_FADE_LEAD`, `World::lead_screen_fades`).

The bodies of such a state are also one pass back. Each body's anim tick writes its cursor
into the history ring `+0x17A` every pass, and the harness reads the displayed cursor two
slots back. On a state saved after the flip the screen shows the pass just before the
newest, one slot
down (`ram_read::displayed_clip_cursor`). `horn_summon_mid_cast`'s Noa and Gala have rings
`72, 60, 48` and `124, 112, 100` (twelve a pass) and are at `60` and `112` on screen:
`.9361`
to `.9999`. `palma_summon_mid_cast` scores `.9922` to `.9951`. Grade `capture`.
