# Field-to-battle intro presentation

Part of [battle stage and camera](../battle-stage-camera.md): the PROT 0979 transition overlay, its five styles and the battle load.

The overlay PROT 0979 `field_battle_intro` covers the change from the field to the battle scene.
It prepares the battle and drives one of five visual styles. Both parts run on both hosts.

```mermaid
sequenceDiagram
    participant W as World
    participant T as "Transition entity"
    participant I as BattleIntro
    participant H as Host
    W->>T: "arm session Transition phase"
    H->>I: "one-shot field frame capture"
    loop "each frame until clock > total and ready == 3"
        W->>T: tick_transition
        T->>I: "clock sync"
        I->>H: "ScreenPrims over the scene"
    end
    T->>W: "enter battle"
```

<a id="handoff"></a>
## Battle hand-off

`FUN_801CF5BC` is ported as `battle_intro_transition::tick_transition` and driven once per frame
by `World::tick_battle_intro` while the encounter session sits in its `Transition` phase. Phase 7
is terminal: it raises `ready` bit 1 and stops advancing, and bit 0 comes from the post-switch
spin test, so `ready == 3` is the completion state.

Every battle entry goes through this phase, as in retail: the field step roll, a scripted carrier
fight (the op-`0x3E FF` / dialogue-engage path, `World::begin_field_carrier_battle`), and a
world-map contact (`World::begin_world_map_encounter`). A scene with no session of its own (towns,
the overworld) gets a bare bracket installed on demand (`World::install_encounter_bracket`). A
story fight is never lost to a post-battle `Grace` window, which is reset before arming.

The drain into the actual entry runs in every relevant mode: `live_field_tick` under the live
loop, a live-loop-off arm of the `Field` tick (`--no-live-loop` gates the roll, never an armed
fight), and the `WorldMap` tick (which drains into `World::enter_world_map_battle`).

### Duration

A transition lasts 132 display frames, or 252 for the swirl. That is the intro's own
`DAT_801D2458` (`battle_intro_styles::intro_duration_frames`,
[`cutscene/battle-intro.md`](../cutscene/battle-intro.md#how-long-a-transition-runs-dat_801d2458)).
The entity clock counts up to the number the session counts down from.

The session arms before the style is known, so `World::tick_battle_intro` resolves the style on
the transition's first frame (`World::battle_intro_style_inputs`, the same resolver both hosts arm
their emitters through) and rebases the countdown onto its length
(`EncounterSession::set_transition_length`); a caller that set its own length keeps it.

Both clocks count display frames: the entity adds the frame step `0x1F800393` per tick
(`0x801D19F0..0x801D19FC` in the swirl, `0x801D0E24..0x801D0E34` in the shatter), and one world
tick is one display frame, so the swirl runs 4.2 s and every other style 2.2 s. Every fade ramp is
a lead before it, and the tile shatter's records hold at their seeded pose until
`delay < elapsed * 0x3C` with `delay = rand() % 5000`, so the grid needs ~84 frames just to finish
starting.

## The five styles

| Style | Retail tick | Simulation port | Packet builder port |
|---|---|---|---|
| Scatter particles | `FUN_801CFDA0` | `battle_intro_styles::tick_particle_field` (`PARTICLE_TICK_A`) | `battle_intro::emit_particle_field` |
| Scatter with spin-up | `FUN_801D0370` (+ ring tail `FUN_801D1CFC`) | same, `PARTICLE_TICK_B` | same + `emit_spinup_ring` |
| Tile shatter | `FUN_801D0D24` | `battle_intro_tiles::tick_tile_grid` | `battle_intro::emit_tile` |
| Swirl fan | `FUN_801D1888` / `FUN_801D1A20` | `battle_intro_swirl::tick_swirl` | `battle_intro::emit_swirl_band` |
| Screen-strip curtain | `FUN_801D11D0` | `battle_intro_styles::tick_curtain` | `battle_intro::intro_quad_to_screen` |

The simulation kernels are in `crates/engine-battle-vm`, and the packet builders are
`render-kernels::battle_intro` (`crates/render-kernels/src/battle_intro.rs`). `BattleIntro` holds
the style's working set between frames and synchronises its clock from the live transition entity.
The one-shot field frame capture lands the drawn field in the texture pages each style's packets
name (`Renderer::capture_scene_rgba` -> `land_capture_rgba` on the native window, `gl.readPixels`
-> `play_intro_land_capture` on the page). The emitted `ScreenPrim`s composite over the scene:
through `RenderTarget::SceneWithScreenPrims` natively, through the page's screen-prim pass in the
browser. The hosts differ only in how the captured frame is read back
([`host-drift.md`](../../tooling/host-drift/decisions-field-render.md#screen-space-psx-primitives-across-the-two-hosts)).

<a id="what-the-capture-holds"></a>
## Field capture

The styles cut up a capture of the frame the player was looking at, as retail's intro copies the
displayed framebuffer. Both hosts capture their **finished** frame on the tick the emitter arms:
the 3D pass with every enhancement it runs (enhanced lighting under the chosen time of day, the
volumetric ground fog, the occlusion fade, the glow sprites) and both screen-primitive lists (the
fog-pool particles, the actor drop shadows, the attached-light pools, the fades). Only the
transition's own layer is left out, because its backdrop and strips sample the capture.

- The native window composes its screen layers a second time without the transition list and reads
  that target back (`render_scene_frame`).
- The page composes the arming tick without the transition list (`tick_battle_intro`) and reads
  its frame back after the last screen-prim pass.

With every enhancement off the capture is the faithful frame the window presents on that tick. A
capture of the bare 3D pass alone would drop all of the screen layers, retail's fog-pool particles
and drop shadows among them, and on the page also the volumetric fog, which draws after the 3D
pass.

`LEGAIA_DIAG_INTRO_CAPTURE=<png>` writes the native capture out, and `LEGAIA_BATTLE_ARM_TICK=<n>`
holds a `--battle` arm until world tick `n` so the capture follows frames the window has already
drawn.

<a id="where-the-capture-lands-in-the-page"></a>
## Capture position in the texture page

The captured frame sits four rows down in its texture page: drawn row `d` is at page `v = d + 4`,
and every style's texel coordinates are authored against that. Retail's field draws a `224`-row
area starting at VRAM row `4` (`FUN_8001DAF8(0x140)` installs both draw environments at `y = 4`
and `y = 0xF4`), and the transition init (`FUN_801CE8CC`) copies `0xE8` display rows from row `0`
- `MoveImage` at `0x801CEBC8`, `StoreImage`, the mask-bit loop, `LoadImage(320, 256, 320, 232)` at
`0x801CEC4C` - then clears three rects to `0x0000`: `(320, 256, 320, 4)`, `(320, 484, 320, 28)`
and `(640, 256, 16, 256)`. The particle grids seed `v` from `4`, and the tile grid's projection
puts its top edge four rows above the screen. A live shatter state's VRAM shows the layout exactly
(`v 0..=3` and `v >= 228` zero, `v 4..=227` all mask-set;
`scripts/pcsx-redux/autorun_tile_shatter_page.lua`).

The port lands its frame at the same offset (`vram_capture::FIELD_CAPTURE_LAND`)
and clears the same rects around it (`FIELD_CAPTURE_CLEARS`), except that it
lands all `240` rows it draws (`v 4..=243`) where retail lands `224`. Two
consequences follow from the console's layout:

- The tile shatter and the particle styles start on the field as it was;
  landing at `v = 0` put their first frame four rows high.
- The curtain's column record (descriptor `2`, `v0 = 0`, `h = 240`) samples
  from `v = 0`, so its identity frame is the field four rows *down* over four
  black rows, on the console as in the port.

The bottom tile row is the one place where the port departs from the stored bytes. The seeder
stores `v = (y + 0x800) >> 4` with `sb` (`0x801D0AC0`), so the grid's bottom edge (`v = 0x100`)
wraps to `0` and a bottom-row tile maps `v = 240` down to `0`, a squashed, inverted copy of the
page. On the console that row starts on screen row `236`, under the `224`-row draw area, so it is
never seen at rest. The port's frame is `240` rows tall, and the wrap showed as a band of garbage
across its last rows on every shatter frame; `battle_intro::emit_tile` reads a wrapped bottom edge
as `0xFF` (`unwrap_bottom_edge_v`).

What each emitter builds, the dispatcher flag decode and the two details the port does not carry
are on
[`cutscene/battle-intro.md`](../cutscene/battle-intro.md#per-style-emitters-render-track-gtegpu).
`crates/engine-render/src/tests/battle_intro_emitter.rs` pins per-style packet counts, geometry
and OT linkage, and `crates/render-kernels/tests/battle_intro_chain.rs` the working-set
arithmetic.

<a id="the-curtain-is-a-render-to-texture-and-only-its-row-pass-is-on-screen"></a>

<a id="the-curtain-a-render-to-texture"></a>
## Curtain render-to-texture

The curtain draws two passes to two different places, and only the second is on screen.
`FUN_801D11D0` links draw-environment packets into the ordering table between them; a higher OT
bucket draws first:

| OT bucket | Packet |
|---|---|
| `0x1F4` | `SetDrawOffset(0, 0)` + `SetDrawArea(320, 0, 320, 240)` |
| `0x1EA` | `FUN_801D1D9C(0x1EA, 2, 0x808080)`, the mid-pass emitter |
| `0x1C2` | the column strips |
| `0x190` | `SetDrawArea(0, y, 320, h)` + `SetDrawOffset(0, y)`, the back buffer |
| `0x12C` | the row strips |

The column pass runs with the draw area on VRAM `(320, 0)` and its offset at zero, so its
primitive coordinates are absolute VRAM. `CURTAIN_COL_DRAW_BIAS` (`0x1E0`) makes that fit: a
column that passes the visibility test (which re-centres on `0xA0`) lands at `x` in `320..640`.
That rect is what the row pass's texture pages `0x105` / `0x108` decode to, so the row pass
samples what the column pass has just drawn. The image is warped horizontally into an
intermediate, then sliced vertically out of it; only the second slice reaches the display.

Retail never clears either target. Two decays fade the old picture instead:

- On the display, `FUN_801D11D0` re-arms the screen wash `FUN_8004695C(0x80808)` at the top of
  every frame (`0x801D1228..0x801D1230`). The drain `FUN_80046978` multiplies the colour by the
  frame step `0x1F800393` (`0x80046994..0x800469EC`), and the quad lands on the buffer the frame
  draws into. The display has two, so an undrawn pixel holds for two frames and then drops 8 per
  channel times the step: one 5-bit level every two vsyncs, whatever the step.
- On the intermediate, the mid-pass emitter `FUN_801D1D9C`
  (`ghidra/scripts/funcs/overlay_field_battle_intro_801d1d9c.txt`) is `FUN_80024EE4`'s shape
  pointed one screen right: a five-word `0x2B` semi-transparent quad over
  `x 0x140..0x140+W, y -4..H` (the display halfwords `_DAT_1F80038C` / `_DAT_1F80038E` biased by
  `0x140`) behind a `SetDrawMode((abr << 5) | 0xE)` packet at the same layer. With the curtain's
  arguments it subtracts `0x80` per channel from the whole intermediate each frame, between the
  draw-area install and the column strips, so a culled column ghosts out over two frames.

The port reproduces both:

- The one-shot field capture goes in the *columns* rect only
  (`capture_rects_for`); the rows rect is the intermediate, overwritten every
  frame.
- `battle_intro::compose_curtain_intermediate` rasterises the column pass on
  the CPU, because a screen-space quad list has no render-to-VRAM target. The
  intermediate persists across frames and decays by one mid-pass step.
- A CPU model of the two display buffers - both seeded from the field capture, as
  retail's init seeds them, each decayed by the step on the frames that draw into
  it and overdrawn with those frames' row strips - is uploaded into a spare VRAM rect
  and drawn as textured backdrop quads behind the live strips
  (`battle_intro::CURTAIN_TRAIL_RECT` + siblings), so the gaps between
  departing rows show the fading trail.

A PCSX-Redux run of a `kor` field encounter with the style selector `DAT_801D2460` set to `3`
confirms both rules. The wash packet is `0x181818` on the step-`3` frames that open the style and
`0x080808` on the step-`1` frames from clock `51`, and an undrawn pixel sits three levels, then
one level, under the picture two frames back. The test
`an_undrawn_curtain_pixel_fades_by_the_step_on_every_other_frame` holds the model to it.

<a id="the-battle-load"></a>
## Battle load

The screen stays black for about `160` vsyncs between the intro's last frame and the fight's first
picture. No pacer pass runs in two stretches of that time, read with
`autorun_battle_entry_timeline.lua`:

- The opening takes `37` vsyncs on every entry. Mode `0x14`'s init works for `8`, stores mode
  `0x15` and reads the first monster species' `0x14000`-byte block (PROT 0867).
- The stage loader's pass takes `95` to `125`. The sweep then runs its opening passes
  ([`entry_stage_load_pass`](camera-framing.md#the-battle-entry-sweep)), and the last calls
  `FUN_800513F0`, which keeps that pass for `95` to `125`: the party's assembly (`19` for Vahn
  alone, `43` to `48` for three), a block for each further species, two sectors of the sound index
  (PROT 0888) and the region's stage stream.

| Fight | Party | Species | Stage sectors | Loader, retail / port |
|---|---|---|---|---|
| `map03` | 3 | 2 | 40 | `125` / `122` |
| `town0c`'s Queen Bee | 1 | 2 | 40 | `96` / `96` |
| `noaru` | 3 | 1 | 47 | `95` / `92` |
| `kor` | 3 | 2 | 39 | `123` / `122` |
| `tower` | 3 | 2 | 37 | `116` / `121` |
| `retona` | 3 | 2 | 28 | `118` / `117` |

On Mednafen, whose drive seeks, a `map01` fight with one species reads `51` from mode `0x14` to the
first pass (the intro's last frame included) and `99` for the loader; the port prices `47` and `99`
([the drive's law](../../tooling/emulator-timing.md#data-reads)).

The retail-faithful mode holds both (`legaia_engine_battle_vm::battle_load`,
`World::arm_battle_load`): the world stands still, draws no `rand()` and drains no cue,
and the battle theme plays on over the black as retail's does. With the load pauses
skipped, the default, the fight opens on the tick after the intro.

<a id="reads-behind-the-opening"></a>
### Reads behind the opening

The drive is still busy when the picture comes up. `FUN_800520F0` runs once a pass and walks its step
byte `DAT_8007BD71`: an even step issues a read, the odd step behind it polls `FUN_8003DE7C(1)`
(`0x800526C8..0x80052744`).

| Steps | Read | Sectors |
|---|---|---|
| `0` | the smallest monster id's voice bank (PROT 0891) | the bank's |
| `2` | the largest id's, in a mixed formation | the bank's |
| `2` or `4`, `6` | PROT 0869, the first read `0x19000` bytes | `50`, `46` |
| `8` | PROT 0870 | `49` |
| `10` | PROT 0871 and 0872 | `39` |
| `12` | PROT 0873 | `4` |

At the end the byte reads `0xFF`, and from the next pass the routine calls the side-band applier
(`jal 0x801F17F8` at `0x80052750`). A turn picked earlier has its stage `ctx[+0x276]` up and its slots
unread, so its action waits in state `0x0B`. On `karisto_sol_pre_encounter` the walk runs from vsync
`341` to `543`, the pick is on `501` and the slots land by `615`.

Port: `battle_load::LoaderWalk`, stepped by `World::tick_battle_pass_draw`, in the retail-faithful mode
only. It is not modelled for a stage overlay (`_DAT_8007B64A` non-zero), whose module is one read more,
or for the bank PROT 0875 that `DAT_8007BD11 == 4` selects. Grade `disassembly` + `capture`.

<a id="the-transition-owns-the-whole-frame"></a>
## Frame ownership

Only the transition draws while it runs. Retail's init writes game mode `9`, and the field
renderer does not run again until the completion arm hands over (details, including the capture
chain and the per-style fade blend modes, on
[`cutscene/battle-intro.md`](../cutscene/battle-intro.md#the-transition-owns-the-whole-frame)).
The port has no such mode: it composites the transition's primitives over a live scene.

`battle_intro::backdrop_prim` stands in for the absent mode: an opaque
display-rect quad at the farthest OT bucket, emitted on every frame of the
window as `prims[0]`, including frames a style draws nothing on. It keeps a
rest-pose patch from drawing additively over a live copy of itself, and keeps
the live field hidden once the last particle expires.

A style's opening pass draws no geometry, and the scatter holds it for three clock units. Retail's
display keeps the field's picture there: a `map03` encounter filmed one screenshot a vsync goes from
the still field to the first moving shards with no dark frame between. `step_battle_intro` therefore
holds the live field until the style has drawn (`BattleIntro::hold_field`), on the smooth path and on
the game frames of `--retail` alike, and both hosts draw that field from the scene's own VRAM: the
capture has landed on rects its textures use. Guard: `battle_intro_first_frame_disc`.

A spin-up transition can end in black frames, as retail's does. `FUN_801D0370` decays a moving
particle's colour by `-0x50505` per frame, and the tick's top-byte test masks it for good once
that underflows. Run a clock unit a frame the field would expire around a third of the way in,
before the fade ramp starts at `total - 0x18`; at the step-`3` pace retail's spin-up frames keep,
about two thirds of the grid still draws on the completion frame ([the opening's `rand()`
order](camera-opening.md#rand-order-of-the-opening)).

Retail spends the gap on the CD: phase 5 issues the battle-data read and phases 3 and 6 sit in
`FUN_8003DE7C`'s "READ WAIT" poll. Because the completion arm needs `clock > total` **and**
`ready == 3`, the 132 frames are a floor rather than a length. The intro's own reads end inside
the floor on every filmed entry, so the floor is the whole window and the gap draws as black.
Guard: `every_transition_frame_covers_the_screen` in
`crates/engine-render/src/tests/battle_intro_emitter.rs`.
