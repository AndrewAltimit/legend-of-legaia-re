# Frame cost: case notes

Part of [battle stage and camera](../battle-stage-camera.md): the recordings, film scores and
trials behind the frame-cost pages. The rules can be read without them, and the terms (film,
census, leaves, derived pricing, rung, clamp, shout, line) are defined on the [census
page](frame-cost-census.md#vocabulary). Scores such as `.93` measure agreement with retail from 0
to 1. Unless a table says otherwise, hblank figures are the port's price less retail's.

## Index

The notes are grouped by the part of the cost model they support. Find the question here, then the
case under its section.

| Question | Cases |
|---|---|
| Does the port count what retail draws? | [when a pass is counted](#when-a-pass-is-counted), [sinking bodies](#sinking-bodies), [Medusa's strike](#census-count-on-medusas-strike), [zero-area packets](#zero-area-packets) |
| What does a unit of work cost, and how was it fitted? | [unit prices on the film sets](#unit-prices-on-the-film-sets), [prices against cycle counts](#fitted-prices-against-per-leaf-cycles), [bank 2 and per-path terms](#bank-2-and-per-path-terms) |
| Why is one fight priced high or low? | [King Frog and others against the runner](#three-strikes-against-the-runner), [Frog's strike](#frogs-strike), [Neo Grude's strike](#neo-grudes-strike), [Fire Claw](#zenoirs-fire-claw); also [the per-fight offset](frame-cost-fight-offset.md) |
| What do the HUD, list walk and trails add? | [HUD and list walk terms](#hud-and-list-walk-terms), [Tri-Somersault's trail](#tri-somersaults-trail), [ring builds](#ring-builds-on-the-films) |
| What happens on the first and the slow frames of a film? | [film lead-in](#film-lead-in), [first passes](#first-passes), [slow frames](#slow-frames) |
| How long is a frame under a voice clip? | [stop watch traces](#stop-watch-traces), [module line lengths](#module-line-lengths), [shout read recordings](#shout-read-recordings), [polled passes](#polled-passes-on-the-grounded-work) |
| How do a console and Mednafen differ from PCSX-Redux? | [console timing on the instruments](#console-timing-on-the-instruments), [Mednafen stills](#mednafen-stills-by-timing), [Evil Medallion's Rage](#evil-medallion-rage), [decode passes](#decode-passes-on-mednafen) |
| What does the opt-in grounded table change? | [against recordings](#grounded-table-against-recordings), [on the film sets](#grounded-table-on-the-film-sets), [battle-end films](#battle-end-films), [frames on a rung](#frames-on-a-rung) |
| Where do the steps of a summon's arms come from? | [full-party arms](#full-party-arms), [arms past their recording](#arms-past-their-recording), [arm costs on the Seru films](#arm-costs-on-the-seru-films), [Gimard's arms](#gimards-arms-in-two-fights) |

## Census

### When a pass is counted

- On `battle_jou_party_vahn_tri_somersault_super_open` the slow motion's first lone ghost (retail
  `685`, step `3` next) is then priced on both ghosts (`816`), the next pass runs `4`, and Vahn's
  clip reaches the Super Art's commit a pass early with Theeder's flinch `24` cursor units short.
  With the close left to the host, the pass sequence reads retail's cursor for cursor up to the
  commit.
- On `battle_jou_nova_v3_strike` the swing's spark pass (retail over `0x2D0`, step `4` next)
  priced `709` on the pass before's census and `728` on its own, and the strike reads `.954`
  against `.912` on the pass before's; `battle_nilboa_neo_grude_strike` `.964` against `.928`,
  `battle_korb2_warhalf_strike` `.993` against `.985`. The recorder's `cost` column reads the push
  one tick later than a count behind the tick would. Grade `disassembly` for the walk's place
  ahead of the draw, `capture` for the films.

### Sinking bodies

On the fitted line, a `--gpu-cost` recording of `battle_jou_party_vahn_chain_open`, one PC sample
a vsync, finds the pass inside `0x8002735C..0x80028098` and `0x8001C2xx` through the target's sink
in state `0x20` and nowhere else, its table's polygon count level with the census's while the
frame costs `55` to `75` hblanks over the census line; the same film's `0x51` frames sit on it.

Over the arts films the unloaded `0x20` frames under a sink read `.13` to `.19` hblanks a
primitive of the sinking mesh over their `0x51` frames, which is the excess the line charges.

That excess is the line's, over a census that still holds the body. The leaves' pricing
(`leaf_frame_work`) drops a sinking body's objects and primitives instead, so it took the walk for
the whole and priced a sink at almost nothing: Gala's Flying Knee on Rogue's bridge
(`ropeway_gala_flying_knee_late`) rose `6` hblanks on the sink's first pass where retail rose past
`0x2D0`, and the arts films' sink passes read `4` to `37` under retail with every clamped one
priced under `0x2D0`.

Inside three films' sinks, the interpreter puts the Killer Bee's walk (`17` objects, `293`
primitives) at `250k` cycles on the first pass, `164k` once it is wholly under the floor, against
`95k` through the dispatcher before the sink. The fit over `47` frames of the Bee, a Theeder (`8`,
`232`) and Slash Kick's target (`11`, `384`) reads rms `3` hblanks.

On the arts films the step agrees with retail's on `.977` of plain-run frames against `.971`
(state `0x20` `.963` against `.951`), and on retail's own trajectory, clamped frames counted,
`.989` against `.980`. Image and camera do not move (`.9655` / `.9654`, `1.03` px): the films'
camera parts from retail's before their sink. Grade `capture` (runner) for the units, engine
geometry for the fates.

### Tail Flare's flight

On a strike state (`battle_jou_gimard_v3_strike`) the census reads `2505` against retail's `2591`:
stage `105` and `111`, grid `464` and `452`, the bodies `1936` against `1884`.

Tail Flare's flight is the known miss: from the flame's spread on, retail's table holds about
`3750` and the census `3000` to `3400`. Retail's tables at vsyncs `40`, `80` and `140` of the cast
(states saved off the recording's state with nothing pressed) put the difference in the
combatants' own CLUT families: the three party members link `763`, `724` and `651` packets and the
Gimards `658`, where the cast's first frame holds `415`, `562`, `537` and `214`, and every one of
those packets is flat-textured (`FT3` / `FT4`) where the first frame's Vahn was Gouraud. The grid,
the stage and the shadows hold. The engine draws the bodies once each and the Gimards' two ghosts,
about `640` packets short; what retail draws there (a second pass of each body under the flame's
tint, or ghosts on the party) is not traced.

On the fitted work line, the enemy casts are where it is weakest (rms `119`, `.68`, the table
`.52` to `.64`): their effects are what it counts least well, Tail Flare's flame above all.

### Arms kept on the table

Priced from the census as well, the enemy casts' capture band `0x70` agrees with retail on `.81`
of its game time against the table's `.88` (the engine a third of a step over), the summon opening
on `.58` against `.98`, the Seru band's unstepped `0x36` passes on `.965` against `.994`, and the
cues fall as they do under the window's count with the span law: enemy casts `.9775` against the
table's `.9985` (both Kiss of Death films lose their cue), Seru casts `.9754` against `1.0`
(`0x8E` `.286`). So the cue losses seen with the polygon cost on are the pricing of those arms,
not the window's host-bound count.

### Effect ticks

Against the arts films' unloaded frames the residual over the line follows the live parts
(correlation `.38` in `0x1E`, `.51` in `0x51`) and no other class. The same work is what a flat
`25` hblanks over the line stands for on a monster's strike frames, which the tick term replaces:
its spark bursts carry it. With the tick term, over the arts films the image mean reads `.9442`
against `.9395` without it (Vahn's late chain `.967` against `.906`, Sonic Javelin `.942` against
`.895`), over the strike films `.9843` against `.9831` (Frog `.964` against `.908`); the step
agreement reads `.943` against `.951` on the arts and `.968` against `.961` on the strikes.

### Effect walker price

`--retail-parts` recordings read over the census on the paired engine tick leave Koru's walk-in
dust (`nilboa_koru_pre_blade_breath`, `118` children, step `2`) `86` hblanks under the engine's
price on average, a child priced `1.0` over what retail's frames carry. PCSX-Redux's ring entry is
its CPU word alone (the GPU is free), so the difference is the walker's own work, not the sprites'
size or blend.

Over the same recordings the residual's slope against the child count reads `.24` hblanks a child
on Koru's dust against `-1.0` on the flat price, `.06` against `-.76` on Kemaro's Lava Breath,
`.04` against `-.27` on Slippery's Poisonous Breath and `.34` against `.13` on Thunder Blast.

As a frame step source it moves the films little. Over re-recorded film sets, plain seat, one
build each way, the walker's price against the flat one: enemy casts `.9560` against `.9559`
(Blade Breath `.974` against `.928`, Thunder Needle `.945` against `.936`, Gigaton Press `.925`
against `.919`, Thunder Burst `.941` against `.989`), Seru casts `.9714` both ways, party arts
`.9435` against `.9442` (Sonic Javelin `.924` against `.942`), monster strikes `.9845` against
`.9846`, every cue kept. The falls are passes that cross a step's edge earlier once the dust stops
lifting the frames around them.

### Ghost weight

Weighing the ghosts' flat packets lighter, as a fit on the strike and arts frames suggests, moves
the arts images down: a party ghost priced flat at `PARTY_GHOST_DRAW_COST` under the census put
Vahn's chains at `.876` and `.858` against `.925` and `.906`, their finisher frames (two ghosts,
`716` to `722` on the census) falling under `0x2D0` where retail's run step `4`.

### Backdrop share

On the black-backdrop close-ups the PCSX-Redux recordings read it plainly: Final Crisis's arm 6
links some `740` primitives and costs `200` (step `1`), Fatal Decision's arms 6 and 7 link `540`
and cost `183`, where the line gave `265` and `225` (step `2`).

Over the cost-carrying recordings of the strike, arts and enemy sets (state-and-arm medians of the
unloaded frames against the census on the same state and arm) the step read right is `.769`
against `.730` without the backdrop's share on the enemy casts, `.898` against `.893` on the arts,
and `.987` either way on the strikes. PROT 0898's scanline wash keeps the share: it fills the
screen where the backdrop stands, its price was read over the line with the share in it, and
Genocidal Cannon's close-ups under it (no stage, some `500` primitives) run step `4` under the
polls on every retail frame; without the share they read `3` and both films fall `.017`. On the
four film sets (image mean, cue mean, step agreement) the enemy casts read `.9461` / `.9999` /
`.892` against `.9446` / `.9995` / `.887` without the share: Final Crisis's film
(`cort_evolved_card_pre_doomsday__B4`) reads `.961` against `.796` and plays all its cues, its arm
6 on retail's step `1`. The arts read `.9428` against `.9419` (Tri-Somersault `.787` against
`.768`), the strikes, the Seru casts and the Seru casts on full-party fights read the same.

The four sets on one build, priced from the step tables and from the census, which is the default
(image mean, cue mean, step agreement over the game time):

| Set | Films | Step tables | Census priced |
|---|---:|---|---|
| Player arts | 20 | `.9300` / `.9982` / `.837` | `.9295` / `1.0` / `.924` |
| Monster strikes | 65 | `.9816` / `.9996` / `.954` | `.9803` / `.9996` / `.956` |
| Seru casts | 29 | `.9567` / `1.0` / `.993` | `.9567` / `1.0` / `.992` |
| Enemy casts | 110 | `.9347` / `.9985` / `.841` | `.9355` / `.9991` / `.867` |

Over the four sets step agreement reads `.926`, against `.909` on the table. Priced, the arts'
strike states agree with retail on `.90` to `.94` of their game time and Tri-Somersault's arts
voice lands (`1.0`, `.964` on the table); the enemy casts' `0x2B..0x2E` and Done band agree
further, and Gimard's Tail Flare plays all fifteen cues with no window.

### Gimard breaking up

Gimard breaking up at the end of his summon (`11` objects, `182` triangles, `87` quads) costs
`388051` cycles there, `181` hblanks, about `160` over what the leaves read. Its triangles and
quads come to `297k` of the `298307` cycles retail's `FUN_80029DD8` spends on Gimard. The film of
Koru's Gigaton Press, which breaks a body up too, reads `1.000` with it.

### Rock Lizard's Earthquake

Rock Lizard's Earthquake (`battle_nilboa_rock_lizard_earthquake_mid_cast`, forty frames, the pool
from `0` to `112` children) grows `3.43` hblanks a child: its links `1.57` (`12.7` a child, the
rocks each puff bursts with), the kind-4 mesh builds `.59` (`.16` builds a child at about `3.7`
each), the walker `.81`, the part ticks `.10`, the dispatcher's groups, calls and culled
primitives `.14`. The cast module's own tick does not grow (`.01` a child). Of these the census
prices the links, the walker and the parts; nothing in it prices a kind-4 node's build
(`FUN_80028158`, `6386` cycles and `59` a segment), which is the size of the `.38` a child the
engine's Earthquake frames fall short by. Grade `capture` for the costs, inference for the
shortfall's owner.

### Derived pricing against the line

Against the four film sets (the same recordings, one build, the census line against the derived
pricing; camera is the sustained law error in pixels, key rms and step-right the retail unloaded
frames' state-and-phase medians against the engine's priced work):

| Set | Films | Image | Cue | Camera | Step agreement | Key rms | Step right |
|---|---:|---|---|---|---|---|---|
| Party arts | 20 | `.9454` / `.9457` | `.9982` / `1.0` | `1.46` / `1.78` | `.943` / `.948` | `35` / `38` | `.938` / `.953` |
| Enemy casts | 65 | `.9513` / `.9440` | `1.0` / `.9904` | `2.50` / `2.18` | `.915` / `.904` | `116` / `118` | `.767` / `.772` |
| Seru casts | 29 | `.9721` / `.9721` | `1.0` / `1.0` | `5.91` / `5.91` | `.992` / `.992` | `35` / `15` | `1.0` / `1.0` |
| Monster strikes | 65 | `.9847` / `.9830` | `1.0` / `1.0` | `.35` / `.58` | `.969` / `.966` | `29` / `32` | `.981` / `.942` |

Over all sets the key rms reads `80.5` against `81.0` and the step agreement `.960` against
`.956`. The derived bias is a few hblanks under where the line's is `17` over, but it is not a
strict win: the Seru frames come in (`15` hblanks rms against the line's `35`), the strikes and
the enemy films' Done band (`0x51`, `30` hblanks under) go out, and Kor's Gaza's Astral Slash
loses a cue. Zenoir's Fire Claw is the row it fixes: retail's `0x2B` frames cost `504` (step `2`),
the line `529` (step `3`) and the derived pricing `506`. Rogue Wind's first `0x70` passes keep the
arm table's step under both, so neither reaches retail's `692`. So the derived pricing stays
opt-in.

### Census count on Medusa's strike

On Medusa's strike (`battle_korb2_medusa_strike`) the runner reads retail's dispatcher walking
about `2100` linked, `720` off-screen and `1750` culled primitives a frame, where the census on
the same fight counts `1990`, `315` and `2270` (`units.csv` beside a film's `meta.csv`): some
`500` primitives retail transforms whole (linked or dropped off screen, `210` to `270` cycles) the
census drops at the winding or near test (`68` to `92`), about `40` hblanks on a full-party frame.

## Fitted prices

### Leaf rules on the film sets

On the leaves' counts the four film sets read (image, cue, camera, step-right; the key rms in
hblanks), the census line and the derived pricing each on the float rules and on the leaves'
rules:

| Set | Census, float | Census, leaves | Derived, float | Derived, leaves |
|---|---|---|---|---|
| Party arts | `.9454` `.998` `1.46` `.938` `35` | `.9317` `.998` `2.19` `.875` `51` | `.9457` `1.0` `1.78` `.953` `38` | `.9467` `1.0` `1.91` `.953` `39` |
| Enemy casts | `.9513` `1.0` `2.50` `.767` `116` | `.9431` `1.0` `3.36` `.698` `126` | `.9440` `.990` `2.18` `.772` `118` | `.9518` `1.0` `2.11` `.772` `118` |
| Seru casts | `.9721` `1.0` `5.91` `1.0` `35` | `.9721` `1.0` `5.91` `1.0` `43` | `.9721` `1.0` `5.91` `1.0` `15` | `.9721` `1.0` `5.91` `1.0` `15` |
| Monster strikes | `.9847` `1.0` `.35` `.981` `29` | `.9720` `.999` `.75` `.883` `50` | `.9830` `1.0` `.58` `.942` `32` | `.9808` `.999` `.61` `.942` `33` |

The step agreement over all four reads `.960`, `.935`, `.956` and `.962`. The census line loses on
every set with retail's counts under it: its `.200` a link was fitted on the float rules' counts,
and a one-price refit on the leaves' counts reads no better (arts rms `38` against `29`): what
retail spends is not one price a link. The census therefore prices the leaves' counts unit by unit
([below](frame-cost-leaves.md#priced-unit-by-unit)). The derived pricing on them takes the enemy
casts (image over the line's, every cue, camera `2.11` against the line's `2.50`, Kor's Gaza's
Astral Slash at `1.0`, Zenoir's Fire Claw at the line's `.9165`, Rogue Wind's `.9327` against
`.9312`), the arts' image and cues, the Seru frames and the overall step agreement, but not the
strikes (image `.9808` against `.9847`, a cue, camera `.61` against `.35`) or the arts' camera.
Its strike bands read retail's counts, and their frames price within a few percent either side of
the recordings' (Devil Pump's `0x1F` `629` against `643`, Orb's `698` against `679`, Ironman's
`658` against `670`); the Done band (`0x51`) still reads `16` hblanks under. So it stays opt-in.

### Unit prices on the film sets

On the leaves' rules the census's count is retail's: over Tri-Somersault's and Gala's Chain's
`--gpu-cost` recordings its linked primitives land within `20` of the GPU table's on every frame,
where the float rules run `-55` to `+310` apart as the shots close in (Tri-Somersault's camera
pulls in over frames `1514..1521` and retail stops drawing some `440` body primitives off screen;
the float rules, which send no body primitive to the off-screen test, keep all but `110`).

Refitted on the census of the frame each pass draws ([the census](frame-cost-census.md#the-census)), the same units read held-out rms `26.0` / `18.2` /
`35.6` against the constants' `24.8` / `17.3` / `34.8` over the arts, strike and enemy films, and
no census unit left out of the line (bodies, ghost objects, builds, segments, near-floor drops,
off-screen stage primitives) correlates with the residual past `.13`: the constants stand, and the
knife-edge frames (Dragon Fangs' lone-ghost pass `745` against `716`, Caruban's close shot about
`20` over, King Frog's ghost frames over `0x2D0` where retail's sit at `711..719`) are the line's
noise, not a missing unit. The derived pricing on the same census splits them: Caruban's strike
reads `.986` against `.939` on the constants and Zeto's Poisonous Bubbles `.988` against `.904`,
Dragon Fangs `.776` against `.893` and King Frog's strike `.888` against `.926`, so it stays
opt-in.

The unit prices land the Super Arts' edge frames on retail's step together: Tri-Somersault's
one-ghost frame `1521` prices `707` (retail `692`, the line `721`), Gala's Chain's commit pass
`719` (retail `717`, the line `723`), Dragon Fangs' two-ghost frames `709..717` (retail
`685..707`, the line `724..734`). Against the float rules the film sets read: arts `.9656` against
`.9517` (Tri-Somersault `.939` against `.817`, Gala's Chain `.992` / `.994`, Vahn's Chain `.966` /
`.982`, Dragon Fangs `.890` against `.868`), strikes `.9882` against `.9849` with none down
(Kemaro `.970` against `.897`, Mush Mush `.953` against `.897`), enemy casts `.9634` against
`.9620`.

### Short party films

Unpriced, every film of a one-member party read `11` to `12` hblanks over retail on its unloaded
census frames, against `1.2` on full parties, and the Rikuroa Caruban fight crossed the `0x1FF`
rung six passes ahead of retail's. On the films of short parties it trades: the enemy casts' step
agrees with retail's on `.945` of frames against `.929` (Blazing Slash's capture band `.94`
against `.78`) and their camera reads `2.27` px against `2.33`, while the monster strikes read
`.969` against `.996` and Caruban's strike reads `.916` against `.940`: its frames straddle the
`0x1FF` rung (retail `490..540`), and the full-party intercept had held one retail spike's
sixteen-frame step. Image means move `.0005` or less. The walker priced at its own cycles takes
that spike back ([walker cycles](#walker-cycles-on-the-films)).

### Grid share on Super Art returns

`--cd-trace` recordings of the arts films (each engine pass on the recording's step,
`--retail-steps`) read those frames apart from the rest. Over the `356` fully polled frames that
draw the grid, retail's frame cost is `3.11` times the leaves' work at the median, `3.08` to
`3.16` film by film, and `3.20` on the frames that draw neither the grid nor the pair. On the `17`
frames of Dragon Fangs, Heaven's Drop and Super Ironhead that draw the pair without the grid it is
`2.78`: the leaves read them about `50` hblanks over. The derived pricing, which charges the
grid's walk to the grid, reads `3.12` on all three classes.

With the share on the grid alone, Dragon Fangs' return runs its polled passes on retail's lengths
(`4`, `5`, `5`, `6`, `6`, `6`, `6`, `7` vsyncs, and the `7`-vsync frames after them, where the
flag over both runs each a vsync long), and the arts films read `.9834` against `.9817`: Dragon
Fangs `.939` against `.923`, Heaven's Drop `.987` against `.973`, Super Ironhead `.995` against
`.985`, none down by more than `.0005`.

### Walker cycles on the films

Inside Caruban's Fire Breath on a lone Vahn (a recording's state at vsync `132`,
`retail-exec battle-cost --mode parts`) `506` overrun advances of seventeen retired children cost
`75751` cycles, `35` hblanks of a `549`-hblank frame, while the census reads the runner's
primitives within a few (`474` / `740` / `1203` triangles against `473` / `735` / `1209`). The
flat price reads the breath's flame frames `30` to `70` under retail's, and the `--retail-steps`
film runs step `2` where retail runs `3` through most of the flame.

On the recordings' own steps the model reads retail's step on the enemy films' passes `.990`
against `.987` on the flat price (`45` films; the `0x2B` band `.952` against `.922`, Caruban's
breath `.862` against `.731`, Ironman's Jagged Earth `.977` against `.989`), the monster strikes'
`.998` against `.996` (`65` films; three passes off retail's step against twelve, Caruban's strike
`1.0` against `.973`, Frog's `1.0` against `.914`) and the arts' `.997` against `.996` (Noa's
Chain `1.0` against `.939`, Heaven's Drop `.986` against `.995`). Caruban's strike is the short
party's lost pass: its frame `527` that holds retail's step at `3` for sixteen frames is the
walker's overrun advances landing on a heavy keyframe decode, which the full-party intercept had
covered by pricing every frame high.

The films the walker costs are knife edges, and the walker's count is not what parts them. Run
from states inside Ironman's Jagged Earth (`LEGAIA_RAM_AT`, `--hit-trace`), the retail walker
costs `33.4k`, `45.7k`, `41.2k`, `36.8k` and `32.3k` cycles over the cast's last five priced
frames (`0x2B` to `0x2E`) and the port's count prices `34.0k`, `46.3k`, `41.9k`, `37.4k` and
`33.0k`. The pass that parts sits on the `0x1FF` rung: retail's `507`, the port's `512` with the
walker, `500` with the flat price, which the leaves' base had read seven under. Heaven's Drop's
`0x20` passes part the same way at `0x2D1`, where retail's ring clamps (`0x2BC`) and the port
prices a few hblanks past the raw edge, and so does Nighto's Eye Beam (`jou_nighto_v3_eye_beam`,
`.921` flat against `.915` with the walker): a Done-band frame retail ran at `714` prices `720`
flat, which reads step `3` like the clamp, and `724` with the walker, step `4`. All three are the
fight's offset ([below](frame-cost-leaves.md#a-fights-offset-is-the-price)), read one way by the
flat price and the other by the walker's own.

### Zenoir's Fire Claw

The opening `0x2B` shot costs `495..510` a frame on retail and the leaves price it `15` to `22`
over, across the `0x1FF` rung. Run from the film's own state
(`battle_garmel_zenoir_fire_claw_mid_cast`, `retail-exec battle-cost --mode parts`), the
dispatcher's counts are the census's within a few primitives: `564` / `216` / `942` triangles
linked, off screen and culled, `828` / `290` / `664` quads, `80` objects and two ghosts against
the census's `568` / `214` / `940`, `827` / `289` / `666`, `80` and two. The runner's frame is
`473` hblanks with interrupts out, `495` with them, retail's. The derived table, retail's own
per-unit counts, reads it too (`+18`): its class means put the primitives `15000` cycles over the
runner's leaves here (a kind-`19` bank-`2` quad links at `207` cycles against the class's `230`),
and its fixed terms (the frame base, the body draws, the template tick) another `26000`.

### Frog's strike

Frog's strike (`map01_frog_strike`) stands on the second blank. Its return frames cost `509`,
`509`, `513`, `532`, `532`, `527`, `512`, `528`: a work of `509..519` with the second interrupt on
the frames past `513`. The census prices them `508..511`, three to eight hblanks under, and a term
worth two hblanks either way decides the step: the HUD term takes two off (the strike's HUD links
`77` packets on the port and the interpreter's template tick costs `67` packets' worth, both under
the level the intercept holds) and the film falls `.022`; the list walk puts four back over the
thirteen live parts of those frames, where the interpreter reads the walk `FUN_8001ADA4` at
`35832` cycles against `4518` with none live, `1.12` hblanks a part.

The trial of a separate step: a line fitted across the gap holds the interrupt as a slope, so in
principle it reads a few hblanks over just under `514` and under just past `527`; put back as a
step through the middle of each stretch (`263` hblanks a field), the `--retail-steps` films read
the strikes' frame rms `10.6` hblanks against `11.0` and their offsets `6.4` against `6.6`, the
arts' `13.4` against `13.2`, and Frog's frames go six further under the rung (`.940`).

On the grounded table, the two return-state pairs that fall under the HUD term are frames whose
work stands `491` to `499` hblanks on the interpreter, flat, and whose ring entries read `509`,
`509`, `513`, `532`, `532`, `527`, `512`, `528`: with one blank's interrupts (`12` to `21` on this
fight) a frame lands `509..513`, and the frames that reach `514` take the second blank's handler
and land `527..532`. Nothing the census counts differs between the two kinds of frame; the first
blank's interrupt time does. The HUD count is a hblank over on this fight and the grid's law two,
so the grounded work stands `498..502` and prices every one of them across the blank (`531..535`),
where the fitted leaves price every one short of it (`508..515`). Retail runs four each way. Grade
`capture` (runner and recordings).

### Fitted prices against per-leaf cycles

On the films' own steps (`--retail-steps`, `22` arts films, `65` strikes and `58` enemy casts;
each film weighted alike), the leaves' line reads rms `14.0` / `13.3` / `10.4` hblanks on arts,
enemy casts and strikes, the per-fight offset `9.1` / `8.4` / `5.9`. The runner's leaf prices with
the remaining terms fitted on the films, held out by film, read `24.4` / `12.9` / `11.1`, offset
`11.7` / `8.3` / `5.3`; held out by set they read `26.7` / `11.2` / `17.8` (pass-weighted). The
derived table with the runner's per-leaf prices in place of its class means reads arts `+9.4` /
`15.0` against the leaves' `+6.6` / `13.3`, its fixed terms having been measured beside the class
means. The Seru films' census-priced passes are too few outside their arm tables to read.

### Grounded class prices

Each primitive priced at the interpreter's class mean in place of the fitted one, the mean shift
taken out, reads the `--retail-steps` films' per-film offsets `8.4` / `8.4` / `11.4` hblanks rms
(arts, strikes, enemy casts; HUD, list walk and builds priced) against the fitted prices' `5.6` /
`6.2` / `10.8`, and at half weight `6.2` / `6.3` / `10.7`; priced leaf by leaf, `8.4` / `7.6` /
`11.2`. The residual follows the price difference at a slope of one half (correlation `.27`).

### Bank 2 and per-path terms

Vahn's Tornado Flame on Garmel (`battle_garmel_party_vahn_tornado_flame_open`) shows the size of
the saving. The struck monster tumbles into the shot on bank 2, and the leaves' line prices
`718..730` hblanks where retail's step-`3` frames cost `693..718`. Bank 2 saves `14.6` hblanks on
those frames, of which the fit already holds about eleven. The per-path term takes `7` to `10`
hblanks off the tumble, and that fight then runs retail's `111` passes from the return to the end
gate.

On the film sets, plain runs against both terms off (image net is the sum of the films' image
differences; steps are the paired passes off retail's step):

| Set | Bank-2 term: image net, films down `.01` or more | Its steps off | Per-path term: image net, films down `.01` or more | Its steps off | Off: steps off |
|---|---|---:|---|---:|---:|
| Party arts (`71`) | `-.016`, `2` | `362` | `+.008`, `2` | `364` | `366` |
| Monster strikes (`170`) | `-.049`, `4` | `308` | `+.084`, `6` | `250` | `307` |
| Enemy casts (`163`) | `+.097`, `1` | `1729` | `-.070`, `5` | `1724` | `1737` |
| Battle end (`12`) | Garmel's holds `.990`, ropeway's `1.000` | `135` | both `1.000` | `115` | `141` |

The falling films read pass by pass (eight of them) turn on prices beside a step edge, one pass in
Nighto's strike and Noa's Chain, where the rest of the fitted line decides. Its largest misprice
is the shadow: `10.5` hblanks a body where the ring build costs `3.6`, standing in for each body's
draw, decode and ticks. It reads Gizam's, Gilium's and Neo Grude's many-body frames `4` to `8`
over retail, where the [grounded table](frame-cost-grounded.md#the-grounded-table) reads them `2`
to `5` under. Maximum Blow falls although it runs fewer passes off retail's step (`6` against
`9`): the line's early and late steps had cancelled.

On the gates, the per-path term on against off, on one build (image moves of `.01` or more):

| Gate | Up | Down |
|---|---|---|
| Battle ends (`12` films) | film image: Garmel's two `.986` to `.997`, ropeway `.994` to `.996`; ropeway's `rand()` word at the end gate and stream hold | Garmel's word at the end gate and stream hold, both films |
| Party arts (`71`) | Flying Knee `+.032`, Black Rain `+.046`, Thunder Punch `+.013` | Fire Tackle `-.054`, Maximum Blow `-.043`, Noa's Chain `-.035` |
| Enemy casts (`57` of `163`) | Fatal Decision `+.014`, Element Change `+.010` | Windhash `-.048`, Fire Breath `-.020`, Thunder Break `-.016`, Lava Breath `-.014` |
| Seru casts (`29`) | none | none |
| Film cues (`13`) | none | none |
| Cast audio (`89` states) | Final Crisis's core at its offset, `.07` to `.13` | none past the gate's margin |
| Battle stills | none | Evolved Cort's Ultra Charge, exact pixels `.781` to `.746` |
| Ladder, default seed | reaches all `35` stages | none |

The strict enemy and Seru gate films on retail's own steps, so no pricing term reaches it. The
arts' step agreement with retail falls from `.965` to `.963` of the vsyncs, while the cost error
against retail's ring narrows by half a hblank (mean `+6.5` to `+5.9`, rms `20.9` to `20.6`).

No fall comes from one constant set against the old price. Each is the whole line's error, up to a
dozen hblanks, put on the other side of a step edge by a term of two to ten:

- Over retail already, and the term adds. Windhash's approach prices `719` and over where the line
  prices `713` and retail's ring holds `705`. Fire Tackle's last strike pass crosses on one hblank,
  where retail costs `707`.
- Under retail already, and the term takes more off. Noa's Chain prices `486` where retail costs
  `484` to `492`, and drops to step `2` for most of the return.

So the term is a candidate default only beside a refit of the line's own units
(`LEAF_UNIT_MILLI`, the shadow's first) over frames already priced by path, with
`LEAF_PATH_HELD_MICRO` gone.

Garmel's `rand()` word parts from retail's at the end gate under either form, and agrees with them
off. Pass by pass that agreement is a coincidence of counts. With them off the engine draws
retail's words for `59` passes from the film's start and parts where the line prices a frame
`730`, over the step-`4` edge; the later passes' surplus and the four passes it runs short then
cancel. The per-path term stays on retail's words for `61` passes and parts on one frame priced
`722`, one hblank over the edge. The shout's polls are not the cause: four `--cd-trace` recordings
of the fight read `98645` to `98683` hblanks from `CdlReadS` to `Pause`, and the sector law
(`frame_clock::arts_shout_sector_window_hblanks`) gives `98669`.

Grade `disassembly` for the bank pick and the path difference, `capture` (runner) for the cycles
and counts, `capture` (films) for the scores.

## HUD, list walk and weapon trails

### HUD and list walk terms

On the `--retail-steps` films of the enemy, arts and strike sets, each film's offset is its median
residual over its unloaded census-priced `0x28..0x2E`, Done-band and strike frames; fitted on half
the films (`96` packets there) and scored on the other half, the offsets read:

| Set | Films held out | Offset rms before / after | Mean before / after |
|---|---:|---|---|
| Enemy casts | `35` | `8.8` / `7.2` | `+1.1` / `-0.6` |
| Party arts | `7` | `9.4` / `3.2` | `-8.9` / `-0.8` |
| Monster strikes | `31` | `6.4` / `5.2` | `-3.5` / `-0.7` |

Priced for its HUD, an arts film's frames part by what is live: on `--retail-steps` they read
`+.59` hblanks under retail a live move-VM part (each film's own frames, the film's level taken
out), so Noa's Chain's `0x1F` passes with thirteen parts read `+10` and its `0x20` passes with
none `-12`, and Heaven's Drop's `0x1E` passes with eighteen `+19`. The damage numerals drawn on
those frames are not it: the retail interpreter reads the per-hit renderer `FUN_801DF6B8` at `474`
cycles plus about `470` a digit and the multi readout `FUN_801E805C` at `111`, under `1.5` hblanks
a frame.

On the four film sets, one build each way (both terms off against both on; image mean, films up /
down by `.005` or more, the worst fall; the cue channel is the same on every film):

| Set | Films | Off | On | Up / down | Worst fall |
|---|---:|---:|---:|---|---|
| Enemy casts | `110` | `.9757` | `.9770` | `7` / `1` | Moldy Breath `-.0065` |
| Party arts | `22` | `.9699` | `.9750` | `5` / `0` | Tri-Somersault `-.0005` |
| Monster strikes | `65` | `.9910` | `.9909` | `1` / `1` | Killer Wolf `-.0116` |
| Seru casts | `29` | `.9895` | `.9895` | `0` / `0` | none |

The party-wide casts' frames and Done bands come up to retail's cost: Zeto's Poisonous Bubbles
(`garmel_zeto_pre_poisonous_bubbles__28`) reads `.980` with the terms against `.908` without,
Kemaro's Lava Breath `.997` against `.977`, Orb's Grand Beam `.990` against `.971`, Rogue's
Element Change `.965` against `.946`; the arts come down to it, Gala's Flying Knee `.988` against
`.951` (`.970` against `.950` and `.994` against `.976` on Rogue's bridge) and Noa's Dragon Fangs
`.916` against `.899`, while Heaven's Drop and Noa's Chain, which the HUD term alone takes to
`.886` and `.968`, keep `.950` and `.997` with the list walk beside it. The plain films' step
agrees with retail's on `.985` of the arts frames against `.979`. The single-target casts the
terms barely move (a readout bar is a strike's HUD) keep their offsets: Zenoir's Fire Claw
(`.921`), Nighto's Eye Beam (`.915`) and Nova's Scythe Wind (`.919`) read the same, Fire Claw's
`0x2B` frames still `14` to `18` hblanks over retail.

Both terms stay opt-in: the strikes' mean does not rise and Killer Wolf's strike
(`doman_killer_wolf_strike`, `.982` against `.994`) falls past `.01`.

With the grid's walk and the shout's window priced ([the backdrop
share](frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk), [window of a shout](frame-cost-cd.md#an-arts-shouts-window)) the trade keeps its shape on another recording of
the sets. The arts read `.9878` against `.9835`, nine films up and none down (Flying Knee `.992`
against `.957`, Thunder Punch `.992` against `.979`, the Ropeway Flying Knees `.986` and `.994`
against `.966` and `.976`), and a plain run's step agrees with retail's on `.985` of their frames
against `.980`. Fourteen of the enemy casts read `.9826` against `.9808` (Element Change `+.019`,
Multi Cutter `+.008`, the worst fall Shadow Break's `-.0014`). The `65` strikes read `.9923`
against `.9929` with none up: Frog's strike (`map01_frog_strike`) falls `.022` under the HUD term
and Neo Grude's `.012` under the list walk, and Killer Wolf's reads `.996` either way. Frog's is
the rung itself: retail's return frames cost `509`, `513` and `531` across `0x1FF`, and the leaves
price them `508..511` with or without the term. Grade `capture`.

The ring builds and a weapon trail's sweep are priced by default ([the ring builds](frame-cost-cd.md#the-ring-builds), [weapon trail sweep](frame-cost-hud.md#a-weapon-trails-sweep)). All four terms on against all four off, on a
third recording of the sets, one build both ways:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9912` | `.979` / `.988` | nine up, none down |
| Monster strikes | `65` | `.9956` | `.9949` | `.988` / `.988` | three down |
| Enemy casts | `28` | `.9808` | `.9817` | `.951` / `.970` | two up, none down |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `55` to `33` of `2710` (Flying Knee `.997` against
`.962`, Frost Breath `.999` against `.982`, the Ropeway Flying Knees `.986` and `.998` against
`.966` and `.980`, Thunder Punch `.996` against `.982`); Element Change reads `.990` against
`.971` and Multi Cutter `.995` against `.986`; over every band of the three sets the game-clock
step agreement reads `.975` against `.963`, the capture band `.975` against `.949`. The three
strikes are Frog's (`-.022`), Neo Grude's (`-.012`) and Caruban's (`-.006`), none of which the
builds and the sweep move on their own, so the HUD and the list walk stay opt-in. Neither fall is
a term priced wrong. Frog's strike sits on the `0x1FF` rung ([the interrupts at a vertical blank](frame-cost-leaves.md#the-second-blanks-gap)): with the terms its passes off retail's step are
`2` of `99` against `4`, and on the recording's own steps the film reads `.998`; what falls is two
pairs of its return state, either side of a pass the plain run reaches one game tick from
retail's. Neo Grude's frames price `10` to `20` hblanks over retail's before either term ([compensating errors](frame-cost-leaves.md#what-the-fitted-prices-trade)), and the list walk
adds four over their thirteen parts: `13` of `83` passes off against `10`, where the HUD term
alone reads `6` of `85` and `.969` against `.952`. Scanned on the `--retail-steps` films, the list
walk's share reads the same from `.3` to `.5` hblanks a part and the HUD's level from `92` to
`100` packets (the strikes' frame rms `10.4` to `10.7`, the arts' `11.2`), so neither constant is
what parts them. Grade `capture`.

### Tri-Somersault's trail

Inside Tri-Somersault's slow motion (`battle_jou_party_vahn_tri_somersault_super_open`, a state
`702` vsyncs in, `LEGAIA_RAM_AT`) Vahn's sixteen-step sweep costs `174481` cycles on a frame whose
cursors alternate on and off a keyframe and `226873` on the next, where none stands on one: `81`
and `106` hblanks for `34` packets the unit prices `43`. Retail's ring shows it: the recording's
entries run `688`, `714`, `681`, `687`, `659`, `675` from the frame whose cursor first stands on a
keyframe. Those are the frames retail's ring clamps, or holds near the clamp, that the census
prices `636..701` on the packet unit ([the arts
thread](frame-cost-arts-films.md)): `45` to `95` hblanks
under retail from the pass the trail reaches its second ghost. With the sweep priced the census
reads `753`, `774`, `713`, `685`, `702`, `676` across retail's `769`, `798`, `725`, `716`, `688`,
`714` (the clamped entries read off the `--cd-trace` recording's cost word), and what is left is
one pass: `713` against `725`, across `0x2D1`, after which the port's cursor stands a pass behind
and its alternation runs out of phase.

Of the arts films only Tri-Somersault triggers a sweep (`50` of its `239` passes, `8` to `65`
hblanks each over the unit): the term reads it `.983` against `.982` and its passes off retail's
step `4` of `238` against `7`, and no other film of the four sets carries a sweep.

### Poll ratio over fourteen lines

Held against fourteen `--cd-trace` recordings of the enemy films' lines (Lapis Wave, Clone, Call
Wave, Neo Star Slash, Death Game, Curse All, Medusa's Glare, Kiss of Death, Thunder Needle,
Blazing Slash, Megaton Press, Rogue Wind, Spore Gas, Gigaton Press; `1645` polled frames), each
retail frame's cost (its `VSync` return to its CPU-done mark, `cd-poll-steps.py`'s window) over
the census's work on the same state and arm reads `3.39` at the median, but `2.94` to `3.80` from
film to film and `5.6` on Thunder Needle. The one-price line's work at the poll ratio reads those
frames a median `.49` vsyncs short; the census's work at `3.39` reads them `.06` short, and as a
film change it takes Lapis Wave to `.997` against `.987` and Blazing Slash to `.942` against
`.929` and loses Death Game (`.896` against `.934`, its dice rolling another arm and a cue lost),
Call Wave and Spore Gas (`.952` and `.960` against `.976` and `.984`), so it is not the port's.

Blazing Slash's arm `0x16` is this case: its line is the module's own (`1192` vsyncs, the `Pause`
at retail's vsync `1229`, `14 + 1192 + 23`), the port's earlier arms run under it `93` vsyncs
faster than retail's, and the line's end lands twenty passes into arm `0x16` where retail's lands
four in. Gigaton Press's arm 4 is the same: `349` retail vsyncs, `297` engine ticks. Grade
`capture`.

### Dragon Fangs on the step edge

Dragon Fangs' drift is one frame's step. Run on the recording's steps everywhere
(`--retail-steps`) the film reads `.950`; the same track with the one frame after the lone-ghost
pass set to the port's `4` reads `.905`, and the port's own steps `.893`. That pass's ring entry
is `716` on retail, four hblanks under the `0x2D1` edge, against the port's `745`. The step law is
not what parts them: the frame driver pushes `FUN_800173BC`'s second `VSync(1)`, taken after
`DrawSync(0)` (`gp+0x3AC`, `0x800174E0..0x800174EC`), and the law reads that raw `716` as `3` on
both sides.

The count is not the cause either. A recording that writes states inside the strike
(`LEGAIA_RAM_AT`, [states from inside a
film](../../tooling/retail-frame-cost.md#states-from-inside-a-film)) lets the retail interpreter
run the very pass, and its dispatcher reads `879` / `1108` / `1127` triangles linked, off screen
and culled, `1335` / `148` / `629` quads and `85` objects where the census counts `881` / `1111` /
`1122`, `1345` / `144` / `623` and `85`. King Frog's strike reads the same way (`1173` / `303` /
`1246` triangles against `1174` / `303` / `1245`). So the residual is the price: the interpreter's
own pass costs `685` with interrupts out and the recording `716`, the leaves' line prices it
`745`, and the derived table, retail's per-unit instruction counts, `728`. On the retail
trajectory (the step track, each pass priced beside it) the line reads the film's unclamped passes
at `+2.7` mean, rms `14.6`, and the derived table at `-2.3`, rms `9.9`: neither is biased, and a
frame four hblanks under the edge is inside both. A census model holds Dragon Fangs, King Frog
(`711..719` on retail, `722..729` on the line) and Neo Grude (`685..719`) only by chance. Grade
`disassembly` for the pushed word, `capture` (runner) for the counts and the costs.

The pass is not alone in its price. The `--cd-trace` recording's cost word reads the frames round
it, clamped or not: retail's entries run `680`, `815`, `826`, `716`, `621`, `629` from the last
four-body frame through the two-ghost frames, the lone ghost and the two after it, and the leaves
price them `693`, `822`, `829`, `745`, `643`, `644`: `+13`, `+7`, `+3`, `+29`, `+22`, `+15`. The
fight stands `13` to `22` hblanks over retail on either side of the pass, seven of them the arts
frame's HUD ([HUD packets](frame-cost-hud.md#the-hud-a-frame-shows)); with the four
opt-in terms the pass prices `738`. What is left there is the fight's offset ([compensating errors](frame-cost-leaves.md#what-the-fitted-prices-trade)): `1111` of the pass's triangles
go to the off-screen test, priced `.132` hblanks each where their leaves run `.113` to `.118`.
Grade `capture`.

The sprite arm was the one miscount. The census priced every node at the ring builder's `6386`
cycles; Dragon Fangs' twelve sprite-arm sparks cost `472` each (`12` calls, `5664` cycles), so its
frames under them priced `734` where retail's cost `694..699`. Counted apart
(`DerivedUnits::sprite_builds`, `derived_cost::SPRITE_ARM_CYCLES`), the derived pricing reads
Dragon Fangs `.898` against `.776` uncounted; over the sets it reads arts `.9663`, strikes `.9875`
and enemy casts `.9656` (`85` films) against the line's `.9646`, `.9895` and `.9669` (Neo Grude
`-.071`, Death Game `-.051`, King Frog `-.039`, Nova `-.038`, Caruban `+.047`), so it stays
opt-in. The line takes no build unit and does not move.

### Derived pricing film by film

Under a capture band's line the poll ratio still reads the census line it was fitted over, not the
derived work: priced on the derived work, Death Game's polled frames read `681` and step `3` where
retail's ring clamps (the line's `251` under the ratio reaches it), and the film reads `.806`
against `.902`.

On the retail trajectory (`--retail-steps`, each pass priced beside the recording) the six films
the pricing lost or won by most read per pass, the derived against the line (mean / rms, hblanks):
Death Game `+1.0` / `7.8` against `+5.9` / `10.1` (its step right on `.96` of passes, against
`.17`), Neo Grude `-0.9` / `10.8` against `+2.7` / `11.8`, Nova `+2.4` / `7.2` against `+6.1` /
`9.0`, King Frog `+8.2` / `10.9` against `+6.1` / `8.7`, Dragon Fangs `+7.8` / `21.2` against
`+1.4` / `20.1`, Caruban `+11.1` / `16.2` against `+10.7` / `16.2`. The arts and strike frames
left over are the template tick's: a Super Art's HUD links a third of the packets the table
charges. Against the four film sets, one build, the same recordings (the line against the derived
pricing):

| Set | Films | Line | Derived | Up / down `.005` |
|---|---:|---:|---:|---|
| Party arts | `22` | `.9652` | `.9665` | `5` / `3` |
| Monster strikes | `65` | `.9896` | `.9895` | `1` / `1` |
| Seru casts | `29` | `.9809` | `.9809` | `0` / `0` |
| Enemy casts | `110` | `.9713` | `.9717` | `7` / `4` |

The films the derived pricing loses without the two terms move to it (Neo Grude's strike `.985`,
`.965` without them, Death Game, King Frog and Nova within `.005` of the line); it loses Cort's
strike (`jou_cort_181_strike` `.961` against `.985`, its opening passes priced `727..769` where
retail's cost `692..698`, a count the census and the walker make `65` hblanks over retail's on
those frames), Theeder's Thunder Blast (`-.018`), Noa's Sonic Javelin (`-.018`) and Gola Gola's
Rolling Flare (`-.014`), so it stays opt-in. Grade `capture` (runner and recordings) for the terms
and the leaf paths' cycles, `capture` for each film row.

### Cort's strike

On `jou_cort_181_strike` the census at the film's gate, the same camera and world state on both
runs, links `8` stage primitives when it is first built at the gate and `104` when it
is built at the fight's entry, as it is in play and whenever the derived pricing counts
the lead-in; retail's dispatcher links `8` on the library state's first frames
(`retail-exec battle-cost --mode parts`, linked triangles and quads `923` / `1148` against the
census's `935` / `1150`). Built once, the opening passes price `769..811` over retail's
`692..698`. Cort's strike reads `.9852` under the derived pricing as under the line, and the
monster strikes `.9903` against the line's `.9901`, no other film moving. Grade `capture`.

With the stage rebuilt, the derived pricing reads at or over the line on every set's image mean
(party arts `.9665` / `.9653`, monster strikes `.9903` / `.9901`, Seru casts `.9807` / `.9804`,
enemy casts `.9733` / `.9727`), with the cues the same (off by a tick or more on `.241`, `.043`,
`.088` and `.383` of matched cues on both). It does not win on the step: frame by frame ([the cost
model on retail's
trajectory](../../tooling/cast-sequence-oracle/strict-score.md#the-cost-model-on-retails-trajectory))
a plain film reads retail's step on `.968` of the arts frames against the line's `.971` and on
`.990` of the strikes' against `.991`, the enemy casts' on `.943` against `.942` and the Seru
films' on `.983` on both. So it stays opt-in: what blocks it is the arts' and strikes' step, not
Cort's strike. On retail's own trajectory the two pricings miss the same passes; the plain loss is
five films (Tri-Somersault, Heaven's Drop and Dragon Fangs, Warhalf's and Gilium's strikes) whose
step parts from retail's at the same pass on both and stays apart longer on the derived one.

### Opt-in terms under the derived pricing

Taken out of the derived pricing, the decode reads the arts films `.9462` against `.9457`, camera
`1.38` against `1.78`, with a cue lost and the step agreement `.945` against `.948`: the trade the
census line shows. The walker's branches against the flat `1.6` a child, over the thirteen enemy
films whose pools fill: image `.9447` against `.9478`, camera `.87` against `1.14` (Koru's Blade
Breath `.973` against `.934`, Zeto's Poisonous Bubbles `.850` against `.923`). With
`battle_arts_shout_cd` on as well, the arts films read `.9471` against `.9457` and camera `1.68`
against `1.78`, so a derived run takes it on.

## Lead-in and slow frames

### Film lead-in

Ghost Knight's film reaches its gate at tick `15705` priced against `1786` on the table, the
replay's own rounds stand the bystanders elsewhere, and Gala's near ghost leaves the frame (`.938`
against `.998`); Topaz and Warman part the same way, and Gilium's film records nothing. With the
lead-in on the table the strike films' census falls are gone (Ghost Knight, Topaz and Warman back
on their step-table reading) and the four sets read, one build, the step tables against the census
with the seat (image mean, cue mean):

| Set | Films | Step tables | Census, lead-in on the table |
|---|---:|---|---|
| Monster strikes | 65 | `.9816` / `.9996` | `.9825` / `.9996` |
| Player arts | 20 | `.9300` / `.9982` | `.9295` / `1.0` |
| Seru casts | 29 | `.9556` / `1.0` | `.9557` / `1.0` |
| Enemy casts | 109 | `.9351` / `.9985` | `.9360` / `.9991` |
| Gate | 12 | `.9664` / `.9944` | `.9710` / `1.0` |

Under the span law the lead-in's longer frames re-deal the rounds the replay plays to the gate,
and under it Gilium's, Warhalf's, Slippery's and Topaz's strike films recorded nothing (Warhalf's
replay won the fight in round 3). Held to the gate, all four record on their step-table reading.
The span law then carries the CD stop watch's wait into the film: Tri-Somersault's `0x1E` runs
`736` vsyncs for retail's `734` (`589` on the step tables) and Dragon Fangs' `355` for `352`. The
vsyncs alone move little, since a film pairs on the game clock, and the steps the frames read are
the census's to fix: the arts agree with retail's step on `.837` of their game time on the step
tables, `.846` under the law alone and `.947` under the law and the census. One build, both seats
held to the gate (image mean, cue mean):

| Set | Films | Step tables | Span law | Census and span law |
|---|---:|---|---|---|
| Player arts | 20 | `.9316` / `.9982` | `.9333` / `.9911` | `.9358` / `1.0` |
| Monster strikes | 65 | `.9825` / `.9996` | `.9825` / `.9996` | `.9839` / `.9996` |
| Seru casts | 29 | `.9612` / `1.0` | `.9611` / `1.0` | `.9611` / `1.0` |
| Enemy casts | 109 | `.9374` / `.9985` | `.9347` / `.9939` | `.9366` / `.9972` |

### First passes

A seeded cast in a light full-party fight opens its `0x28` and `0x6E` passes at step `3` where
Ghost Knight's V-Windhash, Rogue's Element Change and Rogue Wind and Slippery's Big Wave read `2`
on their recordings. The table's rows are not what holds them there. Priced on the census instead
(a shadow ring the lead-in filled and the film opened on), the enemy films' `0x28`, `0x29` and
`0x6E` bands read the same steps: the census prices the lead-in's own frames at `600` and over
(Ghost Knight's idle frame links `2456` primitives, all five bodies in shot), where retail's
frames before the cast cost `450` to `500`.

The PCSX-Redux recording of Zeto's Poisonous Bubbles (`garmel_zeto_pre_poisonous_bubbles`) shows
`453` on the `0x28` pass's second vsync and `526` on the first `0x29` pass's third, each before
the pass ends, against the table's `595` on the engine's `0x28` pass. Zeto's ring holds `353` to
`465`, so its opening passes run retail's step `2` and the film reads `.883` against `.829` on the
lead-in's entries; Devil Pump's holds `529` to `558`, which keeps Multi Cutter's opening on
retail's `3`, where standing the lead-in on the opening frame's census price drops it to `2`.

### Census and span law on the film sets

Under the law alone the enemy casts' step agreement falls (`.820` against `.845`), Death Game's
film `.834` against `.928` and Aluru's cannon `.886` against `.952`. Without the scanline wash's
price, Genocidal Cannon's caster close-ups (arms 6, 7, 9 and `0x0B`, about `500` primitives)
priced `217` on the census, `603` under the line's polls, step `3` where every retail frame runs
`4`; arm 6's rings then drew on more passes per game tick and the black core outgrew retail's.
Both Genocidal Cannon films read `.991` / `.992` with it and `.936` without, level with the table.

`battle_doman_freed_strike`, `_jou_aluru_v3_strike`, `_jou_freed_v3_strike` and
`_nilboa_lava_face_strike`, which drew no frame under the law, read as on the step tables. One build
(image mean, cue mean, step agreement):

| Set | Films | Table, one-vsync overrun | Census and span law |
|---|---:|---|---|
| Player arts | 20 | `.9320` / `.9982` / `.837` | `.9357` / `1.0` / `.947` |
| Monster strikes | 65 | `.9825` / `.9996` / `.954` | `.9839` / `.9996` / `.959` |
| Seru casts | 29 | `.9639` / `1.0` / `.990` | `.9639` / `1.0` / `.990` |
| Enemy casts | 109 | `.9386` / `.9985` / `.845` | `.9401` / `.9995` / `.888` |

The `battle_` stills read the same on all `386` (`.9929`). Every set holds or rises and no cue
falls. Single films still part both ways: Caruban's Fire Breath `-.042`, Aluru's cannon `-.036`,
Super Ironhead `-.037`, Lizard Tail `-.02`; Poisonous Bubbles `+.080`, Noa's chain `+.055`,
Fissure `+.052`, Dragon Fangs `+.040`. Priced from the census, the Seru tail state `0x38` agrees
on `.800` of its game time against the table's `.943`.

Single films fall past the noise of two retail runs, all on the cast's own frames with the lead-in
held. Genocidal Cannon (both films, `-.054`) parts in capture phase `6` (`.754` against `.993`)
though the band's arms keep their table; Caruban's Fire Breath (`-.040`) in its Done band `0x51`;
King Frog's strike (`-.025`) and Super Ironhead (`-.026`) sit on the step-`4` edge, where the
census reads retail's frames within a few hblanks of the rung (King Frog's `0x1E` alternates `700`
and `714..719` priced, as retail's does, the table holding `700`), and which pass lands on which
side is the frame-to-frame noise no cost model holds. The arts' image mean still falls `.0005`.

### Window count on the film sets

Under the window's count, the three cases the table missed come right priced. Tail Flare's flight
`0x2B` links some `3900` polygons on a full party (work near `760`, step `4` from the first frame,
as retail's ring holds it), so its two homing slots land on one frame and the film's cues read
`1.0` against `.933` on the table. Neo Star Slash's capture arms run retail's long frames under
the line, the drive word clears where retail's does, and Noa's death shout plays as the CD clip
(`1.0` against `.957`). Kiss of Death's arm 4 drops from `4` to `3` within two passes of retail's
when the line's read ends, with no per-arm pass count (`CAPTURE_ARM_READ_TAILS` still serves the
unpriced clock). The film sets, one binary run three ways (film mean, then cue mean), with a
persisting cast frame reading its page by the frames' starts ([renderer
port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)):

| Set | Films | Step tables | Span law | Law and priced frames |
|---|---:|---:|---:|---:|
| Enemy casts | 107 | `.9183` / `.9982` | `.9151` / `.9935` | `.9190` / `.9844` |
| Seru casts | 29 | `.9234` / `1.0` | `.9234` / `1.0` | `.9225` / `.9754` |
| Player arts | 17 | `.8704` / `.9976` | `.8686` / `.9976` | `.8893` / `.9923` |

Priced, the arts gain most: their strike states run retail's slow frames (Tri-Somersault's `0x1E`
takes `720` ticks for retail's `734` vsyncs, `582` on the table; Vahn's chain `106` for `121`,
`89`), the chain films rise `.03` to `.09` and Super Ironhead reads `.857` against `.796`. Pricing
also takes back what the law alone loses on Element Change (`.954` on the tables, `.807` under the
law, `.960` priced) and Death Game (`.933`, `.838`, `.935`), and the three Thunder Storm films sit
within `.01` of the tables once the page two frames back is read by the frames' starts (`.85`
read by their ends). The film means come out level or higher on the enemy casts and the arts, but
against the tables the enemy casts drop six cues and gain two, the Seru casts drop one and the
arts two, so pricing from the window's count stays an opt-in
(`LEGAIA_BATTLE_POLY_SOURCE=window`). Pricing from the census is the default.

What still loses, by film (grade `capture`):

- Rolls dealt again. Astral Slash's arm 4 plays a miss's `0x54` and four `0x27F` in retail and a
  hit's `0x51` and four `0x0C` priced, and Megaton Press's victim reads `880` HP priced, `878` on
  the step tables and `884` on retail: the longer frames reach the casts' rolls on other words. `0x8E`
  (`.286` priced, `1.0` on the step tables) is the film its `--rand-track` seat was built for.
- Terio Punch's arm 7 (`-.165`, three cues seven ticks late). Its frames cost `3387` hblanks on a
  plain recording as on the `--cd-trace` one, about `1220` of work under the polls, steady through
  the arm; the engine's priced work climbs `450` to `650` through the arm and peaks early in arm
  8, where retail's falls to `160`. The burst of some sixty records is live in both, and what
  retail spends on it beyond its polygons is not found.
- Megaton Press's arm 9 (`.459` priced against `.636` at the same game clock): beside the re-dealt
  scatter, the pink ground glow under the strike draws dimmer through the arm priced.
- Not read further: Plasma Strike's arm 5 hits and Fatal Decision's three extras in arm 12, both
  in capture arms that overrun priced.

### Slow frames

- Tri-Somersault's `0x1E` (`210` vsyncs over its steps). The three arts-voice clips (`ReadS` `47`,
  `208` and `394` vsyncs in, `Pause` at `130`, `284` and `590`) poll `840` to `1040` times a
  frame. Their frames' work is `700` to `940` hblanks, the polls take them to `2000`..`2600`,
  eight to eleven vsyncs a step-`4` frame. Off the law a loaded frame runs one vsync past its step
  (`587` ticks for `734`); under it the state runs `722`.
- Element Strike's arms 6 and 7 (`battle_rugi_rogue_pre_rogue_flame`). Rogue's line polls from arm
  1 to the middle of arm 7. Through arms 1 to 5 the frames' work is `225` to `295` and they cost
  `630` to `815`, inside step `4`; the burning bodies of arms 6 and 7 lift the work to
  `780`..`1000`, and the polls take the frames to `2100`..`2800`. The golem's clip gains `8` a
  pass on both sides (rate `4`), and its `56` passes span `483` vsyncs in retail. A capture band's
  line loads the frame at the item's floor by default, so its frames run four or five vsyncs;
  priced from their polygons (opt-in) they load by their work.
- The Super Arts' slow motion is [a party member's
  ghosts](frame-cost-gpu.md#ghosts-of-a-party-member), a cost the engine prices by default.
- The monster strikes' step-`4` passes (Neo Grude, Nova, Gel Frog). Their frames sit at the clamp,
  `690` to `720` hblanks, and a pass reads `4` only when its own frame passes `0x2D0` raw: a cost
  within some `30` of the rung, which no table row resolves. The camera gains `yaw_inc * step` a
  pass on both sides.

A capture recovers only its newest sixteen frames. `gp+0x480` counts frames and the libetc vsync
count `0x8007A894` counts vsyncs, but the frame counter restarts somewhere no `SCUS_942.54` store
shows (only its increment at `0x80016BA8` is there) and nothing records the vsync count beside it.
Two captures of one session show how mixed the steps are: `player_steal_skeleton_pre` to `_banner`
is `304` vsyncs over `115` frames.

### Step order in Fire Breath

Caruban's Fire Breath on a full party runs its `0x29` frames near `450` hblanks (step `2`), its
first `0x2B` pass on step `2`, and the next passes on step `3` once that pass has cost `550`;
deeper into the breath its frames reach the `0x2BC` clamp and the step goes to `4`
(`battle_rugi_caruban_3_fire_breath_mid_cast` and its recording). On a lone Vahn the same breath
costs about `505`, under `0x1FF`, and stays at `2`
(`battle_rikuroa_caruban_fire_breath_mid_cast`).

## Console and Mednafen

### Evil Medallion Rage

The case is the Evil Medallion's Rage string (`evil_medallion_rage_battle`), five bodies and two
ghosts in view. Seated in the interpreter, its frames under two ghosts cost `745` to `757` hblanks
on PCSX-Redux's clock with interrupts in, about `765` to `777` as a PCSX-Redux ring reads them,
and the census prices them `767` to `775`: it counts retail's bodies and ghosts and prices them
right, on the wrong machine. Mednafen's entries are `714` to `726`, on either side of the `0x2D1`
rung. Over the string's `0x1E` the port runs `30` frames of `85` on step `4` to the recording's
`30` of `86`, where the PCSX-Redux price runs `60` of `74`. On the steal
(`player_steal_skeleton_pre`) the frames under the shouts price `469`, `443` and `437` where
Mednafen reads `469`, `443` and `431`, and its three strikes span `248` vsyncs to Mednafen's
`249`, where the PCSX-Redux price spans `240`.

On the steal the commit pass costs `484` and `496` hblanks where its own work is `441` and `444`.
The `Pause` goes out `79.5` vsyncs past that point on a `75`-vsync clip. As the steal's ghosts
leave, the CPU word falls `495`, `416`, `346` and the entry `520`, `516`, `467`.

With all three the steal's passes run retail's state, step and vsync through both shouts. Rage's
entries ride the `0x2D1` rung, so its whole-mix row still moves with a hblank of the price (`.71`
to `.85` on two builds a hblank apart).

With the twin the Rage string's audio row reads `.456` at the cast's offset against `.796`, its
cast a mean `1.4` vsyncs off retail's.

| `audio-pcm.py` row | PCSX-Redux's price | Mednafen's clock, polls, GPU and drain | On the recording's steps |
|---|---:|---:|---:|
| Rage, `cast_corr` / `cast_core_corr` | `.4228` / `.7129` | `.7137` / `.9903` | `.7466` / `.9769` |
| Steal, `cast_corr` / `cast_core_corr` | `.8002` / `.6530` | `.8367` / `.9040` | `.8367` / `.8967` |

Of the other cast states Mystic Circle's `cast_core_corr` falls `.977` to `.967`, the melee
spark's `cast_corr` `.9996` to `.9970` and Theeder's `.9644` to `.9623`; Final Crisis, Freed,
Zenoir and Slippery rise by up to `.003`. Grade `capture`.

### Console twin on the Rage string

The rescale keeps the fitted price's level, and on the Rage string that level is the fitted
price's own error, not the frame's. Seated in the interpreter
(`retail-exec battle-cost --frame-image --mode console`), twenty frames of a Mednafen RAM film of
the string read Mednafen's CPU word to about two hblanks at their console cycles plus eighteen a
blank (`740`, `721`, `722`, `714`, ... against the interpreter's `739`, `723`, `724`, `717`). On
PCSX-Redux's clock the grounded table's work matches the interpreter's on the same kinds of frame
(one ghost `732` against `736`, a burst's tail `724` against `721..729`, no ghost `641` against
`638`), and the fitted price stands `6` to `22` hblanks over it, most of it in the frame's base.
Rescaled, the step-edge frames price `720..731` where Mednafen runs `709..719`: the port's `0x1F`
strike ran `16` passes over `62` vsyncs to retail's `17` over `65`, and every cue after it keys
early.

On the string `0x1F` runs `17` passes over `64` vsyncs, and held half a second at a time against
the cast's core recording the cues' mean lag falls from `1.29` vsyncs to `.82`. The `cast_corr`
row, scored at one offset for the whole cast, falls `.8493` to `.4558` (`cast_core_corr` `.9922`
to `.9904`); no other `audio-pcm.py` row moves, and PCSX-Redux's timing does not read the toggle,
so it stays opt-in.

Where the fitted price's excess sits, on a no-ghost frame of the string's `0x1F` (the port's
census, both pricings; the grid against `FUN_801D02C0`'s own `189812` cycles in the interpreter):
the ground grid's `74 + .29` a cell reads `108.8` hblanks over `120` cells where the walk costs
`88`, the primitive units `432.6` against the leaves' paths `414.5`, and the object units `52.6`
against `69.8` of dispatch calls, body draws and decodes, `+17` in all. These are the fit's
allocation, not a missing routine: on PCSX-Redux's clock the fitted total reads the ring, whose
interrupt level on this fight the grounded table leaves out, so the PCSX-Redux films keep the
fitted line ([unit prices](frame-cost-leaves.md#priced-unit-by-unit)). The cues'
one-vsync-early stretch from the `0x1F` strike on is the frame step's: on Mednafen's own steps
(`cast_steps`) it keys on retail's vsync, while the `0x1E` strike's cues stay two vsyncs late on
either clock. Grade `capture`.

### Why the twin scores lower on the Rage string

Pass by pass against a frame-stepped recording of the string, the twin's prices are the nearer ones:
over the steady frames of the fifth strike Mednafen runs `675` to `691`, the twin prices `676` to
`690` and the default `687` to `695`. The two-ghost frames decide the score. Mednafen runs them at
`720` and over, on the step-`4` rung, and the twin prices them `713` to `718`; each one it misses
drops passes to step `3`, and it ends the string nine vsyncs early. The default's `+7` carries the
same frames over the rung. One offset for a whole cast cannot follow nine vsyncs, which is the
`.456`.

The twin's work is the interpreter's to about three hblanks. What it left out is the blanks: their
edges stood at PCSX-Redux's, and each was charged as if it keyed nothing. The default's rescale took
its ratio from the same function, so it held both errors under its own bias. With both corrected the
twin still reads the string `.902` of vsyncs on the recording's step to the default's `.936`. Grade
`capture`.

### The score's notes on the Rage string

The whole change between `.9929` and `.9863` on the string's `cast_core_corr` is the notes a blank
keys: with `LEGAIA_BATTLE_SCORE_BLANK_COST=0` the row reads `.9929` again and `cast_corr` is the
same `.7964`. The charge itself is retail's. On the frame-stepped recording the frames that take the
string's loud blanks cost `14` to `26` hblanks over their neighbours, where the port charges `20` to
`28`.

The notes have to stand on the state's own bar. A replayed fight starts its track from the top, so
the recorder seats the score of the state on the tick it opens on (`LEGAIA_DIAG_FILM_SCORE_STATE`);
on the replay's own bar `cast_corr` reads `.7452`. Moving that seat by whole blanks does not recover
the core row (`.9863` from four blanks early to none, `.9870` one late).

That bar is the recording's to a vblank. The cost of each steady frame over its neighbours, on the
frame-stepped Mednafen films, follows the notes the seat puts in it best where the seat stands or one
vblank from it: correlation `.38` on the Rage string (`54` frames), `.28` on Noa's string (`93`) and
`.52` on Vahn's (`185`, one vblank early, `.12` on the seat). The rows move further than that. Vahn's
string reads `.978` and `.913` on a replay's own bar, `.539` and `.728` on the state's, and `.562` and
`.719` with no notes at all, so its higher score on the wrong bar is not evidence for that bar.

The notes were counted twice, in the blank's own level and not in the fit: the `18` hblanks a blank
was read off whole films and held their mean ([level of a quiet
blank](frame-cost-console.md#level-of-a-quiet-blank)). With that corrected the fitted price stands
`6` hblanks over Mednafen's CPU word at the median of the string's `0x1E` passes, notes in, where it
stood `7`. The rest is the fit's level: the console table alone reads the same passes at the median.
Grade `capture`.

That level is not one number. On the recordings' own steps the fitted price reads `+9` to `+16`
hblanks on the approach `0x19`, `-2` to `+6` on the strike `0x1E`, and `-8` to `-12` on the last hit
`0x1F`, against `-1` to `-6` for the console table. `0x1F` stands on the `508`-hblank blank, so there
the fit loses a whole handler.

### Decode passes on Mednafen

The Mednafen recordings of the victory load-hold measurement (`evil_medallion_rage_battle` and
`player_steal_skeleton_pre` played to the battle's end, the frame-cost ring per frame) show a
decode pass as the commit frame's cost over the steady frames around it:

| Recording, vsync | Stream | Instructions | Commit / around | Over | At `1.165` |
|---|---|---|---|---|---|
| Rage, `9098` | `0x22` | `171779` | `716` / `612` | `104` | `93` |
| steal, `128936` | `0x19` | `115377` | `484` / `410` | `73` | `62` |
| steal, `129047` | `0x19` | `115377` | `496` / `402` | `94` | `62` |
| steal, `128967` | `0x27` | `111462` | `541` / `431` | `110` | `60` |
| steal, `129078` | `0x27` | `111462` | `543` / `445` | `98` | `60` |

Every pass sits over the modelled decode, by `11` to `50` hblanks, and the decode is not what
parts them. Seated in the interpreter, Rage's commit pass costs `709` hblanks on the console clock
with its interrupts in, against the `716` recorded: the longer pass reaches one more vertical
blank, `17.7` hblanks on Mednafen. The steal's first `0x19` commit issues a shout and costs
`441` there against the `484` recorded, the clip's polls opening inside it; its first `0x27` runs
under those polls whole, `411` against `541` ([the console clock](frame-cost-console.md#the-consoles-clock)). Grade `capture` for the passes, the emulator's
source for the model.

## Action-state table and draw load

### Zero-area packets

On a Mednafen frame of `player_steal_skeleton_pre` retail links `172` zero-area packets of `1042`
on the bodies, and the host's table held `881` body polygons where the census counts `1028`. On
that recording the frames after Vahn's first shout are the GPU's (the CPU ends at `495`, `495` and
`416` hblanks; the entries read `546`, `520` and `516` over a table Mednafen's rules put at
`511..512`). The host's meshes priced them `492..495`, under the step-`3` rung `0x1FF`; the
census's packets price them `511..516`, and the cast's sound on the engine's own steps reads
`.837` where it read `.724`, its score on the recording's own steps. Its `cast_core` reads `.904`
where it read `.927`, which is still over the same channel on the recording's steps (`.897`). No
other `audio-pcm` row moves, and none of the `57` Mednafen battle stills changes a pixel.

### GPU source on the film sets

Against the table each Mednafen state holds, priced on Mednafen's rules, the engine's frame reads
`-3%` to `+12%` in the module band `0x35` (Zenoir `264` hblanks against `252`, on `793` packets
against `764`; Horn `534` against `551`). In the close-up (`0x33`, `0x34`) it reads `12%` to `66%`
over. The excess is geometry retail never links: the stage and the bodies the engine draws under
the white flash (Swordie, `1096` packets against `580`). A light arm that retail's GPU holds just
under `0xF1` (Theeder's arms 1 and 2 at `228`, Gizam's at `218`, Nighto's at `220`) the engine
prices at `242` to `246`, one step up.

Measured as films (`scripts/ci/film-sets/`, engine side only, each film plain and with the
source), against the PCSX-Redux recordings the sets pair:

| Set | Films | Plain | With the GPU source |
|---|---:|---:|---:|
| Seru casts | 29 | `.9048` | `.8935` |
| Enemy casts | 106 | `.8913` | `.8910` |
| Monster strikes | 60 | `.9635` | `.9642` |
| Player arts, chains among them (`--physical --hit-trace --strike-deal`) | 17 | `.8623` | `.8699` |

PCSX-Redux draws for free, so a GPU term can only part the engine from those recordings where the
engine's CPU term is right, and it does so in one place: the Seru films' flash `0x34`, where
twenty-five of twenty-nine lose the segment (`.51` against `.998` on Zenoir and on Ozma) because
the close-up's GPU-bound frames hold step `2` into it where retail drops to `1`. The module arms
barely move (`-.002` pair-weighted): an arm table's step `4` is a CPU reading, and `max` cannot
lower it. Against mednafen's own per-arm steps (`frame-cost-film.py` over the nine
`*_summon_mid_cast` states) the engine's steps agree on `.28` of the vsyncs plain and `.22` with
the source. On [`audio-pcm.py`](../../../scripts/ci/audio-pcm.py)'s cast channel against
mednafen's PCM, seven of nine casts score the same both ways (the channel's seeded step outranks
the ring), Theeder reads `.682` against `.712` and Zenoir `.875` against `.855`. What parts them
is the CPU half: the arms of Freed, Orb, Swordie and Vera that the tables run at `4` read `230` to
`400` hblanks on mednafen (step `1` to `3`), a gap no GPU term can close: it is PCSX-Redux's [CD
stop watch](frame-cost-cd.md#the-cd-stop-watch) on the summon's voice, and the source moves the
light arms the wrong way through the overcount. Where the source helps a PCSX-Redux film it stands
in for a CPU term that reads low: three arts films gain on their strike states `0x1E..0x20`
(Tri-Somersault `.770` against `.687`, Lizard Tail `.944` against `.904`, Sonic Javelin `.842`
against `.819`), whose effect frames price up to `720` to `820` hblanks, at or over `0x2D1`, where
retail's CPU-bound frames run step `4`. Neither Ozma's film (`.949` against `.955`, all of it the
flash), Water Crystals' arm passes (`.7651` both ways) nor the four chain films (the same to the
fourth place) move with it. Grade `capture`; the stand-in reading of the arts gain is inference.

### Close-up and flash entries

Every PCSX-Redux summon film of a lone caster on `party_basic_attack_vs_gobu_gobu` (thirty-nine of
them) drops from step `2` to `1` forty-two vsyncs in. Costed flat from its first frame, a lone
caster's close-up dropped at thirty, twelve vsyncs of step-`1` frames where retail still ran step
`2`, and the per-pass `rand()` draw ran three ahead of retail's by the flash (a film seeded on
retail's stream at `0x28`, `--rand-at 0x28:0`, holds draw for draw through `0x34` only with both
the opening and [the pass
order](frame-cost-lead-in.md#a-pass-runs-on-the-step-the-frames-before-it-left)). The `map01` lone
caster drops at fifty-four, so the opening's length is a fit to one arena. On the step-`2` table
the flash-in's white rise ran at two vsyncs a step where retail's ran at one, and the `0x34`
segment of those films scored `.47`; on the read-off entries it scores `.95`.

### Whole fights

| Whole fight (PCSX-Redux) | Vsyncs | Passes | Vsyncs a pass | Retail mean step | Ring over the table | Fixed at `2` |
|---|---:|---:|---:|---:|---:|---:|
| Vahn alone, `rikuroa2` | 3836 | 1821 | 2.11 | 2.04 | 2.00 | 2.00 |
| Vahn and Noa, `rikuroa2` | 4874 | 1892 | 2.58 | 2.43 | 2.32 | 2.00 |
| Full party, `map02` | 3893 | 1084 | 3.59 | 2.89 | 2.83 | 2.00 |

The gap between the vsyncs a pass and the mean step is frames that ran past their step, a fifth of
a full party's fight: its timers still drain one step, so retail's fight runs that much longer on
the wall than its game clock. Retail's span law over the engine's costs is on by default ([frame span](frame-step.md#a-frames-span)); off, the engine runs its frames on their step, a
loaded frame one vsync past it. Run over retail's own sequence of states, the ring reads each
frame's step right on `.97`, `.63` and `.80` of those passes. The table was read off these same
fights, so that is a fit, and no held-out score. The Vahn and Noa fight stands on a state reached
by a door-tile poke from `rikuroa_post_genesis_tree`, since the library holds no fight of two.

### Draw load recordings

- Effect parts: each hit's spark burst of some sixteen parts lifts
  `battle_dolk_drake_ghost_strike`'s lone-member frames from `390` to `424`, and the cost falls
  back as the burst's parts retire.
- Pool children: Caruban's Fire Breath on a lone Vahn (`rikuroa_caruban_pre_fire_breath`) runs the
  pool from `0` to `50` children while the body and its ghosts stay put, and its frames follow at
  `1.6` a child (`R^2` `.71`) from `503` to `599`.
- Ghosts: the same breath recording raises Caruban's frames from `348` to `427` and `504` on the
  two frames its ghosts appear, before any part or pool child is live: `78` a ghost on `842`
  triangles, `.092` hblanks a triangle. The strike recordings read `.087` on Caruban and `.081` on
  Frog (`608`); `battle_vell_nighto_49_strike`'s two ghosts read `37` and `35` on a `564`-triangle
  body.

Nighto's strike is the case the load decides: two ghosts and a four-hit burst lift a lone Vahn's
`0x20` frames from `392` to `579` in retail, its step goes from `2` to `3` thirty-odd vsyncs in,
and the yaw counter gains `4` a pass from there. On the base rows alone the engine's ran at `2`
throughout and its yaw fell `16` units behind; with the load the film scores `.728`, against
`.729` on retail's own steps (`--retail-steps`).

### Keyframe decode on the arts films

Run in the retail interpreter over every `readef.DAT` entry, each sits within `4%` of that
(`retail-exec`'s `the_archive_reader_costs_its_part_frames`). Gala's two chain arts run `520` and
`508` an instruction a part-frame, `107` and `105` hblanks. A `--cd-trace` recording of Dragon
Fangs puts the first art's commit pass inside the reader for its first `100` hblanks, ahead of the
shout's `CdlSetloc`; the SpecialStarter's voice is dispatched from the banner block
before the decode, so Frost Breath's seek starts `35k` cycles into its frame. The
census links
nothing for it, so the arts films' art-commit passes read `60..120` hblanks over their census
without the term.

The term is what keeps a Super Art's camera on retail's. Tri-Somersault's first commit pass (frame
`1510` of `battle_jou_party_vahn_tri_somersault_super_open`'s recording) costs `818` where its
neighbours cost `677` to `701`; the port prices it `816` with the term and `682` without, which
runs the pass at step `3` where retail's runs `4`. A step-`3` pass moves Vahn's root motion three
quarters as far, so he stands `4` units short of retail's pair for the rest of the art. His
heading tracks the bearing from his live pair to the target's body pair, the per-art attack
camera's yaw is that heading's negation, and without the term the short pair drifts the camera
`11` to `34` units behind retail's by the second slow motion and `120` behind through `0x1F` /
`0x20`. With the term the camera reads retail's through the strike states' ends. Over the arts
films the mean reads `.9517` against `.9478` without it: Tri-Somersault `.817` against `.752`,
Super Ironhead `.964` against `.900`, Vahn's Chain `.956` against `.900` (late) and `.971` against
`.926` (open). On the one-price census line three films fall on a knife edge of its base: Gala's
Chain (`.93` against `.99`), whose commit pass prices `723` where retail's reads `717` and tips to
step `4`, Dragon Fangs, whose two-ghost frames price `724` to `734` against retail's `685` to
`707`, and Tornado Flame. On the leaves' counts priced unit by unit
([below](frame-cost-leaves.md#priced-unit-by-unit)) the same frames price `719` and `709` to
`717`, retail's step, and the arts read `.9656`.

Tri-Somersault's other edge is a ghost frame: the first frame outside the arts voice's polls that
draws one ghost costs `692` on retail and `721` on the one-price line, its base `27` over retail's
there because the float rules keep the body primitives retail's closing shot stops drawing; the
leaves' counts price it `707`, step `3`, and the film reads `.939`. The ghosts themselves are
priced right on either: the `--ghost-trace` recordings' one-ghost steps (Tri-Somersault, Vahn's
Chain, Dragon Fangs, the frames where only the ghost count changes) cost `91` to `129` hblanks,
`105` on the mean, against the census's `103` to `110` for a party member's ghost; pricing a party
ghost at a flat `90` lifted Tri-Somersault and Dragon Fangs and cost Vahn's Chain as much. Grade
`disassembly` for the call and the instruction count, `capture` for the films.

### Party ghost recordings

PCSX-Redux recordings of the three Super Arts on a full party
(`battle_jou_party_vahn_tri_somersault_super_open`, `_gala_super_ironhead_super_open`,
`_noa_dragon_fangs_super_open`, `--ghost-trace`) hold five frames that draw exactly one ghost
beside frames that draw none, outside any clip's polls: Vahn's cost `687` and `685` over `596` to
`608`, Gala's `535` and `537` over `442`, Noa's `716` over `620`. Two of them carry a full party's
`0x1E` frame over `0x2D0` (step `4`) and one leaves it under (step `3`): the frame that draws the
slow motion's first ghost alone costs `692`, and retail's next pass runs `3`. Priced by the
triangles the seat draws (`143` for Vahn) the one-ghost frames read `4`.

Super Ironhead with one Theeder left alive costs `442` bare and `615` to `647` under both ghosts,
and Sonic Javelin's return frames cost `665` to `714` under both. Super Ironhead's film runs
retail's step on all but `2` of its `223` frames, both within `25` hblanks of an edge ([the party
arts' frame cost](frame-cost-arts-films.md)). Grade
`capture`.

### Cut of a spent line

Across the film recordings, `17` of `2144` full-party `0x51` frames read the ring's clamp, and
those sit in a handful of films whose line starts late in the action (both Grude strikes' settles
are loaded throughout, Neo Star Slash's and Astral Slash's in part). Uncut, the HP-bar settle
panned on step `4` where retail's runs `3` or `2` ([the step agreement
table](../../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

Cutting every line at the Done band instead moves the replays behind four strike films
(`noaru_gilium_lv2_strike` `.871` against `.989`).

Over the enemy films' PCSX-Redux recordings `2.5%` of retail's `0x71` vsyncs read the clamp where
the port's, uncut, read it on `48%`. Cut there, the state's step agreement over the enemy set
reads `.49` against `.30` uncut and the Done band's `.79` against `.78`, with no film's image
falling by more than `.002`. Most of what is left is the count itself: retail's frames under a
module line run `4.5` to `9` vsyncs from cast to cast against the median's `6`, so the second
count still has vsyncs left at Koru's four casts (`7.2` to `8` a frame), whose settles stay loaded
through `0x51`.

Death Game's last line is the case the second count cannot read, because retail's own recordings
of it disagree. The victim's line (clip `27`, span `90`) opens its read in arm 10 a few frames
before the module ends. On three PCSX-Redux recordings of
`battle_jou_puera_v3_death_game_mid_cast` with the film's arguments (the film's own, a plain one
and a `--cd-trace` one) the load ends in the `0x71` frame: arm 10's last seven frames and `0x71` /
`0x50` load, and the `0x51` settle runs its own cost (`585..687`, step `3`). On the traced one the
stop watch sends its `Pause` from the CD interrupt (the `0x8003D764` completion just ahead of it)
`44` vsyncs after the `CdlReadS`. On a fourth, a `--cd-trace` recording with the same state,
arguments and outcome, the `Pause` comes `105` vsyncs after the `ReadS`, the span's `90` plus the
read tail, and the settle loads through `0x51`. The engine reads the full span, as the fourth
does, so its settle loads eight passes at step `4` where the film's runs `3`. The stop watch sends
`Pause` only once a `GetlocL` reply passes the clip's end sector, so on three runs of four the
head reached that sector about `60` vsyncs early; the `--cd-trace` log does not keep the replies
that would show why. Until it does, no rule in the port's frame cost holds both readings. Grade
`capture`.

### Cost of the pass itself

The Tri-Somersault recording draws the first ghost in frames `1549` and `1550`, the second of them
(the first outside the voice line's polls) costs `692`, and frame `1551` runs step `3`. Over the
party arts' films the mean reads `.9293` with the two changes and the ring id against `.9242`
without, on the same harness seats, and the dealt strike films `.9816` against `.9805`
(`retona_king_frog_strike` `.905` against `.865`).

Caruban's Fire Breath is the case the polygon load decides. On a lone Vahn the breath's `0x2B`
frames sit at `504` to `510` with both ghosts up, on the edge of `0x1FF`, and the first pool
children carry them over: retail runs the breath at step `3`. Costed at the flat `36` a ghost the
engine reads `426` and runs it at `2`; costed by the mesh it reads `508` and the pool's children
lift it to `3`, and the film's step agreement with retail reads `.96` against `.32` on the flat
cost (frames `.862` against `.854`). On a full party (`battle_rugi_caruban_2` and
`_3_fire_breath_mid_cast`) the same load takes the breath's frames over `0x2D0` as the flames
peak, retail's step `4`, which the engine reaches on the mesh cost (`.77` against `.47` on the
flat one). With the breath's step the yaw counter gains `4` a pass: the lone Vahn's camera ends
the HP-bar settle `0x51` at yaw `410` against retail's `416` (`338` on the flat cost), so the
stage's horizon mist arc sweeps across the view near the settle's end as retail's does, and the
film's `0x51` segment reads `.74` against `.70`.

A full party's films run at `2` stand `4` px of camera from retail, and on the ring under `.5`.

### Neo Grude's strike

`battle_nilboa_neo_grude_strike`'s retail frames cost `694` to `719` through the strike loop, on
the edge of the step-`4` reading, and two of its hit frames run at `4`; the engine's cost those
frames at `659` to `685` and runs them at `3`. Each hit then leaves Vahn a few units short of
retail's (`(-207, -249)` against `(-212, -268)` after the third swing), the striker's re-face onto
his body pair turns on that, and by the return state `0x20` the striker stands on heading `2620`
against retail's `2602`. Case 7's yaw is `counter - heading`, so the camera sits about `20` units
off retail's for the rest of the action and the backdrop slides some ten pixels across the frame
(film `.879`, `0x1E..0x20` segments `.86` to `.89`), with every clip on retail's cursor pass for
pass.

Neo Grude's offset over the table is `+71`, and its frames hold near `700` whether `7` or `44`
effect parts are live, so no part, ghost or pool term reaches it. Within a film the cost follows
what the frame links: on `rugi2`'s Fire Breath (`--gpu-cost`) the breath's `0x2B` frames hold
`700..712` at `2250` linked polygons, and the frame that crosses `0x2D0` (vsync `71`, exactly
`720`, then `759`, `807`) is the one whose polygons rise to `2518` and `3622`; a pass early is
where the engine's own load crosses.

### Monster ghosts with a full party

Over 61 recorded monster strikes (the `battle_*_strike` states' cast-sequence recordings, retail's
step every vsync) the mesh cost reads the engine's step agreement `.951` against `.916` on the
flat cost (Frog on `map01` `.84` against `.20`, King Frog `.81` against `.47`, Caruban `.96`
against `.35`), and two full-party strikes fall: `battle_tunnelb_gel_frog_strike` to `.74` against
`1.0` and `battle_chitei2_kemaro_lv2_strike` to `.93` against `1.0`. Recorded with
`--retail-parts`, their frames read two ghosts and a burst at about `+45` over the frames before
the ghosts (`605` to `650` on Gel Frog, a burst of fourteen parts already `28` of that), where the
mesh says `112` for the ghosts alone, so the engine's frames pass `0x2D0` and run `4` where
retail's stay at `3`. Their HP-bar settle `0x51` also reads `520` to `540` against the table's
`595`: those stages cost less than the fights the full-party rows came from.

Recorded with the ghosts counted (`--ghost-trace`, a row per `jal 0x80048A08` at `0x8004950C`),
every ghosting frame of the 61 strike states draws two, and what the pair adds depends on the
party. On a lone member it is the mesh's: Caruban's strike frames with no part live read `364`
without ghosts and `504` with, `70` a ghost. Seven full-party films have a ghosting monster. Two
sit on the `0x2BC` clamp with or without (King Frog, Mush Mush). The other five read the pair at
`626` to `660`, against `582` to `657` on the same film's strike frames without ghosts:

| Film (full party) | Strike frames, no ghost | Two ghosts | HP-bar settle `0x51` |
|---|---:|---:|---:|
| `battle_tunnelb_gel_frog_strike` | `608` | `626` | `530` |
| `battle_chitei2_kemaro_lv2_strike` | `621` | `647` | `539` |
| `battle_nilboa_lava_face_strike` | `634` | `660` | `607` |
| `battle_taiku_terror_face_strike` | `606` | `630` | `492` |
| `battle_korb2_kemaro_strike` | `657` | `632` | `544` |

So the pair lifts a full party's frame by about `25`, a quarter of the mesh cost, and on one film
the ghosting frames are the cheaper. The walk draws both ghosts whole either way; the ghosts start
with the swing, whose frames differ from the walk-in's in everything else the frame draws, so the
difference of the two medians is not the ghosts' cost alone. Gel Frog shows it frame by frame: the
pair's first four frames read `649` to `665` over a `608` base, `+45`, and ten frames later, with
the same two ghosts up, the frames read `578` to `591`. The base moved `70` under them. No count
the `World` holds reads that move (the formation term above fails the same way), so the table
keeps the mesh cost, and these films stay the ones it prices a step high.

### Capture band rows

Read against the enemy cast films, the harvest-state table named five of the eighteen casts; every
other arm ran the ordinary step (`2` under a replay's pin, `3` for a full party in play) where
retail runs `4` on `.62` of those vsyncs and `3` on `.22`. A row per recorded cast (the step each
arm spends the most vsyncs on), tried with `4` for every arm past the setup of a cast no
recording names, fit on half the films reads the other half's step right on `.71` and `.91` of band vsyncs,
against `.40` and `.48` for the table without the rows. Steal is the light one: its dash and item
flash run `3`. A recorded cast's gaps are arms too short to read and keep the ordinary step. The
port uses the rows and not the `4`: an unrecorded cast keeps the ordinary step, because a still
whose gate counts passes lands on another pass at `4` (`gaza2_card_neo_star_slash_mid_cast`
`.739` at `4` against `.999`).

Run over all 36 films the rows read the step right on `.74` against `.40` without them and leave
the mean `within` level (`.821` against `.820`). Three casts score lower on the rows' steps:
Glare's arm 1 (`.783` against `.815`), Power Charge's arm 1 and Hyper Crush. Run on retail's own
steps (`--retail-steps`) they score as the table does (`.787`, `.957`, `.665`), so the step is
retail's and those bodies are what fall short.

Death Game is held at the ordinary step. Retail runs its dice arms at `1` and `3`, but on those
steps the port's arms 3 and 5 score `.79` and `.78` against `.94` and `.99` on the ordinary step,
so its bodies still count per pass something retail counts per vsync.

The boss casts filmed off their harvest states (Cort's Guilty Cross, Mystic Shield and Mystic
Circle, Zeto's Call Wave, Koru's Blade Breath, Thunder Needle, Gigaton Press and Ultra Charge)
carry rows read the same way. Their whole-screen arms run `4` where the port's ordinary step is
`2` for Koru's lone Vahn and `3` for a full party, and the cost those arms leave in the ring also
carries into the Done band: Koru's `0x51` tails gain most of the lift. Two arms keep the ordinary
step because their reading loses to it: Guilty Cross's arm 5, which retail splits between `2` and
`3`, and Thunder Needle's hit, mostly `3` in retail but run straight after arm 3's `4`.

## Grounded table

### Grounded table against recordings

- Clip morphs: Gala's Chain, Super Ironhead and Heaven's Drop one lane of `38` or `39` vertices on
  his seat, Noa's Chain two of `65`. On `--retail-steps` Noa's Chain's `0x1F` passes read `7.7`
  hblanks under retail where they read `19.8`, Gala's Chain's `0x1E` `5.3` where `10.5`.
- Pool population: Cort's strike holds `128` live children at the state, the displayed frame's
  list `104`, and the replay drew `96`, `88`, `80` on its first passes. Songi's held a master too:
  retail's pool grows `27`, `31`, `35`, `39` past the state with no call of the spawn API
  `FUN_801DFDF0` (`retail-exec battle-cost --mode series`), the walker seeding a master's
  remaining records, and the replay reached the gate with no master live and `22` children
  falling. Seated from the state, Songi's passes draw `31`, `35`, `39`, `38`, `37`, `36`, `32`,
  retail's count frame for frame, and Cort's walk on from `128`. Few physical film states hold a
  master.
- Morph stage: Frost Breath's breath meshes, and a hit's parts on most arts. Frost Breath's counts
  are retail's: one call over `72` vertices copied and `72` blended through the return (the
  interpreter's `FUN_8001C604` `1812` cycles of its own, `FUN_8005B038` `4402`, against the term's
  `1904` and `4392`), then one to five calls through `0x20` in the interpreter's own mix (`7`,
  `7`, `4`, `5` frames at one to four; `3` at five where the film holds `2`), each blend `61` a
  vertex.
- Ribbon: the interpreter reads a frame's calls at exactly `758` cycles a call and `472` a packet
  on Thunder Blast's bolts (twelve calls over `48`, `40`, `36` packets, eight over `28`) and
  Thunder Burst's (sixteen over `52` and `56`, twelve over `44`), so a twelve-bolt frame stood
  `7.6` hblanks short.
- Digits: a first fight's Vahn draws ten, and the interpreter's count falls `2.6` packets a digit
  across the strike states (Frog's strike `69` against the model's `77`, Worm's `60` against
  `68`).
- Grid: a fixed walk and a visible cell's price read each stage up to `3` hblanks off (Frog
  `+0.9`, King Frog `+1.2`).

Inside a film the same holds. States written inside the films (`LEGAIA_RAM_AT`), each played on in
the interpreter and paired with the engine's pass on the recording's step:

| Film, state | Frames | Entry over the interpreter's work | Engine's work less the interpreter's (mean / rms) | Grounded less retail | Fitted less retail |
|---|---:|---:|---|---:|---:|
| Medusa's strike, `0x1E` | `6` | `33.0` | `-0.3` / `3.3` | `+0.0` | `+7.8` |
| Medusa's strike, `0x20` | `13` | `34.4` | `-0.7` / `3.7` | `-1.8` | `+10.5` |
| Medusa's strike, `0x51` | `19` | `36.3` | `-1.4` / `3.8` | `-0.7` | `+7.3` |
| Mad Ogre's strike, `0x20` | `11` | `35.6` | `-0.2` / `3.1` | `-2.5` | `-1.1` |
| Mad Ogre's strike, `0x51` | `16` | `28.2` | `+0.2` / `2.0` | `-4.0` | `-0.1` |
| Frog's strike, `0x20` under `514` | `15` | `18.9` | `+0.4` / `2.8` | `+6.9` | `+1.2` |
| Frog's strike, `0x20` over `526` | `6` | `33.3` | `+3.9` / `7.4` | `+4.0` | `-14.8` |
| Heaven's Drop, `0x20` | `5` | `32.8` | `-1.2` / `2.1` | `-0.6` | `+24.8` |
| Frost Breath, `0x20` | `11` | `33.5` | `-4.6` / `8.4` | `-4.9` | `+3.6` |

The engine's work is the interpreter's within a hblank or two through a strike, its return and its
Done band (Frost Breath's `-4.6` is its breath meshes' nodes, above). What the ring entry holds
over that work is the interrupts, and they are where the table's error now is. The entry runs `33`
to `36` hblanks over the interpreter's work on a two-blank frame, with one frame in four or five
`13` to `18` higher still; on a one-blank frame it runs `19` on Frog's fight and `28` through a
Done band, where the turn pick's side-band read brings CD interrupts (`4.6` a frame at `1.63`
hblanks each on the `--cd-trace` recordings' reading frames). The level under the blanks' steps
moves with what the blank's handler runs, which no count the engine holds reads.

### Side-band sectors

Over the Done bands of the party-arts recordings a frame no sector lands in reads its film's level
(`398` frames, median `0`), and one that takes four, five or six reads `7`, `9` and `12` hblanks
over it (`141` frames). The pass whose transfer SM issues the read (`CdlSetloc`, `CdlSetmode`,
`CdlReadN`, each `CdControl` waiting out its acknowledge in `CdSync`, `11_276` cycles at the
median from the first command to the last acknowledge over `69` reads of four `--cd-trace`
recordings) reads `9.5` over at the median of `40` issuing frames. On Thunder Punch's recording
the stage rises on one `0x51` frame, the next issues the read, the four frames `12.8` vsyncs on
read `546`, `527`, `527` and `533` against `505..513` either side, and the second slot's issuing
frame reads `528`.

A mean over the stage (`3.8` hblanks a frame) prices every Done-band frame of a full party
`506..510`, a few hblanks under the second blank, where retail's alternate between `505..509` and
`527..546` and its ring holds step `3` on the expensive ones.

### Score bursts

Over the arts and strike films the calcs' mean is `1909` cycles a blank against that `1937`, so
the table's level does not move. On Demon Fly's strike the interpreter's handler reads `28.0`
hblanks on one blank against `11.8` on its neighbours (pad exchange in), and the recording's frame
there reads `542` against `504..509`: sixteen frames later the ring still holds step `3` on it,
where a price that stands on `505..509` falls to `2`.

A cast film seats the calcs on its state's own score (`LEGAIA_DIAG_FILM_SCORE_STATE`,
`retail_compare::score_blank_cycles_after`). Where that score stands depends on how the recording
opens. A save taken inside a frame shows the port's own next pass, and the score starts on the first
row. A recording that opens on a whole frame shows the pass the port opens a frame step after its
gate, so the score starts a step later (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT` with the whole step left).
The `rand()` words date both cases. Of `235` films, `117` of the `130` that open on a whole frame
price nearest with the step and `102` of the `105` others without it. Seven recordings' lone bursts
land there on retail's own frames:

| Recording | Step | Retail's frame, over its neighbours | The table's |
|---|---:|---|---:|
| Berserker's strike (`rugi`) | `3` | `551` over `532` | `554` |
| Back Punch | `3` | `578` over `558` | `580` |
| Guillotine | `3` | `469` over `451` | `470` |
| Speed Wolf's strike | `3` | `562` over `544` | `561` |
| Devil Pump's strike | `3` | `655` over `635` | `652` |
| Seru Absorb | `2` | `339` over `321` | `339` |
| Queen Bee's strike | `3`, behind a gate on `2` | `491` over `473` | `488` |

One tick either way the burst falls on another frame or on the vblank the pacer's wait takes,
which no frame's sample holds. That is also the term's limit: a frame takes a burst or not by its
own phase against the score, so a film whose passes stand a vsync off retail's puts the burst on
another frame, and frames that sit a burst's reach under a rung (Frog's return, below) part from
retail's one by one while agreeing in how often they cross. Grade `capture` + `disassembly`.

### Selector seek

`--cd-trace` recordings of four fights (Gala's Side Kick, Vahn's Cyclone, the Gaza item round, the
ropeway kill) read `16_887..16_904` cycles from the first command to the last acknowledge's return
on the eight seeks sent behind a clip or a data read, and `9_532..9_555` on the four sent behind
another seek. The frame behind an arts shout's polls pays it. Side Kick's reads `721` hblanks on
the recording (the `VSync` return to the frame's end), one over the `0x2D0` rung, and `711` on the
interpreter, which runs no drive, from a state inside the film; the table priced `713` and left
step `4` a pass early. With the charge the pass prices `721`.

### Shout windows in sectors

`--cd-trace` recordings time thirty-one shouts of spans `44` to `366` vsyncs from `CdlReadS` to
`Pause`: the odd spans (`45`, `51`, `61`, `75`, `77`, `87`) pause `.13` to `.25` vsyncs under the
even ones' line, and a line through the sector counts, `3589` hblanks and `106.592` a sector,
reads all of them at `18` hblanks rms (`10` on the spans under `100`) where the line through the
spans reads `46`.

Where the polls end decides the frame behind them. Cyclone's recording (span `75`, `187` sectors)
pauses `89.36` vsyncs past its read, `89.4` on the sector count and `89.6` on the span, `66`
hblanks into the frame behind its last fully polled one, and sends the seek three hblanks later in
the same frame (`754` hblanks of work). That frame is not what parts the film: the commit frame
under the polls is. Its work under the ratio prices `2624` hblanks, which with the frame end's six
(`frame_clock::frame_span`) is `2630`, ten vsyncs to the hblank, and runs eleven; retail's frame
is `2590` long and runs ten. The polled frames of the same recording read `1681..2217` against the
price's `1696..2201`, `34` to `69` over on nine of eleven.

### Polled passes on the grounded work

On the grounded work, `11` to `25` hblanks under it on a full party, a polled frame closes a vsync
early about once a shout: Acrobatic Blitz's polled frames run `6`, `9`, `8`, `8`, `9`, `8` vsyncs
on retail, `7`, `8`, `8`, `8`, `9`, `8` on the fitted work and `6`, `8`, `8`, `8`, `9`, `8` on the
grounded, one short, and the film falls from `1.0000` to `.9423`.

The ratio is not what is off. Over `300` frames of twenty-one `--cd-trace` recordings that are
polled from end to end and that the port's film prices, the frame's length (the `VSync` return to
its end) reads `3.192` of the table's work at `38` hblanks rms, and that price spans the vsyncs
retail's frame does on `.92` of them against the fitted work's `.88`. Filmed, it trades: Cyclone
returns to `1.0000` and Super Tempest gains `.076`, Acrobatic Blitz, Triple Lizard, Electro Thrash
and Dolphin Attack fall `.03` to `.06`, and the set nets `-.087`. The spread is the polls' own,
`13` to `55` hblanks inside one film, against a vsync of `263`: about one polled frame in ten
spans a vsync more or less than retail's whichever work the ratio multiplies. The grounded table
takes a share of the time and not a ratio ([the share](frame-cost-grounded.md#polls-share-of-the-time)).

### Battle-end films

The rows of the battle-end gate that read under their baseline with the table on part from retail
at single passes:

| Film | Rows | The pass that parts it |
|---|---:|---|
| `garmel` (two ends) | `4` | pass `71` prices `719`, retail runs `720` or more |
| `ropeway_noa_javelin_kill` | `15` | the killed monster's sink starts a pass late, and three passes hold step `4` for it |
| `map01_gobu_wipe` | `2` | the results hold runs a vsync longer than retail's `267`; not traced |

- **Garmel.** The `rand()` word differs through the end gate and the stream hold. Every hold runs retail's vsyncs.
- **The ropeway.** The victim's clip is seated half a pass off, so its fourth cue fires on pass `44` for retail's `43`. That is a phase in the seating and not a price. The results hold then parts by a vsync from retail's `255`, with the streamer's read frames priced `504` to `509` where retail's reach `540`.

The gate reads `12` rows over their baseline with the table on, `gaza2_s81_kill` and `rugi_flee` among
them, and none under with the default price.

The streamer's own work on what it read is not priced: it differs by scene, and the
[results streamer](frame-cost-grounded.md#effect-of-a-single-pass) entry has its measurements.

### Frames on a rung

Hyper Elbow's five two-ghost frames are `721`, `729`, `721`, `723` and `737` hblanks long on its
`--cd-trace` recording, one to three over `0x2D0`, and Caruban's Fire Breath runs `703..714`, six
under it. The table reads those frames within a few hblanks (`720`, `720`, `733`, `723`, `732` on
Hyper Elbow, `710..721` on the breath) and the film turns on which side of the rung the first of
them lands. The fitted line has the same error on other films, and the table's gains come from correcting it.

Moves run at once: Hyper Elbow's two-ghost frames link `35_300..35_600` words, the transfer ends
where the third seat's calls land, and the interpreter and the recording run both of its moves at
once where the table queues one.

### Pace on the film sets

`film-pace.py` compares when each frame starts on a film with when it starts on its recording. The
table below gives two means for each set, in vsyncs: the drift of the clock, and in brackets the
drift of the game compared frame by frame. Films in time never leave the recording. Each film's
polls take the share of [the core that recorded
it](frame-cost-grounded.md#polls-share-of-the-time). Grade `capture`.

The default column and the grounded arts include two terms the other grounded rows were measured
without: the drive's interrupts charged ahead of a frame's polls, and the raw copy of a summon's
last side-band slot. On the build without them the default price read `1.561` (`.280`) over all the
films, against the table's `1.173`.

| Set | Films | Default price | Grounded table | In time |
|---|---:|---:|---:|---|
| Party arts | `71` | `1.818` (`.205`) | `1.105` (`.047`) | `4`, `4` |
| Enemy casts | `193` | `3.286` (`.353`) | `2.111` (`.228`) | `19`, `20` |
| Monster strikes | `172` | `.150` (`.131`) | `.066` (`.064`) | `140`, `149` |
| Item uses | `25` | `2.087` (`.140`) | `1.540` (`.113`) | `0`, `0` |
| Party strings | `238` | `.147` (`.081`) | `.052` (`.005`) | `176`, `189` |
| Seru casts | `73` | `2.202` (`.472`) | `2.132` (`.485`) | `0`, `0` |
| Summons | `51` | `5.001` (`1.209`) | `5.015` (`1.332`) | `0`, `0` |
| All | `823` | `1.570` (`.272`) | `1.173` (`.202`) | `339`, `362` |

The bands of the Seru casts and the summons are priced by the table with either setting, so those two
rows differ only by the two terms. On one build with the table, `122` films drift less and `38` drift more. Four films leave their
recording's time and `27` come into it.

The films that drift more by a quarter of a vsync or over are listed below by the first kind of pass
that parts them.

- **On a rung.** The two entries stand on either side of a ring threshold. Caruban's Fire Breath
  reads `721` to `725` against `700` to `719` (`rugi_caruban_2`, `rugi_caruban_3`,
  `rikuroa_caruban_pre_fire_breath__25`), Gizam's strike `719` against `720` or more, High Gomboo's
  strike `716` against `720` or more, and `tunnelc_xain_strike_2` reads `510` on both sides of the
  rung. `doman_party_vahn_3412_vs_93_48` runs four vsyncs where retail runs three on a pass of `732`.
- **Under a shout.** The polled frames of Heaven's Drop, Fire Blow, Ironhead, Explosive Fist,
  Rolling Combo, Maximum Blow, Super Tempest, Love You and Hurricane Kick first part a vsync or two
  short. A pass that decodes a clip's `"ME"` data while another clip's polls run reads `17` hblanks
  short at the median (`20` such passes, on `11` arts). The same decode without polls is right to
  about a hblank. Where that time goes is not traced. Acrobatic Blitz, PK Combo and Black Rain
  drift no more than with the default price: a shouted frame's DMA interrupts fall in its first `32`
  hblanks, before the clip's polls open, so the polls do not stretch them.
- **Not traced.** Frost Breath, `retona_party_vahn_2143_vs_33_68`, `item_healing_fruit`, `uru2_nurga_heal` (two
  polled passes end a clip's window early), `kor_shade_pre_fatal_decision__5F` and
  `noaru_slippery_v2_pre_poisonous_breath__67`.

One hblank can decide a summon. On `sA0` retail's entry of `241` raises the step to `2` three passes
ahead of the module's seek. The port reads `240`, stays on step `1`, and the seek then waits `592`
hblanks behind the selector's in place of `339`.

### Films that fall with the table

The image scores of this section and the next are taken without the recording core's poll share, the audio level's cost and the later blanks' score calcs. Of the battle sets' `850` films, `19` then score more than `.01` under the fitted price with the table on. They are the thirteen fights below; the others are films of the same fights with the voice. Each row gives the pass that parts each from retail's steps, with retail's entry and the grounded table's (hblanks). The ring clamps an entry of `720` or more. Grade `capture`.

| Film | Fitted | Grounded | Retail | Table | Threshold |
|---|---:|---:|---|---|---|
| Rolling Combo | `.9971` | `.9629` | over `720` | `718` | `0x2D1` |
| Maximum Blow | `.9356` | `.9090` | `720` or less | `725` | `0x2D1` |
| Side Kick | `.9990` | `.9791` | over `720` | `720` | `0x2D1` |
| Poisonous Bubbles (Zeto) | `.9134` | `.8943` | `509` | `530` | `0x1FF` |
| Fire Breath (`rugi_caruban_3`) | `1.0000` | `.9816` | `719` | `722` | `0x2D1` |
| Fire Breath (`rugi_caruban_2`) | `1.0000` | `.9823` | `720` or less | `725` | `0x2D1` |
| Fissure (Lava Face) | `1.0000` | `.9857` | `506` | `533` | `0x1FF` |
| Call Wave on all (Zeto) | `.9811` | `.9628` | over `720` | `550` | `0x2D1` |
| Plasma Strike (Nivora) | `.9739` | `.9611` | `713` | `721` | `0x2D1` |
| Rogue's Flame, second state | `.9952` | `.9777` | none | none | ahead of the band |
| Aluru's cannon (`korb2`) | `.9837` | `.9716` | over `720` | `640` | `0x2D1` |
| Sonic Javelin, voiced (`ropeway_noa`) | `1.0000` | `.9813` | not traced | | |
| The spikefish flute, voiced | `.9606` | `.9393` | not traced | | |

- **Tough Love** reads `1.0000` on both prices. Its deciding pass stores `520` hblanks where the interpreter's run of the same pass reads `506`: a score burst of `13.6` lands on the blank the pass opens on, holds its start, and lets the pass reach a second blank ([the opening blank](frame-cost-grounded.md#the-opening-blanks-calc)). With `LEGAIA_BATTLE_SCORE_OPENING_BLANK=0` the film reads `.9598`.
- **Green Slime's strike, `map01_party_gala_2143_vs_31_43` and `map01_approach_m031_05`** fell only because the replay reached the gate on another frame step than the recording's. With the gate frame opened on the recording's step (`World::seat_gate_frame`) all three read `.9948` or more with the table on.
- **The battle ends.** The battle-end gate reads `21` rows under its baseline with the table on, on four films: both of Garmel's (the end gate's `rand()` word), `ropeway_noa_javelin_kill` (its `0x20` passes price `712` to `735` against `701` to `719`) and `map01_gobu_wipe` ([the films](#battle-end-films)).
- **Fissure.** The table's pass holds a score burst of `16.7` hblanks.
- **Aluru's cannon.** The film opens inside a voice line, and retail's frames stay long for two passes after the port's polls end. With the line's remaining span seated from the recording, the film parts two passes later and scores `.9727`.
- **Call Wave on all.** Retail's frame stays long for one pass after the module's arm ends. Not traced.
- **Plasma Strike.** The film was scored with the capture module's arm on its fixed table (`721`). The arm is now priced by its own frames ([enemy casts](arm-step-table.md#enemy-casts-priced-on-their-own-cost)).
- **Rogue's Flame.** State `0x6E` runs step `2` and `10` vsyncs where retail runs step `3` and `15`. Not traced.

### Grounded table on the film sets

On retail's own trajectory (`--retail-steps`, each pass priced beside the recording; the unloaded
census-priced frames of `21` strike films, the `22` arts films and `28` enemy casts; hblanks,
price less retail's entry) the three pricings read:

| Set | Films | Fitted leaves | Derived table | Grounded table |
|---|---:|---|---|---|
| Party arts | `22` | `+7.4` / `13.1` / `10.4` / `.981` | `+8.2` / `13.7` / `9.5` / `.978` | `-4.2` / `9.0` / `4.7` / `.987` |
| Monster strikes | `21` | `+3.4` / `11.0` / `6.3` / `.978` | `+2.4` / `12.1` / `8.3` / `.977` | `-1.5` / `7.6` / `3.8` / `.987` |
| Enemy casts | `28` | `-13.4` / `27.1` / `12.5` / `.984` | `-9.2` / `25.4` / `15.6` / `.986` | `+0.5` / `21.9` / `8.7` / `.984` |

Each cell is the mean, the rms over frames, the rms of the films' own offsets and the share of
census-priced passes whose step the ring law reads as retail's, replayed over the prices. The
per-fight offset the fitted prices and the class means carry falls by a third to a half. The arts'
mean stands under retail's on that reading by the party's morphs and their parts' morph stage,
which this reading does not hold and the table now counts; the enemy casts' frame rms is their
capture modules' own work, which no table counts.

Filmed plain, every film of each set, one build on the same recordings (image mean; "identical" counts frames with every pixel equal):

| Set | Films | Fitted | Grounded | Identical frames | Past `.01` |
|---|---:|---:|---:|---|---|
| Party arts | `71` | `.9804` | `.9937` | `17395` against `12704` | `23` up, `3` down |
| Monster strikes | `170` | `.9922` | `.9961` | `1602` against `1509` | `17` up, `1` down |
| Enemy casts | `163` | `.9832` | `.9867` | `18679` against `17517` | `23` up, `8` down |
| Item uses | `25` | `.9611` | `.9688` | `1495` against `1183` | `6` up |
| Seru casts | `29` | `.9931` | `.9931` | `13031` against `13013` | none |

The arts row is filmed with the opening blank's score charged, as the table prices it, over `21098` frame pairs; three films fall: Rolling Combo, Maximum Blow and Side Kick. The other rows were filmed with that score left out. Without it Tough Love reads `.9598` for `1.0000`.

The films that fall are in [their own table](#films-that-fall-with-the-table).

The battle-end films split. The two `garmel` ends read `.997` against `.986`, the three `gimard`
ends `1.000` against `.992` and the ropeway kill `.995` for both. `battle-end-films.py --gate` reads
`21` rows under its baseline and `12` over it, where the default price reads none under and `3` over
([what parts them](#battle-end-films)).

### Three strikes against the runner

Three strike films hold the grounded table back on the strikes: King Frog, Neo Grude and Frog. On
retail's own steps each pass that parts the table from retail stands a few hblanks from a rung,
King Frog's and Neo Grude's `715..719` frames on `0x2D1` and Frog's spark-burst passes, which stop
short of the second blank. Set term by term against the retail runner's parts of the same passes
on the recording's own steps (`retail-exec battle-cost --mode parts --steps`), the pose decodes
land on the runner's to `.2` hblanks rms on all three films, pass for pass, so no cursor stands
half a keyframe off. Run on its own ring, with no interrupts in it, the runner holds step `2`
seven passes longer than Frog's recording, and from there its decodes alternate against the
film's.

With the walker read on the drawn frame, the walker's rms against the runner falls from `2.6`,
`3.9` and `2.4` hblanks to `.6`, `.1` and `.3` on Frog, Neo Grude and King Frog. On the fitted
leaves the walker's own frame is no gain: one pass of Noa's Chain that the early walker lifted
over the `0x1FF` rung drops under it and the film falls `.998` to `.964`, so the toggle is off
there and the grounded pricing always reads the census's frame.

A quiet two-blank frame's entry ran `31` hblanks over the runner's parts on Frog, `34` on King
Frog, `36` on Neo Grude and `38` on Aluru. With the transfer timed and its interrupt taken in the
runner (`retail-exec battle-cost --mode dma`), the recordings' entries stand `15.6` hblanks over
it on two-blank passes whichever the fight (`72` of `74` films inside `13.4..16.9`) and `9.3` on
one-blank passes. On retail's steps King Frog's passes then part from retail's rung once where
they parted five times.

The strikes' scores turn on single passes: with one interrupt level for every fight the same set
read `+.030`, Frog up and King Frog down `.019`. That is not a better level. On the runner's own
work for `2331` unpolled passes of the strike and arts recordings, the DMA count puts `12` off
retail's rung and one level `14`, and half of the entries stand within `1.5` hblanks of the first
against `1.7`.

Burst order: a `--retail-parts` recording of Thunder Punch holds Gala's lightning child for child
until the first hit that lands among it, and the children seeded on that pass then stood
elsewhere. Explosive Fist reads `.993` to `.998` on `--retail-steps`, Lightning Storm `.992` to
`.995`.

Three more fell before their counts were held. Noa's Chain (`.969`) read under retail by her
weapon's two morph lanes and ran step `2` for fourteen passes retail ran on `3`; with the party's
lanes linked it reads `.998`. Zenoir's Fire Claw (`.896`) was no price and no late effect: its
save stands on a frame boundary, the film's ring held the gate pass twice, and the step fell `3`
to `2` a pass early ([a save on a frame
boundary](../../tooling/cast-sequence-oracle/rand-stream.md#a-save-on-a-frame-boundary)); seated,
it reads `.997` where the fitted leaves, which never leave step `3` there, read `.922`. Thunder
Burst reads `.993` by the same seat. Theeder's Thunder Blast's bolt is no late onset: on
`--retail-steps` the census links the bolt on retail's own frame (`2253` primitives where the
interpreter links `2268` outside the HUD, then `3138` against `3154`). Its first frame costs
retail `701` and the next ones clamp (`0x2D0` or over), where the table priced `688`, `712` and
`719` with the ribbons at a triangle's price, so the engine reached step `4` three passes behind;
at the ribbon's own law they price `696`, `720` and `727`. On the film's own trajectory the step
comes a pass early instead (the table above), and the image falls past `.01`. Grade `capture`
(interpreter and recordings).

### Gigaton Press and Call Wave

A module line's polled frames read the one-price line by default under either pricing, so the two
lines keep their lengths: Gigaton Press's arm 4 `297` ticks for retail's `348` vsyncs, Call Wave's
arm 2 `491` for `515`. With the polled-leaf price (`LEGAIA_BATTLE_POLLED_LEAF=1`) the leaves run
them `318` and `528` and the grounded work `320` and `539`: one share seats neither line on either
base, Gigaton's frames `8%` short and Call Wave's `5%` long, and Call Wave falls (`.955` against
`.980`, its arm 3 `.775` against `.911`) as Gigaton rises (`.996` against `.990`). What parts the
two lines is therefore neither the frame's fixed work nor its primitives' prices, and the
polled-leaf price stays off. Grade `capture`.

## CD timing

### Stop watch traces

The cast probe's `--cd-trace` (breakpoint core) logs each libcd command, each CD interrupt from
the exception vector `0x80000080` to the dispatcher's exit, and the frame's `VSync(n)` return
(`0x800171C8`) and CPU-done mark (`0x800174CC`), the window the cost words measure, each with the
CPU cycle. On Freed's cast from the Gobu Gobu opener arms 3 to 17 run `278` to `1204` polls a
frame, `GetStat` and `GetlocL` in turn from `0x8005C10C` with `FUN_8003D764` the completion
callback each time: one every `5390` cycles, `1838` of them from the vector to the dispatcher and
`1480` inside it. PCSX-Redux answers every command `0x800` cycles after it (`cdrom.cc`,
`AddIrqQueue(m_cmd, 0x800)`), so the polls take about two thirds of its CPU, and a voiced frame's
work, its cost less its CD interrupt time, is about a third of what it costs: `403` of arm 4's
`1170` hblanks, `1058` of arm 8's `3073`. The ring law over each frame's traced cost gives the
step the recording stored on `.999` of the band frames of all 29 Seru casts.

A console's `GetStat` answers in `0xC4E1` cycles on average (psx-spx, CDROM response timings;
`0x4A73` to `0x3115B`), twenty-five times PCSX-Redux's. With the same interrupt work a poll the
polls take about `.065` of a console's CPU, so a voiced frame costs its work over `.935`. Mednafen
reads the arms there: on `freed_summon_mid_cast` (another fight, a full party) Freed's arms 3 to 6
cost `384`, `375`, `313` and `341` hblanks, where the work of the same arms on PCSX-Redux is
`408`, `403`, `309` and `326`. Re-read at the console's share, the nine summons the mednafen
frame-cost films cover agree with mednafen's per-arm steps on `.69` of the band's vsyncs, against
`.13` for the PCSX-Redux table, and the agreement does not move for any share from `0` to `.10`.
What is left is mednafen's side: its CD-seek arm 2 reads `3` where PCSX-Redux's reads `1`, and its
full parties' light arms run a step higher. Guilty Cross's arms read `3` at the console's share,
as mednafen's ring does.

### Mednafen stills by timing

Over the corpus's `62` Mednafen battle stills:

| State | PCSX-Redux's timing | Console's | Mednafen's |
|---|---:|---:|---:|
| `theeder_summon_value_rows_rising` | `.842` | `.804` | `.842` |
| `theeder_summon_value_rows_parked` | `.916` | `.913` | `.916` |
| `cort_guilty_cross_mid_cast` | `.985` | `.989` | `.989` |

No other channel of any of the `62` moves. Theeder's two frames are not held by the step: at
Mednafen's steps they read as at PCSX-Redux's. What held them was the victims' ground: the replay
knocked two Giliums back a second time from where the capture held them, and seated on the same
cast's `0x33` grounds both read `.999`
([retail-compare](../../tooling/retail-compare.md#battle-states)).

### Module line lengths

| Line | Span | `CdlReadS` to `Pause` |
|---|---:|---:|
| Death Game's second (`jou_puera_v3_death_game`) | `180` | `195` |
| Thunder Needle (`nilboa_koru_pre_thunder_needle`) | `408` | `427` |
| Death Game's first | `425` | `443` |
| Curse All (`battle_kor_dead_bone_curse_all_mid_cast`) | `447` | `466` |
| Clone (`battle_deroa_jette_clone_mid_cast`) | `473` | `492` |
| Call Wave (`garmel_zeto_pre_call_wave`) | `479` | `498` |
| Spore Gas (`teien_berserker_pre_spore_gas`) | `522` | `542` |
| Medusa's Glare (`battle_korb2_medusa_glare_mid_cast`) | `539` | `559` |
| Neo Star Slash (`gaza2_card_pre_neo_star_slash`) | `849` | `874` |
| Lapis Wave (`battle_deene_lapis_lapis_wave_mid_cast`) | `1061` | `1088` |
| Rogue Wind (`rugi_rogue_pre_rogue_wind`) | `1292` | `1321` |
| Megaton Press (`nivora_duel_pre_megaton_press`) | `1437` | `1469` |

Call Wave's frames read the clamp from vsync `37` to `530`, three after its `Pause`, and the step
falls from `4` to `3` on the next pass, the clamped entries reading `3` in the ring.

### Arms a line ends inside

Held at the table, Call Wave's arm 2 ran `4` to the end of the arm, forty vsyncs past retail's
drop, and every ring the arm seats ran a step long. The arms a line ends inside that keep their
table are work: Thunder Storm's arm 6 runs `4` on `.98` of its frames past the line, Chaos Flare's
arm 8 on all of them, and priced on the census both fell (the three Thunder Storm films `-.019` to
`-.023`, Chaos Flare `-.019`). Big Wave's arm 7 and Power Up's arm 2 take the row and still run
`4`: the census prices their frames past the line at `890` and `720`, over retail's.

### Shout seeks

Frost Breath's `CdlSeekL` lands `47k` cycles into the frame, which runs `8` vsyncs, and Dragon
Fangs' first line's cue pass runs `3`, `CdlReadS` lands `0.66` vsyncs into the next pass, which
runs `7`. With the cue-pass-free onset the other clips keep, the shout's first `0x1F` passes run
step `3` where retail's run `4`, every cursor cut of the per-art attack camera comes a pass late,
and the arts films' sustained camera error reads `8.4` px; timed from the seek it reads `2.2`,
Frost Breath `1.1` against `15.3` and Tornado Flame `0.9` against `15.6`.

### Shout read recordings

`--cd-trace` recordings of Gala's Chain (`jou_gala_chain_open`, span `48`) and Sonic Javelin
(`ropeway_noa_sonic_javelin_open`, span `44`) time the whole read. The seek answers `3.24` vsyncs
later, and the `Pause` comes `62.3` and `58.2` vsyncs after the read: `14` past the span both
times. The fully polled frames run eight vsyncs, `1851..1930` hblanks, where the passes beside the
line cost `624..671`: `2.97` over the unloaded work, where the port prices `2.78`. Cost less the
interrupt spans reads `511..577` there, under the unloaded work, because the exception exits belong to the poll as well. That measure therefore understated the share. The cue pass costs its keyframe
decode over its neighbours ([keyframe decode of an art](frame-cost-gpu.md#an-arts-keyframe-decode)): `715` against `629`, `743` against `628`.

With the opt-in on, the image reads higher (`.9476` against `.9455`, Slash Kick `.976` against
`.911`) and the port's voiced frames read retail's lengths (Ironhead's clip-`5` frames `7, 7, 7`
beside retail's), but the Super Arts' camera falls (sustained error `1.88` px against `1.46`,
Tri-Somersault `12.0` against `7.2`), whose Super line's frames still run a vsync under retail's
`9`.

### Shout ratio

Each polled frame of four `--cd-trace` recordings (Flying Knee, Tri-Somersault, Gala's Chain,
Sonic Javelin) over the engine's census work on the paired tick reads `3.06` to `3.38` by film,
and `3.2` puts the frame's span on retail's vsync count for `35` of the `73` frames where `2.78`
puts `21`.

Over the whole arts film set (`424` fully polled frames) the ratio that puts the most frames on
retail's length is `3.1` (`.73` of them, against `.68` at `3.2`), but filmed it moves the set's
mean by `+.0007` with Tornado Flame down `.0145`, so the port keeps `3.2`. The census reads these
fights' unloaded frames about `8` hblanks high, and the ratio multiplies that error, so a polled
frame's length near a vsync boundary is decided by the fight's offset ([a fight's
offset](frame-cost-leaves.md#a-fights-offset-is-the-price)).

### Shout window on the arts films

Flying Knee's last loaded `0x20` frame runs `5` vsyncs on both sides, where the default window
runs it `9`. The image channel pairs frames on the game clock, so a frame's length shows there
only through the passes a window covers, and the arts films read `.9835` against `.9834` with no
film down (Super Ironhead `+.0014`). The wall clock is where it shows: over the arts films' `65`
strike-state segments (`0x1E`..`0x20`) the port's ticks stand `52` vsyncs from retail's summed
film by film, against `123`, and `8936` in all against retail's `8938`, where the default window
runs `9035`. A flat tail of `13.5` vsyncs, the short shouts' reading, ends the long lines two to
four vsyncs early: Tri-Somersault's film reads `.919` on it.

On retail's trajectory the same recordings put the ratio of a polled frame's cost to the leaves'
work at `3.11`, not `3.2`: the share of the `356` fully polled grid frames whose span lands on
retail's vsync count reads `.67` / `.81` / `.86` / `.83` / `.77` at `3.0` / `3.05` / `3.1` /
`3.15` / `3.2`. A plain run does not follow it (`WorldToggles::battle_arts_shout_ratio_milli`,
`LEGAIA_BATTLE_ARTS_SHOUT_RATIO`, thousandths; the default stays `3.2`). With the window at `3.11`
the arts set reads `.9821`, Tornado Flame `.978` against `.997` (one more pass costs over `0x2D0`
under the line's last vsync) and Dragon Fangs `.929` against `.939`. Each loaded pass is a knife
edge at either ratio: a frame within `25` hblanks of a vsync boundary (Super Ironhead's `1581`,
`1574` and `1565` at `3.2` against the `1558` that parts six vsyncs from seven) moves every later
pass boundary by a vsync, and a `Pause` within a vsync of a pass boundary decides whether that
pass costs over `0x2D0`. Grade `capture`.

### Work the census misses under a line

Death Game's polled frames read `1.02` times the census line, Lapis Wave's `1.11`, Doomsday's
`1.12`, Xain's strike `1.43`. The census's error on the same fights' unloaded frames does not
carry over (Lapis Wave's unloaded frames read `.977` of the census), so the per-fight offset is
not what parts the lines, and taking it out first is not grounded.

What the census misses on those arms is read off the retail frame runner on states written inside
the films (`LEGAIA_RAM_AT`, `retail-exec battle-cost`). Neo Star Slash's arms 5 and 6 cost retail
`956` and `1448` hblanks of work where the census priced `680` and `912`. On the runner, arm 5's
frame spends `653k` cycles in `20` calls of the table renderer `FUN_8002735C` and arm 6's `1.24M`
in `33`, and `--mode bodies` puts `20` of them on the caster's seat: PROT 0960 raises the caster's
render node `+0x42` as arm 4 hands over (`sh v0,0x42(v1)` at `0x801F7044`) and clears it in its
`0xFF` arm (`0x801F74A4`), so the card draws through the table renderer under the floor row's
clip, as a sinking body does. The port seats the caster as a floor-clipped body for those arms
(`World` capture band, PROT 0960), and the census prices the walk whole: arm 5 reads `884`, arm 6
`1106`. Arm 6's other `13` calls are an actor-list draw (`FUN_8001ADA4`, its second list) of an
actor with `+0x42` raised that the port does not seat yet. Doomsday's arms 4 and 5 run unpolled
and still read `867` and `859` against the census's `696` and `690`; the derived pricing reads
`776` and `785`, its kind-4 mesh builds (`38` a frame in arm 3, `177` hblanks on the runner)
holding most of the difference, where the leaves' line charges the pool's children at a flat
price. Lapis Wave's arm 1 reads `395` on the runner against the census's `362`; the rest of its
polled frames' `447` is the polls' own lengthening of the work. Grade `disassembly` for the
`+0x42` writes, `capture` (runner) for the counts.

### Ring builds on the films

Inside Zeto's Call Wave (`garmel_zeto_pre_call_wave`, states `104`, `404` and `560` vsyncs into
the recording) the builder runs `27` to `38` times a frame for `74` to `107` hblanks, and the
leaves read the runner's work `60` to `100` under on the frames that carry them (arm 3's unloaded
frames `447` against `516`). With the builds priced, the leaves land within about `15` of the
runner there, and Doomsday's arms 4 and 5 (`cort_evolved_card_pre_doomsday__B4`) run `33` and `16`
passes for retail's `32` and `16`, against `40` and `21`. The derived table's build price (`6386`
and `59` a segment) matches the shadow's count alone.

Under a module line the builds are what the polls' share is missing without them. On the enemy
films' fully polled frames (`6200` on the `79` line-loaded films, each paired with retail's frame
by state and ordinal) `3.2` times the leaves' work puts the frame's span on retail's vsync count
for `.634` of them with the builds and far-arm parts priced, against `.432` without, and the spans
summed run `525` vsyncs under retail's against `4446`: the arts shouts' share is the lines' too.
Filmed with both terms (Rolling Flare's body seating no record, [cast module](../cast-module.md)),
the four sets move by `-.0056` summed over `226` films with no film down past `.01`: the `110`
enemy casts `.9774` to `.9773` (Blazing Slash `-.006`, Neo Grude's Power Up `-.004`, Doomsday
`+.0025`), the `22` arts `.9814` to `.9822` (Frost Breath `+.017`), the Seru films unmoved, the
`65` strikes `.9928` to `.9926` (Cort's strike `-.008`). With the polled-leaf price as well
(`WorldToggles::battle_polled_leaf_cost`), the line-loaded enemy films read `.9797` against
`.9802` (`10` up, `4` down): Blazing Slash `+.030`, Megaton Press `+.015`, Lucifer's Cross Beam
`+.013`, Big Wave `+.013`, Orb's Heal `+.010`; Call Wave `-.046` (lone target) and `-.019` (whole
party), Spore Gas `-.007`, Astral Wave `-.006`. The polled price stays off.

Frost Breath's return (`garmel_noa_frost_breath_open`) is the arts film the builds decide. Its
`0x20` state holds two texture-`1` rings of `24` for nine frames after the shout's polls end,
`38928` cycles each on the runner (a state `396` vsyncs in: six builder calls for `108928` cycles,
four shadows among them, against four for `31072` once the rings are gone), and the `--cd-trace`
recording costs those frames `727..763` and the next `663`. The leaves price them `711..719` and
step `3` where retail runs `4`; with the builds they price over `0x2D0` and the film reads `.999`
against `.982`.

The two on against both off, one build on fresh recordings of the sets:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9870` | `.979` / `.983` | Frost Breath `+.017` |
| Monster strikes | `65` | `.9956` | `.9955` | `.988` / `.988` | Cort's strike `-.008` |
| Enemy casts | `28` | `.9808` | `.9807` | `.951` / `.962` | Doomsday `+.0025`, Shadow Break `-.0034` |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `56` to `45` of `2698`. Four strikes carry a build at
all (Cort's, Grude's, Heavy Grude's, Songi's, four to fifteen passes each): Cort's is the one that
moves, with no pass off retail's step either way. Grade `capture`.

What holds the polled price is Call Wave's line end. Its arm 2 runs retail's `58` step-`4` passes,
and the line ends within one pass of retail's (whole party) or four (lone target), against two
short by default; arm 3's image follows the pass the line ends on, a three-pass cycle of its
effect's draws (`.71` and `.79` against `.93` and `.91`). Grade `capture`.

With the builds, the HUD and the list walk under the polled price the two lines part further.
Gigaton Press (`nilboa_koru_pre_gigaton_press`) reads `.996` against `.989`, its arm 4 `318` ticks
for retail's `348` vsyncs against `297`; Call Wave on the whole party reads `.957` against `.980`,
its arm 2 `539` ticks for retail's `515` against `491` and its arm 3 `.777` against `.911`. So the
share at `3.2` runs Gigaton's frames `9%` short and Call Wave's `5%` long with every counted term
in: the lines differ by more than the terms the census lacked, and Call Wave's arm 3 follows the
pass its line ends on either way. Grade `capture`.

### Neo Star Slash arm 6

Neo Star Slash's arm 6 frame (`state_01253`, inside `gaza2_card_pre_neo_star_slash`) calls the
table renderer `FUN_8002735C` `13` times outside any body draw, each directly under the actor
render's second list (`0x8007C350`, the effect nodes) and each followed by two ring nodes' builds
(counts `6` and `12`): `13` model parts with their `+0x42` raised, which the model loop sends down
its far arm (`bne s7,zero` at `0x8001B454`), `31k` to `45k` cycles each, `222` hblanks of the
frame. PROT 0960's body writes `+0x42` only on the caster's node (`0x801F7044`, `0x801F74A4`), so
the parts' come from their own move-VM state. Walked as floor-clipped bodies, arm 6 reads
`1267..1391` against the runner's `1349` and the default's `1064..1135`. The film does not move,
its arms being table-stepped.

### Polled-leaf price on module lines

Priced at `3.2` times the leaves' work, the enemy films' fully polled frames land on retail's
vsync count on `.491` of `2561` against `.346`, the step agreement reads `.955` against `.952`,
and Neo Star Slash's cues come to `1.0`. Filmed over the `79` enemy films a line loads, the mean
reads `.9782` against `.9773` (`26` up, `21` down): Blazing Slash `+.037`, Big Wave `+.013`,
Lucifer's Cross Beam `+.012`, Orb's Heal `+.010`, but Call Wave on the whole party falls `.017`
(the arm after its line, `.77` against `.91`), Spore Gas `.008` and Megaton Press `.006`. One drop
past `.01` keeps it off by default. The arts films do not move. Call Wave's fall is not its arm
3's frames: under the toggle they run retail's steps and spans pass for pass where the default
runs its first two passes a step long. It is the arm before: in both runs the engine's line loads
arm 2's last six passes at step `4` and `6` to `8` vsyncs where retail's line has ended and its
frames run `2` to `4` vsyncs at step `3`, so arm 2 ends `4` game units ahead of retail's, and
under the toggle one pass and `5` units ahead. Arm 3 then reads on another phase of the frame
lattice. The line's end, not the share, is what holds it. With the module-line ratio at `2.9` the
same films read `.9752` against `.9774` (Megaton Press `-.160`, Death Game `-.055`, Call Wave
`-.037`), the arms under Megaton Press's line running past retail's.

### Viguro's Thunder Burst

Thunder Burst (`jou_viguro_v3_thunder_burst`) prices its `0x2B` frames `491..498` where retail's
ring reads `503..533`, and the step falls to `2` once the opening's expensive entries leave the ring.
On the runner (states `5`, `11` and `17` vsyncs in) the frames cost `481..487` interrupts out, so
retail's are the runner's plus `18..41` of interrupts; the census's counts match the runner's leaf
for leaf, and the derived pricing's `12` hblanks short of the runner are the template tick:
`46562` cycles a frame (`168` packets, the roster panels up) against the table's `23750`. Under
the HUD term (`LEGAIA_BATTLE_LEAF_HUD=1`) the frames price `500..507`, still under the `0x1FF`
rung retail's `513..533` entries cross, and the film does not move. Grade `capture` (runner).

### End of a polled frame

Over the `80` fully polled frames of five recordings (the four above and Vahn's Chain late) the
recorded cost reads the frame's vsync count right on `79` for any frame end from `28` to `40`
hblanks, and on `76` at an unloaded frame's `20`. Priced at `34` on the arts shouts' polled
frames, the arts films move by `.0004` on the mean and none gains (Tornado Flame `.917` against
`.924`).

### Console timing on the instruments

Measured with the console's timing against mednafen, which is the nearer machine for this term:

| Instrument | PCSX-Redux timing | Console timing |
|---|---:|---:|
| `audio-pcm.py` cast channel, Guilty Cross | `.8594` | `.9813` |
| `audio-pcm.py` cast channel, Zenoir | `.8549` | `.8296` |
| `retail-compare`, `cort_guilty_cross_mid_cast` image | `.966` | `.988` |
| `retail-compare`, `vera_summon_mid_cast` image | `.986` | `1.000` |

The other eight casts of the PCM channel and the other twenty-nine mednafen mid-cast stills do not
move: the channel's and the stills' seeded step outranks the arm tables on most of them. Zenoir's
fall is the arm the console reading leaves alone: mednafen runs its arm 3 at `3`, where both
tables run `1`.

Against the PCSX-Redux films the console timing is the recordings' artifact taken out, so the
films fall, and that fall is the artifact's size: the Seru films' mean reads `.8658` against
`.9065` on the default timing, the enemy casts' `.8675` against `.8949`, the monster strikes'
`.963` on both. The cue channel holds on the Seru films and the strikes. Of the five enemy casts
below, four score lower on it and Glare holds, and none of the five is a body that emits its cue
off a step-dependent test. Run on retail's `rand()` words, the console timing plays every cue the
default timing plays:

| Film | Default | Console | Console, retail's words |
|---|---:|---:|---:|
| `korb2_medusa_glare` | `1.000` | `1.000` | - |
| `retona_lip_king_kiss_of_death` | `1.000` | `0` | `1.000` (`--rand-at 0x70:4`) |
| `nivora_duel_pre_plasma_strike__7B` | `.917` | `.667` | `.917` (`--rand-track`) |
| `cort_evolved_card_pre_doomsday__B4` | `1.000` | `.917` | `1.000` (`--rand-track`) |
| `korb2_aluru_cannon` | `1.000` | `.833` | - |

The longer frames change how many passes draw before an arm's roll, so the roll is dealt again.
Kiss of Death's arm-4 roll comes up odd, the miss that keys no cue (the victim's HP stays `1133`);
Plasma Strike's hits key other cues (`0x4A`, `0x60` and `0x61` where retail keys `0x0C` and
`0x249`); Doomsday keys two more in arm 6 (`0x62`, `0x10`). Aluru Cannon keeps all six cues, and
one, `0x56` in state `0x2C`, lands `7` ticks off retail's where the score allows `6`: a cue on a
pass the films place on PCSX-Redux's lattice. Glare's cue holds its pass. So the cue losses are
the deal and the pass lattice, both the harness's to seat, and not a defect of the timing. On the
default timing each film reads the base engine's score and the cue ratchet passes on all three
sets.

## Arm step table

### Cost tails

Read frame by frame off the recordings' `cost` column, Gimard's arm 6 is sixteen clamped frames,
while its cast line still loads, and then frames under `0xF1`: the ring walks `4`, `3`, `1` from
those two costs, where one modal `1` ran the arm half again as many passes. Ozma's arm 21 costs
the clamp for `23` frames and `674`..`712` hblanks for the other `55`; Nova's arm 16 and Meta's
arm 15 fall as their effect leaves the frame, Terra's arm 3 climbs as its vortex fills it,
Gimard's arm 4 opens on one frame under the clamp, and Barra's arms 6 and 7 sit on a rung's edge
and cross it now and then.

Read at step `1` only, Gilium's `0x95` film reads `.9639`; at every step it reads `.9864`, Jedo's
`.9570` against `.9560`, and no other Seru film moves. Iota's arm 3 and Barra's arm 3 open on such
a frame (`258` and `522` hblanks where the first row read `171` and `143`); read on the stale
entry, Iota's arm runs a second step-`1` pass where retail's runs `2`, `43` passes for `42`, and
the plain film's stream leaves retail's words at arm 4. It is the summon band's reading of what
`CAPTURE_ARM_READ_TAILS` holds for Kiss of Death, and the same kind of measurement as the table:
one emulated machine, one fight. With it the engine's arms run retail's pass counts through the
band (Gimard's arms 2..6 `64`, `1`, `9`, `8`, `99`, as the recording), and since each pass draws
the frame driver's `rand()`, the plain film's stream stays on retail's words as far as the counts
hold ([the pass counts](../../tooling/cast-sequence-oracle/seru-set.md#the-bands-pass-count)).

hand rows that skip the own-entry read stand a pass off in a third of the arms (Juggernaut's arm
25 drops to `3` on its `31`st pass where the recording drops on its `30`th, Spoon's arm 4 ends on
`3` where the recording's last frame reads `4`), and each one parts the plain film's step from
retail's for the rest of the arm. Regenerated, the Seru set's plain image mean reads `.9882`
against `.9811` on the hand rows (Barra `.982` against `.939`, Palma `.998` against `.961`,
Juggernaut `.995` against `.970`, Ozma `.983` against `.958`, Spoon `.990` against `.971`), level
with the same films on the recordings' own steps, and the sustained camera error reads `1.8`
pixels against `2.6`. Shifting every row a pass later reads `.959`.

Megaton Press's arm 5 costs `335`..`356` hblanks (rung `2`) from its tenth frame under a step of
`3`; pushed as `3`, the ring holds `3` sixteen passes into arm 6, where retail's drops on its
fifth frame, and the stream reaches arm 9's rock deal eight words behind. The generator reproduces
Fatal Decision's arm 4 and 6 rows and Evil Seru Magic's arm 24 rows, the hand-fitted ones, to
within a pass. Over the 29 enemy films whose casts the rows reach, the image mean reads `.9427`
against `.9322` without them, with every cue held: Megaton Press `.933` against `.802`, Mystic
Shield `.982` against `.919`, Rogue Thunder `.903` against `.865`, Green Slime's Divide `.987`
against `.970`, Guilty Cross `.998` against `.985`.

The summon band's opening, priced off the ordinary row: Gimard's arm 2 runs `49` frames where
retail's runs `64`, one frame-driver `rand()` short on each.

### Full-party arms

Six full-party recordings (Gimard, Barra and Gizam on `battle_kor_spoon_strike`; Zenoir, Barra and
Iota on `battle_tower_swordie_strike`) against the lone caster's: every clamped arm reads the
same, most arms under the clamp `0`..`25` hblanks more, and four `29`..`135` more (Barra's arm 3
`338` to `473` and `423`, its arm 4 `231` to `274` and `272`, Gimard's arm 6 `182` to `211`,
Iota's arm 3 `77` to `110`). Where that crosses a rung the pass count parts: Barra's arms 3, 4, 6,
7 and 8 run `25` / `33` / `92` / `79` / `60` engine passes for retail's `22` / `29` / `88` / `72`
/ `52`. A flat lift of the frames on a rung's edge would be wrong on Zenoir's arm 7, an edge run
that reads `3` on both, and the engine's own seats cannot gate it: all three members stand hidden
through the band.

Priced by the retail runner (`retail-exec battle-cost --mode parts` and `--mode spans`) on states
from inside Barra's arm 3, the lone caster's (`party_basic_attack_vs_gobu_gobu`) and Gala's on
`battle_kor_spoon_strike` link the same primitives and call every routine as often, except inside
the actor-list tick `FUN_8002519C`. Two more members and a second monster are `8` to `9` hblanks
of interrupt-free work a frame. A voiced arm stretches it: a `--cd-trace` recording of each cast
reads the stop watch's polls at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so the
frame's work is about a third of its cost. Read that way, the work runs `84` / `95` hblanks a
frame on arm 4 (lone / full) and `218` / `224` on arm 6, and the costs `235` / `277` and `610` /
`630`. The expensive arms are the voiced arms whose small work term the stretch carries across a rung.
Arm 3's first frames add the fight's stage besides (the kor walls link `134` primitives on leaf
`0x80045584` where `map01`'s sky links `42`), which is the stage, not the party. On a console the
polls take about `.065` of the CPU ([the stop watch](frame-cost-cd.md#the-cd-stop-watch)), so
there a full party adds about the bare work.

### Arms past their recording

Gimard's arm 12 on `battle_kor_spoon_strike` runs `173` frames, its tail at step `2` (about `278`
hblanks). The lone arm closes after `67` frames on one `209`-hblank frame, and that row stands for
every later pass, so the engine runs the full-party tail at step `1`: `248` passes. Without that
row the arm runs `165` passes and the film reads `.806` against `.808` (its arm 12 is held by the
camera and the damage roll, not the count); taking every arm's closing frame off the rows costs
Gola Gola's lone film (`.955` against `.994`), since the closing entry carries into the next arm
through the ring, so the rows keep it.

The full-party Zenoir recording (`battle_tower_swordie_strike`) spends `11` vsyncs on its seek arm
and its ring reads `3` for the sixteen frames behind, on arm 3's own `164` hblanks, where the
full-party Barra recording holds `3` vsyncs and runs on at the close-up's `2`. Without the entry
the engine ran the tower cast's arm 3 for `103` passes against retail's `76` (`84` with it), and
the mednafen stills `zenoir_summon_mid_cast` and `slippery_summon_mid_cast`, which stand behind
such a hold, landed a pass off (camera `.991` and `.999`).

### Gates on a coarser step

A corpus replay gates on a word and lands on a pass, so a coarser step moves the frame it lands
on. `vera_summon_mid_cast` gates on fade age `70` and arm 3: without the table it stops at tick
544 on step `2`, with it at tick 546 on arm 4's step `4`, the same fade age one pass on (`.969`
with the table against `1.0`). `gimard_burning_attack`'s gate is the walk yaw in arm 11, and at
step `4` a pass moves it by 192 (`.73` against `.863`). Retail's own ring reads `4` there, so the
table's value is right. That the replay's lattice is what moved is the reading of both falls, not
a measurement of Gimard's; emptying the row restores both.

What Gimard's late arms hang on is the pass count ahead of them, not their own step. Off retail's
pass counts the film (`scripts/ci/cast-sequence.py --spell 0x81 --state
party_basic_attack_vs_gobu_gobu`) reads arms 10, 11 and 12 at `.869`, `.770` and `.946` on the
engine's steps and the same on retail's (`--retail-steps`), with the burn puffs in other places:
their jitter is a `rand()` deal, and the stream reaches the arm on another word. With the invoke
state and the arms ahead running retail's pass counts the film ends every arm on retail's seed
word and reads `.982`, `.984` and `.975`
([settled](../../reference/re-settled-threads/battle.md)).

### Kiss of Death

Kiss of Death's recording (`--retail-parts`, `battle_map01_lippian_kiss_of_death_mid_cast`) holds
it: arm 5, the victim alone at `2` by its table, runs `3` for `45` vsyncs and then `2`; the engine
runs one pass of `4` and fifteen of `3`, and the Kiss films' step agreement with retail reads
`.94` against `.89` on the table step alone. Gimard's arm 6 gains its `3` band (`45` vsyncs
against retail's `46`). Over eighteen recorded casts (twelve enemy casts, six summons) the frame
means hold (`.8863` against `.8861`).

Kiss of Death's arm 4 runs its last passes at `3` because the frame's cost drops from the clamp to
about `595` (the recording's `cost` column) while no effect part changes: the line's CD-XA read
stops loading the frame, at vsync `445` on this recording and `448` on Lip King's, `444` after the
line's start (the drive word's clear on a `--watch` recording). Gimard's arm 6 opens on `64`
vsyncs of `4` the same way and keeps its table step.

### Arm costs on the Seru films

Run through the ring, the cost carries a clamped arm's `4` into the cheaper arm after it for
sixteen frames and lets an arm whose frames sit under the clamp (Ozma's arm 21, Iota's arm 11,
`704` and `598`) fall to `3` as retail's do. Fed through the ring as the frame's cost over the 29
Seru films, step agreement reads `.889` against the table's `.895` and the frames `.862` against
`.869`; taken as the arm's step (`step_of_cost` of the median, the cost left in the ring) it reads
`.882` and `.864`, and Odd Dimension falls to `.577` against `.710`. The table stays. The opening
arms read `1` on a lone caster where the table leaves the ordinary `2`, which moves the summon's
CD-seek hold, and an arm the cost lowers to `3` re-deals what its passes seat. Iota's arm 4 costs
the clamp where its step column reads `1`, so arm 5 opens on `4` as retail's does, and the film's
arm 5 reads `.633` against `.400`.

### Arm ramps on the two emulators

On PCSX-Redux Cort's Guilty Cross (`chitei2_cort_pre_guilty_cross`) opens arm 1 at step `3` and
runs `4` from its second pass on the clamp; the Mednafen state the PCM channel replays
(`cort_guilty_cross_mid_cast`) holds its arm-1 ring at `626..668`, step `3`. Zenoir's arm 5 opens
`1`, `3`, then `4` on PCSX-Redux (`party_basic_attack_vs_gobu_gobu`), where the Mednafen state
already reads step `3` in arm 3, which runs `1` on PCSX-Redux. Taking an arm's step on its own
first pass hides that by accident.

A replay's stretched frame (`World::stretch_battle_frame`) keeps its step for the pass after it:
the ring's pending step waits for the stretch to settle. Taken on that pass, it undoes the
stretch, the drive stretches again every pass, and Guilty Cross's replay runs frames of `2`, `3`
and `4` vsyncs in turn until its gate.

Neither Ozma (`.635`) nor Odd Dimension (`.710`) loses its film to the step. On retail's own steps
(`--retail-steps`) they score `.632` and `.724`. Ozma's arms 6 to 20 already match retail's step
on every game-clock vsync, its slow frames are paired by the game clock, and its arms 7 to 9 score
`.35` to `.46` on what they draw; Odd Dimension's low arms 5 to 7 run no slow frame at all.

### Cadence scores

Astral Wave's recording brightens one frame after the landing pass. A `--fx-spawns` recording of
Zenoir's Fire Claw holds the flight's `0x11`, the landing's `0x11` and then the victim's `0x0B` on
the landing pass; held back with the nodes, the port seated the puff first, and every later child
slot and `rand()` draw of the burst parted from retail's.

With the effect-pool walker moved behind the pass (with the effect scene-graphs) it lifts the Tail
Fire rays (`battle_gimard_tail_fire_a` `.816` against `.801`) and drops the summons
(`nighto_summon_mid_cast` `.858` against `.984`, `swordie_summon_mid_cast` `.863` against `.937`).

Armed on the storing pass, the close-up cuts to TR z `2097` where retail's films ease `2963`,
`2877`, `2681`; framed as retail frames it the walk matches the films value for value and the
lone-caster `0x33` segments read `.85` against `.75`. With the replay's yaw counter pinned whole,
every pass frames `rim_elm_gimard_victory` four units round (`image` `.821`, against `.887` pinned
short).

Measured over every battle state against the per-vsync run of the same build, the retail-disc rows
that read higher on the cadence are `theeder_summon_mid_cast` `image` `.994` against `.880` per
vsync, `gimard_burning_attack` `.846` against `.817`, `juggernaut_summon_mid_cast` `1.000` against
`.981`, `gimard_summon_start` `.998` against `.981`, `battle_gimard_tail_fire_b` `.910` against
`.897`, `battle_melee_hit_spark`, `gizam_summon_mid_cast` and `horn_summon_mid_cast`, and `camera`
on `gimard_burning_attack` (`.999` against `.963`). The summon close-ups read the body pair the
last pass drew, as retail's do, once the pair averages the stream's own parts
([battle-action](../battle-action/port.md#where-an-action-leaves-its-combatants)). Three
alignments of the replay hold the rest on retail's frame:

- **A capture-band module arm on retail's lattice.** A directed module's countdown and the
  caster's clip move in whole passes from the arm's start, and retail's mixed steps can leave them
  half a pass off that lattice (Guilty Cross: arm-1 word `456` and Cort's cursor `142` against the
  replay's `464` / `448`). The drive stretches one pass of the arm a step longer
  (`World::stretch_battle_frame`) so both land on retail's
  ([retail-compare](../../tooling/retail-compare/battle-drive-capture.md#placing-a-capture-inside-a-state)):
  `cort_guilty_cross_mid_cast` `.960` against `.952` unstretched.
- **The walk taken back over its passes' own steps.** Burning Attack's history is the `0x2BC`
  clamp and its passes run step `4`, so the displayed frame's walk-yaw gate stands eight vsyncs
  back on the cadence, not twice the history's step `3`.
- **The homing landing's pass** (above): Tail Fire's popup and its victim's reaction stand a pass
  late without it.

The retail-disc rows that still fall are within a few blocks. `freed_summon_mid_cast` reads `.994`
per vsync and `.988` on the cadence: at the pass grid's gate tick the close-up trails its target
by a unit more, and the rays' and Gala's edges shift with it. `battle_noa_miracle_art_combo` falls
`.003`, and `cort_guilty_cross_mid_cast`, `cort_evolved_final_crisis_mid_cast`,
`battle_gimard_tail_fire_a`, `vera_summon_mid_cast`, `rim_elm_gimard_seru_capture_before` and
`nivora_duel_mid_blazing_slash` fall `.002` at most.

On the patched-disc rows `shiny_refactor_gimard_plus35` (`.930` against `.948` per vsync),
`delilas_gi_spirit_streaks_v2` (`.940` against `.956`) and `shiny_refactor_gimard_levelup` (`.835`
against `.847`) fall, and the `battle_gaza2_park_0x19` trio loses its frame: the image child's
drive parks in `0x5A` short of the phase on the cadence.

Taking the displayed frame (the gate's tick less the two-frame display lag) for every capture on
the cadence does not help: on the replayed casts the summon flash moves off retail's
(`juggernaut_summon_mid_cast` `.788`, `freed_summon_mid_cast` `.023`).

### Gimard's arms in two fights

Gimard's arm `12` runs `67` passes there and `97` in Gaza's second fight, where the table gave
`73`. Two fights' `--cd-trace` recordings read `186211` to `186311` hblanks from `CdlReadS` to
`Pause`, and the law gives `186394`. Retail against the port, passes and the vsyncs they last:

| Arm | Gobu Gobu, retail | Port | Gaza, retail | Port |
|---|---|---|---|---|
| `2`, before the line | `64` in `64` | `64` in `64` | `33` in `64` | `38` in `66` |
| `4`, the line's cue | `10` in `66` | `10` in `63` | `10` in `75` | `10` in `66` |
| `6` | `100` in `180` | `99` in `180` | `103` in `180` | `99` in `196` |
| `10` | `25` in `96` | `25` in `96` | `25` in `96` | `25` in `96` |
| `11` | `17` in `77` | `17` in `77` | `16` in `74` | `16` in `73` |
| `12` | `67` in `293` | `67` in `287` | `97` in `306` | `83` in `290` |

On the Gobu Gobu fight the port draws retail's `rand()` words through all `677` passes of the
film, as it did on the table read from that film. On Gaza's the cheap arms sit a few hblanks over
the step-`2` edge where retail's sit under it. This is the remaining difference on arms `2` and `12`.
