# Frame step: the leaves' rules and the fitted prices

Part of [battle stage and camera](../battle-stage-camera.md): the leaves' rules, unit pricing, the backdrop share, the walker's cycles, the second blank and what the fitted prices trade.

## The leaves' own rules

The census's float rules drop about `500` primitives a
full-party frame that retail's dispatcher transforms whole, and never send a body's
primitive to the off-screen test. Under `WorldToggles::battle_census_retail_culls`
(`LEGAIA_CENSUS_RETAIL_CULLS=1`), and always under the derived pricing, the census decides
each primitive as its leaf does, on the GTE's integer corners (`IR1` / `IR2` clamped, `SZ3`
clamped, the `H / SZ` quotient capped at `0x1FFFF`, the screen pair truncated to
`-0x400..=0x3FF`), so a corner at or behind the eye projects as it saturates instead of
dropping the primitive:

| Leaf | Winding | Then |
|---|---|---|
| A triangle, kinds `14`, `16`, `18` | kept on `NCLIP >= 0` | the near floor, then the off-screen test on every word |
| Kind `12` (`0x800448B0`) | kept on `NCLIP >= 0` | the near floor; no off-screen test |
| A quad, kinds `15`, `17` | kept on the first half's `NCLIP > 0`, else the second's `< 0` | the near floor, then the off-screen test on every word |
| Kind `13` (`0x80044A3C`) | as kinds `15` / `17` | the near floor; no off-screen test |
| A kind-`19` quad | kept on the first half's `>= 0`, else the second's `<= 0` | the off-screen test under a word carrying `0x40`, then the near floor |

A double-sided word masks `NCLIP` with `0x7FFFFFFF` before the test, so it never reads
negative and a strict quad still drops a half of zero area. The near floor is `OTZ < 0x10`
on `ZSF3 * sum SZ >> 12` (`0x155`) or `ZSF4 * sum SZ >> 12` (`0x100`) at the battle's shift
`2`; none of the words read on Medusa's strike carries the far-corner bit `0x10` (bodies `0x00` / `0x04`, the
backdrop `0x40`, the shadows `0x8A`). Disassembly: the leaves at `0x80044C14` (`bltz` at
`0x80044CBC`, the near test at `0x80044D68`, `jal 0x80044798` at `0x80044D80`),
`0x80044DC8` (`blez` / `bgez` at `0x80044E78` / `0x80044EAC`, `jal` at `0x80044F48`) and
`0x80045584` (`bltz` / `bgtz` at `0x80045634` / `0x80045668`, the `0x40` test at
`0x800456EC`, the near test at `0x8004570C`).

Held against the runner's per-fate counts (`retail-exec battle-cost --mode fates`) on
twelve monster-strike states, each played on in both and read by action state (the median
frame of each band, the engine's from the film's `units.csv`), summed over the bands:

| Count | Stage linked / off-screen / culled | Bodies linked / off-screen / culled |
|---|---|---|
| Retail | `4938` / `14442` / `13712` | `70218` / `11497` / `63509` |
| The leaves' rules | `4578` / `14406` / `13699` | `70333` / `10558` / `62794` |
| The float rules | `4409` / `11481` / `16802` | `71735` / `0` / `71963` |

On the strike bands themselves (`0x1E..=0x20`) a body's three counts land within a few
primitives of retail's; the Done band moves more, where the engine's and retail's frames
stand on different shots. Grade `disassembly` for the rules, `capture` (runner) for the
counts.

On those counts the four film sets read (image, cue, camera, step-right; the key rms in
hblanks), the census line and the derived pricing each on the float rules and on the
leaves' rules:

| Set | Census, float | Census, leaves | Derived, float | Derived, leaves |
|---|---|---|---|---|
| Party arts | `.9454` `.998` `1.46` `.938` `35` | `.9317` `.998` `2.19` `.875` `51` | `.9457` `1.0` `1.78` `.953` `38` | `.9467` `1.0` `1.91` `.953` `39` |
| Enemy casts | `.9513` `1.0` `2.50` `.767` `116` | `.9431` `1.0` `3.36` `.698` `126` | `.9440` `.990` `2.18` `.772` `118` | `.9518` `1.0` `2.11` `.772` `118` |
| Seru casts | `.9721` `1.0` `5.91` `1.0` `35` | `.9721` `1.0` `5.91` `1.0` `43` | `.9721` `1.0` `5.91` `1.0` `15` | `.9721` `1.0` `5.91` `1.0` `15` |
| Monster strikes | `.9847` `1.0` `.35` `.981` `29` | `.9720` `.999` `.75` `.883` `50` | `.9830` `1.0` `.58` `.942` `32` | `.9808` `.999` `.61` `.942` `33` |

The step agreement over all four reads `.960`, `.935`, `.956` and `.962`. The census line
loses on every set with retail's counts under it: its `.200` a link was fitted on the float
rules' counts, and a one-price refit on the leaves' counts reads no better (arts rms `38`
against `29`): what retail spends is not one price a link. The census therefore prices the
leaves' counts unit by unit ([below](#priced-unit-by-unit)). The derived pricing on them takes the enemy casts (image over
the line's, every cue, camera `2.11` against the line's `2.50`, Kor's Gaza's Astral Slash at `1.0`,
Zenoir's Fire Claw at the line's `.9165`, Rogue Wind's `.9327` against `.9312`), the
arts' image and cues, the Seru frames and the overall step agreement, but not the strikes
(image `.9808` against `.9847`, a cue, camera `.61` against `.35`) or the arts' camera.
Its strike bands read retail's counts, and their frames price within a few percent
either side of the recordings' (Devil Pump's `0x1F` `629` against `643`, Orb's `698`
against `679`, Ironman's `658` against `670`); the Done band (`0x51`) still reads `16`
hblanks under. So it stays opt-in.

## Priced unit by unit

On the leaves' rules the census's count is retail's: over
Tri-Somersault's and Gala's Chain's `--gpu-cost` recordings its linked primitives land
within `20` of the GPU table's on every frame, where the float rules run `-55` to `+310`
apart as the shots close in (Tri-Somersault's camera pulls in over frames `1514..1521` and
retail stops drawing some `440` body primitives off screen; the float rules, which send no
body primitive to the off-screen test, keep all but `110`). What the frame costs is then
read per unit: `frame_clock::leaf_frame_work` prices each primitive by fate and topology
(about `.13` hblanks linked or off screen, `.03` to `.05` culled), each dispatcher object
(`.6`), each ghost draw (`.7` over its primitives), each visible grid cell (`.29`), each
swept-band packet (`1.26`) and ground-shadow packet (`.44`), with the effects' tick price
(`World::battle_frame_tick_cost`) scaled by `.43` (`LEAF_TICK_MILLI`), over a base of `34` and `74` more while the ground grid draws
([the share is the grid's walk](#the-backdrop-share-is-the-grids-walk)).
The constants are a least-squares fit on the unpolled census-priced frames of the arts,
strike and enemy film sets against their PCSX-Redux recordings. With each set held out of
the fit in turn, the frame cost reads rms `24` / `14` / `30` hblanks against the one-price
line's `30` / `27` / `39`, and the step right on `.956` / `.982` / `.920` of frames against
`.926` / `.967` / `.905`. Grade `capture`; the per-unit prices are a fit, not instruction
counts (the derived pricing holds those).

Refitted on the census of the frame each pass draws ([the census](frame-cost-census.md#the-census)), the same
units read held-out rms `26.0` / `18.2` / `35.6` against the constants' `24.8` / `17.3` /
`34.8` over the arts, strike and enemy films, and no census unit left out of the line (bodies,
ghost objects, builds, segments, near-floor drops, off-screen stage primitives) correlates
with the residual past `.13`: the constants stand, and the knife-edge frames (Dragon Fangs'
lone-ghost pass `745` against `716`, Caruban's close shot about `20` over, King Frog's ghost
frames over `0x2D0` where retail's sit at `711..719`) are the line's noise, not a missing unit. The derived
pricing on the same census splits them: Caruban's strike reads `.986` against `.939` on the constants and Zeto's
Poisonous Bubbles `.988` against `.904`, Dragon Fangs `.776` against `.893` and King Frog's strike `.888`
against `.926`, so it stays opt-in.

It is what lands the Super Arts' edge frames on retail's step together: Tri-Somersault's
one-ghost frame `1521` prices `707` (retail `692`, the line `721`), Gala's Chain's commit
pass `719` (retail `717`, the line `723`), Dragon Fangs' two-ghost frames `709..717`
(retail `685..707`, the line `724..734`). Port: `WorldToggles::battle_census_retail_culls`,
on by default (`LEGAIA_CENSUS_RETAIL_CULLS=0` restores the float rules and the line). Against the
float rules the film sets read: arts `.9656` against `.9517` (Tri-Somersault `.939` against `.817`, Gala's Chain
`.992` / `.994`, Vahn's Chain `.966` / `.982`, Dragon Fangs `.890` against `.868`), strikes
`.9882` against `.9849` with none down (Kemaro `.970` against `.897`, Mush Mush `.953` against `.897`),
enemy casts `.9634` against `.9620`.

## A short party

The leaves' constants stand on full parties, so their intercept holds three
members' work that no counted unit carries: each seat's actor pass through the tick walk
`FUN_8002519C`, its share of the frame driver `FUN_80046A20` and its HUD row in the template
tick `FUN_8004DA00`. The retail interpreter reads those at `16231` / `11752` / `6969` cycles
on a lone Vahn (`battle_rikuroa_party_vahn_chain_open`) and `34671` / `18446` / `9484` on a
full party (`battle_jou_party_vahn_chain_open`), `13825` a member. Unpriced, every film of a
one-member party read `11` to `12` hblanks over retail on its unloaded census frames, against
`1.2` on full parties, and the Rikuroa Caruban fight crossed the `0x1FF` rung six passes ahead
of retail's. The leaves take the empty seats off (`frame_clock::leaf_party_shortfall`,
`WorldToggles::battle_leaf_party`, on; `LEGAIA_BATTLE_LEAF_PARTY=0` restores the full-party
intercept). On the films of short parties it trades: the enemy casts' step agrees with
retail's on `.945` of frames against `.929` (Blazing Slash's capture band `.94` against `.78`)
and their camera reads `2.27` px against `2.33`, while the monster strikes read `.969` against
`.996` and Caruban's strike reads `.916` against `.940`: its frames straddle the `0x1FF` rung
(retail `490..540`), and the full-party intercept had held one retail spike's sixteen-frame
step. Image means move `.0005` or less. The walker priced at its own cycles takes that spike back
([below](#the-walker-at-its-own-cycles)). Grade `capture` (runner) for the cycles, `capture`
(films) for the offset.

## The backdrop share is the grid's walk

In short: the fitted prices add a flat amount to any frame that draws the battle backdrop, and the work that amount pays for belongs to the ground grid alone, so a frame that draws the backdrop without the grid is priced too high. The leaves' `74` hblanks over the base were fitted
on a flag that read "the backdrop pair or the ground grid draws". What the share pays for is the
grid: `FUN_801D02C0`'s first pass transforms every one of its `28 x 28` cells before it culls
any, which the retail interpreter counts at `145452` cycles a frame, `68` hblanks
(`derived_cost::GRID_FIXED_CYCLES`), and `FUN_8001D058` skips the whole routine while bit 3 of
`0x1F800394` is clear. The pair's own primitives are priced by their fates like any other.

The two gates part on a Super Art's slow-motion return: the grid's gate closes with the solo
clip and the pair goes on drawing while its depth cue fades. `--cd-trace` recordings of the
arts films (each engine pass on the recording's step, `--retail-steps`) read those frames
apart from the rest. Over the `356` fully polled frames that draw the grid, retail's frame cost
is `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `3.20` on the
frames that draw neither the grid nor the pair. On the `17` frames of Dragon Fangs, Heaven's
Drop and Super Ironhead that draw the pair without the grid it is `2.78`: the leaves read them
about `50` hblanks over. The derived pricing, which charges the grid's walk to the grid, reads
`3.12` on all three classes.

Port: the leaves charge the share while the grid draws
(`WorldToggles::battle_leaf_grid_walk`, on; `LEGAIA_BATTLE_LEAF_GRID_WALK=0` restores the
flag over both); a frame under a module's scanline wash carries the share either way. Dragon
Fangs' return then runs its polled passes on retail's lengths (`4`, `5`, `5`, `6`, `6`, `6`, `6`,
`7` vsyncs, and the `7`-vsync frames after them, where the flag over both runs each a vsync
long), and the arts films
read `.9834` against `.9817`: Dragon Fangs `.939` against `.923`, Heaven's Drop `.987` against
`.973`, Super Ironhead `.995` against `.985`, none down by more than `.0005`. Grade
`disassembly` for the gate and the walk's cycles (runner), `capture` for the ratios and the
films.

## The walker at its own cycles

The leaves price the effect pool at the flat `1.6` hblanks a live
child, scaled with the move-VM parts by the fitted tick weight (`.426`). A retired child costs
nothing there, and on a breath it is the dearest branch the walker takes: retiring a child zeroes
its wait and count, but the advance loop tests the wait alone, so retail steps on through the
`efect.dat` bytes after the batch ([what a pool child costs](frame-cost-census.md#the-derived-table)). Inside
Caruban's Fire Breath on a lone Vahn (a recording's state at vsync `132`, `retail-exec
battle-cost --mode parts`) `506` overrun advances of seventeen retired children cost `75751`
cycles, `35` hblanks of a `549`-hblank frame, while the census reads the runner's primitives within
a few (`474` / `740` / `1203` triangles against `473` / `735` / `1209`). The flat price reads the
breath's flame frames `30` to `70` under retail's, and the `--retail-steps` film runs step `2` where
retail runs `3` through most of the flame. Under `WorldToggles::battle_leaf_walker`
(`LEGAIA_BATTLE_LEAF_WALKER=0` restores the flat price) the pool is priced by the branches the
walker took since the last priced pass at the retail walker's own cycles
(`frame_clock::leaf_walker_work`, `derived_cost::walker_cycles`), less the call and the one sweep
every frame makes, which the leaves' base holds; the parts keep the fitted weight. These are
instruction counts, not a weight, so nothing is fitted. On the recordings' own steps the model
reads retail's step on the enemy films' passes `.990` against `.987` on the flat price (`45` films; the `0x2B` band `.952`
against `.922`, Caruban's breath `.862` against `.731`, Ironman's Jagged Earth `.977` against `.989`), the monster
strikes' `.998` against `.996` (`65` films; three passes off retail's step against twelve, Caruban's strike
`1.0` against `.973`, Frog's `1.0` against `.914`) and the arts' `.997` against `.996` (Noa's Chain `1.0` against
`.939`, Heaven's Drop `.986` against `.995`). Caruban's strike is the short party's lost pass: its frame
`527` that holds retail's step at `3` for sixteen frames is the walker's overrun advances landing
on a heavy keyframe decode, which the full-party intercept had covered by pricing every frame high.
The films the walker costs are knife edges, and the walker's count is not what parts them.
Run from states inside Ironman's Jagged Earth (`LEGAIA_RAM_AT`, `--hit-trace`), the retail walker
costs `33.4k`, `45.7k`, `41.2k`, `36.8k` and `32.3k` cycles over the cast's last five priced frames
(`0x2B` to `0x2E`) and the port's count prices `34.0k`, `46.3k`, `41.9k`, `37.4k` and `33.0k`. The
pass that parts sits on the `0x1FF` rung: retail's `507`, the port's `512` with the walker, `500`
with the flat price, which the leaves' base had read seven under. Heaven's Drop's `0x20` passes
part the same way at `0x2D1`, where retail's ring clamps (`0x2BC`) and the port prices a few
hblanks past the raw edge, and so does Nighto's Eye Beam (`jou_nighto_v3_eye_beam`, `.921` flat
against `.915` with the walker): a Done-band frame retail ran at `714` prices `720` flat, which
reads step `3` like the clamp, and `724` with the walker, step `4`. All three are the fight's offset ([below](#a-fights-offset-is-the-price)),
read one way by the flat price and the other by the walker's own.

<a id="a-fights-offset-is-the-price"></a>

## A fight's offset is the price, not the count

On retail's own frame steps (`--retail-steps`,
[the cost model on retail's trajectory](../../tooling/cast-sequence-oracle/strict-score.md#the-cost-model-on-retails-trajectory))
the leaves' pricing reads `34` enemy films' unloaded census frames at rms `13.7` hblanks (each film
weighted alike, Death Game's capture band left out), and that splits into an offset per fight
(rms `8.8`, from `-12` to `+26`) and the frame-to-frame spread inside one (rms `10.4`). No census
unit the leaves leave out reads the offset: the bodies, their objects, the ghosts' objects, the
kind-4 builds, the near-floor drops and the party's size, fitted over the residual with each film
held out in turn, read `14.0`.
Zenoir's Fire Claw is the plainest case. Its opening `0x2B` shot costs `495..510` a frame on retail
and the leaves price it `15` to `22` over, across the `0x1FF` rung. Run from the film's own
state (`battle_garmel_zenoir_fire_claw_mid_cast`, `retail-exec battle-cost --mode parts`), the
dispatcher's counts are the census's within a few primitives: `564` / `216` / `942` triangles linked, off
screen and culled, `828` / `290` / `664` quads, `80` objects and two ghosts against the census's
`568` / `214` / `940`, `827` / `289` / `666`, `80` and two. The runner's frame is `473` hblanks
with interrupts out, `495` with them, retail's. So the offset is the per-unit price on this
fight's mix, and the derived table, retail's own per-unit counts, reads it too (`+18`): its class
means put the primitives `15000` cycles over the runner's leaves here (a kind-`19` bank-`2` quad
links at `207` cycles against the class's `230`), and its fixed terms (the frame base, the body
draws, the template tick) another `26000`. Grade `capture` (runner) for the counts, `capture`
(films) for the offsets.

## The second blank's gap

A ring entry counts the hblanks from one `VSync` return to the
frame's end, interrupts in, and a vertical blank's interrupt is a step in it, not a slope.
Over the arts and strike recordings (`87` films, every frame's entry) no frame costs `514`
to `526` hblanks, bar five strays, with five to twenty frames at every value from `480` to
`513` and from `527` up: the second blank lands `514` into the window, `263 * 2` less the
dozen hblanks the blank the frame opened on had already spent before `VSync` stored its
base, and its handler adds the thirteen the gap is wide (`derived_cost::VBLANK_IRQ_CYCLES`
reads the handler alone at `11.6`). The first blank opens a gap of its own: bar five strays
no entry of the arts, strike, enemy and Seru recordings stands in `252..=262`, so it lands
`252` in and its handler takes eleven.

The `0x1FF` rung stands three hblanks under the gap, so the gap moves no step on its own: a
frame of `511..513` is the only step-`3` frame that has taken one interrupt. Frog's strike
(`map01_frog_strike`) is the film that sits on it. Its return frames cost `509`, `509`,
`513`, `532`, `532`, `527`, `512`, `528`: a work of `509..519` with the second interrupt on
the frames past `513`. The census prices them `508..511`, three to eight hblanks under, and
a term worth two hblanks either way decides the step: the HUD term takes two off (the
strike's HUD links `77` packets on the port and the interpreter's template tick costs `67`
packets' worth, both under the level the intercept holds) and the film falls `.022`; the list
walk puts four back over the thirteen live parts of those frames, where the interpreter
reads the walk `FUN_8001ADA4` at `35832` cycles against `4518` with none live, `1.12` hblanks
a part.

Taking the step out of the leaves' line was tried and is not the port's. A line fitted
across the gap holds the interrupt as a slope, so in principle it reads a few hblanks over
just under `514` and under just past `527`; put back as a step through the middle of each
stretch (`263` hblanks a field), the `--retail-steps` films read the strikes' frame rms
`10.6` hblanks against `11.0` and their offsets `6.4` against `6.6`, the arts' `13.4`
against `13.2`, and Frog's frames go six further under the rung (`.940`). The per-fight
offset is larger than the term. Grade `capture`.

## What a blank's handler adds

The interrupt time inside a pass is close to fixed. Timed
interrupt by interrupt in the retail interpreter (`retail-exec battle-cost --mode irq`,
[a pass's window and its interrupts](../../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)),
a blank's handler costs `5.9` hblanks on a sound tick that dispatches nothing and `7` to `24`
on one where the sequencer runs events, and a fight's mean sits at `6.2` to `7.5`. Priced at a
flat `6.0`, six of the `2600` passes of the `65` strike states change step. Against the
PCSX-Redux recordings of the same fights the entry runs a flat level over the interpreter's
(about ten hblanks a blank the pass spans, sd about one a fight), the pad exchange and the DMA
interrupts the interpreter does not take. So neither the sound tick nor the level is the
per-fight offset: the census's work is. Grade `capture`.

## What the leaves' fit holds

Two terms retail's own leaf costs name stay out of the leaves'
pricing, because each moves frames the fit has already priced. Each primitive priced
on its own leaf over its class's mean (kind `17`'s quads link at `292` cycles against the class's
`230`, kind `19`'s at `236`) puts the arts films' unloaded frames `10.2` hblanks over retail
on `--retail-steps`, against `6.6` on the class means, and takes Tri-Somersault and Vahn's Chain off retail's step; the
derived table reads the same (`11.6` against `7.9`). Its fixed terms were measured beside the class
means, so a per-leaf price needs them measured again with it. A ghost's kind-`18` / kind-`19`
primitives priced on handler bank 2's leaves (`0x800457C4` / `0x80045988`, a quad `28` cycles under
bank 1's) put the arts' ghost frames `9.5` hblanks under retail, against `3.2` under on bank 1's, where
Zenoir's ghost frames read over: the fitted ghost unit (`.717` a ghost draw) already holds the
difference, and only on the average fight. Grade `capture`.

## Retail's per-unit cycles against the fitted leaves

The fight's offset was the target of a
re-measurement from the runner up. `retail-exec battle-cost --mode parts` over every retail battle
state in the library (`459` states, five whole frames each, `2295` frames, interrupts out) prices
each leaf as `derived_cost::LEAF_COSTS` does, to the cycle. The census counts each primitive by
the leaf that runs it (`PrimTally::leaves`, the `leaves` column of a film's `units.csv`): a kind's
row by its group flags, and bank 2's kind-18 / kind-19 leaves for a body or ghost whose colour word
carries `0x04000000` without `0x20000000`, the dispatcher's bank pick (`0x800434D8..0x800434E8`),
with a shadow's quads on the kind-19 leaf. Many of the kind-18 / kind-19 primitives in the library
run bank 2 (two in five, monsters' bodies among them), so a bank-2 term keyed on ghosts alone is the wrong count.
On Zenoir's Fire Claw the census's per-leaf counts are the runner's within a few primitives.

What it shows:

- Priced at the class means the library's prims sit `4.7` hblanks under their own leaves' cycles
  on the mean, `-13.8` to `+4.6` from the fifth to the ninety-fifth percentile: a real share of the
  per-fight offset, and grounded.
- The rest is not counts. With the runner's own cycles taken for the primitives, the grid, the
  kind-4 builds, the template tick, the walker and the part ticks, the frame's remaining routines
  (the frame driver, the tick walk, the body draws and their keyframe decodes, the dispatcher's
  calls and groups, the list walks) fitted on the runner's own counts and held out by state read
  rms `8.4` hblanks with an offset per state of `7.7`. The tick walk (`FUN_8002519C`, `13.2`
  hblanks a frame, sd `3.4`) and the body draws (`FUN_80048A08`, `20.1`, sd `9.0`) carry most of it.
- On the films' own steps (`--retail-steps`, `22` arts films, `65` strikes and `58` enemy casts;
  each film weighted alike), the leaves' line reads rms `14.0` / `13.3` / `10.4` hblanks on arts,
  enemy casts and strikes, the per-fight offset `9.1` / `8.4` / `5.9`. The runner's leaf prices with
  the remaining terms fitted on the films, held out by film, read `24.4` / `12.9` / `11.1`, offset
  `11.7` / `8.3` / `5.3`; held out by set they read `26.7` / `11.2` / `17.8` (pass-weighted). The
  derived table with the runner's per-leaf prices in place of its class means reads arts `+9.4` /
  `15.0` against the leaves' `+6.6` / `13.3`, its fixed terms having been measured beside the class
  means.

So the census's prices stay the leaves' fitted line: a runner-grounded table beats it on the enemy
casts by a hblank and loses the arts and strikes. The Seru films' census-priced passes are too few
outside their arm tables to read. Grade `capture` (runner) for the cycles and counts, `capture`
(films) for the comparison.

## What the fitted prices trade

In short: the fitted prices are right on the average fight because their errors cancel, and a fight whose mix of triangles and quads is unusual keeps the part that does not cancel. That is the per-fight offset. The leaves' constants are one least-squares fit, and its
terms stand in for each other. Set term by term against the retail interpreter's own parts
of the same frame (`retail-exec battle-cost --mode parts`, a film's library state or a
state from inside it, against the census of the paired pass; hblanks, the leaves' price
less the interpreter's):

| Term | Frog, `0x20` | King Frog | Neo Grude | Mush Mush |
|---|---:|---:|---:|---:|
| Triangles (linked / off screen / culled) | `+24.6` | `+31.4` | `+38.6` | `+13.9` |
| Quads (linked / off screen / culled) | `-11.9` | `-10.9` | `-8.7` | `-9.4` |
| Objects, body draws, keyframe decodes | `-11.1` | `-22.6` | `-30.1` | `-21.7` |
| The ground grid | `+21.8` | `+17.9` | `+20.9` | `+19.4` |
| Shadows against their builds | `+20.7` | `+34.5` | `+41.4` | `+27.6` |

The counts agree to a few primitives on every row; the prices do not. A linked triangle is
fitted at `.138` hblanks where its leaves run `.125`, a culled one at `.049` against
`.032`, a culled quad at `.030` against `.043`; an object at `.605` where its dispatcher
call, its groups, its body draw's share and its decode come to `.9`; the grid at `74` and
`.29` a cell where `FUN_801D02C0` costs `68` and `.18`; a shadow at `10.5` hblanks a body
where its ring build costs `3.6`. The over-priced terms pay for the under-priced ones and
for the frame's fixed routines on the average fight, and a fight off the average mix keeps
the difference: the three strike bands that sit off retail's mean step are this. King
Frog's and Neo Grude's frames are triangle-heavy (`2722` and `2464` triangles through the
leaves a frame) and price `7` to `20` hblanks over retail's `711..719`, across `0x2D1`;
Mush Mush's are quad-heavy (`1871` quads against `992` triangles) and price about five
under, where retail's ring clamps.

The same trade shows inside one fight when a body changes handler bank
([below](#a-body-on-bank-2)).

Neither grounded price is a correction on its own. Each primitive priced at the
interpreter's class mean in place of the fitted one, the mean shift taken out, reads the
`--retail-steps` films' per-film offsets `8.4` / `8.4` / `11.4` hblanks rms (arts, strikes,
enemy casts; HUD, list walk and builds priced) against the fitted prices' `5.6` / `6.2` /
`10.8`, and at half weight `6.2` / `6.3` / `10.7`; priced leaf by leaf, `8.4` / `7.6` /
`11.2`. The residual follows the price difference at a slope of one half (correlation
`.27`), so half of what the primitives' prices misstate is answered elsewhere in the fit.
The table that takes every term from the interpreter is the
[derived pricing](frame-cost-census.md#the-derived-pricing), which reads those four frames `+7`, `+9`, `+10`
and `0` over retail's. Grade `capture` (runner) for the parts, `capture` (films) for the
offsets.

## A body on bank 2

In short: a struck monster can be drawn by a shorter set of routines. What that saves is
measured, but the fitted prices hold most of it already, so it is not why a fight's frames
price over retail's. The fuller form of the same idea, every primitive at its own path, is
closer to retail on most passes and still costs some films. Both stay opt-in.

The dispatcher sends a body whose colour word carries `0x04000000` without `0x20000000` to
handler bank 2 (`0x800434D8..0x800434E8`). Path for path
([the paths through a leaf](../../tooling/retail-frame-cost.md#the-paths-through-a-leaf)) bank 2
saves this much over bank 1, in cycles a primitive:

| Kind | Winding reject | Near reject | Off screen | Linked |
|---|---:|---:|---:|---:|
| 18 (triangle, `0x800457C4` against `0x800453BC`) | `0` | `6` | `6` | `6` |
| 19 (quad, `0x80045988` against `0x80045584`) | `0` | `0` | `0` | `16` |

The leaves' mean rows read a larger saving (`24` on a culled triangle, `28` on a linked quad),
but those compare two mixes of paths: bank 1's leaves run more near rejects, and the backdrop's
off-screen tests.

Nearly half the kind-18 and kind-19 links run on bank 2, so a price fitted over them carries
the average saving. What the fit's own terms carry is the least-squares weight of the saving on
them over the fit's film sets, from the census's counts alone
(`frame_clock::LEAF_BANK2_HELD_MICRO`); no recorded frame cost or film score enters it. The term
(`frame_clock::leaf_bank2_work`, `LEGAIA_BATTLE_LEAF_BANK2=1`) is the rest, at full weight. A
shout's polled frames keep the work their ratio was fitted over.

Vahn's Tornado Flame on Garmel (`battle_garmel_party_vahn_tornado_flame_open`) shows the size.
The struck monster tumbles into the shot on bank 2, and the leaves' line prices `718..730`
hblanks where retail's step-`3` frames cost `693..718`. Bank 2 saves `14.6` hblanks on those
frames, of which the fit already holds about eleven.

`LEGAIA_BATTLE_LEAF_PATHS=1` (`frame_clock::leaf_path_work`) does the same for every leaf:
each pass at its own path, its near reject and off-screen test in, less what the fit holds
(`LEAF_PATH_HELD_MICRO`). It takes `7` to `10` hblanks off the tumble, and that fight then runs
retail's `111` passes from the return to the end gate.

On the film sets, plain runs against both terms off (image net is the sum of the films' image
differences; steps are the paired passes off retail's step):

| Set | Bank-2 term: image net, films down `.01` or more | Its steps off | Per-path term: image net, films down `.01` or more | Its steps off | Off: steps off |
|---|---|---:|---|---:|---:|
| Party arts (`71`) | `-.016`, `2` | `362` | `+.008`, `2` | `364` | `366` |
| Monster strikes (`170`) | `-.049`, `4` | `308` | `+.084`, `6` | `250` | `307` |
| Enemy casts (`163`) | `+.097`, `1` | `1729` | `-.070`, `5` | `1724` | `1737` |
| Battle end (`12`) | Garmel's holds `.990`, ropeway's `1.000` | `135` | both `1.000` | `115` | `141` |

Neither is a default. The falling films read pass by pass (eight of them) turn on prices beside a
step edge, one pass in Nighto's strike and Noa's Chain, where the rest of the fitted line decides.
Its largest misprice is the shadow: `10.5` hblanks a body where the ring build
costs `3.6`, standing in for each body's draw, decode and ticks. It reads Gizam's, Gilium's and Neo
Grude's many-body frames `4` to `8` over retail, where the
[grounded table](frame-cost-grounded.md#the-grounded-table) reads them `2` to `5` under. Maximum
Blow falls although it runs fewer passes off retail's step (`6` against `9`): the line's early and
late steps had cancelled.

Garmel's `rand()` word parts from retail's at the end gate under either form, and agrees with
them off. Pass by pass that agreement is a coincidence of counts. With them off the engine draws
retail's words for `59` passes from the film's start and parts where the line prices a frame
`730`, over the step-`4` edge; the later passes' surplus and the four passes it runs short then
cancel. The per-path term stays on retail's words for `61` passes and parts on one frame priced
`722`, one hblank over the edge. The shout's polls are not the cause: four `--cd-trace`
recordings of the fight read `98645` to `98683` hblanks from `CdlReadS` to `Pause`, and the
sector law (`frame_clock::arts_shout_sector_window_hblanks`) gives `98669`.

Grade `disassembly` for the bank pick and the path difference, `capture` (runner) for the cycles
and counts, `capture` (films) for the scores.
