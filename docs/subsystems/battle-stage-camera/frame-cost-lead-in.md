# Frame step: lead-ins, slow frames and the ring

Part of [battle stage and camera](../battle-stage-camera.md): a film's lead-in, where a slow frame's vsyncs go, the port's per-vsync tick and what the ring holds.

## The film's lead-in

A film replays rounds to reach its state (a physical strike) or the
cast it seeds, and those rounds draw `rand()` on the frame step, so pricing them moves the
round the film reaches its gate on. Ghost Knight's film reaches its gate at tick `15705`
priced against `1786` on the table, the replay's own rounds stand the bystanders elsewhere,
and Gala's near ghost leaves the frame (`.938` against `.998`); Topaz and Warman part the same way,
and Gilium's film records nothing. The rounds before the gate are a harness device, not the
cast under test, so `LEGAIA_LEADIN_TABLE_COST=1` (through `--engine-env`) prices them on the
table and raises the census where the film starts: the capture's gate, or the recorder's cast
begin on a seeded spell. A harness seat. With it the strike films' census falls are gone
(Ghost Knight, Topaz and Warman back on their default reading) and the four sets read, one
build, the default against the census with the seat (image mean, cue mean):

| Set | Films | Default | Census, lead-in on the table |
|---|---:|---|---|
| Monster strikes | 65 | `.9816` / `.9996` | `.9825` / `.9996` |
| Player arts | 20 | `.9300` / `.9982` | `.9295` / `1.0` |
| Seru casts | 29 | `.9556` / `1.0` | `.9557` / `1.0` |
| Enemy casts | 109 | `.9351` / `.9985` | `.9360` / `.9991` |
| Gate | 12 | `.9664` / `.9944` | `.9710` / `1.0` |

The table's lead-in leaves its ring behind, and the film opens on it: a seeded cast in a
light full-party fight opens its `0x28` and `0x6E` passes at step `3` where Ghost Knight's
V-Windhash, Rogue's Element Change and Rogue Wind and Slippery's Big Wave read `2` on their
recordings. The table's rows are not what holds them there. Priced on the census instead (a
shadow ring the lead-in filled and the film opened on), the enemy films' `0x28`, `0x29` and
`0x6E` bands read the same steps: the census prices the lead-in's own frames at `600` and
over (Ghost Knight's idle frame links `2456` primitives, all five bodies in shot), where
retail's frames before the cast cost `450` to `500`. What parts is the frame the engine
stands on before the cast, not the price of a primitive.

The seat also prices the film's first pass on the table: the recorder learns the film has
started only behind the tick that opened it, and the census comes back on the next. Retail's
ring entry for that pass is its own frame's, read inside the pass: the PCSX-Redux
recording of Zeto's Poisonous Bubbles (`garmel_zeto_pre_poisonous_bubbles`) shows `453` on the
`0x28` pass's second vsync and `526` on the first `0x29` pass's third, each before the pass
ends, against the table's `595` on the engine's `0x28` pass. So the seat prices that pass
again once the census has counted it (`World::reprice_opening_pass_on_census`, the push redone
from the ring as it stood before it). A film no gate seeds a ring on (the seeded spells and
the casts filmed from a gate outside the strike loop) runs on from the capture state's own ring
instead of the lead-in's table entries: the driver reads it off the state
(`0x80084098`, cursor `0x8007B758`) as `LEGAIA_FILM_COST_RING`. Zeto's ring holds `353` to `465`,
so its opening passes run retail's step `2` and the film reads `.883` against `.829` on the lead-in's entries; Devil Pump's
holds `529` to `558`, which keeps Multi Cutter's opening on retail's `3`, where standing the
lead-in on the opening frame's census price drops it to `2`. A harness seat.

The span law takes the same seat in the lead-in (`LEGAIA_LEADIN_SPAN_LAW=1`): its longer
frames re-deal the rounds the replay plays to the gate, and under it Gilium's, Warhalf's,
Slippery's and Topaz's strike films recorded nothing (Warhalf's replay won the fight in round
3). Held to the gate, all four record on their default reading. The span law then carries the
CD stop watch's wait into the film: Tri-Somersault's `0x1E` runs `736` vsyncs for retail's
`734` (`589` by default) and Dragon Fangs' `355` for `352`. The vsyncs alone move little,
since a film pairs on the game clock, and the steps the frames read are the census's to fix:
the arts agree with retail's step on `.837` of their game time by default, `.846` under the
law alone and `.947` under the law and the census. One build, both seats held to the gate
(image mean, cue mean):

| Set | Films | Default | Span law | Census and span law |
|---|---:|---|---|---|
| Player arts | 20 | `.9316` / `.9982` | `.9333` / `.9911` | `.9358` / `1.0` |
| Monster strikes | 65 | `.9825` / `.9996` | `.9825` / `.9996` | `.9839` / `.9996` |
| Seru casts | 29 | `.9612` / `1.0` | `.9611` / `1.0` | `.9611` / `1.0` |
| Enemy casts | 109 | `.9374` / `.9985` | `.9347` / `.9939` | `.9366` / `.9972` |

Under the law alone the enemy casts' step agreement falls (`.820` against `.845`), Death Game's
film `.834` against `.928` and Aluru's cannon `.886` against `.952`. Three things stood between the
two together and the default, and each is closed:

- **The scanline wash.** PROT 0898's colour wash in its scanline modes (`ctx[+0x27D]` `1` /
  `2`) builds every screen line on the CPU (`FUN_801F2410`, `0x801F2958..0x801F2D20`: a
  `236`-instruction body with two `div`, two `mult` and a `POLY_FT4` linked per strip
  through `FUN_8003D2C4`, for each of `224` lines), work the census does not count, since
  the wash is a screen layer. About `580` cycles a line on PCSX-Redux is `60` hblanks a
  frame (`SCANLINE_WASH_WORK`). Without it Genocidal Cannon's caster close-ups (arms 6, 7, 9
  and `0x0B`, about `500` primitives) priced `217` on the census, `603` under the line's
  polls, step `3` where every retail frame runs `4`; arm 6's rings then drew on more passes
  per game tick and the black core outgrew retail's. Both Genocidal Cannon films read
  `.991` / `.992` with it and `.936` without, level with the table. Grade `disassembly`
  for the loop, an instruction count for the price.
- **A spent line in the Done band.** The census prices a cast's tail frames under retail's,
  so a voice line covers more of the port's passes than of retail's and loads `0x51` on
  step `4` where retail's runs `3` (Scythe Wind, Water Crystals, Terio Punch). The Done
  band's cut to the line's span on retail's frames
  ([a voice line loads no Done-band frame](frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)) runs
  under the law too.
- **The cue tolerance.** A cue's distance on the engine side is counted on its game clock:
  a frame's overrun ticks drain no game time (`Side::live_clock`), as retail's game clock
  spreads a slow frame's step over its vsyncs, so a cue keyed on the next pass of an
  eight-vsync frame does not read a pass late (Astral Wave's `0x2B`). A harness rule.

The stills take both lead-in holds (`battle_run`'s child, and the headless seed runs the
table and the default overrun), so a still's replay reaches its capture on the rounds it
always did: `battle_doman_freed_strike`, `_jou_aluru_v3_strike`, `_jou_freed_v3_strike` and
`_nilboa_lava_face_strike`, which drew no frame under the law, read their default. On that
tree, one build (image mean, cue mean, step agreement):

| Set | Films | Table, one-vsync overrun | Census and span law |
|---|---:|---|---|
| Player arts | 20 | `.9320` / `.9982` / `.837` | `.9357` / `1.0` / `.947` |
| Monster strikes | 65 | `.9825` / `.9996` / `.954` | `.9839` / `.9996` / `.959` |
| Seru casts | 29 | `.9639` / `1.0` / `.990` | `.9639` / `1.0` / `.990` |
| Enemy casts | 109 | `.9386` / `.9985` / `.845` | `.9401` / `.9995` / `.888` |

The `battle_` stills read the same on all `386` (`.9929`). Every set holds or rises and no
cue falls, so both are on by default (`WorldToggles::battle_poly_frame_cost`,
`battle_frame_span_law`; `LEGAIA_BATTLE_POLY_COST=0` / `LEGAIA_BATTLE_FRAME_SPAN=0` lower
them on a native session). Single films still part both ways: Caruban's Fire Breath
`-.042`, Aluru's cannon `-.036`, Super Ironhead `-.037`, Lizard Tail `-.02`; Poisonous
Bubbles `+.080`, Noa's chain `+.055`, Fissure `+.052`, Dragon Fangs `+.040`.

The Seru band's two tail states keep the table under the census like the band
(`0x37` / `0x38`, `World::push_frame_cost`): their own frames' work sits under the step-`2`
edge on every Seru film (retail's `172..370` hblanks), and retail still runs them at `2` and
`3` off the band's frames left in the ring, which the band's arm tables stand in for with their
step alone; priced, `0x38` agrees on `.800` of its game time against the table's `.943`.

It stays opt-in (grade `capture`): the arts' image mean still falls `.0005`, and single films
fall past the noise of two retail runs, all on the cast's own frames with the lead-in held.
Genocidal Cannon (both films, `-.054`) parts in capture phase `6` (`.754` against `.993`) though the
band's arms keep their table; Caruban's Fire Breath (`-.040`) in its Done band `0x51`; King
Frog's strike (`-.025`) and Super Ironhead (`-.026`) sit on the step-`4` edge, where the census
reads retail's frames within a few hblanks of the rung (King Frog's `0x1E` alternates `700` and
`714..719` priced, as retail's does, the table holding `700`), and which pass lands on which
side is the frame-to-frame noise no cost model holds.

Under the window's count, the three cases the table missed come right priced. Tail Flare's flight `0x2B` links some
`3900` polygons on a full party (work near `760`, step `4` from the first frame, as retail's
ring holds it), so its two homing slots land on one frame and the film's cues read `1.0`
against `.933` on the table. Neo Star Slash's capture arms run retail's long frames under the line, the
drive word clears where retail's does, and Noa's death shout plays as the CD clip (`1.0` against
`.957`). Kiss of Death's arm 4 drops from `4` to `3` within two passes of retail's when the
line's read ends, with no per-arm pass count (`CAPTURE_ARM_READ_TAILS` still serves the
unpriced clock). The film sets, one binary run three ways (film mean, then cue mean), with a
persisting cast frame reading its page by the frames' starts
([renderer port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)):

| Set | Films | Default | Span law | Law and priced frames |
|---|---:|---:|---:|---:|
| Enemy casts | 107 | `.9183` / `.9982` | `.9151` / `.9935` | `.9190` / `.9844` |
| Seru casts | 29 | `.9234` / `1.0` | `.9234` / `1.0` | `.9225` / `.9754` |
| Player arts | 17 | `.8704` / `.9976` | `.8686` / `.9976` | `.8893` / `.9923` |

Priced, the arts gain most: their strike states run retail's slow frames (Tri-Somersault's
`0x1E` takes `720` ticks for retail's `734` vsyncs, `582` on the table; Vahn's chain `106` for
`121`, `89`), the chain films rise `.03` to `.09` and Super Ironhead reads `.857` against `.796`. Pricing
also takes back what the law alone loses on Element Change (`.954` by default, `.807` under
the law, `.960` priced) and Death Game (`.933`, `.838`, `.935`), and the three Thunder Storm
films sit within `.01` of the default once the page two frames back is read by the frames'
starts (`.85` read by their ends). The film means come out level or higher on the enemy casts and the
arts, but against the default the enemy casts drop six cues and gain two, the Seru casts drop
one and the arts two, so the pricing stays opt-in.

What still loses, by film (grade `capture`):

- **Rolls dealt again.** Astral Slash's arm 4 plays a miss's `0x54` and four `0x27F` in
  retail and a hit's `0x51` and four `0x0C` priced, and Megaton Press's victim reads `880` HP
  priced, `878` by default and `884` on retail: the longer frames reach the casts' rolls on
  other words. `0x8E` (`.286` priced, `1.0` by default) is the film its `--rand-track` seat was built for.
- **Terio Punch's arm 7** (`-.165`, three cues seven ticks late). Its frames cost `3387`
  hblanks on a plain recording as on the `--cd-trace` one, about `1220` of work under the
  polls, steady through the arm; the engine's priced work climbs `450` to `650` through the
  arm and peaks early in arm 8, where retail's falls to `160`. The burst of some sixty records
  is live in both, and what retail spends on it beyond its polygons is not found.
- **Megaton Press's arm 9** (`.459` priced against `.636` at the same game clock): beside the re-dealt
  scatter, the pink ground glow under the strike draws dimmer through the arm priced.
- **Not read further:** Plasma Strike's arm 5 hits and Fatal Decision's three extras in arm 12,
  both in capture arms that overrun priced.

## Where a slow frame's vsyncs go

No battle routine waits on its own: no battle overlay
calls `VSync` (`FUN_8005FB84`) or `DrawSync` (`FUN_80058104`), and the forced step `gp+0x5D8`
and the floor `0x8007B9D8` have no writer that runs in a battle (`jal` scan of every image,
`find-gp-relative-refs.py 0x5d8 --prot` and `--va 0x8007b9d8 --prot`). So a battle frame that
runs past its step does so on its cost alone, and the slow frames the films part on are work
and the CD stop watch, read off `--cd-trace` recordings
([`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)'s frame split):

- **Tri-Somersault's `0x1E`** (`210` vsyncs over its steps). The three arts-voice clips
  (`ReadS` `47`, `208` and `394` vsyncs in, `Pause` at `130`, `284` and `590`) poll `840` to
  `1040` times a frame. Their frames' work is `700` to `940` hblanks, the polls take them to
  `2000`..`2600`, eight to eleven vsyncs a step-`4` frame. Off the law a loaded frame runs one
  vsync past its step (`587` ticks for `734`); under it the state runs `722`.
- **Element Strike's arms 6 and 7** (`battle_rugi_rogue_pre_rogue_flame`). Rogue's line polls
  from arm 1 to the middle of arm 7. Through arms 1 to 5 the frames' work is `225` to `295`
  and they cost `630` to `815`, inside step `4`; the burning bodies of arms 6 and 7 lift the
  work to `780`..`1000`, and the polls take the frames to `2100`..`2800`. The golem's clip
  gains `8` a pass on both sides (rate `4`), and its `56` passes span `483` vsyncs in retail.
  A capture band's line loads the frame at the item's floor by default, so its frames run
  four or five vsyncs; priced from their polygons (opt-in) they load by their work.
- **The Super Arts' slow motion** is [a party member's ghosts](frame-cost-gpu.md#a-party-members-ghosts): a
  cost the engine prices, on by default.
- **The monster strikes' step-`4` passes** (Neo Grude, Nova, Gel Frog). Their frames sit
  at the clamp, `690` to `720` hblanks, and a pass reads `4` only when its own frame passes
  `0x2D0` raw: a cost within some `30` of the rung, which no table row resolves. The camera
  gains `yaw_inc * step` a pass on both sides.

Grade `disassembly` for the absence of a wait, `capture` for the four splits.

A capture recovers only its newest sixteen frames. `gp+0x480` counts frames and
the libetc vsync count `0x8007A894` counts vsyncs, but the frame counter
restarts somewhere no `SCUS_942.54` store shows (only its increment at
`0x80016BA8` is there) and nothing records the vsync count beside it. Two
captures of one session show how mixed the steps are:
`player_steal_skeleton_pre` to `_banner` is `304` vsyncs over `115` frames.

## Port

The engine ticks once a vsync, which keeps every per-vsync rate
whatever the step; the step only places the frame boundaries.
`BattleFrameClock` groups the ticks into frames - two vsyncs by default - for
the root-motion carry and the camera (`BattleCamera::set_frame_step`). The
camera keeps every tween's length in display frames: a step fires every `step`
vsyncs, the walker scales each increment by it, a tween armed over `a3` frames
lands in `a3 / step` steps (`frames_to_steps`; `steps_of` for the glides
authored in default-step steps), and the idle orbit turns `2 * step` a step.

Outside a summon band a frame runs the frame driver's own law over a measured cost
([what the ring holds](#what-the-ring-holds)). Inside a band, each module arm runs
on a step read off a retail recording of the cast
(`legaia_engine_cast::cast_module_frame_step`, `World::apply_cast_arm_frame_step`):
a band opens at `1` and its whole-screen arms read `4` on PCSX-Redux, where a voiced arm's
frames carry the [CD stop watch](frame-cost-cd.md#the-cd-stop-watch); the players' timing reads the same arms
at a console's CD response time. The table is a measurement
standing in for the frame's cost, not game data and not a model of the cause, and
the [next section](arm-step-table.md#what-the-arm-step-table-is) says how far it holds.
The capture band reads a second table of the same measurement
(`capture_arm_frame_step`), keyed on the action id because one module's bodies differ,
off harvest-state casts: its arms read `3` or `4` on the emulator's cost model where the
default is `2`, and an arm that seats a record every pass seats half as many at `4`
(V-Windhash's blade trail; [cast-module](../cast-module/notes-enemy-casts.md#prot-0947-v-windhash-and-neo-windhash)).
The enemy cast films add the casts the harvest states never reached, and a cast no
recording names runs its arms past the setup at `4`
([the capture band against the films](frame-cost-gpu.md#the-capture-band-against-the-films)).
A replay that knows retail's step installs it
while the action SM sits in one state (`World::seed_battle_frame_step`). The pass that leaves
that state hands the frame back to the ordinary step, and the arm tables and the ring own it from
there: a seed on `0x33` once held a summon's whole band on the ordinary step. The
retail-compare drive does so for a replayed cast caught in the summon close-up
`0x33` / `0x34`, where each pass re-arms case `0x12`'s three-frame tween: at
step `3` the walker lands it every pass, at `2` it trails
([retail-compare](../../tooling/retail-compare/battle-camera-ease.md)).

## A pass runs on the step the frames before it left

The frame-end pass
stores the new step to `0x1F800393` (`0x80017130..0x8001715C`, floor at
`0x80017198`), waits `VSync(0x1F800392)` (`0x800171B0..0x800171C0`), and only
then copies the new step into `0x1F800392` (`0x800171D8`). So the frame the
pass just ran is waited out on the step that pass ran at, and the step its own
cost raised belongs to the next pass, which both drains its timers by it and is
waited out on it. A pass's step and its frame's length are one value, read off
the ring through the frame before it. The first frame of an expensive draw
therefore runs on the cheaper step: Caruban's Fire Breath on a full party runs
its `0x29` frames near `450` hblanks (step `2`), its first `0x2B` pass on step
`2`, and the next passes on step `3` once that pass has cost `550`; deeper into
the breath its frames reach the `0x2BC` clamp and the step goes to `4`
(`battle_rugi_caruban_3_fire_breath_mid_cast` and its recording). On a lone
Vahn the same breath costs about `505`, under `0x1FF`, and stays at `2`
(`battle_rikuroa_caruban_fire_breath_mid_cast`). `FrameCostRing::push` keeps
this order: it stores a pass's cost and returns the step of the next one, and the
engine installs that step when the next pass opens its frame
(`BattleState::pending_frame_step`, taken by `World::battle_sm_pass_due` and the
per-pass claims beside it, and only by a claim of a later frame than the one that left
it), so the pass that raised it is still waited out on the step it ran at. The effect
scene graphs claim the pass's own frame in the frame tail, after the pass has run
(`World::summon_fx_pass_vsyncs`, `World::action_fx_pass_vsyncs`); taken there, every new
step re-timed the pass that raised it. An arm table's step is the arm's own frames'
cost and goes through the ring the same way, so a dearer arm's first pass runs on the
step the frames before it left and the arm's own step opens its second pass, as
retail's ramps read: Nova's arm 3 runs `1` then `4`, Vera's arm 4 `2`, `2`, `2` then
`4`, Palma's arm 5 `2` then `4`. A cheaper arm after a dear one runs the ring's step
until the dear entries leave it ([below](arm-step-table.md#what-the-arm-step-table-is)). Spanning a pass's own frame with the step its push returned shortened
every ring-driven step change by a pass, and spanning it with the step read before
the push (with the pass's timers still on the older step) left the pass's drain a
step behind its frame.

## What the ring holds

`FUN_800173BC` reads the hblanks since the last vsync
(`VSync(1)`, stored at `gp+0x3A8`), waits on `DrawSync(0)`, and reads them again
(`gp+0x3AC`, the value it returns): an entry is `max(cpu, gpu of the last table)`.
Across the library's PCSX-Redux battle states the two words agree on `.997` of them,
so on that machine the entry is the CPU's time alone and the GPU has no cost. Mednafen
states do show a gap, up to `127` hblanks.

PCSX-Redux's source says why. Its interpreter adds two cycles an instruction
(`Emulator::BIAS`, `src/core/psxinterpreter.cc`) and one more for each data load and
store through the memory map (`src/core/psxmem.cc`), with no cost for a GTE operation;
a GPU ordering-table DMA completes after as many cycles as the chain holds words
(`scheduleGPUDMAIRQ(gpuDmaChainSize(..))`, `src/core/gpu.cc`), and the GPU status word
always reads idle. Fill area, semi-transparency and primitive setup cost nothing, so
`DrawSync(0)` returns at once: a profile of `party_basic_attack_vs_gobu_gobu` puts
`0.1` hblanks of each `326`-hblank frame inside `FUN_80058104`. On Mednafen a field state
can be GPU-bound as a battle can: `keikoku_chest_pre` reads CPU `236` and entry `287`
(the table model `270`), `zenoir_summon_mid_cast` CPU `141` and entry `268`.
