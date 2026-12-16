# Divergence shapes

Part of the [retail comparison corpus](../retail-compare.md): the shapes a low score takes and what each indicates, with the framebuffer and ghost cases.

Shapes the corpus separates, each with what it indicates:

| Shape | Indicates |
|---|---|
| engine frame far closer to the state's other framebuffer than to the displayed one (`koru_pre_*`, `cort_evolved_card_pre_doomsday`) | the capture instant: the engine drew retail's next pass and the RAM does not say what the screen's pass was ([below](#the-other-framebuffer)) |
| retail `3` to `6` luma brighter on a PCSX-Redux state, evenly over the frame and with a stronger `4 x 4` pattern (`gimard_burning_attack`) | that emulator's dither on Gouraud polygons, which the image child reproduces; a residual of this shape is a polygon the child reads as the wrong kind ([below](#a-pcsx-redux-frame-keeps-what-the-console-floors)) |
| camera exact, frame smeared by stretched texture planes or one flat colour | a mesh retail does not draw there: a sky dome's back faces ([NCLIP](../../subsystems/renderer/culling.md#the-field-pass-culls-back-faces)), a never-spawned actor slot at the origin, a prop at the wrong [render scale](../../subsystems/renderer/vram.md#field-static-object-placement-town01), or a window-owned prop outside the region box |
| engine frame black where retail shows a floor or backdrop, every other channel exact (`noaru_field_card_walk`) | a mesh-bearing ambient part seated off its anchor: noaru's ice floor rides the camera focus through move-VM ext `0x24` ([move-vm-overlay-ext](../../subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)) |
| retail frame black beyond a rectangle, the engine's filled | the visible-tile window (op `0x46`); the port draws the whole scene |
| an idle status panel in the engine frame only | the engine's panel placement, or its suppress / rearm gates, against retail's - the countdown's phase is aligned |
| effect missing in the engine frame (save-point crystals, spell glows) | an actor or effect the fresh entry does not spawn, or one the port does not draw |
| camera and dialogue off together, `script` detail says the gate was not met | a record the phase gate could not bring the engine to ([mid-script states](mid-script.md)) |
| flags `+sys` bits only the engine has, on a gated state | a placement the record poked ran its talk body in the engine ([mid-script states](mid-script.md)) |
| flags `+sys` / `-sys` one bit apart inside `0x19B..0x1AA` | the entry script's one-hot region selector, re-evaluated at the seat ([the region selector band and the entry order](divergence-field.md#the-region-selector-band-and-the-entry-order)) |
| `view_window` at `0` beside that selector pair | the same pass: each selector arm applies its own op `0x46` window, which the band hold lands with the bit ([the region selector band and the entry order](divergence-field.md#the-region-selector-band-and-the-entry-order)) |
| a room or selector bit down in the engine only, the system script's PC never moving off its loop head | the system context halted, or a record holding the player from the landing: a pre-fight flag ([a pre-fight flag runs the entry's post-battle branch](divergence-field.md#a-pre-fight-flag-runs-the-entrys-post-battle-branch)), or a halt nothing clears |
| `fog_gate` and flag `0x01F` up in the engine only (`rikuroa_post_genesis_tree`) | script progress a card load undoes; the seed lowers what the entry head raised and retail holds down ([a flag the entry raises on every load](divergence-field.md#a-flag-the-entry-raises-on-every-load)) |
| retail's camera focus thousands of units off its player (`kor5_post_43a_checkpoint`: player Z `5312`, focus Z `11840`) | a focus left behind - a probe poke, or a script carrying a movement-locked player; the seed lands retail's focus ([a poked player keeps the arrival focus](divergence-arrival.md#a-poked-player-keeps-the-arrival-focus)) |
| a town label over the overworld's `H`, word `2000` and fog gate | a door caught before the town's field init ran; scored as the overworld `0x80084540` names ([arrival states are captured before the town runs](divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)) |
| retail word held by a flag the entry script already consumed (`garmel`'s `0x196`) | script progress: the track was started by a beat that has since cleared its trigger flag, so a card load would not restart it |
| camera depth and position off on an ending vignette (`ending_vignette_rimelm_walkaway`) | the credits walk against the camera glide: a frame of residue left ([ending vignettes are mid-script](divergence-arrival.md#ending-vignettes-are-mid-script)) |
| camera eye X / Y a few units off retail's on a scripted glide whose law lands every other axis exactly (`urudre2_dark_floor` `(0, -5)`, `conc3_ceremony_mist_monsters` `(12, -13)`) | the screen shake (`_DAT_8007B630 != 0`): the RAM eye carries that frame's jitter pair (scene control block `*(0x801C6EA4)` `+0x18` / `+0x1C`, two `rand()` draws), and the displayed frame is the pass before, whose pair the RAM no longer holds |
| camera eye X / Y a few units off retail's on a settled scripted shot, the shake at rest (`conc3_ceremony_noa_box` `(2, -4)`) | the pair live when the shot snapped: the player tick's `FUN_801D9D30` takes it back out of eye X / Y on its next frame, so the shot stands that far off the script's eye for as long as it holds. It is `rand()` history; the image child stands a scripted shot with no glide in flight on the RAM's eye X / Y and pair (`LEGAIA_SEAT_SHAKE`) |
| a translucent near-camera body brighter or wider in the engine frame (`theeder_summon_mid_cast`, `nivora_duel_pre_megaton_press`) | the near-camera ghost (`0x8300_0000`, bank 2, `B + F/4`) a frame or two off the displayed one, not a blend defect ([below](#a-near-camera-ghost-is-checked-against-retails-own-packets)) |

## The other framebuffer

A state holds two finished pictures: the buffer on screen, and the one the GPU
drew last. `scripts/ci/retail-compare-buffers.py --report DIR` scores a report's
engine frames against both, offline. The test separates what the single-frame
score cannot: a frame near the undisplayed buffer drew retail's next pass
correctly, so the distance to the displayed one measures the instant the state
was saved, and a frame far from both measures the engine.

| State | Displayed | Other | Buffers apart |
|---|---|---|---|
| `koru_pre_blade_breath`, `_thunder_needle`, `_gigaton_press` | `.740` | `.983` | `.735` |
| `cort_evolved_card_pre_doomsday` | `.820` | `.995` | `.818` |

These four are Done arm passes (`done_arm_pass`), and the scores are the
child's frame when it walked the pose one pass back along the Done table: it
drew the undisplayed buffer, which is that pass. The screen is a pass older
still, on the strike band's case-7 table, and the two buffers stand as far
apart as the engine stood from the screen, which is what a swing of the
framing between two passes looks like. The RAM holds no case-7 endpoint, but
its inputs are there, and the return state's exit pass re-arms nothing, so
the step back is that table's last increment
([the Done arm's pass](battle-camera-ease.md)); walked that way the
four read `.904` / `.996` against the displayed buffer.

Two things are left on the `koru_pre_*` frame, and neither is the camera's
law. The backdrop pair's weight falls through the lag: Lightning Storm's latch
`ctx[+0x243]` is down in the Done band, so the depth-cue pass takes `step << 6`
off the weight each pass (`0x800506C4..0x80050714`), and the screen, two
step-`3` passes back, drew `1280` where the RAM holds `896`. The child seats
the weight the displayed frame drew (`RetailBattle::displayed_backdrop_cue`,
`64` a vsync of the two lagging passes added back), and a sweep of the weight
peaks there (`704` / `896` / `1088` / `1280` / `1472` read `.953` / `.976` /
`.985` / `.991` / `.988`); the three stills read `.991`.

The rest is which root the case-7 walk takes. Of the two increments
`G - 6 * ceil(G / 12)` admits, the walk takes the smaller; on the upper root
for pitch, yaw, depth and focus z the stills read `1.000` (mean error `10.3`
to `4.7`), and the film's held pass (pitch `4058` on the table `{5, 0}`, depth
`5995`) is that root, while its TR x `-113` is the lower one.
`cort_evolved_card_pre_doomsday` reads best on the lower root of every
component (`1.000`, mean error `3.2`, against `.996` / `6.9` on the upper). The
held pass's gap is set by every case-7 pass before it, which the tween table
does not keep; the held pass's walker task does. Chained back from the Done
arm's task, its arcs name the film's pose to the unit on `koru_pre_*` and the
lower roots on `cort_evolved_card_pre_doomsday`, and all four read `1.000`
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)).

A frame near neither buffer is not cleared by this test, and a seat the child
already took back reads closer to the displayed one by construction, so only a
large margin in the other buffer's favour carries weight.

A body can also stand on a clip the RAM no longer names. On
`urudre2_dark_floor` the hooded figure (flat `37`, clip `19`, RAM cursor `96`
at step `8` on a step-`4` frame, seated at the displayed `32`) shows as a
closed dark dome on the screen, while the other buffer, and the state's next
two ordering tables rasterised from RAM dumped at each `DrawOTag`
(`0x80058704`), show it tall with its hood open on a light inner face - the
pose the port draws at cursors `32`, `96` and `128`, the last two matching
those tables. Noa crumples between the screen and the other buffer too. No
cursor of clip `19` gives the screen's dome, so the figure took the clip
inside the display lag; the actor keeps no earlier clip (`+0x5E` is `19`
too), and the residue is the seat, not face culling, link order or shading.
The gate's record (flat `55`) binds both bodies in one pass - `A2 25 13`
(the figure, clip `19`, off clip `20`) and `A2 28 0C` (Noa, clip `12`) -
and parks at PC `2893` on `AD 28 08`, Noa's end latch.

The bind pass draws a bound clip two steps in. The `A2` arm calls the clip
driver itself (`jal 0x800204F8` at `0x801DEAB4`), which rebinds, zeroes the
cursor and steps it once; the bound actor's own tick (`FUN_800204F8` from
`0x8003BDCC`) steps it again, and the pose read (`0x8001BAC0` in
`FUN_8001B964`) comes after both. An exec-breakpoint probe run on from the
state shows it on every bind it meets (`A2 25 14`, `A2 25 15`, `A2 2C 36`,
`A2 23 25`): cursor `0` at the arm, `32` after its call, `64` after the
tick, posed at `64` and linked into that pass's table. The engine's bind
already takes both steps (`World::bind_npc_scene_clip`).

So the RAM's `96` is one pass past the bind, not three. The state is saved
just before the frame-end `DrawOTag` (the probe's first hit after the load
is the `DrawOTag`, and the next table poses the RAM's `96`); the other
buffer holds the bind pass's table and the screen the pass before it, both
bodies still on their previous clips. The gate meets the record's PC on the
bind pass, a pass after the displayed one. Gated on Noa's latch cursor
([a capture parked on an end latch gates on the clip cursor](divergence-arrival.md#a-capture-parked-on-an-end-latch-gates-on-the-clip-cursor)), the
engine meets it a pass after the bind and the frame is taken the lag back,
on the displayed pass: `.999`, the score `LEGAIA_DIAG_CAPTURE_TICK` reads four
ticks before the PC gate's tick.

<a id="a-pcsx-redux-frame-keeps-what-the-console-floors"></a>

## Colour rounding in PCSX-Redux

The console adds a `-4..3` offset to a Gouraud polygon's 8-bit channel and floors
it to 5 bits, losing half a step on the mean. PCSX-Redux's software GPU rounds
the low three bits up against a `0..7` threshold instead, and blends a
Gouraud-textured foreground at full precision before it does
(`src/gpu/soft/soft.cc`: `getTextureTransColShadeXDither`, `applyDither`), so
nothing is lost, and each stacked layer widens the gap. Rasterising the state's
own ordering table under each rule (`ot-raster.py`'s walker, with the rule
swapped) places the capture:

| State | Emulator | Buffer's luma | Console rule | Redux rule |
|---|---|---|---|---|
| `gimard_burning_attack` | PCSX-Redux | `60.9` | `56.0` | `61.2` |
| `battle_noaru_gilium_lv2_strike` | PCSX-Redux | `91.0` | `86.5` | `91.0` |
| `koru_pre_blade_breath` | PCSX-Redux | `33.3` | `31.1` | `33.4` |
| `minigame_muscle_dome_retail_skeleton_hyper_arts` | PCSX-Redux | `47.5` | `43.3` | `46.7` |
| `battle_rugi_rogue_element_change_mid_cast` | PCSX-Redux | `55.3` | `48.1` | `55.5` |
| `battle_tunnelb_nova_scythe_wind_mid_cast` | PCSX-Redux | `32.3` | `29.7` | `32.4` |
| `battle_gimard_tail_fire_a` | Mednafen | `46.4` | `45.1` | `47.9` |
| `battle_melee_hit_spark` | Mednafen | `48.5` | `47.2` | `50.1` |

So the gap is the capture emulator's and the engine sits on the console's side:
Burning Attack's frame at luma `55`, under the tunnel's two stacked layers, is
no missing light. Element Change is the extreme case: up to eight additive ray
fans (draw kind 4, mode `0x201`, colour word `0xC9000000`) stack over the floor,
and the fans' mean colour reads `(165, 94, 39)` in the buffer, `(145, 75, 30)`
under the console rule, `(162, 93, 39)` under the emulator's, and `(150, 77, 32)`
in the engine. Each fan's builder output matches retail's scratch block byte for
byte, and its level, radius, rotation and dispatcher calls (`primcall.csv`) match
the engine's frame for frame, so the film's arm-1 residue is this rule.
Across the field states, retail less engine luma read `-1.6`
on Mednafen and `+1.7` on PCSX-Redux. The Mednafen half was the engine's: its
texture blend took the texel at its display expansion `t5 * 255 / 31` where
the GPU multiplies `t5 * 8` ([shading](../../subsystems/shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)),
and with the blend at the GPU's precision the Mednafen field states read
`-0.5`.

<a id="the-dance-halls-top-band"></a>
The dance hall sits on the same frame driver, so `ot-raster.py` reads its
tables too. On `minigame_dance_retail_go_out` the three score panels read luma
`92.2` in the capture, `92.1` rasterised under the emulator's rule and `87.8`
under the console's, and the engine's panels match the capture to the pixel:
the "top band brighter" reading was this rule, which the child already carries.
Of the still's `2465` pixels off by more than `32`, `1020` sit in the top `60`
rows, none in the panels, all on the stage lamps' beams over the sign, with a
mean luma offset of `0.6`: beam edges, not light. The rest are the dancers'
outlines.

The beams' vertices are retail's on the pass a table keeps. They are the
`POLY_GT4` semi-transparent packets on CLUTs `0x7EC2..0x7EC4` (the hall's clip
`2`), and the state's older table holds them on the clip's frame `18`, a pass
before the RAM's cursor `312`. Seated on that cursor, the engine's beams cover
the table's beams rasterised alone on `7420` of their `7807` pixels in the
stage's middle, with `334` of their own outside them, all on the dither fringe.
The clip does not blend (its record's byte `+1` bit 0 is clear in RAM), so retail
floors the cursor to the frame, as `PropAnim::pose_key` does. The displayed frame
is frame `16`, two passes back, and no table in the state holds it; a run
from `minigame_dance_retail_ready` that keeps every vsync's state holds it on
the vsync before it is drawn, and its raster reads `4.1` against the displayed
buffer. The beams light on every other displayed frame: the hall's cyclers
alternate their palette cells between a lit ramp and `0x8000` black once a
pass, ahead of that pass's beams, so the state's VRAM holds the next table's
palette.

The top band was draw order, not beam edges. Set packet by packet against the
displayed pass's table (the `vsync-81` state of the run, record `1`, read with
`ot-raster.py --list` beside the engine's `LEGAIA_DIAG_DANCE_TRIS` dump), the
engine's beams stand on the table's corners: `79` of its `96` distinct beam
corners exactly, five a pixel off (`y` `+1`, the projection's rounding). The
table links the beams (buckets `456` and `435`) nearer than the stage sign's
letter quads (CLUT `0x7E82`, buckets `444..499`), so the beams draw over the
sign; per-pixel depth cut each beam where the sign stands in front of its far
end, and `462` of the still's `901` pixels off by more than `32` sat in that
band. The hall is drawn by the field path (the decoration pass under game mode
`0x19`, its props through `FUN_80043390`), so PSX mode links its primitives as
the field's (`camera_frame::prim_link_order` takes `SceneMode::Dance`).

Linked by the mean alone, the dancers' drop shadows lost to the floor under
them. On `minigame_dance_retail_dancing`'s table the blob cells (CLUT `0x7F86`)
link at buckets `285..302` and the floor quad under the middle dancer (`0x7E80`)
at `321`, deeper than its corners' mean puts it: the floor's records carry flag
`0x800` (`EnvDraw::far_corner_order`), which links a cell at its farthest
corner (`FUN_80045194`), and the blob's slot (`(sum SZ + 0xA0) >> 4 >> 2`)
reads the engine's own `SZ` to the slot. So a hall record with that flag
draws at its farthest corner, as the field pass does per draw; a prop takes
its own record's flag. One beam on the go-out table's buckets `423..425`
stands in another pose than the port's (whose copy lands off screen), unlit
on this pass, so it costs that still nothing.

<a id="the-dance-halls-record-registers"></a>
The hall's remaining row offsets were its world-space bake. Retail draws each
record through its own GTE registers: a decoration cell's `RT` is the camera
matrix times the record's q3.12 rotation and its `TR` the record's place less
the focus under the eye words (`FUN_801F7088`), a placed object's (the floor
walks' marker tiles and props) its place under the camera's own `TR`
(`FUN_8001ADA4`), each floored by `MulMatrix` and `MVMVA`
([draw_matrix](../../../crates/render-kernels/src/gte/draw_matrix.rs)). Baked
into world coordinates, those floors fold into one `f32` point per corner. Set
corner by corner against `minigame_dance_retail_go_out`'s record `0` (the
pass one behind the displayed one) with the camera on that pass, the
world-space projection put `222` of the hall's on-screen corners a row low
(`y` `+1`) beside `1021` exact; the per-record registers put none there. The
stage screen's top edge was the visible case: one row low, with its Gouraud
ramp a row behind. The native window now draws the hall, the marker tiles and
the props record by record under each record's placement matrix
(`VenuePlace`), from which PSX mode's vertex stage rebuilds the whole
registers (`GteDrawCamera::draw_registers`; a cell carries `DRAW_ORDER_CELL`),
and the clean frame keeps the coplanar lift. The camera itself is the
displayed frame's already: seating the track on the RAM's counters walked
back two passes leaves the still unchanged, one pass or three moves it by
thousands of pixels.

On `minigame_dance_retail_ready` the stage-front strip (CLUT `0x7EC0`, the
near quads at buckets `264..292`) is the visible remainder: the capture draws
the strip's bright edge row at `y` `213` and the engine at `212`. The camera
rises through the count-in, about one row every two passes, so no table the
state or a run from it holds is the displayed pass: a run from the state that
keeps every vsync (`autorun_walk_route.lua`, `LEGAIA_PLAY_ONLY=1`,
`LEGAIA_SHOTS=1..12`) rebuilds the two records with the strip's top corners on
rows `214`, `213`, `213`, `212`, `212`, `211`, pass after pass, and none of
those tables rasterised reproduces the capture's row `213` (each leaves `118`
to `128` of the row's `200` pixels off). The displayed pass is older than the
state's own records, as on the go-out still; the table that settles the row
needs a run that ends on this moment, a vsync at a time up to the save.

`LEGAIA_DIAG_DANCE_TRIS=<path>` writes the kept textured triangles of the
hall, the marker tiles and the props with each corner through its record's
registers, in the corners `ot-raster.py --list` prints for a retail table,
and the bodies' triangles to `<path>.cast`. Its former corners came from the
`f32` world projection on a screen centre of `(160, 120)`, six rows below
retail's `OFY` of `114`
([projection](../../../crates/engine-camera/src/projection.rs)), so they
never paired with a table's.

The play page draws the same records. Its one mesh carries each hall record's
and each marker span's object-local corners (`play_mg_dance_env_local_positions`,
`play_mg_dance_marker_local_positions`), and the frame draws it as one run per
record (`TmdRenderer.singleDraws`) under that record's model matrix
(`play_mg_dance_env_records`, `play_mg_dance_marker_records`): both hosts take
it from `VenueDraw::placement`, so under the GTE draw camera each run asks
`play_gte_draw_matrix` for its own whole registers, a cell's under the eye
words. Each run carries its record's link word under the PSX look
(`TmdRenderer.singlePrimLink`; `2` at the farthest corner), the span cut keeps
its per-frame subsets, the bodies stay one draw in raw world space after the
hall, and the semi-transparent pass keys every primitive at its mean over the
world-space twin (`singleOrderPositions`). `window.__psxDanceBaked = true`
keeps the world-space bake as a probe. The host pair's `dance` scene under
`--mode retail` reads a mean `0.04%` off the window on a real GPU, worst frame
`0.19%` (tick `421`, slivers at the hall's bottom edge). Both hosts draw a record at `VenuePlacement::psx` under PSX mode; its
lifted twin `clean` is the clean frame's.

The image child carries the emulator's rule on a PCSX-Redux state, beside the
texel rule (`PsxTexelRule::PcsxRedux`, `psx_params.w = 2`):

- a Gouraud polygon dithers on the `0..7` table (`psx_dither`);
- a Gouraud semi-transparent textured polygon hands the blend its foreground
  rounded on the same table (`psx_blend_foreground_pcsx`): the emulator adds
  the 8-bit modulate to the 8-bit background and dithers the sum, so each
  stacked layer keeps the half step the console floors. `jagaroom`'s tall
  curtains are additive layers three deep, and Big Wave's water sheet is two
  (`B / 2 + F / 2` and `B + F / 4`); both read `5` to `15` levels darker in
  the engine without this rule;
- a flat-shaded textured polygon is cut to 5 bits with no dither, as that
  emulator's `getTextureTransColShade` draws it. The test is the packet
  colour's screen derivative (zero across a flat polygon), which alone also
  takes a Gouraud polygon whose corners agree for a flat one. So the packet
  kind rides the vertex: a TMD group whose packet shape is Gouraud carries
  `TSB_GOURAUD_BIT` (`legaia_tmd::mesh::prim_tsb_word`), as the draw-time
  Gouraud packets do, and dithers whatever its corners hold. A body drawn
  through handler bank 2 drops the tag again (`battle_body_blend::apply_flat_bank`):
  the near-camera ghost and the after-images, whose leaves write flat
  packets. Most textured
  groups hold one grey on every corner, a battle body's among them: a retail
  ordering table of PROT 0934's creature links nothing but `POLY_GT3`
  packets on its eight CLUTs. Without the tag the frame's `4 x 4` dither
  response on the lone-caster Aluru film stood at `.76`, `.31` and `1.52` of
  the table's on arms 7, 10 and 11 against retail's `.95`, `.50` and `1.69`;
  with it the three read `.94`, `.50` and `1.70`. Over the summon, mid-cast
  and field-route states the PCSX-Redux mean absolute error goes from `8.02`
  to `7.92` with the block score level (`.941`), no state moving by more
  than `.009`; `kor_field_route_walk` reads `12.3` to `12.0`;
- an undithered textured `B - F` subtracts each channel's modulate in place in
  the 15-bit word (`getTextureTransColShadeX`), so the fraction a shifted
  channel keeps rounds the subtrahend up: red takes `(t5 * c) >> 7`, green
  `ceil(((t5 * c) >> 2) / 32)` and blue `ceil(t5 * c / 128)`
  (`psx_blend::pcsx_sub_term`, the text shader's `pcsx_sub_term`). The
  overlay pass applies it to a sprite whose tint is a packet colour byte.
  `minigame_muscle_dome_retail_title`'s course card shows it: its two
  knockout passes (white texel, colour `26` on the row) take `(6, 7, 7)` off
  the wall, and `ot-soft` over the state's table, with the card's colours set
  to the frame's `(20, 51)`, reproduces the capture to the pixel. The still
  reads `1.0`.
- the same routine draws every pixel of a Gouraud polygon once dithering is off,
  not only a sprite's: a battle frame whose draw mode cuts the dither blends its
  drop shadow's green and blue with the same round-up
  (`pcsx_odd_pixel_foreground`, the 3D and overlay passes). Under Love You's
  additive hearts, whose pages persist, the missing step grew to seven across the
  film (`jou_noa_love_you_open`, `.9938` to `.9986` strict).

Over the field states the PCSX-Redux bias moved from `-2.3` to `-0.3` and the
mean absolute error from `5.7` to `4.2`; the block score moves on a few dozen
states, `jagaroom_field_door_hop` `1.000` the largest field gain, none
lower by more than `.004`.

<a id="a-near-camera-ghost-is-checked-against-retails-own-packets"></a>

## Near-camera ghosts

A body the near-camera ghost pass `FUN_8004DC68` flags draws its whole mesh
`B + F/4` through the dispatcher's bank 2
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
Its packets are in the state's ordering tables (tpage `0x75`, ABR `3`, flat
`POLY_FT3` / `POLY_FT4`), so its contribution can be recomputed offline:
rasterise each packet over the state's VRAM texels and CLUT, modulate by the
packet colour, add a quarter. That is the yardstick for the engine's ghost,
measured as its frame less the same frame with the ghost's colours zeroed.

- `nivora_duel_pre_megaton_press` (Che, word `0x87808080`, weight `0xC8`,
  packet colours `89` and `128`): the packets add a mean `(9.3, 6.7, 4.9)`
  over the pixels they cover, the engine `(9.1, 6.7, 4.7)`. The draw inputs
  agree as well - the colour word, the baked vertex colours, the ABE / ABR
  on every TSB, and the texture page and CLUT rows byte for byte. Both
  retail framebuffers (the displayed one at VRAM `y = 244` and the one
  being built at `y = 4`) show a fainter ghost than retail's own packets
  predict, which is open; seated on the captured heading `1933` (the replay
  leaves Che on `2048`) the frame rises by `.006`.
- `theeder_summon_mid_cast`: the yellow blade at the bottom right is the
  third Gilium's leg (word `0x87FF2020`, the Venom tint under the ghost
  mode). Retail draws the same blade in the frame it is building (VRAM
  `y = 4`), and the displayed frame two passes older (`y = 244`) does not
  have it in view yet. A sweep of a leg past the frame edge in two passes
  is the residual, not the ghost's colour.
- `battle_map01_lippian_kiss_of_death_mid_cast`: the near Lippian ghosts whole
  on retail too. A PCSX-Redux film of the state shows the frame one pass newer
  than the displayed one, and that frame is the state's older ordering table
  rasterised (mean error `4.3`): every packet of the body is there, its green
  stem included. The stem is faint on the film where the raster draws it: over
  the stem the film adds `(2, 3.5)` to red / green where the raster adds
  `(4, 8)`, and over the lips `(12, 0)` against `(18, 6)`. That emulator's
  software GPU quarters the 5-bit texel before modulating it on its `B + F/4`
  path (`((t >> 2) * m) >> 7`, `getTextureTransColShade` in `gpu/soft/soft.cc`),
  so a texel channel under `4` adds nothing whatever its colour. The dark stem
  drops out and the red lips keep a trace, which is the open faintness above:
  the ghost's faintness is the blend's arithmetic, not its pose or facing. That
  arithmetic is the emulator's, not the console's: the GPU blends the modulated
  texel, `min(B + (F >> 2), 31)` with `F = (t5 * c8) >> 7` (nocash PSX-SPX, "GPU
  - Texture Color / Blending"; [the 5-bit table](../../subsystems/renderer.md)),
  so the port's game path keeps the console's rule and the PCSX-Redux texel rule
  stays an instrument of the image child alone (`PsxTexelRule::PcsxRedux`,
  already on for a PCSX-Redux state). Most of the still's frame-wide residue was
  the camera instead: arm 0 built its `0xC`-frame shot on the RAM's own pass, at
  step `2`, and the frame on screen stood a pass earlier on the fade's framing
  ([the module shot's walk
  back](battle-drive-capture.md#the-module-shots-walk-back)).

<a id="which-pose-names-a-strike-captures-ghost-bits"></a>

## Ghost bits of a strike capture

The ghost bits are a function of the camera pose, so the image child
re-derives them on retail's pose rather than keeping the ones its own glide
left. With every pose component aligned it reads the ghost pose (one pass
older than the displayed frame, `RetailBattle::displayed_ghost_pose`); in the
capture band it reads that pose whatever the alignment took.

Where the walker tasks name the displayed pose
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)), the ghost pose is their
chain walked one pass further, not the RAM's tween table walked one pass past
the displayed pose: under a follow re-armed every pass that table names a pose
the camera never stood on. `battle_tunnelc_xain_bloody_horns_mid_cast`'s table
walk reads yaw `2578`, where Noa clears the radius and draws solid; the chain
reads `3090`, ten units off the displayed `3100`, where she ghosts as retail
draws her (`exact` `.9991`, the `_2` twin `.9966`).
`battle_jou_party_noa_super_tempest_open` reads `1.000`: the chain's
pass ghosts Vahn, standing beside the camera, where the table walk drew him
solid across the right of the frame.

The strike band `0x1E..=0x20` runs no row arm either, so a partly aligned
strike frame re-derives its bits on the displayed pose
(`LEGAIA_BATTLE_CAM_ALIGN`'s live half) instead of keeping the replay's:
`battle_garmel_party_noa_lizard_tail_mid`'s replay ghosted Vahn, `1624` units
from the test point against a radius of `1228` on retail's pose, where
retail's frame draws him solid.

A party seat's first swing (`ctx[+0x15] == 1`) dates its strike loop on the
accumulator `ctx[+0x87C]`, which climbs `8 * step` a pass from the commit
that opened it. A ghost pose walked back further than that stands on a pass
before case 7 armed, so it holds the displayed pose:
`battle_ropeway_party_noa_sonic_javelin_open` (accumulator `48`) ghosted Vahn
`17` units inside the radius on the further walk, where the displayed pose
clears him by `43` and retail draws him solid.
