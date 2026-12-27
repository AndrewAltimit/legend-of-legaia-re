# Frame step: the census and the derived pricing

Part of [battle stage and camera](../battle-stage-camera.md): how the port counts what a battle
frame links, what an effect and a backdrop cost, the derived table and the derived pricing.

<a id="words-the-pricing-passages-use"></a>
## Vocabulary

The frame-cost pages share a small vocabulary:

- **hblank**: the unit a frame's cost is counted in; `263` to a vsync.
- **rung**: one of the three costs at which the frame step rises, `0xF1`, `0x1FF` and `0x2D1`
  hblanks ([the frame step](camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)).
  A frame priced a few hblanks to either side of a rung takes a different step; a pass in that
  position is said to sit on the edge of a step.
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

<a id="the-census"></a>
## Census

The port prices a battle frame by counting what retail would link for it.
`legaia_engine_scene_host::battle_link_census` counts the frame from world state alone, in the
scene host's tick, which every host runs. The geometry is the disc's, built once a fight: the
backdrop's objects, each party member's battle form, each monster's archive mesh, the summon
creature's, the effect library's meshes the live parts draw. What moves is read off the world
through the kernels the hosts draw with: the battle camera, each body's placement, pose, drawn
objects and draw plan, the ghost walk, the grid's cell culls.

The native window's own draw lists are not used for this, because they count differently and only
the window has them: the grid's quads arrive as unpaired triangles and count twice, every effect
billboard twice, the backdrop's off-screen primitives once each. Against retail's own tables, read
out of `62` battle states with `display-list` (the polygon packets of the chain the frame links),
the window counts `1.45` times retail's. Priced from them, a headless session, the play page and
the window each priced a frame differently, so a replay seeded headless parted from its windowed
recording.

The rules are the dispatcher's:

| Class | What links | Grade |
|---|---|---|
| Every primitive | Not under the near floor (mean corner `SZ` under `64`, `OTZ` `0x10` at shift `2`), no corner behind the eye | disassembly |
| A single-sided draw | Front faces only; a quad is kept when either half faces the eye (`0x80045A38..0x80045A6C`) | disassembly |
| The backdrop pair | Copy A front faces, copy B by its word, slot 1 under the frame's angle; a primitive with every corner past one screen edge is dropped | disassembly (quads), capture (triangles) |
| The ground grid | Four `POLY_GT4` a visible cell (`grid_walk`) | disassembly, capture |
| A drawn body's ground shadow | `24` packets, gated as the disc is | capture |
| The effects | Each part through its library mesh (a bank-3 quad as sixteen `GT3`), each kind-4 node's quads, one `POLY_FT4` a pool sprite, one packet a weapon-trail, streak or ribbon quad | port |

The backdrop drops its off-screen primitives. The backdrop's off-screen reject is `FUN_80044798`,
which the quad leaves call under a colour word carrying `0x40` in its top byte, as the backdrop
arm's always does. The retail tables drop the backdrop's off-screen triangles too: on `jou`'s
stage the census reads `105` backdrop primitives with them dropped and `259` without, where
retail's table holds `111`. The shadows are the `0x7F80` CLUT family of every battle table read,
always a multiple of `24`. The HUD and the other 2D layers are not counted; they ride the base.

### When a pass is counted

A pass is priced on the frame it draws itself, so it is closed only after that frame has been
counted. Retail measures a frame from one `VSync` return to the next (`FUN_800173BC` at the flip),
the pass's node ticks and the primitives they link inside it, and the step its cost reads opens
the next pass. In the port the scene host counts after the world's tick, and a close made inside
the tick reads the count of the pass before. The world therefore leaves a census-priced pass's
close to the host (`World::close_pass_after_census`), which makes it once its count of the tick is
in.

The count is of the frame the pass draws, and that frame is not finished when the world's tick
returns. The effect-script walk (`FUN_801DEA50`, from the anim tick) hands its spawns to the
effect pool and the prototype scene ahead of the battle draw tick `FUN_800480D8`, so retail's
frame links a hit's spark burst on the pass that struck it. The port routes those spawns, runs the
hit bursts and runs the seater of every part the tick seated in the frame tail
(`World::route_battle_effect_spawns`, from `World::step_world_frame_tail`), after the scene host's
tick. The scene host therefore closes a pass at the head of the next tick, on the census of the
frame it drew (`SceneHost::tick`), and still counts a held tick behind its own tick.

Two films show the cost of closing a pass early ([case
notes](frame-cost-case-notes.md#when-a-pass-is-counted)). Grade `disassembly` for the order,
`capture` for the films.

### Sinking bodies

A body sinking through the floor costs more than it links. The defeat fade's sink raises the
body's `+0x42` (`0x800504AC`), and `FUN_80048A08` then sends every object of it through
`FUN_8001C204` and the TMD renderer `FUN_8002735C` instead of the dispatcher's leaves ([a raised
`+0x42`](../renderer/mesh-leaf.md#what-a-raised-0x42-draws)), which runs its GTE work on every
primitive of the object. A body under the floor still costs its transforms.

The retail interpreter prices the walk, from states written inside three films' sinks
(`LEGAIA_RAM_AT`, `retail-exec battle-cost --mode bodies`):

| Unit | Cycles |
|---|---|
| an object | `3771` (`FUN_8001C204` `1610`, the renderer's set-up `2161`) |
| a primitive | `436` |
| more for a primitive drawn whole | `251` |
| more for a primitive the ring clip `FUN_80027F00` cuts | `556` |

The fates are counted against the census's corners on the paired pass - every corner on the kept
side, some, none (`LinkCount::floor_clip_fates`, the slab `battle_actor_floor_clip` hands the
hosts). The port's table is `derived_cost::floor_walk_cycles`. The leaves price the walk on that
table (`WorldToggles::battle_floor_walk_whole`, on; `LEGAIA_BATTLE_FLOOR_WALK=0` keeps the
excess), and the derived pricing takes it for its old mean of `445` and `740`. On the fitted line
the excess is `FLOOR_CLIP_WALK_MILLI` (`.16`) a primitive of the clipped body's drawn objects
(`LinkCount::floor_clip_walk`), outside the link count. The recordings are in the [case
notes](frame-cost-case-notes.md#sinking-bodies).

### Accuracy of the count

Over the `62` states the census reads `1.04` times retail's polygon count, median error `174`
primitives, correlation `.91` (the window `.906`); what is left is mostly the still's engine frame
standing a pass or an effect away from retail's. The largest known miss is Tail Flare's flight,
where retail's table holds about `3750` polygons and the census `3000` to `3400` ([case
notes](frame-cost-case-notes.md#tail-flares-flight)).

### Fitted work line

The work line turns the count into hblanks. It is fitted on retail's unloaded frames (cost under
the clamp, frame inside its step plus one, summon band arms left out) paired with the census on
the engine tick the film scorer pairs them on, half the films to train and the other half to
score, over the four film sets (`165` films):

| Work model | Held-out rms (hblanks) | Step read right |
|---|---:|---:|
| Action-state table (the default) | `137` | `.747` |
| Census, `117 + .200` a primitive (`linked_frame_work`) | `82` | `.798` |
| Window count, `82 + .163` a polygon | `75` | `.887` |

On the strike and arts films the census reads rms `37` to `54` and `.92` to `.95`; the enemy casts
are where it is weakest (rms `119`, `.68`, the table `.52` to `.64`): their effects are what it
counts least well, Tail Flare's flame above all.

Two parts of a fight keep the action-state table under the census: every arm an arm table steps
(the capture band's as the summon band's), and the whole summon band `0x33..=0x36`. Priced from
the census, those arms agree with retail less often and cues are lost ([case
notes](frame-cost-case-notes.md#arms-kept-on-the-table)).

### Effect ticks

The effects cost their ticks as well as their links. Every live move-VM part runs its node tick
`FUN_80021DF4` and every live child of the effect pool `_DAT_8007BD30` its walker step,
including those that link nothing, and the census counts only the link (a spark's one
or two primitives). Priced on its
own, the tick is the action-state table's measured load (`World::battle_frame_tick_cost`:
`EFFECT_PART_COST`, `2` hblanks a part, and the effect walker's own branches,
[below](#the-effect-walkers-price)), added over the census line. The film scores are in the [case
notes](frame-cost-case-notes.md#effect-ticks). Grade `disassembly` for the walks, `capture` for
the prices.

<a id="the-effect-walkers-price"></a>
## Effect walker

An effect-pool child costs retail a fixed amount per branch that the walker takes, and not the
flat `1.6` hblanks of the fitted price, which is a fit to Caruban's flames. The walker
`FUN_801E0080` runs its first pass once per vsync of the frame step while anything is live
(`lbu v1,0x393(v1)` / `sltu` / `bne` at `0x801E06C0..0x801E06CC`), each sweep visiting all `32`
master and `128` child slots, and its second pass builds, projects and links one `POLY_FT4` a live
child with no cull (`0x801E06D8..0x801E09C0`). A retired child keeps stepping: retiring zeroes its
wait and count but the advance loop tests the wait alone, so retail reads on through the
`efect.dat` bytes after the batch, a motion step each, until a delay byte reads non-zero shifted
into the byte-wide wait (`EffectCatalog::anim_overrun`).

Run in `retail-exec` beside the port's pool over `3600` random walks at steps `1..=4`, priced on
PCSX-Redux's clock (two cycles an instruction, one more a load or store, the GTE free, `2172`
cycles an hblank), the walker fits its branches to `1.2` hblanks rms
(`the_walker_costs_its_branches`):

| Branch | Cycles |
|---|---|
| a live sweep | `4243` |
| an active master | `108` |
| a spawn record | `179` |
| a child on its countdown | `157` |
| a frame advance | `166` |
| an overrun advance | `149` |
| a drawn child | `652` |

The port's pool counts the branches each walk takes (`Pool::work`, `WalkWork`), and
`frame_clock::effect_walk_cost` prices a frame's over the census line: the first live sweep is in
the line's base, and a drawn child's link is in the census already.

The walker's price is an opt-in (`WorldToggles::battle_effect_walk_cost`,
`LEGAIA_BATTLE_WALK_COST=1`) and the census keeps the flat price by default, because as a frame
step source it moves the films little ([case
notes](frame-cost-case-notes.md#effect-walker-price)). Grade `disassembly` for the walker's passes
and the overrun, `capture` (an interpreter count on PCSX-Redux's timing) for the prices.

The census counts each ghost primitive once. Weighing the ghosts' flat packets lighter lowers the
arts images ([case notes](frame-cost-case-notes.md#ghost-weight)).

<a id="the-backdrops-own-work"></a>
## Backdrop share

Retail transforms every backdrop primitive before the quad leaves' off-screen reject
(`FUN_80044798`) or the winding test drops it, and the grid walks its cells to cull them, so the
pair costs a near-constant share of the frame that the linked count does not see.

The line is therefore `75` hblanks, `42` more while the backdrop or the grid draws
(`LINKED_BACKDROP_WORK`, `World::battle_backdrop_drawn`), and `.200` a primitive. PROT 0898's
scanline wash keeps the share, because it fills the screen where the backdrop stands and its price
was read over the line with the share in it. The constant is a plateau, not a point: intercepts
from `45` to `87` (the rest to `117`) read alike. Weighing the classes apart (the grid, the stage,
the bodies, the shadows, the effects) fits the costs no better held out by film and reads the
steps worse (`.53` to `.60` on the enemy casts), so the census still counts each linked primitive
once. Grade `disassembly` for the reject path, `capture` for the price.

The frames that show the share, and the film sets, are in the [case
notes](frame-cost-case-notes.md#backdrop-share).

<a id="a-body-breaking-up"></a>
## Shattering bodies

A body that breaks up costs more than a dispatcher draw, because it goes through another renderer.
A body, ghost or effect part whose `+0x7A` is up leaves the dispatcher: `FUN_80048A08` tests the
floor clip's `+0x42` first (`0x80048E9C`), then `+0x7A` (`0x80048EAC`), and hands each object to
the [shatter renderer](../renderer/shatter.md) `FUN_80029888`, which splits and moves every
primitive itself in `FUN_80029DD8`.

The census prices it on what the renderer costs the retail interpreter in a fight
(`derived_cost::BATTLE_SHATTER_CYCLES`: `1100` cycles an object, `1095` a triangle, `2085` a quad,
the loop over a primitive's corners included). `WorldToggles::battle_leaf_shatter`, on by default
(`LEGAIA_BATTLE_LEAF_SHATTER=0` restores the dispatcher's price). Grade `disassembly` for the branch,
`capture` (runner) for the cycles.

An effect node whose mesh is built each frame (draw kind `4`) takes the same branch (`0x8001BD70`),
one object of the builder's quads. The shell of ice in Water Crystals is eight such nodes of `736`
quads in all, `1551184` cycles or `723` hblanks a frame. Counted as dispatcher draws, the whole frame
was priced at about `600`.

Gimard's case is in the [case notes](frame-cost-case-notes.md#gimard-breaking-up).

<a id="the-derived-table"></a>
## Derived table

The derived table gives each unit of a battle frame the cost the retail interpreter counts for it,
where the fitted terms come from films. `retail-exec` counts what each unit of a battle frame
costs retail on PCSX-Redux's clock, off library states played on ([battle frames by
unit](../../tooling/retail-frame-cost.md#battle-frames-by-unit)), and the table it gives
(`legaia_engine_battle_loop::derived_cost`, the opt-in [derived pricing](#the-derived-pricing))
reproduces those states' ring entries to `7` hblanks rms. Beside the fitted terms (derived in
hblanks, interrupts out unless named):

| Term | Fitted | Derived |
|---|---|---|
| `LINKED_WORK_MILLI` | `.200` a link | `.202`: its own pass `.116`, the rejected primitives beside it `.072`, groups and calls `.014` |
| `LINKED_FRAME_BASE` | `75` | `23.8`, `11.3` a body, `3.4` an idle walk, `11.6` a vblank interrupt the work spans |
| `LINKED_BACKDROP_WORK` | `42` | the stage's unlinked primitives, `17..55` over `.200` a link; the grid `-5` |
| `EFFECT_PART_COST` | `2` a part | its tick `.74` (mean), a kind-4 build `3.0` |
| `effect_pool_cost` | `1.6` a child | a draw `.31`, a step `.07` a sweep, `1.8` a retire |
| `FLOOR_CLIP_WALK_MILLI` | `.16` a primitive | `0.21..0.34` a primitive walked, `.127` through the dispatcher |
| `SCANLINE_WASH_WORK` | `60` | not read: no library state stands under the wash |
| `PARTY_GHOST_DRAW_COST` | `90` a ghost | `70` (Gala), `81` (Noa), `97` (Vahn); a monster's `32..75` |

The slope is the dispatcher's own price: a link, its share of the culled and off-screen
primitives, groups and calls come to the fitted `.200`.

The intercept stands in for structure the line does not count. A body costs about `11.3` hblanks
whatever it links (the draw's fixed part, fifteen objects' matrices at `.32`, the keyframe decode
`2.9`, the draw tick, its share of the base), and the five actor-list walks `FUN_8001ADA4` add
`5.3` a frame, so the derived base runs from about `61` on two bodies at one interrupt to `107` on
five at two, where the census holds `75` for every frame. The backdrop share is the stage: Gobu
Gobu's backdrop walks `648` primitives a frame and links `82`, `55` hblanks against the `16` its
links are priced at, while the grid costs `68` fixed and `.18` a visible cell, `89` hblanks
against the `94` its `470` links are priced at. Grade `capture` (an interpreter count on
PCSX-Redux's timing).

<a id="what-a-pool-child-costs-by-kind"></a>
## Cost of a pool child

The walker runs one path for every child, and children differ only by how often they retire. A
draw is `665` cycles, a step is `150` a sweep (the frame step's), and the overrun on the child's
retire is `26` advances (`3895` cycles) on every batch read but one of `34`. Timed visit by visit,
Koru's dust (`koru_pre_blade_breath`) costs `.31` to draw, `.175` to step and `.146` in overruns,
`.63` hblanks a child-frame; Caruban's flames (`battle_rikuroa_caruban_fire_breath_mid_cast`)
`.31`, `.206` and `.201`, `.72`. The films' `.68` against `1.8` a child is not the walker: as
Caruban's flames rise from `3` to `50` its frames also draw three more dispatcher objects (the
breath's meshes, `19.5` hblanks) and the caster's ghosts, and a fit by child count carries them.
Grade `capture`.

The census does not price one unit, a kind-4 node's build (`FUN_80028158`, `6386` cycles and `59`
a segment). Rock Lizard's Earthquake shows the shortfall ([case
notes](frame-cost-case-notes.md#rock-lizards-earthquake)).

<a id="three-terms-on-this-clock-that-the-line-does-not-hold"></a>
## Terms outside the fitted line

Three terms are real costs that the fitted line does not hold:

- `WorldToggles::battle_me_decode_cost` (on by default) prices an art commit's `"ME"` keyframe
  decode (`FUN_8002B28C`): real CPU work, `95` to `122` hblanks on the commit passes of Noa's
  Frost Breath, Gala's Thunder Punch and Vahn's Slash Kick, at `2.27` cycles an instruction with
  its data accesses, which `frame_clock::me_decode_work` charges
  (`ME_DECODE_CYCLES_PER_STEP_MILLI`) on PCSX-Redux's battle timing; a console's and Mednafen's
  run it out of the instruction cache at `1.165` ([the reader
  there](frame-cost-console.md#the-me-reader-on-the-consoles-clock)).
- `battle_effect_walk_cost` (opt-in) prices the walker's branches: real, the in-frame visits read
  the random-walk fit within `5%` (a step `150` against `157` and `166`, an overrun advance `150`
  against `149`, a draw `665` against `652`, a sweep `4446` against `4243`), and the flat price it
  replaces runs about `.9` a child over these for a child that lives.
- `battle_arts_shout_cd` (opt-in) prices a CD read's polls, whose length is the emulator's CD
  timing and no instruction count: the interpreter takes no CD interrupt and cannot read it, so it
  stays the `--cd-trace` recordings' measurement.

`frame_clock::CYCLES_PER_HBLANK` (`2172`) is the video clock's hblank, `1.2%` longer than
PCSX-Redux's `2146.3`. Grade `capture`.

<a id="the-derived-pricing"></a>
## Derived pricing

The derived pricing prices a battle frame from the derived table instead of the fitted line. It is
off by default (`WorldToggles::battle_derived_frame_cost` (`LEGAIA_BATTLE_DERIVED_FRAME_COST=1`,
off by default; the field's own `derived_frame_cost` is on). The census counts the frame by the
table's units as it counts its links (`LinkCount::units`, `World::note_derived_units`), and
`derived_cost::frame_hblanks` prices them on PCSX-Redux's clock (`2146.3` cycles an hblank) with
the interrupts the frame takes: its own `10.3` hblanks and `11.6` a vblank the work spans ([the
interrupt term](../../tooling/retail-frame-cost.md#states-from-inside-a-film)). Where the census
has no count of its own the pricing reads one of two stand-ins:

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

It stays opt-in, because over the four film sets it is not a strict win: the Seru frames come in
(`15` hblanks rms against the line's `35`), the strikes and the enemy films' Done band (`0x51`,
`30` hblanks under) go out, and Kor's Gaza's Astral Slash loses a cue. The table of scores is in
the [case notes](frame-cost-case-notes.md#derived-pricing-against-the-line). The `387` battle
stills read the same under both, every state's image to the last digit: a still prices no frame.

The strikes' and the Done band's shortfall is the census's count, not the table's price. The
counts on Medusa's strike are in the [case
notes](frame-cost-case-notes.md#census-count-on-medusas-strike). The actor render's list walks do
not follow the live parts as a fit across states suggests: on Cort's strike fourteen parts read
`1.9` hblanks on one frame and three read `15` on another, so they stay at their mean.
