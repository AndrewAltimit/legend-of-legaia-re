# Frame step: the per-fight offset

Part of [battle stage and camera](../battle-stage-camera.md). Case notes: the recordings, scores and trials behind the open question of [why some battle frames land on the wrong side of a step threshold](../../reference/open-rev-eng-threads.md#battle--rendering).

The price the port computes for a battle frame differs from retail's cost by an amount that is constant within one fight and different between fights. This page holds what has been measured about that offset, on the strikes, on the ends of battles and under voice lines. All of it is measured on PCSX-Redux's timing, which the films run on; a player's session runs on [a console's](frame-cost-console.md#the-consoles-clock), where the same prices are rescaled.

Terms: a *hblank* is the unit of cost, `263` to a vsync. A *pass* is one run of the battle's per-frame logic, and its *step* is the number of vsyncs it lasts. The step is set by the dearest of the last sixteen frame costs (the *ring*), at thresholds of `0xF1`, `0x1FF` and `0x2D1` hblanks. The rest are defined in [frame cost vocabulary](frame-cost-census.md#words-the-pricing-passages-use).

## Cause of the offset

When a fight's frames cost close to a step threshold, an offset of `10` to `20` hblanks puts them on the wrong side of it, and the fight then runs a vsync per frame too fast or too slow.

The offset comes from the fitted prices. The fit charges triangles more than their routines cost and quads less ([compensating errors](frame-cost-leaves.md#what-the-fitted-prices-trade)), so a fight whose mix of primitives is off the average is priced high or low as a whole ([a fight's offset](frame-cost-leaves.md#a-fights-offset-is-the-price)). It shows on the strikes whose frames lie on a threshold: Neo Grude, King Frog and Mush Mush. Grade `capture`.

Three pricings exist. The *fitted line* is the default. The *grounded table* (`--engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`) adds up cycle counts of retail's own routines. The *regrounded price* (`WorldToggles::battle_leaf_regrounded`) fits the same terms as the line again on the interpreter's frames. The last two are opt-in.

## Step agreement on retail's trajectory

With retail's raw `701..0x2CF` entries scored, `film-step-model.py` reads the strike and arts sets as follows. Grade `capture`.

| Pricing | Passes on retail's step | Passes off |
|---|---|---|
| Fitted line | `.988` | `67` |
| Derived pricing | `.989` | `66` |
| Grounded table | `.992` | `42` |

The raw entries matter because the script had kept retail's own entry for every frame at or over `0x2BC`, and so read `1.0` on Neo Grude's and the Mage's strikes. The Mage's miss on a plain run is at that threshold: its `0x1F` and `0x20` frames cost retail `706..715`, and the line prices two of them `721` and `727`.

## The census against the runner

The census counts primitives correctly; the error is in the price per unit. On states recorded inside the films (`LEGAIA_RAM_AT`, then `retail-exec battle-cost --mode parts`), it counts each leaf's primitives within a few per cent of the retail runner, and the dispatcher's objects exactly, on the ropeway exit fade, the sixteenth `0x20` pass of Garmel's fight, Gobu's results and the run band of `rugi_flee`.

Priced on the runner's own counts, the line reads `10` to `20` hblanks over the recorded entries on each full party (the ropeway's exit fade `518` against `505`). Its classes miss in opposite directions. Grade `capture`.

| Class | Priced | Runner |
|---|---|---|
| Shadow packets (`FUN_80028158`) | `.438` hblanks each, `31.5` for three bodies | `.15` each, `10.8` for three bodies |
| Ground grid (`FUN_801D02C0`) | `16` to `22` over | |
| A winding-rejected triangle | `105` cycles | `68` to `92` cycles |
| The objects' dispatch, draw and decode | `13` to `30` under | |
| Walker, Garmel's sixteenth pass | four sweeps, `65` child steps | three sweeps, `46` child steps |

Gobu's results, with Vahn alone, read the other way, `18` under: the party shortfall takes off more than those frames lack.

## The grounded table on films

The grounded table's unit prices hold on a fight off the average mix of triangles and quads. On each plain film's opening, up to its first pass off retail's steps, the film's median error reads (hblanks):

| Set | Films | Fitted price, rms | Grounded table, rms | Over `4` hblanks off, fitted / grounded |
|---|---:|---:|---:|---|
| Party arts | `66` | `8.2` | `2.3` | `42` / `2` |
| Monster strikes | `143` | `6.7` | `1.7` | `66` / `5` |

The error left has no slope against a frame's primitives (correlation `.003`). On King Frog's strike all `17` passes whose cost the ring holds unclamped stand within `4` hblanks of retail, where the fitted price reads `6` to `15` high. Two fights still sit apart: Cort's, whose parts run longer bytecode than the mean, and one art's `0x52` frames, `11` low.

Filmed plain, the table is nearer retail on arts (`.9910` against `.9804`), strikes (`.9957` against `.9922`) and enemy casts (`.9862` against `.9832`). Sixteen of those `404` films still fall past `.01`: seven arts and strikes and nine casts. Most part on one pass that stands within a few hblanks of a step threshold ([the films](frame-cost-case-notes.md#films-that-fall-with-the-table)). No change of prices fixes them together: the passes miss in both directions, and moving the level trades one film for another.

Pass by pass on the recordings' steps, the table's decodes, walker and grid match the retail runner's to a fraction of a hblank. The interrupt level that moved between fights is the GPU DMA's, which the table counts ([the corrections from three strikes](frame-cost-grounded.md#the-three-strikes-against-the-runner)). Grade `capture`.

## Battle ends on a full party

The frames of a battle's end lie on the same thresholds. The grounded table prices all three of these `483..715`, on retail's side of each threshold:

| Film | Frames | Retail | Fitted line |
|---|---|---|---|
| `garmel_levelup_vahn` | Vahn's `0x20`, from vsync `385` | `689..719`, step `3` | `722..730` from the state's sixteenth pass on, step `4` |
| `ropeway_noa_javelin_kill` | exit fade (`0xE3`) | `496..509`; falls to step `2` fourteen frames in and lasts `65` vsyncs | `517..522`; holds step `3` and lasts `66` |
| `rugi_flee` | run band `0x65` | `456..494`; enters `0x66` at step `2` | `512..523` on the last passes; enters at step `3` |

Filmed with the grounded table, both garmel films read `.997` against `.986` and the three gimard ends `1.000` against `.992`. `ropeway_noa_javelin_kill` falls to `.981` from `.994`, though the table also prices the end's read starts and the results sequencer's passes ([the end's reads](frame-cost-grounded.md#a-battle-ends-reads-and-its-results-frame)): its Done band `0x51` runs a pass more than retail's and its results hold is a vsync off.

With the table, `rugi_flee`'s run band runs retail's `23` passes over retail's `62` vsyncs and enters `0x66` on step `2`.

The exit fade `0xE4` behind it lasts `195` vsyncs on retail and `213` with every pass on the fitted line. No single pass is dear: each reads about `50` hblanks over retail's. The line's intercept holds the action machine, the separation driver and the effect walker, which do not run [behind the end signal](frame-cost-grounded.md#a-battle-ends-reads-and-its-results-frame).
On PCSX-Redux's timing the exit's passes are therefore priced on the grounded table whatever prices the fight (`WorldToggles::battle_escape_exit_table`, on; `LEGAIA_BATTLE_ESCAPE_EXIT_TABLE=0` lowers it), and so are the run band's own passes, `0x64` to `0x67`: the table reads those within `5` hblanks of retail's until the last four, where the line reads `521` and `523` against `485` and `493` and holds the exit's first sixteen passes on step `3`. With the staging's reads priced in the passes they land in ([reads at the end of a battle](#cd-reads-at-the-end-of-a-battle)), the exit lasts retail's `195` vsyncs and opens the field on retail's `rand()` word.

The same subtraction taken off the fitted line at every battle end lowers `ropeway_noa_javelin_kill` (results hold `257` vsyncs for retail's `255`, image `.968` from `.999`), because the line's offset differs by fight, so only the escape is moved.

A few hblanks of work too many, just under the second blank at `514`, carry a pass over it and add that blank's handler. Fissure, Poisonous Bubbles and Gimard's kill part the same way ([films that fall](frame-cost-case-notes.md#films-that-fall-with-the-table)). The blank itself stands: of the recordings' ring entries, `238` to `282` fall in each two-hblank bin from `502` to `513`, `12` to `57` in each from `514` to `525`, and `255` and up from `528`. Grade `capture`.

On `ropeway_noa_javelin_kill` what is left on the fitted line is the exit fade, which enters on step `2` and lasts `66` vsyncs for retail's `65`. Its length depends on the step alone: the phase counter rises by the frame step to `67`, and retail's rises from `5` at three a frame until its ring falls to `2`. A fade that fell on retail's frame would end on retail's vsync. Grade `capture`.

## The per-path term at the battle ends

The [per-path term](frame-cost-leaves.md#body-on-bank-2) (`LEGAIA_BATTLE_LEAF_PATHS=1`) lifts Garmel's four holds to `.994` / `1.000` / `1.000` / `1.000` (end gate, stream, load, results) from `.961` / `.968` / `.966` / `.974`, and both films' `0x20` run retail's `71` passes against the line's `67`.
It does so by a margin of a hblank or two.
On passes `12..29` of the `0x20` it prices `705..718` where retail's step-`3` frames cost `693..714` and the line `717..730`, so the term lands under the step-`4` threshold without reaching retail's cost.
Under it both films' end-gate `rand()` word parts from retail's, which the line keeps.
The bank pick is the smaller part of it.
Bank 2's leaves `FUN_800457C4` and `FUN_80045988` are one and five instructions shorter than bank 1's `FUN_800453BC` and `FUN_80045584`, and the bank-2 term alone holds these rows at `.990` ([case notes](frame-cost-case-notes.md#bank-2-and-per-path-terms)).
The rest is every leaf priced at its own path while the frame's mix changes: over passes `12..18` the stage's primitives leave the shot (the census's stage links fall from `335` to `0`) and the tumbling monster's come in.
Grade `disassembly` for the handler lengths, `capture` for the costs.

On the battle-end set the term raises every image row it moves and lowers none: Garmel's end gate, three holds and exit fade read `1.000` on both films, ropeway's end gate, stream and load holds `1.000` with retail's `rand()` word at each, and Gaza's end gate, stream, load and results holds `1.000` / `.998` / `.998` / `.997`.
The one value it costs is Garmel's word at the end gate and the stream hold, four draws over.
Pass by pass, both sides run `71` passes of the `0x20` and differ on two.
The term prices the eighteenth `722`, over the step-`4` edge, where retail's costs `714` and stays at step `3`.
Retail's forty-eighth (vsync `511`, as `ctx[+0x87C]` wraps to `0`) stores the clamp between neighbours of `704` and `703` and runs four vsyncs, where the term prices `716`.
Each flips the phase of an emitter that draws four words on every second pass at step `3` and on every pass at step `4`, and the two flips leave the surplus of four.

Neither pass is the per-path term's own error. It reprices the primitives alone, and on these frames (four bodies, two ghosts, `96` shadow packets, `132` grid cells) the rest of the fitted line stands `12` hblanks over the grounded table, which reads retail's cost within `3`: the shadow unit holds `42` hblanks where the ring build costs `14.5`, the grid `112` where the walk costs `97`, and the bodies' draws and decodes `61` where they cost `77`.
Retail's heavy pass is the one that binds the attacker's idle clip again (`+0x1D9` goes from the art's `17` to `0` on vsync `512`), a decode neither price carries more than `2.5` hblanks of.
Grade `capture`.

Gaza's short section has another cause, which the per-path term does not move.
In `gaza2_s81_kill` the spell's state `0x36` phase `12` runs `82` passes where retail's runs `96`.
All fourteen are the phase's tail.
Retail's frames there cost `210..214` hblanks and take step `1`, while one of `216` takes step `2`.
The line prices the same frames `225..226` (the derived pricing `218`) and keeps step `2`.
These frames hold only one body, `16` objects and `119` grid cells.
The step law holds step `2` while any of the last sixteen entries reaches `0xF1`, and the line's entries for the phase's one-body frames before the tail read `243..256` where retail's read `228..238`, so the overcharge is on every sparse frame of the phase, about `12..15` hblanks.

The grid and the shadows priced at their own cycles do not close it.
The line's grid term (`74` and `.29` a cell) runs over the walk's `68` and `.18`, and its shadow price (`10.5` hblanks a body) over the ring build's `3.6`, but the fit pays those excesses back through its intercept.
Held at their own cycles on the `--retail-steps` strike, arts and enemy films, a refit puts `21..26` hblanks back into the intercept and `4..5` a drawn body, which leaves the sparse frame `2..4` hblanks dearer, not cheaper.
Each set held out of that refit reads the step no better than the line (strike `0.974..0.981` against `.978`, arts `0.984..0.989` against `.986`, enemy `0.995..0.996` against `.996`), so the line stands.
What the sparse frames lack is HUD: the template tick links `25` packets there against the `76` the intercept holds (`frame_clock::HUD_PACKETS_NO_SURFACE`), some `6` hblanks at `266` cycles a packet. That term is the opt-in `LEGAIA_BATTLE_LEAF_HUD`.
Over the whole of state `0x36` the per-path term runs `247` passes, the line `248` and retail `265`.
Grade `capture`.

## Gaza's results commit pass

`gaza2_s81_kill`'s results hold runs `255` ticks for retail's `256`, the one results hold of the set off retail's length on a win.
The vsync is the pose's commit pass, the second of the hold. A `--gpu-cost` recording reads that frame `1059` hblanks unclamped where the port prices `1036`, under the fifth vsync.

The short term is the vblank interrupts the frame takes, not the decode.
Marks on the reader's call and return (`0x8004BCC8`, `0x8004BCD0`) span `529.9` hblanks with two vblanks inside; Gala's `0x13` is `462711` reader steps, `489.0` at the reader's rate, so the two interrupts take `40.9`.
The same marks on `jou_gala_ironhead_kill` (Gala's `0x11`, `446053` steps) span `493.8`, `22.4` for two, which is the port's `11.6` each (`derived_cost::VBLANK_IRQ_CYCLES`).
On both, the sound driver's calc `FUN_80062F98` is entered `8.0` hblanks into the interrupt, so the difference is the calc.
Marks on its entry, its end (`0x800631D0`) and each slot's calls price it at `3.4` hblanks on a vblank whose score reads no event, under both scores.
Of the two vblanks inside Gaza's reader one is a beat: its calc runs `19.3` hblanks, `16.0` of them in one slot's sequencer pump (`0x80063068` to `0x80063070`, `FUN_80063974`), and the other runs `6.7`.
With the two entries that makes `42.0`, against the `40.9` the span leaves.
(The marks are a second recording of the film. Its stream dealt another pose, but its vblanks fall within `61` cycles of the first's and the score stands on the same event.)
The calc reaches `22`..`32` hblanks on other beats of both films, and its mean over a state is `3.4`..`9.4`.
The frame also reaches a fourth vblank, `1037.4` hblanks in, which the port's edge count (`work / 263`) does not: retail's frame opens `12` hblanks past a vblank.
Outside its decode the frame costs what its neighbours do (`525.9` against `525.5` and `527.7`), and the sequencer's pass reads `1.8`.

So the port's price lacks the notes a vblank dispatches: `VBLANK_IRQ_CYCLES` is the quiet interrupt.
The grounded table already charges each blank its own calc ([score calc](frame-cost-grounded.md#a-blanks-score-calc)); the default line's commit price (`frame_clock::with_uncounted_work`) does not.
Charging it there leaves this film as it is, for two reasons that come first. The blank counts are read from the pass the battle SM opened last (`BattleState::pass_open_score_tick`), and no results pass opens one, so they have no effect in the results hold.
And on the film's seated score the port's beat falls on the fifth vblank past the commit (`11.4` hblanks over a quiet calc) where retail's falls on the first (`15.9`): the film's clock or the score's seat is off by three or four vblanks by then. Grade `capture`.

## CD reads at the end of a battle

The ring's high entries at the end of a battle are data reads. A `--cd-trace` recording of the ropeway film, with `--gpu-cost`, shows that the CPU limits every frame. From the Done band through the results, a read starts every `24` vsyncs (`Setloc`, `Setmode 0xA0`, `ReadN`, each `CdControl` waiting in `CdSync` on its acknowledge interrupt). A frame that starts one costs `7` to `44` hblanks more than its neighbours, `22` on the mean over ten. These are the entries of `512..541` that keep retail's step at `3`.

The reads go through the queue `FUN_8003E800`. Marks on it (`LEGAIA_CD_MARKS`) name the same passes in the garmel, gimard and ropeway battle ends:

| Read | Queued from | When |
|---|---|---|
| Side-band read | `0x80055A4C` | the Done band's first pass |
| The stream request | `0x8001FD18` | its raise, its drop, and `17` vsyncs past the drop |
| The teardown staging, PROT 0978 | `0x8003ECE8` | the results frame |
| Five reads of the staging's streamer `FUN_801F6B24` | `0x801F7060` .. `0x801F72A0` | `29..30`, `51..54`, `73..78`, `95..102` and `121..132` vsyncs past the results frame |

Grade `capture`.

The staging's reads are PROT 0978 (2 sectors), four strips of 16 sectors and the scene pack (145), started by the loader the port walks as `victory::TeardownLoad` ([its states](../battle-round-loop.md#escape-exit)). A flee's `--cd-trace` recording with marks prices what they put on the passes above them:

- The first sector lands inside the pass that sends the command and the second `12.8` vsyncs later. The others follow one every `105` hblanks, so four or five land in a pass.
- A sector's interrupt costs `3771` cycles. The last one costs `6372` more: the poller `FUN_8003EF14` sends `CdlPause` from inside it (`729`), and the acknowledge and the completion raise an interrupt each (`2773` and `2870`). All seven reads of the recording read the same.
- Under the pack's read this carries the flee's passes past `508.8` hblanks, where the second vertical blank's handler adds its own. Retail's ring reads `504..534` there and holds step `3`; the port reads `502..534`.

The pricing keeps the read in flight (`BattleState::end_read`, `frame_clock::EndRead`) and counts the sectors that land inside each pass (`grounded_cost::SideBandSlot`), on the grounded table and on the fitted line. On seven won films the line's distance from retail's cost dips by `3` to `12` hblanks under the pack's read when the reads are left out, and is level across the hold with them in. No step on those films changes. The win-pose archive, the voice clip and the reward bank of the load hold are priced the same way. Grade `disassembly` for the reads, `capture` for the cycles.

## The regrounded price

`frame_clock::regrounded_leaf_frame_work` keeps the line's terms and grounds three of them: the grid at its walk's cycles, a shadow packet at its builder's `.15`, and each drawn body's draw, decode and tick as a term of its own (`12.1` hblanks). The rest are fitted by least squares on `619` frames of `194` fights (library battle states and states recorded inside films, with no live effect child, outside the summon and capture bands). The target is the ring entry with its interrupts and the party shortfall added back.

On the half of the fights held out of the fit, the line reads `+4.2` over with an rms of `15.8`, and the regrounded price `-0.8` with `14.3`. On film, as the default, it helps the cast audio rows and lowers the film scores, so it stays off (`LEGAIA_BATTLE_LEAF_REGROUNDED=1` raises it; a [decided default](../engine/decided-defaults.md)). Engine-wide it fails on the rows below, so it is not a candidate default until they are fixed. Grade `capture`.

| Row | Fitted line | Regrounded price |
|---|---|---|
| `evil_medallion_rage_battle`, `cast` | `0.8493` | `0.9533` |
| The steal, `cast_core` | `0.8967` | `0.9040` |
| The `609` battle stills; the other rows of the 45 cast states | - | no change (under `0.0005`) |
| `jou_noa_chain_mid`, image | `.9996` | `.9648`, cues unchanged |
| `noaru_barra_v2_pre_multi_cutter__65`, image | `.9994` | `.9877`, cues unchanged |
| Ropeway, load hold | `.986` | `.947` |
| Ropeway, exit fade | `.997` | `.966` |
| Battle-end set | - | eighteen rows fall, among them Garmel's results holds a vsync long and three films' end `rand()` words |

The gain on the medallion comes from its two one-ghost `0x1F` frames, which price `712` and `715` where the line's `726` crossed the step-`4` threshold; Mednafen reads `708` and `709`, on a census that matches the interpreter's leaf by leaf on the recording's images. The stills do not move because they run on seeded steps.

With the frame span fixed at an end of `6` hblanks, the ropeway's results hold and exit fade take retail's `258` and `66` under this price, which settles the span half ([the frame step](frame-step.md)). The rest is the CD reads. Priced on the passes above (`END_READ_START_WORK`), without their sectors, the battle ends score:

| Film | Compared with | Regrounded, before the span and read terms | Regrounded, with both |
|---|---|---|---|
| Both garmel films | `.980` | takes retail's steps (`garmel_levelup_vahn`) | `.990` |
| `ropeway_noa_javelin_kill` | `.990` | `.942` | `.982`, retail's pose, stream hold `30` |
| `jou_gala_ironhead_kill` | `.9885` | `.9827`, end words dealt differently | `.983` |

- Before those two terms the ropeway's Done band, stream hold and results hold priced `505..516` where retail's ring keeps step `3` on entries of `512..541`, which the interpreter's frames do not carry (its early Done band reads `10` to `25` over the runner and its blanks' interrupts). At step `2` the span law (`FRAME_END_HBLANKS`) gave a `506..510` frame three vsyncs where retail's exit fade runs such frames in two, and the results hold ran `60` vsyncs long.
- With the span fixed and the reads unpriced, the Done band falls to step `2`, the stream hold ends two vsyncs early and the pose pick draws another word (`0x13` against `0x12`, `.854`).

## Rows still off under the regrounded price

The `rand()` and length rows of the garmel and ropeway films still differ. Compared vsync by vsync, the causes are these. None is a missing read. Grade `capture`.

- Garmel's two films: the price is `20..30` hblanks over retail through the load and results holds (`465` against `437..449`, `480..484` against `448..462`). The results hold's first pass is dear on both sides (retail `493`, the port `517` with its read), crosses `0x1FF` in the port, and sixteen passes then run at step `3` where retail's run `2`. The hold ends a vsync long and the exit fade draws other words.
- The ropeway: the Done band prices a flat `506..510` where retail's entries scatter `498..532` around the same mean. The ring keeps the maximum of sixteen entries, so retail's step stays at `3` while the port's falls to `2` sixty-three vsyncs in. The scatter is not a read, since the `--cd-trace` recording starts none between the band's first pass and the stream request. The retail interpreter with GPU DMA timed (`--mode dma`) prices the same frames `488..496` from a state inside them.
- `jou_gala_ironhead_kill`: the shout's polled frames (`p_kind` loaded) take their length from the census work under the polls. `11` hblanks less closes one a vsync early (tick `417` against `418`), which moves every later `rand()` draw by a vsync.
- `gaza2_s81_kill`: the results hold is a vsync short with any pricing, and the recording is the reason. The hold's second pass, the results frame, costs the port `1034` hblanks and takes four vsyncs at the span law's end of `6` (five at `20`). On the cached recording retail's takes five (its ring stores the clamp `0x2BC`) and the hold `256`. On a fresh `--cd-trace` recording (`captures/film-retail/_w75-s2b/gaza2-cd`) the same frame ends its work at `844.6` hblanks and takes four, and the hold reads the port's `255`.
- The flute items (`0x98`, `0x99`): a frame of the cast prices about `5` hblanks under retail's.
  States inside `0x99` on Gobu Gobu show the hidden monster's node dark and its tick leaving at its
  head, as the port prices it. On one of them retail's tick pass and frame driver together take
  `35442` cycles where the port's `ticks` column holds `14750`. The creature's own tick is among
  what the column leaves out; the rest is not separated. The films' length does not show it. Grade
  `capture`.
- `map01_gobu_wipe`: the wipe's polled frames cost the port `1298` and `1290` hblanks. Retail's take five vsyncs, so they end past the edge at `1303`. The port takes four on each.

## Frames under a module's voice line

A voice line's frames carry the same offset, multiplied by the share of the CPU the CD polls take ([a line's frames](frame-cost-hud.md#a-lines-frames-carry-the-offset)). `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, with every cue in place and `0x6E` at `1.000`. What is left is arm 4 under the module's line, `349` retail vsyncs against `297` engine ticks.

With every counted term in, the polled-leaf price runs that arm `318` and makes Call Wave's arm 2 too long ([the ring builds](frame-cost-cd.md#the-ring-builds)). The `koru_pre_*` stills read `1.000` when seated on the backdrop weight their screen drew and the held pass's walker task ([the walker tasks](../../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), so the arm's length is the film's only residual. Grade `capture`.

## Explanations ruled out

- The interrupts as the source of the offset. With the pad exchange charged, the interpreter's run of a pass is `1` to `6` hblanks under its recording, interrupts included ([settled battle](../../reference/re-settled-threads/battle.md)). On Gobu Gobu's state every routine matches the recording to `10` cycles, and the ring's last `2` hblanks are the counter's own reading ([the pad exchange](../../tooling/retail-frame-cost.md#the-pad-exchange)). Grade `capture`.
- Correct prices per primitive on their own. Priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets are wider than on the fitted prices, because the fit's terms compensate for each other.

Some strikes are low for other reasons. Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member in mid-fade near the lens moves the replay's gate, and on Moldy Worm and Devil Pump the difference is one bearing unit. Death Trigger parks in `0x19` under the capture's seats.

## Next step

The unit prices are settled in the grounded table. What keeps it opt-in is the battle-end gate, which reads `28` rows under its baseline with it, and the passes at a threshold. A move-VM part is priced by its own path ([paths of a part](frame-cost-grounded.md#a-parts-paths)); an acting seat's tick is still a mean ([the terms](frame-cost-grounded.md#effect-of-a-single-pass)).
