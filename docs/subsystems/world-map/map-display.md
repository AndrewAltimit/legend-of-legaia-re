# World map: map display and top-view camera

Part of [the world map subsystem](../world-map.md): the top-down map the player opens with L1, its
labels and pointer, and the separate debug top view inside the walk overlay.

The game has two overhead views. The [map display](#the-map-display---prot-0981) is the one
players see, a module of its own (PROT 0981). The top-view camera is a developer tool in the field
overlay (PROT 0897), behind a debug flag that retail leaves clear.

<a id="fun_801e76d4---top-view-debug-controller-9320-bytes"></a>

## Debug top-view camera `FUN_801E76D4`

`FUN_801E76D4` (9320 bytes, entry `(ctx_ptr)`) is a debug controller. It flips a flag inside the
walk overlay, and it is neither the overworld's per-frame update nor part of the L1 map display.
It handles:

1. **Top-view toggle.** Fires when `_DAT_8007B98C != 0` (debug flag) and
   `_DAT_8007B850 == 0x4A` (pad mask) and `_DAT_8007B874 == 0x40` (held mask).
   On trigger: `DAT_801F2B94 ^= 1`, the actor camera position is captured into
   `_DAT_801F35A8/AA/AC`, `ctx[+0x54]` and `ctx[+0x50]` are cleared, and
   `FUN_80035C10` is called.
2. **Top-view camera controls** (while `DAT_801F2B94 != 0`):
   - `_DAT_8007B850 & 0x1000` / `0x4000` (Up / Down): `_DAT_80089120 -= 8` / `+= 8` (**Z** scroll)
   - `_DAT_8007B850 & 0x2000` / `0x8000` (Right / Left): `_DAT_80089118 -= 8` / `+= 8` (**X** scroll)
   - `_DAT_8007B850 & 0x20` / `0x80`: `_DAT_8007B794 += 0x14` / `-= 0x14` (azimuth)
   - `_DAT_8007B850 & 8` / `2`: `_DAT_8007B6F4 -= 4` / `+= 4` (zoom / height)
   - `DAT_801F2B95 & 1` enables the [screen-dim pass](#fun_801e75dc---top-view-screen-dim-pass-248-bytes); `& 2` is a second flag.

The toggle compares both pad words for **equality** (`li v0,0x4a; bne` at
`0x801E7710`, `li v0,0x40; bne` at `0x801E7724`), so any extra held button
cancels it. The masks are packed pad bits: `0x4A` = Cross | R1 | R2, `0x40` =
Cross.

<a id="there-is-no-normal-walk-path-here"></a>

Retail never runs its body. With `DAT_801F2B94 == 0` the test at `0x801E779C` jumps to
`0x801E9B14`, the function's own epilogue, so the routine does nothing. The toggle needs the debug
flag retail leaves clear, so that is the only path retail takes:

```text
801e7794  lbu   v0,0x2b94(v0)     ; DAT_801F2B94 (top-view flag)
801e779c  beq   v0,zero,0x801e9b14
...
801e9b14  lw    ra,0x44(sp)       ; <- the epilogue
801e9b34  jr    ra
```

Port: `WorldMapController` (`crates/engine-field`) carries the toggle, scroll,
azimuth and zoom, gated on its `debug_enabled` flag.

<a id="fun_801e75dc---top-view-screen-dim-pass-248-bytes"></a>

### Screen dim `FUN_801E75DC`

While the debug view is open this pass darkens the screen by half behind its panels.
`FUN_801E75DC` (248 bytes) takes no arguments and reads no state. It posts three primitives into
the OT at `*(0x1F800314 + 0xE0) + 8`, allocated off the scratchpad prim-pool cursor at
`0x1F800314 + 0x8C`:

| # | Packet | Bytes | Construction |
|---|---|---|---|
| 0 | `DR_MODE` | 12 | `SetDrawMode(p, dfe=0, dtd=0, tpage=0x1E, tw=NULL)` via `FUN_80059010` |
| 1 | `POLY_F4` | 24 | tag `0x05000000`, GP0 word `0x2A808080` whose three colour bytes are then zeroed |
| 2 | `DR_MODE` | 12 | `SetDrawMode(p, dfe=0, dtd=1, tpage=0x1E, tw=NULL)` |

GP0 `0x2A` is a flat, untextured, semi-transparent quad; three `sb zero, 4/5/6` stores at
`0x801E7674` make it black. `tpage = 0x1E` selects blend mode `ABR = 0` (`0.5*back + 0.5*front`),
a **50% screen darken**. The quad's vertices are literals at `0x801E764C..0x801E7670`: `(0, -4)`,
`(320, -4)`, `(0, 224)`, `(320, 224)`.

The table is **posting** order (`jal 0x8003D2C4` at `0x801E7620`,
`0x801E7684`, `0x801E76B8`). `AddPrim` (`FUN_8003D2C4`) inserts at the head of
the OT entry, so the GPU runs them in reverse: the `dtd = 1` `DR_MODE`, the
quad, then the `dtd = 0` one. The quad is drawn with dither on, and dither is
left off behind it.

The bytes are at PROT 0897 file offset `0x18DC4`. The single call site is the
branch pair at `0x801E7794..0x801E77B8` inside `FUN_801E76D4` (top view on
**and** `DAT_801F2B95 & 1`), so retail reaches it only behind the debug flag.

Port: `legaia_engine_field::world_map_dim::emit_screen_dim`, gated by
`WorldMapController::run_screen_dim` and called once per frame from the
world-map tick.

<a id="the-map-display---prot-0981"></a>

## Map display

The map display is the top-down view the player opens with L1. While it is up the rest of the
overworld stops: the display takes the pad, and the player, the field VM and the encounter roll
all stand still. `FUN_801CE850` is called once a frame by the mode-13 handler `FUN_80025F2C`,
between the frame prologue `FUN_8001698C` and the render tick `FUN_80016444(0)`; the walk frame
`FUN_801D1344` does not run. It is a state machine on the mode word `0x801CF76C`:

| Mode | Arm | What the frame does |
|---|---|---|
| `0` | `0x801CE8B0` | Seeds the fade timer `0x801CF778` with `4`. |
| `1` | `0x801CE8D8` | Stages the survey camera, flattens the curvature table (`FUN_800271A8(0, 0)`), clamps the camera, spawns the player's map pointer. |
| `2` | `0x801CE9C4` | Counts the timer down; below zero it places the camera over the player and enters mode `0x32`. |
| `0x32` | (past the table) | Interactive. No arm runs; the tail does everything. |
| `3` | `0x801CEA74` | Counts the timer up; at `5` it restores the walk camera, the tile window and the curvature table. |
| `4` | `0x801CEB98` | Kills the pointer and spawns the walk frame's fade-in, `FUN_801D58F0(2, 0xFFFFFF, 0, 0, 8, 0)`. |
| `5` | `0x801CEBE8` | Stores game mode `0xC`, clears the entry ramp `_DAT_8007BAF4` and the player's movement lock; the mode-12 handler puts the field overlay's head back. |

### Fade

After the arm, every frame but mode `0`'s draws `FUN_80024EE4(0, 2, grey * 0x010101)` with
`grey = min(timer << 6, 0xFF)` (`0x801CEC4C..0x801CEC90`), a subtractive wash that is black while
the timer is `4` or more. Opening therefore stays black for two frames and clears in three steps,
and leaving darkens in the same steps.

### Frame rate

The survey view draws the whole kingdom, and the drawing time sets the length of a
frame. The measured frame time is at its `0x2BC` cap, so every frame but the first reads
a frame step of `4`, but the frame itself lasts longer than four vsyncs. In walk films
of the three overworlds the pacer's ring cursor `0x8007B758` keeps one value for:

| Kingdom | Opening frames | Interactive frames |
|---|---|---|
| `map01` | 5 vsyncs | 6 |
| `map02` | 5 | 5 |
| `map03` | 6 | 6 |

Two opening frames differ on all three. The mode-`0` frame lasts two to four vsyncs and still reads
the load's step of `3`. The mode-`1` frame, which rebuilds the curvature table and spawns the
pointer, lasts one vsync more than its neighbours. The port takes the lengths from
`map_display_frame_vsyncs` and the steps from `map_display_frame_step`, both in
`engine-core::world::config`. No film records the closing frames; the port gives them the opening's
length.

The pan moves one tile a frame and the timer `0x801CF778` steps once a frame, so both
are slower on the kingdoms with longer frames. The pad is read once a frame, from the
word latched as the previous frame's body ended, so a press shorter than a frame can
fall between two reads and do nothing. Before the first frame, game mode `0x0C` loads
PROT 0981 while the screen is still black from the ramp. The port waits `25` vsyncs. The
films show `25` on `map01` and about `18` on `map02` and `map03`; the time depends on
the position of the drive's head.

### What moves under the display

The mode handler `FUN_80025F2C` calls the render tick `FUN_80016444` with `a0 = 0`,
which branches past every actor-list walk (`beq s0,zero` at `0x8001657C`). The actors,
the ambient parts and their scripts do not advance while the display is open, and are
drawn where they were when it opened: `map01`'s mist sheets keep their pose, and the
scripted emitters draw no `rand()`.

The palette walkers step in the draw walk ([CLUT walk](ground-texturing.md#port-of-the-clut-walk)),
so the sea keeps moving, one step a display frame. The pointer turns because the display's own tick
calls its handler.

The port skips the lists with `World::field_lists_walk` and the same test in
`World::tick`.

### Smooth display

The port's default display is smooth (`WorldToggles::smooth_map_display`, an enhancement;
`pin_retail` and `--retail` turn it off). It keeps retail's clock for the opening and closing
modes, the fade timer and the pointer's handler, so the open and the exit take retail's vsyncs,
and runs the interactive mode every vsync between those frames:

- The pad is read every vsync. The held d-pad pans a tile per frame length `n` in slices of
  `0x80 * (k + 1) / n - 0x80 * k / n` (`25, 26, 25, 26, 26` for five vsyncs) and finishes a started tile after the
  d-pad is released, so the camera rests on whole tiles as retail's does
  (`MapDisplay::pan_smooth`).
- The fade steps between one frame's level and the next a vsync at a time
  (`MapDisplay::fade_grey_between`).
- An exit press restarts the frame clock, so the fade-out runs its five frames from the press.

With the toggle off the display matches retail bit for bit. The retail comparison, the
films and the scripted full-game playthrough all run with it off.

### Camera

Mode `1` sets a fixed survey camera (`0x801CE8EC..0x801CE950`): `TR = (0, 0, 0x9470)` at
`0x800840B8`, rotation trio `0x8007B790 = (0x300, 0, 0)`, projection `0x8007B6F4 = 0x170`, camera
height `0x8008911C = 0`, and the visible tile window
`0x1F8003E8..EB = (-0x1C, -0x1A, 0x1C, 0x1A)`. The translation `_DAT_80089118` / `_DAT_80089120`
is the negated world point the survey looks at, in whole tiles, bounded by `FUN_801CF678`.

### Controls

In mode `0x32` the pad does the following (packed bits, held word `_DAT_8007B850`, edge word
`_DAT_8007B874`):

| Bits | Effect |
|---|---|
| edge `0x21` (L2, Circle) | Leave: cue `0x37`, mode `3`. Tested before everything else. |
| held `0x8000` / `0x2000` / `0x1000` / `0x4000` (d-pad) | Pan the camera one tile (`0x80`) a frame. |
| edge `0x80` (Square) | Step the place cursor `0x801CF77C` back one record of this kingdom; cue `0x20`. |
| edge `0x20` (Circle) | Step it forward. Unreachable: the leave test consumes the same bit first. |
| edge `0x110` (Triangle, Select) | Cycle the overlay mode `0x801CF73C` through `0` / `1` / `2`; cue `0x20`. |

The three cues are bare stores into SFX ring slot 0 (`sh id, 0x8007B6D8`).

The place cursor is `-1` for the player or a record index. A step clears the state `0x801CF784`;
the next frame picks the target (the record's cell, or the player's tile) and copies it into the
camera. The one-tile-a-frame ease that follows the copy (`0x801CEEF8..0x801CEF64`) never has a
distance to close, so the camera snaps. The stepper does not read the discovery flag, so the
cursor visits a place whose label is still hidden.

### Mini-map panel

Overlay mode `0` draws the mini-map and compass (`0x801CF020..0x801CF344`), every piece linked at
ordering-table bucket 1:

| Piece | Call | Source |
|---|---|---|
| Player dot | `FUN_8001CD68(tx*2/3 + 0xB, (0x80 - tz)*2/3 + 0x81, 3, 3, ...)` | texpage `0xD`, `(0, 0x10)`, CLUT `0x77C0`, semi-transparent |
| View box | `FUN_8001CD68(max(cx*2/3 - 0xF, 3), max(cz*2/3 + 0xC3, 0x7B), 0x30, 0x30, ...)` | texpage `0xD`, `(0x10, 0)`, CLUT `0x77C0` |
| Mini-map | `FUN_8001CD68(4, 0x7C, 0x60, 0x60, ...)` | texpage `0x2D` (additive), `(0x80, 0)`, CLUT `0x77D0` |
| Backing | `POLY_F4` `0x2A505050`, `(3, 0x7B)..(0x65, 0xDD)`, under `SetDrawMode(tpage = 0x4C)` | subtractive grey |
| Compass | `E` `(0x120, 0x68)`, `W` `(0x10, 0x68)`, `N` `(0x98, 0xA)`, `S` `(0x98, 0xCA)` through `FUN_80036888`, each on a `0x10 x 0x10` plate two pixels up and left | plate: texpage `0xD`, `(0, 0x28)` |

`tx` / `tz` are the player's tile, `cx` the camera's focus tile and `cz` the stored (negative)
camera Z in tiles. The textures are the kingdom scene pack's own and are resident for the whole
overworld: a walk-frame save state already holds the kingdom's 96 x 96 mini-map at VRAM
`(864, 0)`.

<a id="the-place-label-pass"></a>

### Place labels

Overlay modes `0` and `1` label every discovered place of the kingdom (`0x801CF368..0x801CF438`).
The loop walks the **world-map location table**, the trailing data of the kingdom scene MAN,
reached through the pointer `DAT_80073EE0` the MAN walker installs. Byte layout and the other two
carriers a place name has are on [`place-names.md`](../../formats/place-names.md). Per record:

| Step | Call | Note |
|---|---|---|
| Kingdom filter | `record.region == uRam8007b970` | all three kingdom MANs carry the *whole* 29-record table; `region` selects the visible subset |
| Discovery gate | `FUN_8003CE64(record.discovery_flag)` | `_DAT_8007B868` (dev: show all) bypasses it |
| Place | `FUN_8003D368((x << 7, -0x200, y << 7))` | the record's map cell, 512 units above the plane, through `RTPS` |
| Name | `FUN_80036888(&record.name, 0, 0, sx, sy - 1)` | the shared glyph renderer |
| Box | `FUN_80034B6C(0)`, `FUN_8002C69C(sx, sy, FUN_80035F04(&name), 8)` | window style `0`, as wide as the name |

Each name is in the opaque blue marble frame with the gold border that the battle message banner
and the `4C E1` balloon also use. Window style `0` is descriptor `0x800732A4[0]`, byte for byte
record `0x44`: class `0`, tile-set `0`, palette `2`, fill texel `(128, 0)`. The dialog reading
box's translucent gradient is another record (`0x61`, class `6`).

A marker's label, position and visibility are one record. Renaming a place is
a same-size overwrite of its 24-byte name field, which the
[randomizer](../../tooling/randomizer/navigation.md#location-names) does in all three
kingdom MANs at once. See
`ghidra/scripts/funcs/overlay_monster_test_0981_801ce850.txt`.

### Port

- **State machine.** The stepper, the clamp and the panel geometry are
  `legaia_engine_field::map_display`. `World::pace_map_display` runs it on its own frame
  clock: one frame every `map_display_frame_vsyncs` vsyncs, with the edge word taken
  against the last frame's pad. The smooth default adds the interactive mode's per-vsync
  steps between frames. The retail-faithful mode (`WorldToggles::skip_load_holds` off)
  first keeps the screen black for `MAP_DISPLAY_LOAD_VSYNCS` while the load would run.
- **Entry.** `World::tick_world_map` opens the display when the ramp completes, and
  while it is open `World::tick` runs `tick_map_display` in place of all the overworld
  ticks.
- **Actors.** The entry ramp's word stays at `0xFF` under the display, and the actor
  cull `FUN_801D79E8` passes every actor while it is set. The draw walk's near reject
  reads the survey camera (`World::draw_walk_camera`). If it read the walk camera behind
  the display, Zora's Floating Castle would be too near the eye and would be missing
  from the map.
- **Camera.** It is a `FieldCameraFrame::WorldMapDisplay` (`camera_view::map_display_frame`): the
  walk frame's composition under the survey pose, with the curvature bend off. Both curvature
  rebuilds run under the frame's `OFY = 114`, so from mode `1` on the overworld draws six rows
  higher, through the display and on the walk frame after it until the next scene load
  (`World::overworld_curve_bias`;
  [renderer](../renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8)).
- **Labels and panel.** The scene load installs the table (`World::install_world_map_locations`).
  `engine-screens::world_map_labels` gates and projects the labels and builds the panel's
  primitives, compass letters included, for the shared screen-primitive list
  (`engine-screens::screen_layers`). The names and their boxes are `engine-ui::map_label_*`, which
  each host calls from its text and chrome passes. The panel draws over the labels: retail links
  both at bucket 1, the panel first (`0x801CF020..0x801CF344`, the labels from `0x801CF368`), and
  the packet linked last draws first.

Disc pin: `crates/engine-screens/tests/map_display_disc.rs`. The retail visible tile window is not
applied, so the port draws the whole kingdom.

<a id="the-players-map-pointer"></a>

### Player pointer

The player's position is marked by a small turning mesh, the last TMD of the kingdom bundle's pack.
It is a 14-vertex, all-untextured mesh that the three kingdom bundles carry byte for byte.

Mode `1` spawns it through `FUN_80021B04(player + 0x14, player + 0x24, 0x801CF6E8, 0x1000)`
(`0x801CE968..0x801CE9B4`): the leader's position and render banks, the spawn record in the module
image, unit scale. Before the call it overwrites the record's `model_sel` with
`0x8007BB38 - 0x8007BA6C` (`0x801CE978..0x801CE990`, also the value of its `pointer %d` debug
print): the global TMD id the scene load issued last, less the base the spawner adds back. In
every library kingdom state `0x8007BA6C` is `0`, `0x8007BB38` is `44` on `map01` and `60` on
`map03`, and `DAT_8007C018[0x8007BB38]` is that mesh.

The record's program:

| Words | Op | Effect |
|---|---|---|
| `000C FF89 0000 0000 0000 0001` | `0x0C` | colour word `0xC9000000`, level `1`: ABE, ABR `1` (which no untextured packet takes, [below](#the-pointers-ink)), double-sided |
| `0004 0000 0020 0000` | `0x04` | `+0x82 = 0x100`: a steady turn |
| `0018 4000` / `0009 000F` / `0019` | loop | wait `15`, forever |

Mode `0x0D` walks no actor list, so the display's tick calls the pointer's handler itself every
frame (`lw a0,-0x878(v0)` / `jalr` at `0x801CEC2C..0x801CEC44`), and mode `4` raises its halt bit
(`ori v0,v0,0x8` at `0x801CEBB8`).

In the port the scene host reads the record off PROT 0981 on a kingdom map
(`map_display::pointer_record`, `World::install_map_pointer_source`).
`World::tick_map_display` spawns it when `MapDisplay::pointer_alive` rises, ticks it
after the display's own tick, and drops it at mode `4`. The port stores the leader's
heading half a turn away from retail's `+0x26`, so the spawn subtracts that half turn.
The pointer draws as a field part (`World::map_pointer_part_draws`, chained into
`active_field_fx_part_draws`), which both play hosts draw on the overworld too: case 5
of the render dispatcher (`0x8001B1A8` in `FUN_8001ADA4`) reads no overworld bit. Its
mesh is all `F*` / `G*` packets, so it draws through the field part pass's colour half.
Disc tests: `engine-scene-host/tests/map_display_pointer_disc.rs` and the page's
`web-play/tests/map_display_pointer_page.rs`.

<a id="the-pointers-ink"></a>

### Pointer blending

The pointer mostly averages with the ground, although its script asks for additive blending (ABR
`1`). The dispatcher stages the word's two blend fields apart (`0x80043504..0x8004351C`): ABR
`<< 21` into `0x1F800030`, ABE `<< 25` into `0x1F800034`. The untextured leaves read only the ABE
word and OR it into the packet's code byte (`lw v0,-0x2e0(t2)` / `or t8,t8,v0` at `0x800449B8` in
the kind-12 leaf, `0x80044B94` in kind 13); only the textured leaves read the ABR word, into their
page halfword. An `F*` / `G*` packet has no page, so it blends on the draw mode the chain last
set.

The pointer's sixteen facets are `0x22` / `0x2A` packets (flat, semi) spread over about seventy
entries of the table, and the map's own packets lie between them. Most follow a tree or a ground
cell, whose pages carry ABR `0`, and average. The others take the mode of the packet they follow:

| Kingdom | Packet ahead of the facet | Page | Facet |
|---|---|---|---|
| Drake | a cloud sheet | `0x26` | added |
| Sebucus | a light fan | `0x3F` | added |
| Karisto | a sea shadow | `0x59`, `0x5F` | subtracted |

Drawing recorded tables of the three displays with the emulator's rasteriser gives the recorded
frames exactly (`scripts/pcsx-redux/ot-soft`).

In PSX mode the port walks the same packets (`draw_mode_walk::map_display`): the effect nodes, the
landmarks, the decorations and the ground cells of the display's tile window, each at the entry its
leaf links it on. Each facet takes the mode of the packet drawn before it, and both hosts put that
mode in the facet's blend word. The carts and signs are not walked, which leaves two facets of
Sebucus's pointer added where a sign ahead of them makes retail average. Outside PSX mode the
pointer averages. Grade `disassembly` +
`capture`.

### Depth cue without curvature

The map display removes the curvature bend but keeps the distance haze.
`FUN_800271A8(0, 0)` only empties the curvature table. The continent still goes through
the overworld leaves, so its depth cue and sort bucket read `SZ` as they do on the walk
view, and at the survey camera's `SZ` the cue lifts the ground to about `0xC4`.

The port's frame scale carries a flag for this (`overworld_curvature::FLAT_TABLE_SCALE`), since a
scale of `0` would also make each ground cell a field cell that paints over the decorations and
the pointer. The flag is `1 / 4096` over `1`, about nine units of `SZ` at the survey camera's
depth, and the cue steps a level every `256`. The cue therefore reads the depth unscaled
(`overworld_ground_cue` in both hosts' vertex stages). Otherwise every cell just under a step
would draw a level up: a whole row of plain at `0xBF` as `0xC0`, where the texture modulate
crosses a 5-bit step on every other texel. Scored on `world_map_display_map01_retail`.
