# Kernel differential findings: cues, records and cameras

Part of [the retail kernel differential](../retail-kernel-differential.md): the battle cue router,
the words behind the records page, counters, the battle cameras, and the field's camera, fades and
tweens. Each entry states what retail's routine does and, where a run exposed one, the defect in
the port. The defects are fixed unless the entry says that the port differs on purpose. A name in
parentheses is the test under `crates/retail-exec/tests/`.

## Battle sound cues, the records page and counters

### Cue router and dispatcher

The battle cue router `FUN_8004FE5C` (`sfx_cue_route`) matches `route_sfx_cue` over the ring, the
dedupe word, both tinted legs' category byte and the CD-XA voice leg. The cue dispatcher
`FUN_8004FCC8` (`cue_dispatch`) matches over every id: the voice arm's two gates, clip slot,
channel and read span, and the ring arm's value, de-dup and cursor wrap. The port declines a voice
id whose span is zero, where retail starts a clip of no length.

### Words of the records page

Each figure on the records page is a word that a battle routine updates. None of the three updates
below had a port, so the page read `0`.

| Figure | Where retail updates it |
|---|---|
| Knockouts, record `+0x98` | The animation cue walker `FUN_800508DC` (`anim_cue_walk`) adds one for each character cry it reaches, before the mute and CD gates (`0x800509BC..0x800509EC`). The rest of the walker matches `walk_anim_cues`. |
| Monsters Defeated, record `+0x9C` | The death arm's credit `0x8004B184..0x8004B29C` (`defeat_credit`) adds one to the party seat that holds the action, once, behind the arm's own `+0x1DC` bit 3. The word is not the magic-rank counter. |
| Max Damage, Max Hits | The combo readout's fold `0x801E88D4..0x801E89D8` (`combo_records`). While the cluster is up and a party seat holds an Attack, each keeps the larger of itself and the string total `DAT_8007BD14` or the push count `ctx[+0x273]`. |

The action seed zeroes the push count and the total (`0x801E2C3C..0x801E2C4C`), with the cast
readout cursor `ctx[+0x262]`. The port carried all three on across actions.

### Escape timer

The timer's HUD actor `FUN_801D2EBC` (`escape_timer`) runs over whole countdowns with random clock
deltas, frame steps and busy frames. It matches `EscapeTimer::tick` and `EscapeTimerHud::step` on
the counter, the flags it fires, the phase machine and its kill bit, the digits and the ink.

### Casino coin counter

`FUN_801F0ADC` (`coin_counter`) runs frame by frame with generated pad words over every purse and
bank shape. It matches `coin_exchange` on the cells, the cursor, the hold, the ceiling, the sale,
the stings and the two flag calls. Opening raises system flag `8` and clears the flag that the
opening script names (`FUN_8003CE9C(_DAT_8007B450 + 2)`, `0x801F0B74..0x801F0B8C`). A sale raises
that flag (`0x801F1000..0x801F1010`), which tells the script that opened the counter whether a
sale was made or the player walked off.

### Cue drainer behind its stream gate

The drainer `FUN_80016B6C` runs over frames whose side-band request and acknowledge words differ
(`sfx_drain`). While they differ, its stream gate (`0x80016BD4`) keeps it from walking the ring,
but the ager runs on, so a cue due on such a frame is dropped. The port acknowledged a request in
the call that stored it and never closed the gate. It runs the swap poller's second-slot walk on
the vsync clock.

## Battle cameras

### Cast camera

The script `FUN_801DC0A0` (`spell_cam`) runs case by case, with the tween builder hooked and the
group aim `FUN_801DCEAC` live, against `spell_cam_inputs` and `spell_cam_case`. The nineteen
cases' shots and hand-offs match. Two inputs differed:

- A slot target is sized by the target's node `+0x58` (`0x801DC35C`, `0x801DC4B8`). The port used
  the party radius, so a monster or Terra was framed at the wrong depth on cases `2` and `4`.
- The group aim counts a monster by its colour word `+0x04` (`0x801DCF54`). The port counted the
  monsters not hidden, so one that had faded out after its death moved the centroid, and one
  frozen in the ice did too.

A group with no drawn member, or a slot code on cases `9` / `0xB` that names a seat not drawn,
stops on the aim's `break`.

Case `7` reads the record's raw `+0x21`. The port asked the first live magic slot; no shipped
record tells the two apart.

### Attack camera of an art

`FUN_801D71B8` (`attack_camera`) matches `attack_camera_framing` over every character, art id,
selector and animation cursor. The art `0x1A` arms also write the target's additive fade `+0x226`
(`0x801D7BCC..0x801D7C2C`, cleared at `0x801D7408` / `0x801D7768` / `0x801D7C4C`), which dims the
target of a Super Art under its opening window. That write had no port, so the tint pass's
`+0x226` arm always read `0`.

### Framing cases

The cases of `FUN_801D5854` run against `framing_case_pose` and the pure poses (`battle_framing`).

| Case | Result |
|---|---|
| 0, 1, 3 | Match |
| 2 | The fixed shot matches |
| 4, 5 | Arm nothing, and match |
| 7 | The midpoint floors (`0x801D662C`), where the port truncated. The pull-in also covers staged id `0x11`. |
| 8, off Close | Skips its target arms even in a scripted fight once the results word `_DAT_8007BD2C` is up (`0x801D69CC..0x801D69EC`). Normal walks the live yaw on by `4 * step / 3` at the battle-over signal (`0x801D6978..0x801D69A4`). The scripted tail (`0x801D6E84..0x801D6EDC`) keeps the live pitch and height over a fixed depth `0x600`. The port had none of these. |
| Far framing | The box's midpoint floors, and the walk gates on live HP (`0x801D7000`), where the port included fallen seats. |

The prologue's three counters match over every case and frame step (`AttackCamCtx::advance`, with
the byte wrap past step `0x20`). A seat past the table is redirected to case 9 behind the
flag-word scrub, with a selector that no arm names. The far framing then runs between whatever
`s0` / `s8` its caller left. No caller passes such a seat.

The swing camera's height `FUN_801F0348` matches (`camera_height`).

## Field camera, fades and tweens

### Follow camera

The per-frame kernels (`camera_follow`) are the ease `FUN_801DB510`, with the composer
`FUN_801DAB90` beneath it, and the focus edge clamp `FUN_801DAA50` after it. They match `compose`,
`ease_step` and `clamp_focus` over generated parameter blocks of every mode and sweep nibble,
attribute boxes, floors, live poses, the hold and force-ease bits and the script focus override.

A mode-1 or mode-2 block over a box with no width, or a sweep over one with no depth, reaches the
composer's `break` guards. The port reads that division as `0`. The census of zone divisions
(`camera_follow::the_zone_divisions_census`) finds such boxes only on four scenes' single-tile
regions, off the walkable floor, so retail never traps.

### Scripted camera mover

The tick of op `0x45`, `FUN_801DC0BC` (`camera_mover`), writes nine of its ten pairs. No block
reads the focus Y pair `+0x1C` / `+0x1E`, so `0x8008911C` holds through a glide, where the port
walked it to the beat's target. Three more rules:

- The tail re-rolls the shake jitter about the mover's own pose, with `FUN_801D9D30`'s arithmetic
  inline. The port skipped it while a glide ran.
- The arming `FUN_801DD310` copies the live globals' low halves into the pair block and stores the
  duration as a halfword that the tick reads signed. The port armed on whole words.
- The progress is the halfword `+0x9C`, so a sum past `0x7FFF` goes negative and the curve runs on
  from there. The port clamped a wider integer and arrived.

The tween builder `FUN_801D829C` and the shake `FUN_801D9D30` match (`camera_tween`).

### Camera zones

The camera-register zone ramp's handler `FUN_80037018`, read from its disassembly, matches
`zone_ramp_tick` over every gate, store width, the retire arm and the zero-span trap. The region
scan `FUN_80017FBC` under the attribute refresh `FUN_800180EC`, and the zone query `FUN_801DBA20`
over the box the refresh latched (`region_scan`), match `refresh_region_attributes` and
`zone_query` on every field scene's region table, at tiles on and around every record edge, off
the grid and in world-map mode.

### Overlay colour tween

`FUN_801DDC20` (`colour_tween`) takes the ramp's progress, `clock - delay`, as a halfword
(`0x801DDCC4..0x801DDCD8`). The port took a word, so a negative delay with the clock past `0x7FFF`
interpolated from a progress `0x10000` too large. The field VM's screen-effect arm seats delay
`0`, so no shipped script reaches it.

### Fade actor

The tick `FUN_80025000` over its step `FUN_80020C14` matches `tick_fade_ramp` at every phase.
Loaded from a template through `FUN_80020B00` and played out, a fade shows on every vsync what
`FadeState` shows. This includes some 40000 vsyncs past its ramp, where retail's halfword duration
count wraps positive and the port's stays at its end; the channels sit on the target either way.

A zero duration differed. The loader's `div` (`0x80020B84`) has no `break` guard, so the R3000's
quotient is used: `-1` for a non-negative difference and `1` for a negative one. The first tick
then clamps onto the target. The port takes the same quotient, because dividing by one would
overflow the channel on a frame step above one. No shipped template has a zero duration.

### Screen-effect widgets

The PROT 0900 widgets run with their spawn and control calls live (`screen_fx`): the shared
interpolator `FUN_801DE4C8`, the mask, the letterbox, the image panel and the scripted sprite,
every record field and packet frame by frame.

- The panel handler draws from its targets, so a `dur = 0` move shows at once. The port kept
  drawing the old latch.
- The sprite's `0x40` byte is tested once, on entry. After a passed wait the next record
  dispatches whatever its first byte is, where the port stopped on a byte other than `0x40`.
