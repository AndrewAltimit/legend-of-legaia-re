# Frame step: the leaves' rules and the fitted prices

Part of [battle stage and camera](../battle-stage-camera.md): how the dispatcher's leaves keep or
drop a primitive, the fitted price of each unit, and the known errors of that fit. The terms are
defined on the [census page](frame-cost-census.md#vocabulary).

<a id="the-leaves-own-rules"></a>
## Cull rules of the leaves

The census decides each primitive as retail's leaf for it does. It works on the GTE's integer
corners (`IR1` / `IR2` clamped, `SZ3` clamped, the `H / SZ` quotient capped at `0x1FFFF`, the
screen pair truncated to `-0x400..=0x3FF`), so a corner at or behind the eye projects as it
saturates and does not drop the primitive. This is the default
(`WorldToggles::battle_census_retail_culls`, `LEGAIA_CENSUS_RETAIL_CULLS=1`) and always applies
under the derived pricing. The older float rules drop about `500` primitives a full-party frame
that retail's dispatcher transforms whole, and never send a body's primitive to the off-screen
test.

| Leaf | Winding | Then |
|---|---|---|
| A triangle, kinds `14`, `16`, `18` | kept on `NCLIP >= 0` | the near floor, then the off-screen test on every word |
| Kind `12` (`0x800448B0`) | kept on `NCLIP >= 0` | the near floor; no off-screen test |
| A quad, kinds `15`, `17` | kept on the first half's `NCLIP > 0`, else the second's `< 0` | the near floor, then the off-screen test on every word |
| Kind `13` (`0x80044A3C`) | as kinds `15` / `17` | the near floor; no off-screen test |
| A kind-`19` quad | kept on the first half's `>= 0`, else the second's `<= 0` | the off-screen test under a word carrying `0x40`, then the near floor |

A double-sided word masks `NCLIP` with `0x7FFFFFFF` before the test, so it never reads negative
and a strict quad still drops a half of zero area. The near floor is `OTZ < 0x10` on
`ZSF3 * sum SZ >> 12` (`0x155`) or `ZSF4 * sum SZ >> 12` (`0x100`) at the battle's shift `2`; none
of the words read on Medusa's strike carries the far-corner bit `0x10` (bodies `0x00` / `0x04`,
the backdrop `0x40`, the shadows `0x8A`).

Disassembly: the leaves at `0x80044C14` (`bltz` at `0x80044CBC`, the near test at `0x80044D68`,
`jal 0x80044798` at `0x80044D80`), `0x80044DC8` (`blez` / `bgez` at `0x80044E78` / `0x80044EAC`,
`jal` at `0x80044F48`) and `0x80045584` (`bltz` / `bgtz` at `0x80045634` / `0x80045668`, the
`0x40` test at `0x800456EC`, the near test at `0x8004570C`).

### Counts against the interpreter

The counts were held against the runner's per-fate counts (`retail-exec battle-cost --mode fates`)
on twelve monster-strike states. Each state was played on in both and read by action state (the
median frame of each band, the engine's from the film's `units.csv`), and the table sums the
bands:

| Count | Stage linked / off-screen / culled | Bodies linked / off-screen / culled |
|---|---|---|
| Retail | `4938` / `14442` / `13712` | `70218` / `11497` / `63509` |
| The leaves' rules | `4578` / `14406` / `13699` | `70333` / `10558` / `62794` |
| The float rules | `4409` / `11481` / `16802` | `71735` / `0` / `71963` |

On the strike bands themselves (`0x1E..=0x20`) a body's three counts land within a few primitives
of retail's; the Done band moves more, where the engine's and retail's frames stand on different
shots. Grade `disassembly` for the rules, `capture` (runner) for the counts.

The film scores under each rule set are in the [case
notes](frame-cost-case-notes.md#leaf-rules-on-the-film-sets). The one-price line was fitted on the
float rules' counts and scores lower on the leaves' counts, because what retail spends is not one
price a link. The census therefore prices the leaves' counts unit by unit.

<a id="priced-unit-by-unit"></a>
## Unit prices

The fitted prices charge each kind of unit separately (`frame_clock::leaf_frame_work`):

| Unit | Hblanks |
|---|---|
| a primitive linked or off screen | about `.13` |
| a culled primitive | `.03` to `.05` |
| a dispatcher object | `.6` |
| a ghost draw, over its primitives | `.7` |
| a visible grid cell | `.29` |
| a swept-band packet | `1.26` |
| a ground-shadow packet | `.44` |
| the effects' tick price (`World::battle_frame_tick_cost`) | scaled by `.43` (`LEAF_TICK_MILLI`) |
| the base | `34` |
| while the ground grid draws | `74` more ([the grid's walk](#grid-share)) |

The constants are a least-squares fit on the unpolled census-priced frames of the arts, strike and
enemy film sets against their PCSX-Redux recordings. With each set held out of the fit in turn,
the frame cost reads rms `24` / `14` / `30` hblanks against the one-price line's `30` / `27` /
`39`, and the step right on `.956` / `.982` / `.920` of frames against `.926` / `.967` / `.905`.
Grade `capture`; the per-unit prices are a fit, not instruction counts (the derived pricing holds
those).

Frames on the edge of a step remain the fit's noise and not a missing unit. No census unit left
out of the line (bodies, ghost objects, builds, segments, near-floor drops, off-screen stage
primitives) correlates with the residual past `.13`. The refit and the film scores are in the
[case notes](frame-cost-case-notes.md#unit-prices-on-the-film-sets).

Port: `WorldToggles::battle_census_retail_culls`, on by default (`LEGAIA_CENSUS_RETAIL_CULLS=0`
restores the float rules and the line).

<a id="a-short-party"></a>
## Party size

A party of one or two costs less than a full one, and the leaves subtract the empty seats. Their
constants are fitted on full parties, so the intercept holds three members' work that no counted
unit carries: each seat's actor pass through the tick walk `FUN_8002519C`, its share of the frame
driver `FUN_80046A20` and its HUD row in the template tick `FUN_8004DA00`. The retail interpreter
reads those at `16231` / `11752` / `6969` cycles on a lone Vahn
(`battle_rikuroa_party_vahn_chain_open`) and `34671` / `18446` / `9484` on a full party
(`battle_jou_party_vahn_chain_open`), `13825` a member. The port subtracts them
(`frame_clock::leaf_party_shortfall`, `WorldToggles::battle_leaf_party`, on;
`LEGAIA_BATTLE_LEAF_PARTY=0` restores the full-party intercept). The film scores are in the [case
notes](frame-cost-case-notes.md#short-party-films). Grade `capture` (runner) for the cycles,
`capture` (films) for the offset.

<a id="the-backdrop-share-is-the-grids-walk"></a>
## Grid share

The flat amount added to a frame that draws the ground pays for the ground grid's walk and not for
the backdrop. `FUN_801D02C0`'s first pass transforms every one of its `28 x 28` cells before it
culls any, which the retail interpreter counts at `145452` cycles a frame, `68` hblanks
(`derived_cost::GRID_FIXED_CYCLES`), and `FUN_8001D058` skips the whole routine while bit 3 of
`0x1F800394` is clear. The pair's own primitives are priced by their fates like any other.

The leaves therefore charge the share only while the grid draws
(`WorldToggles::battle_leaf_grid_walk`, on; `LEGAIA_BATTLE_LEAF_GRID_WALK=0` restores the flag
over both); a frame under a module's scanline wash carries the share either way. The two gates
part on a Super Art's slow-motion return: the grid's gate closes with the solo clip and the pair
goes on drawing while its depth cue fades, and the recordings of those frames are in the [case
notes](frame-cost-case-notes.md#grid-share-on-super-art-returns). Grade `disassembly` for the gate
and the walk's cycles (runner), `capture` for the ratios and the films.

<a id="the-walker-at-its-own-cycles"></a>
## Walker cycles

The effect pool is priced by the branches the retail walker takes, at its own cycles. Under
`WorldToggles::battle_leaf_walker` (`LEGAIA_BATTLE_LEAF_WALKER=0` restores the flat price) the
pool is priced by the branches the walker took since the last priced pass at the retail walker's
own cycles (`frame_clock::leaf_walker_work`, `derived_cost::walker_cycles`), less the call and the
one sweep every frame makes, which the leaves' base holds; the parts keep the fitted tick weight
(`.426`). These are instruction counts, so nothing is fitted.

A flat price a child misses the walker's most expensive branch. Retiring a child zeroes its wait
and count, but the advance loop tests the wait alone, so retail steps on through the `efect.dat`
bytes after the batch ([what a pool child costs](frame-cost-census.md#the-derived-table)). The
measurements on Caruban's breath and the film scores are in the [case
notes](frame-cost-case-notes.md#walker-cycles-on-the-films).

<a id="a-fights-offset-is-the-price"></a>

<a id="a-fights-offset-is-the-price-not-the-count"></a>
## Offset of a fight

Each fight's frames sit a steady amount above or below the fitted price, and the cause is the
price, not the count. On retail's own frame steps (`--retail-steps`, [the cost model on retail's
trajectory](../../tooling/cast-sequence-oracle/strict-score.md#the-cost-model-on-retails-trajectory))
the leaves' pricing reads `34` enemy films' unloaded census frames at rms `13.7` hblanks (each
film weighted alike, Death Game's capture band left out), and that splits into an offset per fight
(rms `8.8`, from `-12` to `+26`) and the frame-to-frame spread inside one (rms `10.4`). No census
unit the leaves leave out reads the offset: the bodies, their objects, the ghosts' objects, the
kind-4 builds, the near-floor drops and the party's size, fitted over the residual with each film
held out in turn, read `14.0`. The offset is the per-unit price on this fight's mix. Zenoir's Fire
Claw shows it ([case notes](frame-cost-case-notes.md#zenoirs-fire-claw)). Grade `capture` (runner)
for the counts, `capture` (films) for the offsets.

<a id="the-second-blanks-gap"></a>
## Interrupts at a vertical blank

A vertical blank adds its handler's time to a frame as a step, so some frame costs never occur. A
ring entry counts the hblanks from one `VSync` return to the frame's end, interrupts in. Over the
arts and strike recordings (`87` films, every frame's entry) no frame costs `514` to `526`
hblanks, bar five strays, with five to twenty frames at every value from `480` to `513` and from
`527` up: the second blank lands `514` into the window, `263 * 2` less the dozen hblanks the blank
the frame opened on had already spent before `VSync` stored its base, and its handler adds the
thirteen the gap is wide (`derived_cost::VBLANK_IRQ_CYCLES` reads the handler alone at `11.6`).
The first blank opens a gap of its own: bar five strays no entry of the arts, strike, enemy and
Seru recordings stands in `252..=262`, so it lands `252` in and its handler takes eleven.

The `0x1FF` rung stands three hblanks under the gap, so the gap moves no step on its own: a frame
of `511..513` is the only step-`3` frame that has taken one interrupt. Frog's strike sits on it
([case notes](frame-cost-case-notes.md#frogs-strike)).

The port does not price the step separately. The per-fight offset is larger than the term. Grade
`capture`. The trial is in the [case notes](frame-cost-case-notes.md#frogs-strike).

<a id="what-a-blanks-handler-adds"></a>
### Cost of a blank's handler

The interrupt time inside a pass is close to fixed. Timed interrupt by interrupt in the retail
interpreter (`retail-exec battle-cost --mode irq`, [a pass's window and its
interrupts](../../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)), a blank's
handler costs `5.9` hblanks on a sound tick that dispatches nothing and `7` to `24` on one where
the sequencer runs events, and a fight's mean sits at `6.2` to `7.5`. Priced at a flat `6.0`, six
of the `2600` passes of the `65` strike states change step. Against the PCSX-Redux recordings of
the same fights the entry runs a flat level over the interpreter's (about ten hblanks a blank the
pass spans, sd about one a fight), the pad exchange and the DMA interrupts the interpreter does
not take. So neither the sound tick nor the level is the per-fight offset: the census's work is.
Grade `capture`.

<a id="what-the-leaves-fit-holds"></a>
## Terms the fit already holds

Two of retail's own leaf costs stay out of the fitted prices, because each moves frames the fit
has already priced:

- **A price per leaf.** Each primitive priced on its own leaf over its class's mean (kind `17`'s
  quads link at `292` cycles against the class's `230`, kind `19`'s at `236`) puts the arts films'
  unloaded frames `10.2` hblanks over retail on `--retail-steps`, against `6.6` on the class
  means, and takes Tri-Somersault and Vahn's Chain off retail's step; the derived table reads the
  same (`11.6` against `7.9`). Its fixed terms were measured beside the class means, so a per-leaf
  price needs them measured again with it.
- **Bank 2 for ghosts.** A ghost's kind-`18` / kind-`19` primitives priced on handler bank 2's
  leaves (`0x800457C4` / `0x80045988`, a quad `28` cycles under bank 1's) put the arts' ghost
  frames `9.5` hblanks under retail, against `3.2` under on bank 1's, where Zenoir's ghost frames
  read over: the fitted ghost unit (`.717` a ghost draw) already holds the difference, and only on
  the average fight.

Grade `capture`.

<a id="retails-per-unit-cycles-against-the-fitted-leaves"></a>
## Per-unit cycles over the library

Every unit was measured again from the runner to look for the cause of the offset.
`retail-exec battle-cost --mode parts` over every retail battle state in the library (`459`
states, five whole frames each, `2295` frames, interrupts out) prices each leaf as
`derived_cost::LEAF_COSTS` does, to the cycle. The census counts each primitive by the leaf that
runs it (`PrimTally::leaves`, the `leaves` column of a film's `units.csv`): a kind's row by its
group flags, and bank 2's kind-18 / kind-19 leaves for a body or ghost whose colour word carries
`0x04000000` without `0x20000000`, the dispatcher's bank pick (`0x800434D8..0x800434E8`), with a
shadow's quads on the kind-19 leaf. Many of the kind-18 / kind-19 primitives in the library run
bank 2 (two in five, monsters' bodies among them), so a bank-2 term keyed on ghosts alone is the
wrong count. On Zenoir's Fire Claw the census's per-leaf counts are the runner's within a few
primitives.

Two results follow:

- Priced at the class means the library's prims sit `4.7` hblanks under their own leaves' cycles
  on the mean, `-13.8` to `+4.6` from the fifth to the ninety-fifth percentile: a real share of
  the per-fight offset, and grounded.
- The rest is not counts. With the runner's own cycles taken for the primitives, the grid, the
  kind-4 builds, the template tick, the walker and the part ticks, the frame's remaining routines
  (the frame driver, the tick walk, the body draws and their keyframe decodes, the dispatcher's
  calls and groups, the list walks) fitted on the runner's own counts and held out by state read
  rms `8.4` hblanks with an offset per state of `7.7`. The tick walk (`FUN_8002519C`, `13.2`
  hblanks a frame, sd `3.4`) and the body draws (`FUN_80048A08`, `20.1`, sd `9.0`) carry most of
  it.

The census's prices stay the leaves' fitted line, because a runner-grounded table beats it on the
enemy casts by a hblank and loses the arts and strikes
([comparison](frame-cost-case-notes.md#fitted-prices-against-per-leaf-cycles)). Grade `capture`
(runner) for the cycles and counts, `capture` (films) for the comparison.

<a id="what-the-fitted-prices-trade"></a>
## Compensating errors

The fitted prices are right on the average fight because their errors cancel. A fight whose mix of
triangles and quads is unusual keeps the part that does not cancel, which is the per-fight offset.
The leaves' constants are one least-squares fit, and its terms stand in for each other. Set term
by term against the retail interpreter's own parts of the same frame
(`retail-exec battle-cost --mode parts`, a film's library state or a state from inside it, against
the census of the paired pass; hblanks, the leaves' price less the interpreter's):

| Term | Frog, `0x20` | King Frog | Neo Grude | Mush Mush |
|---|---:|---:|---:|---:|
| Triangles (linked / off screen / culled) | `+24.6` | `+31.4` | `+38.6` | `+13.9` |
| Quads (linked / off screen / culled) | `-11.9` | `-10.9` | `-8.7` | `-9.4` |
| Objects, body draws, keyframe decodes | `-11.1` | `-22.6` | `-30.1` | `-21.7` |
| The ground grid | `+21.8` | `+17.9` | `+20.9` | `+19.4` |
| Shadows against their builds | `+20.7` | `+34.5` | `+41.4` | `+27.6` |

The counts agree to a few primitives on every row; the prices do not. A linked triangle is fitted
at `.138` hblanks where its leaves run `.125`, a culled one at `.049` against `.032`, a culled
quad at `.030` against `.043`; an object at `.605` where its dispatcher call, its groups, its body
draw's share and its decode come to `.9`; the grid at `74` and `.29` a cell where `FUN_801D02C0`
costs `68` and `.18`; a shadow at `10.5` hblanks a body where its ring build costs `3.6`. The
over-priced terms pay for the under-priced ones and for the frame's fixed routines on the average
fight, and a fight off the average mix keeps the difference. King Frog's and Neo Grude's frames
are triangle-heavy (`2722` and `2464` triangles through the leaves a frame) and price `7` to `20`
hblanks over retail's `711..719`, across `0x2D1`), and Mush Mush's are quad-heavy (`1871` quads
against `992` triangles) and price about five under, where retail's ring clamps).

The same trade shows inside one fight when a body changes [handler bank](#body-on-bank-2).
Correcting one price alone does not help, because half of what the primitives' prices misstate is
answered elsewhere in the fit ([measurements](frame-cost-case-notes.md#grounded-class-prices)).
The table that takes every term from the interpreter is the [derived
pricing](frame-cost-census.md#the-derived-pricing), which reads those four frames `+7`, `+9`,
`+10` and `0` over retail's. Grade `capture` (runner) for the parts, `capture` (films) for the
offsets.

<a id="a-body-on-bank-2"></a>
## Body on bank 2

A struck monster can be drawn by a shorter set of routines. The saving is measured, and the fitted
prices hold most of it already, so it does not explain why a fight's frames price over retail's.
The fuller form of the same idea, every primitive at its own path, is closer to retail on most
passes and still costs some films. Both stay opt-in.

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

An example is Vahn's Tornado Flame ([case
notes](frame-cost-case-notes.md#bank-2-and-per-path-terms)).

`LEGAIA_BATTLE_LEAF_PATHS=1` (`frame_clock::leaf_path_work`) does the same for every leaf: each
pass at its own path, its near reject and off-screen test in, less what the fit holds
(`LEAF_PATH_HELD_MICRO`).

Neither term is a default, because each lowers some films. The fitted line's largest misprice is
the shadow: `10.5` hblanks a body where the ring build costs `3.6`, standing in for each body's
draw, decode and ticks. The scores are in the [case
notes](frame-cost-case-notes.md#bank-2-and-per-path-terms).

Grade `disassembly` for the bank pick and the path difference, `capture` (runner) for the cycles
and counts, `capture` (films) for the scores.

### Body on bank 0

A body whose colour word has a zero top byte and whose weight `+0x78` is zero runs handler bank 0
(`0x800433C0..0x800433CC`, `0x80043494`), which applies no depth cue and no off-screen test. Its
kind-`18` leaf `0x80043DD4` reads `147` cycles on a linked triangle and its kind-`19` leaf
`0x80043F10` `179` on a linked quad, where bank 1 reads about `275` and `223` to `320`. The bodies of
Blazing Slash are drawn on it, some `22` hblanks a frame under bank 1's price. The grounded table
prices it by path (`grounded_cost::PLAIN_LEAF_PATHS`). Grade `disassembly` for the bank, `capture`
(runner) for the cycles.
