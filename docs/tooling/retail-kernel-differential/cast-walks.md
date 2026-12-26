# Kernel differential: the cast walks and the band shadow

Part of [the retail kernel differential](../retail-kernel-differential.md): the runs that step
whole cast modules, what they compare, and the differences they found. The [drive poll, the host's
half and the seeds](cast-walks-host.md) and the [tick-body walk and larger frame
steps](frame-steps.md) continue this page.

A *cast module* is one of the small overlays, PROT entries `0903..0966`, that each hold one summon
or special attack. Its code is a state machine: an *arm* is one numbered step of it, and a *pass*
is one run of the module, once a battle frame. A *seat* is a fighter's slot in the actor table.
Seats `0..2` are the party, monsters start at seat 3, and a summon's creature stands at seat 7. A
*walk* runs the retail module off its disc image, pass by pass from arm 0 to its end, beside the
port's code for the same module.

## The walks

Most differentials call one routine once for each generated input. A cast module's tick cannot be
tested that way: it is a state machine that runs for hundreds of passes and depends on what the
rest of the battle does between them. A walk therefore runs the whole cast. Between passes the
test does what the battle would have done, such as decreasing a countdown, answering the disc poll
or fading a defeated monster.

| Walk | Test | What it runs |
|---|---|---|
| Stagers | `stager_spawns`, `stager_states` | the routine that a module's parts reach, arm by arm |
| Capture cameras | `capture_cameras` | every capture-class body that has a camera director in the port |
| Phase chains | `chain_ticks` | the bodies whose arms follow one another from 0 to Done |
| Summon cameras | `summon_cameras` | every summon image |
| Tick bodies | `cast_theeder` | the bodies re-entered on every pass ([the tick-body walk](frame-steps.md#the-tick-body-walk)) |

A walk compares the camera. On each pass the port's director gets the inputs that the engine would
give it, and the shot it returns is compared with the one that retail builds. The other writes of
a cast are split across several layers of the port, and the [band shadow](#the-band-shadow)
compares their result. These are the fields of a seat's actor record that the walks compare:

| Offset | Field |
|---|---|
| `+0x04` | Colour word. Zero means that the body is not drawn |
| `+0x0C` | Blend word of a hit tint |
| `+0x10` | HP bar delta |
| `+0x14C` | HP |
| `+0x16E` | Status word |
| `+0x170` | Spirit gauge |
| `+0x1DA` | Staged reaction (a flinch, a knockdown) |
| `+0x21C` | Tint state |
| `+0x21D` | Animation rate |
| `+0x21F` | Impact selector |
| `+0x72` | Render node scale |

The *ground trio* is a seat's three position words, and its *facing* is its heading.

Each walk resets the frame's primitive cursor `0x1F8003A0` every pass, as the frame does. A body's
sprites advance the cursor by their size (Death Game's digit and pointer,
`0x801F8828..0x801F8834`). Without the reset it keeps rising through RAM. After Death Game's
sixty-third round it overwrites the spell table at `0x800754C8`, including the target shape that
the walk uses to set up the cast. With the reset, Death Game runs enough rounds for its heal to be
both capped and uncapped on both seats. Its odd rounds use frame steps of 4, 3, so the last
decrease of the pick timer goes below zero and is clamped (`0x801F880C`).

## Stagers

A module's parts call the stager through move-VM op `0x20`. `stager_spawns` compares every seat
call with all its arguments, each seated part's buffer, the module image, the fades and the
`efect.dat` pool spawns. It also checks that nothing else in the context, the actor records and
the caller has changed. `stager_states` covers the arms that move state. Forty-seven stagers
match. The differences:

| Module | Arm | Retail |
|---|---|---|
| PROT 0959 | 1 | Jumps to arm 5's tail with `j 0x801F87A4` and seats two more records, which the port left out |
| PROT 0919 (Spoon), PROT 0941 (Steal) | 1 | Each spawns into the effect pool: Spoon's effect `0x14`, Steal's 2D puff. The port had neither |
| PROT 0906 | 1 | Stores the summon seat's tint word `+0x04 = 0x3FF00000`, which the port dropped |
| PROT 0966 (Evil Seru Magic) | 4 | Starts with Juggernaut's salmon flash and shake word, which the host never set. The body's epilogue decreases that word every tick, as PROT 0927's does |
| PROT 0927 (Dark Eclipse) | 7 | Varies its caller's `+0x84` and rotation `+0x28` with three `rand()` values. Without this, every ray had the same angle |

## Capture-class casts

### Cameras

`capture_cameras` gives each director the same inputs as the host does. It compares each pass's
call to the tween builder `FUN_801D829C`, the countdown word and every hold (a pass on which the
arm keeps waiting). Every fifth round starts with a framing depth below zero. This can happen in
the game, because state `0x6F` decreases `ctx[+0x6D0]` by `16 * step` a vsync, with no lower
limit, while it waits for the module's seek. Death Game's `/ 4` fix-up at `0x801F7B2C` handles a
negative depth.

| Cast | Arm | Retail |
|---|---|---|
| Water Hazard, Mystic Circle | 0 | Turns the caster onto its target before the shot (a seat's live pair, or the party's centroid for group code `8`) and frames the new heading. The port framed the old one. |
| Melt Spray, Chaos Flare | 2 | Turns on the victim's display pair `+0x3C` / `+0x40`, not on its live pair |
| Stone Circle | 1 | Writes no focus, so its cut looks at the origin, which the prologue set to zero |
| Dead End Crisis | 0 | Lines the party up from `0x80077628` and places seat 3 opposite them before it frames the shot. The port did neither. |
| Hyper Lightning | 6, 7 | Arm 6 starts its countdown again. At frame steps above 1 the port's arm 7 cut to the victim a pass early. |

A separate test (`dead_end_crisis`) runs Dead End Crisis's line-up and the restore in its `0xFF`
arm. It compares all eight records in full, the module's saved words and the context. The
`cort_evolved_final_crisis_mid_cast` capture shows the placed seats and the saved poses.

### Seat writes

- Death Game's picked card (`0x801F922C..0x801F9794`) matches `death_game_outcome` and the arm's
  seat writes, on seats at full HP, slightly below it and badly hurt.
- Melt Spray applies its debuff on the pass where arm 3's countdown runs out, and reduces each of
  the ten halfwords by `(x + 9) / 10`. The port reduced them by a fifth, and turned a stat of `0`
  or `1` into `0xFFFF`.
- Terror Scream's caster bands are checked against the AI picker's jump table, the monster records
  and every formation on the disc. Its arm 3, the turn steal, tests only the Item category. The
  port also required the initiative key, as Kiss of Death does.
- Water Hazard's `0xFF` arm shows seats `0..6` with HP (`sltiu 7` at `0x801F7E08`). The port
  showed the caster at any seat, so a caster at seat 7 lost arm 0's `+0x21C = 9`.
- Stone Circle's sweep matches `steal_sweep_tick` on a Stoned seat and on rolls past the seat's
  HP, and Steal's thief voices match `steal_voice`. Water Column's hit clamp and the wait at the
  end of its arm 7 match the band, for a live victim's clip and for a fallen victim's down clip or
  fade.

<a id="cast-arms-that-scale-by-a-constant"></a>

### Arms that scale by a constant

Some arms scale a stat or HP by a constant, using a multiply by a magic number instead of a
divide. This is easy to misread. All of these arms match their kernels. Fatal Decision's outcome
arm runs on every outcome except the item theft (`fatal_outcomes`). White Shield, Power Charge,
Power Up and the surge run on the pass that leaves their arm. The split hits of Hyper Lightning
and Spore Gas run on varied rolls (`chain_ticks`). Kemaro's arm 17 runs on every formation byte
(`kemaro_spear`), which covers every case of its per-species jump table.

Fatal Decision's whole body also runs pass by pass against `fatal_decision_tick`: every arm's
shot, records, cues, message raises, wheel words, icon offsets and seat stores, the steal against
`steal_party_draw`, and the Numb and Stone refund. Two stores differed. Arm 0 clears the wheel
tick's remainder `0x801F9014` as well as the angle. Arm 2 shows the victim before it hides the
caster, so if the caster is also the victim it ends up hidden.

### Phase-chain bodies

`chain_ticks` runs each body from arm 0 to its Done against the port's pass: the chain runner, the
body's camera director on every pass, the band's caster pre-pass, the party-row rate and the
fold's hit rate. It compares the whole context and all eight records, except the bytes that other
code writes (the fold's HP and reaction, presentation, poses, the cue byte, PROT 0963's lighting)
and the known gaps in the animation-rate rules, which the test lists.

| Body | Retail |
|---|---|
| Dead End Crisis, arm 5 | Keeps the party at rate `2` (`0x801F7524`). The director stopped the party's animation, which kept the engine in its Done band for some 1800 ticks after Final Crisis. |
| Genocidal Cannon | The sweep slows each struck seat and keeps the party row at `2`. The port did neither. |
| Megaton Press | Freezes a victim that plays its `+0x1F2` clip under lead roster `1` |
| Hyper Lightning, arm 7 | Ends on the pass that counts its fourth hit. The director ended a pass later. |
| Replayed caster | The chain runner makes the stage-0 store that returns the caster to idle, not the wind-up pre-pass |

The summon tick bodies' phase walks (PROT 0918, 0922, 0924, 0925, 0927, 0949 and 0958) match,
except for Water Crystals. Its arm 5 is the last one, and the port ended a pass later.

### Spawned records

The capture and chain walks log the record, point, three angles and scale of every `FUN_80021B04`
/ `FUN_80050ED4` call of a pass. Every record that a director places at a fixed point (its charge
records and per-pass spawns) must match one of them. The walk needs the SCUS sine and cosine table
pointers (`0x8007B81C` / `0x8007B7F8`). Without them, every position calculated from a heading
would use zeros.

- PROT 0964's far records use the arm's own focus and angles at `sp+0x20` / `sp+0x10`. These are
  the cut's yaw `0x800 - facing` on a pass with a cut, and the prologue's zeros on the pass of
  `k = 4`. The director gave them the caster's facing.
- Chaos Breath's cloud was one unit off. The arm divides the whole product by six, with a
  multiply-high by `0x2AAAAAAB`, and corrects the sign after the shift.

The chain walk gives each director the module's countdown word as it is at the start of retail's
pass. This makes it possible to compare PROT 0947's trail, whose records depend on the decreased
countdown of the pass, and it matches. The summon walk makes the same comparison over each
director's spawns at fixed points, with the same seats as the host uses. It runs half its casts
with the Battles vibration option `0x800845C8` off. Every module's rumble store, the Puera landing
and Ozma's spray then write nothing on either side.

<a id="the-band-shadow"></a>

## The band shadow

The *band* is the action state machine's part of a cast, and a *band shadow* is an engine `World`
that plays the same cast beside retail. For each capture cast, a `World` is set up from the same
actor records (`World::drive_arm_capture_cast_module`) and stepped through
`World::run_cast_module_code`, with the band following retail's phase. The comparison therefore
includes every layer that writes a seat (director, tick body, band, impact table). The shadow also
gets retail's HP at the start of each pass, and the colour words that the harness sets between
passes (a defeat fade, a settle).

The colour word `+0x04` and `+0x21C` of every seat `0..7` must match. The normal colour word of a
seat is `0x20080200`. In one round out of four, a party member has fallen (clip `8`) and a monster
is faded to `0`. The differences were about which seats a cast writes ([the seat
walks](../../subsystems/cast-module/port.md#the-seat-walks)):

- the loop over seven seats, which the band did not do, and the loops that use the roster byte or
  have no HP test
- Guilty Cross and Mystic Circle hiding seats, and Void Accessories showing them, which happened a
  pass early
- the hit tints of Chaos Breath, Mystic Circle and Element Strike's Wind loop
- party-row tints that skipped a seat killed by the hit

The shadow also compares each seat's status word `+0x16E` against `World::raw_status_word`. Some
of its bits are rolled at random. To compare them, the shadow takes retail's `rand()` stream at
the start of each pass, has every seat's AGL `+0x168`, and gives Glare its one victim. It also
runs the step of the band that applies Glare's roll after the pass on which its arm 2 finishes
counting (`World::drive_fold_glare_on_its_arm`). Glare's Stone, Paralyzing Wave's Numb, Kiss of
Death's bits and Curse All's mark match.

### Exclusions

- The creature seat of PROT 0964 and 0966, because its installer `FUN_801F19EC` is a stub in this
  test.
- Death Game after its spin, because only the retail side gets the button presses.
- The rest of a cast once the band's phase differs from retail's. In most of these cases the band
  stays in an arm one pass longer, waiting for a clip to finish that the harness does not play.
- The rest of a cast for a seat whose HP differs because the band's own damage roll is not the one
  in retail's stubbed wrapper. This matters because PROT 0956's arm 2, for example, marks only a
  living victim.

<a id="the-summon-band-shadow"></a>

## The summon band shadow

`summon_cameras` runs the same shadow beside each summon image. A `World` is set up from the
records with its summon stager armed. It then runs the band's part of the module
(`World::drive_summon_module_pass`: the creature's inputs, the module's pass, the creature and
seat writes) on retail's phase.

### Set-up of a run

- Every run starts after state `0x34`'s hide loop (`0x801E4B30..0x801E4B6C`), with every party
  seat and living monster hidden, as they are for the module's first pass.
- The fallen runs (those with a dead monster) also put the last monster in Stone, so that each
  module's Stone check runs.
- For a visible seat, retail's colour word is `0x20080200`. The engine's is its normal `0` with
  the hidden marker cleared.
- The cameras run with retail's stage positions as well as with the walk's own row, and the
  side-band stage stays set on each image's poll arm.
- For each seat, the damage wrapper `FUN_801DD0AC` returns a scripted series of rolls (small,
  medium, above HP), and the shadow's module rolls use the same (`summon_roll_override`, behind
  `test-drivers`). This compares every pre-hit's division by four, minimum, `HP - 1` clamp and
  kill.
- The walk fills the group list `0x801F6978` with the living row and fades out a dead monster's
  word six passes after the kill. The arms that wait for a seat use retail's rule: a dead seat is
  finished when its word is zero, a living one when its clip is. On fallen runs, seat 3 is left
  off the group list on both sides, which tests Mule's undivided roll for a seat that is not on
  the list.

### Compared values

After each pass, the test compares every occupied seat's `+0x04`, `+0x21C`, `+0x16E`, HP, ground
trio, animation rate `+0x21D` and render node scale `+0x72`, dead seats included, and each
monster's staged reaction `+0x1DA`. Every cast follows retail's phase to its end, including the
modules whose tick body sets the pace. The shadow takes Nighto's result from retail's fork and
resist words `0x801F8534` / `0x801F853C`, and puts Zenoir's creature on its victim for arm 8's
range poll.

The restage byte `+0x1DC` is not compared, because the engine keeps its commit bit in the reaction
channel, which does not run for a seat with no clips. The spirit gauge and spell XP are not
compared either, because the stubbed wrapper never runs the finisher (`FUN_801DDB30`) that fills
them. The [runs with the real damage wrapper](cast-walks-host.md#runs-with-the-real-damage-wrapper) compare both.

### Row and victim differences

| Module | Arm | Retail |
|---|---|---|
| Gilium | `0x11` | Shows the row again. The port left it hidden, and struck the row an arm early. |
| Slippery | 1, 8 | Arm 1 moves TR z while it waits, which the band's poll left out. The port's arm 8 framed the victim of a row that the band had hidden, and its hit tint made dead and Stoned seats visible again. |
| Palma | 3 | Lifts the row by `+0x36 -= 2 p` a pass while its sweep word is under `160 * scalar`, then sets it down (`0x801F70E8..0x801F7144`, `0x801F6FC0..0x801F6FF8`). The port never lifted the row, and its camera followed a lift that the first monster does not make once it is down. |
| Palma, Meta | pre-hits | Stage a flinch. The port knocked a monster down. |
| Jedo | kill arms | Have the dissolve state, the defeat fade and the spell XP |
| Jedo | 30 | Slows the row only in a scripted fight (`bnez` at `0x801F86F4`) |
| Aluru | last | Hides its victim, dead or not |
| Aluru | `0x11..0x13` | Do not show a dead victim |
| Ultimate Rave | row loop | Tests `actor_table[3 + i]` and stores through `actor_table[i]` |
| Ultimate Rave | 8, `0xA` | Store a rate on the victim |
| Juggernaut | 27, 28 | Store a rate on the live row: `2`, and `0` on arm 27 for a monster on its get-up entry |
| Viguro, Gola Gola, Gilium, Palma, Mule | row hits | Skip a Stoned seat |
| Nighto, Zenoir | side band | Skip arm 3 when the band word has run out |
| Zenoir | hits | Do not tint a Stoned victim and do not show hidden seats |
| Vera | fade arm | Stores `0xFF`. The port stepped to 11. |
| Terra | `0x14` | Tests the colour word (`lw v0,4(v1)` / `beqz`), so it neither turns nor slows a dead seat whose fade has finished. The engine's normal word for a visible seat is `0` with the hidden marker cleared, so the port treats a seat as drawn if its word is set or, for a living seat, if the marker is cleared. |
| PROT 0921 | `0xB` | Restores each seat's trio, facing, body radius `+0x58` and size byte `+0x1F` (`0x801F7F40..0x801F7F98`) but not the scale |

Because PROT 0921 does not restore the scale, a Stoned seat stays small: arm 9 shrinks it and arm
`0xA`'s hit loop skips it. The shadow uses the retail mode (`WorldToggles::pin_retail`) for this
pass. By default the port restores the size ([the
switch](../../subsystems/gameplay-tweaks.md#stoned-foes-keep-their-size)).

The tick bodies of Theeder and Gizam set the pace of their side-band arms, so these arms have a
separate test (`the_side_band_arm_steps_over_the_band_word_poll_as_retail_does`). It runs each arm
once with the band word `ctx[+0x6D8]` at its end and once with it still counting. Theeder's arm 1
goes to arm 3, where the port went to arm 2.

<a id="the-fold-on-the-hit-arm"></a>

### The fold on the hit arm

The *fold* is the port's strike for a whole cast, made on one pass. The shadow prepares the cast
as the Magic submenu does, from the spell record in the executable and on the targets that its
shape selects. It runs the stager's strike (`World::drive_summon_strike`) on the pass that leaves
each director's hit arm. On the same pass, retail's module makes the same hit. That pass also
compares the bar delta `+0x10`, `+0x0C`, `+0x21F` and each struck seat's facing.

The fold uses the scripted rolls too. The roll is `0` for a Stoned defender on both sides, because
the wrapper returns `[sp+0x18] - [sp+0x1C]` (`0x801DD4A4`) and its finisher makes the two equal
for a defender in Stone (`0x801DE2DC..0x801DE2F8`). In PROT 0927 the fold has already been used
before arm 26, by the stager's sweeps, which are calls from effect parts that the walk does not
make.

- Eight summons have a hit loop that skips a Stoned seat completely
  (`cast_module_camera::STONE_SKIPPING_HITS`). In the port, the fold staged a flinch on a Stoned
  monster for them, and Iota's arm `0xA` placed one again.
- Some casts turn the row that they strike. Slippery turns it from the camera focus, Gilium and
  Mule from the origin, Meta from `(0, 0x200)`, and Zenoir's splash from the creature. Aluru turns
  its victim to face the creature. The fold turned none of them.
- Ozma's ladder quarters a roll only for a listed seat on a whole-row cast
  (`0x801F8E6C..0x801F8E90`). The fold also quartered a seat off the group list.

PROT 0915's arm `0xC` runs its reach poll live (`jal 0x8004E2F0` at `0x801F7844`), with the battle
outcome byte `0x8007BD71` set to `0xFF` so that the poll does not return "out of reach". The walk
does not play the root motion that moves the creature, so the creature is put on each monster seat
in turn. Its chase hits match.

<a id="the-creatures-seat-7"></a>

### The creature at seat 7

When a seat arm calls the installer `FUN_801F19EC`, the walk makes the installer's writes to the
creature: the caster's ground trio and facing, colour word `-1`, mode word, target, clip, rate
`2`, tint state, impact selector, shatter word and the committed-id ring, but not the node. The
shadow seats its own creature when the host does. On a module with a seat arm
(`ModuleProfile::seat_arm`), this happens when the band's pass reaches that arm
(`module_seat_arm::seat_due`), and the writes that the pass held back follow the installer's
resets. On every other module it happens before the first pass. If the two sides seat the creature
on different passes, the test reports that as a separate difference.

From then on, seat 7's colour word, tint state, status, HP, staged clip, ground trio, rate and
scale are compared, except in four arm ranges (`CREATURE_GAPS` in the test):

- PROT 0905's arm `0xA` rise, which takes effect through the camera nudge on the next tick
- PROT 0908's arm 8, where the walk puts the creature on the victim
- PROT 0922's arm 7 and PROT 0927's arms 12 to 18, whose rate stores wait for the clip cursor
  `+0x68`, which a seat with no clips does not have

| Creature | Retail |
|---|---|
| Palma | The defeat fade starts at arm `0xB`'s exit (`0x801F7CA4`) and the word is zeroed on arm `0xC`'s (`0x801F7D70`). The port ran it six arms late, on arms `0x11` / `0x12`. |
| Jedo | Hidden, with the dim word `0x401004`, until arm 6's pass, then slowed to rate `3` on arm 7 and `2` on arm 10, and hidden on arm 26 |
| Iota, Ultimate Rave | Seat-arm colour word `0`, the start of the fade-in |
| Zenoir | Seat-arm colour word `0x20080200` |
| Vera | Seat-arm colour word `0x3FFFFFFF` at blend `0x1000`, rate `8`; arm 9 fades it |
| Aluru | Seat-arm colour word `0x3FFFFFFF`, hidden |
| Horn, Terra | The seat arm stores no blend word. Terra's arm 4 stores `0x1000`. |
| Nighto | Arm 7 stages clip `1` on every pass and not only on its exit |
| Gola Gola | The exit moves the clip back a step together with the bump |
| Meta | The exit stages idle clip `1` |
| Puera | The port started the wake from the phase at the end of the pass, a whole arm early. It also stepped the clip twice, once here and once in the director |
| Juggernaut, Spikefish | Seated on arm 2's pass, after the stream poll. The port seated them when the arm started. |
| Mushura | Arms 7 and 8 add their quarter term on the last tick of each battle frame. The port added it every fourth tick. |
