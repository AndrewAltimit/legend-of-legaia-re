# Frame step: the CD's share

Part of [battle stage and camera](../battle-stage-camera.md): how CD polling during a voice clip
stretches battle frames, when it starts and ends, and which machine's CD timing the port runs.

<a id="the-cd-stop-watch"></a>
## CD stop watch

While a voice clip plays, the game polls the CD drive from the CD interrupt, back to back, and
every frame of the clip takes longer. The clip player `FUN_8003D53C` hands the drive to the
sequencer `FUN_8003D764`, installed as the CdSync callback, and from the clip's start that
callback polls the head until it passes the clip's end sector (`gp+0x974`). Its state word
`gp+0x928` picks the arm (the jump table at `0x800111C4`): on a command's completion one arm
issues `GetlocL` (`li a0,0x10` at `0x8003D984`, the state up one); the next converts the reply to
a sector (`FUN_8005C42C` at `0x8003D9D0`) and, short of the end, issues `GetStat` and steps the
state back (`0x8003DA10..0x8003DA28`), or past it moves to state `9`, the `Pause`. Every command
goes out from inside the CD interrupt (`FUN_8005DAB0`'s completion callback, `jalr` at
`0x8005DB54`), so the polls run back to back for the whole clip and take whatever share of the CPU
the drive's response time leaves them. The frame's own work runs in the gaps, and the frame
stretches by the share.

### Share by machine

How much longer depends on how fast the drive answers a command:

| Machine | A command's answer | Polls' share of the CPU |
|---|---|---|
| PCSX-Redux | `0x800` cycles (`cdrom.cc`, `AddIrqQueue(m_cmd, 0x800)`) | about two thirds |
| Mednafen | `20815..23815` cycles | `.22` |
| a console | `0xC4E1` cycles on average (psx-spx, CDROM response timings; `0x4A73` to `0x3115B`) | about `.108` on its own clock |

On PCSX-Redux a voiced frame's work is therefore about a third of what it costs. On a console a
voiced frame costs its work over `.89`.

The share is the poll's interrupt work over a command's answer, and the work is the machine's own.
On `157` fully polled frames of three Mednafen films, priced in the interpreter, the polls take
`.214` of the time between the blanks, `6080` cycles a poll at Mednafen's answer; PCSX-Redux's
handler runs `3300`. At a console's answer that is `.108` (`.100` to `.115` at the tenth and
ninetieth percentile; `console_cost::polled`). A frame read off a PCSX-Redux table, an arm's step
among them, keeps `.065`: that machine's work is `1 / .93` of a console's, which gives back most of
the difference. Grade `capture` for the handler on Mednafen's model, `docs` for the console's
answer. No hardware recording checks it.

The arm tables' whole-screen `4` is, on most voiced arms, PCSX-Redux's CD timing and not the draw.
The item and Spirit clips run the same stop watch, so the clamp they hold PCSX-Redux's ring at is
the same artifact: `XA_STREAM_FRAME_COST` (`1063`) is a frame of about `370` hblanks of work over
the third of the CPU the polls leave. Grade `disassembly` for the stop watch, `capture` for both
emulators, `docs` for the console. The traces are in the [case
notes](frame-cost-case-notes.md#stop-watch-traces).

### Mednafen timing

A Mednafen still's image child runs Mednafen's own timing (`CdTiming::Mednafen`) unless the parent
names another, as a PCSX-Redux still's runs PCSX-Redux's whatever the parent names
(`retail_compare_image.rs`). A summon band a Mednafen recording covers end to end reads that
recording's steps (`MEDNAFEN_ARM_STEPS`: Theeder's `3`, `1`, `1`, `2`, `2`, `3` on arms 5, 7, 8,
9, 12 and 13, between the console table's `2` and PCSX-Redux's `4`); every other frame prices as a
console's. Mednafen's figures were measured with the CdSync callback cleared ([emulator
timing](../../tooling/emulator-timing.md#cd-response-psxcdccpp)). The stills are in the [case
notes](frame-cost-case-notes.md#mednafen-stills-by-timing).

<a id="where-a-lines-clamp-ends"></a>
## End of a module line's load

A capture-band module's line loads the frame from its `CdlReadS` to its `Pause`. The clip player
puts the end sector `ceil(span * 2.5)` past the start (`(span * 150 + 0x95) / 60`,
`0x8003D698..0x8003D6D8`), the drive's double speed over the span's vsyncs; the stop watch
converts each `GetlocL` reply to a sector and, once it passes the end (`slt v1,v1,v0` at
`0x8003D9E0`), steps to state `9`, whose arm sends `Pause` (`li a0,0x9` at `0x8003DA6C`). The
module issues `CdlSetloc`, `CdlSeekL`, `CdlSetmode`, `CdlSetfilter` and `CdlReadS` on the
dispatch's own vsync, so the read runs from the cue.

On PCSX-Redux the head runs behind the clock, the emulator deferring a sector while a poll's
interrupt is pending. The `Pause` comes `13` vsyncs plus `13` a thousand of the span past the
span, within one vsync on twelve recordings
([table](frame-cost-case-notes.md#module-line-lengths)).

The frame cost ends with the polls. Port: `frame_clock::xa_read_tail_vsyncs`, the load window a
capture-band module's line opens (`World::arm_battle_xa_load_window`); the cue funnel's clips keep
[`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch), which counts their seek.

### Arms a line ends inside

An arm whose step `4` comes from its line alone prices its own work once the line stops loading. A
capture arm's [table step](arm-step-table.md#what-the-arm-step-table-is) is what retail's frames
ran under it, and where the line ends inside the arm that is the clamp's `4`. The arms concerned
are `cast_module_frame_step::CAPTURE_ARM_LINE_CLAMPS` (ten arms read off the enemy films: past the
line retail's frames run `4` on under a tenth of their vsyncs); each prices its own work once the
line stops loading (`World::stage_pass_frame_cost`). No pass count holds that edge: the line is a
span of vsyncs, and the two Zeto Call Wave films drop on other passes. The films are in the [case
notes](frame-cost-case-notes.md#arms-a-line-ends-inside). Grade `disassembly` for the end sector
and the `Pause`, `capture` for the tail and the arms.

### Lines corrected from the recordings

The same recordings fix two lines. The split body of PROT 0940 calls `0x141` for Divide and
`0x1A9` for any other action (the `li a0,0x1a9` in the branch's delay slot at `0x801F7994`), and
Jette's Clone dispatches `0x1A9` (`473` vsyncs), not the scan's nearest `0x141` (`286`), so its
arm 3 holds step `4` to the Done band on the line, as the port's does. PROT 0962's fork on the
head monster sits in the body Ultra Charge (`0xA5`) runs; Blade Breath, Thunder Needle and Gigaton
Press call their own `0x18B`, `0x18C` and `0x18D`, not the fork's `0x18E` (`702`), and the port
calls the same: Thunder Needle's arm 4 runs `272` vsyncs for retail's `255`
(`battle_cast_cue::forked_head_cue`). Grade `disassembly` and `capture` (`--sfx-callers`).

<a id="an-arts-shouts-seek"></a>
## Seek of an arts shout

When a shout's polls start depends on where the drive's head stands. The battle seek-ahead
selector `FUN_8004DA00` parks the idle drive on the acting member's long bank `(char - 1) * 2` for
an Attack (`0x8004DAFC`), and re-parks it once each clip's read is done. The anim commit's voice
sites (`FUN_8004AD80` into `FUN_8004C140`, then `FUN_8003D53C`) start a shout from that bank or
from another file. PCSX-Redux answers a `CdlSeekL` to the parked sector in `21k` cycles
and any other seek in `1827k`, at any distance: every clip seek of the arts and enemy
`--cd-trace`
recordings reads one or the other.

- A parked shout loads its own pass from the start.
- A seeking shout leaves its pass to its step and opens the polls part way into the next.

The port times the polls from the cue's pass (`frame_clock::ARTS_SHOUT_PARKED_POLL_HBLANKS`,
`ARTS_SHOUT_SEEK_POLL_HBLANKS`, `World::time_arts_voice_seek`), the work before the first poll at
full speed and the rest under the polls. Grade `capture` for the seek times and the films,
`disassembly` for the parked bank. Examples and the films' camera error are in the [case
notes](frame-cost-case-notes.md#shout-seeks).

<a id="an-arts-shouts-read"></a>
## Read of an arts shout

A shout's read runs about `14` vsyncs past its span. The cue pass issues `CdlSetloc` and
`CdlSeekL`, the seek answers `3.24` vsyncs later and the next frame issues `CdlSetmode`,
`CdlSetloc`, `CdlSetfilter` and `CdlReadS`, and the stop watch `FUN_8003D764` polls `GetlocL` /
`GetStat` until the `Pause` (`0x09`). [`XA_READ_TAIL_VSYNCS`](#the-cd-stop-watch)'s `20` is the
drive word's clear counted from the cue, which runs the port's polls two or three vsyncs past
retail's on a seeking shout.

An opt-in prices the shout from these readings: `ARTS_SHOUT_READ_TAIL_VSYNCS`,
`ARTS_SHOUT_POLL_WORK_RATIO_MILLI` and `xa_poll_tail_cost`, behind
`WorldToggles::battle_arts_shout_cd` (`LEGAIA_BATTLE_ARTS_SHOUT_CD=1`), off by default. The
recordings and scores are in the [case notes](frame-cost-case-notes.md#shout-read-recordings).
Grade `capture` for the timings, `disassembly` for the sequencer.

<a id="an-arts-shout-over-the-census"></a>
## Own cycles of a polled frame

On PCSX-Redux's timing a frame under any clip's polls costs its own cycles, stretched by the
[polls' share](frame-cost-grounded.md#polls-share-of-the-time): a module's line, an arts shout, an
item's voice, a Spirit's shout and a Heal's line alike (`WorldToggles::battle_clip_frame_cost`, on;
`LEGAIA_BATTLE_CLIP_FRAME_COST=0` restores the ratios below). A frame no clip polls keeps the default
price.

A Spirit's stance decode runs ahead of its shout's polls, so those cycles are not stretched
(`World::time_funnel_clip`). Grade `capture`.

## Shout price over the census

With `LEGAIA_BATTLE_CLIP_FRAME_COST=0` a shout's polled frames are priced at `3.2` times the census's work of the pass
(`ARTS_SHOUT_CENSUS_RATIO_MILLI`, `arts_shout_census_cost`), on PCSX-Redux's timing only. The
census's work reads under retail's, because what is left of a polled frame between its CD
interrupt spans carries the exception exits too. Every other line keeps `2.78`. Grade `capture`.
The fit is in the [case notes](frame-cost-case-notes.md#shout-ratio).

<a id="an-arts-shouts-window"></a>
## Window of a shout

The slowdown under an arts shout ends at the drive's `Pause`, a little after the clip itself. The
read outlasts the clip's span by `14` vsyncs on the `44`..`51`-vsync shouts, `15` on the
`54`..`90`, `16` on the Super Arts' `180` and `18` on the Hyper Arts' `323`..`366`: `13.7` vsyncs
and `12` a thousand of the span, the law the module lines' tails read (`xa_read_tail_vsyncs`). A
seeking shout issues `CdlReadS` `3.20` vsyncs after its `CdlSeekL` and a parked one `0.04` after.
Counted from the opening of the cue's pass that is `span * 1.012 + 17.5` vsyncs on a seeking shout
and `span * 1.012 + 13.8` on a parked one (`frame_clock::arts_shout_window_hblanks`), where the
default window, the cue's span plus the drive word's tail (`XA_READ_TAIL_VSYNCS`), is `span + 20`
for both. The polls stop part way into a pass, and that pass runs the rest of its work at full
speed (`xa_poll_tail_cost_hblanks`).

Port: `WorldToggles::battle_arts_shout_window`, on (`LEGAIA_BATTLE_ARTS_SHOUT_WINDOW=0` restores
the cue's span plus the drive word's tail). The scores are in the [case
notes](frame-cost-case-notes.md#shout-window-on-the-arts-films).

## Clips the cue funnel starts

An item's voice, a Spirit's shout, a Heal's line and a melee sting start through the same player as
an arts shout (`FUN_8003D53C`), so the drive treats them alike: a seek, the read behind it, and the
stop watch's `Pause` at the end. The polls open one seek after the cue, part way into the next pass
or the one after, and stop at the clip's last sector. Before the seek answers the frame costs its own
work.

Port: `World::time_funnel_clip`, on PCSX-Redux's timing alone, under
`WorldToggles::battle_funnel_clip_seek` (on; `LEGAIA_BATTLE_FUNNEL_CLIP_SEEK=0` gives the pass behind
the cue a flat price and the load a fixed tail). A console's timing does not read it. Of the item
films, `21` keep retail's pace throughout with it and one without. Grade `disassembly` for the shared
player, `capture` (CD traces of the shouts) for the timing.

<a id="the-polls-share-is-one-law"></a>
## Share of the polls

A polled frame's share of the CPU does not depend on which clip polls, because each poll is a
command, its answer and the response dispatcher's work, issued back to back from the CD interrupt.
The `75` enemy `--cd-trace` recordings read it: over their `7784` fully polled frames (more than
`50` polls) a frame costs `2.91` times its work less the CD interrupt spans (quartiles `2.89` and
`2.95`, film medians `2.88` to `2.99`), one poll every `5440` cycles, and the drive raises almost
no data interrupt during a line (one to four a recording). That ratio spreads the vertical blanks'
handlers over the frame. The polls do not run inside a handler, and the price keeps the two apart
([the share](frame-cost-grounded.md#polls-share-of-the-time)).

`--cd-trace` runs PCSX-Redux's interpreter, whose polls take slightly more of the time than the
recompiler's, on which most cast films are recorded. The port prices each film on the core that
recorded it.

The lines differ only in how far the census's work is from retail's on those frames.

What the census misses on those arms is in the [case
notes](frame-cost-case-notes.md#work-the-census-misses-under-a-line).

<a id="the-ring-builds"></a>
## Ring builds

An effect that is a ring, wall or crown has its mesh rebuilt on the CPU every frame, and the port
charges that at retail's own cycle counts. The ring builder `FUN_80028158` costs one price per
mode and count, on a line per mode: the retail runner (`retail-exec battle-cost --mode builds`,
four frames of every film state and of states inside Call Wave and Neo Star Slash, `3958` calls)
reads every call within a few cycles of it.

| Shape | Texture | Fixed | A count | Counts read |
|---|---|---:|---:|---|
| `0` | none | `786` | `291` | `6..32` (a shadow's `24`: `7768`) |
| `0` | `1` | `1012` | `1580` | `16`, `24` |
| `0` | `2` | `885` | `1466` | `6`, `10`, `12` |
| `0` | `3` | `889` | `1477` | `8`, `16` |
| `1` | | `782` | `989` | `1`, `4`, `10` |
| `3` | | `786` | `983` | `3..32` |

Port: `WorldToggles::battle_leaf_builds` (`LEGAIA_BATTLE_LEAF_BUILDS`, on; `=0` leaves the builds
unpriced), a node the list walk skips (`+0x10 & 0xA`) building nothing. The cost is the builder's
own cycles, unscaled like the walker's (`frame_clock::leaf_build_work` over the census's
`DerivedUnits::effect_build_cycles`, the shadows' builds left to the shadow unit). Grade `capture`
(runner).

The builds are on by default with the [weapon trail's
sweep](frame-cost-hud.md#weapon-trail-sweep), and so are the far-arm parts. The polled-leaf price is off.
The scores are in the [case notes](frame-cost-case-notes.md#ring-builds-on-the-films).

<a id="a-far-arm-part"></a>
## Parts drawn by the far arm

An effect part whose `+0x42` is raised goes through the table renderer, as a floor-clipped body
does, and costs far more than a dispatcher draw. The model loop sends down its far arm
(`bne s7,zero` at `0x8001B454`), `31k` to `45k` cycles each. The census walks such a part's
objects as a floor-clipped body's (`SummonPartDraw::object_effect_kind`,
`WorldToggles::battle_far_arm_parts`, `LEGAIA_BATTLE_FAR_ARM_PARTS`). The draw clips such a part
as it clips a body (`World::part_draw_vram_mesh_viewed`) and draws it single-sided. Grade
`disassembly` for the arm, `capture` (runner) for the calls. The frame it was read on is in the
[case notes](frame-cost-case-notes.md#neo-star-slash-arm-6).

<a id="viguros-offset-is-the-hud"></a>
## Polled price of module lines

Module lines price a polled frame at `2.78` times the one-price line. Two opt-ins change that:

- `WorldToggles::battle_polled_leaf_cost`, `LEGAIA_BATTLE_POLLED_LEAF=1` prices them like an arts
  shout, at `3.2` times the leaves' work. It is off because one cast, Call Wave, falls past `.01`.
- `WorldToggles::battle_module_line_ratio_milli`, `LEGAIA_BATTLE_MODULE_LINE_RATIO` changes the
  ratio over the line.

Grade `capture`. The scores are in the [case
notes](frame-cost-case-notes.md#polled-leaf-price-on-module-lines), and so are [Viguro's
frames](frame-cost-case-notes.md#viguros-thunder-burst), whose missing cost is the HUD's.

A polled frame's end also runs under the polls, but the port keeps the unloaded end
(`FRAME_END_HBLANKS`), because the port's voiced frames already land on retail's lengths through
the census ratio. Grade `capture`. The trial is in the [case
notes](frame-cost-case-notes.md#end-of-a-polled-frame).

<a id="port"></a>
## Port of the CD timing

`WorldToggles::battle_cd_timing` (`CdTiming`) picks the machine.

| Timing | Used by | Voiced frames |
|---|---|---|
| `PcsxRedux` | the engine's default and every harness | the recordings' tables, the clamp `1063` and the overrun |
| `Console` | players | the tables re-read at the console's share, inside their step |

Both play hosts seat `PLAY_BATTLE_CD_TIMING` (`play_cd_timing`;
`LEGAIA_BATTLE_CD_TIMING=pcsx-redux` on a native session and the play page's PCSX-Redux battle
pacing box restore PCSX-Redux's), and `cast-sequence.py --console-cd` films it. On it the summon
arm table and the capture band's (`CONSOLE_ARM_STEPS`, `CONSOLE_CAPTURE_ARM_STEPS` in
`cast_module_frame_step`) are the PCSX-Redux tables with each arm a clip spans re-read at the
console's share over `--cd-trace` recordings of the same casts
([`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)), and an item's, a Spirit's or an arts
voice's frames from the pass after the cue cost their base over `.935` (`console_poll_cost`),
inside their step. The retail-compare child of a PCSX-Redux capture runs `PcsxRedux` whatever its
parent named, and any other child `PcsxRedux` unless the parent names one.

`Console` is the closer model of a console, so it is the players'; the harnesses keep PCSX-Redux's
because the films and stills are PCSX-Redux recordings, which it scores lower by the artifact's
size, and switching the machine re-deals the full-game ladder.

The scores of both timings, and the five enemy casts whose cues the change re-deals, are in the
[case notes](frame-cost-case-notes.md#console-timing-on-the-instruments).
