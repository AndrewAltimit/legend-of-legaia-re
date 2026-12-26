# Frame step: the HUD, weapon trails and the derived price's errors

Part of [battle stage and camera](../battle-stage-camera.md): the HUD a frame shows, the list walk, weapon trails, a line's offset, the knife edge and where the derived price errs.

<a id="the-hud-a-frame-shows"></a>
## HUD packets

The battle HUD costs CPU time by the packet, and the amount varies with the surfaces on screen.
The battle template's tick `FUN_8004DA00` ends in the retained widget walk: it calls
`FUN_8004CE2C` (`jal` at `0x8004DC4C`), which calls `FUN_80031D00` (`jal` at `0x8004D9BC`), which
links a packet a plate, label and glyph of every HUD surface up. The retail interpreter
(`retail-exec battle-cost --mode reached`, two frames of each of the `195` film states) reads
`FUN_80031D00` at `0` to `171` linked packets a frame, `277` cycles a packet (rms `.5` hblanks;
the term prices it at the menu states' `266`, `TEMPLATE_TICK_PACKET_CYCLES`):

| Frame | Packets |
|---|---|
| an arts frame (the acting and target plaques) | `31` |
| a monster's strike or a single-target cast (the plaque, the readout bar, the move name) | `70` to `95` |
| a party-wide cast with the roster panels up | `155` to `169` |
| a Done band with nothing up | `20` |
| a battle end, the plaques still up | `27` and the end's windows |

That is `9` hblanks of template tick on a single-target cast's `0x2B` frames and `21` on a
party-wide one's. The battle HUD's own predicates name the surfaces on the same frames
(`battle_panels_visible`, `battle_readout_bar_slot`, the plaques, `battle_move_name`,
`battle_message_bar`), and on the `28` physical film states whose first frame the engine and the
interpreter share, a packet a glyph with each surface's plate fitted (`13` empty, `2` a plaque,
`49` the readout bar at thirteen digits and `2` a digit either side of it, `42` a roster panel)
reads the linked count within `3.4` packets rms.

A plaque, caption or message line stays linked after its closing glide lands, off the screen, and
its frame goes on paying for it until the list is wiped: at the next action's seed (`0x801E2CF4`),
the round's hand-off (`0x801D31E8`), the battle's teardown (`0x801E6170`) or the end of an
absorption's hold (`0x801E640C`). The seed wipes ahead of its category test, so a Run, which raises
no plaque of its own, clears the last action's: a flee's exit links `71` packets, and `144` with
them left standing.
`battle_hud_surfaces` counts it so. On `rikuroa_absorb` that takes the table's mean residual over
passes `200..340` from `-9.5` hblanks to `-2.1`. Grade `disassembly` + `capture`.

A battle end's windows add to the plaques: `61` packets for the report window, `36` for the level
window, `41` for a banner line's plate, `91` for the loss window, and one packet a glyph that is not
a space (the text emitter `0x80036888`). The port counts the glyphs its own windows show
(`result_windows::result_window_glyphs`, `frame_clock::hud_template_packets`). Grade `capture`
(runner).

The leaves' intercept holds one level of the HUD for every frame. An opt-in term prices the
difference from that level: `frame_clock::hud_template_work`, `HudSurfaces` from
`legaia_engine_battle_hud::battle_hud_surfaces` at the scene host's census;
`WorldToggles::battle_leaf_hud`, an opt-in, `LEGAIA_BATTLE_LEAF_HUD=1`. That level is the one
fitted constant, `LEAF_HUD_PACKETS` (`92`). On the `--retail-steps` films of the enemy, arts and
strike sets, each film's offset is its median residual over its unloaded census-priced
`0x28..0x2E`, Done-band and strike frames; fitted on half the films (`96` packets there) and
scored on the other half, the offsets read:

| Set | Films held out | Offset rms before / after | Mean before / after |
|---|---:|---|---|
| Enemy casts | `35` | `8.8` / `7.2` | `+1.1` / `-0.6` |
| Party arts | `7` | `9.4` / `3.2` | `-8.9` / `-0.8` |
| Monster strikes | `31` | `6.4` / `5.2` | `-3.5` / `-0.7` |

The arts films' standing over-price (`+6.6` hblanks on their unloaded frames,
[above](frame-cost-leaves.md#retails-per-unit-cycles-against-the-fitted-leaves)) is this term:
their frames show two plaques where the intercept holds a strike's HUD. Across the enemy films the
residual follows the packets at `.09` hblanks a packet against the `.12` the interpreter counts.
Grade `disassembly` for the walk, `capture` (runner) for the packets, `capture` (films) for the
level.

<a id="the-list-walk-over-the-parts"></a>
## List walk over the live parts

Each live move-VM part costs `.82` hblanks a frame in the actor render's list walk, and no census
unit carries it. The walk `FUN_8001ADA4` visits every node of the five actor lists each frame, and
over the library's `2754` battle frames it reads `4777` cycles and `1764` a live part (correlation
`.74`; `2298` on the arts states, `2356` on the strikes').

The leaves' fitted tick weight holds part of it, and `.3` hblanks a part over it
(`frame_clock::leaf_part_walk_work`, `WorldToggles::battle_leaf_part_walk`, an opt-in,
`LEGAIA_BATTLE_LEAF_PART_WALK=1`) lands the arts films' strike frames. Held out by film, the arts'
frame rms reads `7.9` hblanks against `8.2` without it; the strikes' reads `9.6` against `9.4` and
their offset `6.2` against `5.3`, the walk's `.3` being an arts fit. Grade `capture` (runner) for
the walk's cycles, `capture` (films) for the share.

Both the HUD term and the list walk stay opt-in: the arts and enemy casts score higher with them,
the monster strikes do not. The scores are in the [case
notes](frame-cost-case-notes.md#hud-and-list-walk-terms).

Each primitive priced on its own leaf over its class's mean on top of the HUD term
(`derived_cost::LEAF_COSTS`, culled primitives at the class price) narrows the held-out offsets
further (enemy casts `6.2`, strikes `4.8`) but loses films the HUD term alone keeps (`63` enemy
films: `.9756` against `.9759`, one up and four down), so the class prices stand. Grade `capture`
(films).

<a id="a-weapon-trails-sweep"></a>
## Weapon trail sweep

A weapon trail costs far more than its packets, because building it re-poses the swinging body up
to sixteen times a frame. The fitted prices charge a weapon trail by its packets, `1.26` hblanks
each. The sweep driver `FUN_80048310` decodes the swinging body's pose again at every cursor of
its capture walk, up to sixteen a frame (`jal 0x8004998c` at `0x8004836C`, the loop
`0x80048348..0x80048408`), before the band emitter `FUN_800485BC` links two packets a step.

The keyframe decode `FUN_8004998C` runs one of two paths by the cursor's low nibble
(`andi v0,v1,0xf` / `beq v0,zero,0x8004a284` at `0x80049A18`): on a keyframe it unpacks the
stream's nine bytes an object, between two it unpacks both and interpolates every channel. The
retail interpreter (`retail-exec frame-cost --funcs 8004998C --calls`, with `--marks` on the
object count and the nibble) reads `263` calls over the arts and strike film states and three
states inside Tri-Somersault:

| Path | Fixed | An object | Calls | Rms (cycles) |
|---|---:|---:|---:|---:|
| On a keyframe | `406` | `185` | `97` (objects `4..=17`) | `13` |
| Between two | `310` | `564` | `166` (objects `4..=19`) | `445` |

A band call costs `3925..3949` cycles and a captured step `344` outside its decode. The rewind is
`2 * record[+0x78]`, `8` a step, and a step-`3` frame of the slow motion advances the cursor `12`,
so the two kinds of frame alternate. The frames of Tri-Somersault's slow motion show the cost
([measurements](frame-cost-case-notes.md#tri-somersaults-trail)).

Port: the census counts each triggered sweep's walk on the two lines and its band calls at theirs
(`derived_cost::trail_sweep_cycles`, `DerivedUnits::trail_sweep_cycles` / `weapon_trail_packets`,
from `battle_draws::battle_weapon_trail_sweep_walks`, which shares the trigger and the cursor walk
with the trail the hosts draw), and the leaves price them in place of the fitted unit on those
packets (`frame_clock::leaf_trail_sweep_work`, `WorldToggles::battle_leaf_trail_sweep`,
`LEGAIA_BATTLE_LEAF_TRAIL_SWEEP`). Nothing is fitted. A streak's or a ribbon's packets keep the
unit. On by default with the ring builds ([below](frame-cost-cd.md#the-ring-builds));
`LEGAIA_BATTLE_LEAF_TRAIL_SWEEP=0` restores the unit. Grade `disassembly` for the walk and the two
paths, `capture` (runner) for the cycles.

<a id="a-lines-frames-carry-the-offset"></a>

<a id="a-module-lines-frames-carry-the-fights-offset-three-times-over"></a>
## Offset on a module line's frames

Under a capture-band module's line an error in the frame's price is multiplied by the polls'
share. Under a capture-band module's line the frame runs its work over the share the stop watch's
polls leave. Retail's own ratio, cost over cost less the CD interrupt spans, is `2.7` to `2.9` on
every arm of Blazing Slash, so the spread is the census's work, not the polls: the per-fight
offset ([above](frame-cost-leaves.md#a-fights-offset-is-the-price)) multiplied by the poll share.
The recordings are in the [case notes](frame-cost-case-notes.md#poll-ratio-over-fourteen-lines).
Grade `capture`.

<a id="the-knife-edge-on-retails-own-code"></a>
## Frames on the edge of a step

A frame priced a few hblanks to either side of a rung takes a different step, and no price table
resolves that closely. On Dragon Fangs' film neither table is biased and neither is close enough:
the fitted line reads the film's unclamped passes at `+2.7` mean, rms `14.6`, and the derived
table at `-2.3`, rms `9.9`. Dragon Fangs, King Frog and Neo Grude each have passes within a few
hblanks of a rung ([measurements](frame-cost-case-notes.md#dragon-fangs-on-the-step-edge)).

### Sprite-arm nodes

A draw-kind-`4` node is built by the emitter its `+0x9E` word picks (`FUN_8001ADA4`,
`0x8001B0B8..0x8001B15C`): `0x4000` the sprite arm `FUN_8002A5A4`, `0x2000` the battle overlay's
ribbon `FUN_801CFA48`, neither the ring builder `FUN_80028158`. The census counts the sprite arm
apart (`DerivedUnits::sprite_builds`, `derived_cost::SPRITE_ARM_CYCLES`), at `472` cycles a node
where the ring builder costs `6386`.

<a id="where-the-derived-price-errs-term-by-term"></a>
## Errors of the derived price

Two terms account for most of the derived price's error: the interrupts and the near-floor cull.
Each runner frame is retail's own count of every unit, so the table priced on it against the
runner's cycles reads each term's error alone, and the runner against the recording reads the
interrupts. The table covers the first frames of every film's library state and the states inside
Dragon Fangs, King Frog, Neo Grude, Caruban's strike and Death Game (`2090` unclamped frames):

| Term | Error without the term | Grounding | Port |
|---|---|---|---|
| The interrupts | `-11` hblanks on every frame: a frame takes `10.3` of its own besides `11.6` a vblank crossed | the runner's work against the recording, rms `4.6` against `12.2` without it | `derived_cost::FRAME_IRQ_CYCLES` |
| A near-floor cull | a culled triangle priced at the two paths' mean (`78`), where the winding reject runs `68` and the near reject `127..152` | each leaf pass's cycles; Death Game's close shot culls `244` of its `320` culled triangles under the floor, `9.5` hblanks under | `PrimTally::near_tris`, `TRI_NEAR_CULLED_CYCLES` |
| The template tick | a fixed `89` packets, where arts frames link `22..44`, strikes `60..86` and enemy casts `0..173` | the runner's packet count of `FUN_8004DA00` (the retained widget walk `FUN_80031D00`) | fixed price kept: the engine keeps no count of retail's widget list |
| A ghost's object | `1159` cycles, where most frames run `550..830` (a few `1200..5400`) | the runner's `GhostDraw` part | fixed price kept |
| The actor tick pass, the list walks | fixed, where `FUN_8002519C` runs `6..18` hblanks a frame by fight and the walks `2..12` | the runner's own cycles of each | fixed price kept |

Under a capture band's line the poll ratio still reads the census line it was fitted over, not the
derived work ([example](frame-cost-case-notes.md#derived-pricing-film-by-film)).

The derived pricing stays opt-in. Against the four film sets it scores level with the line, gains
some films and loses others ([film
scores](frame-cost-case-notes.md#derived-pricing-film-by-film)). The arts and strike frames left
over are the template tick's: a Super Art's HUD links a third of the packets the table charges.

<a id="what-corts-strike-lost"></a>
### Stage objects in the census

The census rebuilds the stage whenever the drawn set changes
(`BattleLinkGeometry::stage_objects`). The census builds the stage's meshes from the objects the
backdrop draws (`SceneHost::battle_stage_object_indices`), and the backdrop draw re-reads that set
every frame. Built once a fight, it would keep the set the fight's first frame drew and overprice
the rest ([Cort's strike](frame-cost-case-notes.md#corts-strike)).

<a id="the-three-opt-in-terms-under-the-derived-pricing"></a>
## Opt-in terms under the derived pricing

The `"ME"` decode and the walker's branches are the derived pricing's own terms
(`derived_cost::me_decode_cycles`, `derived_cost::walker_cycles`) and run under
`battle_derived_frame_cost` whatever the two toggles say; the toggles keep their meaning on the
census line. Both stay folded, retail's costs as the runner counts them. `battle_arts_shout_cd` is
a CD timing and stays a measured term. The film scores are in the [case
notes](frame-cost-case-notes.md#opt-in-terms-under-the-derived-pricing). Grade `capture` for each
film row, `capture` (runner) for the census's count against retail's.
