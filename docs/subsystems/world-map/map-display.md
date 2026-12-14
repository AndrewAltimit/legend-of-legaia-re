# World map: the top-view controller and the map display

Part of [the world map subsystem](../world-map.md): the top-view debug controller and dim pass, the PROT 0981 map display, the player's pointer and its ink.

This section covers the top-view debug controller, the developer menu and the
panel actors that share the band. All of it is field-overlay code (PROT 0897)
unless noted.

## `FUN_801E76D4` - top-view debug controller (9320 bytes)

Entry: `(ctx_ptr)`. A debug controller, **not the overworld's per-frame
update**, and separate from the L1 map display above: its top view is a flag
flip inside the walk overlay, behind a debug flag. It handles:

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
**There is no walk path in it.** With `DAT_801F2B94 == 0` the test at
`0x801E779C` jumps to `0x801E9B14`, the function's own epilogue, so the
routine does nothing. Since the toggle needs the debug flag retail leaves
clear, that is the only path retail takes:

```text
801e7794  lbu   v0,0x2b94(v0)     ; DAT_801F2B94 (top-view flag)
801e779c  beq   v0,zero,0x801e9b14
...
801e9b14  lw    ra,0x44(sp)       ; <- the epilogue
801e9b34  jr    ra
```

Port: `WorldMapController` (`crates/engine-field`) carries the toggle, scroll,
azimuth and zoom, gated on its `debug_enabled` flag.

## `FUN_801E75DC` - top-view screen-dim pass (248 bytes)

Takes no arguments and reads no state. It posts three primitives into the OT
at `*(0x1F800314 + 0xE0) + 8`, allocated off the scratchpad prim-pool cursor
at `0x1F800314 + 0x8C`:

| # | Packet | Bytes | Construction |
|---|---|---|---|
| 0 | `DR_MODE` | 12 | `SetDrawMode(p, dfe=0, dtd=0, tpage=0x1E, tw=NULL)` via `FUN_80059010` |
| 1 | `POLY_F4` | 24 | tag `0x05000000`, GP0 word `0x2A808080` whose three colour bytes are then zeroed |
| 2 | `DR_MODE` | 12 | `SetDrawMode(p, dfe=0, dtd=1, tpage=0x1E, tw=NULL)` |

GP0 `0x2A` is a flat, untextured, semi-transparent quad; three
`sb zero, 4/5/6` stores at `0x801E7674` make it black. `tpage = 0x1E` selects
blend mode `ABR = 0` (`0.5*back + 0.5*front`), so the pass is a **50% screen
darken** behind the top-view panels. The quad's vertices are literals at
`0x801E764C..0x801E7670`: `(0, -4)`, `(320, -4)`, `(0, 224)`, `(320, 224)`.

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

## The map display - PROT 0981

`FUN_801CE850` is called once a frame by the mode-13 handler `FUN_80025F2C`,
between the frame prologue `FUN_8001698C` and the render tick
`FUN_80016444(0)`. The walk frame `FUN_801D1344` does not run: the display
owns the pad, and the player, the field VM and the encounter roll all stand
still under it. It is a state machine on the mode word `0x801CF76C`:

| Mode | Arm | What the frame does |
|---|---|---|
| `0` | `0x801CE8B0` | Seeds the fade timer `0x801CF778` with `4`. |
| `1` | `0x801CE8D8` | Stages the survey camera, flattens the curvature table (`FUN_800271A8(0, 0)`), clamps the camera, spawns the player's map pointer. |
| `2` | `0x801CE9C4` | Counts the timer down; below zero it seats the camera over the player and enters mode `0x32`. |
| `0x32` | (past the table) | Interactive. No arm runs; the tail does everything. |
| `3` | `0x801CEA74` | Counts the timer up; at `5` it restores the walk camera, the tile window and the curvature table. |
| `4` | `0x801CEB98` | Kills the pointer and spawns the walk frame's fade-in, `FUN_801D58F0(2, 0xFFFFFF, 0, 0, 8, 0)`. |
| `5` | `0x801CEBE8` | Stores game mode `0xC`, clears the entry ramp `_DAT_8007BAF4` and the player's movement lock; the mode-12 handler puts the field overlay's head back. |

**Fade.** After the arm, every frame but mode `0`'s draws
`FUN_80024EE4(0, 2, grey * 0x010101)` with `grey = min(timer << 6, 0xFF)`
(`0x801CEC4C..0x801CEC90`): a subtractive wash, black while the timer is `4`
or more. Opening therefore holds the black the entry ramp ended on for two
frames and clears in three steps; leaving darkens in the same steps.

**Frame rate.** The display runs a frame every five vsyncs. The survey view
draws the whole kingdom, and a PCSX-Redux walk film of `map02_field_door_hop`
with the display up holds the frame pacer's ring cursor `0x8007B758` for five
vsyncs a frame, each frame time at the `0x2BC` cap; the timer `0x801CF778`
steps on that clock (`4 -> 0` at vsyncs `56, 61, 66, 71`, interactive at
`76`), and a held d-pad pans one tile every five vsyncs. The pad is read once
a frame, so a press shorter than a frame can fall between two reads and do
nothing (a four-vsync Circle tap in the same film). Before the first frame,
game mode `0x0C` loads PROT 0981 for `25` vsyncs (mode `0x0C` at vsync `22`,
`0x0D` at `47`) on the black the ramp ended on.

The port's default display is smooth (`WorldToggles::smooth_map_display`, an
enhancement; `pin_retail` and `--retail` turn it off). It keeps retail's
clock for everything that steps on it - the opening and closing modes, the
fade timer, the pointer's handler - so the open and the exit take retail's
vsyncs, and runs the interactive mode every vsync between those frames. The
pad is read every vsync, and the held d-pad pans a tile per five vsyncs in
slices of `0x80 * (k + 1) / 5 - 0x80 * k / 5` (`25, 26, 25, 26, 26`), finishing
a started tile after the d-pad lets go so the camera rests on whole tiles as
retail's does (`MapDisplay::pan_smooth`). The fade steps between one frame's
level and the next a vsync at a time (`MapDisplay::fade_grey_between`). An
exit press restarts the frame clock, so the fade-out runs its five frames
from the press. Off, the display is the retail one above, bit for bit; the
retail comparison, the films and the ladder all run it.

**Survey camera** (mode `1`, `0x801CE8EC..0x801CE950`): `TR = (0, 0, 0x9470)`
at `0x800840B8`, rotation trio `0x8007B790 = (0x300, 0, 0)`, projection
`0x8007B6F4 = 0x170`, camera height `0x8008911C = 0`, and the visible tile
window `0x1F8003E8..EB = (-0x1C, -0x1A, 0x1C, 0x1A)`. The translation
`_DAT_80089118` / `_DAT_80089120` is the negated world point the survey looks
at, in whole tiles, bounded by `FUN_801CF678`.

**Pad** (mode `0x32`; packed bits, held word `_DAT_8007B850`, edge word
`_DAT_8007B874`):

| Bits | Effect |
|---|---|
| edge `0x21` (L2, Circle) | Leave: cue `0x37`, mode `3`. Tested before everything else. |
| held `0x8000` / `0x2000` / `0x1000` / `0x4000` (d-pad) | Pan the camera one tile (`0x80`) a frame. |
| edge `0x80` (Square) | Step the place cursor `0x801CF77C` back one record of this kingdom; cue `0x20`. |
| edge `0x20` (Circle) | Step it forward. Unreachable: the leave test consumes the same bit first. |
| edge `0x110` (Triangle, Select) | Cycle the overlay mode `0x801CF73C` through `0` / `1` / `2`; cue `0x20`. |

The three cues are bare stores into SFX ring slot 0 (`sh id, 0x8007B6D8`).

The cursor is `-1` for the player or a record index. A step clears the seat
state `0x801CF784`; the next frame picks the target (the record's cell, or
the player's tile) and copies it into the camera. The one-tile-a-frame ease
that follows the copy (`0x801CEEF8..0x801CEF64`) never has a distance to
close, so the camera snaps. The stepper does not read the discovery flag: the
cursor visits a place whose label is still hidden.

**Mini-map panel** (overlay mode `0`, `0x801CF020..0x801CF344`), every piece
linked at ordering-table bucket 1:

| Piece | Call | Source |
|---|---|---|
| Player dot | `FUN_8001CD68(tx*2/3 + 0xB, (0x80 - tz)*2/3 + 0x81, 3, 3, ...)` | texpage `0xD`, `(0, 0x10)`, CLUT `0x77C0`, semi-transparent |
| View box | `FUN_8001CD68(max(cx*2/3 - 0xF, 3), max(cz*2/3 + 0xC3, 0x7B), 0x30, 0x30, ...)` | texpage `0xD`, `(0x10, 0)`, CLUT `0x77C0` |
| Mini-map | `FUN_8001CD68(4, 0x7C, 0x60, 0x60, ...)` | texpage `0x2D` (additive), `(0x80, 0)`, CLUT `0x77D0` |
| Backing | `POLY_F4` `0x2A505050`, `(3, 0x7B)..(0x65, 0xDD)`, under `SetDrawMode(tpage = 0x4C)` | subtractive grey |
| Compass | `E` `(0x120, 0x68)`, `W` `(0x10, 0x68)`, `N` `(0x98, 0xA)`, `S` `(0x98, 0xCA)` through `FUN_80036888`, each on a `0x10 x 0x10` plate two pixels up and left | plate: texpage `0xD`, `(0, 0x28)` |

`tx` / `tz` are the player's tile, `cx` the camera's focus tile and `cz` the
stored (negative) camera Z in tiles. The textures are the kingdom scene
pack's own and are resident for the whole overworld - a walk-frame save
state already holds the kingdom's 96 x 96 mini-map at VRAM `(864, 0)`.

<a id="the-place-label-pass"></a>
**Place labels** (overlay modes `0` and `1`, `0x801CF368..0x801CF438`). The
loop walks the **world-map location table**: the trailing data of the kingdom
scene MAN, reached through the pointer `DAT_80073EE0` the MAN walker
installs. Byte layout and the other two carriers a place name has are on
[`place-names.md`](../../formats/place-names.md). Per record:

| Step | Call | Note |
|---|---|---|
| Kingdom filter | `record.region == uRam8007b970` | all three kingdom MANs carry the *whole* 29-record table; `region` selects the visible subset |
| Discovery gate | `FUN_8003CE64(record.discovery_flag)` | `_DAT_8007B868` (dev: show all) bypasses it |
| Place | `FUN_8003D368((x << 7, -0x200, y << 7))` | the record's map cell, 512 units above the plane, through `RTPS` |
| Name | `FUN_80036888(&record.name, 0, 0, sx, sy - 1)` | the shared glyph renderer |
| Box | `FUN_80034B6C(0)`, `FUN_8002C69C(sx, sy, FUN_80035F04(&name), 8)` | window style `0`, as wide as the name |

Window style `0` is descriptor `0x800732A4[0]`, byte for byte record `0x44`:
class `0`, tile-set `0`, palette `2`, fill texel `(128, 0)`. Each name sits in
the class-0 frame - opaque blue marble under the gold border, the frame the
battle message banner and the `4C E1` balloon wear - not on an underline, and
not in the dialog reading box's translucent gradient (record `0x61`, class
`6`).

A marker's label, position and visibility are one record. Renaming a place is
a same-size overwrite of its 24-byte name field, which the
[randomizer](../../tooling/randomizer/navigation.md#location-names) does in all three
kingdom MANs at once. See
`ghidra/scripts/funcs/overlay_monster_test_0981_801ce850.txt`.

**Port.** The state machine, the stepper, the clamp and the panel geometry
are `legaia_engine_field::map_display`. `World::pace_map_display` runs it on
its own frame clock, a frame every `MAP_DISPLAY_FRAME_VSYNCS` vsyncs with the
edge word taken against the last frame's pad (the smooth default adds the
interactive mode's per-vsync steps between frames), and the retail-faithful mode
(`WorldToggles::skip_load_holds` off) holds `MAP_DISPLAY_LOAD_VSYNCS` of
black for the load first. `World::tick_world_map` opens the
display on the ramp's hand-off, and while it is up `World::tick` runs
`tick_map_display` in place of the whole overworld arm. The camera is a
`FieldCameraFrame::WorldMapDisplay` (`camera_view::map_display_frame`):
the walk frame's composition under the survey pose, with the curvature bend
off. Both curvature rebuilds run under the frame's `OFY = 114`, so from mode
`1` on the overworld draws six rows higher, through the display and on the
walk frame after it until the next scene load
(`World::overworld_curve_bias`;
[renderer](../renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8)). The
scene load installs the table
(`World::install_world_map_locations`). `engine-screens::world_map_labels`
gates and projects the labels and builds the panel's primitives, which ride
the shared screen-primitive list (`engine-screens::screen_layers`); the names,
their boxes and the compass letters are `engine-ui::map_label_*`, which each
host calls from its text and chrome passes. Disc pin:
`crates/engine-screens/tests/map_display_disc.rs`.

### The player's map pointer

Mode `1` seats the pointer through
`FUN_80021B04(player + 0x14, player + 0x24, 0x801CF6E8, 0x1000)`
(`0x801CE968..0x801CE9B4`): the leader's position and render banks, the spawn
record in the module image, unit scale. Before the call it overwrites the
record's `model_sel` with `0x8007BB38 - 0x8007BA6C`
(`0x801CE978..0x801CE990`, also the value of its `pointer %d` debug print):
the global TMD id the scene load issued last, less the base the seater adds
back. In every library kingdom state `0x8007BA6C` is `0`, `0x8007BB38` is
`44` on `map01` and `60` on `map03`, and `DAT_8007C018[0x8007BB38]` is the
**last TMD of the kingdom bundle's pack** - a 14-vertex, all-untextured mesh
the three kingdom bundles carry byte for byte. The pointer is that mesh.

The record's program:

| Words | Op | Effect |
|---|---|---|
| `000C FF89 0000 0000 0000 0001` | `0x0C` | colour word `0xC9000000`, level `1`: ABE, ABR `1` (which no untextured packet takes, [below](#the-pointers-ink)), double-sided |
| `0004 0000 0020 0000` | `0x04` | `+0x82 = 0x100`: a steady turn |
| `0018 4000` / `0009 000F` / `0019` | loop | wait `15`, forever |

The tick's tail calls the part's handler every frame
(`lw a0,-0x878(v0)` / `jalr` at `0x801CEC2C..0x801CEC44`) - mode `0x0D` runs
no actor-list walk, so nothing else moves it - and mode `4` raises its halt
bit (`ori v0,v0,0x8` at `0x801CEBB8`).

In the port the scene host reads the record off PROT 0981 on a kingdom map
(`map_display::pointer_record`, `World::install_map_pointer_source`), and
`World::tick_map_display` seats it when `MapDisplay::pointer_alive` rises,
ticks it after the display's own tick, and drops it at mode `4`. It draws as a
field part (`World::map_pointer_part_draws`, chained into
`active_field_fx_part_draws`), which both play hosts draw on the overworld too:
the render dispatcher's case-5 arm (`0x8001B1A8` in `FUN_8001ADA4`) reads no
overworld bit. Its mesh is all `F*` / `G*` packets, so it draws through the
field part pass's colour half. Disc pins:
`engine-scene-host/tests/map_display_pointer_disc.rs` and the page's
`web-play/tests/map_display_pointer_page.rs`.

### The pointer's ink

The program's colour word asks for an add (ABR `1`), and the pointer does not
draw as one. The dispatcher stages the word's two blend fields apart
(`0x80043504..0x8004351C`): ABR `<< 21` into `0x1F800030`, ABE `<< 25` into
`0x1F800034`. The untextured leaves read only the ABE word and OR it into the
packet's code byte (`lw v0,-0x2e0(t2)` / `or t8,t8,v0` at `0x800449B8` in the
kind-12 leaf, `0x80044B94` in kind 13); only the textured leaves read the ABR
word, into their page halfword. An `F*` / `G*` packet has no page, so it blends
on the draw mode the chain last set.

Retail's newest ordering table on `world_map_display_map01_retail` shows it:
the pointer is `0x22` / `0x2A` packets (flat, semi) whose reds are the mesh's
baked face colours one depth-cue step down (`94` to `93`, `178` to `177`), with
no `E1` among them and the textured packets around them leaving ABR `0`.
Rasterised in chain order (`scripts/mednafen/ot-raster.py`) they are the dark
red facets on screen: the baked shading, averaged over the ground. The port's
colour half takes the word's ABE and not its ABR
(`SummonPartDraw::apply_render_state_color`), so the untextured prims blend on
the PSX default mode `0`.

The retail visible tile window is not applied - the port draws the kingdom
whole.

**The flat table is not a flat frame.** `FUN_800271A8(0, 0)` empties the curvature
table and nothing else: the continent still goes through the overworld leaves, so
its depth cue and sort bucket read `SZ` as they do on the walk view, and at the
survey camera's `SZ` the cue lifts the ground to about `0xC4`. The port's frame
scale carries the flag (`overworld_curvature::FLAT_TABLE_SCALE`), since a scale of
`0` would also make each ground cell a field cell that paints over the decorations
and the pointer. The flag is `1 / 4096` over `1`, about nine units of `SZ` at the
survey camera's depth, and the cue steps a level every `256`: the cue reads the depth
unscaled (`overworld_ground_cue` in both hosts' vertex stages), or every cell standing
just under a step draws a level up, a whole row of plain at `0xBF` as `0xC0`, where
the texture modulate crosses a 5-bit step on every other texel. Scored on
`world_map_display_map01_retail`.
