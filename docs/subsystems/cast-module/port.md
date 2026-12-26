# Cast modules: what the port runs

Part of [cast modules](../cast-module.md): how both hosts run the band, and the creature seat.

<a id="what-the-port-runs"></a>

Both hosts (native `play-window` and the browser play page) run the cast band through one `World` interface, so a live cast reaches every routine below. A module runs as a chain of numbered **arms**; a **pass** is one call of the module, covering a frame step of one to four vsyncs; and the **fold** is where the band applies a cast's damage.

## Parts of the port

| Piece | Where | What it does |
|---|---|---|
| Spawn pool | `legaia_overlay_images::cast_effect_pool` (`crates/overlay-images`) | indexes all 64 entries by PROT number; parses each image's spawn records with `summon_overlay::parse`, which scans `jal FUN_80021B04` and `jal FUN_80050ED4` sites and follows each `a2`. Filled once by the scene host (`ensure_cast_effect_pool`), each image parsing on its module's first read; a host with no disc holds none |
| Dispatch key | `battle_cast_dispatch` | the two dispatchers answer with the emitter VA and band entry: `FUN_801F1ED4` row `id - 0x81` = PROT `903 + row`, `FUN_801F2160` row `sub_id` = PROT `935 + sub_id`. `World::cast_module_for` picks on the record's `+0` class byte |
| Staging | `World::spawn_cast_module_fx` | seats the module's records as a move-VM scene (`SummonScene`) where each band's module first runs: the capture band's first `0x70` tick (noted by the pager `load_capture_archive`, the `0x6E` arm) and the summon stager's first tick (`0x801E4B1C`) |
| Code | `cast_module_ticks`, `cast_arm_ticks`, `seru_magic_ticks`, `cast_fatal_decision` | one function per VA: dispatch bound, simulation-state writes, damage step (baked power, wrapper, clamp shape, `+0x10` accumulate, HP write, reaction stage, anim-rate write) and phase advance. `World::run_cast_module_code` drives them from the stager tick the action SM calls at states `0x34` / `0x35` / `0x36`, and from the capture band's `0x70` |
| Camera and gates | `cast_module_camera` | [directors](camera.md) and countdown tables |
| Damage | `World::cast_spell_on_slots_prepaid`, `World::run_cast_module_aoe` | [each hit is applied in one place](damage-draws.md#one-owner-per-hit) |
| Caster clips | `CAPTURE_CASTER_STAGES`, `World::capture_stager_tick` | below |
| Presentation calls | `cast_presentation`, `World::fire_cast_presentation` | fades, the colour and armed washes and CLUT copies, decoded per arm off the image and fired after the tick ([presentation calls](port-presentation.md)) |

Left out, per function: the GPU-packet arms (except Theeder's, Swordie's,
Slippery's rain and Cross Beam's, which are drawn), the camera arms of
modules with no director (`capture_camera_director` names the ported ones), and the per-arm frame gating of bodies with no
director or countdown table. PROT 0957's roulette sprites are the one packet arm not ported. PROT 0916's light bands are drawn
([its notes](notes-summon-holds.md#prot-0916-aluru)).

## Shatter writers

The `+0x1BA` word is `BattleActor::shatter`, carried
to both hosts' draw by `BattleActorDrawPlan::shatter`
([`renderer.md`](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
Ported writers, one engine tick standing for one vsync of the frame product:

| Writer | Port | Note |
|---|---|---|
| Zenoir arm 12 | `zenoir_shatter_pass`, run by `World::zenoir_shatter` on every pass of the arm; `zenoir_direct` seeds and drains the arm's countdown | the scalar a tick; an empty engine seat counts as a zero colour word |
| Gimard settle | `World::run_cast_module_code`, `GIMARD_SHATTER_STEP_PER_TICK` on seat 7 | on every pass, including held ones |
| Swordie arms 2 / 3 | `swordie_tick` | the zero stores |
| Freed arms 7..9 | `freed_tick` (`FREED_SHATTER_START`, `FREED_SHATTER_DRAIN_PHASE`, `FREED_ASSEMBLE_PHASE`) | arm 8 drains the word beside its countdown, arm 9 until it is spent |
| Jette hook | `jette_shatter_hook`, `World::tick_jette_shatter_hook` | |
| Aluru arms 4..6 and `0x13` | `aluru_direct` (`ModuleCamState::creature_shatter`, `victim_shatter_step`), applied by `World::apply_summon_body_writes` | the creature assembled; a killed victim broken up |
| Gola Gola arm `0xE` | `gola_gola_direct`, the same store | `delta << 7` a tick, capped at `0x7530` |
| Jedo arm 30 | `World::apply_summon_body_writes` (`JEDO_SHATTER_STEP_PER_TICK`) | every living monster, on a fight that is not scripted; the arm's exit kills them |
| Spikefish arm 8 | `World::run_cast_module_code` (`SPIKEFISH_SHATTER_STEP_PER_TICK`) on the creature seat | on every pass, including held ones, while the arm's countdown holds it |

## Caster clips

Most capture-class body ports carry the phase walk, the
damage and the victim's reaction but not the body's
`sb <literal>,0x1DA(<caster>)` sites. `CAPTURE_CASTER_STAGES` lists, per such
body, the literals the caster is staged with and their sites;
`World::capture_stager_tick` replays them at the head of phase `0x70`, each to
its clip's end, before the module's arms run. A row that places its stores in
their arms (`CasterStageRow::arms`) is staged instead on the tick that arm
passes, and the arms run on while the clip plays. These rows do so:

- PROT 0938's Mystic Circle (`0x801F6CCC`) and PROT 0961
(`0x801F6D58` / `0x801F6DE8`) store theirs in arm 1, behind its countdown
gate, so Cort holds his idle through arm 1: the
`cort_mystic_circle_mid_cast` and `cort_evolved_final_crisis_mid_cast`
captures both read `+0x1D9 = 0` in arm 1, and the engine's caster body pair
lands on retail's (`(11, 1040)` and `(23, 953)`). - PROT 0960's Neo Star Slash (`0x801F6B98`) is the same: its clip `0x0A` sits behind arm 1's
gate (`bgtz v1,0x801F74B0` at `0x801F6B8C`), and
`gaza2_card_neo_star_slash_mid_cast` reads Gaza on clip `0` with the word at
`96`; staged at the head of the band, Gaza would crouch a whole arm early
(`image` `.800` against `.996` staged on arm 1). - PROT 0965's Doomsday stages clip `7` in arm 0 (`0x801F6B30`, with the `+0x1DC` bump), which has no
gate, and runs on to arm 1 on the next pass while the clip plays: a retail
film holds arm 1 from the pass after the commit with the clip at cursor `0`,
and the clip ends as arm 3 begins. Staged at the head of the band, the module would wait the whole clip (about `100` ticks) on arm 0, and the clip would be over by the time of `cort_evolved_card_doomsday_mid_cast` (arm 1, clip `7` in its RAM). Arm 1's `sb zero,0x1da` (`0x801F6B94`), stored without the bump, waits on the clip's end in both.

Bodies whose ports stage the
caster are not in it, nor are bodies that stage nothing on the caster in
retail (`CAPTURE_BODIES_WITHOUT_CASTER_STAGE`). The table and the three clip
routes a monster cast can take are on
[`monster-animation.md`](../../formats/monster-animation.md#which-byte-a-cast-actually-plays).

## When the fold lands

A capture-class record is not in the spell catalog,
so the fold resolves the cast the way the arm did and seeds the roll with the
module's baked `a0`. A body with no damage site (Glare, Fatal Decision) folds
no damage. A phase-chain body folds on the tick its hit arm first runs, so the
victim reacts where retail's does. Every other body folds at the band's exit
into `0x50`, after the caster's stages and the module's arms.

### PROT 0957's two bodies

Its trampoline `0x801F9BA8` picks on the queued
id: `0x76` to `0x801F798C`, `0x77` to `0x801F6A14`, anything else to the
epilogue. The port routes on the same two ids.

## Retail seats in the engine

<a id="retail-seats-in-the-engine"></a>

The kernels are ported against retail's pool (row sweeps `3..7`,
`target_code < 3` party tests, `3 + ctx[+1]` seat arithmetic), while the
engine compacts its monster row to `party_count + k`.
`World::run_cast_module_code` therefore hands the kernels a retail-shaped seat
row (`world::battle::cast_band::seat_map`): the party in `0..party_count`,
zeroed empty seats up to `3`, the engine's monster row from `3` on. The
caster, victim and summon seats, the `+0x1DD` target codes, `ctx[+0x13]`,
Theeder's cone seats and Orb's max-HP lookup are mapped in; writes, hit seats
and target codes are mapped back, and a write to an empty seat is dropped
(retail's lands in a struct nothing reads). `ctx[+1]` counts the live seats of
retail's `3..8` through the same map. For a party of three the map is the
identity. Seat expressions outside the kernels (Element Change's first-monster
record, the Mystic Shield seat, Steal's monster test) go through
`World::engine_slot_for_retail_pool`.

`CastModuleCtx::party_count` is seeded at `World::cast_module_ctx` from
`PartyState::party_count`, clamped to the party row, not from the actor
table's length. The Glare split's clone is seated right after the engine's
seated monsters (`World::apply_glare_divide_split`), bounded by the same five
monster seats; at the raw retail index a lone member's clone would land past
the enemy row the target picker walks.

<a id="the-seat-walks"></a>

## Hide and show loops

Modules hide and show the seats with loops of different lengths. Most run seats `0..7`
behind `sltiu 7` and an HP test (PROT 0955's `0x801F7114`, PROT 0956's
`0x801F74A0`), so they never reach seat `7`, the fifth monster's, which keeps its state through the cast. Others walk the party by `ctx[+0x00]` and the
monster row by count, `3 .. 3 + ctx[+0x01]`, and those reach a fifth monster
(Guilty Cross arm 0 at `0x801F6C44`, Curse All arms 0 and 4, Glare arm 1). Some
party walks test the roster byte `0x8007BD10 + seat` instead of HP, so a fallen
member is hidden and shown with the row (Guilty Cross arm 0, Curse All arms 0,
2 and 4), and Glare's arm 1 tests no HP on either row, so a fallen monster
takes its hide. The flags on `CaptureCamArm` name the shape: `others_live_only`,
`others_reach_seat_7` and `others_reach_fallen_monsters`, with the default
the seven-seat walk.

Guilty Cross's arm 5 show is a seven-seat walk while its arm 0 hide is a count
walk, so a fifth monster stays hidden from arm 0 to the band's finalize
(state `0x71`'s seat sweep). That is retail behaviour, and the port keeps it.

### Tints and turns on struck seats

The party sweeps that tint each struck seat store the word after the hit, past
an HP and Stone skip that runs ahead of it, so a seat the hit fells is still
tinted (Element Strike's three loops: `0x3FF` at `0x801F860C`, `0xFFC00` at
`0x801F7DF8`, `0x3FF00000` at `0x801F759C`; Genocidal Cannon's arm 14 at
`0x801F7D14`). The band reads both conditions as the tick opens.

The summon hit loops differ in the same two ways. Eight skip a Stoned monster
whole, ahead of the wrapper, so it takes no roll, no reaction and no turn (PROT
0914, 0920, 0921, 0922, 0923, 0928, 0929, 0934:
`cast_module_camera::STONE_SKIPPING_HITS`); the others roll it, the finisher
zeroes the roll, and its flinch is staged all the same. Several turn each seat they
strike away from a point with `FUN_80019B28(z, x, seat[+0x38], seat[+0x34]) +
0x800`, and the point is the module's: the caster (PROT 0914), the origin (PROT
0923, and 0929 off a stack pair still holding the prologue's zeros), `(0,
0x200)` (PROT 0932), `(0, 0x400)` (PROT 0921), `(0, 0x613)` (PROT 0933), the
negated camera focus (PROT 0920) and the creature (PROT 0928, and PROT 0908's
splash but not its victim). Aluru's damage path turns its victim onto the creature with no half
turn, and only out of Stone (`0x801F8644..0x801F867C`). The fold-hit shadow
checks every one ([retail-kernel
differential](../../tooling/retail-kernel-differential/cast-walks.md#the-fold-on-the-hit-arm)).

The capture-camera differential checks all of these: each cast runs on an engine
`World` beside the module image, and every seat's word and flag must agree on
every pass while the two walk one phase
([retail-kernel differential](../../tooling/retail-kernel-differential/cast-walks.md#the-band-shadow)).

<a id="a-fade-takes-its-spawning-frames-step"></a>

## First step of a fade

A fade that a pass spawns is already one frame step along its ramp when that frame is drawn. Recordings show it, and it is what `FUN_80024E80` handing a new actor to a list the frame is
still walking would do (`capture`; the walk order is an inference). On a step-`4` arm that is four vsyncs; without it Slippery's arm-7 wash would read a step behind through arm 8. The
presentation hook's exit-pass sites step at once, and so do the fades PROT 0966's tick body
spawns on its passes (arms 2, 4, 10, 26 and 27, its arm-26 side fades included): unstepped, arm 2's `0x10`-frame red flash would open arm 3 on the template's own `(0xFF, 0x40, 0x40)`, a level retail never displays. The cast's film reads arm 3 `.960` stepped against `.857`, and arm 27 `.837` against `.831`.

Fades that a part's stager calls spawn do not step at once: Juggernaut's match unstepped, and a part tick can fall after the fade's in the walk. Theeder's arm 11 flash follows the rule when the film's pairs are counted in wait ends ([cast-sequence oracle](../../tooling/cast-sequence-oracle/pairing.md#the-flip-on-a-wait-end)).

## The creature seat

<a id="the-creature-is-seated-in-an-arm"></a>

A summon module seats its creature itself: one arm of its tick calls
`FUN_801F19EC`, which installs the streamed creature as actor slot 7. In about
half the modules that arm also polls the stream (`FUN_8003F2B8(1)`) and seats
on its first pass with the stream resident; in the rest an earlier arm polls
and exits (PROT 0905 polls in arm 3 and seats in arm 5).
`zenoir_summon_mid_cast` holds phase 3 with slot 7 still empty (`+0x14C` zero,
the seat at the origin), one arm short of its seat in arm 4. The arms are
`cast_module_camera::module_seat_arm`. Viguro's seat sits in its stager
(`FUN_801F7AF4`), which no `jal` in its image reaches: its part calls it through op `0x20` ([PROT 0909](notes-seru-late.md#prot-0909-viguro)), so it has no seat arm.

### When the creature is seated

The engine's stream is resident at once, so a module with a seat arm has its creature
requested as its phase reaches the arm, or as it leaves it where the arm drains its
countdown ahead of the `jal` (`module_seat_arm::SEATS_ON_PASS`): each cast's
`creature.csv` reads the seat's node first on the arm after. Seated on entry, those creatures would appear up to a whole arm early with their clip already running. PROT 0905's arm 5 is one (`bgez` at `0x801F7198`, the `jal` at `0x801F7284`): retail holds the arm's 180-frame countdown empty, and the `0x83` film reads arm 5 at `.888` seated on the pass and `.741` on entry.

PROT 0912's arm 2 polls the stream ahead of its installer too (`0x801F6C24`), but seats
its crystal records on the creature in the same pass, so the host seats the creature on entry and holds it behind the poll (`module_seat_arm::seat_behind_poll`): until
the arm lets through it neither ticks nor draws, and no draw latches its node word. The
`0x8A` recording's first creature row reads cursor `1` on the pass that leaves arm 2,
four passes after the arm is entered. Ticked from entry, Freed's clip would run four sixteenths ahead through arms 8 to 10 (arm 10 `.9927` against `.9999`). Grade `disassembly` +
`capture`.
The engine seats the creature in a high slot, and
`World::battle_actor_draw_plan` hands that slot seat 7 so the tint pass
reaches it on both hosts.

<a id="the-seat-pass-ticks-the-new-node"></a>

### First tick of the new node

The creature takes its first animation step on the pass that seats it. The installer builds the creature's node inside the
module's call on the frame driver's pass (`jal 0x80024C88` at `0x801F1D4C`), and the actor
list's tick walk `FUN_8002519C` reaches it later in that pass, so the seat arm's own stores
and the creature's first advance land on the seat pass. PROT 0934's arm 5 seats Ozma, sets
the node's `+0x42`, Z `-0x600`, rate `4` and bumps `+0x1DA` (`0x801F7034..0x801F706C`); the
first recorded creature row reads cursor `8`, staged `1`. PROT 0929's arm 5 bumps `+0x1DA`
and `+0x1DC` bit 0 (`0x801F7094..0x801F70B8`), and Mule's first row already plays clip `1`
at cursor `0`. Every lone-caster summon recording reads one advance on the seat's first
row, Horn's hidden one included (cursor `3`, held there until arm 6 shows it: a fresh
node's `+0x74` holds no tint word yet, so the zero-colour skip cannot stop that advance).
The engine's hosts seat after the world tick, past the pass's anim walk, so
`World::seat_summon_actor` lands the held seat writes and then runs the creature's own
slice of the walk for the pass (`World::run_seat_pass_node_tick`). PROT 0964's golem,
seated with no stager, takes the same slice, keyed on the capture band's spell. So does
Evil Seru Magic's Juggernaut (PROT 0966), which shows no advance because arm 10 stores rate
`0` in `+0x21D` behind the installer (`0x801F70E4`, `0x801F7140`). Its node ticks from the
seat pass with a step of `0`, and arm 11 stores rate `8` when its countdown runs out
(`0x801F73C8..0x801F73E0`), 256 vsyncs later (`capture`: `0xAD` injected on
`chitei2_cort_pre_mystic_circle`). Mystic Circle (`0xB7`) seats no creature.

### First tint step

The seat pass also eases the new node's colour word before its first draw.
The frame driver `FUN_80046A20` calls the presentation tint SM `FUN_80050120`
(`0x8004712C`) after the action SM (`0x80047048`) whose module call ran the
installer, and the actor list draws later still, so the installer's `+0x04 =
-1` takes one ease step before the draw tick reads it. Un-eased, its three
equal lanes pack to white, the outdoor-stage arm of the tint pass inverts that
to a zero word, and the draw tick skips a zero word (`0x800481BC..0x800481CC`):
on the grass stage Mule's creature would draw a pass after retail's, which shows it on its seat pass (the `0x9B` recording's frame shown at vsync `651`). The engine
runs the creature's SM step behind the seat (`World::tick_battle_tint_sm`).
Grade `disassembly` + `capture`.

### What the installer writes

The installer is one battle-overlay routine, shared by every module that
seats a creature, and what it writes holds band-wide
(`overlay_muscle_dome_801f19ec.txt`, whose dump is the PROT 0898 image):

| Store | Where | Value |
|---|---|---|
| ground pair `+0x34` / `+0x38` (and `+0x3C` / `+0x40`) | `0x801F1E04..0x801F1E40` | the caster's: the node is built by `FUN_80024C88(caster + 0x34, ..)` at `0x801F1D4C` and its `+0x14` / `+0x18` copied back |
| facing (node `+0x26`) | `0x801F1D94` | the caster's `+0x46` |
| target `+0x1DD` | `0x801F1DB8` | the caster's |
| anim rate `+0x21D` | `li s3,0x2` at `0x801F1CFC`, `0x801F1DFC` | `2`, a quarter of normal |
| playing clip `+0x1D9` | `0x801F1DD8` | `0` |
| loop counter `+0x21B` / budget `+0x176` | - | not written: the clip is hung on the node without the commit, so no window is seeded ([the loop counter](#the-creatures-loop-counter-0x21b)) |

A creature therefore first appears on its caster, with the caster's facing. The library states agree: `vera_summon_mid_cast` still holds the previous cast's
Gizam on that cast's caster seat and facing (`(600, -775)`, `0xF13`), and
`gimard_summon_visible` reads `+0x21D = 2` before the first commit and
`gimard_burning_attack` `4` after it (the commit's decay, `0x8004B080`).

### Stores by the seat arm

Most seat arms then overwrite the seat on the same pass, straight after the
`jal`. Where the stores are literals (a ground pair on the battle's own axes,
a facing, a height, a rate) the port carries them in
`engine-core`'s `cast_band/module_seat_arm.rs`; where the arm computes the
seat from a heading (PROT 0903, 0904, 0905, 0907, 0908, 0910, 0916) the
director carries it. Several arms also set their own rate: PROT 0922, 0927 and
0966 freeze the creature (`0`), 0931, 0933 and 0934 seat it at `4`, 0924 and
0925 at `8`, 0932 at `0x10`. PROT 0929 stores `-(0x80089120)`, the world anchor's Z, which the port does not keep.

Where the arm drains a countdown
ahead of the call (PROT 0905, 0907, 0911, 0915, 0923, 0929, 0932, 0934), or holds until a
sweep word reaches its end (PROT 0928, `bne t0,v0` at `0x801F73B0`), the
creature is seated on the arm's pass rather than as it is entered, and the
port does so for all of them. It does the same where a stream poll (`FUN_8003F2B8(1)`) gates the call on the module's CD poll arm (PROT 0910, 0913, 0914, 0933). Seated on entry, Nova would be visible through the drive's whole modelled wait, and Terra would run its clip through it and open arm 6 four keyframes ahead of retail's (the `0x9F` film `.917`; seated on the pass with its hide, `sw zero,0x4` / `sb 0xFF,0x21C` at `0x801F6DAC` / `0x801F6DB0`, `.952`).

**PROT 0913.** The arm then seats its two vortex records and builds its shot on that seat, raises
the floor clip `+0x42` to the busy word `1` (`0x801F6D70`), and only then steps
the creature `sin / 24`, `cos / 24` along its facing (`0x801F6DC0..0x801F6E5C`,
a signed divide by `24` through `0x2AAAAAAB`), so the camera stays on the caster until arm 4's pass reframes on the stepped seat.

**PROT 0928.** The arm seats its five parts on the creature at height `0` and `-0x40`, then places it at `+0x36 = 0x300`,
under the floor inside the planet those parts draw, and holds the red word
`+0x04 = 0x3FF` under tint state `0xFF` at blend `0x1000`
(`0x801F74F0..0x801F750C`); arm 5's pass lowers the state
(`0x801F75DC`), so the creature rises out of the planet red and eases to its
own colour. The arm also sets rate `8` and bumps the restage byte
`+0x1DC`, which recommits clip 0 and seeds its window; arm 5's pass sets
rate `4` and releases that window (`sb zero,0x21B` / `sh zero,0x176` at
`0x801F75E0..0x801F75E4`), so clip 0 runs on to its natural end and arm 7's wait for clip 2 completes. Without the release the window would rewind clip 0 on frames 0..1 for some two thousand vsyncs.

### Fading the creature out

A module that dismisses its creature stores `+0x21C = 2` with `+0x225 = 2`
beside it on seat 7 (Gimard `0x801F75E4`, Vera `0x801F7BD8`, Nighto `0x801F7E5C`,
Zenoir `0x801F7D94`, Viguro `0x801F78F8`, Mushura `0x801F7D98`, Barra `0x801F7FE4`,
Palma `0x801F7CA8`, Ozma `0x801F9184`). The `+0x225` store opens arm 2's fade gate
in the tint pass whatever clip plays, so Gimard's walk fades as it goes, and the
drained word stops the node ticking: `FUN_80047430`'s zero-colour skip takes a
drained defeat fade as well as the hide. The creature halts where its colour ends
(`CREATURE_FADE_MODULES`, `World::battle_node_colour_is_zero`). Kemaro's lone `2` at
`0x801F89B0` keeps the clip gate. PROT 0930's arm 3 hides its creature on the same
pass as the seat (`0x801F6EB8..0x801F6EC0`), behind its CD poll, so Horn's creature
holds its first frames until arm 4's way out shows it.

### The creature's clips

The creature's clips come from the cast's own record and not from the matching monster archive entry. The installer hands the record's part table to the node (`0x801F1DCC`) and scans
its tags (`FUN_80054CB0(record, 4)`, `0x801F1D1C`). Only the TMD and texture
pool match the archive; the clip sets differ in count, length, rate byte and
root speed (Gimard's walk carries `56` in its record and `28` in the
archive). The port binds the record's clips
(`engine-effects::summon::summon_spawn_asset`). Every creature clip loops:
the natural-end path commits `+0x1DA` unconditionally (`0x80047B54`), and
nothing stages a creature back to idle.

A byte staged over a looping clip with no `+0x1DC` stage bit commits only at
the cycle's natural end; a `+0x1DC` bump sets bit 0, which cuts the clip at
once (`0x800478F4`) unless the playing entry carries the `+0x76` lock. PROT
0907, 0908 and 0909's clip gates read those commits
(`World::summon_seat_waits_for_cycle`); the port carries the creature's bump
back from the tick body as the bit.

Two creature moves are root motion on the record's clips: PROT 0908's arm 8
holds until the creature reaches the victim, and PROT 0909's arm 4 until it
crosses `z = 0x200` (Viguro's clip 0 carries root speed `120`: at the seat's
rate `2`, 30 units a vsync, the 87 vsyncs the `viguro` capture takes over
`0xA00`). The anim tick's root-motion term moves both. A creature with no
root speed to play (a headless seat, or a body with no record clips) is
glided at 30 units a tick instead (`World::apply_module_creature_writes`).

## The creature's loop counter (`+0x21B`)

`+0x21B` is the battle actor's **clip loop counter**, and `+0x176` the hold
budget behind it. Both belong to the anim system, which keeps them for every
actor:

| Writer | Where | What |
|---|---|---|
| the commit `FUN_8004AD80` | `0x8004BDEC..0x8004BE0C`, on every install and re-commit (the natural-end re-commit included) | `+0x21B = entry[+0x84]`, `+0x176 = entry[+0x84] << 4` |
| the anim tick `FUN_80047430`, park (`entry[+0x85] == entry[+0x86]`) | `0x800477A4..0x800477E8` | once the cursor reaches the park frame: `+0x176 -=` the overshoot (or `0` when it exceeds the budget), cursor back on the frame, `+0x21B = +0x176 >> 4` |
| the same tick, window (`+0x85 < +0x86`) | `0x800477EC..0x8004783C` | per rewind of the span: `+0x176 -= 0x10`, `+0x21B = +0x176 >> 4`, until the cursor is below the end or the budget is spent |
| a cast module | see below | `sb zero,0x21b` / `sh zero,0x176` releases a park; PROT 0911 arms one |

The window test runs only while `+0x176` is non-zero, so a spent or cleared
budget lets the cursor run on to the clip's natural end. Every creature
attack clip with a window carries the count `0xFF`, and nearly all of them
park (`start == end`): the commit reads `0xFF`, and the first tick that
carries the cursor past the park frame spends some of `0xFF0` and drops the
counter to `0xFE`. "`+0x21B` still reads `0xFF`" therefore means "the clip
has not yet reached its park frame". Theeder's attack clip parks on frame 17
and Nighto's clip 2 on frame 19, both at rate `1`; at the creature's
post-commit rate `4` (two sixteenths a vsync) that is 136 and 152 vsyncs,
the holds retail shows on PROT 0904's arm 7 (~141) and PROT 0907's arm 10
(~153).

The installer `FUN_801F19EC` hangs the record's first clip on the node
without the commit, so the creature starts with whatever `+0x21B` /
`+0x176` the seat last held - the zeros the previous cast's `0xFF` arm left.
Its window first applies at the clip's first commit.

The seat's presentation words it does reset: colour `+0x04 = -1`
(`0x801F1D5C`), mode word `+0x08 = 0` (`0x801F1D68`), tint state
`+0x21C = 0` (`0x801F1E7C`), impact selector `+0x21F = 0` (`0x801F1E88`),
the shatter word `+0x1BA = 0` (`0x801F1E94`), and the 32-byte
committed-anim-id ring `+0x1FB..+0x21A` (`0x801F1E98..0x801F1EB0`) that
`FUN_80047430` shifts each frame and the after-image walk `FUN_80049348`
gates on (`0x10 < id`). The position, cursor and entry rings beside it keep
their bytes.
A previous creature can leave the seat in the defeat fade (`+0x21C = 2`), and
the tint pass `FUN_80050120` keeps running on seat 7 like any other. Its
party fade-done reset (`+0x21C = 0`, `+0x1DA = 0`, `+0x1DC = 1`) is gated on
the seat index (`sltiu v0,s2,0x3` at `0x80050330`), so it never touches the
creature. Both matter to a clip-gated module. A seat that kept the stale fade and took the party reset would lose the clip PROT 0907's arm 7 staged, arm 8 would bump `0` to `1` instead of `1` to `2`, and arm 10 would hold the band's `0x36` for good. Port: `World::seat_summon_actor`, `World::tick_battle_impact_fx`.

### Modules that use the counter

In the Seru band (PROT 0903..0913):

| Module | Address | Arm | Store |
|---|---|---|---|
| 0904 Theeder | `0x801F71C4` | 7 | holds while `+0x21B == 0xFF` |
| 0907 Nighto | `0x801F7AC0` | 10 | holds while `+0x21B == 0xFF` |
| 0905 Vera | `0x801F78E4` | 8, every pass | clears, with `+0x1DA = 2`: releases clip 1's park on frame 0 |
| 0909 Viguro | `0x801F7BEC` | stager arm 1 | clears, with `+0x1DA = 1` |
| 0910 Swordie | `0x801F6F24`, `0x801F76F0` | 3 (exit), 7 (exit) | clears: releases clip 1's and clip 2's parks |
| 0911 Orb | `0x801F70CC` | the seat arm | `+0x21B = 8`, `+0x176 = 0x80`: an eight-keyframe park on frame 3 of the installer's clip |
| 0904, 0906, 0907, 0908, 0910, 0911, 0912, 0913 | `0x801F80F0`, `0x801F76E8`, `0x801F7F68`, `0x801F82A4`, `0x801F7BDC`, `0x801F7FAC`, `0x801F831C`, `0x801F8608` | `0xFF` | clears, leaving the seat clean for the next installer |

In the summon band, PROT 0914 (Gola Gola) re-arms `+0x21B = 0xFF` /
`+0x176 = 0xFF0` in three arms (`0x801F73E0`, `0x801F7528`, `0x801F78B0`)
and holds on the sentinel at `0x801F72D0`; PROT 0928 (Palma) reads and
rewrites the counter in one arm (`0x801F79D4..0x801F7AF8`); PROT 0923
(Gilium) writes it (`0x801F7858`, `0x801F7904`, `0x801F7B58`); the rest of
the band only clears it. The capture band reads the **caster's** counter
(PROT 0935's arms 1 and 3, the countdown modules' `+0x21B` leaving `0xFF`).

Port: the clip player `engine-battle::battle_anim::MonsterAnimPlayer` keeps
the budget and reports each window store; `World::tick_battle_animations`
and the commit mirror the counter into the creature seat's `+0x21B`
(`BattleActor::hit_count_bound`, `World::mirrors_loop_counter`). The
summon record's clips keep their whole entry head (`summon_readef`'s part
entries, `+0x00..+0x88`), which contains the window. The module views
carry the pair as `CastActorState::loop_count` / `loop_timer`; Theeder's
tick body and Nighto's director read the counter, and the Seru-band stores
above are ported (Vera's through `ModuleCamState::creature_loop_release`,
Orb's in the seat-arm row, the `0xFF` clears in `run_cast_module_code`). The
mirror stays on the creature seat: the same byte's readers on other seats
(the magic hit loop's bound, the battle camera's arm selector, the monster
impact arm) are fed separately, and the summon band's and capture band's
readers above are not ported.

## Module fades

<a id="a-modules-fades-run-beside-the-bands"></a>

The fade spawner `FUN_80024E80` takes a fresh pool actor per call, so a module's fades run at the same time as the summon band's flash. PROT 0905 (Vera) spawns a
white rise in arm 2 (`0x20` vsyncs, additive, held) and in arm 4 kills it and
spawns a warm `(0xFF, 0xE0, 0x80)` and a blue `(0, 0x1F, 0x7F)` flash decaying
to black. `vera_summon_mid_cast` holds the rise eight vsyncs in beside the
band's flash-out, and the frame is their sum. The engine keeps such fades in
`presentation.module_fades` (`ArmDirection::fades`), and both hosts composite
every live fade through `World::screen_fade_draws`. Vera's are carried by its
director; every other module's come through the
[presentation calls](port-presentation.md).
