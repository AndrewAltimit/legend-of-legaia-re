# Divergence shapes

Part of the [retail comparison corpus](../retail-compare.md): the kinds of low score, what each one indicates, and the details of the framebuffer, colour-rounding, dance-hall and ghost cases.

A low score usually has one of a small number of recognisable forms, called shapes
here. The table lists them with their usual cause. The sections below give the
cases whose explanation does not fit in a row; field and arrival shapes are on
[divergence in the field](divergence-field.md) and
[divergence on arrival](divergence-arrival.md).

| Shape | Indicates |
|---|---|
| engine frame far closer to the state's other framebuffer than to the displayed one (`koru_pre_*`, `cort_evolved_card_pre_doomsday`) | the capture instant: the engine drew retail's next pass and the RAM does not say what the screen's pass was ([below](#the-other-framebuffer)) |
| retail `3` to `6` luma brighter on a PCSX-Redux state, evenly over the frame and with a stronger `4 x 4` pattern (`gimard_burning_attack`) | that emulator's dither on Gouraud polygons, which the image child reproduces. If the difference remains, the child treats a polygon as the wrong kind ([below](#a-pcsx-redux-frame-keeps-what-the-console-floors)) |
| camera exact, frame smeared by stretched texture planes or one flat colour | a mesh retail does not draw there: a sky dome's back faces ([NCLIP](../../subsystems/renderer/culling.md#the-field-pass-culls-back-faces)), a never-spawned actor slot at the origin, a prop at the wrong [render scale](../../subsystems/renderer/vram.md#field-static-object-placement-town01), or a window-owned prop outside the region box |
| engine frame black where retail shows a floor or backdrop, every other channel exact (`noaru_field_card_walk`) | an ambient part with a mesh that is away from its anchor: noaru's ice floor follows the camera focus through move-VM ext `0x24` ([move-vm-overlay-ext](../../subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)) |
| retail frame black beyond a rectangle, the engine's filled | the visible-tile window (op `0x46`); the port draws the whole scene |
| an idle status panel in the engine frame only | the engine places the panel, or suppresses and rearms it, differently from retail. The countdown's phase is aligned |
| effect missing in the engine frame (save-point crystals, spell glows) | an actor or effect the fresh entry does not spawn, or one the port does not draw |
| camera and dialogue off together, `script` detail says the gate was not met | a record the phase gate could not bring the engine to ([mid-script states](mid-script.md)) |
| flags `+sys` bits only the engine has, on a gated state | a placement that the record triggered ran its talk body in the engine ([mid-script states](mid-script.md)) |
| flags `+sys` / `-sys` one bit apart inside `0x19B..0x1AA` | the entry script's one-hot region selector, re-evaluated at the seat ([the region selector band and the entry order](divergence-field.md#the-region-selector-band-and-the-entry-order)) |
| `view_window` at `0` beside that selector pair | the same pass: each branch of the selector applies its own op `0x46` window, and keeping the captured bit also restores the window ([the region selector band and the entry order](divergence-field.md#the-region-selector-band-and-the-entry-order)) |
| a room or selector bit down in the engine only, the system script's PC never moving off its loop head | the system context halted, or a record holding the player from the landing: a pre-fight flag ([pre-fight flags](divergence-field.md#a-pre-fight-flag-runs-the-entrys-post-battle-branch)), or a halt nothing clears |
| `fog_gate` and flag `0x01F` up in the engine only (`rikuroa_post_genesis_tree`) | script progress a card load undoes; the seed lowers what the entry head raised and retail holds down ([flags raised on every load](divergence-field.md#a-flag-the-entry-raises-on-every-load)) |
| retail's camera focus thousands of units off its player (`kor5_post_43a_checkpoint`: player Z `5312`, focus Z `11840`) | a focus that stayed where it was, after a probe poke or while a script has a movement-locked player; the seed uses retail's focus ([focus after a position poke](divergence-arrival.md#a-poked-player-keeps-the-arrival-focus)) |
| a town label over the overworld's `H`, word `2000` and fog gate | a door captured before the town's field init ran; scored as the overworld given by `0x80084540` ([town arrival states](divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)) |
| retail word held by a flag the entry script already consumed (`garmel`'s `0x196`) | script progress: the track was started by a beat that has since cleared its trigger flag, so a card load would not restart it |
| camera depth and position off on an ending vignette (`ending_vignette_rimelm_walkaway`) | the timing of the credits walk against the camera glide; one frame of difference remains ([ending vignettes](divergence-arrival.md#ending-vignettes-are-mid-script)) |
| camera eye X / Y a few units off retail's on a scripted glide that matches on every other axis (`urudre2_dark_floor` `(0, -5)`, `conc3_ceremony_mist_monsters` `(12, -13)`) | the screen shake (`_DAT_8007B630 != 0`): the RAM eye carries that frame's jitter pair (scene control block `*(0x801C6EA4)` `+0x18` / `+0x1C`, two `rand()` draws), and the displayed frame is the pass before, whose pair the RAM no longer holds; a state with the [displayed frame's sidecar](seeding.md#the-displayed-frames-sidecar) is drawn from the displayed pass's eye X / Y (`LEGAIA_SEAT_SHOT_EYE`) |
| camera eye X / Y a few units off retail's on a settled scripted shot, the shake at rest (`conc3_ceremony_noa_box` `(2, -4)`) | the pair live when the shot snapped: the player tick's `FUN_801D9D30` takes it back out of eye X / Y on its next frame, so the shot stands that far off the script's eye for as long as it holds. It is `rand()` history; the image child stands a scripted shot with no glide in flight on the RAM's eye X / Y and pair (`LEGAIA_SEAT_SHAKE`) |
| a translucent near-camera body brighter or wider in the engine frame (`theeder_summon_mid_cast`, `nivora_duel_pre_megaton_press`) | the near-camera ghost (`0x8300_0000`, bank 2, `B + F/4`) a frame or two off the displayed one. The blend is correct ([below](#a-near-camera-ghost-is-checked-against-retails-own-packets)) |

## The other framebuffer

A state contains two finished pictures: the buffer on screen, and the one that the GPU drew
last. `scripts/ci/retail-compare-buffers.py --report DIR` scores a report's
engine frames against both, offline. This separates two causes that look the same in a
single score:

- If the engine frame is close to the undisplayed buffer, it shows retail's next pass
  correctly. Its distance to the displayed buffer then depends only on when the state was
  saved.
- If the engine frame is far from both buffers, the difference is in the engine.

The test has limits. It says nothing about the cause for a frame that is near neither
buffer. Values that the child has already taken back by the lag bring the frame closer to
the displayed buffer, so only a large margin in favour of the other buffer counts.

### Done arm passes

| State | Displayed | Other | Buffers apart |
|---|---|---|---|
| `koru_pre_blade_breath`, `_thunder_needle`, `_gigaton_press` | `.740` | `.983` | `.735` |
| `cort_evolved_card_pre_doomsday` | `.820` | `.995` | `.818` |

These four are Done arm passes (`done_arm_pass`). The scores are for the child's frame with
the pose walked one pass back along the Done table, which is the undisplayed buffer's pass.
The screen is one more pass older, on the strike band's case-7 table. The two buffers are
as far apart as the engine was from the screen, because the framing changes a lot between
the two passes.

The RAM has no case-7 endpoint, but it has that endpoint's inputs, and the exit pass of the
return state does not arm the camera again. The step back is therefore that table's
last increment ([the Done arm's pass](battle-camera-ease.md)). With this walk back the four
score `.904` / `.996` against the displayed buffer. Two further corrections
bring them to `1.000`.

**Backdrop weight.** Lightning Storm's latch `ctx[+0x243]` is clear in the Done band, so
the depth-cue pass takes `step << 6` off the weight each pass
(`0x800506C4..0x80050714`). The screen, two step-`3` passes back, drew `1280`
where the RAM has `896`. The child uses the weight that the displayed frame drew
(`RetailBattle::displayed_backdrop_cue`, `64` a vsync of the two lagging
passes added back). A sweep of the weight on `koru_pre_*` peaks there, and the
three stills read `.991`:

| Weight | `704` | `896` | `1088` | `1280` | `1472` |
|---|---|---|---|---|---|
| Score | `.953` | `.976` | `.985` | `.991` | `.988` |

**Root of the case-7 walk.** The equation `G - 6 * ceil(G / 12)` has two possible
increments, and the walk uses the smaller one. The stills need a mixture:

| State | Best root | Score |
|---|---|---|
| `koru_pre_*` | the upper for pitch, yaw, depth and focus z. The film's held pass (pitch `4058` on the table `{5, 0}`, depth `5995`) is that root, while its TR x `-113` is the lower one | `1.000` (mean error `10.3` to `4.7`) |
| `cort_evolved_card_pre_doomsday` | the lower for every component | `1.000` (mean error `3.2`, against `.996` / `6.9` on the upper) |

The held pass's gap depends on every case-7 pass before it, which the tween table
does not keep. The held pass's walker task does. Followed back from the Done arm's task,
its arcs give exactly the film's pose on `koru_pre_*` and the lower roots
on `cort_evolved_card_pre_doomsday`
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)).

### A clip bound inside the display lag

A body on screen can be playing a clip that is no longer in the RAM. On
`urudre2_dark_floor` the hooded figure (flat `37`, clip `19`, RAM cursor `96` at step `8`
on a step-`4` frame, set to the displayed `32`) appears on screen as a closed dark dome.
The other buffer, and the state's next two ordering tables
rasterised from RAM dumped at each `DrawOTag` (`0x80058704`), show it tall with
its hood open on a light inner face. That is the pose the port draws at cursors
`32`, `96` and `128`, the last two matching those tables. Noa's collapse also starts
between the screen and the other buffer.

No cursor of clip `19` gives the dome on screen, so the figure was switched to that clip
inside the display lag. The actor keeps no earlier clip (`+0x5E` is `19` too). The
remaining difference comes from this and not from face culling, link order or shading. The
gate's record (flat `55`) binds both bodies in one pass, `A2 25 13` (the figure, from clip
`20` to clip `19`) and `A2 28 0C` (Noa, clip `12`), and then waits at PC `2893` on `AD 28
08`, Noa's end latch.

The pass that binds a clip already draws it two steps in. The `A2` arm calls the clip
driver
itself (`jal 0x800204F8` at `0x801DEAB4`), which rebinds, zeroes the cursor and
steps it once. The bound actor's own tick (`FUN_800204F8` from `0x8003BDCC`) steps
it again, and the pose read (`0x8001BAC0` in `FUN_8001B964`) comes after both. An
exec-breakpoint probe, run onward from the state, shows this on every bind it meets (`A2 25
14`, `A2 25 15`, `A2 2C 36`, `A2 23 25`): cursor `0` at the arm, `32` after
its call, `64` after the tick, posed at `64` and linked into that pass's table. The
engine's bind makes both steps too (`World::bind_npc_scene_clip`).

The RAM's `96` is therefore one pass past the bind, not three. The state is saved
just before the frame-end `DrawOTag`: the probe's first hit after the load is the
`DrawOTag`, and the next table has the pose of the RAM's `96`. The other buffer holds the
bind
pass's table, and the screen holds the pass before it, with both bodies still on
their previous clips.

The gate on the record's PC is met on the bind pass, one pass after the displayed one. With
a gate on Noa's latch cursor instead ([captures waiting on an end
latch](divergence-arrival.md#a-capture-parked-on-an-end-latch-gates-on-the-clip-cursor)),
the engine meets it one pass after the bind, and the frame is taken earlier by the lag, on
the displayed pass. It scores `.999`, the same as `LEGAIA_DIAG_CAPTURE_TICK` four
ticks before the PC gate's tick.

<a id="a-pcsx-redux-frame-keeps-what-the-console-floors"></a>

## Colour rounding in PCSX-Redux

A state captured on PCSX-Redux is a few luma levels brighter than the engine over
the whole frame. The difference is the emulator's rounding and not a missing light.

- The console adds a `-4..3` offset to a Gouraud polygon's 8-bit channel and floors it to 5
  bits, which loses half a step on average.
- PCSX-Redux's software GPU rounds the low three bits up against a `0..7` threshold, and
  blends a Gouraud-textured foreground at full precision before that
  (`src/gpu/soft/soft.cc`: `getTextureTransColShadeXDither`, `applyDither`). Nothing is
  lost, so each stacked layer widens the difference.

Rasterising the state's own ordering table under each rule (`ot-raster.py`'s walker,
with the rule swapped) shows which one a capture follows:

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

The engine follows the console's rule. Burning Attack's frame at luma `55`, under
the tunnel's two stacked layers, is an example of the difference.

Element Change shows the largest difference. Up to eight additive ray fans (draw kind 4,
mode `0x201`, colour word `0xC9000000`) overlap on the floor:

| Source | Mean colour of the fans |
|---|---|
| the capture's buffer | `(165, 94, 39)` |
| the console rule | `(145, 75, 30)` |
| the emulator's rule | `(162, 93, 39)` |
| the engine | `(150, 77, 32)` |

Each fan's builder output matches retail's scratch block byte for byte, and its
level, radius, rotation and dispatcher calls (`primcall.csv`) match the engine's
frame for frame, so the difference that remains in arm 1 of the film comes from this rule.

Mednafen follows the console's rule. The field states read retail less engine luma
`-1.6` on Mednafen and `+1.7` on PCSX-Redux while the engine's texture blend took
the texel at its display expansion `t5 * 255 / 31`. The GPU multiplies `t5 * 8`
([shading](../../subsystems/shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)),
and with the blend at the GPU's precision the Mednafen field states read `-0.5`.

### The emulator's rules in the image child

On a PCSX-Redux state the image child draws with the emulator's rules, beside the
texel rule (`PsxTexelRule::PcsxRedux`, `psx_params.w = 2`):

| Primitive | Rule | Port |
|---|---|---|
| Gouraud polygon | dithers on the `0..7` table | `psx_dither` |
| Gouraud semi-transparent textured polygon | the foreground passed to the blend is rounded on the same table | `psx_blend_foreground_pcsx` |
| Flat-shaded textured polygon | cut to 5 bits with no dither, as `getTextureTransColShade` draws it | `TSB_GOURAUD_BIT` tells it from a Gouraud one |
| Undithered textured `B - F` | each channel's modulate is subtracted in place in the 15-bit word (`getTextureTransColShadeX`) | `psx_blend::pcsx_sub_term`, the text shader's `pcsx_sub_term` |
| Any pixel of a Gouraud polygon with dithering off | drawn by the same routine, so it takes the same round-up | `pcsx_odd_pixel_foreground`, the 3D and overlay passes |

**Semi-transparent layers.** The emulator adds the 8-bit modulate to the 8-bit
background and dithers the sum, so each stacked layer keeps the half step that the
console floors. `jagaroom`'s tall curtains are additive layers three deep, and Big
Wave's water sheet is two (`B / 2 + F / 2` and `B + F / 4`); both read `5` to `15`
levels darker in the engine without this rule.

**Flat or Gouraud.** The packet colour's screen derivative is zero across a flat
polygon, but it is also zero across a Gouraud polygon whose corners agree. The packet kind
is therefore stored in the vertex. A TMD group whose packet shape is
Gouraud has `TSB_GOURAUD_BIT` (`legaia_tmd::mesh::prim_tsb_word`), as the draw-time Gouraud
packets do, and is dithered even if its corners have equal colours. A body drawn
through handler bank 2 drops the tag again (`battle_body_blend::apply_flat_bank`):
the near-camera ghost and the after-images, whose leaves write flat packets. Most textured
groups, battle bodies among them, have one grey on every corner. They are still drawn as
Gouraud packets: a retail ordering table of PROT 0934's creature has only `POLY_GT3`
packets on its eight CLUTs. The frame's `4 x 4` dither response on the lone-caster Aluru
film shows
the effect, as a fraction of the table's:

| Arm | Without the tag | With the tag | Retail |
|---|---|---|---|
| 7 | `.76` | `.94` | `.95` |
| 10 | `.31` | `.50` | `.50` |
| 11 | `1.52` | `1.70` | `1.69` |

Over the summon, mid-cast and field-route states the PCSX-Redux mean absolute error
is `7.92` with the tag and `8.02` without, with the block score unchanged (`.941`) and no
state changing by more than `.009`; `kor_field_route_walk` reads `12.0` against
`12.3`.

**Subtractive blends.** A shifted channel keeps its fraction, which rounds the subtrahend
up: red takes `(t5 * c) >> 7`, green `ceil(((t5 * c) >> 2) / 32)` and blue
`ceil(t5 * c / 128)`. The overlay pass applies it to a sprite whose tint is a packet
colour byte. `minigame_muscle_dome_retail_title`'s course card is an example: its two
knockout passes (white texel, colour `26` on the row) take `(6, 7, 7)` off the wall,
and `ot-soft` over the state's table, with the card's colours set to the frame's
`(20, 51)`, reproduces the capture to the pixel. The still reads `1.0`.

**Dithering off.** In a battle frame whose draw mode turns dithering off, the drop shadow's
green and blue are blended with the same round-up. Under Love You's additive hearts, whose
pages stay on screen, the missing step grew to seven during the film
(`jou_noa_love_you_open`, `.9986` strict with the rule and `.9938` without).

Over the field states the rules move the PCSX-Redux bias from `-2.3` to `-0.3` and
the mean absolute error from `5.7` to `4.2`. The block score changes on a few dozen states.
`jagaroom_field_door_hop`, now `1.000`, gains the most among the field states, and none is
lower by more than `.004`.

<a id="the-dance-halls-top-band"></a>

## Dance hall stills

The dance hall is drawn by the field path (the decoration pass under game mode
`0x19`, its props through `FUN_80043390`) and uses the same frame driver, so
`ot-raster.py` reads its tables too. Its stills depend on four things: the colour
rule above, the link order of the beams and the floor, the registers each record is
drawn with, and the frame on screen.

**Colour.** On `minigame_dance_retail_go_out` the three score panels read luma `92.2`
in the capture, `92.1` rasterised under the emulator's rule and `87.8` under the
console's. The engine's panels match the capture to the pixel.

### Lamp beams

The stage lamps' beams are the `POLY_GT4` semi-transparent packets on CLUTs
`0x7EC2..0x7EC4` (the hall's clip `2`). They have to be linked nearer than the stage sign.
On the displayed pass's table the beams are in buckets `456` and `435`, and the
sign's letter quads (CLUT `0x7E82`) in buckets `444..499`, so the beams draw over the
sign. With per-pixel depth, each beam is cut off where the sign is in front of its far end.
PSX mode therefore links the hall's primitives like the field's
(`camera_frame::prim_link_order` takes `SceneMode::Dance`).

| Measurement on `minigame_dance_retail_go_out` | Value |
|---|---|
| Pixels off by more than `32`, drawn by depth | `2465`, of which `1020` in the top `60` rows, all on the beams over the sign, with a mean luma offset of `0.6`. The rest are the dancers' outlines |
| The same on a later reading, still by depth | `901`, of which `462` in the band where the sign cuts the beams |
| Beam corners that match the displayed pass's table | `79` of `96` distinct corners exactly, five a pixel off (`y` `+1`, the projection's rounding) |

The displayed pass's table is the `vsync-81` state of a run from
`minigame_dance_retail_ready`, record `1`, read with `ot-raster.py --list` beside the
engine's `LEGAIA_DIAG_DANCE_TRIS` dump.

The beams' vertices match retail's on the passes for which a table exists. The state's
older
table has them on the clip's frame `18`, a pass before the RAM's cursor `312`.
Set to that cursor, the engine's beams cover the table's beams rasterised alone on
`7420` of their `7807` pixels in the stage's middle, with `334` of their own outside
them, all on the dither fringe. The clip does not blend (its record's byte `+1` bit 0
is clear in RAM), so retail floors the cursor to the frame, as `PropAnim::pose_key`
does.

The displayed frame is frame `16`, two passes back, and no table in the state has it. A run
from `minigame_dance_retail_ready` that saves the state on every vsync has it on the vsync
before it is drawn, and its raster differs from the displayed buffer by `4.1`. The beams
light on every other displayed frame: the hall's cyclers alternate
their palette cells between a lit ramp and `0x8000` black once a pass, before that pass's
beams, so the state's VRAM has the next table's palette.

One beam on the go-out table's buckets `423..425` has another pose than the port's, whose
copy is off screen. It is unlit on this pass, so it does not affect
the still.

### Drop shadows on the floor

A floor record is linked at the depth of its farthest corner and not at its mean depth.
With the mean, the floor hides the dancers' drop shadows. On
`minigame_dance_retail_dancing`'s table the shadow cells (CLUT `0x7F86`) link at
buckets `285..302` and the floor quad under the middle dancer (`0x7E80`) at `321`,
deeper than its corners' mean puts it. The floor's records have flag `0x800`
(`EnvDraw::far_corner_order`), which links a cell at its farthest corner
(`FUN_80045194`). The shadow's slot (`(sum SZ + 0xA0) >> 4 >> 2`), computed from the
engine's own `SZ`, matches retail's exactly. A hall record with that flag is therefore
drawn at its farthest corner, as the field pass does per draw, and a prop uses its own
record's flag. With this
order every retail dance still scores `1.000` within tolerance except
`minigame_dance_retail_dancing` (`.989`).

<a id="the-dance-halls-record-registers"></a>

### GTE registers per record

Retail draws each record of the hall through its own GTE registers. A decoration
cell's `RT` is the camera matrix times the record's q3.12 rotation, and its `TR` is
the record's place less the focus under the eye words (`FUN_801F7088`). A placed
object's `TR` (the floor walks' marker tiles and props) is its place under the
camera's own `TR` (`FUN_8001ADA4`). `MulMatrix` and `MVMVA` floor each of them
([draw_matrix](../../../crates/render-kernels/src/gte/draw_matrix.rs)).

If the hall is converted to world coordinates in advance, these rounding steps are replaced
by one `f32` point per corner, and some rows are one pixel low. Compared corner by corner
with
`minigame_dance_retail_go_out`'s record `0` (the pass one behind the displayed one),
with the camera on that pass, the world-space projection puts `222` of the hall's on-screen
corners one row low (`y` `+1`), and `1021` are exact. With the per-record registers none
are low. The visible case is the stage screen's top edge, one row low with its
Gouraud ramp a row behind.

Both versions of the port draw the hall, the marker tiles and the props record by record:

| Host | How |
|---|---|
| Native window | Each record is drawn under its placement matrix (`VenuePlace`), from which PSX mode's vertex stage rebuilds the whole registers (`GteDrawCamera::draw_registers`; a cell has `DRAW_ORDER_CELL`). The clean frame keeps the coplanar lift |
| Play page | One mesh contains each hall record's and each marker span's object-local corners (`play_mg_dance_env_local_positions`, `play_mg_dance_marker_local_positions`), drawn as one run per record (`TmdRenderer.singleDraws`) under that record's model matrix (`play_mg_dance_env_records`, `play_mg_dance_marker_records`) |

Both take the matrix from `VenueDraw::placement` and draw a record at `VenuePlacement::psx`
under PSX mode; the clean frame uses the lifted version, `clean`.
On the page, under the GTE draw camera, each run gets its own whole registers from
`play_gte_draw_matrix`, for a cell under the eye words. Each run has its record's link
word under the PSX look (`TmdRenderer.singlePrimLink`; `2` at the farthest corner),
and the span cut keeps its per-frame subsets. The bodies are still one draw in raw world
space after the hall, and the semi-transparent pass sorts every primitive by its mean depth
in the world-space copy of the positions (`singleOrderPositions`).

`window.__psxDanceBaked = true` keeps the world-space positions, for testing. In the
comparison of the page with the window, the `dance` scene under `--mode retail` differs by
a mean `0.04%` on a real GPU,
worst frame `0.19%` (tick `421`, slivers at the hall's bottom edge).

`LEGAIA_DIAG_DANCE_TRIS=<path>` writes the kept textured triangles of the hall, the
marker tiles and the props with each corner through its record's registers, which are
the corners `ot-raster.py --list` prints for a retail table, and the bodies' triangles
to `<path>.cast`. The projection uses retail's `OFY` of `114`
([projection](../../../crates/engine-camera/src/projection.rs)); a screen centre of `(160,
120)` is six rows off, and its corners cannot be matched with a table's.

### Camera and the remaining row

The camera is already the displayed frame's. If the camera track is set to the RAM's
counters walked back two passes, the still does not change. With one pass or three,
thousands of pixels change.

On `minigame_dance_retail_ready` one difference is left, the stage-front strip (CLUT
`0x7EC0`, the near quads at buckets `264..292`): the capture draws the strip's bright
edge row at `y` `213` and the engine at `212`. The camera rises through the count-in
by about one row every two passes, so no table in the state, or in a run from it, is the
displayed pass. A run from the state that keeps every vsync
(`autorun_walk_route.lua`, `LEGAIA_PLAY_ONLY=1`, `LEGAIA_SHOTS=1..12`) rebuilds the two
records with the strip's top corners on rows `214`, `213`, `213`, `212`, `212`, `211`,
pass after pass. None of those tables reproduces the capture's row `213` when rasterised
(each leaves `118` to `128` of the row's `200` pixels off). The displayed pass is older
than the state's own records, as on the go-out still. To explain the row, a run is needed
that ends at this moment and keeps each vsync up to the save.

<a id="a-near-camera-ghost-is-checked-against-retails-own-packets"></a>

## Near-camera ghosts

If the near-camera ghost pass `FUN_8004DC68` flags a body, its whole mesh is drawn as `B +
F/4` through the dispatcher's bank 2
([battle-actor-rendering](../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
Its packets are in the state's ordering tables (tpage `0x75`, ABR `3`, flat
`POLY_FT3` / `POLY_FT4`), so its contribution can be recomputed offline:
rasterise each packet over the state's VRAM texels and CLUT, modulate by the
packet colour, add a quarter. The engine's ghost is compared with that sum,
measured as its frame less the same frame with the ghost's colours zeroed.

- `nivora_duel_pre_megaton_press` (Che, word `0x87808080`, weight `0xC8`,
  packet colours `89` and `128`): the packets add a mean `(9.3, 6.7, 4.9)`
  over the pixels they cover, the engine `(9.1, 6.7, 4.7)`. The draw inputs
  agree as well - the colour word, the baked vertex colours, the ABE / ABR
  on every TSB, and the texture page and CLUT rows byte for byte. Both
  retail framebuffers (the displayed one at VRAM `y = 244` and the one
  being built at `y = 4`) show a fainter ghost than retail's own packets
  predict (the Lippian case below gives the cause). With the captured heading `1933` (the
  replay leaves Che on `2048`) the score rises by `.006`.
- `theeder_summon_mid_cast`: the yellow blade at the bottom right is the
  third Gilium's leg (word `0x87FF2020`, the Venom tint under the ghost
  mode). Retail draws the same blade in the frame it is building (VRAM
  `y = 4`), and the displayed frame two passes older (`y = 244`) does not
  have it in view yet. The remaining difference is the leg moving past the frame edge
  within two passes and not the ghost's colour.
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
  drops out and the red lips keep a trace. This also explains the faint ghost on
  `nivora_duel_pre_megaton_press` above: the cause is the blend's arithmetic and
  not the pose or facing. Only the emulator calculates this way. The console's GPU blends
  the modulated
  texel, `min(B + (F >> 2), 31)` with `F = (t5 * c8) >> 7` (nocash PSX-SPX, "GPU
  - Texture Color / Blending"; [the 5-bit table](../../subsystems/renderer.md)),
  so the port's game path keeps the console's rule, and only the image child uses
  the PCSX-Redux texel rule (`PsxTexelRule::PcsxRedux`,
  already on for a PCSX-Redux state). Most of the difference over the rest of the frame
  comes from the camera: arm 0 built its `0xC`-frame shot on the RAM's own pass, at step
  `2`, and the frame on screen was a pass earlier, on the fade's framing
  ([the module shot's walk
  back](battle-drive-capture.md#the-module-shots-walk-back)).

<a id="which-pose-names-a-strike-captures-ghost-bits"></a>

## Ghost bits of a strike capture

The ghost bits are a function of the camera pose, so the image child
derives them again on retail's pose instead of keeping the ones its own glide
left. With every pose component aligned it reads the ghost pose (one pass
older than the displayed frame, `RetailBattle::displayed_ghost_pose`); in the
capture band it reads that pose whatever the alignment took.

Where the walker tasks give the displayed pose
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)), the ghost pose is their
chain walked one pass further, not the RAM's tween table walked one pass past
the displayed pose: under a follow re-armed every pass that table gives a pose
the camera never stood on. `battle_tunnelc_xain_bloody_horns_mid_cast`'s table
walk reads yaw `2578`, where Noa clears the radius and draws solid; the chain
reads `3090`, ten units off the displayed `3100`, where she ghosts as retail
draws her (`exact` `.9991`, the `_2` twin `.9966`).
`battle_jou_party_noa_super_tempest_open` scores `1.000`: the chain's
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
