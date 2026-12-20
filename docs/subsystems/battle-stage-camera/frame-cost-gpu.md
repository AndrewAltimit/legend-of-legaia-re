# Frame step: the GPU wait and a frame's draw load

Part of [battle stage and camera](../battle-stage-camera.md): the GPU half of a frame's cost, the
action-state table, and the loads that effects, keyframe decodes and ghosts add.

<a id="the-engines-gpu-frame-step-source"></a>
## GPU frame-step source

An opt-in source counts the GPU's drawing time as well as the CPU's.
`WorldToggles::battle_gpu_cost_step` (off by default; `LEGAIA_BATTLE_GPU_COST=1` on a native
session, `cast-sequence.py --gpu-cost-step`) pushes `max(cpu, gpu)` into the ring, where `cpu` is
the cost the engine pushes anyway (the PCSX-Redux tables below and the cast arm tables) and `gpu`
is the same model priced over the frame the native window drew last
(`legaia_engine_system::gpu_draw_cost`, `World::note_drawn_table_cost`). The window keeps each
upload's CPU streams (`Renderer::set_keep_cpu_meshes`), projects every textured and untextured
draw through its own view-projection, links a mesh's split quads back as one quad packet, leaves
out the faces the draw's NCLIP word culls and corners on or behind the eye, and adds the screen
primitives as quad packets and the black tile a battle table opens on. The text and sprite
overlays are not priced. `LEGAIA_DIAG_GPU_COST=<csv>` logs the priced frame a tick, whether or not
the step reads it.

<a id="the-gpu-wait-on-the-censuss-packets"></a>
## GPU wait on the census's packets

On Mednafen's timing the bodies' share of the table is priced on what retail's leaves link and not
on the host's drawn meshes (`WorldToggles::battle_gpu_census_bodies`, on by default,
`LEGAIA_BATTLE_GPU_CENSUS_BODIES=0` lowers it). The leaves branch on the sign of `NCLIP` and cull
a negative area only (`bltz` at `0x80045634`, [the dispatch
table](../renderer.md#per-prim-dispatch-table-fun_80043390)), so a face whose corners land on one
pixel or one line is linked and the GPU sets it up and walks it. The host's meshes leave those
faces out. A ghost runs the same leaves, so its packets come off the census too. The census (`battle_link_census`) already decides every body primitive by the leaf's
own rules at the GTE's integer corners; each one it links is handed to the table as its packet
(the group's shape, its ABE or the body's draw word's, its page, palette and UVs,
`SceneHost::battle_body_packets`), and the host leaves its own body draws out of the price. The
stage, the grid, the effects and the screen primitives stay the host's.

The stage's leaves drop a face past one edge of the display (`FUN_80044798`) before it is linked, and
the price takes the host's stage mesh through the same test (`gpu_draw_cost::add_tested_mesh_draw`).
Without it some seventy off-screen faces still paid their setup, and the wait stood `16` hblanks
over Mednafen's on `party_battle_noa_string_pre`. With both corrections the polygon counts of
`player_steal_skeleton_pre` agree to about one in a hundred.

A battle table is priced in the order the GPU walks it: the farthest bucket first, and the last linked
first inside one (`gpu_draw_cost::TableCost::ordered`). A packet's bucket is its leaf's `OTZ` over four;
a ghost links twenty buckets deeper and the ground grid in the last word. The order decides how often
Mednafen's GPU reloads its palette and texture caches. Ten of retail's own tables, off a Mednafen film
of `party_battle_vahn_string_pre`, cost `2.3` to `3.8` hblanks more in table order than the same packets
sorted by address, which is the order they were linked in, with about three times the palette loads.
Priced so, the wait on `player_steal_skeleton_pre` stands `0.8` hblanks over Mednafen's at the median
over `95` passes, where link order stood `2.6` under, and the passes that hold its step `3` clear the
rung.
DuckStation's model has no cache and does not read the order. The effects and the ground shadows are
bucketed at their own corners, without the offsets some of them link at. Grade `capture`.

The PCSX-Redux timing waits on no GPU, so its films and the play hosts read none of it. The
recordings behind the rule are in the [case notes](frame-cost-case-notes.md#zero-area-packets).

### Limits of the GPU source

The source stays off, because PCSX-Redux draws for free. A GPU term can only part the engine from
those recordings where the engine's CPU term is right, and Mednafen's arms part from the port's on
the CPU half, which no GPU term can close. The film scores are in the [case
notes](frame-cost-case-notes.md#gpu-source-on-the-film-sets).

### Action-state table

Without the census, a battle frame is priced from a table of medians. The engine feeds the ring
law a table (`frame_clock::FrameCostRing`, `measured_frame_cost`, `World::push_frame_cost`, raised
by `WorldToggles::battle_party_cost_step`): the median entry per party size and action state, over
the library's states and three whole fights recorded with
[`autorun_fight_pace.lua`](../../../scripts/pcsx-redux/autorun_fight_pace.lua). A pass under an
arm table pushes the mid-rung of that arm's step, so what a whole-screen arm cost holds for the
sixteen frames after it, as retail's does. The packet bytes the frame built (`_DAT_1F8003A0` less
the buffer's base) explain no more of the cost than the party's size does (`R^2` `.46` against
`.49`, the step read right on `.84` of the states either way; both together `.69`), and only the
hosts hold the draw lists, so the table stands in for the frame's work.

The summon close-up `0x33` and flash `0x34` have no ring entry in the library and are read off the
step instead. Both place the close-up's entry under `0xF1` for a lone caster and under `0x1FF` for
a full party, and its first six frames `45` hblanks more expensive (`measured_frame_cost_at`). The
recordings behind those entries are in the [case
notes](frame-cost-case-notes.md#close-up-and-flash-entries).

It measures one emulated machine: Mednafen reads a full party's action near `490` hblanks, under
the `511` that makes step `3`, where PCSX-Redux reads `594`, and no real hardware has been
measured.

Three whole fights compare the ring over the table with retail's steps ([case
notes](frame-cost-case-notes.md#whole-fights)).

<a id="a-frames-draw-load"></a>
## Draw load

Within one action state, a frame costs more when it draws more. The cast-sequence probe logs the
ring's newest entry every vsync (`meta.csv`'s `cost`), and beside `--retail-parts`' live move-VM
parts and `fxpool.csv`'s effect-pool children it reads three loads:

- **Effect parts.** Each live part (tick `FUN_80021DF4` and its sprite or mesh) costs
  about `2` hblanks: each hit's spark burst of some sixteen parts lifts
  `battle_dolk_drake_ghost_strike`'s lone-member frames from `390` to `424`, and the
  cost falls back as the burst's parts retire.
- **Effect-pool children.** Each live child of the effect pool `_DAT_8007BD30` (the 2D sprites the
  effect VM walks and draws: a breath's flames, a burning body's puffs) costs about `1.6` on the
  action-state table. The census line prices the walker instead ([the effect walker](frame-cost-census.md#the-effect-walkers-price)).
- **After-image ghosts.** The draw tick's walk `FUN_80049348` re-runs the body's whole object draw
  `FUN_80048A08` per ghost (`jal 0x80048A08` at `0x8004950C`, inside the loop
  `0x80049458..0x80049544`), so a ghost costs what the body's mesh does.

The recordings behind the three prices are in the [case
notes](frame-cost-case-notes.md#draw-load-recordings).

The engine adds all three to the ring's push (`World::battle_frame_load_cost`): the unfinished
parts of every effect scene, the effect pool's live children (`effect_pool_cost`), and for each
ghost `battle_afterimage::plan_ghosts` plans (the plan both hosts draw) its body's triangles at
`.092` (`ghost_draw_cost`; the scene host reads a monster's count off its archive mesh,
`MonsterMesh::triangle_count`). A party member's ghost costs the flat `PARTY_GHOST_DRAW_COST` ([a
party member's ghosts](#ghosts-of-a-party-member)) when the world holds its seat's count (the
model table's drawn set over the assembled form's triangles, `Actor::battle_object_triangles`,
counted at the form's install), and a body whose count the world does not hold keeps the flat
`GHOST_DRAW_COST`. The strike rows `0x1E..=0x20` of a lone member and a full party are the strike
recordings' frames with no part live (`393` / `389` / `386` and `622` / `596` / `596`); the
library's full-party `700` and `667` held a party strike's load in the base.

<a id="an-arts-keyframe-decode"></a>
## Keyframe decode of an art

When a party member starts an art, the game decodes the art's keyframes on that pass, which costs
`100` to `230` hblanks. A party commit of a staged id `>= 0x10` decodes the bank record's `"ME"`
keyframe stream out of the side-band slot (`jal 0x8002B28C` at `0x8004BCC8` in `FUN_8004AD80`; the
art constants reach it through the name label, a starter or the SpecialStarter by the `sltiu 0x1B`
branch to `0x8004BC4C`).

The reader and its codec `FUN_8002A9CC` run `512` instructions a decoded part-frame, so a
`13`-frame Gala art costs about `106` hblanks at the reader's `2.275` cycles an instruction (two
an instruction and one a data access, the interpreter's clock over every entry,
`the_archive_reader_costs_its_cycles`) and a `28`-frame Vahn art `228`. Entry by entry the count
follows the codec's selector arms: a literal value costs about `75` instructions, a delta `82` or
`95`, a lone nibble `96` or `97`, so the per-part-frame figure spreads `495` to `520` with each
stream's mix, and a fit on the arms (`me_archive::reader_steps`) reads every compressed entry
within `0.1%` (`the_archive_reader_costs_its_selector_arms`). The port prices a commit on its own
entry's count, and on the law only for a clip that did not come from a compressed entry.

Port: `frame_clock::me_decode_work`, added by `World::commit_staged_battle_anim_at_boundary` and
taken by the pass's push, behind `WorldToggles::battle_me_decode_cost`
(`LEGAIA_BATTLE_ME_DECODE`), on by default.

The term keeps a Super Art's camera on retail's, because a pass priced a step short moves the body
less ([Tri-Somersault](frame-cost-case-notes.md#keyframe-decode-on-the-arts-films)). Grade
`disassembly` for the call and the instruction count, `capture` for the films.

<a id="a-party-members-ghosts"></a>
## Ghosts of a party member

A party member's ghost costs a flat `90` hblanks in the port (`PARTY_GHOST_DRAW_COST`), where a
monster's follows its mesh. The Super Arts' slow motion and the chain finishers draw two ghosts of
the acting member. A ghost is `85` to `96` hblanks whichever member draws it, and Gala's body, the
lightest of the three by triangles, costs the most, so triangles do not price it. Grade
`disassembly` for the walk (`FUN_80049348` re-runs `FUN_80048A08` per ghost), `capture` for the
cost. The recordings are in the [case notes](frame-cost-case-notes.md#party-ghost-recordings).

Not every ghost frame fits one number. Where an art's shot stands close on the member, or monsters
are down, the frame's base falls well under the action-state table's row
([examples](frame-cost-case-notes.md#party-ghost-recordings)). The census counts what the shot
links, so it holds these frames where the table could not. Grade `capture`.

<a id="a-voice-line-loads-no-done-band-frame"></a>

<a id="a-spent-voice-line-loads-no-done-band-frame"></a>
## Spent voice lines in the Done band

A cast's voice line must not slow the Done band once the line is spent. A clip's polls load every
frame of its read span, and the span is vsyncs. Retail's frames under the polls run six to nine
vsyncs, so a cast's line has run out by the time its action settles. The port's default law runs a
loaded frame one vsync past its step, the same line covers more of its passes, and uncut it
reached into the Done band.

The port therefore counts a line's span twice. The first count is its own ticks and loads the
frames as before. The second is the same span on retail's frames
(`AudioState::battle_xa_retail_left`): the read tail added, and each loaded pass taking the vsyncs
retail's frame runs, its work under the polls for a clip the cue funnel or the arts voice starts
and the recordings' median of `6` for a capture-band module's own line. When the action state
reaches `0x50` / `0x51` the load is cut to what the second count has left
(`World::close_pass_frame_cost`): a cast's line is spent and the settle runs its own cost, a line
cued a few passes earlier is not and loads it as retail's does. The drive word keeps the line's
own span, and the span law, whose frames run retail's length, needs no second count.

The capture band's finalize `0x71` takes the same cut. It sits between the module's last arm and
the Done band, and a module line that outlives its module loads it as it loads the settle. The
recordings and scores for both cuts are in the [case
notes](frame-cost-case-notes.md#cut-of-a-spent-line).

<a id="a-frames-cost-is-its-own-node-ticks"></a>

<a id="a-frames-cost-is-its-own-node-ticks-and-draw"></a>
## What a pass's cost includes

A frame's cost includes its own node ticks and its own draw. The frame driver measures a frame
from one `VSync` return to the next (`FUN_800173BC` at the flip), so what a pass's node ticks
change is in that pass's cost: the ring shift that brings a ghost into reach, the parts a hit
spawns. The port pushes a pass's cost behind its node ticks (`World::close_pass_frame_cost`,
staged by the action SM's step); pushed from the SM, the draw load is the pass before's and
reaches the step a frame late. Grade `capture`. Examples are in the [case
notes](frame-cost-case-notes.md#cost-of-the-pass-itself).

The step changes what the player sees. Every tween closes `step / 12` of its gap a pass, so its
curve per vsync differs, and the yaw counter gains `4` a pass at step `3` where step `2` gains
`2`. A full party's films run at `2` stand `4` px of camera from retail, and on the ring under
`.5`.

<a id="a-heavy-fights-hit-frames"></a>
## Hit frames of heavy fights

A step moves bodies as well as the camera: a reaction clip's root motion runs `step` times its
rate a pass, so a knockback carried on a step-`4` pass ends further back than on a step-`3` one. A
strike whose frames sit on the edge of step `4` therefore ends with its bodies a few units off
retail's when the port prices them a step low ([Neo
Grude](frame-cost-case-notes.md#neo-grudes-strike)).

The table under-prices some fights as a whole, not single frames. Over the 54 full-party strike
recordings, each film's strike frames (`0x1E..0x20`, ring entries under the clamp) sit a steady
offset over the table: `+25` on average, `-85` to `+85` from film to film, and within one film the
three states' offsets part by `13` at the median. The offset is not the formation's polygons: the
alive monsters' triangle sum (the engine's `battle body` log) explains none of it (slope `.02`
hblanks a triangle, `r` `.16`, held out no better than a flat offset). A per-fight term would need
the stage and framing's linked polygons, which only the hosts hold. Grade `capture`.

### Ghosts in a full party's frame

What a monster's ghosts cost inside a full party's frame stays open. On five films the pair lifts
a full party's frame by about `25`, a quarter of the mesh cost, and on one film the ghosting
frames are the cheaper, and no count the `World` holds reads what else moves, so the table keeps
the mesh cost. The recordings are in the [case
notes](frame-cost-case-notes.md#monster-ghosts-with-a-full-party).

<a id="the-table-held-out-against-the-films"></a>
## Table on held-out films

The monster strike and cast films ([cast-sequence
oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)) log retail's step every
vsync. The ring over the table, run over each film's own sequence of action states and pass
boundaries, reads retail's step on `.91` of the held-out strike vsyncs (half the films, split by
name). The best single step per film reads `.918`, so a model that only names a step per fight
could gain less than one vsync in a hundred. What is left moves inside one action state at one
load:
- a full party's strike that drops to `2` sixteen passes into the HP-bar settle `0x51`;
- a lone member's strike on four Killer Bees that climbs to `3` on the hit;
- the heaviest formations' `0x1F` / `0x20` frames, which pass `0x2D0` frame by frame
  and run step `4`.

A formation term fails when held out. The alive monsters' TMD face count explains more of a strike
capture's newest ring entries than party size alone (`R^2` `.86` against `.76`), yet a slope fit
on one half of the films is `0` and on the other `0.08` hblanks a face, which costs the first half
a point of agreement, so the table carries no formation term. The measured cost also moves with
the framing, which no `World`-side count reads.

<a id="the-capture-band-against-the-films"></a>
## Capture band on the films

The capture band's arms run at steps read off recordings, one row a recorded cast. An enemy cast's
module runs in `0x70`, and the enemy cast films log retail's step and `ctx[+0x279]` every vsync.
The fit is in the [case notes](frame-cost-case-notes.md#capture-band-rows). An unrecorded cast
keeps the ordinary step until a film of it reads its arms, because a still whose gate counts
passes lands on another pass at `4`.

Feeding each arm's step through the ring as a cost instead of installing it, so a cheap arm after
an expensive one reads `3` until the ring empties, scores the same within a thousandth on both the enemy
films and the Seru films; the installed step stays. The Seru table, one fight's reading, holds
across fights: over 44 Seru films on three stages it reads retail's step on `.90` of band vsyncs,
and a refit from half of them gains nothing on the other half.

The scores with the rows, and the arms that keep the ordinary step because their reading loses to
it, are in the [case notes](frame-cost-case-notes.md#capture-band-rows).
