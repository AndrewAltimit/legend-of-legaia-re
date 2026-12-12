# Frame step: the CD's share

Part of [battle stage and camera](../battle-stage-camera.md): the CD stop watch, a line's clamp, an arts shout's seek, read and window, the polls' law, ring builds and the CD timing machine.

## The CD stop watch

The clip player `FUN_8003D53C` hands the drive to the sequencer
`FUN_8003D764`, installed as the CdSync callback, and from the clip's start that callback polls
the head until it passes the clip's end sector (`gp+0x974`). Its state word `gp+0x928` picks the
arm (the jump table at `0x800111C4`): on a command's completion one arm issues `GetlocL`
(`li a0,0x10` at `0x8003D984`, the state up one); the next converts the reply to a sector
(`FUN_8005C42C` at `0x8003D9D0`) and, short of the end, issues `GetStat` and steps the state back
(`0x8003DA10..0x8003DA28`), or past it moves to state `9`, the `Pause`. Every command goes out from
inside the CD interrupt (`FUN_8005DAB0`'s completion callback, `jalr` at `0x8005DB54`), so the
polls run back to back for the whole clip and take whatever share of the CPU the drive's response
time leaves them. The frame's own work runs in the gaps, and the frame stretches by the share.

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
cost `384`, `375`, `313` and `341` hblanks, where the work of the same arms on PCSX-Redux is `408`,
`403`, `309` and `326`. Re-read at the console's share, the nine summons the mednafen frame-cost
films cover agree with mednafen's per-arm steps on `.69` of the band's vsyncs, against `.13` for
the PCSX-Redux table, and the agreement does not move for any share from `0` to `.10`. What is
left is mednafen's side: its CD-seek arm 2 reads `3` where PCSX-Redux's reads `1`, and its full
parties' light arms run a step higher. Guilty Cross's arms read `3` at the console's share, as
mednafen's ring does.

Mednafen's CD answers between the two: an argument-free command `20815..23815` cycles
after it, and its polls take `.22` of its CPU, measured on the same frames with the CdSync
callback cleared ([emulator timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)).
So a Mednafen still's image child runs Mednafen's own timing (`CdTiming::Mednafen`) unless
the parent names another, as a PCSX-Redux still's runs PCSX-Redux's whatever the parent
names (`retail_compare_image.rs`). A summon band a Mednafen recording covers end to end
reads that recording's steps (`MEDNAFEN_ARM_STEPS`: Theeder's `3`, `1`, `1`, `2`, `2`,
`3` on arms 5, 7, 8, 9, 12 and 13, between the console table's `2` and PCSX-Redux's `4`);
every other frame prices as a console's. Over the corpus's `62` Mednafen battle stills:

| State | PCSX-Redux's timing | Console's | Mednafen's |
|---|---:|---:|---:|
| `theeder_summon_value_rows_rising` | `.842` | `.804` | `.842` |
| `theeder_summon_value_rows_parked` | `.916` | `.913` | `.916` |
| `cort_guilty_cross_mid_cast` | `.985` | `.989` | `.989` |

and no other channel of any of the `62` moves. Theeder's two frames are not held by the step:
at Mednafen's steps they read as at PCSX-Redux's. What held them was the victims' ground: the
replay knocked two Giliums back a second time from where the capture held them, and seated on
the same cast's `0x33` grounds both read `.999` ([retail-compare](../../tooling/retail-compare.md#battle-states)).

The item and Spirit clips run the same stop watch, so the clamp they hold PCSX-Redux's ring at is
the same artifact: `XA_STREAM_FRAME_COST` (`1063`) is a frame of about `370` hblanks of work over
the third of the CPU the polls leave. So the arm tables' whole-screen `4` is, on most voiced arms,
PCSX-Redux's CD timing and not the draw. Grade `disassembly` for the stop watch, `capture` for
both emulators, `docs` for the console.

## Where a line's clamp ends

A capture-band module's line loads the frame from its `CdlReadS`
to its `Pause`. The clip player puts the end sector `ceil(span * 2.5)` past the start
(`(span * 150 + 0x95) / 60`, `0x8003D698..0x8003D6D8`), the drive's double speed over the
span's vsyncs; the stop watch converts each `GetlocL` reply to a sector and, once it passes
the end (`slt v1,v1,v0` at `0x8003D9E0`), steps to state `9`, whose arm sends `Pause`
(`li a0,0x9` at `0x8003DA6C`). The module issues `CdlSetloc`, `CdlSeekL`, `CdlSetmode`,
`CdlSetfilter` and `CdlReadS` on the dispatch's own vsync, so the read runs from the cue. On
PCSX-Redux the head runs behind the clock, the emulator deferring a sector while a poll's
interrupt is pending. Twelve `--cd-trace` recordings of the enemy films' lines read the
`Pause` `13` vsyncs plus `13` a thousand of the span past it, each within one vsync of the
fit:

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

The frame cost ends with the polls: Call Wave's frames read the clamp from vsync `37` to
`530`, three after its `Pause`, and the step falls from `4` to `3` on the next pass, the
clamped entries reading `3` in the ring. Port: `frame_clock::xa_read_tail_vsyncs`, the load
window a capture-band module's line opens (`World::arm_battle_xa_load_window`); the cue
funnel's clips keep [`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch), which counts their seek.

The arm tables do not see the line end. A capture arm's [table step](arm-step-table.md#what-the-arm-step-table-is)
is what retail's frames ran under it, and where the line ends inside the arm that is the
clamp's `4`; held at the table, Call Wave's arm 2 ran `4` to the end of the arm, forty vsyncs
past retail's drop, and every ring the arm seats ran a step long
([renderer port](../renderer-port.md)). An arm whose `4` is the line's alone
(`cast_module_frame_step::CAPTURE_ARM_LINE_CLAMPS`, ten arms read off the enemy films: past
the line retail's frames run `4` on under a tenth of their vsyncs) prices its own work once the
line stops loading (`World::stage_pass_frame_cost`). No pass count holds that edge: the line
is a span of vsyncs, and the two Zeto Call Wave films drop on other passes. The arms a line
ends inside that keep their table are work: Thunder Storm's arm 6 runs `4` on `.98` of its
frames past the line, Chaos Flare's arm 8 on all of them, and priced on the census both fell
(the three Thunder Storm films `-.019` to `-.023`, Chaos Flare `-.019`). Big Wave's arm 7 and
Power Up's arm 2 take the row and still run `4`: the census prices their frames past the line
at `890` and `720`, over retail's. Grade `disassembly` for the end sector and the `Pause`,
`capture` for the tail and the arms.

The same recordings fix two lines. The split body of PROT 0940 calls
`0x141` for Divide and `0x1A9` for any other action (the `li a0,0x1a9` in the branch's delay
slot at `0x801F7994`), and Jette's Clone dispatches `0x1A9` (`473` vsyncs), not the scan's nearest `0x141` (`286`),
so its arm 3 holds step `4` to the Done band on the line, as the port's does. PROT 0962's fork on the head monster sits in the body
Ultra Charge (`0xA5`) runs; Blade Breath, Thunder Needle and Gigaton Press call their own
`0x18B`, `0x18C` and `0x18D`, not the fork's `0x18E` (`702`), and the port calls the same:
Thunder Needle's arm 4 runs `272` vsyncs for retail's `255`
(`battle_cast_cue::forked_head_cue`). Grade `disassembly` and `capture` (`--sfx-callers`).

## An arts shout's seek

Where the polls open depends on where the head stands. The battle
seek-ahead selector `FUN_8004DA00` parks the idle drive on the acting member's long bank
`(char - 1) * 2` for an Attack (`0x8004DAFC`), and re-parks it once each clip's read is done. The
anim commit's voice sites (`FUN_8004AD80` into `FUN_8004C140`, then `FUN_8003D53C`) start a
shout from that bank or from another file. PCSX-Redux answers a `CdlSeekL` to the parked sector in
`21k` cycles and any other seek in `1827k`, whatever its distance: every clip seek of the arts and
enemy `--cd-trace` recordings reads one or the other. So a parked shout loads its own pass from the
start (Frost Breath's `CdlSeekL` lands `47k` cycles into the frame, which runs `8` vsyncs), and a
seeking one leaves its pass to its step and opens the polls part way into the next (Dragon Fangs'
first line: the cue pass runs `3`, `CdlReadS` lands `0.66` vsyncs into the next pass, which runs
`7`). The port times the polls from the cue's pass
(`frame_clock::ARTS_SHOUT_PARKED_POLL_HBLANKS`, `ARTS_SHOUT_SEEK_POLL_HBLANKS`,
`World::time_arts_voice_seek`), the work before the first poll at full speed and the rest under the
polls. With the cue-pass-free onset the other clips keep, the shout's first `0x1F` passes run step
`3` where retail's run `4`, every cursor cut of the per-art attack camera comes a pass late, and the
arts films' sustained camera error reads `8.4` px; timed from the seek it reads `2.2`, Frost Breath
`1.1` against `15.3` and Tornado Flame `0.9` against `15.6`. Grade `capture` for the seek times and the
films, `disassembly` for the parked bank.

## An arts shout's read

`--cd-trace` recordings of Gala's Chain
(`jou_gala_chain_open`, span `48`) and Sonic Javelin (`ropeway_noa_sonic_javelin_open`,
span `44`) time the whole read: the cue pass issues `CdlSetloc` and `CdlSeekL`, the seek
answers `3.24` vsyncs later and the next frame issues `CdlSetmode`, `CdlSetloc`,
`CdlSetfilter` and `CdlReadS`, and the stop watch `FUN_8003D764` polls `GetlocL` /
`GetStat` until the `Pause` (`0x09`), `62.3` and `58.2` vsyncs after the read: `14` past
the span both times. [`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch)'s `20` is the drive word's
clear counted from the cue, which runs the port's polls two or three vsyncs past retail's on
a seeking shout. The fully polled frames run eight vsyncs, `1851..1930` hblanks, where the
passes beside the line cost `624..671`: `2.97` over the unloaded work, where the port prices
`2.78`. Cost less the interrupt spans reads `511..577` there, under the unloaded work,
because the exception exits are the poll's too, which is why that measure read the share
low. The cue pass costs its keyframe decode over its neighbours
([an art's keyframe decode](frame-cost-gpu.md#an-arts-keyframe-decode)): `715` against `629`, `743` against
`628`. Port: `ARTS_SHOUT_READ_TAIL_VSYNCS`, `ARTS_SHOUT_POLL_WORK_RATIO_MILLI` and
`xa_poll_tail_cost`, behind `WorldToggles::battle_arts_shout_cd`
(`LEGAIA_BATTLE_ARTS_SHOUT_CD=1`), off by default: on the arts films the image reads higher
(`.9476` against `.9455`, Slash Kick `.976` against `.911`) and the port's voiced frames read retail's
lengths (Ironhead's clip-`5` frames `7, 7, 7` beside retail's), but the Super Arts' camera
falls (sustained error `1.88` px against `1.46`, Tri-Somersault `12.0` against `7.2`), whose Super
line's frames still run a vsync under retail's `9`. Grade `capture` for the timings,
`disassembly` for the sequencer.

## An arts shout over the census

By default (the toggle off) a shout's polled frames are
priced over the census's own work of the pass, and that work reads under retail's: what is
left of a polled frame between its CD interrupt spans carries the exception exits too, so
`2.78` over it, the ratio the capture-band lines read on retail's own work, runs the arts'
polled frames a vsync short. Each polled frame of four `--cd-trace` recordings (Flying Knee,
Tri-Somersault, Gala's Chain, Sonic Javelin) over the engine's census work on the paired tick
reads `3.06` to `3.38` by film, and `3.2` puts the frame's span on retail's vsync count for
`35` of the `73` frames where `2.78` puts `21`. Port: `ARTS_SHOUT_CENSUS_RATIO_MILLI`
(`arts_shout_census_cost`), on PCSX-Redux's timing only. The fit holds arts shouts alone, so
every other line keeps `2.78`. Grade `capture`.

Over the whole arts film set (`424` fully polled frames) the ratio that puts the most frames on
retail's length is `3.1` (`.73` of them, against `.68` at `3.2`), but filmed it moves the set's
mean by `+.0007` with Tornado Flame down `.0145`, so the port keeps `3.2`. The census reads these
fights' unloaded frames about `8` hblanks high, and the ratio multiplies that error, so a polled
frame's length near a vsync boundary is decided by the fight's offset
([a fight's offset](frame-cost-leaves.md#a-fights-offset-is-the-price)).

## An arts shout's window

In short: while an Art's voice clip streams, the CD polls slow every frame, and this passage pins when that slowdown ends: at the drive's `Pause`, a little after the clip itself. The `--cd-trace` recordings of the arts films time twenty-six
shouts from `CdlReadS` to the stop watch's `Pause`. The read outlasts the clip's span by `14`
vsyncs on the `44`..`51`-vsync shouts, `15` on the `54`..`90`, `16` on the Super Arts' `180`
and `18` on the Hyper Arts' `323`..`366`: `13.7` vsyncs and `12` a thousand of the span, the law
the module lines' tails read (`xa_read_tail_vsyncs`). A seeking shout issues `CdlReadS` `3.20`
vsyncs after its `CdlSeekL` and a parked one `0.04` after. Counted from the opening of the cue's
pass that is `span * 1.012 + 17.5` vsyncs on a seeking shout and `span * 1.012 + 13.8` on a
parked one (`frame_clock::arts_shout_window_hblanks`), where the default window, the cue's span
plus the drive word's tail (`XA_READ_TAIL_VSYNCS`), is `span + 20` for both. The polls stop
part way into a pass, and that pass runs the rest of its work at full speed
(`xa_poll_tail_cost_hblanks`): Flying Knee's last loaded `0x20` frame runs `5` vsyncs on
both sides, where the default window runs it `9`.

Port: `WorldToggles::battle_arts_shout_window`, on (`LEGAIA_BATTLE_ARTS_SHOUT_WINDOW=0`
restores the cue's span plus the drive word's tail). The image channel pairs frames on the game
clock, so a frame's length shows there only through the passes a window covers, and the arts
films read `.9835` against `.9834` with no film down (Super Ironhead `+.0014`). The wall clock
is where it shows: over the arts films' `65` strike-state segments (`0x1E`..`0x20`) the port's
ticks stand `52` vsyncs from retail's summed film by film, against `123`, and `8936` in all
against retail's `8938`, where the default window runs `9035`. A flat tail of `13.5` vsyncs, the
short shouts' reading, ends the long lines two to four vsyncs early: Tri-Somersault's film reads
`.919` on it.

On retail's trajectory the same recordings put the ratio of a polled frame's cost to the
leaves' work at `3.11`, not `3.2`: the share of the `356` fully polled grid frames whose span
lands on retail's vsync count reads `.67` / `.81` / `.86` / `.83` / `.77` at `3.0` / `3.05` /
`3.1` / `3.15` / `3.2`. A plain run does not follow it
(`WorldToggles::battle_arts_shout_ratio_milli`, `LEGAIA_BATTLE_ARTS_SHOUT_RATIO`, thousandths;
the default stays `3.2`). With the window at `3.11` the arts set reads `.9821`, Tornado Flame
`.978` against `.997` (one more pass costs over `0x2D0` under the line's last vsync) and Dragon
Fangs `.929` against `.939`. Each loaded pass is a knife edge at either ratio: a frame within `25` hblanks of a vsync
boundary (Super Ironhead's `1581`, `1574` and `1565` at `3.2` against the `1558` that parts six
vsyncs from seven) moves every later pass boundary by a vsync, and a `Pause` within a vsync of a
pass boundary decides whether that pass costs over `0x2D0`. Grade `capture`.

## The polls' share is one law

Each poll is a command, its answer `0x800` cycles on, and the
response dispatcher's work, issued back to back from the CD interrupt, so a polled frame's
share of the CPU does not depend on which clip polls. The `75` enemy `--cd-trace` recordings
read it: over their `7784` fully polled frames (more than `50` polls) a frame costs `2.91`
times its work less the CD interrupt spans (quartiles `2.89` and `2.95`, film medians `2.88` to
`2.99`), one poll every `5440` cycles, and the drive raises almost no data interrupt during a
line (one to four a recording), so the clip's sectors add nothing. What the lines differ in is
the census's work against retail's on those frames: Death Game's polled frames read `1.02`
times the census line, Lapis Wave's `1.11`, Doomsday's `1.12`, Xain's strike `1.43`. The
census's error on the same fights' unloaded frames does not carry over (Lapis Wave's unloaded
frames read `.977` of the census), so the per-fight offset is not what parts the lines, and
taking it out first is not grounded.

What the census misses on those arms is read off the retail frame runner on states written
inside the films (`LEGAIA_RAM_AT`, `retail-exec battle-cost`). Neo Star Slash's arms 5 and 6
cost retail `956` and `1448` hblanks of work where the census priced `680` and `912`. On the
runner, arm 5's frame spends `653k` cycles in `20` calls of the table renderer `FUN_8002735C`
and arm 6's `1.24M` in `33`, and `--mode bodies` puts `20` of them on the caster's seat: PROT
0960 raises the caster's render node `+0x42` as arm 4 hands over (`sh v0,0x42(v1)` at
`0x801F7044`) and clears it in its `0xFF` arm (`0x801F74A4`), so the card draws through the
table renderer under the floor row's clip, as a sinking body does. The port seats the caster as
a floor-clipped body for those arms (`World` capture band, PROT 0960), and the census prices
the walk whole: arm 5 reads `884`, arm 6 `1106`. Arm 6's other `13` calls are an actor-list
draw (`FUN_8001ADA4`, its second list) of an actor with `+0x42` raised that the port does not
seat yet. Doomsday's arms 4 and 5 run unpolled and still read `867` and `859` against the
census's `696` and `690`; the derived pricing reads `776` and `785`, its kind-4 mesh builds
(`38` a frame in arm 3, `177` hblanks on the runner) holding most of the difference, where the
leaves' line charges the pool's children at a flat price. Lapis Wave's arm 1 reads `395` on the
runner against the census's `362`; the rest of its polled frames' `447` is the polls' own
lengthening of the work. Grade `disassembly` for the `+0x42` writes, `capture` (runner) for the
counts.

## The ring builds

In short: an effect that is a ring, wall or crown has its mesh rebuilt on the CPU every frame, which the fitted prices do not charge for; the port charges it at retail's own cycle counts. The leaves price a kind-4 effect node's links and its part's tick, not its
mesh build. The ring builder `FUN_80028158` costs one price per mode and count, on a line per
mode: the retail runner (`retail-exec battle-cost --mode builds`, four frames of every film state
and of states inside Call Wave and Neo Star Slash, `3958` calls) reads every call within a few
cycles of it.

| Shape | Texture | Fixed | A count | Counts read |
|---|---|---:|---:|---|
| `0` | none | `786` | `291` | `6..32` (a shadow's `24`: `7768`) |
| `0` | `1` | `1012` | `1580` | `16`, `24` |
| `0` | `2` | `885` | `1466` | `6`, `10`, `12` |
| `0` | `3` | `889` | `1477` | `8`, `16` |
| `1` | | `782` | `989` | `1`, `4`, `10` |
| `3` | | `786` | `983` | `3..32` |

Inside Zeto's Call Wave (`garmel_zeto_pre_call_wave`, states `104`, `404` and `560` vsyncs into
the recording) the builder runs `27` to `38` times a frame for `74` to `107` hblanks, and the
leaves read the runner's work `60` to `100` under on the frames that carry them (arm 3's unloaded
frames `447` against `516`). Priced at the builder's own cycles, unscaled like the walker's
(`frame_clock::leaf_build_work` over the census's `DerivedUnits::effect_build_cycles`, the
shadows' builds left to the shadow unit), the leaves land within about `15` of the runner there,
and Doomsday's arms 4 and 5 (`cort_evolved_card_pre_doomsday__B4`) run `33` and `16` passes for
retail's `32` and `16`, against `40` and `21`. The derived table's build price (`6386` and `59` a
segment) matches the shadow's count alone. Port: `WorldToggles::battle_leaf_builds`
(`LEGAIA_BATTLE_LEAF_BUILDS`, on; `=0` leaves the builds unpriced), a node the list walk
skips (`+0x10 & 0xA`) building nothing.
Grade `capture` (runner).

Under a module line the builds are what the polls' share is missing without them. On the enemy films'
fully polled frames (`6200` on the `79` line-loaded films, each paired with retail's frame by
state and ordinal) `3.2` times the leaves' work puts the frame's span on retail's vsync count for
`.634` of them with the builds and far-arm parts priced, against `.432` without, and the spans
summed run `525` vsyncs under retail's against `4446`: the arts shouts' share is the lines' too.
Filmed with both terms (Rolling Flare's body seating no record,
[cast module](../cast-module.md)), the four sets move by `-.0056` summed
over `226` films with no film down past `.01`: the `110` enemy casts `.9774` to `.9773` (Blazing
Slash `-.006`, Neo Grude's Power Up `-.004`, Doomsday `+.0025`), the `22` arts `.9814` to `.9822`
(Frost Breath `+.017`), the Seru films unmoved, the `65` strikes `.9928` to `.9926` (Cort's
strike `-.008`). With the polled-leaf price as well
(`WorldToggles::battle_polled_leaf_cost`), the line-loaded enemy films read `.9797` against
`.9802` (`10` up, `4` down): Blazing Slash `+.030`, Megaton Press `+.015`, Lucifer's Cross Beam
`+.013`, Big Wave `+.013`, Orb's Heal `+.010`; Call Wave `-.046` (lone target) and `-.019`
(whole party), Spore Gas `-.007`, Astral Wave `-.006`. The far-arm parts and the polled
price stay off.

Frost Breath's return (`garmel_noa_frost_breath_open`) is the arts film the builds decide.
Its `0x20` state holds two texture-`1` rings of `24` for nine frames after the shout's polls
end, `38928` cycles each on the runner (a state `396` vsyncs in: six builder calls for
`108928` cycles, four shadows among them, against four for `31072` once the rings are
gone), and the `--cd-trace` recording costs those frames `727..763` and the next `663`.
The leaves price them `711..719` and step `3` where retail runs `4`; with the builds they
price over `0x2D0` and the film reads `.999` against `.982`.

The builds are on by default with the trail's sweep
([a weapon trail's sweep](frame-cost-hud.md#a-weapon-trails-sweep)), the far-arm parts and the polled-leaf
price off. The two on against both off, one build on fresh recordings of the sets:

| Set | Films | Off | On | Plain step agreement off / on | Films past `.002` |
|---|---:|---:|---:|---|---|
| Party arts | `22` | `.9862` | `.9870` | `.979` / `.983` | Frost Breath `+.017` |
| Monster strikes | `65` | `.9956` | `.9955` | `.988` / `.988` | Cort's strike `-.008` |
| Enemy casts | `28` | `.9808` | `.9807` | `.951` / `.962` | Doomsday `+.0025`, Shadow Break `-.0034` |
| Seru casts | `10` | `.9949` | `.9949` | | none |

The arts' passes off retail's step fall from `56` to `45` of `2698`. Four strikes carry a
build at all (Cort's, Grude's, Heavy Grude's, Songi's, four to fifteen passes each): Cort's
is the one that moves, with no pass off retail's step either way. Grade `capture`.

What holds the polled price is Call Wave's line end. Its arm 2 runs retail's `58` step-`4`
passes, and the line ends within one pass of retail's (whole party) or four (lone target),
against two short by default; arm 3's image follows the pass the line ends on, a three-pass
cycle of its effect's draws (`.71` and `.79` against `.93` and `.91`). Grade `capture`.

With the builds, the HUD and the list walk under the polled price the two lines part
further. Gigaton Press (`nilboa_koru_pre_gigaton_press`) reads `.996` against `.989`, its
arm 4 `318` ticks for retail's `348` vsyncs against `297`; Call Wave on the whole party
reads `.957` against `.980`, its arm 2 `539` ticks for retail's `515` against `491` and its
arm 3 `.777` against `.911`. So the share at `3.2` runs Gigaton's frames `9%` short and
Call Wave's `5%` long with every counted term in: the lines differ by more than the terms
the census lacked, and Call Wave's arm 3 follows the pass its line ends on either way.
Grade `capture`.

## A far-arm part

Neo Star Slash's arm 6 frame (`state_01253`, inside
`gaza2_card_pre_neo_star_slash`) calls the table renderer `FUN_8002735C` `13` times outside any
body draw, each directly under the actor render's second list (`0x8007C350`, the effect nodes)
and each followed by two ring nodes' builds (counts `6` and `12`): `13` model parts with their
`+0x42` raised, which the model loop sends down its far arm (`bne s7,zero` at `0x8001B454`),
`31k` to `45k` cycles each, `222` hblanks of the frame. PROT 0960's body writes `+0x42` only on
the caster's node (`0x801F7044`, `0x801F74A4`), so the parts' come from their own move-VM state.
The census walks such a part's objects as a floor-clipped body's (`SummonPartDraw::object_effect_kind`,
`WorldToggles::battle_far_arm_parts`, `LEGAIA_BATTLE_FAR_ARM_PARTS`): arm 6 reads `1267..1391`
against the runner's `1349` and the default's `1064..1135`. The film does not move, its arms
being table-stepped. The draw clips such a part as it clips a body
(`World::part_draw_vram_mesh_viewed`) and draws it single-sided. Grade `disassembly` for the arm,
`capture` (runner) for the calls.

## Viguro's offset is the HUD

Thunder Burst (`jou_viguro_v3_thunder_burst`) prices its `0x2B`
frames `491..498` where retail's ring reads `503..533`, and the step falls to `2` once the
opening's dear entries leave the ring. On the runner (states `5`, `11` and `17` vsyncs in) the
frames cost `481..487` interrupts out, so retail's are the runner's plus `18..41` of interrupts;
the census's counts match the runner's leaf for leaf, and the derived pricing's `12` hblanks
short of the runner are the template tick: `46562` cycles a frame (`168` packets, the roster
panels up) against the table's `23750`. Under the HUD term (`LEGAIA_BATTLE_LEAF_HUD=1`) the frames
price `500..507`, still under the `0x1FF` rung retail's `513..533` entries cross, and the film
does not move. Grade `capture` (runner).

The module lines price the polled frame at `2.78` times the one-price line, under the census
leaves' work. Priced like an arts shout's, at `3.2` times the leaves' work
(`WorldToggles::battle_polled_leaf_cost`, `LEGAIA_BATTLE_POLLED_LEAF=1`), the enemy films'
fully polled frames land on retail's vsync count on `.491` of `2561` against `.346`, the step
agreement reads `.955` against `.952`, and Neo Star Slash's cues come to `1.0`. Filmed over the `79`
enemy films a line loads, the mean reads `.9782` against `.9773` (`26` up, `21` down): Blazing Slash
`+.037`, Big Wave `+.013`, Lucifer's Cross Beam `+.012`, Orb's Heal `+.010`, but Call Wave on
the whole party falls `.017` (the arm after its line, `.77` against `.91`), Spore Gas `.008` and
Megaton Press `.006`. One drop past `.01` keeps it off by default. The arts films do not move.
Call Wave's fall is not its arm 3's frames: under the toggle they run retail's steps and spans
pass for pass where the default runs its first two passes a step long. It is the arm before:
in both runs the engine's line loads arm 2's last six passes at step `4` and `6` to `8` vsyncs
where retail's line has ended and its frames run `2` to `4` vsyncs at step `3`, so arm 2 ends
`4` game units ahead of retail's, and under the toggle one pass and `5` units ahead. Arm 3 then
reads on another phase of the frame lattice. The line's end, not the share, is what holds it.
The ratio over the line stays a toggle as well (`WorldToggles::battle_module_line_ratio_milli`,
`LEGAIA_BATTLE_MODULE_LINE_RATIO`): at `2.9` the same films read `.9752` against `.9774`
(Megaton Press `-.160`, Death Game `-.055`, Call Wave `-.037`), the arms under Megaton Press's
line running past retail's.
Grade `capture`.

A polled frame's end also runs under the polls: over the `80` fully polled frames of five
recordings (the four above and Vahn's Chain late) the recorded cost reads the frame's vsync
count right on `79` for any frame end from `28` to `40` hblanks, and on `76` at an unloaded
frame's `20`. Priced at `34` on the arts shouts' polled frames, the arts
films move by `.0004` on the mean and none gains (Tornado Flame `.917` against `.924`): the port's
voiced frames already land on retail's lengths through the census ratio, so a polled frame keeps the unloaded end
(`FRAME_END_HBLANKS`).
Grade `capture`.

## Port

`WorldToggles::battle_cd_timing` (`CdTiming`) picks the machine. `PcsxRedux`, the
engine's default and every harness's, keeps the recordings' tables, the clamp `1063` and the
overrun. `Console` is what players run: both play hosts seat `PLAY_BATTLE_CD_TIMING`
(`play_cd_timing`; `LEGAIA_BATTLE_CD_TIMING=pcsx-redux` on a native session and the play page's
PCSX-Redux battle pacing box restore PCSX-Redux's), and `cast-sequence.py --console-cd` films it. On it the
summon arm table and the capture band's (`CONSOLE_ARM_STEPS`,
`CONSOLE_CAPTURE_ARM_STEPS` in `cast_module_frame_step`) are the PCSX-Redux tables with each arm a
clip spans re-read at the console's share over `--cd-trace` recordings of the same casts
([`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)), and an item's, a Spirit's or an arts
voice's frames from the pass after the cue cost their base over `.935`
(`console_poll_cost`), inside their step. The retail-compare child of a PCSX-Redux capture runs
`PcsxRedux` whatever its parent named, and any other child `PcsxRedux` unless the parent names
one. `Console` is the closer model of a console, so it is the players'; the harnesses keep
PCSX-Redux's because the films and stills are PCSX-Redux recordings, which it scores lower by the
artifact's size, and switching the machine re-deals the full-game ladder. The five enemy casts
that lost cues on it lost them to the deal and the pass lattice, not to a cue test on the step
(below).

Measured with the console's timing against mednafen, which is the nearer machine for this term:

| Instrument | PCSX-Redux timing | Console timing |
|---|---:|---:|
| `audio-pcm.py` cast channel, Guilty Cross | `.8594` | `.9813` |
| `audio-pcm.py` cast channel, Zenoir | `.8549` | `.8296` |
| `retail-compare`, `cort_guilty_cross_mid_cast` image | `.966` | `.988` |
| `retail-compare`, `vera_summon_mid_cast` image | `.986` | `1.000` |

The other eight casts of the PCM channel and the other twenty-nine mednafen mid-cast stills do
not move: the channel's and the stills' seeded step outranks the arm tables on most of them.
Zenoir's fall is the arm the console reading leaves alone: mednafen runs its arm 3 at `3`, where
both tables run `1`.

Against the PCSX-Redux films the console timing is the recordings' artifact taken out, so the
films fall, and that fall is the artifact's size: the Seru films' mean reads `.8658` against `.9065` on the default timing,
the enemy casts' `.8675` against `.8949`, the monster strikes' `.963` on both. The cue channel
holds on the Seru films and the strikes. Of the five enemy casts below, four score lower on it and Glare holds, and none of the five
is a body that emits its cue off a step-dependent test. Run on retail's `rand()` words, the console
timing plays every cue the default timing plays:

| Film | Default | Console | Console, retail's words |
|---|---:|---:|---:|
| `korb2_medusa_glare` | `1.000` | `1.000` | - |
| `retona_lip_king_kiss_of_death` | `1.000` | `0` | `1.000` (`--rand-at 0x70:4`) |
| `nivora_duel_pre_plasma_strike__7B` | `.917` | `.667` | `.917` (`--rand-track`) |
| `cort_evolved_card_pre_doomsday__B4` | `1.000` | `.917` | `1.000` (`--rand-track`) |
| `korb2_aluru_cannon` | `1.000` | `.833` | - |

The longer frames change how many passes draw before an arm's roll, so the roll is dealt again.
Kiss of Death's arm-4 roll comes up odd, the miss that keys no cue (the victim's HP stays
`1133`); Plasma Strike's hits key other cues (`0x4A`, `0x60` and `0x61` where retail keys `0x0C`
and `0x249`); Doomsday keys two more in arm 6 (`0x62`, `0x10`). Aluru Cannon keeps all six cues, and one, `0x56` in
state `0x2C`, lands `7` ticks off retail's where the score allows `6`: a cue on a pass the films
place on PCSX-Redux's lattice. Glare's cue holds its pass. So the cue losses are the deal and
the pass lattice, both the harness's to seat, and not a defect of the timing. On the default
timing each film reads the base engine's score and the cue ratchet passes on all three sets.
