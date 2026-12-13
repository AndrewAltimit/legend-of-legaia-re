# Battle camera: the frame step

Part of [battle stage and camera](../battle-stage-camera.md): how the frame driver rebuilds the step byte, a frame's span and what a frame's work links.

Every per-frame battle path - the camera walker `FUN_8002149C`, the effect
waits, the root-motion term - scales by the frame step `DAT_1F800393`. The
frame driver `FUN_80016B6C` rebuilds that byte every frame from what the frame
cost:

1. The newest frame time (`FUN_800173BC`'s `VSync(1)` hblank count) goes into a
   sixteen-entry ring at `0x80084098`, index `gp+0x440`, clamped to `0x2BC` at
   `0x2D0` or more (`0x80017098..0x800170CC`).
2. The step is the ring's maximum against `0xF1` / `0x1FF` / `0x2D1` - `1` /
   `2` / `3`, else `4` (`0x80017108..0x8001715C`). A frame of `0x2D0` hblanks or
   more is compared **raw**, not as the clamp it stored (`slti v0,a2,0x2d0` /
   `move s0,a2` at `0x800170F8..0x80017104`): raw `0x2D0` reads step `3`, `0x2D1`
   and up step `4`.
3. It is raised to the floor `0x8007B9D8` (`0x80017170..0x80017198`).
4. The frame then waits on `VSync(n)` with the step the frame **before** stored
   (`0x1F800392`; `0` for one vsync while that is under `2`), and only then copies
   the new step there (`0x8001719C..0x800171D8`). A frame therefore spans the step
   its own logic ran on.

Only mode word `gp+0x4CE == 0x10` measures: any other value stores step `1`,
with the cost still pushed. A non-zero `gp+0x5D8` forces the step instead, pushes
nothing and waits on its own value.

Port: `frame_clock::FrameCostRing::frame_end`, compared with the routine store
for store by the [kernel differential](../../tooling/retail-kernel-differential.md)
(`frame_pace`). The clamp is why a main-RAM capture cannot always say which step
its newest pass read: an entry of `0x2BC` is a raw `0x2BC`, a raw `0x2D0` or a
longer frame, and only the scratchpad byte tells them apart
(`FrameCostRing::from_entries` takes it as the long frame).

The battle's floor is `1` in every catalogued battle state, so the step is the
load alone, not a property of the game state. Across the battle captures the
ring reads `2` on about three in five. Summon close-ups, module casts, the arts
input and the Spirit-heavy Delilas fights read `3` (`theeder_summon_mid_cast`
peaks at `625`, `gimard_burning_attack` sits at the `700` clamp); two light
casts and the battle-loading frame read `1`.

A battle CD-XA clip loads the frame for its whole read span. On a gate-replay of
the town01 sparring fight every frame from an item use's or a Spirit's cue reads
the ring's clamp (`700`), with the frame spent on the CD interrupt path (the
response dispatcher `FUN_8005DAB0`) and through `CdSync`; the entry comes off at
the clip's span, and the step then runs down over the sixteen-pass ring. A frame's
real span is its cost: `1063` hblanks on the item's clip is a five-vsync pass under
step `4`, `1411`..`1660` on the Spirit's six and seven. That is PCSX-Redux's
[CD stop watch](frame-cost-cd.md#the-cd-stop-watch), and a console's frames cost about a sixteenth over their
work. Port, on the default PCSX-Redux timing: `XA_STREAM_FRAME_COST` and `XA_STREAM_SPAN_EXTRA`,
the lightest overrun measured, so Spirit bands run short of that recording; the span law
over the work is on by default ([a frame's span](#a-frames-span)). The load does not start on the cue's own frame: the cue is issued inside it and the
drive has yet to stream. A PCSX-Redux recording of Orb's Heal on a full party
(`ropeway_orb_pre_heal`, `--sfx-callers`) dispatches the clip `0x20C` on the last `0x3D` pass
(from `0x801F3C20`), which costs `621`, and the next pass reads the clamp; Amethyst's Heal on
a lone Vahn (`battle_nilboa_amethyst_heal_mid_cast`) costs `392` on the cue's pass, `507` on
the next, then the clamp. The port charges nothing on the cue's pass, `XA_STREAM_ONSET_COST`
(`122`) over the base on the next, and the stream's cost from the second
(`frame_clock::xa_stream_pass_cost`). Charged from the cue's pass, the two heal stills reached
their gate a step-`4` pass early, at accumulator `48`, with the camera's yaw `206` and `9` off;
with no charge on the pass after it, a full party's Spirit rounds ran a pass at step `3` where
retail's run `4`, and five stills that replay Spirit rounds reached their gates three ticks
early.

A capture-band module's own line takes no such ramp: the port loads the frame from the cue's
pass (`World::emit_battle_xa_cue` clears the cue frame, and an arts shout's spent seek offset with
it, so a line after a shout in the same fight is priced on its own polls). On the funnel's ramp the voiced band
casts film lower: Call Wave `.545` against `.784`, Lapis Wave `.869` against `.919`, Terio Punch `.837`
against `.860`, Bull Charge `.956` against `.968`. Grade `capture`. The line is timed on vsyncs, so it
runs out against the band's wall clock: retail's frames under it run past their step (Bloody
Horns' arms 3 to 5 at seven vsyncs a step-`4` frame), the port's table arms at their step, and
Bloody Horns' arm-2 line `0x158` ends before retail's arm 6 and some `100` ticks into the
port's ([the settled thread](../../reference/re-settled-threads/battle/casts-films-arts.md#xains-frame-at-bloody-horns-band-entry)).

A summon module's own voice clip does not. The module seeks the drive to the
clip's file on an arm ahead of its cue ([CD-seek waits](../../tooling/cast-sequence-oracle.md#cd-seek-waits)),
and a `--sfx-callers` recording of Viguro on `party_basic_attack_vs_gobu_gobu`
dispatches the clip (`0x130`, from `0x801F6C28`) and then runs step-`1` frames at
about `220` hblanks and step-`2` arms at `370` to `440` while it plays. Palma's
arms 4 and 5 read the same, and the arms the
[arm table](arm-step-table.md#what-the-arm-step-table-is) leaves to the ring read the ring's own
step: Palma's settle arm `0xC8` runs `2` and `1` where the clamp held the engine
at `4`, which put its three closing cues `22` to `39` ticks late, and the Done band
of every summon whose clip outlived its arms ran `4` where retail reads `2` or `3`.
A capture-band module has no seek, and Lapis Wave's arms read the clamp for as long
as its clip plays. The engine marks which clip holds the drive
(`AudioState::battle_xa_frame_load`): the cue funnel, the arts voice and a module
with no seek arm load the frame; a summon module's voice
(`World::emit_battle_xa_cue` with the module's drive arms set) does not.

An overrun lengthens the frame, not the step: the camera walker runs once a frame,
scaled by the step (`BattleCamera::sync_step_phase`), so an overrunning frame still
steps it once.

## A frame's span

`VSync(n)` (`FUN_8005FB84`) waits for the vsync count to reach the
last return's plus `n - 1` (`0x8005FBE8..0x8005FC18`), then for the next vertical blank
(`0x8005FC2C..0x8005FC38`), and only then stores the root counter as the next frame's
base (`0x8005FCA4..0x8005FCB0`); a step under `2` waits `VSync(0)`, the next blank. A
frame still running at its step's last blank therefore runs on to the first blank
after its work, and its span is `max(step, (cost + 6) / 263 + 1)` vsyncs. The `6`
hblanks are what a frame spends past its cost word: the vblank handler and `VSync`'s
return ahead of the base, and the ring update between `FUN_800173BC` and the call
(`0x80017044..0x800171C0`). The recordings' step-`2` frames near the edge bound it: over
every PCSX-Redux battle film's `924` such frames, `2` to `9` read `903` spans right and `20`
only `693`, since retail runs frames of `504..516` in two vsyncs and those of `524` and up
in three; the ten loaded frames of the Flying Knee `--cd-trace` recording bound it to `-4..38`. Grade `disassembly` for the law, `capture` for the
constant.

Under a clip's polls the cost is the frame's work at what the polls leave of the CPU.
The Flying Knee trace (`battle_ropeway_party_gala_flying_knee_mid`) spends `1.63`
hblanks of each poll from the exception vector to the dispatcher's exit and `.92`
outside it, so its loaded frames cost `2.75`..`2.87` times what runs outside the traced
spans. That remainder (`681`..`931` hblanks) is more than the same art's frames cost
unloaded (`620`..`660` before the cue, `707`..`821` after it), so part of each poll
runs outside the span. Read over the unloaded cost, the spans give `3.1`..`3.6` on
that film, `3.1`..`3.9` on a full party's heals (`ropeway_orb_pre_heal` runs its
loaded frames at `9` vsyncs, `deene_garnet_pre_heal` at `8` and `9`,
`taiku_topaz_pre_hyper_heal` at `8`, over the table's `595`) and `3.0`..`4.5` on
Amethyst's on a lone Vahn (`5` and `6` over `345`); the player arts' loaded frames sit at
`8` at the median, and `3.1`, the low end the three share, reads them. The clip's
read window runs past its span: the heals' loaded frames end `10` to `17` vsyncs after
the clip's `261`, Flying Knee's polls `18` after its `90` (`3` of them the seek).

Port: `frame_clock::frame_span`, `xa_loaded_frame_cost` (`XA_POLL_COST_RATIO_MILLI`,
at least the item's measured `1063`) and the read window (`XA_READ_TAIL_VSYNCS`, the
emulator deferring each sector while a poll's interrupt is pending, `cdrom.cc`
`readInterrupt`), behind `WorldToggles::battle_frame_span_law`, on by default
(`LEGAIA_BATTLE_FRAME_SPAN=0` lowers it on a native session, `--engine-env` on a film).
`World::apply_cast_arm_frame_step` re-times each pass's frame by the span its cost
reads. An arm table names its frames' step and no cost, so an arm takes the law only
while a clip loads it. Under a capture-band module's own line the arm's step stays its
table's and its frame spans the census's work under the polls (`xa_polled_work_cost`):
retail's frames under one run from no overrun (Death Game's `425`-vsync line, four vsyncs
a step-`4` frame, some `265` hblanks of work) to eight and more (Kiss of Death, Megaton
Press). A `--cd-trace` recording of Megaton Press (`nivora_duel_pre_megaton_press`) polls
from the line's cue to the end of arm 11, `75527` `GetlocL` / `GetStat` pairs at about
`2050` every twenty vsyncs, and runs its table arms 2 to 4 at `6` vsyncs a frame and 9 to
11 at `7` and `8`; the census's work for those arms reads `6` and `7` to `8`. Run at their
step instead, the port's arms let the line, a span of vsyncs, outlive them, and it loads
arms 13 to 17 on step `4` where retail's run `2`. Over the enemy films the step agreement
reads `.904` against `.892` at the table's step (the capture band `.926` against `.915`, the finalize `0x71` `.777` against
`.630`, the Done band `.885` against `.869`), the image mean `.9476` against `.9474`, and the cues
hold; the arts, strike and Seru sets read the same. Evil Seru Magic's whole cast runs
retail's length (its recording's `0x70` spans `4578` vsyncs), though its arms 23 and 24 run
longer than retail's (`484` and `530` vsyncs against `281` and `386`): their census counts
the gather's effect parts high. The harness's
retail step track and a replay's seeded state run their steps exact. Off, an ordinary
frame runs its step and a loaded one a single vsync past it.

The drive word `0x8007BC20` runs on the same read. A `--watch` recording of Medusa's
Glare (`battle_korb2_medusa_glare_mid_cast`) reads it set to `2` at the clip's start
(`0x8003D65C`) and cleared by the stop `FUN_8003EE00` (`sw zero` at `0x8003EE2C`) `559`
vsyncs on, `20` past the line's `539`; Kiss of Death's clears at `444`. Under the law the
engine holds its drive word and its load window for the span plus that tail
(`XA_READ_TAIL_VSYNCS`), and a capture-band line spans its arms by their census work.

On, the films' wall clock comes to retail's and their game clock holds; the sets, one
binary run both ways:

| Set | Films | Off | On | Cues off | Cues on |
|---|---:|---:|---:|---:|---:|
| Player arts | 17 | `.8718` | `.8677` | `.9976` | `.9976` |
| Enemy casts | 103 | `.9152` | `.9122` | `.9832` | `.9650` |

What falls, by cause:

- **The replay's lead-in.** Medusa's Glare and Lip King's Kiss of Death lose their one cue
  with the cast's own frames all but unchanged (`6` and `10` overrun ticks off and on on
  Glare): the drive that seeds the film reaches the cast `119` and `63` ticks later on the
  longer frames before it, and the cue's roll is dealt again. A harness re-deal, not the
  law's frames. Kiss of Death's arm 4 is the line's own case besides: retail runs it `34`
  passes, `27` at step `4` and the last `7` at `3` once the line's read stops loading the
  frame, which the arm table carries on both clocks
  (`cast_module_frame_step::CAPTURE_ARM_READ_TAILS`).
- **The polls' share over a cheap fight.** Spoon's Hyper Heal (`-.024`) runs its loaded frames at `8`
  where retail's run `5` and `6`: its fight costs some `150` under the table
  ([a heavy fight's hit frames](frame-cost-gpu.md#a-heavy-fights-hit-frames)), so the share over the table
  overshoots. Aluru's Cannon and Astral Wave read the same way.
- **The item's floor on a line that does not load.** Death Game's frames under its
  `425`-vsync line run their step on retail, where the floor runs every one to five vsyncs
  (`136` overrun ticks off, `347` on).
- **The law on a dear first pass.** Element Change (`-.148`) adds five overrun ticks at a
  step change and pairs a pass off, and Super Ironhead (`-.098`, cues intact at the share
  of `3.1`) runs its close-up accumulator a step out from the load's end on.

So the law stays opt-in. What it needs: the fight's offset in the loaded cost, a per-line
load (Death Game none, Glare five, Kiss of Death eight), and a film seed that does not
re-deal on its lead-in. What the law cannot reach is a frame whose cost the engine does
not hold: the capture band's and the summons' heavy arms, whose PCSX-Redux frames run `5`
to `17` vsyncs with no clip (Water Crystals `13` to `16`, Thunder Storm `6` to `9`), run
their table's step.

## A frame's work is what it links

Every polygon of a battle object goes through the
per-primitive dispatcher `FUN_80043390`, which jumps per group to its handler from the table
at `0x8007657C` (`jr t8` at `0x80043614`); the handler transforms, culls, depth-sorts and
links each primitive. So a frame's CPU work grows with what it links, not with its action
state. The enemy casts' `--cd-trace` recordings give each frame's work (its cost from the
`VSync` return to the CPU-done mark, less the CD interrupt spans,
[`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)); against the polygons the engine's
window links for the same state and arm (`LEGAIA_DIAG_GPU_COST`), over `171` state-and-arm
medians of `32` films:

| Work model | rms (hblanks) | Step read right | Ordinary frames' rms |
|---|---:|---:|---:|
| Action-state table plus draw load | `206` | `.42` | `143` |
| `43 + .184` a linked polygon | `89` | `.78` | `55` |

Fit on half the films and scored on the other, the polygon line reads rms `50` and `114`.
Under a clip's polls the same frames cost `2.78` times that work (tenth to ninetieth
percentile `2.70..2.85` on the fully polled arms), the stop watch's share over the frame's
own work rather than over the table. That reads the per-line loads the table could not:
Death Game's arms do `241..349` hblanks of work and their polled frames fit inside step
`4`, Kiss of Death's arm 4 does `665` and its polled frames span eight vsyncs, Glare's sit
between. Grade `disassembly` for the per-polygon path, `capture` for the coefficients.

The `2.78` divides by the work left between the CD interrupt spans, and that work carries the
exception exits of the polls as well as the frame's own. A `--cd-trace` recording of Death Game
(`battle_jou_puera_v3_death_game_mid_cast`) holds arms whose scene is the same polled and
unpolled: the unpolled arms 4 to 8 cost `241`, the polled arms 2, 3 and 9 leave `264..284` beside
`305..334` polls a frame (the exits about `.08..16` hblanks a poll), and they cost `3.13` to
`3.43` times the unpolled `241`. Over the census's work, which counts no exits, the ratio is
therefore the arts shout's census ratio (`ARTS_SHOUT_CENSUS_RATIO_MILLI`, `3.2`) rather than
`2.78`: on it Death Game's first passes price `803` and run step `4` as retail's do, where
`2.78` prices `717` (step `3`), and the film reads `.965` against `.902` on `2.78`. The module line keeps
`2.78` because the census's own work is off on other module lines: Megaton Press
(`nivora_duel_pre_megaton_press__7A`) reads `.790` on `3.2` against `.943` on `2.78`, its arms' census work
`345` / `445` where retail's work between the interrupt spans is `136` / `650` (arms 5 and 9), so a ratio
change moves its steps and the `rand()` picks behind them. Grade `capture`.

Megaton Press's arms are not mis-counted. A `--gpu-cost` recording of it holds each frame's
GPU table, and the census lands within `3%` of the table's polygons on every arm but two:
arm 5's table holds `694` where the census counts `369` (and arm 6's `335`, the census `332`),
and arm 11's `1399` against `1541`. Arm 5's extra primitives are not the party seat its arms 5
and 6 hide (`+0x21C = 0xFF` on seat 0 from arm 5's first frame on both sides) and cost the
frame about `17` hblanks over arm 6's. The `345` the recorder's `work` reads on arms 5 and 7 is
the arm table's measured base, not the census's. What the census cannot read is arm 15: it is
unpolled and costs `736` where its census work is `385`. It is not a `DrawSync` wait, though a
console's GPU would take some `690` hblanks over its `2331` polygons: RAM images of a
PCSX-Redux recording through arm 15 hold `gp+0x3A8` (the CPU's finish) and `gp+0x3AC` (the
entry, after `DrawSync(0)`) within `0` to `2` hblanks of each other at `505` to `797`, so on
that machine the stretch is CPU work the census does not count. The polled arms 9 to 11
stretch past their census by the polls' share. Both run on the arm table's
step, so neither the GPU wait (`WorldToggles::battle_gpu_cost_step`) nor a poll ratio moves the
film's timing, only the line's wall-clock span: on the census ratio over the leaves' work
Megaton Press reads `.933` against `.943` and Plasma Strike, the same duel, `.906` against `.923`, while
Lapis Wave reads `.997` against `.987`, Zeto's Big Wave `.985` against `.972` and Orb's Heal `.959` against
`.948`. Grade `capture`.

## A module line's frames run shorter than retail's

Under a capture-band line the polls run at
one rate whatever the arm (a `--cd-trace` recording of Megaton Press holds `102` `GetlocL` /
`GetStat` pairs a vsync on every polled arm, `306` in a three-vsync frame and `922` in a nine), so
a loaded frame's length is its own work at the share the polls leave, as above, and no sector or
callback cadence sets it. Over the enemy films the engine's frames on the arms it loads run `.42`
vsyncs shorter than retail's on the same arm (`138` arms shorter, `46` longer, of `284`), which is
how a line-clamped arm fits more passes under its line's vsyncs. Paired by key ordinal, the
census's work at `2.78` puts `.37` of the loaded arm-table frames on retail's span and runs them
`.82` vsyncs short on the mean; at the arts shouts' census ratio `3.2` it puts `.54` on it. Priced
that way the set still falls (image `.9715` against `.9730`, cues `.9982` against `.9996`, plain step
agreement `.941` against `.942`): Megaton Press's arms 13 to 15 come to retail's lengths and its arms 9
to 11 deal other picks (`.808` against `.954`), Death Game's arm 1 overruns where retail's frames fit
their step (`.896` against `.934`), Call Wave `-.025`, Spore Gas `-.023`, against Lucifer's Cross Beam,
Big Wave, Blazing Slash, Lapis Wave and Ogre's Power Charge `+.010` to `+.015`. The per-arm medians
of the ratio retail's spans need read `2.9` to `4.0` (Water Crystals `6.4`, Mystic Circle's
`0xB7` `6.9`), so what differs is the census's work per arm, not the polls' share. The line keeps
`2.78`. Grade `capture`.

Port: `frame_clock::polygon_frame_work` (`POLY_FRAME_BASE`, `POLY_WORK_MILLI`) and
`xa_polled_work_cost` (`XA_POLL_WORK_RATIO_MILLI`), behind
`WorldToggles::battle_poly_frame_cost` (`LEGAIA_BATTLE_POLY_COST=1`). The count is the
[census](frame-cost-census.md#the-census) of world state every host runs (`World::note_linked_polys`, priced by
`linked_frame_work`); the native window's own count of its drawn table stays a diagnostic
source (`LEGAIA_BATTLE_POLY_SOURCE=window`, priced by `polygon_frame_work`, the line above). A priced
frame's work replaces the state's base and draw load and a capture-band module's line loads it
like the funnel's. Under the window's count a capture arm's table step does not stand in for
its cost (the ring reads the priced cost); under the census every arm table keeps its step
([below](frame-cost-census.md#the-census)). A summon module's arms keep their table: their clips poll on
PCSX-Redux too (`84` to `676` polls a frame from the line's arm on), but the engine's linked
count overshoots retail's work under them, and the Seru films read lower priced. The cast
recorder's `meta.csv` carries each pass's `work`.
