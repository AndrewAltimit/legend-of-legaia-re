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
rest of the battle does between them. A walk therefore plays the cast out. Between passes the test
does what the battle would have done: it drains a countdown, answers the disc poll, or fades a
defeated monster.

| Walk | Test | What it runs |
|---|---|---|
| Stagers | `stager_spawns`, `stager_states` | the routine that a module's parts reach, arm by arm |
| Capture cameras | `capture_cameras` | every capture-class body that has a camera director in the port |
| Phase chains | `chain_ticks` | the bodies whose arms follow one another from 0 to Done |
| Summon cameras | `summon_cameras` | every summon image |
| Tick bodies | `cast_theeder` | the bodies re-entered on every pass ([the tick-body walk](frame-steps.md#the-tick-body-walk)) |

A walk compares the camera: on each pass the port's director gets what the engine would give it,
and the shot it asks for is compared with the one that retail builds. The other writes of a cast
are split across several layers of the port, and the [band shadow](#the-band-shadow) compares
their result. These are the fields of a seat's actor record that the walks compare:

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
`0x801F8828..0x801F8834`). Without the reset it climbs through RAM and, past Death Game's
sixty-third round, rewrites the spell table at `0x800754C8`, and with it the target shape that the
walk seats the cast by. With the reset, Death Game runs enough rounds for its heal to land capped
and uncapped on both seats, and its odd rounds walk a frame step of 4, 3, so the pick timer's last
drain goes below zero and is clamped (`0x801F880C`).

## Stagers

A module's parts reach the stager through move-VM op `0x20`. `stager_spawns` compares every seat
call whole, each seated part's buffer, the module image, the fades and the `efect.dat` pool
spawns, and checks that the context, the actor records and the caller are otherwise untouched.
`stager_states` covers the arms that move state. Forty-seven stagers match. The differences:

| Module | Arm | Retail |
|---|---|---|
| PROT 0959 | 1 | Reaches arm 5's tail by `j 0x801F87A4` and seats two more records, which the port left off |
| PROT 0919 (Spoon), PROT 0941 (Steal) | 1 | Each spawns into the effect pool: Spoon's effect `0x14`, Steal's 2D puff. The port had neither |
| PROT 0906 | 1 | Stores the summon seat's tint word `+0x04 = 0x3FF00000`, which the port dropped |
| PROT 0966 (Evil Seru Magic) | 4 | Opens on Juggernaut's salmon flash and shake word, which the host never raised. The body's epilogue runs that word down every tick, as PROT 0927's does |
| PROT 0927 (Dark Eclipse) | 7 | Jitters its caller's `+0x84` and rotation `+0x28` off three `rand()` values. Without it every ray stood on one angle |

## Capture-class casts

### Cameras

`capture_cameras` feeds each director what the host feeds it and compares the tween builder call
`FUN_801D829C` that each pass makes, the countdown word and every hold. Every fifth round starts
on a framing depth below zero: state `0x6F` drains `ctx[+0x6D0]` by `16 * step` a vsync with no
floor while it waits on the module's seek, so a negative depth can reach a module (Death Game's
`/ 4` fix-up at `0x801F7B2C` takes it).

| Cast | Arm | Retail |
|---|---|---|
| Water Hazard, Mystic Circle | 0 | Turns the caster onto its target before the shot (a seat's live pair, or the party's centroid for group code `8`) and frames the new heading. The port framed the old one. |
| Melt Spray, Chaos Flare | 2 | Turns on the victim's display pair `+0x3C` / `+0x40`, not on its live pair |
| Stone Circle | 1 | Writes no focus, so its cut is on the origin that the prologue zeroed |
| Dead End Crisis | 0 | Lines the party up off `0x80077628` and stands seat 3 opposite before it frames. The port did neither. |
| Hyper Lightning | 6, 7 | Arm 6 re-arms its countdown. At frame steps above 1 the port's arm 7 cut to the victim a pass early. |

Dead End Crisis's line-up and the `0xFF` arm's restore also run off the module image on their own
(`dead_end_crisis`): all eight records whole, the module's saved words and the context. The
`cort_evolved_final_crisis_mid_cast` capture shows the placed seats and the saved poses.

### Seat writes

- Death Game's picked card (`0x801F922C..0x801F9794`) runs on seats at full, short and wounded HP
  against `death_game_outcome` and the arm's seat writes, and matches.
- Melt Spray's debuff lands on the pass where arm 3's countdown runs out, and cuts each of the ten
  halfwords by `(x + 9) / 10`. The port cut a fifth, and turned a stat of `0` or `1` into
  `0xFFFF`.
- Terror Scream's caster bands are held against a census of the AI picker's jump table, the
  monster records and every formation on the disc. Its arm 3, the turn steal, tests the Item
  category alone. The port also required the initiative key, as Kiss of Death does.
- Water Hazard's `0xFF` arm shows seats `0..6` with HP (`sltiu 7` at `0x801F7E08`). The port
  showed the caster whatever its seat, so a caster at seat 7 lost arm 0's `+0x21C = 9`.
- Stone Circle's sweep matches `steal_sweep_tick` on a Stoned seat and on rolls past the seat's
  HP, and Steal's thief voices match `steal_voice`. Water Column's hit clamp and its arm 7 settle
  tail match the band, on a live victim's clip and a fallen one's down clip or fade.

<a id="cast-arms-that-scale-by-a-constant"></a>

### Arms that scale by a constant

Some arms scale a stat or HP by a constant with a magic-number divide, which is easy to misread.
All of them run against their kernels, and all match: Fatal Decision's outcome arm on every
outcome but the item theft (`fatal_outcomes`); White Shield, Power Charge, Power Up and the surge
on the pass that leaves their arm; the split hits of Hyper Lightning and Spore Gas on varied rolls
(`chain_ticks`). Kemaro's arm 17 runs on every formation byte (`kemaro_spear`), so its per-species
jump table takes every case.

Fatal Decision's whole body also runs pass by pass against `fatal_decision_tick`: every arm's
shot, records, cues, message raises, wheel words, icon offsets and seat stores, the steal against
`steal_party_draw`, and the Numb and Stone refund. Two stores differed. Arm 0 zeroes the wheel
tick's remainder `0x801F9014` beside the angle, and arm 2 shows the victim before it hides the
caster, so a cast on the caster's own seat leaves it hidden.

### Phase-chain bodies

`chain_ticks` runs each body from arm 0 to its Done against the port's pass: the chain runner, the
body's camera director on every pass, the band's caster pre-pass, the party-row rate and the
fold's hit rate. It compares the whole context and all eight records, except the bytes that other
code writes (the fold's HP side and reaction, presentation, poses, the cue byte, PROT 0963's
lighting) and the rate-rule gaps that the test names.

| Body | Retail |
|---|---|
| Dead End Crisis, arm 5 | Holds the party at rate `2` (`0x801F7524`). The director froze it, which held the engine's Done band for some 1800 ticks after Final Crisis. |
| Genocidal Cannon | The sweep slows each struck seat and holds the party row at `2`. The port did neither. |
| Megaton Press | Freezes a victim that plays its `+0x1F2` clip under lead roster `1` |
| Hyper Lightning, arm 7 | Leaves on the pass that counts its fourth hit. The director left a pass later. |
| Replayed caster | The stage-0 store, its return to idle, belongs to the chain runner and not to the wind-up pre-pass |

The summon tick bodies' phase walks (PROT 0918, 0922, 0924, 0925, 0927, 0949 and 0958) match,
except for Water Crystals, whose arm 5 is terminal; the port ended a pass later.

### Spawned records

The capture and chain walks log every `FUN_80021B04` / `FUN_80050ED4` call of a pass as record,
point, angle trio and scale. Every record that a director places at a literal anchor (its charge
records and per-pass spawns) must match one of them. The walk needs the SCUS sine and cosine table
pointers (`0x8007B81C` / `0x8007B7F8`); without them every placement off a heading reads zeros.

- PROT 0964's far records take the arm's own focus and angle trios `sp+0x20` / `sp+0x10`. These
  hold the cut's yaw `0x800 - facing` on a cutting pass and the prologue's zeros on `k = 4`'s. The
  director gave them the caster's facing.
- Chaos Breath's cloud was one unit off. The arm takes a sixth of the whole product through the
  `0x2AAAAAAB` multiply-high and corrects the sign after the shift.

The chain walk hands each director the module's countdown word as retail's pass opens on it, so an
arm whose records follow the whole drain of its pass (PROT 0947's trail) is compared too, and
matches. The summon walk makes the same comparison over each director's anchored spawns, resolved
on the seats that the host resolves them on. It runs half its casts with the Battles vibration row
`0x800845C8` off; every module's rumble store, the Puera landing and Ozma's spray then write
nothing on either side.

<a id="the-band-shadow"></a>

## The band shadow

The *band* is the action state machine's part of a cast, and a *band shadow* is an engine `World`
that plays the same cast beside retail. Each capture cast runs on a `World` seated off the same
actor records (`World::drive_arm_capture_cast_module`) and stepped through
`World::run_cast_module_code`, while the band walks retail's phase. Every layer that writes a seat
(director, tick body, band, impact table) is therefore in the comparison. Retail's HP as each pass
opens, and the colour words that the harness stages between passes (a defeat fade, a settle),
reach the shadow as they reach retail.

Every seat `0..7`'s colour word `+0x04` and `+0x21C` must match. Seats rest on `0x20080200`. On
one round in four a party member lies fallen on clip `8` and a monster is faded to `0`. The
differences were about which seats a cast writes ([the seat
walks](../../subsystems/cast-module/port.md#the-seat-walks)):

- the seven-seat walk, which the band did not follow, and the walks by roster byte and without an
  HP test
- the hides of Guilty Cross and Mystic Circle, and the show of Void Accessories, which came a pass
  early
- the hit tints of Chaos Breath, Mystic Circle and Element Strike's Wind loop
- party-row tints that missed a seat which the hit had felled

The shadow also compares each seat's status word `+0x16E` against `World::raw_status_word`. To
make the rolled bits comparable it draws from retail's `rand()` stream as each pass opens, carries
every seat's AGL `+0x168`, gives Glare its one victim, and runs the band's after-pass step that
folds Glare's roll on the pass its arm 2 counts out (`World::drive_fold_glare_on_its_arm`).
Glare's Stone, Paralyzing Wave's Numb, Kiss of Death's bits and Curse All's mark match.

### What the comparison leaves out

- The creature seat of PROT 0964 and 0966, which a stubbed `FUN_801F19EC` seats.
- Death Game past its spin, whose pad reaches retail alone.
- A cast from the pass where its band leaves retail's phase. Most of those are a band holding an
  arm one pass longer on a clip settle that the harness does not stage.
- A seat, for the rest of the cast, once the band's own damage roll leaves it on other HP than
  retail's stubbed wrapper: PROT 0956's arm 2 marks only a living victim.

<a id="the-summon-band-shadow"></a>

## The summon band shadow

`summon_cameras` runs the same shadow beside each summon image. A `World` seated off the records,
with its summon stager armed, runs the band's module half (`World::drive_summon_module_pass`: the
creature feeds, the module's pass, the creature and seat writes) on retail's phase.

### How a run is set up

- Every run opens on state `0x34`'s hide loop (`0x801E4B30..0x801E4B6C`), with every party seat
  and living monster hidden, as the module's first pass finds them.
- The fallen runs also stand the last monster in Stone, so each module's Stone skip is driven.
- The summon band's shown word is the engine's resting `0` under a lowered marker, where retail
  writes `0x20080200`.
- The cameras run on retail's stage seats as well as on the walk's own row, and the side-band
  stage is held up on each image's poll arm.
- The damage wrapper `FUN_801DD0AC` answers each seat's calls with a scripted run of rolls (small,
  middling, past HP), and the shadow's module rolls take the same (`summon_roll_override`, behind
  `test-drivers`). Every pre-hit's quartering, floor, `HP - 1` clamp and kill is therefore
  compared.
- The walk seeds the group list `0x801F6978` with the living row, fades a felled monster's word
  out six passes after the kill, and gates the settle arms on retail's rule: a dead seat once its
  word is zero, a living one once its clip is. On fallen runs it leaves seat 3 off the group list,
  on both sides, which drives Mule's undivided roll for a seat that the list does not hold.

### What it compares

After each pass, every seated seat's `+0x04`, `+0x21C`, `+0x16E`, HP, ground trio, animation rate
`+0x21D` and render node scale `+0x72`, dead seats included, and each monster's staged reaction
`+0x1DA`. Every cast walks retail's phase to its end, the paced bodies included: the shadow reads
Nighto's verdict off retail's fork and resist words `0x801F8534` / `0x801F853C`, and stands
Zenoir's creature on its victim for arm 8's range poll.

The restage byte `+0x1DC` stays out, because the engine carries its commit bit as the reaction
channel, which a seat with no clips does not run. The spirit gauge and spell XP stay out too: the
stubbed wrapper never runs the finisher (`FUN_801DDB30`) that fills them. The [live-wrapper
runs](cast-walks-host.md#live-wrapper-runs) compare both.

### Row and victim differences

| Module | Arm | Retail |
|---|---|---|
| Gilium | `0x11` | Shows the row again. The port left it hidden, and ran its row strike an arm early. |
| Slippery | 1, 8 | Arm 1 pushes TR z while it waits, which the band's poll dropped. The port's arm 8 framed the victim of a row that the band had hidden, and its hit tint relit dead and Stoned seats. |
| Palma | 3 | Lifts the row: `+0x36 -= 2 p` a pass while its sweep word is under `160 * scalar`, then sets it down (`0x801F70E8..0x801F7144`, `0x801F6FC0..0x801F6FF8`). The port framed a lift that the first monster does not make once it is down, and never lifted the row. |
| Palma, Meta | pre-hits | Stage a flinch. The port knocked a monster down. |
| Jedo | kill arms | Have the dissolve state, the defeat fade and the spell XP |
| Jedo | 30 | Slows the row only in a scripted fight (`bnez` at `0x801F86F4`) |
| Aluru | last | Hides its victim, dead or not |
| Aluru | `0x11..0x13` | Leave a felled victim dark |
| Ultimate Rave | row loop | Tests `actor_table[3 + i]` and stores through `actor_table[i]` |
| Ultimate Rave | 8, `0xA` | Store a rate on the victim |
| Juggernaut | 27, 28 | Store a rate on the live row: `2`, and `0` on arm 27 for a monster on its get-up entry |
| Viguro, Gola Gola, Gilium, Palma, Mule | row hits | Skip a Stoned seat |
| Nighto, Zenoir | side band | Step over arm 3 when the band word is out |
| Zenoir | hits | Leave a Stoned victim untinted and hidden seats dark |
| Vera | fade arm | Stores `0xFF`. The port stepped to 11. |
| Terra | `0x14` | Tests the colour word (`lw v0,4(v1)` / `beqz`), so it neither turns nor slows a felled seat whose fade has run out. The engine's resting shown word is `0` under a lowered marker, so the port reads a seat as drawn on its word or, alive, on its marker. |
| PROT 0921 | `0xB` | Restores each seat's trio, facing, body radius `+0x58` and size byte `+0x1F` (`0x801F7F40..0x801F7F98`) but not the scale |

PROT 0921's missing scale means that a Stoned seat, which arm 9 shrank and arm `0xA`'s hit loop
skips, stays small. The shadow runs the retail mode (`WorldToggles::pin_retail`) for this pass;
the player default restores the size ([the
switch](../../subsystems/gameplay-tweaks.md#stoned-foes-keep-their-size)).

Theeder's and Gizam's side-band arms are paced by their tick bodies and run in a test of their own
(`the_side_band_arm_steps_over_the_band_word_poll_as_retail_does`): each arm once with the band
word `ctx[+0x6D8]` out and once with it standing. Theeder's arm 1 stores 3, where the port stepped
to 2.

<a id="the-fold-on-the-hit-arm"></a>

### The fold on the hit arm

The *fold* is the port's strike for a whole cast, run on one pass. The shadow arms the cast that
the Magic submenu arms (the spell record off the executable, on the targets that its shape names)
and runs the stager's strike (`World::drive_summon_strike`) on the pass that leaves each
director's hit arm, which is the pass where retail's module lands the same hit. That pass also
compares the bar delta `+0x10`, `+0x0C`, `+0x21F` and each struck seat's facing.

The scripted roll answers the fold too. It reads `0` for a Stoned defender on both sides: the
wrapper returns `[sp+0x18] - [sp+0x1C]` (`0x801DD4A4`), and its finisher sets the first to the
second for a defender in Stone (`0x801DE2DC..0x801DE2F8`). PROT 0927 arrives at its arm 26 with
the fold spent, because its stager sweeps (part calls that the walk does not make) spend it.

- Eight summons have a hit loop that skips Stone whole
  (`cast_module_camera::STONE_SKIPPING_HITS`). The fold staged a flinch on a Stoned monster for
  them, and Iota's arm `0xA` re-seated one.
- Some casts turn the row they strike: Slippery from the camera focus, Gilium and Mule from the
  origin, Meta from `(0, 0x200)`, and Zenoir's splash from the creature. Aluru turns its victim
  onto the creature. The fold turned none of them.
- Ozma's ladder quarters a roll only for a listed seat on a whole-row cast
  (`0x801F8E6C..0x801F8E90`). The fold also quartered a seat off the group list.

PROT 0915's arm `0xC` runs its reach poll live (`jal 0x8004E2F0` at `0x801F7844`), with the battle
outcome byte `0x8007BD71` seeded `0xFF` so that the poll does not answer out of reach. The
creature stands on each monster seat in turn, since the walk plays none of the root motion that
moves it. Its chase hits match.

<a id="the-creatures-seat-7"></a>

### The creature at seat 7

When a seat arm calls the installer `FUN_801F19EC`, the walk runs its creature stores: the
caster's ground trio and facing, colour word `-1`, mode word, target, clip, rate `2`, tint state,
impact selector, shatter word and the committed-id ring, without the node. The shadow seats its
own creature when the host does. On a module with a seat arm (`ModuleProfile::seat_arm`) that is
once the band's pass reaches it (`module_seat_arm::seat_due`), with the seat pass's held stores
after the installer's resets; on every other module it is before the first pass. A side that seats
on another pass is reported as a difference of its own.

From then on, seat 7's colour word, tint state, status, HP, staged clip, ground trio, rate and
scale are compared, except in four arm ranges (`CREATURE_GAPS` in the test):

- PROT 0905's arm `0xA` rise, which lands through the camera nudge on the next tick
- PROT 0908's arm 8, where the walk stands the creature on the victim
- PROT 0922's arm 7 and PROT 0927's arms 12 to 18, whose rate stores wait on the clip cursor
  `+0x68`, which a seat with no clips does not have

| Creature | Retail |
|---|---|
| Palma | The defeat fade starts at arm `0xB`'s exit (`0x801F7CA4`) and the word is zeroed on arm `0xC`'s (`0x801F7D70`). The port ran it six arms late, on arms `0x11` / `0x12`. |
| Jedo | Hidden on the dim word `0x401004` until arm 6's pass, then slowed to rate `3` on arm 7 and `2` on arm 10, and hidden on arm 26 |
| Iota, Ultimate Rave | Seat-arm colour word `0`, the fade-in |
| Zenoir | Seat-arm colour word `0x20080200` |
| Vera | Seat-arm colour word `0x3FFFFFFF` at blend `0x1000`, rate `8`; arm 9 fades it |
| Aluru | Seat-arm colour word `0x3FFFFFFF`, hidden |
| Horn, Terra | The seat arm stores no blend word. Terra's arm 4 stores `0x1000`. |
| Nighto | Arm 7 stages clip `1` on every pass, not on its exit |
| Gola Gola | The exit steps the clip back with the bump |
| Meta | The exit stages idle clip `1` |
| Puera | The port ran the wake off the phase that the pass left on, a whole arm early, and doubled its clip steps with the director's |
| Juggernaut, Spikefish | Seated on arm 2's pass, behind the stream poll. The port seated them on its entry. |
| Mushura | Arms 7 and 8 take their quarter term on each battle frame's closing tick. The port took it every fourth tick. |
