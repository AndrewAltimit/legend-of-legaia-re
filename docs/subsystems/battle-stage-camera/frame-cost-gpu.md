# Frame step: the GPU wait and a frame's draw load

Part of [battle stage and camera](../battle-stage-camera.md): the GPU frame-step source, the GPU wait on the census's packets, draw load, keyframe decodes, ghosts and heavy hit frames.

## The engine's GPU frame-step source

`WorldToggles::battle_gpu_cost_step` (off by
default; `LEGAIA_BATTLE_GPU_COST=1` on a native session, `cast-sequence.py --gpu-cost-step`)
pushes `max(cpu, gpu)` into the ring, where `cpu` is the cost the engine pushes anyway (the
PCSX-Redux tables below and the cast arm tables) and `gpu` is the same model priced over the
frame the native window drew last (`legaia_engine_system::gpu_draw_cost`,
`World::note_drawn_table_cost`). The window keeps each upload's CPU streams
(`Renderer::set_keep_cpu_meshes`), projects every textured and untextured draw through its own
view-projection, links a mesh's split quads back as one quad packet, leaves out the faces the
draw's NCLIP word culls and corners on or behind the eye, and adds the screen primitives as
quad packets and the black tile a battle table opens on. The text and sprite overlays are not priced. `LEGAIA_DIAG_GPU_COST=<csv>` logs
the priced frame a tick, whether or not the step reads it.

## The GPU wait on the census's packets

The bodies' share of the table is priced on what
retail's leaves link, not on the host's drawn meshes (`WorldToggles::battle_gpu_census_bodies`,
on by default, `LEGAIA_BATTLE_GPU_CENSUS_BODIES=0` lowers it). The leaves branch on the sign of
`NCLIP` and cull a negative area only (`bltz` at `0x80045634`,
[the dispatch table](../renderer.md#per-prim-dispatch-table-fun_80043390)), so a face whose corners
land on one pixel or one line is linked and the GPU sets it up and walks it. The host's meshes
leave those faces out: on a Mednafen frame of `player_steal_skeleton_pre` retail links `172`
zero-area packets of `1042` on the bodies, and the host's table held `881` body polygons where
the census counts `1028`. The census (`battle_link_census`) already decides every body
primitive by the leaf's own rules at the GTE's integer corners; each one it links is handed to
the table as its packet (the group's shape, its ABE or the body's draw word's, its page, palette
and UVs, `SceneHost::battle_body_packets`), and the host leaves its own body draws out of the
price. The stage, the grid, the effects and the screen primitives stay the host's.

On that recording the frames after Vahn's first shout are the GPU's (the CPU ends at `495`,
`495` and `416` hblanks; the entries read `546`, `520` and `516` over a table Mednafen's rules
put at `511..512`). The host's meshes priced them `492..495`, under the step-`3` rung `0x1FF`;
the census's packets price them `511..516`, and the cast's sound on the engine's own steps
reads `.837` where it read `.724`, its score on the recording's own steps. Its `cast_core`
reads `.904` where it read `.927`, which is still over the same channel on the recording's
steps (`.897`). No other `audio-pcm` row moves, and none of the `57` Mednafen battle stills
changes a pixel. The PCSX-Redux timing waits on no GPU, so its films and the play hosts read none
of it.

Against the table each Mednafen state holds, priced on Mednafen's rules, the engine's frame reads `-3%` to `+12%` in
the module band `0x35` (Zenoir `264` hblanks against `252`, on `793` packets against `764`; Horn `534` against `551`).
In the close-up (`0x33`, `0x34`) it reads `12%` to `66%` over. The excess is geometry retail never links: the stage
and the bodies the engine draws under the white flash (Swordie, `1096` packets against `580`). A light arm that retail's GPU holds just under `0xF1` (Theeder's arms 1 and 2 at
`228`, Gizam's at `218`, Nighto's at `220`) the engine prices at `242` to `246`, one step up.

Measured as films (`scripts/ci/film-sets/`, engine side only, each film plain and with the
source), against the PCSX-Redux recordings the sets pair:

| Set | Films | Plain | With the GPU source |
|---|---:|---:|---:|
| Seru casts | 29 | `.9048` | `.8935` |
| Enemy casts | 106 | `.8913` | `.8910` |
| Monster strikes | 60 | `.9635` | `.9642` |
| Player arts, chains among them (`--physical --hit-trace --strike-deal`) | 17 | `.8623` | `.8699` |

PCSX-Redux draws for free, so a GPU term can only part the engine from those recordings
where the engine's CPU term is right, and it does so in one place: the Seru films' flash
`0x34`, where twenty-five of twenty-nine lose the segment (`.51` against `.998` on Zenoir and on
Ozma) because the close-up's GPU-bound frames hold step `2` into it where retail drops to
`1`. The module arms barely move (`-.002`
pair-weighted): an arm table's step `4` is a CPU reading, and `max` cannot lower it. Against
mednafen's own per-arm steps (`frame-cost-film.py` over the nine `*_summon_mid_cast` states)
the engine's steps agree on `.28` of the vsyncs plain and `.22` with the source. On
[`audio-pcm.py`](../../../scripts/ci/audio-pcm.py)'s cast channel against mednafen's PCM, seven
of nine casts score the same both ways (the channel's seeded step outranks the ring), Theeder
reads `.682` against `.712` and Zenoir `.875` against `.855`. What parts
them is the CPU half: the arms of Freed, Orb, Swordie and Vera that the tables run at `4`
read `230` to `400` hblanks on mednafen (step `1` to `3`), a gap no GPU term can close: it is
PCSX-Redux's [CD stop watch](frame-cost-cd.md#the-cd-stop-watch) on the summon's voice, and the source moves the light arms the wrong way through the overcount. Where the
source helps a PCSX-Redux film it stands in for a CPU term that reads low: three arts films
gain on their strike states `0x1E..0x20` (Tri-Somersault `.770` against `.687`, Lizard
Tail `.944` against `.904`, Sonic Javelin `.842` against `.819`), whose effect frames price up to
`720` to `820` hblanks, at or over `0x2D1`, where retail's CPU-bound frames run step `4`. Neither Ozma's film (`.949` against `.955`, all of it
the flash), Water Crystals' arm passes (`.7651` both ways) nor the four chain films (the same
to the fourth place) move with it. Grade `capture`; the stand-in reading of the arts gain is
inference.

The engine ports the law whole and feeds it a table
(`frame_clock::FrameCostRing`, `measured_frame_cost`, `World::push_frame_cost`, raised
by `WorldToggles::battle_party_cost_step`): the median entry per party size and action
state, over the library's states and three whole fights recorded with
[`autorun_fight_pace.lua`](../../../scripts/pcsx-redux/autorun_fight_pace.lua). A pass under
an arm table pushes the mid-rung of that arm's step, so what a whole-screen arm cost
holds for the sixteen frames after it, as retail's does. The packet bytes the frame
built (`_DAT_1F8003A0` less the buffer's base) explain no more of the cost than the
party's size does (`R^2` `.46` against `.49`, the step read right on `.84` of the
states either way; both together `.69`), and only the hosts hold the draw lists, so
the table stands in for the frame's work. The summon close-up `0x33` and flash `0x34`
have no ring entry in the library and are read off the step instead: every PCSX-Redux
summon film of a lone caster on `party_basic_attack_vs_gobu_gobu` (thirty-nine of them)
drops from step `2` to `1` forty-two vsyncs into `0x33`, and the six full-party films
(`kor`, `tower`) from `3` to `2` forty-nine vsyncs in. Both place the close-up's entry
under `0xF1` for a lone caster and under `0x1FF` for a full party, and its first six
frames `45` hblanks dearer (`measured_frame_cost_at`): costed flat from its first frame,
a lone caster's close-up dropped at thirty, twelve vsyncs of step-`1` frames where
retail still ran step `2`, and the per-pass `rand()` draw ran three ahead of retail's
by the flash (a film seeded on retail's stream at `0x28`, `--rand-at 0x28:0`, holds
draw for draw through `0x34` only with both the opening and
[the pass order](frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left)). The
`map01` lone caster drops at fifty-four, so the opening's length is a fit to one
arena. On the step-`2` table the flash-in's white rise ran
at two vsyncs a step where retail's ran at one, and the `0x34` segment of those films
scored `.47`; on the read-off entries it scores `.95`. It measures one emulated machine: Mednafen
reads a full party's action near `490` hblanks, under the `511` that makes step `3`,
where PCSX-Redux reads `594`, and no real hardware has been measured.

| Whole fight (PCSX-Redux) | Vsyncs | Passes | Vsyncs a pass | Retail mean step | Ring over the table | Fixed at `2` |
|---|---:|---:|---:|---:|---:|---:|
| Vahn alone, `rikuroa2` | 3836 | 1821 | 2.11 | 2.04 | 2.00 | 2.00 |
| Vahn and Noa, `rikuroa2` | 4874 | 1892 | 2.58 | 2.43 | 2.32 | 2.00 |
| Full party, `map02` | 3893 | 1084 | 3.59 | 2.89 | 2.83 | 2.00 |

The gap between the vsyncs a pass and the mean step is frames that ran past their
step, a fifth of a full party's fight: its timers still drain one step, so retail's
fight runs that much longer on the wall than its game clock. Retail's span law over the
engine's costs is on by default ([a frame's span](frame-step.md#a-frames-span)); off, the engine runs its
frames on their step, a loaded frame one vsync past it. Run over retail's own sequence of states,
the ring reads each frame's step right on `.97`, `.63` and `.80` of those passes. The
table was read off these same fights, so that is a fit, and no held-out score. The
Vahn and Noa fight stands on a state reached by a door-tile poke from
`rikuroa_post_genesis_tree`, since the library holds no fight of two.

## A frame's draw load

The table's rows are a state's typical frame, and what lifts
one frame of a state over another is what it draws. The cast-sequence probe logs the
ring's newest entry every vsync (`meta.csv`'s `cost`), and beside `--retail-parts`'
live move-VM parts and `fxpool.csv`'s effect-pool children it reads three loads:

- **Effect parts.** Each live part (tick `FUN_80021DF4` and its sprite or mesh) costs
  about `2` hblanks: each hit's spark burst of some sixteen parts lifts
  `battle_dolk_drake_ghost_strike`'s lone-member frames from `390` to `424`, and the
  cost falls back as the burst's parts retire.
- **Effect-pool children.** Each live child of the effect pool `_DAT_8007BD30` (the 2D
  sprites the effect VM walks and draws: a breath's flames, a burning body's puffs)
  costs about `1.6` on the action-state table. Caruban's Fire Breath on a lone Vahn
  (`rikuroa_caruban_pre_fire_breath`) runs the pool from `0` to `50` children while the
  body and its ghosts stay put, and its frames follow at `1.6` a child (`R^2` `.71`)
  from `503` to `599`. The census line prices the walker instead
  ([the effect walker's price](frame-cost-census.md#the-effect-walkers-price)).
- **After-image ghosts.** The draw tick's walk `FUN_80049348` re-runs the body's whole
  object draw `FUN_80048A08` per ghost (`jal 0x80048A08` at `0x8004950C`, inside the
  loop `0x80049458..0x80049544`), so a ghost costs what the body's mesh does. The same
  breath recording raises Caruban's frames from `348` to `427` and `504` on the two
  frames its ghosts appear, before any part or pool child is live: `78` a ghost on
  `842` triangles, `.092` hblanks a triangle. The strike recordings read `.087` on
  Caruban and `.081` on Frog (`608`); `battle_vell_nighto_49_strike`'s two ghosts read
  `37` and `35` on a `564`-triangle body.

The engine adds all three to the ring's push (`World::battle_frame_load_cost`): the
unfinished parts of every effect scene, the effect pool's live children
(`effect_pool_cost`), and for each ghost `battle_afterimage::plan_ghosts` plans (the
plan both hosts draw) its body's triangles at `.092` (`ghost_draw_cost`; the scene
host reads a monster's count off its archive mesh, `MonsterMesh::triangle_count`). A
party member's ghost costs the objects its seat draws (the model table's drawn set over
the assembled form's triangles, `Actor::battle_object_triangles`, counted at the form's
install), and a body whose count the world does not hold keeps the flat
`GHOST_DRAW_COST` ([a party member's ghosts](#a-party-members-ghosts)). The strike rows
`0x1E..=0x20` of a lone member and a full party are the strike recordings' frames with
no part live (`393` / `389` / `386` and `622` / `596` / `596`); the library's
full-party `700` and `667` held a party strike's load in the base. Nighto's strike is
the case the load decides: two ghosts and a four-hit burst lift a lone Vahn's `0x20`
frames from `392` to `579` in retail, its step goes from `2` to `3` thirty-odd vsyncs
in, and the yaw counter gains `4` a pass from there. On the base rows alone the
engine's ran at `2` throughout and its yaw fell `16` units behind; with the load the
film scores `.728`, against `.729` on retail's own steps (`--retail-steps`).

<a id="a-party-members-ghosts"></a>

## An art's keyframe decode

A party commit of a staged id `>= 0x10` decodes the bank
record's `"ME"` keyframe stream out of the side-band slot (`jal 0x8002B28C` at `0x8004BCC8`
in `FUN_8004AD80`; the art constants reach it through the name label, a starter or the
SpecialStarter by the `sltiu 0x1B` branch to `0x8004BC4C`). The reader and its codec
`FUN_8002A9CC` run `512` instructions a decoded part-frame: run in the retail interpreter
over every `readef.DAT` entry, each sits within `4%` of that (`retail-exec`'s
`the_archive_reader_costs_its_part_frames`), so a `13`-frame Gala art costs about `106`
hblanks at the reader's `2.275` cycles an instruction (two an instruction and one a data access,
the interpreter's clock over every entry, `the_archive_reader_costs_its_cycles`) and a `28`-frame
Vahn art `228`. Entry
by entry the count follows the codec's selector arms: a literal value costs about `75`
instructions, a delta `82` or `95`, a lone nibble `96` or `97`, so the per-part-frame
figure spreads `495` to `520` with each stream's mix, and a fit on the arms
(`me_archive::reader_steps`) reads every compressed entry within `0.1%`
(`the_archive_reader_costs_its_selector_arms`). The port prices a commit on its own
entry's count, and on the law only for a clip that did not come from a compressed entry.
Gala's two chain arts run `520` and `508` an instruction a part-frame, `107` and `105`
hblanks. A
`--cd-trace` recording of Dragon Fangs puts the first art's commit pass inside the reader
for its first `100` hblanks, ahead of the shout's `CdlSetloc`; the SpecialStarter's voice is
dispatched from the banner block before the decode, which is why Frost Breath's seek lands
`35k` cycles into its frame. The census links nothing for it, so the arts films' art-commit
passes read `60..120` hblanks over their census without the term. Port:
`frame_clock::me_decode_work`, added by `World::commit_staged_battle_anim_at_boundary` and
taken by the pass's push, behind `WorldToggles::battle_me_decode_cost`
(`LEGAIA_BATTLE_ME_DECODE`), on by default.

The term is what keeps a Super Art's camera on retail's. Tri-Somersault's first commit
pass (frame `1510` of `battle_jou_party_vahn_tri_somersault_super_open`'s recording) costs
`818` where its neighbours cost `677` to `701`; the port prices it `816` with the term and
`682` without, which runs the pass at step `3` where retail's runs `4`. A step-`3` pass
moves Vahn's root motion three quarters as far, so he stands `4` units short of retail's
pair for the rest of the art. His heading tracks the bearing from his live pair to the
target's body pair, the per-art attack camera's yaw is that heading's negation, and without the term the
short pair drifts the camera `11` to `34` units behind retail's by the second slow
motion and `120` behind through `0x1F` / `0x20`. With the term the camera reads retail's
through the strike states' ends. Over the arts films the mean reads `.9517` against `.9478` without it:
Tri-Somersault `.817` against `.752`, Super Ironhead `.964` against `.900`, Vahn's Chain `.956` against
`.900` (late) and `.971` against `.926` (open). On the one-price census line three films fall
on a knife edge of its base: Gala's Chain (`.93` against `.99`), whose commit pass prices `723`
where retail's reads `717` and tips to step `4`, Dragon Fangs, whose two-ghost frames price
`724` to `734` against retail's `685` to `707`, and Tornado Flame. On the leaves' counts
priced unit by unit ([below](frame-cost-leaves.md#priced-unit-by-unit)) the same frames price `719` and `709`
to `717`, retail's step, and the arts read `.9656`.

Tri-Somersault's other edge is a ghost frame: the first frame outside the arts voice's
polls that draws one ghost costs `692` on retail and `721` on the one-price line, its base
`27` over retail's there because the float rules keep the body primitives retail's closing
shot stops drawing; the leaves' counts price it `707`, step `3`, and the film reads `.939`.
The ghosts themselves are priced right on either: the `--ghost-trace` recordings' one-ghost steps (Tri-Somersault,
Vahn's Chain, Dragon Fangs, the frames where only the ghost count changes) cost `91` to
`129` hblanks, `105` on the mean, against the census's `103` to `110` for a party member's
ghost; pricing a party ghost at a flat `90` lifted Tri-Somersault and Dragon Fangs and cost
Vahn's Chain as much. Grade `disassembly` for the call and the instruction count,
`capture` for the films.

## A party member's ghosts

The Super Arts' slow motion and the chain finishers draw two
ghosts of the acting member. PCSX-Redux recordings of the three Super Arts on a full party
(`battle_jou_party_vahn_tri_somersault_super_open`, `_gala_super_ironhead_super_open`,
`_noa_dragon_fangs_super_open`, `--ghost-trace`) hold five frames that draw exactly one
ghost beside frames that draw none, outside any clip's polls: Vahn's cost `687` and `685`
over `596` to `608`, Gala's `535` and `537` over `442`, Noa's `716` over `620`. A ghost
is `85` to `96` hblanks whichever member draws it, and Gala's body, the lightest of the
three by triangles, costs the most, so the port prices a party ghost flat
(`PARTY_GHOST_DRAW_COST`, `90`) where a monster's follows its mesh. Two of them carry a
full party's `0x1E` frame over `0x2D0` (step `4`) and one leaves it under (step `3`): the
frame that draws the slow motion's first ghost alone costs `692`, and retail's next pass
runs `3`. Priced by the triangles the seat draws (`143` for Vahn) the one-ghost frames
read `4`. Grade `disassembly` for the walk (`FUN_80049348` re-runs `FUN_80048A08` per
ghost), `capture` for the cost.

Not every ghost frame fits one number. Where an art's shot stands close on the member, or
monsters are down, the frame's base falls well under the action-state table's row: Super
Ironhead with one Theeder left alive costs `442` bare and `615` to `647` under both ghosts,
and Sonic Javelin's return frames cost `665` to `714` under both. The census counts what
the shot links, so it holds these frames where the table could not: Super Ironhead's film
runs retail's step on all but `2` of its `223` frames, both within `25` hblanks of an edge
([the party arts' frame cost](../../reference/open-rev-eng-threads.md#the-party-arts-frame-cost)).
Grade `capture`.

<a id="a-voice-line-loads-no-done-band-frame"></a>

## A spent voice line loads no Done-band frame

A clip's polls load every frame of its
read span, and the span is vsyncs. Retail's frames under the polls run six to nine
vsyncs, so a cast's line has run out by the time its action settles: across the film
recordings, `17` of `2144` full-party `0x51` frames read the ring's clamp, and those
sit in a handful of films whose line starts late in the action (both Grude strikes'
settles are loaded throughout, Neo Star Slash's and Astral Slash's in part). The port's default law runs a loaded frame one vsync past its step, the same
line covers more of its passes, and on the enemy casts it reached into the Done band:
the HP-bar settle panned on step `4` where retail's runs `3` or `2`
([the step agreement table](../../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

So the port counts a line's span twice. The first count is its own ticks and loads the
frames as before. The second is the same span on retail's frames
(`AudioState::battle_xa_retail_left`): the read tail added, and each loaded pass taking
the vsyncs retail's frame runs, its work under the polls for a clip the cue funnel or
the arts voice starts and the recordings' median of `6` for a capture-band module's own
line. When the action state reaches `0x50` / `0x51` the load is cut to what the second
count has left (`World::close_pass_frame_cost`): a cast's line is spent and the settle
runs its own cost, a line cued a few passes earlier is not and loads it as retail's does.
The drive word keeps the line's own span, and the span law, whose frames run retail's
length, needs no second count. Cutting every line at the Done band instead moves the
replays behind four strike films (`noaru_gilium_lv2_strike` `.871` against `.989`). Grade
`capture`.

The capture band's finalize `0x71` takes the same cut. It sits between the module's last
arm and the Done band, and a module line that outlives its module loads it as it loads the
settle: over the enemy films' PCSX-Redux recordings `2.5%` of retail's `0x71` vsyncs read the
clamp where the port's, uncut, read it on `48%`. Cut there, the state's step agreement over the enemy
set reads `.49` against `.30` uncut and the Done band's `.79` against `.78`, with no film's image
falling by more than `.002`. Most of what is left is the count itself: retail's frames
under a module line run `4.5` to `9` vsyncs from cast to cast against the median's `6`, so
the second count still has vsyncs left at Koru's four casts (`7.2` to `8` a frame), whose
settles stay loaded through `0x51`. Grade `capture`.

Death Game's last line is the case the second count cannot read, because retail's own recordings
of it disagree. The victim's line (clip `27`, span `90`) opens its read in arm 10 a few frames before
the module ends. On three PCSX-Redux recordings of `battle_jou_puera_v3_death_game_mid_cast` with
the film's arguments (the film's own, a plain one and a `--cd-trace` one) the load ends in the `0x71`
frame: arm 10's last seven frames and `0x71` / `0x50` load, and the `0x51` settle runs its own cost
(`585..687`, step `3`). On the traced one the stop watch sends its `Pause` from the CD interrupt (the
`0x8003D764` completion just ahead of it) `44` vsyncs after the `CdlReadS`. On a fourth, a
`--cd-trace` recording with the same state, arguments and outcome, the `Pause` comes `105` vsyncs
after the `ReadS`, the span's `90` plus the read tail, and the settle loads through `0x51`. The engine reads the full span, as the fourth does, so its settle
loads eight passes at step `4` where the film's runs `3`. The stop watch sends `Pause` only once a
`GetlocL` reply passes the clip's end sector, so on three runs of four the head reached that sector
about `60` vsyncs early; the `--cd-trace` log does not keep the replies that would show why. Until
it does, no rule in the port's frame cost holds both readings. Grade `capture`.

<a id="a-frames-cost-is-its-own-node-ticks"></a>

## A frame's cost is its own node ticks and draw

The frame driver measures a frame from
one `VSync` return to the next (`FUN_800173BC` at the flip), so what a pass's node ticks
change is in that pass's cost: the ring shift that brings a ghost into reach, the parts a
hit spawns. The Tri-Somersault recording draws the first ghost in frames `1549` and
`1550`, the second of them (the first outside the voice line's polls) costs `692`, and
frame `1551` runs step `3`. The port pushes a pass's cost behind its node ticks
(`World::close_pass_frame_cost`, staged by the action SM's step); pushed from the SM, the
draw load is the pass before's and reaches the step a frame late. Over the party arts'
films the mean reads `.9293` with the two changes and the ring id against `.9242` without, on the same
harness seats, and the dealt strike films `.9816` against `.9805` (`retona_king_frog_strike`
`.905` against `.865`). Grade `capture`.

Caruban's Fire Breath is the case the polygon load decides. On a lone Vahn the breath's
`0x2B` frames sit at `504` to `510` with both ghosts up, on the edge of `0x1FF`, and the
first pool children carry them over: retail runs the breath at step `3`. Costed at the flat
`36` a ghost the engine reads `426` and runs it at `2`; costed by the mesh it reads `508`
and the pool's children lift it to `3`, and the film's step agreement with retail reads
`.96` against `.32` on the flat cost (frames `.862` against `.854`). On a full party (`battle_rugi_caruban_2`
and `_3_fire_breath_mid_cast`) the same load takes the breath's frames over `0x2D0` as
the flames peak, retail's step `4`, which the engine reaches on the mesh cost (`.77` against `.47` on the flat one). With
the breath's step the yaw counter gains `4` a pass: the lone Vahn's camera ends the HP-bar
settle `0x51` at yaw `410` against retail's `416` (`338` on the flat cost), so the stage's
horizon mist arc sweeps across the view near the settle's end as retail's does, and the
film's `0x51` segment reads `.74` against `.70`.

A step is not cosmetic. Every tween closes `step / 12` of its gap a pass, so its curve
per vsync differs, and the yaw counter gains `4` a pass at step `3` where step `2`
gains `2`. A full party's films run at `2` stand `4` px of camera from retail, and on
the ring under `.5`.

## A heavy fight's hit frames

A step moves bodies as well as the camera: a reaction
clip's root motion runs `step` times its rate a pass, so a knockback carried on a step-`4`
pass ends further back than on a step-`3` one. `battle_nilboa_neo_grude_strike`'s retail
frames cost `694` to `719` through the strike loop, on the edge of the step-`4` reading,
and two of its hit frames run at `4`; the engine's cost those frames at `659` to `685` and
runs them at `3`. Each hit then leaves Vahn a few units short of retail's (`(-207, -249)`
against `(-212, -268)` after the third swing), the striker's re-face onto his body pair turns
on that, and by the return state `0x20` the striker stands on heading `2620` against retail's
`2602`. Case 7's yaw is `counter - heading`, so the camera sits about `20` units off
retail's for the rest of the action and the backdrop slides some ten pixels across the
frame (film `.879`, `0x1E..0x20` segments `.86` to `.89`), with every clip on retail's cursor
pass for pass.

What the engine under-prices there is the fight, not a per-frame load. Over the 54
full-party strike recordings, each film's strike frames (`0x1E..0x20`, ring entries under
the clamp) sit a steady offset over the table: `+25` on average, `-85` to `+85` from film to
film, and within one film the three states' offsets part by `13` at the median. Neo
Grude's is `+71`, and its frames hold near `700` whether `7` or `44` effect parts are live,
so no part, ghost or pool term reaches it. The offset is not the formation's polygons: the
alive monsters' triangle sum (the engine's `battle body` log) explains none of it (slope
`.02` hblanks a triangle, `r` `.16`, held out no better than a flat offset). Within a film the
cost follows what the frame links: on `rugi2`'s Fire Breath (`--gpu-cost`) the breath's
`0x2B` frames hold `700..712` at `2250` linked polygons, and the frame that crosses `0x2D0`
(vsync `71`, exactly `720`, then `759`, `807`) is the one whose polygons rise to `2518` and
`3622`; a pass early is where the engine's own load crosses. A per-fight term would need the
stage and framing's linked polygons, which only the hosts hold. Grade `capture`.

What a ghost costs inside a full party's frame stays open. Over 61 recorded monster
strikes (the `battle_*_strike` states' cast-sequence recordings, retail's step every vsync) the mesh
cost reads the engine's step agreement `.951` against `.916` on the flat cost (Frog on `map01` `.84` against
`.20`, King Frog `.81` against `.47`, Caruban `.96` against `.35`), and two full-party strikes fall:
`battle_tunnelb_gel_frog_strike` to `.74` against `1.0` and `battle_chitei2_kemaro_lv2_strike`
to `.93` against `1.0`. Recorded with `--retail-parts`, their frames read two ghosts and a
burst at about `+45` over the frames before the ghosts (`605` to `650` on Gel Frog, a
burst of fourteen parts already `28` of that), where the mesh says `112` for the ghosts
alone, so the engine's frames pass `0x2D0` and run `4` where retail's stay at `3`. Their
HP-bar settle `0x51` also reads `520` to `540` against the table's `595`: those stages
cost less than the fights the full-party rows came from.

Recorded with the ghosts counted (`--ghost-trace`, a row per `jal 0x80048A08` at
`0x8004950C`), every ghosting frame of the 61 strike states draws two, and what the pair
adds depends on the party. On a lone member it is the mesh's: Caruban's strike frames with
no part live read `364` without ghosts and `504` with, `70` a ghost. Seven full-party films
have a ghosting monster. Two sit on the `0x2BC` clamp with or without (King Frog, Mush Mush).
The other five read the pair at `626` to `660`, against `582` to `657` on the same film's
strike frames without ghosts:

| Film (full party) | Strike frames, no ghost | Two ghosts | HP-bar settle `0x51` |
|---|---:|---:|---:|
| `battle_tunnelb_gel_frog_strike` | `608` | `626` | `530` |
| `battle_chitei2_kemaro_lv2_strike` | `621` | `647` | `539` |
| `battle_nilboa_lava_face_strike` | `634` | `660` | `607` |
| `battle_taiku_terror_face_strike` | `606` | `630` | `492` |
| `battle_korb2_kemaro_strike` | `657` | `632` | `544` |

So the pair lifts a full party's frame by about `25`, a quarter of the mesh cost, and on one
film the ghosting frames are the cheaper. The walk draws both ghosts whole either way; the
ghosts start with the swing, whose frames differ from the walk-in's in everything else the
frame draws, so the difference of the two medians is not the ghosts' cost alone. Gel Frog
shows it frame by frame: the pair's first four frames read `649` to `665` over a `608` base,
`+45`, and ten frames later, with the same two ghosts up, the frames read `578` to `591`. The
base moved `70` under them. No count the `World` holds reads that move (the formation term
above fails the same way), so the table keeps the mesh cost, and these films stay the ones
it prices a step high.

## The table held out against the films

The monster strike and cast films
([cast-sequence oracle](../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack))
log retail's step every vsync. The ring over the table, run over each film's own
sequence of action states and pass boundaries, reads retail's step on `.91` of the
held-out strike vsyncs (half the films, split by name). The best single step per film
reads `.918`, so a model that only names a step per fight could gain less than one
vsync in a hundred. What is left moves inside one action state at one load:
- a full party's strike that drops to `2` sixteen passes into the HP-bar settle `0x51`;
- a lone member's strike on four Killer Bees that climbs to `3` on the hit;
- the heaviest formations' `0x1F` / `0x20` frames, which pass `0x2D0` frame by frame
  and run step `4`.

A formation term fails held out. The alive monsters' TMD face count explains more of a
strike capture's newest ring entries than party size alone (`R^2` `.86` against `.76`),
yet a slope fit on one half of the films is `0` and on the other `0.08` hblanks a
face, which costs the first half a point of agreement, so the table carries no
formation term. The
measured cost also moves with the framing, which no `World`-side count reads.

## The capture band against the films

An enemy cast's module runs in `0x70`, and the
enemy cast films log retail's step and `ctx[+0x279]` every vsync. Read against them, the
harvest-state table named five of the eighteen casts; every other arm ran the ordinary
step (`2` under a replay's pin, `3` for a full party in play) where retail runs `4` on
`.62` of those vsyncs and `3` on `.22`. A row per recorded cast (the step each arm
spends the most vsyncs on), with `4` for every arm past the setup of a cast no recording
names, fit on half the films reads the other half's step
right on `.71` and `.91` of band vsyncs, against `.40` and `.48` for the table without the rows. Steal
is the light one: its dash and item flash run `3`. A recorded cast's gaps are arms too
short to read and keep the ordinary step. The port carries the rows but not the `4`
for unrecorded casts: a still whose gate counts passes lands on another pass at `4`
(`gaza2_card_neo_star_slash_mid_cast` `.739` at `4` against `.999`), so an unrecorded cast keeps the
ordinary step until a film of it reads its arms.

Feeding each arm's step through the ring as a cost instead of installing it, so a cheap
arm after a dear one reads `3` until the ring empties, scores the same within a
thousandth on both the enemy films and the Seru films; the installed step stays. The
Seru table, one fight's reading, holds across fights: over 44 Seru films on
three stages it reads retail's step on `.90` of band vsyncs, and a refit from half of them
gains nothing on the other half.

Run over all 36 films the rows read the step right on `.74` against `.40` without them and leave
the mean `within` level (`.821` against `.820`). Three casts score lower on the rows'
steps: Glare's arm 1 (`.783` against `.815`), Power Charge's arm 1 and Hyper Crush. Run on
retail's own steps (`--retail-steps`) they score as the table does (`.787`, `.957`,
`.665`), so the step is retail's and those bodies are what fall short.

Death Game is held at the ordinary step. Retail runs its dice arms at `1` and `3`, but on
those steps the port's arms 3 and 5 score `.79` and `.78` against `.94` and `.99` on the ordinary step, so its
bodies still count per pass something retail counts per vsync.

The boss casts filmed off their harvest states (Cort's Guilty Cross, Mystic Shield and
Mystic Circle, Zeto's Call Wave, Koru's Blade Breath, Thunder Needle, Gigaton Press and
Ultra Charge) carry rows read the same way. Their whole-screen arms run `4` where the
port's ordinary step is `2` for Koru's lone Vahn and `3` for a full party, and the
cost those arms leave in the ring also carries into the Done band: Koru's `0x51`
tails gain most of the lift. Two arms keep the ordinary step because their reading
loses to it: Guilty Cross's arm 5, which retail splits between `2` and `3`, and Thunder
Needle's hit, mostly `3` in retail but run straight after arm 3's `4`.
