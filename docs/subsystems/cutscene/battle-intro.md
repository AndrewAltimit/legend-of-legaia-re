# Cutscene: the field-to-battle transition

Part of [cutscenes](../cutscene.md): the transition tick and handoff, style choice and length, the frame it owns, the mode-8 window and the starburst.

The full-screen effect between a field encounter trigger and the battle scene - the screen
shatters or swirls into battle - is its own overlay, **PROT 0979** (`field_battle_intro`, slot-A
base `0x801CE818`). It is identified statically by its head strings `efect init` /
`battle bgm %d` (`0x801CE854`) / `brule.xxx` (`0x801CE864`); see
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

## Transition tick + battle handoff - `FUN_801CF5BC`

The per-frame driver. A **phase counter** at `actor+0x22` sequences the handoff:

| Phase | Work |
|---:|---|
| 0 | battle-start sound + BGM level re-apply (below) |
| 1 | battle-mesh assembly (`FUN_80052770`) |
| 2 | load the battle BGM (`func_0x800567A8("battle bgm %d", id)`) and the battle-scene bundle (`func_0x8001FC00(0x36F + id, ...)`) |

Phase 0 makes two audio moves:

- It stores the battle-start cue id as a halfword **directly into `_DAT_8007B6D8`** - slot 0 of
  the 4-slot pending SFX ring the battle funnel `FUN_8004FE5C` appends into - bypassing the
  funnel, so the value is already in resolved ring-id space (= the static SFX descriptor index
  for sub-`0x64` ids; both are populated category-0 descriptors). The id is `0x1F` plain, or
  `0x4D` when the per-battle flags byte `DAT_8007BD60` has bit `0x80` up (the `battle_id == -1`
  pre-arm) or a scripted battle id `> 0` is already set. The plain store sits in the branch
  delay slot, so the flagged value **overwrites** it with no ring-counter bump.
- For a non-negative battle id only, it calls
  `FUN_80062004(DAT_80070536, _DAT_8007B910 << 15 >> 16, 100)` -
  `SsSeqSetVol(voice, ch 0, vol, ramp)` via `FUN_80061EDC` - re-applying the live audio level
  (halved into libsnd's `0..0x7F`) to the field-BGM voice over a 100-tick ramp. `DAT_80070536`
  is not a cue id: it is `0x8007052C + 0xA`, byte `+0xA` of the field-BGM sound-source actor -
  the bound voice id `FUN_80026478` keys on - runtime-written when the field track attaches (the
  static SCUS image holds `0`).

A parallel spin/camera timer `actor+0x1a` counts display frames (`+= DAT_1F800393`) against the
total duration `DAT_801D2458`: near the end it raises the ready bits `actor+0x2a |= 1` / `2`
(at `- 0x1E` / `- 6`), and at completion (`actor+0x2a == 3`) it writes the game-mode handoff
**`_DAT_8007B83C = 0x14`** (enter battle).

Two switches drive the visuals. A **style selector `DAT_801D2460` (0..=4)** dispatches to one of
five per-frame emitters through the jump table at `0x801CE890`; a second switch, table at
`0x801CE8A8`, applies a per-style screen fade `func_0x80024EE4(2, blend, level*0x10101)`, the
fade `level` ramped from the `actor+0x1a`-vs-`DAT_801D2458` remaining-time delta (a different
slope and threshold per style). Both run with `sp` swapped onto the scratchpad at `0x1F800310`.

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
| `ReapplyBgmLevel` | a no-op: the BGM director already plays at its configured level and the world models no field-mode duck |
| mesh assembly, bundle read, load waits | surfaced on `World::battle.intro_effects` for a host that owns those reads |

The init's list rebuild also stands every field placement still for the window: no placement driver `FUN_8003BC08`, so no ambient stream and none of its `rand()` draws (`World::battle_intro_owns_frame`). The fight opens on the seed the intro's seeding left.

## Per-style emitters (render-track GTE/GPU)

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

The per-record simulation each style runs - seeding, gating, integration - is in
`legaia-engine-vm`: `battle_intro_particles` (the two seeders), `battle_intro_styles` (styles 0,
1, 3), `battle_intro_tiles` (style 2), `battle_intro_swirl` (style 4). All five styles **draw**
through the engine's screen-overlay path; the packet builders are in `render-kernels::battle_intro`
(`emit_particle_field`, `emit_tile`, `intro_quad_to_screen`, `emit_swirl_band`,
`emit_spinup_ring`). The particle fields, the tile shatter and the early swirl are held to
retail by the [kernel differential](../../tooling/retail-kernel-differential.md), packet for packet:
a tile past progress `0` fades toward black by its progress on the dispatcher's depth-cue bank,
as retail's does. The late-phase swirl hands the band to the shatter renderer, which draws each
quad as its two triangles, spun about their own centroids and pushed apart; the port runs the band
through the same shatter kernel (`render-kernels::shatter`) with no deformation row, which the call
stages none of (inference from its arguments, not yet held by the differential). The swirl film
reads `.663` at its best pairing (`.641` when the port turned whole quads about the origin). The
spin-up ring models only the case-0 annulus of the multi-shape generator `FUN_80028158`.

### Which style a battle gets

The style is chosen inside the overlay, by the style-selection block of the transition init
`FUN_801CE8CC` (`0x801CE97C`..`0x801CEB38`). The entry is `0x801CE8CC`:
`0x801CE8C0..0x801CE8C8` are three data words. Inputs are the battle flags byte `DAT_8007BD60`
bit `0x80`, the resolved formation cell's first monster id `DAT_8007BD0C`, and - for two arms -
the current map/scene index `DAT_80084540`.

The default is style 2, so an ordinary random encounter shatters; style 3 is reached by three
formations and style 4 by one. Two of the eleven stores are delay-slot stores that land on both
arms of their branch, which is why the flags-set path defaults to style 1 rather than the
initial style 2. Port: `render-kernels::battle_intro_styles::select_intro_style`, whose doc comment
carries the full override table in retail's evaluation order.

`FUN_801D1CD4` is an inert stub - it writes a 12-byte local (`0, 0, 0x7D0, 0, 0, 0`) that never
escapes, then returns. `see ghidra/scripts/funcs/overlay_field_battle_intro_<addr>.txt` for each.

### How long a transition runs (`DAT_801D2458`)

The same init block seeds the duration two instructions before the style switch:
`addiu v0,zero,0x84` / `sw v0,0x2458(v1)` at `0x801CED14` / `0x801CED2C`, then
`sltiu v0,a0,0x5` on `DAT_801D2460`. **Every style runs 132 display frames** except the swirl,
whose jump-table arm (slot `4` of the table at `0x801CE840`, body `0x801CEFEC`) re-stores `0xFC`
at `0x801CEFF4` / `0x801CEFFC` - **252 frames**. Both stores are read off the overlay image's
instruction words (the decompiler's rendering of the init reaches past the dumped window). Port:
`render-kernels::battle_intro_styles::intro_duration_frames`.

That number is the denominator of everything time-shaped in the transition: each
`INTRO_FADE_RAMPS` entry is a *lead* before it (the longest is the curtain's `0x40`, so `0x84`
starts every fade at or after the midpoint), the ready bits are raised at `- 0x1E` / `- 6`, and
the tile shatter's spawn gate is measured against it.

The shatter makes a wrong duration visible. Its records hold at their seeded pose until
`delay < elapsed * 0x3C`, and `delay` is `rand() % 5000`, so the last record starts around frame
**84**. A transition shorter than that leaves part of the grid parked for its whole length; one
shorter than ~20 frames leaves all of it parked, which draws as a whitening fade over a
statically re-tiled screen. The signature is a per-frame primitive bounding box that never
leaves the seeded sheet's rect (`[0,-4]..[320,252]`, the projection of the `17 x 17` lattice at
view z `0x800`); a working transition's box grows past it on all four sides within the first two
dozen frames and its primitive count decays as records retire. `engine-render`'s
`the_tile_sheet_breaks_apart_over_a_retail_length_transition` pins that.

A degenerate seeder RNG parks the grid the same way: the delays come from 256 consecutive draws,
so a generator that converges hands every record the same delay (an LCG with an even multiplier
walks its state to a fixed point within a handful of draws). The seeders' `jal 0x80056798` is
BIOS `rand()` on the one kernel seed word `0x80009010`, and so are the port's: the seeders'
environment (`render-kernels::battle_intro_particles::IntroEnv`, shared by every host) draws
`IntroRng`, the BIOS step over a lent copy of `World::rng_state`, and its trig and root are
retail's (the bearing `FUN_80019B28`, the root `FUN_8005AF0C`, `_DAT_8007B7F8` the cosine and
`_DAT_8007B81C` the sine). With the same draws the four seeders' grids are retail's byte for byte.

### The init's draws

Only the init draws, and only through its seeder: the scatter (`FUN_801CFBB4`), curtain and
swirl seeders make no `rand()` call, the spin-up seeder `FUN_801D0164` one per cell (`32 x 40`),
and the tile seeder `FUN_801D081C` two per interior corner (`15 x 15`) plus one per tile
(`16 x 16`) on sub-styles `0` and `1`. A capture of a walked kor encounter
(`scripts/pcsx-redux/autorun_battle_intro_rand.lua`, tile shatter at sub-style `0`) counts 706
calls between the init's entry and its return, reads the seed word `0x09632944` before and
`0x0D59BDA2` after (the BIOS step applied 706 times), and counts none from there to the battle
mode. The tile records it dumps at the init's return carry all 256 seeded delays (`+0x0A`) equal to
`rand() % 5000` over that stream past the 450 corner draws. The port takes the same segment of its one stream: on the transition's first frame the
world records `BattleState::intro_rand_state` and steps `World::rng_state` past
`battle_intro_styles::intro_seeder_draws`, and the host's emitter replays the draws from the
recorded word.

### The transition owns the whole frame

Nothing else is drawn while it runs. The init routine's last act is `addiu v0,zero,9` /
`sh v0,-0x47c4(v1)` at `0x801CF180` / `0x801CF188` - **`_DAT_8007B83C = 9`**, the "efect" game
mode - so the field's mode-3 renderer does not run again until the completion arm writes `0x14`.

The field's last frame is captured once, at init: `DrawSync`, a `MoveImage` of the drawn frame
into the other display buffer, a `StoreImage` readback, an OR of the STP bit over every pixel,
then a `LoadImage` into the texture page at VRAM `(320, 256)` plus three `ClearImage` calls
blanking the borders. From there every visible pixel is a transition primitive sampling that
page.

So the base colour the styles compose onto is **black**, not the field. A particle packet is
semi-transparent on a page whose ABR is `1` (`B + F`), so a record still at its rest pose
reproduces its captured patch exactly only over a cleared frame; every patch that flies away
leaves the base colour behind it. Rendering the live field underneath gets both halves wrong:
the rest-pose patches read at double brightness, and the window's tail shows a still-animating
field once the last particle has expired.

The port composites the transition's screen primitives over a live scene
(`RenderTarget::SceneWithScreenPrims`), so it emits `render-kernels::battle_intro::backdrop_prim` -
an opaque display-rect quad at the farthest OT bucket - on **every** frame of the window to
stand in for the cleared frame.

Nothing clears the display buffer between the transition's frames, though, so a style that
draws no full-rect quad of its own draws over the frames before it. The spin-up field
(`FUN_801D0370`) arms no wash: its particles stay opaque at rest, and once a delay expires the
patch adds (`B + F`) wherever it flies, so the field stays up behind the confetti and the patches
crowding the centre add up to a white burst. That is what the retail film of `vozz`'s Viguro pair
(`3E FF 0A`, row `10`: flags bit `0x80`, monster `0x4A`, the selector's spin-up arm) shows;
composed from scratch over the backdrop, the port opened a black hole in the field instead. The
port keeps a CPU model of the display for this style, as it does for the curtain
(`BattleIntro::update_spinup_display`, drawn back as the trail quads): seeded from the capture,
uploaded under each frame's particles, and each frame's particles and ring rasterised into it
(`screen_prim_raster::rasterize_onto_15bpp`). Retail double-buffers the display, and so does the
model: it keeps both buffers and each drawn frame lands in the one two frames back, so a buffer
takes every second frame's particles. One buffer stepped every frame doubles what the additive
patches pile up.

The spin-up also runs at step `3`: a PCSX-Redux run of the style (the scatter film's exit state,
its selector inputs written on the first frame) reads entity clocks `0, 2, 6, 9, 12, ...`. Its
particle kernel integrates once per call, so the call cadence shapes the field: one call per clock
unit put the additive patches `53` px out on average at clock `36`, colour `88`, where retail's
ordering table holds them at `31..39` px, colour `115..117`. The port draws it as the scatter
does, one call every three units (`BattleIntro::advance_to`), which lands on those packets. Grade
`capture`. The init's two spin-up parts (`0x801D20F0` / `0x801D2134`) already draw through the
part runtime: their `+0x54` / `+0xB6` follow the same run's tick log value for value, and the disc
they draw matches the radial profile of retail's `GT3` packets (each quad cut into sixteen on
texture bank `3`).

The scatter field (`FUN_801CFDA0`, the selector's arm for slot-0 monsters `0x4C`, `0x88` and
`0xB3`) runs on the same display and differs by its wash: from the second frame on (entity clock
`+0x1A` non-zero) it arms `func_0x8004695C(0x101010)` (`0x801CFE1C..0x801CFE24`), which the
frame driver drains as a subtractive full-screen quad in the farthest OT bucket, ahead of every
particle. A patch at rest is opaque and redraws its own cell, so the field that has not peeled
off holds; where a patch has flown, the field fades out, and each flying patch leaves a fading
trail. The drain scales the colour by the frame step, which the same body floors at `3`
(`sw v0,-0x4628(v1)` at `0x801CFE00`), and lands on the buffer the frame draws into: two levels
times the step every other frame, one 5-bit level a vsync on the displayed pixel. The port runs
this style on the spin-up's display model and takes two levels a clock unit
(`2 * SCATTER_DISPLAY_DECAY_5`) off the buffer a frame draws into before the frame's particles
land; composed over the backdrop, every departed patch opened black at once.

A PCSX-Redux film of formation `[136]` (slot-0 monster `0x88`) from `retona_field_card_boot`,
made with the harvester's `LEGAIA_INTRO_SHOTS` (a screenshot every vsync from the field exit,
the frame step and floor beside it, and a state at the exit), reads step `3` and floor `3`
through the style and the display changing every third vsync. A vacated pixel reads `31, 31,
25, 25, 19, 19` on consecutive frames: six levels a buffer every two frames, the pairs the
two-buffer model reproduces. Grade `capture`.

The port draws the style on retail's cadence and blend. `BattleIntro::advance_to` steps it on
the multiples of three its clock passes, at step `3` (`SCATTER_FRAME_STEP`), so the display
model lands a frame's patches once every three units as retail's buffers do; stepped once a
unit, every patch smeared a continuous trail. A moved patch is a semi-transparent packet and
adds wherever it lands: the init ORs the mask bit over every pixel of its readback
(`0x801CEBF8..0x801CEC30`), whatever the display held. On a walked `map03` fight filmed under
each style ([below](#one-fight-under-every-style)), the field brightens to yellow-green where its
patches cross, on retail and in the port.

The engine side of the film is the retail-compare child for `retona_field_card_boot` run with
`--battle 11` (the row the harvester's `LEGAIA_WANT=136` rolled), `--screenshot-every 1` and
`LEGAIA_BATTLE_ARM_TICK=120`, so the fight is armed out of a field the window has drawn.

A host redraws more often than the scatter steps, and the display model must not move on the
redraws between steps: the model already holds the last step's patches, which the host draws live
over the uploaded page, so re-uploading it on a redraw added every patch and the starburst twice on
two frames in three (`BattleIntro::update_spinup_display` leaves the page alone until the next
step). The model's rasteriser follows the GPU's top-left fill rule, so a quad's diagonal and the
edge two fan quads share take one additive layer, not two. With both, the scatter film reads `.629`
at zero lag and `.687` at its best pairing (`.535` / `.589` before). Grade `capture`: the CPU
model, run over a retail frame's own packets and the buffer that frame drew over (a PCSX-Redux
state every vsync and its ordering table), lands within about one 5-bit level of the buffer the
frame left, radius by radius from the starburst's centre.

### The mode-8 window

The transition does not start on the frame the encounter stores game mode `8`. The mode table's
row `8` (`0x8007078C + 8 * 0x18`) names the handler `FUN_80025E68`, which copies the intro overlay
out of its RAM cache (`efect MemCopy`, `gp+0x780 == 2`) or loads it (`efect OverLoad`), polls the
CD stream (`FUN_8003DE7C(0)`) and calls the init; the init's last store is mode `9`, and the
transition entity first ticks on that frame. The init's work is the window's length: its capture
`DrawSync` / `StoreImage` and the loop ORing the mask bit over all `320 x 240` pixels of the
readback (`0x801CEBF8..0x801CEC30`) run about four vsyncs on the film of formation `[136]`. A
PCSX-Redux trace from the exit state reads the handler one vsync after the mode-`8` store, the
pixel loop over the next three and a half, and the entity's first tick five vsyncs after the store,
in the vsync the init stores mode `9`. The main loop also holds the handler while a CD read is in
flight (`FUN_8003DE7C`'s poll at `0x800161C0`), which lengthens the window on a scene whose stream
is still busy; the films of the two `retona` intros and the Queen Bee ambush read none.

The world holds the encounter session for that window before its first transition tick
(`World::tick_encounter`): six ticks, the span the encounter jolt's capture measures
(`ENCOUNTER_JOLT_VSYNCS`), with the countdown and the entity both still and the field drawing its
last frame. The CD-read hold is not modelled. Matched on the radial brightness profile of the
starburst, the engine film then runs about thirteen vsyncs ahead of retail's, six fewer than
without the window; about three of those are the frame retail's double-buffered display shows a
draw after the tick that built it, and the starburst's halo, larger and brighter in the engine at
the same transition clock, accounts for most of the rest of the profile fit.

A walked roll does not store mode `8` on its own frame. `FUN_801D9E1C`'s success advances the
encounter SM's state (`0x801DA2A0..0x801DA2AC`) and keeps the formation record at `+0x94`; the
next frame's state-`1` arm of `FUN_801DA51C` copies the formation into `0x8007BD0C`, raises the
jolt (`0x801DA70C..0x801DA718`) and stores mode `8` (`0x801DA724`). The mode-`8` handler runs on
the frame after that. A per-vsync PCSX-Redux log of a walked `teien` fight reads the order
against the first vsync showing mode `8` (`T`): the field sequence stopped at `T + 4`, mode `9`
at `T + 8`, the battle-start cue's voices at `T + 10`, mode `0x14` at `T + 141`; the window is
longer than the six-vsync minimum there, the state loaded eleven vsyncs before the roll. So a
walked roll leads the load window by two ticks (`INTRO_STORE_LEAD_TICKS`): the roll's, and the
store's, on which the jolt starts. Both are game frames, so the store lands a whole frame step after
the roll: `karisto_sol_pre_encounter`, a world-map roll at step `3` through the same reader, rolls on
vsync `36`, reads mode `8` from `39` and stores the battle-start cue on `46`, which the port matches
by counting the lead on fired game ticks only. On the window's minimum the port then keys the field off at
`T + 3`, ticks the entity first at `T + 7` and attaches the battle theme at `T + 139`, the order
of [the battle music timeline](../audio/bgm-scene-entry.md#the-battle-music-timeline). A scripted fight's op `3E` takes the same lead: its arm points the SYSTEM entity's `+0x94` at the row and advances the entity SM, whose state-`1` arm stores mode `8` on the next frame, and the field's lists run on that frame (`vozz_genesis_tree_songi`'s ambient emitter draws its `84` words there). A fight armed between ticks
(`World::force_encounter`, a tool's direct battle) has no roll frame and opens the window at once.

The swirl draws over the same never-cleared display. Its bands cover it early; past
`LATE_PHASE_FRAME` they thin out, the tick arms the same `0x101010` wash, and the init's five
expanding discs (`0x801D222C`) leave filled trails that whiten the centre. The port runs the swirl
on the particle styles' display model too, washed by the scatter's drain in its late phase. A
retail film of the style (the `retona` exit state with slot-0 monster `0xB5` poked into the
selector input) scores `.641` against the engine's at its best pairing, `.636` composed from
scratch, with the late bands turned as whole quads.

The late bands add as well: `FUN_80029888` reads the flag word's top byte `0x81`, whose `0x80`
raises the packet's semi-transparency and whose low bits pick `B + F` (`0x80029A14..0x80029AAC`).
The style draws every `3` clock units while the field's dear frames stand in the pacer's ring,
every `2` from clock `51` and every `4` through the late phase, whose frames stand on the
ring's clamp, and the port steps it there (`tick.rs`'s `draw_step`): stepped once a unit, the discs
and bands pile up on the uncleared display until the screen is white.

Against the clock the two run close until the discs peak. Read on the style's own clock (the
retail film of `karisto_sol_pre_encounter` with slot-0 `0xB5`, its clock counted from the store
of mode `9`; the port's `play-window --scene map03 --battle cell:B5 --retail` with the arm held
until the field is drawn), the late phase's dark opens on both at clock `95` to `98` and the white
tail rises on both at `230`. Between them the port's centre disc grows from clock `125` where
retail's grows from `131`, peaks smaller (a white radius of `74` pixels at `149` against `91` at
`158`) and shrinks back to `22` by `176` where retail's holds `29` from `188`, so the second dark
phase opens nine to fifteen clocks early: retail's frames from `161` to `227` match the port's
from `12` to `33` clocks earlier. Both washes take the frame's mean down at the same rate once it
starts, so the difference is where the discs stop redrawing the centre, not the drain. The discs'
waits are retail's (`0x28` to `0xA0` on the second to fifth, stored in the delay slots of the
following spawns, `0x801CF048..0x801CF0A8`). Grade `capture`.

#### One fight under every style

`scripts/pcsx-redux/autorun_battle_entry_timeline.lua` walks a state
into a fight, hands the intro's init another first monster for its own run and puts the
formation's back on its return, so one encounter films every style and loads its own fight.
From `karisto_sol_pre_encounter` the scatter's and the swirl's frames stand on the port's, patch for
patch, and the curtain's row and column grids, its stretch and its fade match, the port a few vsyncs
ahead where its fight is armed without a walked roll.

### The init's parts: the starburst

Every arm of the init's style switch seats parts beside its seeder: draw-kind-4 move-VM records
in the overlay's own image, handed to the SCUS stager `FUN_80021B04(pos, rot, record, 0x1000)` at
position `(0, 0, 0x3C0)` with no rotation. Each is a transform node whose program sets an
additive, double-sided colour word (op `0x0C`, mode byte `0xC9`; `0xCA` on two of the swirl's)
and a default-arm node of the procedural ring / crown / star builder `FUN_80028158` (op `0x13`),
then waits, sets its radius, level and spin rates (ops `0x14`, `0x0D`, `0x04`) and waits out its
life before op `0x08` halts it.

| Style | Records seated |
|---|---|
| scatter | `0x801D1F14`, `0x801D1F60`, `0x801D1FB0`; sub-style `> 0` adds `0x801D2000` three times and `0x801D2050`; `>= 2` adds `0x801D2000`, `0x801D2050` and `0x801D20A0` twice |
| spin-up | `0x801D20F0`, `0x801D2134` |
| tile shatter | `0x801D2178` |
| curtain | none (the stub `FUN_801D1CD4`) |
| swirl | `0x801D222C` five times, `0x801D2380`, `0x801D23D8`, `0x801D2278`, `0x801D22D0`, `0x801D2328` |

The init also writes into some of the parts it was just handed, after their first VM run, several
of the stores sitting in the delay slot of the next spawn's `jal` and so landing on the part the
previous call returned: the scatter arm tints its three `0x801D2000` rings blue, green and red
(`+0xA0`) and staggers their radii (`+0xB4` / `+0xB6`), the sub-style-2 set re-tints and delays
four more (`+0x54`), and the swirl arm delays its second to fifth discs by `0x28` steps each.

The parts live in the field actor list. The part tick `FUN_80021DF4` runs them each frame at the
frame step times the speed byte `8`, and the actor walk `FUN_8001ADA4` (called from
`FUN_8001D140`) draws them through `FUN_80043390` under the transition's GTE file: identity
rotation, zero translation, `H = 0x80`, centre `(160, 114)`. None of the style bodies draws them.
On the scatter film they are the white starburst with a blue core that grows at the screen centre
from about the twenty-fifth vsync until it fills the frame: a PCSX-Redux write watch on its
packets names `FUN_80043390` under that walk, and the seven actors it draws carry the scatter
records at `+0x48`. A breakpoint on the part tick logs their state frame by frame, and the
packets the film's ordering table holds 42 vsyncs past the exit sit where the transition's GTE
file puts that state (the eight-ray star's tips 131..133 pixels out, the tinted rings' 53..59).
On the shatter (a film of formation `[33, 68]` from the same state), its one part is the fan of
thin rays behind the flying tiles. Grade `capture`.

#### Port

`legaia_engine_effects::battle_intro_parts` seats each style's records out of the
PROT 0979 image, ticks them on the move VM and the part tick's blocks, and draws them through the
builder port `effect_default_arm` and the transition's projection, as gouraud quads at the
resident patch's modulation (the builder's untextured packets sample page `0x1F`, CLUT `0x7F84`,
grey `14`). The emitter holds them behind `render-kernels::battle_intro::IntroPartRuntime`,
steps them in `BattleIntro::tick`, and lands them in the display model with the frame's
particles. `engine-effects`'s `battle_intro_parts_disc` holds the seven scatter parts to the
logged state after six, twelve and twenty-one ticks and their packets to the film's.

### The fade's second argument is a blend mode, not a depth

`func_0x80024EE4(layer, blend, rgb)` pushes a five-word untextured quad over the whole display
rect - command byte `0x2B`, semi-transparent - preceded by a `SetDrawMode` packet whose tpage
word is `(blend << 5) | 0xE` (`sll a3,s3,0x5` / `ori a3,a3,0xe` at `0x80024FB0` / `0x80024FBC`).
GP0 tpage bits `5..=6` are the ABR field, so the second argument lands there verbatim. `a0` is
the OT layer, `2` on all five arms.

| Style | Ramp lead / slope | `blend` | Where the tail lands |
|---|---|---|---|
| `0` scatter | `0x18` / 12 | `2`, or `1` when `DAT_801D2464 == 2` | black (white-out on the sub-2 arm) |
| `1` spin-up | `0x18` / 16 | `1` | white |
| `2` tile shatter | `0x1C` / 16 | `2` | black |
| `3` curtain | `0x40` / 4 | `2` | black |
| `4` swirl | `0x20` / 10 | `1` | white |

ABR `1` is `B + F` and ABR `2` is `B - F`; the ramp colour is the level smeared across all three
channels, so the same white ramp whites out under `1` and blacks out under `2`. Reading the
argument as an OT depth would put every style on ABR `0` (`0.5B + 0.5F`) - a tail that never
reaches either end.

The armed wash `FUN_8004695C(rgb)` goes through the same emitter. It only sets `gp+0x9D4 = 1` /
`gp+0x9D0 = rgb` (and clears `_DAT_8007B6CC`); the drain `FUN_80046978` scales each channel by
the scratchpad brightness byte at `0x1F800393`, clamps, clears the armed flag - so it is
one-shot per arm, which is why style `0` re-arms it every frame - and calls
`func_0x80024EE4(otlen - 1, 2, rgb)`: the farthest bucket, subtractive. It darkens what the
framebuffer already holds rather than filling it.
