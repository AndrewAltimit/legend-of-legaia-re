# Cutscene: the field-to-battle transition

Part of [cutscenes](../cutscene.md): the transition tick and handoff, style choice and length, the frame it owns, the mode-8 window and the starburst.

A full-screen effect covers the change from a field encounter trigger to the battle scene: the
screen shatters, scatters, spins or swirls, depending on the fight. It runs in its own overlay,
**PROT 0979** (`field_battle_intro`, slot-A base `0x801CE818`).

The overlay is identified statically by its head strings `efect init` / `battle bgm %d`
(`0x801CE854`) / `brule.xxx` (`0x801CE864`); see
[`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md). It shares the slot-A
window with the STR player but is a distinct disc entry (own content `0x4000`; the static
footprint over-reads into the dance overlay 0980 past `+0x4000`).

```mermaid
flowchart TD
    I["init FUN_801CE8CC:<br/>pick style, set duration,<br/>capture field frame,<br/>game mode 9"] --> T["tick FUN_801CF5BC<br/>once per frame"]
    T --> PH["phase counter 0, 1, 2:<br/>start SFX + BGM level,<br/>battle mesh assembly,<br/>battle BGM + scene bundle"]
    T --> E["style emitter 0..4<br/>+ per-style fade"]
    T --> R{"timer at duration and<br/>ready bits == 3?"}
    R -->|no| T
    R -->|yes| B["game mode 0x14:<br/>enter battle"]
```

<a id="transition-tick--battle-handoff---fun_801cf5bc"></a>
## Transition tick and battle hand-off (`FUN_801CF5BC`)

`FUN_801CF5BC` runs once per frame for the length of the transition. A **phase counter** at
`actor+0x22` orders the work that prepares the battle:

| Phase | Work |
|---:|---|
| 0 | battle-start sound + BGM level re-apply (below) |
| 1 | battle-mesh assembly (`FUN_80052770`) |
| 2 | load the battle BGM (`func_0x800567A8("battle bgm %d", id)`) and the battle-scene bundle (`func_0x8001FC00(0x36F + id, ...)`) |

Phase 0 does two things to the audio:

- It stores the battle-start cue id as a halfword **directly into `_DAT_8007B6D8`** - slot 0 of
  the 4-slot pending SFX ring the battle funnel `FUN_8004FE5C` appends into - bypassing the
  funnel, so the value is already in resolved ring-id space (= the static SFX descriptor index for
  sub-`0x64` ids; both are populated category-0 descriptors). The id is `0x1F` for a plain fight,
  or `0x4D` when the per-battle flags byte `DAT_8007BD60` has bit `0x80` set (the
  `battle_id == -1` pre-arm) or a scripted battle id `> 0` is already set. The plain store is in
  the branch delay slot, so the flagged value **overwrites** it without changing the ring counter.
- For a non-negative battle id only, it calls
  `FUN_80062004(DAT_80070536, _DAT_8007B910 << 15 >> 16, 100)` -
  `SsSeqSetVol(voice, ch 0, vol, ramp)` via `FUN_80061EDC` - re-applying the live audio level
  (halved into libsnd's `0..0x7F`) to the field-BGM voice over a 100-tick ramp. `DAT_80070536`
  is not a cue id: it is `0x8007052C + 0xA`, byte `+0xA` of the field-BGM sound-source actor -
  the bound voice id `FUN_80026478` keys on - runtime-written when the field track attaches (the
  static SCUS image holds `0`).

The spin/camera timer `actor+0x1a` counts display frames (`+= DAT_1F800393`) up to the total
duration `DAT_801D2458`. Near the end it raises the ready bits `actor+0x2a |= 1` / `2` (at
`- 0x1E` / `- 6`). At completion (`actor+0x2a == 3`) it writes the game-mode hand-off
**`_DAT_8007B83C = 0x14`** (enter battle).

Two switches choose what is drawn. A **style selector `DAT_801D2460` (0..=4)** dispatches to one
of five per-frame emitters through the jump table at `0x801CE890`. A second switch, table at
`0x801CE8A8`, applies a per-style screen fade `func_0x80024EE4(2, blend, level*0x10101)`, the fade
`level` ramped from the `actor+0x1a`-vs-`DAT_801D2458` remaining-time delta (a different slope and
threshold per style). Both run with `sp` swapped onto the scratchpad at `0x1F800310`.

The function is a 1528-byte body ending on `jr ra` at `0x801CFBAC`; full phase/BGM detail is in
the `FUN_801CF5BC` row of [`functions.md`](../../reference/functions.md).
`see ghidra/scripts/funcs/overlay_field_battle_intro_801cf5bc.txt`.

### Port

This state machine is the encounter session's `Transition` phase:
`legaia_render_kernels::battle_intro_transition::tick_transition`, driven once per frame by
`legaia_engine_core::World::tick_encounter`. The style and fade switches are
`render-kernels::battle_intro_styles::{IntroStyle, intro_fade}`.

| Effect | Engine handling |
|---|---|
| phase-2 `LoadBattleBgm` | nothing: retail's phase 2 prints `battle bgm %d` and reads the bundle. The track attaches at completion ([timeline](../audio/bgm-scene-entry.md#the-battle-music-timeline)) |
| phase-0 `SetAudioCue` | pushed to `World::audio.battle_sfx_cues`, the queue both hosts drain into their SFX scheduler each frame; the last cue of the tick (retail's slot-0 overwrite) plays on the spin's first frame |
| `FadeFieldBgm` | the field track fades over `100` vsyncs, for a sound set above `0` (set `0` keyed it off at the init) |
| `StopFieldBgmVoice` | the field track is keyed off, six vsyncs ahead of the end |
| mesh assembly, bundle read, load waits | surfaced on `World::battle.intro_effects` for a host that owns those reads |

While the transition runs, the field's placements stand still: the init's list rebuild leaves no
placement driver `FUN_8003BC08`, so there is no ambient stream and none of its `rand()` draws
(`World::battle_intro_owns_frame`). The fight opens on the seed that the intro's seeding left.

<a id="per-style-emitters-render-track-gtegpu"></a>
## Style emitters

Each style builds primitives into the ordering-table cursor `_DAT_1F8003A0`, transforms
vertices through the GTE (`FUN_80026988` RotMatrix, `FUN_8005BAC8` RotTransPers-class,
`FUN_8003D2C4` / `FUN_8003D344` / `FUN_8003D1A4` primitive helpers) and screen-clips before
linking. Every style is an **(init, tick)** pair:

| `DAT_801D2460` | Look | Init | Tick | Sub-emitter | Working set |
|---:|---|---|---|---|---|
| 0 | scatter | `FUN_801CFBB4` | `FUN_801CFDA0` | - | one `0xDC00` block: 1280 records of `0x2C` |
| 1 | spin-up | `FUN_801D0164` | `FUN_801D0370` | `FUN_801D1CFC` | the same shape as style 0 |
| 2 | tile shatter | `FUN_801D081C` | `FUN_801D0D24` | `FUN_801D0E54` | `0x908` corner grid + `0x5C00` tile records |
| 3 | curtain | - | `FUN_801D11D0` | `FUN_801CF1B0`, `FUN_801D1D9C` | the static descriptor table at `0x801D1EC4` |
| 4 | swirl | `FUN_801D1564` | `FUN_801D1888` | `FUN_801D1A20` | `0x100` + `0x6300` + `0x18C0` |

Any allocation failure bumps the error counter `_DAT_8007B828` by ten.

### Port

The per-record simulation of each style (seeding, gating, integration) is in `legaia-engine-vm`:
`battle_intro_particles` (the two seeders), `battle_intro_styles` (styles 0, 1, 3),
`battle_intro_tiles` (style 2) and `battle_intro_swirl` (style 4). All five styles draw through
the engine's screen-overlay path; the packet builders are in `render-kernels::battle_intro`
(`emit_particle_field`, `emit_tile`, `intro_quad_to_screen`, `emit_swirl_band`,
`emit_spinup_ring`).

The particle fields, the tile shatter and the early swirl are held to retail packet for packet by
the [kernel differential](../../tooling/retail-kernel-differential.md). A tile past progress `0`
fades toward black by its progress on the dispatcher's depth-cue bank.

In its late phase the swirl hands the band to the shatter renderer, which draws each quad as its
two triangles, spun about their own centroids and pushed apart. The port runs the band through the
same shatter kernel (`render-kernels::shatter`) with no deformation row, as the call does
(`disassembly`): `a3` is `(clock - 0x3C) * 4`, which never reaches the flag half at bit 16, and the
caller zeroes the burst centre `0x1F800354..0x1F80035A` and the offsets `0x1F8003BC..0x1F8003C4`
ahead of the `jal 0x80029888` (`0x801D1C94..0x801D1CB8`). The film scores
are in the [case notes](case-notes.md#swirl-films).

The spin-up ring models only the case-0 annulus of the multi-shape generator `FUN_80028158`.

<a id="which-style-a-battle-gets"></a>
### Style selection

The transition init `FUN_801CE8CC` picks the style in the block at `0x801CE97C`..`0x801CEB38`. The
entry is `0x801CE8CC`; `0x801CE8C0..0x801CE8C8` are three data words. Its inputs are the battle
flags byte `DAT_8007BD60` bit `0x80`, the resolved formation cell's first monster id
`DAT_8007BD0C`, and - for two arms - the current map/scene index `DAT_80084540`.

The default is style 2, so an ordinary random encounter shatters. Three formations reach style 3
and one reaches style 4. Two of the eleven stores are in delay slots and take effect on both arms
of their branch, so the flags-set path defaults to style 1 and not to the initial style 2. Port:
`render-kernels::battle_intro_styles::select_intro_style`, whose doc comment carries the full
override table in retail's evaluation order.

`FUN_801D1CD4` is an inert stub - it writes a 12-byte local (`0, 0, 0x7D0, 0, 0, 0`) that never
escapes, then returns. `see ghidra/scripts/funcs/overlay_field_battle_intro_<addr>.txt` for each.

<a id="how-long-a-transition-runs-dat_801d2458"></a>
### Transition duration (`DAT_801D2458`)

**Every style runs 132 display frames** except the swirl, which runs **252**. The init seeds the
duration two instructions before the style switch: `addiu v0,zero,0x84` / `sw v0,0x2458(v1)` at
`0x801CED14` / `0x801CED2C`, then `sltiu v0,a0,0x5` on `DAT_801D2460`. The swirl's jump-table arm
(slot `4` of the table at `0x801CE840`, body `0x801CEFEC`) re-stores `0xFC` at `0x801CEFF4` /
`0x801CEFFC`. Both stores are read off the overlay image's instruction words (the decompiler's
rendering of the init reaches past the dumped window). Port:
`render-kernels::battle_intro_styles::intro_duration_frames`.

Every other time in the transition is measured against that number. Each `INTRO_FADE_RAMPS` entry
is a *lead* before it (the longest is the curtain's `0x40`, so `0x84` starts every fade at or
after the midpoint), the ready bits are raised at `- 0x1E` / `- 6`, and the tile shatter's spawn
gate is measured against it.

A duration that is too short leaves tiles of the shatter parked. The records hold at their seeded
pose until `delay < elapsed * 0x3C`, and `delay` is `rand() % 5000`, so the last record starts
around frame **84**. A transition shorter than that leaves part of the grid in place for its whole
length, and one shorter than ~20 frames leaves all of it, which draws as a whitening fade over a
statically re-tiled screen.

The test is the per-frame bounding box of the primitives. In a parked transition it never leaves
the seeded sheet's rect (`[0,-4]..[320,252]`, the projection of the `17 x 17` lattice at view z
`0x800`). A working transition's box grows past it on all four sides within the first two dozen
frames and its primitive count decays as records retire. `engine-render`'s
`the_tile_sheet_breaks_apart_over_a_retail_length_transition` pins that.

A random generator that converges parks the grid in the same way. The delays come from 256
consecutive draws, so a generator that settles on one value gives every record the same delay (an
LCG with an even multiplier walks its state to a fixed point within a handful of draws).

The seeders' `jal 0x80056798` is BIOS `rand()` on the one kernel seed word `0x80009010`, and so
are the port's: the seeders' environment (`render-kernels::battle_intro_particles::IntroEnv`,
shared by every host) draws `IntroRng`, the BIOS step over a lent copy of `World::rng_state`, and
its trig and root are retail's (the bearing `FUN_80019B28`, the root `FUN_8005AF0C`,
`_DAT_8007B7F8` the cosine and `_DAT_8007B81C` the sine). With the same draws the four seeders'
grids are retail's byte for byte.

<a id="the-inits-draws"></a>
### Random draws in the init

All of the transition's random draws are made in the init, by the style's seeder:

| Seeder | `rand()` calls |
|---|---|
| scatter `FUN_801CFBB4`, curtain, swirl | none |
| spin-up `FUN_801D0164` | one per cell (`32 x 40`) |
| tile shatter `FUN_801D081C` | two per interior corner (`15 x 15`), plus one per tile (`16 x 16`) on sub-styles `0` and `1` |

The port takes the same segment of its one stream. On the transition's first frame the world
records `BattleState::intro_rand_state` and steps `World::rng_state` past
`battle_intro_styles::intro_seeder_draws`, and the host's emitter replays the draws from the
recorded word. A capture of a walked `kor` encounter confirms the count and the seed ([case
notes](case-notes.md#seeder-draws-in-kor)).

<a id="the-transition-owns-the-whole-frame"></a>
### Frame ownership

Only the transition draws while it runs. The init's last act is `addiu v0,zero,9` /
`sh v0,-0x47c4(v1)` at `0x801CF180` / `0x801CF188` - **`_DAT_8007B83C = 9`**, the "efect" game
mode, so the field's mode-3 renderer does not run again until the completion arm writes `0x14`.

The field's last frame is captured once, at init: `DrawSync`, a `MoveImage` of the drawn frame
into the other display buffer, a `StoreImage` readback, an OR of the STP bit over every pixel,
then a `LoadImage` into the texture page at VRAM `(320, 256)` plus three `ClearImage` calls
blanking the borders. After that every visible pixel is a transition primitive sampling that page.

The styles therefore compose onto **black**, and the live field must not be drawn under them. A
particle packet is semi-transparent on a page whose ABR is `1` (`B + F`), so a record at its rest
pose reproduces its captured patch exactly only over a cleared frame, and a patch that has flown
away leaves the base colour behind it. With the live field underneath, the rest-pose patches read
at double brightness and the end of the window shows a still-animating field once the last
particle has expired.

The port composites the transition's screen primitives over a live scene
(`RenderTarget::SceneWithScreenPrims`), so it emits `render-kernels::battle_intro::backdrop_prim`,
an opaque display-rect quad at the farthest OT bucket, on **every** frame of the window to stand
in for the cleared frame.

#### The uncleared display

Nothing clears the display buffer between the transition's frames, so a style that draws no
full-rect quad of its own draws over the frames before it. This affects styles 0, 1 and 4:

| Style | Wash | Result |
|---|---|---|
| `0` scatter | `func_0x8004695C(0x101010)` from the second frame on | departed patches leave a field that fades out, and each flying patch a fading trail |
| `1` spin-up | none | the field stays up behind the confetti, and patches crowding the centre add up to a white burst |
| `4` swirl | the same `0x101010` wash, in the late phase only | the five expanding discs leave filled trails that whiten the centre |

The port keeps a CPU model of the display for these styles, as it does for the curtain. It is
seeded from the capture and uploaded under each frame's particles, and each frame's particles and
ring are rasterised into it (`screen_prim_raster::rasterize_onto_15bpp`;
`BattleIntro::update_spinup_display`, drawn back as the trail quads). Retail double-buffers the
display, and so does the model: it keeps both buffers and each drawn frame lands in the one two
frames back, so a buffer takes every second frame's particles. One buffer stepped every frame
doubles what the additive patches pile up. Composed from scratch over the black backdrop instead,
the spin-up opened a black hole in the field, and every patch the scatter had lost opened black at
once.

Two rules keep the model from adding a layer twice:

- It does not move on the redraws between the style's steps. A host redraws more often than the
  scatter steps, and the model already holds the last step's patches, which the host draws live
  over the uploaded page. Re-uploading it on a redraw added every patch and the starburst twice on
  two frames in three.
- Its rasteriser follows the GPU's top-left fill rule, so a quad's diagonal and the edge two fan
  quads share take one additive layer.

#### Spin-up field (`FUN_801D0370`)

The spin-up arms no wash. Its particles are opaque at rest, and once a delay expires the patch
adds (`B + F`) wherever it flies.

The style runs at step `3`, and its particle kernel integrates once per call, so the call cadence
shapes the field. The port draws it one call every three clock units (`BattleIntro::advance_to`),
which lands on retail's packets ([measurements](case-notes.md#spin-up-films)). Grade `capture`.

#### Scatter field (`FUN_801CFDA0`)

The scatter is the selector's arm for slot-0 monsters `0x4C`, `0x88` and `0xB3`. From the second
frame on (entity clock `+0x1A` non-zero) it arms `func_0x8004695C(0x101010)`
(`0x801CFE1C..0x801CFE24`), which the frame driver drains as a subtractive full-screen quad in the
farthest OT bucket, ahead of every particle. A patch at rest is opaque and redraws its own cell,
so the field that has not peeled off holds.

The drain scales the wash colour by the frame step, which the same body floors at `3`
(`sw v0,-0x4628(v1)` at `0x801CFE00`), and lands on the buffer the frame draws into: two levels
times the step every other frame, or one 5-bit level a vsync on the displayed pixel. The port
takes two levels a clock unit (`2 * SCATTER_DISPLAY_DECAY_5`) off the buffer a frame draws into
before the frame's particles land.

The port steps the style on the multiples of three its clock passes (`BattleIntro::advance_to`,
`SCATTER_FRAME_STEP`), so the display model lands a frame's patches once every three units as
retail's buffers do. Stepped once a unit, every patch smeared a continuous trail.

A moved patch is a semi-transparent packet and adds wherever it lands, because the init
ORs the mask bit over every pixel of its readback (`0x801CEBF8..0x801CEC30`), for any
display contents.
The films are in the [case notes](case-notes.md#scatter-films).

#### Swirl

The swirl's bands cover the uncleared display early. Past `LATE_PHASE_FRAME` they thin out, the
tick arms the same `0x101010` wash, and the init's five expanding discs (`0x801D222C`) leave
filled trails that whiten the centre. The port runs the swirl on the particle styles' display
model, washed by the scatter's drain in its late phase.

The late bands add as well: `FUN_80029888` reads the flag word's top byte `0x81`, whose `0x80`
raises the packet's semi-transparency and whose low bits pick `B + F` (`0x80029A14..0x80029AAC`).
The draw step follows the pacer's ring: every `3` clock units while the field's expensive frames
are still in the ring, every `2` from clock `51`, and every `4` through the late phase, whose
frames sit at the ring's clamp. The port uses the same steps (`tick.rs`'s `draw_step`). Stepped
once a unit, the discs and bands pile up on the uncleared display until the screen is white.

The [case notes](case-notes.md#swirl-films) compare the port's discs with retail's clock by clock.

<a id="one-fight-under-every-style"></a>
#### Filming one fight under every style

`scripts/pcsx-redux/autorun_battle_entry_timeline.lua` walks a state into a fight, hands the
intro's init another first monster for its own run and puts the formation's back on its return, so
one encounter films every style and loads its own fight. The results are in the [case
notes](case-notes.md#one-fight-under-every-style).

### The mode-8 window

The transition starts a few vsyncs after the encounter stores game mode `8`. The mode table's row
`8` (`0x8007078C + 8 * 0x18`) names the handler `FUN_80025E68`, which copies the intro overlay out
of its RAM cache (`efect MemCopy`, `gp+0x780 == 2`) or loads it (`efect OverLoad`), polls the CD
stream (`FUN_8003DE7C(0)`) and calls the init; the init's last store is mode `9`, and the
transition entity first ticks on that frame. The window's length is the init's own work: its
capture `DrawSync` / `StoreImage` and the loop ORing the mask bit over all `320 x 240` pixels of
the readback (`0x801CEBF8..0x801CEC30`) run about four vsyncs.

The main loop also holds the handler while a CD read is in flight (`FUN_8003DE7C`'s poll at
`0x800161C0`), which lengthens the window on a scene whose stream is still busy.

The port holds the encounter session for that window before its first transition tick
(`World::tick_encounter`). It lasts six ticks, the span the encounter jolt's capture measures
(`ENCOUNTER_JOLT_VSYNCS`), with the countdown and the entity both still and the field drawing its
last frame. The CD-read hold is not modelled.

The picture on screen through the window is the one of the pass *before* the store. The pacer
`FUN_80016B6C` shows the page drawn last (`PutDispEnv` at `0x80017230`) and then draws the current
pass into the other page (`DrawOTag` at `0x80017288`). The init `FUN_801CE8CC` runs before the next
flip and copies the page on screen over the one just drawn (`MoveImage` at `0x801CEBC8`), so the
picture stands still until the style has drawn, and it is the picture the style tears apart. Under
retail's pacing both hosts keep that frame, show it through the window and hand it to the style
(`World::intro_picture`). With smooth bodies on, the field is drawn until the style starts.

A fight that starts from a walk stores mode `8` one frame after the roll, and a scripted fight has
the same lead:

1. `FUN_801D9E1C`'s success advances the encounter SM's state (`0x801DA2A0..0x801DA2AC`) and keeps
   the formation record at `+0x94`.
2. The next frame's state-`1` arm of `FUN_801DA51C` copies the formation into `0x8007BD0C`, raises
   the jolt (`0x801DA70C..0x801DA718`) and stores mode `8` (`0x801DA724`).
3. The mode-`8` handler runs on the frame after that.

So a walked roll leads the load window by two ticks (`INTRO_STORE_LEAD_TICKS`): the roll's, and
the store's, on which the jolt starts. Both are game frames, so the store lands a whole frame step
after the roll, and the port counts the lead on fired game ticks only. On the window's minimum the
port then keys the field off at `T + 3`, ticks the entity first at `T + 7` and attaches the battle
theme at `T + 139`, the order of [the battle music
timeline](../audio/bgm-scene-entry.md#the-battle-music-timeline).

A scripted fight's op `3E` points the SYSTEM entity's `+0x94` at the row and advances the entity
SM, whose state-`1` arm stores mode `8` on the next frame, and the field's lists run on that
frame. A fight armed between ticks (`World::force_encounter`, a tool's direct battle) has no roll
frame and opens the window at once. The vsyncs measured for each order are in the [case
notes](case-notes.md#walked-and-scripted-entries).

<a id="the-inits-parts-the-starburst"></a>
### Starburst parts

The starburst and rays behind the flying pieces are move-VM parts that the init seats beside its
seeder, in every arm of its style switch. They are draw-kind-4 move-VM records in the overlay's
own image, handed to the SCUS stager `FUN_80021B04(pos, rot, record, 0x1000)` at position
`(0, 0, 0x3C0)` with no rotation. Each is a transform node whose program sets an additive,
double-sided colour word (op `0x0C`, mode byte `0xC9`; `0xCA` on two of the swirl's) and a
default-arm node of the procedural ring / crown / star builder `FUN_80028158` (op `0x13`), then
waits, sets its radius, level and spin rates (ops `0x14`, `0x0D`, `0x04`) and waits out its life
before op `0x08` halts it.

| Style | Records seated |
|---|---|
| scatter | `0x801D1F14`, `0x801D1F60`, `0x801D1FB0`; sub-style `> 0` adds `0x801D2000` three times and `0x801D2050`; `>= 2` adds `0x801D2000`, `0x801D2050` and `0x801D20A0` twice |
| spin-up | `0x801D20F0`, `0x801D2134` |
| tile shatter | `0x801D2178` |
| curtain | none (the stub `FUN_801D1CD4`) |
| swirl | `0x801D222C` five times, `0x801D2380`, `0x801D23D8`, `0x801D2278`, `0x801D22D0`, `0x801D2328` |

The init also rewrites some of the parts it has just been handed, after their first VM run.
Several of those stores are in the delay slot of the next spawn's `jal`, so they land on the part
the previous call returned. The scatter arm tints its three `0x801D2000` rings blue, green and red
(`+0xA0`) and staggers their radii (`+0xB4` / `+0xB6`), the sub-style-2 set re-tints and delays
four more (`+0x54`), and the swirl arm delays its second to fifth discs by `0x28` steps each.

The parts live in the field actor list. The part tick `FUN_80021DF4` runs them each frame at the
frame step times the speed byte `8`, and the actor walk `FUN_8001ADA4` (called from
`FUN_8001D140`) draws them through `FUN_80043390` under the transition's GTE file: identity
rotation, zero translation, `H = 0x80`, centre `(160, 114)`. None of the style bodies draws them.

A PCSX-Redux write watch on the scatter film's packets names `FUN_80043390` under that walk, and
the seven actors it draws carry the scatter records at `+0x48`. On that film the parts are the
white starburst with a blue core; on the tile shatter the one part is the fan of thin rays behind
the tiles ([case notes](case-notes.md#starburst-on-film)). Grade `capture`.

#### Port

`legaia_engine_effects::battle_intro_parts` seats each style's records out of the
PROT 0979 image, ticks them on the move VM and the part tick's blocks, and draws them through the
builder port `effect_default_arm` and the transition's projection, as gouraud quads at the
resident patch's modulation (the builder's untextured packets sample page `0x1F`, CLUT `0x7F84`,
grey `14`). The emitter holds them behind `render-kernels::battle_intro::IntroPartRuntime`,
steps them in `BattleIntro::tick`, and lands them in the display model with the frame's
particles. In PSX mode the packets keep their texture: `BattleIntro::land_capture_rgba` stands the
patch in the captured page (`system_patch::stand`), and each pixel multiplies the texel by the
colour interpolated there. Interpolating the corners' products instead is a level off on some
pixels of every ray. `engine-effects`'s `battle_intro_parts_disc` holds the seven scatter parts to the
logged state after six, twelve and twenty-one ticks and their packets to the film's.

<a id="the-fades-second-argument-is-a-blend-mode-not-a-depth"></a>
### Fade blend mode

The second argument of `func_0x80024EE4(layer, blend, rgb)` is the GPU's blend mode, not a depth.
The call pushes a five-word untextured quad over the whole display rect (command byte `0x2B`,
semi-transparent), preceded by a `SetDrawMode` packet whose tpage word is `(blend << 5) | 0xE`
(`sll a3,s3,0x5` / `ori a3,a3,0xe` at `0x80024FB0` / `0x80024FBC`). GP0 tpage bits `5..=6` are the
ABR field, so the second argument lands there verbatim. `a0` is the OT layer, `2` on all five
arms.

| Style | Ramp lead / slope | `blend` | Where the tail lands |
|---|---|---|---|
| `0` scatter | `0x18` / 12 | `2`, or `1` when `DAT_801D2464 == 2` | black (white-out on the sub-2 arm) |
| `1` spin-up | `0x18` / 16 | `1` | white |
| `2` tile shatter | `0x1C` / 16 | `2` | black |
| `3` curtain | `0x40` / 4 | `2` | black |
| `4` swirl | `0x20` / 10 | `1` | white |

ABR `1` is `B + F` and ABR `2` is `B - F`; the ramp colour is the level smeared across all three
channels, so the same white ramp whites out under `1` and blacks out under `2`. Reading the
argument as an OT depth would put every style on ABR `0` (`0.5B + 0.5F`), and no tail would reach
black or white.

The armed wash `FUN_8004695C(rgb)` goes through the same emitter. The call itself only sets
`gp+0x9D4 = 1` / `gp+0x9D0 = rgb` (and clears `_DAT_8007B6CC`). The drain `FUN_80046978` scales
each channel by the scratchpad brightness byte at `0x1F800393`, clamps, clears the armed flag and
calls `func_0x80024EE4(otlen - 1, 2, rgb)`: the farthest bucket, subtractive. The wash
is therefore one-shot per arm, so style `0` arms it again every frame. It darkens what
is already in the framebuffer.
