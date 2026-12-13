# Frame step: the HUD, weapon trails and the derived price's errors

Part of [battle stage and camera](../battle-stage-camera.md): the HUD a frame shows, the list walk, weapon trails, a line's offset, the knife edge and where the derived price errs.

## The HUD a frame shows

The battle template's tick `FUN_8004DA00` ends in the retained widget
walk: it calls `FUN_8004CE2C` (`jal` at `0x8004DC4C`), which calls `FUN_80031D00` (`jal` at
`0x8004D9BC`), which links a packet a plate, label and glyph of every HUD surface up. No census unit carries it, so the leaves' intercept
holds one level of it for every frame, and it is not one level. The retail interpreter
(`retail-exec battle-cost --mode reached`, two frames of each of the `195` film states) reads
`FUN_80031D00` at `0` to `171` linked packets a frame, `277` cycles a packet (rms `.5` hblanks;
the term prices it at the menu states' `266`, `TEMPLATE_TICK_PACKET_CYCLES`): an arts frame (the acting and target plaques)
`31`, a monster's strike or a single-target cast (the plaque, the readout bar, the move name) `70`
to `95`, a party-wide cast with the roster panels up `155` to `169`, a Done band with nothing up
`20`. That is `9` hblanks of template tick on a single-target cast's `0x2B` frames and `21` on a
party-wide one's. The battle HUD's own predicates name the surfaces on the same frames
(`battle_panels_visible`, `battle_readout_bar_slot`, the plaques, `battle_move_name`,
`battle_message_bar`), and on the `28` physical film states whose first frame the engine and the
interpreter share, a packet a glyph with each surface's plate fitted (`13` empty, `2` a plaque,
`49` the readout bar at thirteen digits and `2` a digit either side of it, `42` a roster panel) reads the linked count within `3.4` packets rms.

The leaves can price it over the HUD their intercept holds (`frame_clock::hud_template_work`,
`HudSurfaces` from `legaia_engine_battle_hud::battle_hud_surfaces` at the scene host's census;
`WorldToggles::battle_leaf_hud`, an opt-in, `LEGAIA_BATTLE_LEAF_HUD=1`). That
level is the one fitted constant, `LEAF_HUD_PACKETS` (`92`). On the `--retail-steps` films of the
enemy, arts and strike sets, each film's offset is its median residual over its unloaded
census-priced `0x28..0x2E`, Done-band and strike frames; fitted on half the films (`96` packets
there) and scored on the other half, the offsets read:

| Set | Films held out | Offset rms before / after | Mean before / after |
|---|---:|---|---|
| Enemy casts | `35` | `8.8` / `7.2` | `+1.1` / `-0.6` |
| Party arts | `7` | `9.4` / `3.2` | `-8.9` / `-0.8` |
| Monster strikes | `31` | `6.4` / `5.2` | `-3.5` / `-0.7` |

The arts films' standing over-price (`+6.6` hblanks on their unloaded frames, [above](frame-cost-leaves.md#retails-per-unit-cycles-against-the-fitted-leaves))
is this term: their frames show two plaques where the intercept holds a strike's HUD. Across the
enemy films the residual follows the packets at `.09` hblanks a packet against the `.12` the
interpreter counts. Grade `disassembly` for the walk, `capture` (runner) for the packets,
`capture` (films) for the level.

## The list walk over the parts

Priced for its HUD, an arts film's frames part by what is
live: on `--retail-steps` they read `+.59` hblanks under retail a live move-VM part (each film's
own frames, the film's level taken out), so Noa's Chain's `0x1F` passes with thirteen parts read
`+10` and its `0x20` passes with none `-12`, and Heaven's Drop's `0x1E` passes with eighteen
`+19`. The damage numerals drawn on those frames are not it: the retail interpreter reads the
per-hit renderer `FUN_801DF6B8` at `474` cycles plus about `470` a digit and the multi readout
`FUN_801E805C` at `111`, under `1.5` hblanks a frame. The actor render's list walk `FUN_8001ADA4`
is: it visits every node of the five actor lists each frame, and over the library's `2754` battle
frames it reads `4777` cycles and `1764` a live part (correlation `.74`; `2298` on the arts
states, `2356` on the strikes'), `.82` hblanks a part that no census unit carries. The leaves'
fitted tick weight holds part of it, and `.3` hblanks a part over it
(`frame_clock::leaf_part_walk_work`, `WorldToggles::battle_leaf_part_walk`, an opt-in,
`LEGAIA_BATTLE_LEAF_PART_WALK=1`) lands the arts films' strike frames: held out by film,
the arts' frame rms reads `7.9` hblanks against `8.2` without it; the strikes' reads `9.6` against `9.4` and their
offset `6.2` against `5.3`, the walk's `.3` being an arts fit. Grade `capture` (runner) for the walk's
cycles, `capture` (films) for the share.

On the four film sets, one build each way (both terms off against both on; image mean, films up /
down by `.005` or more, the worst fall; the cue channel is the same on every film):

| Set | Films | Off | On | Up / down | Worst fall |
|---|---:|---:|---:|---|---|
| Enemy casts | `110` | `.9757` | `.9770` | `7` / `1` | Moldy Breath `-.0065` |
| Party arts | `22` | `.9699` | `.9750` | `5` / `0` | Tri-Somersault `-.0005` |
| Monster strikes | `65` | `.9910` | `.9909` | `1` / `1` | Killer Wolf `-.0116` |
| Seru casts | `29` | `.9895` | `.9895` | `0` / `0` | none |

The party-wide casts' frames and Done bands come up to retail's cost: Zeto's Poisonous Bubbles
(`garmel_zeto_pre_poisonous_bubbles__28`) reads `.980` with the terms against `.908` without, Kemaro's Lava Breath `.997` against
`.977`, Orb's Grand Beam `.990` against `.971`, Rogue's Element Change `.965` against `.946`; the arts come
down to it, Gala's Flying Knee `.988` against `.951` (`.970` against `.950` and `.994` against `.976` on Rogue's
bridge) and Noa's Dragon Fangs `.916` against `.899`, while Heaven's Drop and Noa's Chain, which the HUD
term alone takes to `.886` and `.968`, keep `.950` and `.997` with the list walk beside it. The
plain films' step agrees with retail's on `.985` of the arts frames against `.979`. The
single-target casts the terms barely move (a readout bar is a strike's HUD) keep their offsets:
Zenoir's Fire Claw (`.921`), Nighto's Eye Beam (`.915`) and Nova's Scythe Wind (`.919`) read the
same, Fire Claw's `0x2B` frames still `14` to `18` hblanks over retail.

Both terms stay opt-in: the strikes' mean does not rise and Killer Wolf's strike
(`doman_killer_wolf_strike`, `.982` against `.994`) falls past `.01`.

With the grid's walk and the shout's window priced
([the backdrop share](frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk), [an arts shout's window](frame-cost-cd.md#an-arts-shouts-window))
the trade keeps its shape on another recording of the sets. The arts read `.9878` against
`.9835`, nine films up and none down (Flying Knee `.992` against `.957`, Thunder Punch `.992`
against `.979`, the Ropeway Flying Knees `.986` and `.994` against `.966` and `.976`), and a plain
run's step agrees with retail's on `.985` of their frames against `.980`. Fourteen of the enemy
casts read `.9826` against `.9808` (Element Change `+.019`, Multi Cutter `+.008`, the worst fall
Shadow Break's `-.0014`). The `65` strikes read `.9923` against `.9929` with none up: Frog's
strike (`map01_frog_strike`) falls `.022` under the HUD term and Neo Grude's `.012` under the
list walk, and Killer Wolf's reads `.996` either way. Frog's is the rung itself: retail's return
frames cost `509`, `513` and `531` across `0x1FF`, and the leaves price them `508..511` with or
without the term. Grade `capture`.

The ring builds and a weapon trail's sweep are priced by default
([the ring builds](frame-cost-cd.md#the-ring-builds), [a weapon trail's sweep](#a-weapon-trails-sweep)). All
four terms on against all four off, on a third recording of the sets, one build both ways:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9912` | `.979` / `.988` | nine up, none down |
| Monster strikes | `65` | `.9956` | `.9949` | `.988` / `.988` | three down |
| Enemy casts | `28` | `.9808` | `.9817` | `.951` / `.970` | two up, none down |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `55` to `33` of `2710` (Flying Knee `.997`
against `.962`, Frost Breath `.999` against `.982`, the Ropeway Flying Knees `.986` and
`.998` against `.966` and `.980`, Thunder Punch `.996` against `.982`); Element Change reads
`.990` against `.971` and Multi Cutter `.995` against `.986`; over every band of the three
sets the game-clock step agreement reads `.975` against `.963`, the capture band `.975`
against `.949`. The three strikes are Frog's (`-.022`), Neo Grude's (`-.012`) and Caruban's
(`-.006`), none of which the builds and the sweep move on their own, so the HUD and the
list walk stay opt-in. Neither fall is a term priced wrong. Frog's strike sits on the `0x1FF` rung
([the second blank's gap](frame-cost-leaves.md#the-second-blanks-gap)): with the terms its passes off retail's
step are `2` of `99` against `4`, and on the recording's own steps the film reads `.998`;
what falls is two pairs of its return state, either side of a pass the plain run reaches
one game tick from retail's. Neo Grude's frames price `10` to `20` hblanks over retail's
before either term ([what the fitted prices trade](frame-cost-leaves.md#what-the-fitted-prices-trade)), and the
list walk adds four over their thirteen parts: `13` of `83` passes off against `10`, where
the HUD term alone reads `6` of `85` and `.969` against `.952`. Scanned on the
`--retail-steps` films, the list walk's share reads the same from `.3` to `.5` hblanks a
part and the HUD's level from `92` to `100` packets (the strikes' frame rms `10.4` to
`10.7`, the arts' `11.2`), so neither constant is what parts them. Grade `capture`.

Each primitive priced on its own leaf over its class's mean on top of the HUD term
(`derived_cost::LEAF_COSTS`, culled primitives at the class price) narrows the held-out offsets
further (enemy casts `6.2`, strikes `4.8`) but loses films the HUD term alone keeps (`63` enemy
films: `.9756` against `.9759`, one up and four down), so the class prices stand. Grade `capture`
(films).

## A weapon trail's sweep

In short: a weapon trail costs retail far more than its handful of packets suggests, because building it re-poses the swinging body up to sixteen times a frame, and the port prices that work at retail's own cycle counts. The leaves price a weapon trail by its packets, `1.26` hblanks
each, and the trail's work is not its packets. The sweep driver `FUN_80048310` decodes the
swinging body's pose again at every cursor of its capture walk, up to sixteen a frame
(`jal 0x8004998c` at `0x8004836C`, the loop `0x80048348..0x80048408`), before the band
emitter `FUN_800485BC` links two packets a step. The keyframe decode `FUN_8004998C` runs
one of two paths by the cursor's low nibble (`andi v0,v1,0xf` / `beq v0,zero,0x8004a284` at
`0x80049A18`): on a keyframe it unpacks the stream's nine bytes an object, between two it
unpacks both and interpolates every channel. The retail interpreter
(`retail-exec frame-cost --funcs 8004998C --calls`, with `--marks` on the object count and
the nibble) reads `263` calls over the arts and strike film states and three states inside
Tri-Somersault:

| Path | Fixed | An object | Calls | Rms (cycles) |
|---|---:|---:|---:|---:|
| On a keyframe | `406` | `185` | `97` (objects `4..=17`) | `13` |
| Between two | `310` | `564` | `166` (objects `4..=19`) | `445` |

A band call costs `3925..3949` cycles and a captured step `344` outside its decode. Inside
Tri-Somersault's slow motion (`battle_jou_party_vahn_tri_somersault_super_open`, a state
`702` vsyncs in, `LEGAIA_RAM_AT`) Vahn's sixteen-step sweep costs `174481` cycles on a frame
whose cursors alternate on and off a keyframe and `226873` on the next, where none stands
on one: `81` and `106` hblanks for `34` packets the unit prices `43`. The rewind is
`2 * record[+0x78]`, `8` a step, and a step-`3` frame of the slow motion advances the cursor
`12`, so the two kinds of frame alternate, and retail's ring shows it: the recording's
entries run `688`, `714`, `681`, `687`, `659`, `675` from the frame whose cursor first
stands on a keyframe. Those are the frames retail's ring clamps, or holds near the clamp,
that the census prices `636..701` on the packet unit
([the arts thread](../../reference/open-rev-eng-threads.md#the-party-arts-frame-cost)): `45`
to `95` hblanks under retail from the pass the trail reaches its second ghost. With the
sweep priced the census reads `753`, `774`, `713`, `685`, `702`, `676` across retail's
`769`, `798`, `725`, `716`, `688`, `714` (the clamped entries read off the `--cd-trace`
recording's cost word), and what is left is one pass: `713` against `725`, across `0x2D1`,
after which the port's cursor stands a pass behind and its alternation runs out of phase.

Port: the census counts each triggered sweep's walk on the two lines and its band calls at
theirs (`derived_cost::trail_sweep_cycles`, `DerivedUnits::trail_sweep_cycles` /
`weapon_trail_packets`, from `battle_draws::battle_weapon_trail_sweep_walks`, which shares
the trigger and the cursor walk with the trail the hosts draw), and the leaves price them in
place of the fitted unit on those packets (`frame_clock::leaf_trail_sweep_work`,
`WorldToggles::battle_leaf_trail_sweep`, `LEGAIA_BATTLE_LEAF_TRAIL_SWEEP`). Nothing is
fitted. A streak's or a ribbon's packets keep the unit. Of the arts films only
Tri-Somersault triggers a sweep (`50` of its `239` passes, `8` to `65` hblanks each over the
unit): the term reads it `.983` against `.982` and its passes off retail's step `4` of
`238` against `7`, and no other film of the four sets carries a sweep. On by default with
the ring builds ([below](frame-cost-cd.md#the-ring-builds)); `LEGAIA_BATTLE_LEAF_TRAIL_SWEEP=0` restores the
unit. Grade `disassembly` for the walk and the two paths, `capture` (runner) for the
cycles.

<a id="a-lines-frames-carry-the-offset"></a>

## A module line's frames carry the fight's offset three times over

Under a capture-band
module's line the frame runs its work over the share the stop watch's polls leave. Held against
fourteen `--cd-trace` recordings of the enemy films' lines (Lapis Wave, Clone, Call Wave, Neo Star
Slash, Death Game, Curse All, Medusa's Glare, Kiss of Death, Thunder Needle, Blazing Slash, Megaton
Press, Rogue Wind, Spore Gas, Gigaton Press; `1645` polled frames), each retail frame's cost (its
`VSync` return to its CPU-done mark, `cd-poll-steps.py`'s window) over the census's work on the
same state and arm reads `3.39` at the median, but `2.94` to `3.80` from film to film and `5.6` on
Thunder Needle. Retail's own ratio, cost over cost less the CD interrupt spans, is `2.7` to `2.9`
on every arm of Blazing Slash, so the spread is the census's work, not the polls: the per-fight
offset ([above](frame-cost-leaves.md#a-fights-offset-is-the-price)) multiplied by the poll share. The one-price line's
work at the poll ratio reads those frames a median `.49` vsyncs short; the census's work at
`3.39` reads them `.06` short, and as a film change it takes Lapis Wave to `.997` against `.987` and
Blazing Slash to `.942` against `.929` and loses Death Game (`.896` against `.934`, its dice rolling another
arm and a cue lost), Call Wave and Spore Gas (`.952` and `.960` against `.976` and `.984`), so it is not
the port's. Blazing Slash's arm `0x16` is this case: its line is the module's own (`1192` vsyncs,
the `Pause` at retail's vsync `1229`, `14 + 1192 + 23`), the port's earlier arms run under it
`93` vsyncs faster than retail's, and the line's end lands twenty passes into arm `0x16` where
retail's lands four in. Gigaton Press's arm 4 is the same: `349` retail vsyncs, `297` engine
ticks. Grade `capture`.

## The knife edge on retail's own code

Dragon Fangs' drift is one frame's step. Run on
the recording's steps everywhere (`--retail-steps`) the film reads `.950`; the same track
with the one frame after the lone-ghost pass set to the port's `4` reads `.905`, and the
port's own steps `.893`. That pass's ring entry is `716` on retail, four hblanks under the
`0x2D1` edge, against the port's `745`. The step law is not what parts them: the frame
driver pushes `FUN_800173BC`'s second `VSync(1)`, taken after `DrawSync(0)` (`gp+0x3AC`,
`0x800174E0..0x800174EC`), and the law reads that raw `716` as `3` on both sides.

The count is not either. A recording that writes states inside the strike
(`LEGAIA_RAM_AT`, [states from inside a film](../../tooling/retail-frame-cost.md#states-from-inside-a-film))
lets the retail interpreter run the very pass, and its dispatcher reads `879` / `1108` /
`1127` triangles linked, off screen and culled, `1335` / `148` / `629` quads and `85`
objects where the census counts `881` / `1111` / `1122`, `1345` / `144` / `623` and `85`.
King Frog's strike reads the same way (`1173` / `303` / `1246` triangles against
`1174` / `303` / `1245`). So the residual is the price: the interpreter's own pass costs
`685` with interrupts out and the recording `716`, the leaves' line prices it `745`, and
the derived table, retail's per-unit instruction counts, `728`. On the retail trajectory
(the step track, each pass priced beside it) the line reads the film's unclamped passes at
`+2.7` mean, rms `14.6`, and the derived table at `-2.3`, rms `9.9`: neither is biased,
and a frame four hblanks under the edge is inside both. A census model holds Dragon
Fangs, King Frog (`711..719` on retail, `722..729` on the line) and Neo Grude (`685..719`)
only by chance. Grade `disassembly` for the pushed word, `capture` (runner) for the
counts and the costs.

The pass is not alone in its price. The `--cd-trace` recording's cost word reads the
frames round it, clamped or not: retail's entries run `680`, `815`, `826`, `716`, `621`,
`629` from the last four-body frame through the two-ghost frames, the lone ghost and the
two after it, and the leaves price them `693`, `822`, `829`, `745`, `643`, `644`: `+13`,
`+7`, `+3`, `+29`, `+22`, `+15`. The fight stands `13` to `22` hblanks over retail on
either side of the pass, seven of them the arts frame's HUD
([the HUD a frame shows](#the-hud-a-frame-shows)); with the four opt-in terms the pass
prices `738`. What is left there is the fight's offset
([what the fitted prices trade](frame-cost-leaves.md#what-the-fitted-prices-trade)): `1111` of the pass's
triangles go to the off-screen test, priced `.132` hblanks each where their leaves run
`.113` to `.118`. Grade `capture`.

The same reading found one count the derived table got wrong. A draw-kind-`4` node is
built by the emitter its `+0x9E` word picks (`FUN_8001ADA4`, `0x8001B0B8..0x8001B15C`):
`0x4000` the sprite arm `FUN_8002A5A4`, `0x2000` the battle overlay's ribbon
`FUN_801CFA48`, neither the ring builder `FUN_80028158`. The census priced every node at
the ring builder's `6386` cycles; Dragon Fangs' twelve sprite-arm sparks cost `472` each
(`12` calls, `5664` cycles), so its frames under them priced `734` where retail's cost
`694..699`. Counted apart (`DerivedUnits::sprite_builds`,
`derived_cost::SPRITE_ARM_CYCLES`), the derived pricing reads Dragon Fangs `.898` against
`.776` uncounted; over the sets it reads arts `.9663`, strikes `.9875` and enemy casts `.9656`
(`85` films) against the line's `.9646`, `.9895` and `.9669` (Neo Grude `-.071`, Death
Game `-.051`, King Frog `-.039`, Nova `-.038`, Caruban `+.047`), so it stays opt-in. The
line takes no build unit and does not move.

## Where the derived price errs, term by term

Each runner frame is retail's own count of
every unit, so the table priced on it against the runner's cycles reads each term's error
alone, and the runner against the recording reads the interrupts. Over the first frames of
every film's library state and the states inside Dragon Fangs, King Frog, Neo Grude,
Caruban's strike and Death Game (`2090` unclamped frames), two terms carry the films the
pricing loses without them:

| Term | Error without the term | Grounding | Port |
|---|---|---|---|
| The interrupts | `-11` hblanks on every frame: a frame takes `10.3` of its own besides `11.6` a vblank crossed | the runner's work against the recording, rms `4.6` against `12.2` without it | `derived_cost::FRAME_IRQ_CYCLES` |
| A near-floor cull | a culled triangle priced at the two paths' mean (`78`), where the winding reject runs `68` and the near reject `127..152` | each leaf pass's cycles; Death Game's close shot culls `244` of its `320` culled triangles under the floor, `9.5` hblanks under | `PrimTally::near_tris`, `TRI_NEAR_CULLED_CYCLES` |
| The template tick | a fixed `89` packets, where arts frames link `22..44`, strikes `60..86` and enemy casts `0..173` | the runner's packet count of `FUN_8004DA00` (the retained widget walk `FUN_80031D00`) | fixed price kept: the engine keeps no count of retail's widget list |
| A ghost's object | `1159` cycles, where most frames run `550..830` (a few `1200..5400`) | the runner's `GhostDraw` part | fixed price kept |
| The actor tick pass, the list walks | fixed, where `FUN_8002519C` runs `6..18` hblanks a frame by fight and the walks `2..12` | the runner's own cycles of each | fixed price kept |

Under a capture band's line the poll ratio still reads the census line it was fitted over,
not the derived work: priced on the derived work, Death Game's polled frames read `681` and
step `3` where retail's ring clamps (the line's `251` under the ratio reaches it), and the
film reads `.806` against `.902`.

On the retail trajectory (`--retail-steps`, each pass priced beside the recording) the six
films the pricing lost or won by most read per pass, the derived against the line (mean /
rms, hblanks): Death Game `+1.0` / `7.8` against `+5.9` / `10.1` (its step right on `.96` of
passes, against `.17`), Neo Grude `-0.9` / `10.8` against `+2.7` / `11.8`, Nova `+2.4` / `7.2`
against `+6.1` / `9.0`, King Frog `+8.2` / `10.9` against `+6.1` / `8.7`, Dragon Fangs `+7.8` /
`21.2` against `+1.4` / `20.1`, Caruban `+11.1` / `16.2` against `+10.7` / `16.2`. The arts and
strike frames left over are the template tick's: a Super Art's HUD links a third of the
packets the table charges. Against the four film sets, one build, the same recordings (the
line against the derived pricing):

| Set | Films | Line | Derived | Up / down `.005` |
|---|---:|---:|---:|---|
| Party arts | `22` | `.9652` | `.9665` | `5` / `3` |
| Monster strikes | `65` | `.9896` | `.9895` | `1` / `1` |
| Seru casts | `29` | `.9809` | `.9809` | `0` / `0` |
| Enemy casts | `110` | `.9713` | `.9717` | `7` / `4` |

The films the derived pricing loses without the two terms move to it (Neo Grude's strike `.985`, `.965` without them,
Death Game, King Frog and Nova within `.005` of the line); it loses Cort's strike
(`jou_cort_181_strike` `.961` against `.985`, its opening passes priced `727..769` where retail's
cost `692..698`, a count the census and the walker make `65` hblanks over retail's on those
frames), Theeder's Thunder Blast (`-.018`), Noa's Sonic Javelin (`-.018`) and Gola Gola's
Rolling Flare (`-.014`), so it stays opt-in. Grade `capture` (runner and recordings) for the
terms and the leaf paths' cycles, `capture` for each film row.

## What Cort's strike lost

The census builds the stage's meshes from the objects the
backdrop draws (`SceneHost::battle_stage_object_indices`), and the backdrop draw re-reads that
set every frame. Built once a fight, the census keeps the set the fight's first frame drew. On
`jou_cort_181_strike` the census at the film's gate, the same camera and world state on both
runs, links `8` stage primitives when it is first built at the gate and `104` when it is
built at the fight's entry, which is where it is built in play and whenever the derived pricing
counts the lead-in; retail's dispatcher links `8` on the library state's first frames
(`retail-exec battle-cost --mode parts`, linked triangles and quads `923` / `1148` against the
census's `935` / `1150`). Built once, the opening passes price `769..811` over retail's `692..698`. The
census rebuilds the stage whenever the drawn set changes (`BattleLinkGeometry::stage_objects`):
Cort's strike reads `.9852` under the derived pricing as under the line, and the monster
strikes `.9903` against the line's `.9901`, no other film moving. Grade `capture`.

With the stage rebuilt, the derived pricing reads at or over the line on every set's image
mean (party arts `.9665` / `.9653`, monster strikes `.9903` / `.9901`, Seru casts `.9807` /
`.9804`, enemy casts `.9733` / `.9727`), with the cues the same (off by a tick or more on
`.241`, `.043`, `.088` and `.383` of matched cues on both). It does not win on the step:
frame by frame ([the cost model on retail's trajectory](../../tooling/cast-sequence-oracle/strict-score.md#the-cost-model-on-retails-trajectory))
a plain film reads retail's step on `.968` of the arts frames against the line's `.971` and on
`.990` of the strikes' against `.991`, the enemy casts' on `.943` against `.942` and the Seru films'
on `.983` on both. So it stays opt-in: what
blocks it is the arts' and strikes' step, not Cort's strike. On retail's own trajectory the two
pricings miss the same passes; the plain loss is five films (Tri-Somersault, Heaven's Drop and
Dragon Fangs, Warhalf's and Gilium's strikes) whose step parts from retail's at the same pass on
both and stays apart longer on the derived one.

## The three opt-in terms under the derived pricing

The `"ME"` decode and the walker's
branches are the derived pricing's own terms (`derived_cost::me_decode_cycles`,
`derived_cost::walker_cycles`) and run under `battle_derived_frame_cost` whatever the two
toggles say; the toggles keep their meaning on the census line. Taken out of the derived
pricing, the decode reads the arts films `.9462` against `.9457`, camera `1.38` against
`1.78`, with a cue lost and the step agreement `.945` against `.948`: the trade the census line
shows. The walker's branches against the flat `1.6` a child, over the thirteen enemy films
whose pools fill: image `.9447` against `.9478`, camera `.87` against `1.14` (Koru's
Blade Breath `.973` against `.934`, Zeto's Poisonous Bubbles `.850` against `.923`). Both
stay folded, retail's costs as the runner counts them. `battle_arts_shout_cd` is a CD
timing and stays a measured term; on with the derived pricing the arts films read
`.9471` against `.9457` and camera `1.68` against `1.78`, so a derived run takes it on. Grade
`capture` for each film row, `capture` (runner) for the census's count against retail's.
