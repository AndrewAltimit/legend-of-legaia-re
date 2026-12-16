# Battle camera: the frame step

Part of [battle stage and camera](../battle-stage-camera.md): how the frame driver rebuilds the step byte, a frame's span and what a frame's work links.

The frame step `DAT_1F800393` is the number of display frames one battle pass covers, and every
per-frame battle path scales by it: the camera walker `FUN_8002149C`, the effect waits, the
root-motion term. The frame driver `FUN_80016B6C` rebuilds that byte every frame from what the
frame cost:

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

The battle's floor is `1` in every catalogued battle state, so the step depends on the frame's
load alone. Across the battle captures the ring reads `2` on about three in five. Summon
close-ups, module casts, the arts input and the Spirit-heavy Delilas fights read `3`
(`theeder_summon_mid_cast` peaks at `625`, `gimard_burning_attack` sits at the `700` clamp); two
light casts and the battle-loading frame read `1`.

## Frames under a battle voice clip

A battle CD-XA clip loads every frame of its read span, because the CD interrupt polls the drive
while it plays. A loaded frame stores the ring's clamp (`700`), its real span is its cost, and
after the clip the step runs down over the sixteen-pass ring. That is PCSX-Redux's [CD stop
watch](frame-cost-cd.md#the-cd-stop-watch); a console's frames cost about a sixteenth over their
work.

The load starts a pass after the cue, because the cue is issued inside its own frame and the drive
has yet to stream:

| Pass | Charge in the port (`frame_clock::xa_stream_pass_cost`) |
|---|---|
| the cue's | nothing |
| the next | `XA_STREAM_ONSET_COST` (`122`) over the base |
| from the second | the stream's cost |

On the default PCSX-Redux timing the stream's cost is `XA_STREAM_FRAME_COST` and
`XA_STREAM_SPAN_EXTRA`, the lightest overrun measured, so Spirit bands run short of that
recording. The span law over the work is on by default ([frame span](#frame-span)). The recordings
are in the [case notes](case-notes.md#voice-clip-onset).

An overrun lengthens the frame and not the step. The camera walker runs once a frame, scaled by
the step (`BattleCamera::sync_step_phase`), so an overrunning frame still steps it once.

### Capture-band modules

A capture-band module's own line loads the frame from the cue's pass, with no ramp:
`World::emit_battle_xa_cue` clears the cue frame, and an arts shout's spent seek offset with it,
so a line after a shout in the same fight is priced on its own polls). The line is timed on
vsyncs, so it runs out against the band's wall clock: retail's frames under it run past their
step, while the port's table arms run at their step ([films](case-notes.md#capture-band-lines)).

### Summon modules

A summon module's own voice clip does not load the frame. The module seeks the drive to the clip's
file on an arm ahead of its cue ([CD-seek
waits](../../tooling/cast-sequence-oracle.md#cd-seek-waits)). A capture-band module has no seek,
and its arms read the clamp for as long as its clip plays.

The engine marks which clip holds the drive (`AudioState::battle_xa_frame_load`): the cue funnel,
the arts voice and a module with no seek arm load the frame; a summon module's voice
(`World::emit_battle_xa_cue` with the module's drive arms set) does not. The recordings are in the
[case notes](case-notes.md#summon-voice-clips).

<a id="a-frames-span"></a>
## Frame span

A frame spans `max(step, (cost + 6) / 263 + 1)` vsyncs. `VSync(n)` (`FUN_8005FB84`) waits for the
vsync count to reach the last return's plus `n - 1` (`0x8005FBE8..0x8005FC18`), then for the next
vertical blank (`0x8005FC2C..0x8005FC38`), and only then stores the root counter as the next
frame's base (`0x8005FCA4..0x8005FCB0`); a step under `2` waits `VSync(0)`, the next blank. A
frame still running at its step's last blank therefore runs on to the first blank after its work.

The `6` hblanks are what a frame spends past its cost word: the vblank handler and `VSync`'s
return ahead of the base, and the ring update between `FUN_800173BC` and the call
(`0x80017044..0x800171C0`). The recordings' step-`2` frames near the edge bound it: over every
PCSX-Redux battle film's `924` such frames, `2` to `9` read `903` spans right and `20` only `693`,
since retail runs frames of `504..516` in two vsyncs and those of `524` and up in three; the ten
loaded frames of the Flying Knee `--cd-trace` recording bound it to `-4..38`. Grade `disassembly`
for the law, `capture` for the constant.

### Cost under a clip's polls

Under a clip's polls the cost is the frame's work at what the polls leave of the CPU. On
recordings a loaded frame costs about `3.1` times its unloaded work, and the port uses that ratio.
The traces are in the [case notes](case-notes.md#poll-share-traces).

### Port of the span law

The port is `frame_clock::frame_span`, `xa_loaded_frame_cost` (`XA_POLL_COST_RATIO_MILLI`, at
least the item's measured `1063`) and the read window (`XA_READ_TAIL_VSYNCS`, the emulator
deferring each sector while a poll's interrupt is pending, `cdrom.cc` `readInterrupt`), behind
`WorldToggles::battle_frame_span_law`, on by default (`LEGAIA_BATTLE_FRAME_SPAN=0` lowers it on a
native session, `--engine-env` on a film). `World::apply_cast_arm_frame_step` re-times each pass's
frame by the span its cost reads. An arm table names its frames' step and no cost, so an arm takes
the law only while a clip loads it.

Under a capture-band module's own line the arm's step stays its table's and its frame spans the
census's work under the polls (`xa_polled_work_cost`). The harness's retail step track and a
replay's seeded state run their steps exact. Off, an ordinary frame runs its step and a loaded one
a single vsync past it.

The drive word `0x8007BC20` runs on the same read. Under the law the engine holds its drive word
and its load window for the span plus that tail (`XA_READ_TAIL_VSYNCS`), and a capture-band line
spans its arms by their census work. The recorded lengths are in the [case
notes](case-notes.md#span-law-on-the-film-sets).

### Limits of the law

What the law cannot reach is a frame whose cost the engine does not hold: the capture band's and
the summons' heavy arms, whose PCSX-Redux frames run `5` to `17` vsyncs with no clip (Water
Crystals `13` to `16`, Thunder Storm `6` to `9`), run their table's step. The film sets with the
law on and off, and the films that score lower with it, are in the [case
notes](case-notes.md#span-law-on-the-film-sets).

<a id="a-frames-work-is-what-it-links"></a>
## Frame work

A frame's CPU work grows with what it links, not with its action state. Every polygon of a battle
object goes through the per-primitive dispatcher `FUN_80043390`, which jumps per group to its
handler from the table at `0x8007657C` (`jr t8` at `0x80043614`); the handler transforms, culls,
depth-sorts and links each primitive.

The work was fitted on the enemy casts' `--cd-trace` recordings. They give each frame's work (its
cost from the `VSync` return to the CPU-done mark, less the CD interrupt spans,
[`cd-poll-steps.py`](../../../scripts/ci/cd-poll-steps.py)); against the polygons the engine's
window links for the same state and arm (`LEGAIA_DIAG_GPU_COST`), over `171` state-and-arm medians
of `32` films:

| Work model | rms (hblanks) | Step read right | Ordinary frames' rms |
|---|---:|---:|---:|
| Action-state table plus draw load | `206` | `.42` | `143` |
| `43 + .184` a linked polygon | `89` | `.78` | `55` |

Fit on half the films and scored on the other, the polygon line reads rms `50` and `114`. Under a
clip's polls the same frames cost `2.78` times that work, the stop watch's share over the frame's
own work rather than over the table (tenth to ninetieth percentile `2.70..2.85` on the fully
polled arms). Grade `disassembly` for the per-polygon path, `capture` for the coefficients.

### Ratio over the census's work

The `2.78` divides by the work left between the CD interrupt spans, and that work carries the
exception exits of the polls as well as the frame's own. The census's work counts no exits, so
over it the ratio is the arts shout's census ratio (`ARTS_SHOUT_CENSUS_RATIO_MILLI`, `3.2`). The
module line keeps `2.78`, because the census's own work is off on other module lines. Grade
`capture`. The two casts that show each side, Death Game and Megaton Press, are in the [case
notes](case-notes.md#poll-ratio-on-module-lines).

<a id="a-module-lines-frames-run-shorter-than-retails"></a>
## Length of a module line's frames

Over the enemy films the engine's frames under a capture-band line run `.42` vsyncs shorter than
retail's on the same arm (`138` arms shorter, `46` longer, of `284`), so a line-clamped arm fits
more passes under its line's vsyncs. The cause is the census's work per arm. The polls run at one
rate whatever the arm, so a loaded frame's length is its own work at the share the polls leave,
and no sector or callback cadence sets it.

A higher ratio brings more frames onto retail's span but lowers the film scores, so the line keeps
`2.78`. Grade `capture`. The figures are in the [case
notes](case-notes.md#poll-ratio-on-module-lines).

## Port of the work model

The port is `frame_clock::polygon_frame_work` (`POLY_FRAME_BASE`, `POLY_WORK_MILLI`) and
`xa_polled_work_cost` (`XA_POLL_WORK_RATIO_MILLI`), behind `WorldToggles::battle_poly_frame_cost`
(on by default; `LEGAIA_BATTLE_POLY_COST=0` turns it off). The count is the [census](frame-cost-census.md#the-census) of world
state every host runs (`World::note_linked_polys`, priced by `linked_frame_work`); the native
window's own count of its drawn table stays a diagnostic source
(`LEGAIA_BATTLE_POLY_SOURCE=window`, priced by `polygon_frame_work`, the line above). A priced
frame's work replaces the state's base and draw load and a capture-band module's line loads it
like the funnel's. Under the window's count a capture arm's table step does not stand in for its
cost (the ring reads the priced cost); under the census every arm table keeps its step
([below](frame-cost-census.md#the-census)). A summon module's arms keep their table: their clips
poll on PCSX-Redux too (`84` to `676` polls a frame from the line's arm on), but the engine's
linked count overshoots retail's work under them, and the Seru films read lower priced. The cast
recorder's `meta.csv` carries each pass's `work`.
