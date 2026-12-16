# Frame step: the census and the derived pricing

Part of [battle stage and camera](../battle-stage-camera.md): the window's primitive census, the effect walker's price, the derived table and the derived pricing.

## Words the pricing passages use

The passages from here to the end of the frame-cost
material share a small vocabulary:

- **hblank**: the unit a frame's cost is counted in; `263` to a vsync.
- **rung**: one of the three costs at which the frame step rises, `0xF1`, `0x1FF` and `0x2D1`
  hblanks ([the frame step](camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)). A frame priced
  a few hblanks to either side of a rung takes a different step, which is what a *knife
  edge* is.
- **clamp**: a frame of `0x2D0` hblanks or more is stored in retail's ring as `0x2BC`; such a
  frame is *clamped*.
- **census**: the port's count of what retail would link for a frame, taken from world
  state so that every host prices a frame alike.
- **leaves**: the dispatcher's per-primitive routines, which link a primitive, drop it off
  screen or cull it. *The leaves' pricing*, or *the fitted prices*, is the set of per-unit
  constants in `frame_clock::leaf_frame_work`, fitted by least squares against PCSX-Redux
  recordings.
- **derived pricing**: the other price table, which takes every term from the retail
  interpreter's cycle counts and fits nothing.
- **retail interpreter**, or **runner**: `retail-exec`, which runs a retail routine off the
  disc from a save state and counts its cycles.
- **polled frame**: a frame under a streamed voice clip, whose CD polls take a share of
  the CPU and stretch the frame. A *line* is a cast module's voice clip and a *shout* an
  Art's.
- **plain** and **on retail's steps**: a film run on the engine's own pricing, and one run
  on the recording's frame steps (`--retail-steps`), which takes the pricing out of the
  score.

## The census

The window's count is not retail's, and only the window has one. It
counts its draw lists, not an ordering table: the grid's quads arrive as unpaired
triangles and count twice, every effect billboard twice, the backdrop's off-screen
primitives once each. Against retail's own tables, read out of `62` battle states with
`display-list` (the polygon packets of the chain the frame links), the window counts `1.45`
times retail's. And a headless session, the play page and the window each priced a frame
differently, so a replay seeded headless parted from its windowed recording.

`legaia_engine_scene_host::battle_link_census` counts the frame from world state alone,
in the scene host's tick, which every host runs. The geometry is the disc's, built once a
fight: the backdrop's objects, each party member's battle form, each monster's archive
mesh, the summon creature's, the effect library's meshes the live parts draw. What moves is
read off the world through the kernels the hosts draw with: the battle camera, each body's
placement, pose, drawn objects and draw plan, the ghost walk, the grid's cell culls. The
rules are the dispatcher's:

| Class | What links | Grade |
|---|---|---|
| Every primitive | Not under the near floor (mean corner `SZ` under `64`, `OTZ` `0x10` at shift `2`), no corner behind the eye | disassembly |
| A single-sided draw | Front faces only; a quad is kept when either half faces the eye (`0x80045A38..0x80045A6C`) | disassembly |
| The backdrop pair | Copy A front faces, copy B by its word, slot 1 under the frame's angle; a primitive with every corner past one screen edge is dropped | disassembly (quads), capture (triangles) |
| The ground grid | Four `POLY_GT4` a visible cell (`grid_walk`) | disassembly, capture |
| A drawn body's ground shadow | `24` packets, gated as the disc is | capture |
| The effects | Each part through its library mesh (a bank-3 quad as sixteen `GT3`), each kind-4 node's quads, one `POLY_FT4` a pool sprite, one packet a weapon-trail, streak or ribbon quad | port |

The backdrop's off-screen reject is `FUN_80044798`, which the quad leaves call under a
colour word carrying `0x40` in its top byte, as the backdrop arm's always does. The
retail tables drop the backdrop's off-screen triangles too: on `jou`'s stage the census
reads `105` backdrop primitives with them dropped and `259` without, where retail's table
holds `111`. The shadows are the `0x7F80` CLUT family of every battle table read, always a
multiple of `24`. The HUD and the other 2D layers are not counted; they ride the base.

The census counts the frame a pass leaves, so the pass's close waits for it. Retail
measures a frame from one `VSync` return to the next (`FUN_800173BC` at the flip), the
pass's node ticks and the primitives they link inside it, and the step its cost reads opens
the next pass. The scene host counts after the world's tick, and a close made inside the
tick reads the count of the pass before: on `battle_jou_party_vahn_tri_somersault_super_open`
the slow motion's first lone ghost (retail `685`, step `3` next) is then priced on both ghosts
(`816`), the next pass runs `4`, and Vahn's clip reaches the Super Art's commit a pass early
with Theeder's flinch `24` cursor units short. The world leaves a census-priced pass's
close to the host (`World::close_pass_after_census`), which makes it once its count of the
tick is in; the pass sequence then reads retail's cursor for cursor up to the commit. Grade
`disassembly` for the order, `capture` for the film.

The count is of the frame the pass draws, and that frame is not finished when the world's
tick returns. The effect-script walk (`FUN_801DEA50`, from the anim tick) hands its spawns
to the effect pool and the prototype scene ahead of the battle draw tick `FUN_800480D8`, so
retail's frame links a hit's spark burst on the pass that struck it. The port routes those
spawns, runs the hit bursts and runs the seater of every part the tick seated in the frame
tail (`World::route_battle_effect_spawns`, from `World::step_world_frame_tail`), after the
scene host's tick; counted behind the tick, the
spawn pass is priced on the pass before's effects and its parts reach the ring a pass
late. The scene host therefore closes a pass at the head of the next tick, on the census of
the frame it drew (`SceneHost::tick`), and still counts a held tick behind its own tick.
On `battle_jou_nova_v3_strike` the swing's spark pass (retail over `0x2D0`, step `4` next)
priced `709` on the pass before's census and `728` on its own, and the strike reads `.954`
against `.912` on the pass before's; `battle_nilboa_neo_grude_strike` `.964` against `.928`, `battle_korb2_warhalf_strike`
`.993` against `.985`. The recorder's `cost` column reads the push one tick later than a count behind the tick would.
Grade `disassembly` for the walk's place ahead of the draw, `capture` for the films.

A sinking body costs more than it links. The defeat fade's sink raises the body's `+0x42`
(`0x800504AC`), and `FUN_80048A08` then sends every object of it through `FUN_8001C204` and
the TMD renderer `FUN_8002735C` instead of the dispatcher's leaves
([a raised `+0x42`](../renderer/mesh-leaf.md#what-a-raised-0x42-draws)), which runs its GTE work on every
primitive of the object. A `--gpu-cost` recording of `battle_jou_party_vahn_chain_open`, one
PC sample a vsync, finds the pass inside `0x8002735C..0x80028098` and `0x8001C2xx` through the
target's sink in state `0x20` and nowhere else, its table's polygon count level with the
census's while the frame costs `55` to `75` hblanks over the census line; the same film's `0x51`
frames sit on it. Over the arts films the unloaded `0x20` frames under a sink read `.13` to
`.19` hblanks a primitive of the sinking mesh over their `0x51` frames, so the census prices
the walk at `FLOOR_CLIP_WALK_MILLI` (`.16`) a primitive of the clipped body's drawn objects
(`LinkCount::floor_clip_walk`), outside the link count. Grade `disassembly` for the arm,
`capture` for the price.

That excess is the line's, over a census that still holds the body. The leaves' pricing
(`leaf_frame_work`) drops a sinking body's objects and primitives instead, so it took the walk
for the whole and priced a sink at almost nothing: Gala's Flying Knee on Rogue's bridge
(`ropeway_gala_flying_knee_late`) rose `6` hblanks on the sink's first pass where retail rose
past `0x2D0`, and the arts films' sink passes read `4` to `37` under retail with every clamped
one priced under `0x2D0`. The retail interpreter prices the walk itself: states written inside
three films' sinks (`LEGAIA_RAM_AT`, `retail-exec battle-cost --mode bodies`) put the Killer
Bee's (`17` objects, `293` primitives) at `250k` cycles on the first pass, `164k` once it is
wholly under the floor, against `95k` through the dispatcher before the sink. Against the
census's corners on the paired pass - every corner on the kept side, some, none
(`LinkCount::floor_clip_fates`, the slab `battle_actor_floor_clip` hands the hosts) - the walk
reads `3771` cycles an object (`FUN_8001C204` `1610`, the renderer's set-up `2161`), `436` a
primitive, `251` more for a primitive drawn whole and `556` for one the ring clip `FUN_80027F00`
cuts, rms `3` hblanks over `47` frames of the Bee, a Theeder (`8`, `232`) and Slash Kick's
target (`11`, `384`) (`derived_cost::floor_walk_cycles`). A body under the floor still
costs its transforms. The leaves price the walk on that table
(`WorldToggles::battle_floor_walk_whole`, on; `LEGAIA_BATTLE_FLOOR_WALK=0` keeps the excess),
and the derived pricing takes it for its old mean of `445` and `740`. On the arts films the
step agrees with retail's on `.977` of plain-run frames against `.971` (state `0x20` `.963`
against `.951`), and on retail's own trajectory, clamped frames counted, `.989` against `.980`.
Image and camera do not move (`.9655` / `.9654`, `1.03` px): the films' camera parts from
retail's before their sink. Grade `capture` (runner) for the units, engine geometry for the
fates.

Over the `62` states the census reads `1.04` times retail's polygon count, median error
`174` primitives, correlation `.91` (the window `.906`); what is left is mostly the still's
engine frame standing a pass or an effect away from retail's. On a strike state
(`battle_jou_gimard_v3_strike`) it reads `2505` against retail's `2591`: stage `105` and
`111`, grid `464` and `452`, the bodies `1936` against `1884`. Tail Flare's flight is the
known miss: from the flame's spread on, retail's table holds about `3750` and the census
`3000` to `3400`. Retail's tables at vsyncs `40`, `80` and `140` of the cast (states saved
off the recording's state with nothing pressed) put the difference in the combatants'
own CLUT families: the three party members link `763`, `724` and `651` packets and the
Gimards `658`, where the cast's first frame holds `415`, `562`, `537` and `214`, and every
one of those packets is flat-textured (`FT3` / `FT4`) where the first frame's Vahn was
Gouraud. The grid, the stage and the shadows hold. The engine draws the bodies once each
and the Gimards' two ghosts, about `640` packets short; what retail draws there (a second
pass of each body under the flame's tint, or ghosts on the party) is not traced.

The work line is fitted on retail's unloaded frames (cost under the clamp, frame inside
its step plus one, summon band arms left out) paired with the census on the engine tick
the film scorer pairs them on, half the films to train and the other half to score, over
the four film sets (`165` films):

| Work model | Held-out rms (hblanks) | Step read right |
|---|---:|---:|
| Action-state table (the default) | `137` | `.747` |
| Census, `117 + .200` a primitive (`linked_frame_work`) | `82` | `.798` |
| Window count, `82 + .163` a polygon | `75` | `.887` |

On the strike and arts films the census reads rms `37` to `54` and `.92` to `.95`; the
enemy casts are where it is weakest (rms `119`, `.68`, the table `.52` to `.64`): their
effects are what it counts least well, Tail Flare's flame above all.

Priced from the census, a frame's work keeps the table in two places: every arm an arm
table steps (the capture band's as the summon band's), and the whole summon band
`0x33..=0x36`. Priced there too, the enemy casts' capture band `0x70` agrees with retail on
`.81` of its game time against the table's `.88` (the engine a third of a step over), the
summon opening on `.58` against `.98`, the Seru band's unstepped `0x36` passes on `.965`
against `.994`, and the cues fall as they do under the window's count with the span law:
enemy casts `.9775` against the table's `.9985` (both Kiss of Death films lose their cue), Seru casts `.9754` against
`1.0` (`0x8E` `.286`). So the cue losses seen with the polygon cost on are the
pricing of those arms, not the window's host-bound count.

The effects cost their ticks as well as their links. Every live move-VM part runs its node
tick `FUN_80021DF4` and every live child of the effect pool `_DAT_8007BD30` its walker step,
whatever it links, and the census counts only the link (a spark's one or two primitives).
Priced on its own, the tick is the action-state table's measured load
(`World::battle_frame_tick_cost`: `EFFECT_PART_COST`, `2` hblanks a part, and the effect
walker's own branches, [below](#the-effect-walkers-price)), added over the census line. Against the arts films'
unloaded frames the residual over the line follows the live parts (correlation `.38` in
`0x1E`, `.51` in `0x51`) and no other class. The same work is what a flat `25` hblanks over the line
stands for on a monster's strike frames, which the tick term replaces: its spark bursts
carry it. With the tick term, over the arts films the image mean reads `.9442` against `.9395` without it (Vahn's late chain
`.967` against `.906`, Sonic Javelin `.942` against `.895`), over the strike films `.9843` against `.9831`
(Frog `.964` against `.908`); the step agreement reads `.943` against `.951` on the arts and `.968` against
`.961` on the strikes. Grade `disassembly` for the walks, `capture` for the prices.

## The effect walker's price

The flat `1.6` a pool child is a fit to Caruban's flames, and
other children cost retail less: `--retail-parts` recordings read over the census on the
paired engine tick leave Koru's walk-in dust (`nilboa_koru_pre_blade_breath`, `118`
children, step `2`) `86` hblanks under the engine's price on average, a child priced
`1.0` over what retail's frames carry. PCSX-Redux's ring entry is its CPU word alone (the
GPU is free), so the difference is the walker's own work, not the sprites' size or blend.
The walker `FUN_801E0080` runs its first pass once per vsync of the frame step while
anything is live (`lbu v1,0x393(v1)` / `sltu` / `bne` at `0x801E06C0..0x801E06CC`), each
sweep visiting all `32` master and `128` child slots, and its second pass builds, projects
and links one `POLY_FT4` a live child with no cull (`0x801E06D8..0x801E09C0`). A retired
child keeps stepping: retiring zeroes its wait and count but the advance loop tests the
wait alone, so retail reads on through the `efect.dat` bytes after the batch, a motion step
each, until a delay byte reads non-zero shifted into the byte-wide wait
(`EffectCatalog::anim_overrun`).

Run in `retail-exec` beside the port's pool over `3600` random walks at steps `1..=4`,
priced on PCSX-Redux's clock (two cycles an instruction, one more a load or store, the GTE
free, `2172` cycles an hblank), the walker fits its branches to `1.2` hblanks rms
(`the_walker_costs_its_branches`): a live sweep `4243` cycles, an active master `108`, a
spawn record `179`, a child on its countdown `157`, a frame advance `166`, an overrun
advance `149`, a drawn child `652`. The port's pool counts the branches each walk takes
(`Pool::work`, `WalkWork`), and `frame_clock::effect_walk_cost` prices a frame's over the
census line: the first live sweep is in the line's base, and a drawn child's link is in the
census already. Over the same recordings the residual's slope against the child count reads
`.24` hblanks a child on Koru's dust against `-1.0` on the flat price, `.06` against `-.76` on Kemaro's Lava
Breath, `.04` against `-.27` on Slippery's Poisonous Breath and `.34` against `.13` on Thunder Blast.

As a frame step source it moves the films little. Over re-recorded film sets, plain seat,
one build each way, the walker's price against the flat one: enemy casts `.9560` against `.9559` (Blade Breath `.974` against `.928`, Thunder
Needle `.945` against `.936`, Gigaton Press `.925` against `.919`, Thunder Burst `.941` against `.989`),
Seru casts `.9714` both ways, party arts `.9435` against `.9442` (Sonic Javelin `.924` against
`.942`), monster strikes `.9845` against `.9846`, every cue kept. The falls are passes that
cross a step's edge earlier once the dust stops lifting the frames around them. So the
walker's price is an opt-in (`WorldToggles::battle_effect_walk_cost`,
`LEGAIA_BATTLE_WALK_COST=1`) and the census keeps the flat price by default. Grade
`disassembly` for the walker's passes and the overrun, `capture` (an interpreter count on
PCSX-Redux's timing) for the prices.

Weighing the ghosts' flat packets lighter, as a fit on the strike and arts frames suggests,
moves the arts images down: a party ghost priced flat at `PARTY_GHOST_DRAW_COST` under the
census put Vahn's chains at `.876` and `.858` against `.925` and `.906`, their finisher frames
(two ghosts, `716` to `722` on the census) falling under `0x2D0` where retail's run step `4`.
The census counts each ghost primitive once.

## The backdrop's own work

A frame that draws neither the backdrop pair nor the ground
grid costs less than the line's intercept says. Retail transforms every backdrop primitive
before the quad leaves' off-screen reject (`FUN_80044798`) or the winding test drops it, and
the grid walks its cells to cull them, so the pair costs a near-constant share of the frame
that the linked count does not see. On the black-backdrop close-ups the PCSX-Redux recordings
read it plainly: Final Crisis's arm 6 links some `740` primitives and costs `200` (step `1`),
Fatal Decision's arms 6 and 7 link `540` and cost `183`, where the line gave `265` and `225`
(step `2`). The line is `75` hblanks, `42` more while the backdrop or the grid draws
(`LINKED_BACKDROP_WORK`, `World::battle_backdrop_drawn`), and `.200` a primitive; every
frame that draws the stage keeps its price. Over the cost-carrying recordings of the strike,
arts and enemy sets (state-and-arm medians of the unloaded frames against the census on the
same state and arm) the step read right is `.769` against `.730` without the backdrop's share on the enemy casts, `.898` against
`.893` on the arts, and `.987` either way on the strikes. PROT 0898's scanline wash keeps the share:
it fills the screen where the backdrop stands, its price was read over the line with the
share in it, and Genocidal Cannon's close-ups under it (no stage, some `500` primitives) run
step `4` under the polls on every retail frame; without the share they read `3` and both
films fall `.017`. On the four film sets (image mean, cue mean, step agreement) the enemy
casts read `.9461` / `.9999` / `.892` against `.9446` / `.9995` / `.887` without the share: Final Crisis's film
(`cort_evolved_card_pre_doomsday__B4`) reads `.961` against `.796` and plays all its cues, its
arm 6 on retail's step `1`. The arts read `.9428` against `.9419` (Tri-Somersault `.787` against `.768`),
the strikes, the Seru casts and the Seru casts on full-party fights read the same. The
constant is a plateau, not a point:
intercepts from `45` to `87` (the rest to `117`) read alike. Weighing the classes apart (the
grid, the stage, the bodies, the shadows, the effects) fits the costs no better held out by
film and reads the steps worse (`.53` to `.60` on the enemy casts), so the census still counts
each linked primitive once. Grade `disassembly` for the reject path, `capture` for the price.

The four sets, one default build and the census-priced opt-in (image mean, cue mean, step
agreement over the game time):

| Set | Films | Default | Census priced |
|---|---:|---|---|
| Player arts | 20 | `.9300` / `.9982` / `.837` | `.9295` / `1.0` / `.924` |
| Monster strikes | 65 | `.9816` / `.9996` / `.954` | `.9803` / `.9996` / `.956` |
| Seru casts | 29 | `.9567` / `1.0` / `.993` | `.9567` / `1.0` / `.992` |
| Enemy casts | 110 | `.9347` / `.9985` / `.841` | `.9355` / `.9991` / `.867` |

Over the four sets step agreement reads `.926`, against `.909` on the table. Priced, the arts' strike states
agree with retail on `.90` to `.94` of their game time and Tri-Somersault's arts voice lands
(`1.0`, `.964` on the table); the enemy casts' `0x2B..0x2E` and Done band agree further, and Gimard's
Tail Flare plays all fifteen cues with no window.

## A body breaking up

A body, ghost or effect part whose `+0x7A` is up leaves the dispatcher: `FUN_80048A08` tests the
floor clip's `+0x42` first (`0x80048E9C`), then `+0x7A` (`0x80048EAC`), and hands each object to
the [shatter renderer](../renderer/shatter.md) `FUN_80029888`, which splits and moves every
primitive itself in `FUN_80029DD8`. Counted as a dispatcher draw, such a body reads far too cheap.
Gimard breaking up at the end of his summon (`11` objects, `182` triangles, `87` quads) costs
`388051` cycles there, `181` hblanks, about `160` over what the leaves read.

The census prices it on the law the field's shattering models already use
(`derived_cost::SHATTER_CYCLES`: `4774` an object, `50` a vertex, `855` a triangle, `1625` a
quad). Its triangles and quads come to `297k` of the `298307` cycles retail's `FUN_80029DD8`
spends on Gimard. The film of Koru's Gigaton Press, which breaks a body up too, reads `1.000`
with it. `WorldToggles::battle_leaf_shatter`, on by default
(`LEGAIA_BATTLE_LEAF_SHATTER=0` restores the dispatcher's price). Grade `disassembly` for the
branch, `capture` (runner) for the cycles.

## The derived table

The census's terms are fits to films. `retail-exec` counts what each
unit of a battle frame costs retail on PCSX-Redux's clock, off library states played on
([battle frames by unit](../../tooling/retail-frame-cost.md#battle-frames-by-unit)), and the
table it gives (`legaia_engine_battle_loop::derived_cost`, the opt-in
[derived pricing](#the-derived-pricing)) reproduces those states'
ring entries to `7` hblanks rms. Beside the fitted terms (derived in hblanks, interrupts out
unless named):

| Term | Fitted | Derived |
|---|---|---|
| `LINKED_WORK_MILLI` | `.200` a link | `.202`: its own pass `.116`, the rejected primitives beside it `.072`, groups and calls `.014` |
| `LINKED_FRAME_BASE` | `75` | `23.8`, `11.3` a body, `3.4` an idle walk, `11.6` a vblank interrupt the work spans |
| `LINKED_BACKDROP_WORK` | `42` | the stage's unlinked primitives, `17..55` over `.200` a link; the grid `-5` |
| `EFFECT_PART_COST` | `2` a part | its tick `.74` (mean), a kind-4 build `3.0` |
| `effect_pool_cost` | `1.6` a child | a draw `.31`, a step `.07` a sweep, `1.8` a retire |
| `FLOOR_CLIP_WALK_MILLI` | `.16` a primitive | `.21..34` a primitive walked, `.127` through the dispatcher |
| `SCANLINE_WASH_WORK` | `60` | not read: no library state stands under the wash |
| `PARTY_GHOST_DRAW_COST` | `90` a ghost | `70` (Gala), `81` (Noa), `97` (Vahn); a monster's `32..75` |

The slope is the dispatcher's own price: a link, its share of the culled and off-screen
primitives, groups and calls come to the fitted `.200`. The intercept is where the fit
stands in for structure. A body costs about `11.3` hblanks whatever it links (the draw's
fixed part, fifteen objects' matrices at `.32`, the keyframe decode `2.9`, the draw tick,
its share of the base), and the five actor-list walks `FUN_8001ADA4` add `5.3` a frame, so
the derived base runs from about `61` on two bodies at one interrupt to `107` on five at
two, where the census holds `75` for every frame. The backdrop share is the stage: Gobu Gobu's backdrop walks `648` primitives a
frame and links `82`, `55` hblanks against the `16` its links are priced at, while the grid
costs `68` fixed and `.18` a visible cell, `89` hblanks against the `94` its `470` links are
priced at. Grade `capture` (an interpreter count on PCSX-Redux's timing).

## What a pool child costs, by kind

The walker runs one path for every child: a draw `665`
cycles, a step `150` a sweep (the frame step's), and on the child's retire the overrun, `26`
advances (`3895` cycles) on every batch read but one of `34`. Children differ by how often
they retire. Timed visit by visit, Koru's dust (`koru_pre_blade_breath`) costs `.31` to draw,
`.175` to step and `.146` in overruns, `.63` hblanks a child-frame; Caruban's flames
(`battle_rikuroa_caruban_fire_breath_mid_cast`) `.31`, `.206` and `.201`, `.72`. So the films'
`.68` against `1.8` a child is not the walker: as Caruban's flames rise from `3` to `50` its
frames also draw three more dispatcher objects (the breath's meshes, `19.5` hblanks) and the
caster's ghosts, and a fit by child count carries them. Grade `capture`.

Rock Lizard's Earthquake (`battle_nilboa_rock_lizard_earthquake_mid_cast`, forty frames, the
pool from `0` to `112` children) grows `3.43` hblanks a child: its links `1.57` (`12.7` a
child, the rocks each puff bursts with), the kind-4 mesh builds `.59` (`.16` builds a child
at about `3.7` each), the walker `.81`, the part ticks `.10`, the dispatcher's groups, calls
and culled primitives `.14`. The cast module's own tick does not grow (`.01` a child). Of
these the census prices the links, the walker and the parts; nothing in it prices a kind-4
node's build (`FUN_80028158`, `6386` cycles and `59` a segment), which is the size of the
`.38` a child the engine's Earthquake frames fall short by. Grade `capture` for the costs,
inference for the shortfall's owner.

## Three terms on this clock that the line does not hold

`WorldToggles::battle_me_decode_cost`
(on by default) prices an art commit's `"ME"` keyframe decode (`FUN_8002B28C`): real CPU
work, `95` to `122` hblanks
on the commit passes of Noa's Frost Breath, Gala's Thunder Punch and Vahn's Slash Kick, at
`2.27` cycles an instruction with its data accesses, which `frame_clock::me_decode_work` charges
(`ME_DECODE_CYCLES_PER_STEP_MILLI`) on PCSX-Redux's battle timing; a console's and Mednafen's run it
out of the instruction cache at `1.165` ([the reader there](frame-cost-console.md#the-me-reader-on-the-consoles-clock)). `battle_effect_walk_cost` (opt-in) prices the
walker's branches: real, the in-frame visits read the random-walk fit within `5%` (a step
`150` against `157` and `166`, an overrun advance `150` against `149`, a draw `665` against
`652`, a sweep `4446` against `4243`), and the flat price it replaces runs about `.9` a child
over these for a child that lives. `frame_clock::CYCLES_PER_HBLANK` (`2172`) is the
video clock's hblank, `1.2%` longer than PCSX-Redux's `2146.3`. `battle_arts_shout_cd` (opt-in) prices
a CD read's polls, whose length is the emulator's CD timing and no instruction count: the
interpreter takes no CD interrupt and cannot read it, so it stays the `--cd-trace`
recordings' measurement. Grade `capture`.

## The derived pricing

`WorldToggles::battle_derived_frame_cost` (`LEGAIA_BATTLE_DERIVED_FRAME_COST=1`,
off by default; the field's own `derived_frame_cost` is on) prices a census-priced battle frame from the derived table instead of the
fitted line. The census counts the frame by the table's units as it counts its links
(`LinkCount::units`, `World::note_derived_units`), and `derived_cost::frame_hblanks` prices
them on PCSX-Redux's clock (`2146.3` cycles an hblank) with the interrupts the frame takes:
its own `10.3` hblanks and `11.6` a vblank the work spans
([the interrupt term](../../tooling/retail-frame-cost.md#states-from-inside-a-film)). Where the census has no count of its own the pricing reads one of two stand-ins:

| Unit | Engine count | Source |
|---|---|---|
| A primitive's fate | each census primitive by topology: linked, off-screen (the backdrop's reject), culled by the winding test, culled by the near floor or behind the eye (the longer path) | engine geometry |
| A primitive's leaf | the class mean over the leaves, weighted by how often each ran | measured ratio |
| Groups | `1.92` an object (`13900` groups over `7246` calls) | measured ratio |
| A body's off-screen primitives | linked: the census applies no off-screen test to a body, and the two paths cost within `7%` | engine geometry |
| A body, a ghost | each drawn body and ghost, its drawn objects | engine geometry |
| The grid | its visible cells | engine geometry |
| A shadow | a `24`-segment build and `24` linked quads, one object | engine geometry |
| A kind-4 node | one build a frame, a segment a quad of its mesh, its quads linked | engine geometry, segments approximated |
| A swept band | each packet at a linked triangle's price | engine count |
| A floor-clipped body | its objects, its primitives and their corners' fates on the walk's units (`floor_walk_cycles`) | engine geometry |
| Move-VM parts | each live part's tick at the mean | engine count |
| The walker | the branches its walks took since the last priced pass | engine count |
| An art's `"ME"` decode | `parts * frames * 1162` cycles | engine count |
| The template tick, the actor-list walks | their means a frame | measured |

The measured ratios are the leaf mix, the groups an object and the template tick's and
list walks' means; every other count is the census's own, on every host.

Against the four film sets (the same recordings, one build, the census line against the
derived pricing; camera is the sustained law error in pixels, key rms and step-right the
retail unloaded frames' state-and-phase medians against the engine's priced work):

| Set | Films | Image | Cue | Camera | Step agreement | Key rms | Step right |
|---|---:|---|---|---|---|---|---|
| Party arts | 20 | `.9454` / `.9457` | `.9982` / `1.0` | `1.46` / `1.78` | `.943` / `.948` | `35` / `38` | `.938` / `.953` |
| Enemy casts | 65 | `.9513` / `.9440` | `1.0` / `.9904` | `2.50` / `2.18` | `.915` / `.904` | `116` / `118` | `.767` / `.772` |
| Seru casts | 29 | `.9721` / `.9721` | `1.0` / `1.0` | `5.91` / `5.91` | `.992` / `.992` | `35` / `15` | `1.0` / `1.0` |
| Monster strikes | 65 | `.9847` / `.9830` | `1.0` / `1.0` | `.35` / `.58` | `.969` / `.966` | `29` / `32` | `.981` / `.942` |

Over all sets the key rms reads `80.5` against `81.0` and the step agreement `.960`
against `.956`. The `387` battle stills read the same under both, every state's image to the
last digit: a still prices no frame. The derived bias is a few hblanks under where the line's is `17` over, but
it is not a strict win: the Seru frames come in (`15` hblanks rms against the line's `35`), the strikes and
the enemy films' Done band (`0x51`, `30` hblanks under) go out, and Kor's Gaza's Astral
Slash loses a cue. Zenoir's Fire Claw is the row it fixes: retail's `0x2B` frames cost
`504` (step `2`), the line `529` (step `3`) and the derived pricing `506`. Rogue Wind's
first `0x70` passes keep the arm table's step under both, so neither reaches retail's
`692`. So the derived pricing stays opt-in.

The strikes' and the Done band's shortfall is the census's count, not the table's price.
On Medusa's strike (`battle_korb2_medusa_strike`) the runner reads retail's dispatcher
walking about `2100` linked, `720` off-screen and `1750` culled primitives a frame, where
the census on the same fight counts `1990`, `315` and `2270` (`units.csv` beside a film's
`meta.csv`): some `500` primitives retail transforms whole (linked or dropped off screen,
`210` to `270` cycles) the census drops at the winding or near test (`68` to `92`), about
`40` hblanks on a full-party frame. The actor render's list walks do not follow the live
parts as a fit across states suggests: on Cort's strike fourteen parts read `1.9` hblanks
on one frame and three read `15` on another, so they stay at their mean.
